//! Monde entier : ce qu'il faut pour fabriquer, autour de n'importe quel point du globe, le même dossier de terrain que
//! celui produit pour la France (tuiles BIL de `real`, photo par tuile), à partir de sources mondiales.
//!
//! Tout est pur (ni réseau ni fichier) et testable : repère local, lecture des tuiles d'altitude « terrarium », échantillonnage
//! Web Mercator, aplanissement des pistes et couleur de repli quand aucune imagerie n'est disponible.
//!
//! - Repère local : projection **azimutale équidistante** (sphère de rayon moyen) centrée sur le site ; x est, y nord,
//!   en mètres. Sur les quelques dizaines de kilomètres d'une zone, l'erreur d'échelle reste sous 2 pour 100 000.
//! - Altitude : codage terrarium des « Terrain Tiles » (AWS Open Data, issues notamment de SRTM, GMTED2010 et ETOPO1) :
//!   `h = R × 256 + G + B / 256 − 32768`.

use fg_base::{hash_cell, smoothstep, unit};

/// Rayon moyen de la Terre (m).
pub const RAYON_M: f64 = 6_371_008.8;

/// Côté (pixels) d'une tuile Web Mercator.
pub const TUILE_PX: usize = 256;

/// Repère local centré sur un point du globe.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Repere {
    pub lat0: f64,
    pub lon0: f64,
}

impl Repere {
    pub fn new(lat0: f64, lon0: f64) -> Self {
        Self { lat0, lon0 }
    }

    /// (latitude°, longitude°) vers (x est, y nord) en mètres.
    pub fn vers_local(&self, lat: f64, lon: f64) -> (f64, f64) {
        let (p0, p) = (self.lat0.to_radians(), lat.to_radians());
        let dl = (lon - self.lon0).to_radians();
        let (s0, c0) = p0.sin_cos();
        let (s, c) = p.sin_cos();
        let cos_c = (s0 * s + c0 * c * dl.cos()).clamp(-1.0, 1.0);
        let ang = cos_c.acos();
        let k = if ang < 1e-12 { 1.0 } else { ang / ang.sin() };
        (
            RAYON_M * k * c * dl.sin(),
            RAYON_M * k * (c0 * s - s0 * c * dl.cos()),
        )
    }

    /// (x est, y nord) en mètres vers (latitude°, longitude°).
    pub fn vers_geo(&self, x: f64, y: f64) -> (f64, f64) {
        let rho = x.hypot(y);
        if rho < 1e-6 {
            return (self.lat0, self.lon0);
        }
        let ang = rho / RAYON_M;
        let (sc, cc) = ang.sin_cos();
        let (s0, c0) = self.lat0.to_radians().sin_cos();
        let lat = (cc * s0 + y * sc * c0 / rho).clamp(-1.0, 1.0).asin();
        let lon = self.lon0.to_radians() + (x * sc).atan2(rho * c0 * cc - y * s0 * sc);
        let lon = (lon.to_degrees() + 180.0).rem_euclid(360.0) - 180.0;
        (lat.to_degrees(), lon)
    }
}

/// Position d'un point dans la grille de pixels Web Mercator au zoom `z` (pixel (0, 0) au nord-ouest).
pub fn pixel_mercator(lat: f64, lon: f64, z: u8) -> (f64, f64) {
    let cote = (TUILE_PX as f64) * f64::from(1u32 << z);
    let lat = lat.clamp(-85.051_128, 85.051_128).to_radians();
    let x = (lon + 180.0) / 360.0 * cote;
    let y = (1.0 - (lat.tan() + 1.0 / lat.cos()).ln() / std::f64::consts::PI) * 0.5 * cote;
    (x, y)
}

/// Zoom dont le pixel au sol, à cette latitude, est au plus égal à `maille_m` (borné à `[min, max]`).
pub fn zoom_pour(lat: f64, maille_m: f64, min: u8, max: u8) -> u8 {
    for z in min..max {
        let px = 2.0 * std::f64::consts::PI * 6_378_137.0 * lat.to_radians().cos()
            / (TUILE_PX as f64 * f64::from(1u32 << z));
        if px <= maille_m {
            return z;
        }
    }
    max
}

