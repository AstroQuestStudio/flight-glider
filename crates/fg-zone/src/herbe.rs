//! Herbe proche : brins d'herbe fabriqués par cellule autour de la caméra, là où la photo aérienne est verte.
//!
//! Un brin est un triangle effilé (deux sommets au pied, un à la pointe, penché), de hauteur 10 à 38 cm, couleur tirée de la
//! photo (pied plus sombre, pointe plus claire). Tout est **déterministe** (mêmes cellules, mêmes brins à chaque passage) et
//! calculé à partir de deux fonctions fournies par l'appelant : la couleur de la photo et l'altitude du sol. Maillages dans le
//! repère de rendu Bevy (x est, y haut, z = −nord), relatifs à un centre.
//!
//! **NON VÉRIFIÉ** : hauteur, largeur, inclinaison et densité sont des valeurs d'essai, pas des mesures de prairies réelles.
//! Pas de vent (aucun mouvement) dans cette version.

/// Plafond de brins par cellule : une densité folle ne doit pas figer le calcul ni la mémoire.
pub const MAX_BLADES_PER_CELL: usize = 24_000;
/// Hauteurs minimale et maximale d'un brin (m).
pub const MIN_HEIGHT: f64 = 0.10;
pub const MAX_HEIGHT: f64 = 0.38;
/// Largeur d'un brin à son pied (m).
pub const BLADE_WIDTH: f64 = 0.04;

/// Maillage d'herbe (repère de rendu, relatif à un centre) : sommets colorés, normales vers le haut.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GrassMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    /// Couleur linéaire (r, g, b) par sommet ; l'alpha est le poids du vent (0 au pied, 1 à la pointe).
    pub colors: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
}

impl GrassMesh {
    pub fn blade_count(&self) -> usize {
        self.indices.len() / 3
    }
}