/// Tuiles (x, y) nécessaires pour couvrir le carré local `[x0, x1] × [y0, y1]` au zoom `z`, triées, sans doublon.
pub fn tuiles_couvrantes(
    repere: &Repere,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    z: u8,
) -> Vec<(u32, u32)> {
    const PAS: usize = 12;
    let n = 1i64 << z;
    let (mut px0, mut px1, mut py0, mut py1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    let (ref_x, _) = pixel_mercator(repere.lat0, repere.lon0, z);
    let tour = (n as f64) * TUILE_PX as f64;
    for j in 0..=PAS {
        for i in 0..=PAS {
            let x = x0 + (x1 - x0) * i as f64 / PAS as f64;
            let y = y0 + (y1 - y0) * j as f64 / PAS as f64;
            let (lat, lon) = repere.vers_geo(x, y);
            let (mut px, py) = pixel_mercator(lat, lon, z);
            // Continuité à l'antiméridien : on reste du même côté que le centre.
            if px - ref_x > tour * 0.5 {
                px -= tour;
            } else if ref_x - px > tour * 0.5 {
                px += tour;
            }
            px0 = px0.min(px);
            px1 = px1.max(px);
            py0 = py0.min(py);
            py1 = py1.max(py);
        }
    }
    let t = TUILE_PX as f64;
    let (tx0, tx1) = (
        ((px0 - 1.0) / t).floor() as i64,
        ((px1 + 1.0) / t).floor() as i64,
    );
    let (ty0, ty1) = (
        (((py0 - 1.0) / t).floor() as i64).max(0),
        (((py1 + 1.0) / t).floor() as i64).min(n - 1),
    );
    let mut out: Vec<(u32, u32)> = (ty0..=ty1)
        .flat_map(|ty| (tx0..=tx1).map(move |tx| (tx.rem_euclid(n) as u32, ty as u32)))
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Altitude (m) d'un pixel terrarium.
pub fn altitude_terrarium(r: u8, g: u8, b: u8) -> f32 {
    f32::from(r) * 256.0 + f32::from(g) + f32::from(b) / 256.0 - 32_768.0
}

/// Échantillonnage bilinéaire d'une grille Web Mercator répartie en tuiles. `pixel(tx, ty, i, j)` rend la valeur du pixel
/// (i, j) de la tuile (tx, ty), ou `None` si la tuile manque.
pub fn bilineaire<const N: usize>(
    lat: f64,
    lon: f64,
    z: u8,
    pixel: impl Fn(u32, u32, usize, usize) -> Option<[f32; N]>,
) -> Option<[f32; N]> {
    let n = i64::from(1u32 << z);
    let (x, y) = pixel_mercator(lat, lon, z);
    let (x, y) = (x - 0.5, y - 0.5);
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = ((x - x0) as f32, (y - y0) as f32);
    let t = TUILE_PX as i64;
    let mut acc = [0.0f32; N];
    for (di, dj, w) in [
        (0, 0, (1.0 - fx) * (1.0 - fy)),
        (1, 0, fx * (1.0 - fy)),
        (0, 1, (1.0 - fx) * fy),
        (1, 1, fx * fy),
    ] {
        let gx = (x0 as i64 + di).rem_euclid(n * t);
        let gy = (y0 as i64 + dj).clamp(0, n * t - 1);
        let v = pixel(
            (gx / t) as u32,
            (gy / t) as u32,
            (gx % t) as usize,
            (gy % t) as usize,
        )?;
        for k in 0..N {
            acc[k] += v[k] * w;
        }
    }
    Some(acc)
}

/// Piste (ou bande) dans le repère local : deux seuils et la largeur.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PisteLocale {
    pub a: (f64, f64),
    pub b: (f64, f64),
    pub largeur: f64,
}

/// Marge (m) autour de la piste entièrement aplanie, puis largeur du raccord au relief naturel.
pub const MARGE_PISTE_M: f64 = 40.0;
pub const RACCORD_PISTE_M: f64 = 220.0;

/// Aplanissement des pistes : un modèle d'altitude à 30 m, bruité par les arbres et les bâtiments, rendrait le roulage
/// impossible. Chaque piste devient un plan incliné entre les altitudes mesurées à ses seuils, raccordé au relief.
pub struct Aplanissement {
    pistes: Vec<(PisteLocale, f64, f64)>,
}

impl Aplanissement {
    /// `altitude` rend le relief naturel ; elle sert à fixer la cote de chaque seuil.
    pub fn new(pistes: &[PisteLocale], altitude: impl Fn(f64, f64) -> f64) -> Self {
        let pistes = pistes
            .iter()
            .map(|p| {
                // Moyenne de quelques points autour du seuil : le bruit du modèle ne fixe pas la cote à lui seul.
                let cote = |c: (f64, f64)| {
                    [
                        (0.0, 0.0),
                        (40.0, 0.0),
                        (-40.0, 0.0),
                        (0.0, 40.0),
                        (0.0, -40.0),
                    ]
                    .iter()
                    .map(|(dx, dy)| altitude(c.0 + dx, c.1 + dy))
                    .sum::<f64>()
                        / 5.0
                };
                (*p, cote(p.a), cote(p.b))
            })
            .collect();
        Self { pistes }
    }

    /// Altitude corrigée au point (x, y) dont le relief naturel vaut `h`.
    pub fn appliquer(&self, x: f64, y: f64, h: f64) -> f64 {
        let mut meilleur: Option<(f64, f64)> = None;
        for (p, ha, hb) in &self.pistes {
            let (dx, dy) = (p.b.0 - p.a.0, p.b.1 - p.a.1);
            let l2 = (dx * dx + dy * dy).max(1.0);
            let t = (((x - p.a.0) * dx + (y - p.a.1) * dy) / l2).clamp(0.0, 1.0);
            let d = (x - (p.a.0 + t * dx)).hypot(y - (p.a.1 + t * dy));
            let w = 1.0 - smoothstep((d - (p.largeur * 0.5 + MARGE_PISTE_M)) / RACCORD_PISTE_M);
            if w > 0.0 && meilleur.is_none_or(|(mw, _)| w > mw) {
                meilleur = Some((w, ha + (hb - ha) * t));
            }
        }
        match meilleur {
            Some((w, plan)) => h + (plan - h) * w,
            None => h,
        }
    }
}

/// Bruit de valeur lissé, déterministe, dans [0, 1].
fn bruit(x: f64, y: f64, couche: i64) -> f64 {
    let (xi, yi) = (x.floor(), y.floor());
    let (fx, fy) = (smoothstep(x - xi), smoothstep(y - yi));
    let (ix, iy) = (xi as i64, yi as i64);
    let v = |a, b| unit(hash_cell(0x5EED, a, b, couche));
    let bas = v(ix, iy) + (v(ix + 1, iy) - v(ix, iy)) * fx;
    let haut = v(ix, iy + 1) + (v(ix + 1, iy + 1) - v(ix, iy + 1)) * fx;
    bas + (haut - bas) * fy
}

/// Couleur de repli (sRGB 0..255) quand aucune imagerie n'est disponible, d'après l'altitude, la pente (tangente), la
/// latitude et la position. **Ce n'est pas une photo** : c'est un habillage plausible du relief réel.
pub fn couleur_repli(h: f64, pente: f64, lat: f64, x: f64, y: f64) -> [u8; 3] {
    let lerp = |a: [f64; 3], b: [f64; 3], t: f64| {
        let t = t.clamp(0.0, 1.0);
        [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
    };
    let alat = lat.abs();
    // Limite des neiges : environ 5 200 m aux tropiques, au niveau de la mer vers 82°.
    let neige = (5_200.0 - 78.0 * (alat - 15.0).max(0.0)).max(0.0);
    let foret_max = (neige - 900.0).max(0.0);
    let grain = bruit(x / 35.0, y / 35.0, 1) - 0.5;
    let large = bruit(x / 1_400.0, y / 1_400.0, 2);

    let mut c = if h <= 0.4 {
        let fond = lerp([46.0, 92.0, 112.0], [18.0, 48.0, 78.0], (-h) / 60.0);
        return [fond[0] as u8, fond[1] as u8, fond[2] as u8];
    } else {
        // Parcellaire : cellules irrégulières de quelques centaines de mètres.
        let (u, v) = (
            x / 260.0 + 0.6 * bruit(x / 500.0, y / 500.0, 3),
            y / 190.0 + 0.6 * bruit(x / 500.0, y / 500.0, 4),
        );
        let t = unit(hash_cell(0xC4A9, u.floor() as i64, v.floor() as i64, 0));
        let palette = [
            [112.0, 128.0, 70.0],
            [138.0, 140.0, 82.0],
            [168.0, 152.0, 98.0],
            [92.0, 112.0, 62.0],
            [150.0, 128.0, 90.0],
            [120.0, 138.0, 74.0],
        ];
        palette[((t * palette.len() as f64) as usize).min(palette.len() - 1)]
    };
    // Ceinture aride des latitudes subtropicales.
    let aride = smoothstep((alat - 14.0) / 6.0) * (1.0 - smoothstep((alat - 30.0) / 6.0));
    if aride > 0.0 {
        let sable = lerp([182.0, 152.0, 104.0], [160.0, 122.0, 86.0], large);
        c = lerp(c, sable, aride * 0.85);
    }
    // Forêts : massifs sur les pentes et en taches, sous la limite des arbres.
    let couvert = bruit(x / 900.0, y / 900.0, 5) * 0.7 + bruit(x / 260.0, y / 260.0, 6) * 0.3;
    let envie = 0.44 + 0.35 * smoothstep((pente - 0.08) / 0.25) - 0.4 * aride;
    if h < foret_max && couvert < envie {
        let vert = lerp([46.0, 70.0, 40.0], [62.0, 84.0, 48.0], large);
        c = lerp(c, vert, smoothstep((envie - couvert) / 0.06));
    }
    // Alpage puis roche au-dessus de la forêt ou sur les fortes pentes.
    let alpage = smoothstep((h - foret_max) / 250.0);
    c = lerp(c, [132.0, 134.0, 96.0], alpage);
    let roche = smoothstep((pente - 0.55) / 0.25).max(smoothstep((h - (neige - 450.0)) / 300.0));
    c = lerp(
        c,
        lerp([128.0, 120.0, 112.0], [106.0, 100.0, 96.0], large),
        roche,
    );
    let blanc = smoothstep((h - neige + 120.0 * (large - 0.5)) / 180.0)
        * (1.0 - 0.6 * smoothstep((pente - 0.8) / 0.4));
    c = lerp(c, [236.0, 240.0, 246.0], blanc);
    c.map(|v| (v + grain * 14.0).clamp(0.0, 255.0) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repere_aller_retour_et_echelle() {
        for (lat, lon) in [
            (45.65, 4.91),
            (-33.94, 18.6),
            (64.1, -21.9),
            (0.0, 179.99),
            (-45.0, -179.98),
        ] {
            let r = Repere::new(lat, lon);
            for (x, y) in [(0.0, 0.0), (16_000.0, -9_000.0), (-22_000.0, 22_000.0)] {
                let (la, lo) = r.vers_geo(x, y);
                let (x2, y2) = r.vers_local(la, lo);
                assert!(
                    (x - x2).abs() < 1e-3 && (y - y2).abs() < 1e-3,
                    "({lat},{lon}) ({x},{y}) -> ({x2},{y2})"
                );
            }
            // 1 000 m vers le nord font bien 1 000 m.
            let (la, _) = r.vers_geo(0.0, 1_000.0);
            assert!(((la - lat).to_radians() * RAYON_M - 1_000.0).abs() < 0.01);
        }
    }

    #[test]
    fn mercator_connu() {
        // (0°, 0°) est au centre de la carte.
        let (x, y) = pixel_mercator(0.0, 0.0, 0);
        assert!((x - 128.0).abs() < 1e-9 && (y - 128.0).abs() < 1e-9);
        // Tuile de Lyon au zoom 10 (vérifiée contre la convention XYZ d'OpenStreetMap) : 525, 365.
        let (x, y) = pixel_mercator(45.764, 4.836, 10);
        assert_eq!(((x / 256.0) as u32, (y / 256.0) as u32), (525, 365));
        assert_eq!(zoom_pour(45.0, 30.0, 8, 14), 12);
        assert_eq!(zoom_pour(0.0, 1.0, 8, 14), 14);
    }

    #[test]
    fn couverture_contient_le_centre_et_franchit_l_antimeridien() {
        let r = Repere::new(-17.7, 179.99);
        let t = tuiles_couvrantes(&r, -16_000.0, -16_000.0, 16_000.0, 16_000.0, 12);
        assert!(t.iter().any(|&(x, _)| x == 4095));
        assert!(t.iter().any(|&(x, _)| x == 0));
        assert!(t.len() < 40, "{}", t.len());
    }

    #[test]
    fn terrarium() {
        assert_eq!(altitude_terrarium(128, 0, 0), 0.0);
        assert_eq!(altitude_terrarium(134, 204, 128), 1_740.5);
        assert!(altitude_terrarium(127, 0, 0) < 0.0);
    }

    #[test]
    fn bilineaire_interpole_entre_tuiles() {
        // Champ linéaire en pixels globaux : l'interpolation doit le rendre exactement, y compris à une couture.
        let z = 4;
        let f = |tx: u32, ty: u32, i: usize, j: usize| {
            Some([(tx as usize * 256 + i) as f32 + 2.0 * (ty as usize * 256 + j) as f32])
        };
        for (lat, lon) in [(45.0, 5.0), (0.0, 0.0), (-20.0, 112.5)] {
            let (x, y) = pixel_mercator(lat, lon, z);
            let v = bilineaire(lat, lon, z, f).unwrap()[0];
            let attendu = ((x - 0.5) + 2.0 * (y - 0.5)) as f32;
            assert!((v - attendu).abs() < 0.01, "{v} {attendu}");
        }
    }

    #[test]
    fn la_piste_est_plane_et_le_relief_lointain_intact() {
        let relief = |x: f64, y: f64| 300.0 + 0.01 * y + 6.0 * (x / 70.0).sin() * (y / 90.0).cos();
        let p = PisteLocale {
            a: (0.0, -500.0),
            b: (0.0, 500.0),
            largeur: 30.0,
        };
        let a = Aplanissement::new(&[p], relief);
        let h = |x, y| a.appliquer(x, y, relief(x, y));
        // Sur la piste : un plan (pente constante, aucune bosse en travers).
        let pente = (h(0.0, 400.0) - h(0.0, -400.0)) / 800.0;
        for y in [-450.0, -200.0, 0.0, 130.0, 470.0] {
            for x in [-20.0, 0.0, 20.0] {
                let plan = h(0.0, -400.0) + pente * (y + 400.0);
                assert!((h(x, y) - plan).abs() < 1e-9, "bosse en ({x},{y})");
            }
        }
        assert_eq!(h(2_000.0, 0.0), relief(2_000.0, 0.0));
        // Raccord continu : pas de marche.
        for i in 0..600 {
            let x = i as f64;
            assert!((h(x + 1.0, 0.0) - h(x, 0.0)).abs() < 1.0);
        }
    }

    #[test]
    fn repli_colore_mer_neige_et_plaine() {
        let mer = couleur_repli(-10.0, 0.0, 45.0, 0.0, 0.0);
        assert!(mer[2] > mer[0]);
        let neige = couleur_repli(4_000.0, 0.2, 46.0, 10.0, 10.0);
        assert!(neige.iter().all(|&c| c > 200), "{neige:?}");
        let plaine = couleur_repli(250.0, 0.0, 46.0, 1_000.0, 2_000.0);
        assert!(plaine.iter().all(|&c| c < 200), "{plaine:?}");
        assert_eq!(plaine, couleur_repli(250.0, 0.0, 46.0, 1_000.0, 2_000.0));
    }
}