/// Mélange de bits (splitmix64) de la cellule et d'un compteur.
fn hash(cell: (i64, i64), k: u64, salt: u64) -> u64 {
    let mut h = (cell.0 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (cell.1 as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ k.wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ salt.wrapping_mul(0xD6E8_FEB8_6659_FD93);
    h ^= h >> 30;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 27;
    h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 31)
}

/// Nombre réel de 0 à 1 tiré d'un hachage (53 bits).
fn unit(h: u64) -> f64 {
    (h >> 11) as f64 / (1u64 << 53) as f64
}

/// Le sol est-il de l'herbe d'après la couleur de la photo (RGB 0..255) ? Vert dominant, ni trop sombre (ombre, eau), ni trop
/// clair (route, toit), pas du sol nu (brun ou beige). Critère d'essai, **NON VÉRIFIÉ** sur des classes de sol réelles.
pub fn is_grass(rgb: [f32; 3]) -> bool {
    let [r, g, b] = rgb;
    let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let green_excess = g - 0.5 * (r + b);
    green_excess > 7.0 && g > r && (35.0..190.0).contains(&lum)
}

fn srgb_to_linear(c: f32) -> f32 {
    (c / 255.0).clamp(0.0, 1.0).powf(2.2)
}

/// Brins d'herbe de la cellule carrée `cell` de côté `size` (m) : `per_m2` brins par mètre carré tirés au hasard, gardés
/// seulement là où `color_at` renvoie un vert d'herbe ([`is_grass`]). `height_at(x, y)` donne l'altitude du sol. Les positions
/// sont relatives à `center` (repère local x est, y nord).
pub fn grass_cell(
    cell: (i64, i64),
    size: f64,
    per_m2: f64,
    center: [f64; 2],
    color_at: &dyn Fn(f64, f64) -> Option<[f32; 3]>,
    height_at: &dyn Fn(f64, f64) -> f64,
) -> GrassMesh {
    let mut m = GrassMesh::default();
    if !(size.is_finite() && size > 0.0 && per_m2.is_finite() && per_m2 > 0.0) {
        return m;
    }
    let n = ((size * size * per_m2) as usize).min(MAX_BLADES_PER_CELL);
    let (x0, y0) = (cell.0 as f64 * size, cell.1 as f64 * size);
    for k in 0..n as u64 {
        let x = x0 + unit(hash(cell, k, 1)) * size;
        let y = y0 + unit(hash(cell, k, 2)) * size;
        let Some(rgb) = color_at(x, y) else { continue };
        if !is_grass(rgb) {
            continue;
        }
        let ground = height_at(x, y);
        if !ground.is_finite() {
            continue;
        }
        let u = unit(hash(cell, k, 3));
        let height = MIN_HEIGHT + (MAX_HEIGHT - MIN_HEIGHT) * u * u;
        let theta = unit(hash(cell, k, 4)) * std::f64::consts::TAU;
        let lean = unit(hash(cell, k, 5)) * 0.45 * height;
        let phi = unit(hash(cell, k, 6)) * std::f64::consts::TAU;
        // Pied : deux sommets de part et d'autre, pointe penchée.
        let (hw, dx, dy) = (BLADE_WIDTH * 0.5, theta.cos(), theta.sin());
        let base_alt = (ground - 0.02) as f32;
        let tip_alt = (ground + height) as f32;
        let to_render =
            |px: f64, py: f64, alt: f32| [(px - center[0]) as f32, alt, (-(py - center[1])) as f32];
        let (l, r_) = ((x - hw * dx, y - hw * dy), (x + hw * dx, y + hw * dy));
        let tip = (x + lean * phi.cos(), y + lean * phi.sin());
        let base = m.positions.len() as u32;
        m.positions.push(to_render(l.0, l.1, base_alt));
        m.positions.push(to_render(r_.0, r_.1, base_alt));
        m.positions.push(to_render(tip.0, tip.1, tip_alt));
        m.normals.extend([[0.0, 1.0, 0.0]; 3]);
        // Variation de ± 8 % par brin ; pied sombre, pointe claire.
        let v = 0.92 + 0.16 * unit(hash(cell, k, 7)) as f32;
        let lin = [
            srgb_to_linear(rgb[0]),
            srgb_to_linear(rgb[1]),
            srgb_to_linear(rgb[2]),
        ];
        // L'alpha est le **poids du vent** : 0 au pied (immobile), 1 à la pointe (le shader de sommets la déplace).
        let col = |f: f32, wind: f32| {
            [
                (lin[0] * f * v).min(1.0),
                (lin[1] * f * v).min(1.0),
                (lin[2] * f * v).min(1.0),
                wind,
            ]
        };
        m.colors.push(col(0.75, 0.0));
        m.colors.push(col(0.75, 0.0));
        m.colors.push(col(1.3, 1.0));
        // Face visible vue d'en haut ou de côté : sens trigonométrique (est, nord) du pied vers la pointe.
        m.indices.extend([base, base + 1, base + 2]);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    const GREEN: [f32; 3] = [60.0, 120.0, 40.0];
    const ZERO: [f64; 2] = [0.0, 0.0];

    fn flat(_: f64, _: f64) -> f64 {
        100.0
    }

    #[test]
    fn la_densite_est_respectee_sur_un_sol_vert() {
        let m = grass_cell((0, 0), 10.0, 8.0, ZERO, &|_, _| Some(GREEN), &flat);
        // 10 × 10 m × 8 brins/m² = 800 brins.
        assert_eq!(m.blade_count(), 800);
        assert_eq!(m.positions.len(), 2400);
        assert_eq!(m.normals.len(), 2400);
        assert_eq!(m.colors.len(), 2400);
        assert!(m.indices.iter().all(|&i| (i as usize) < m.positions.len()));
    }

    #[test]
    fn pas_d_herbe_sur_le_sol_nu_la_route_l_eau_ou_hors_photo() {
        for rgb in [
            [200.0, 175.0, 140.0],
            [170.0, 170.0, 170.0],
            [20.0, 40.0, 20.0],
            [30.0, 60.0, 110.0],
            [240.0, 250.0, 235.0],
        ] {
            let m = grass_cell((1, 2), 10.0, 20.0, ZERO, &|_, _| Some(rgb), &flat);
            assert_eq!(m.blade_count(), 0, "{rgb:?}");
        }
        assert_eq!(
            grass_cell((0, 0), 10.0, 20.0, ZERO, &|_, _| None, &flat).blade_count(),
            0
        );
        // Paramètres fous : rien.
        for (size, d) in [
            (0.0, 5.0),
            (-3.0, 5.0),
            (10.0, 0.0),
            (10.0, f64::NAN),
            (f64::INFINITY, 5.0),
        ] {
            assert_eq!(
                grass_cell((0, 0), size, d, ZERO, &|_, _| Some(GREEN), &flat).blade_count(),
                0
            );
        }
    }

    #[test]
    fn l_herbe_suit_la_couleur_de_la_photo_et_la_hauteur_du_sol() {
        // Vert seulement à l'ouest de x = 5 dans la cellule (0, 0) de 10 m ; sol en pente (100 + 0,5 x).
        let color = |x: f64, _: f64| {
            Some(if x < 5.0 {
                GREEN
            } else {
                [200.0, 175.0, 140.0]
            })
        };
        let ground = |x: f64, _: f64| 100.0 + 0.5 * x;
        let m = grass_cell((0, 0), 10.0, 10.0, ZERO, &color, &ground);
        assert!(
            m.blade_count() > 300 && m.blade_count() < 700,
            "{}",
            m.blade_count()
        );
        for (i, p) in m.positions.iter().enumerate() {
            // x du repère de rendu = x local (centre à l'origine) : tous les brins sont à l'ouest de 5 m (± largeur et inclinaison).
            assert!(p[0] < 5.0 + 0.3, "{p:?}");
            // Altitude : pied à ground − 0,02, pointe entre ground + 0,10 et + 0,38.
            let g = 100.0 + 0.5 * f64::from(p[0]);
            let rel = f64::from(p[1]) - g;
            match i % 3 {
                0 | 1 => assert!((rel + 0.02).abs() < 0.35, "pied {rel}"),
                _ => assert!(
                    rel > MIN_HEIGHT - 0.2 && rel < MAX_HEIGHT + 0.35,
                    "pointe {rel}"
                ),
            }
        }
    }

    #[test]
    fn deterministe_borne_et_relatif_au_centre() {
        let a = grass_cell(
            (3, -4),
            12.0,
            6.0,
            [36.0, -48.0],
            &|_, _| Some(GREEN),
            &flat,
        );
        let b = grass_cell(
            (3, -4),
            12.0,
            6.0,
            [36.0, -48.0],
            &|_, _| Some(GREEN),
            &flat,
        );
        assert_eq!(a, b);
        // Cellule (3, -4) de 12 m : x de 36 à 48, y de −48 à −36 ; centre (36, −48) : positions relatives dans [0, 12], z = −nord.
        for p in &a.positions {
            assert!(
                (-0.3..12.3).contains(&p[0]) && (-12.3..0.3).contains(&p[2]),
                "{p:?}"
            );
        }
        // Cap de brins.
        let big = grass_cell((0, 0), 100.0, 1.0e6, ZERO, &|_, _| Some(GREEN), &flat);
        assert_eq!(big.blade_count(), MAX_BLADES_PER_CELL);
        // Sol d'altitude non finie : brin ignoré.
        assert_eq!(
            grass_cell((0, 0), 10.0, 5.0, ZERO, &|_, _| Some(GREEN), &|_, _| {
                f64::NAN
            })
            .blade_count(),
            0
        );
    }

    #[test]
    fn les_brins_sont_a_l_endroit_et_colores_pied_sombre_pointe_claire() {
        let m = grass_cell((0, 0), 6.0, 10.0, ZERO, &|_, _| Some(GREEN), &flat);
        assert!(m.blade_count() > 100);
        for (b, t) in m.indices.chunks(3).enumerate().take(200) {
            let (p0, p1, p2) = (
                m.positions[t[0] as usize],
                m.positions[t[1] as usize],
                m.positions[t[2] as usize],
            );
            // Pied de largeur BLADE_WIDTH, pointe plus haute que le pied.
            let w = ((p1[0] - p0[0]).powi(2) + (p1[2] - p0[2]).powi(2)).sqrt();
            assert!((f64::from(w) - BLADE_WIDTH).abs() < 1e-4, "{w}");
            assert!(p2[1] > p0[1] + 0.1 - 1e-5);
            // Couleur : pointe plus claire que le pied.
            let (c0, c2) = (m.colors[3 * b], m.colors[3 * b + 2]);
            assert!(c2[1] > c0[1], "{c0:?} {c2:?}");
            // Poids du vent : pied immobile (0), pointe qui bouge (1).
            assert_eq!((c0[3], m.colors[3 * b + 1][3], c2[3]), (0.0, 0.0, 1.0));
        }
    }

    #[test]
    fn le_critere_d_herbe_est_coherent() {
        assert!(is_grass(GREEN));
        assert!(is_grass([90.0, 130.0, 60.0]));
        assert!(!is_grass([130.0, 120.0, 80.0]), "sol nu brun");
    }
}
