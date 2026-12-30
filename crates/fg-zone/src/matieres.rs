//! Matières fabriquées par le jeu lui-même : herbe, terre, enrobé et gravier au sol, tôle ondulée sur les bâtiments.
//!
//! La photo aérienne (25 cm au mieux) ne donne que la teinte. De près, ce qu'on voit vient d'ici : des brins, des
//! cailloux et des granulats dessinés un à un sur une tuile qui se raccorde à elle-même, à environ un millimètre par
//! texel, avec leur relief (d'où la normale) et l'ombre de leurs creux. Aucun fichier à télécharger, aucun serveur.
//!
//! Tout est **déterministe**. **NON VÉRIFIÉ** : tailles, densités et couleurs sont des valeurs d'habillage.

/// Nature d'une matière ; `COTE_M` donne la largeur au sol d'une tuile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Genre {
    Herbe,
    Terre,
    Enrobe,
    Gravier,
    /// Tôle nervurée peinte : les nervures montent (selon `v`). Couleur claire, à teinter par le matériau.
    Tole,
    /// Brique de 22 × 6 cm en appareil à joints décalés, mortier clair en retrait.
    Brique,
    /// Pierre calcaire taillée en assises de 20 cm (dans le goût de la pierre de Caen).
    Pierre,
    /// Enduit taloché, presque blanc : la teinte vient du bâtiment.
    Enduit,
    /// Béton banché : panneaux, trous de banche, coulures.
    Beton,
    /// Tuiles plates de terre cuite, presque blanches à teinter.
    Tuile,
    /// Ardoises, presque blanches à teinter.
    Ardoise,
    /// Moellons de calcaire irréguliers, joints larges à la chaux : les murs de ferme et de maison ancienne.
    Moellons,
}

impl Genre {
    /// Largeur au sol (m) d'une tuile.
    pub const fn cote_m(self) -> f32 {
        match self {
            Genre::Herbe => 1.5,
            Genre::Terre => 2.0,
            Genre::Enrobe => 1.2,
            Genre::Gravier => 1.0,
            Genre::Tole => 1.0,
            Genre::Brique => 1.2,
            Genre::Pierre => 1.6,
            Genre::Enduit => 2.0,
            Genre::Beton => 2.4,
            Genre::Tuile => 1.36,
            Genre::Ardoise => 1.32,
            Genre::Moellons => 2.0,
        }
    }
}

/// Une matière : couleur (sRGB, alpha plein) et relief (normale OpenGL en RVB, hauteur en alpha), `n` × `n`.
#[derive(Clone, Debug, PartialEq)]
pub struct Matiere {
    pub n: usize,
    pub couleur: Vec<u8>,
    pub relief: Vec<u8>,
}

/// Générateur splitmix64 : reproductible, sans dépendance.
pub(crate) struct Hasard(pub(crate) u64);

impl Hasard {
    pub(crate) fn suivant(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        melange(self.0)
    }

    /// Réel de 0 à 1.
    pub(crate) fn un(&mut self) -> f32 {
        (self.suivant() >> 40) as f32 / (1u64 << 24) as f32
    }

    pub(crate) fn entre(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.un()
    }

    fn parmi<T: Copy>(&mut self, t: &[T]) -> T {
        t[(self.suivant() % t.len() as u64) as usize]
    }
}

pub(crate) fn melange(mut h: u64) -> u64 {
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 31)
}

/// Couleur sRGB (0 à 255) en linéaire.
pub(crate) fn srgb(r: u8, g: u8, b: u8) -> [f32; 3] {
    [r, g, b].map(|v| {
        let c = f32::from(v) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    })
}

pub(crate) fn vers_srgb(v: f32) -> u8 {
    let c = v.clamp(0.0, 1.0);
    let s = if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round() as u8
}

/// Bruit de valeur périodique : `u`, `v` en tuiles, `cases` cases par tuile. De 0 à 1.
pub(crate) fn bruit(u: f32, v: f32, cases: i64, graine: u64) -> f32 {
    let (x, y) = (u * cases as f32, v * cases as f32);
    let (i, j) = (x.floor() as i64, y.floor() as i64);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let coin = |a: i64, b: i64| {
        let k = (a.rem_euclid(cases) as u64) << 32 | b.rem_euclid(cases) as u64;
        (melange(k ^ graine.wrapping_mul(0xD6E8_FEB8_6659_FD93)) >> 40) as f32 / (1u64 << 24) as f32
    };
    let bas = coin(i, j) + (coin(i + 1, j) - coin(i, j)) * sx;
    let haut = coin(i, j + 1) + (coin(i + 1, j + 1) - coin(i, j + 1)) * sx;
    bas + (haut - bas) * sy
}

pub(crate) fn fbm(u: f32, v: f32, cases: i64, octaves: u32, graine: u64) -> f32 {
    let (mut somme, mut amp, mut total) = (0.0, 1.0, 0.0);
    for o in 0..octaves {
        somme += bruit(u, v, cases << o, graine + u64::from(o)) * amp;
        total += amp;
        amp *= 0.55;
    }
    somme / total
}

pub(crate) fn mixer(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
}

/// La tuile en cours : hauteur (en texels) et couleur linéaire. On n'y écrit que ce qui dépasse l'existant.
struct Toile {
    n: usize,
    h: Vec<f32>,
    c: Vec<[f32; 3]>,
}

impl Toile {
    /// Fond : hauteur et couleur de chaque texel selon sa position en tuiles.
    fn fond(n: usize, f: impl Fn(f32, f32) -> (f32, [f32; 3])) -> Self {
        let mut t = Self {
            n,
            h: Vec::with_capacity(n * n),
            c: Vec::with_capacity(n * n),
        };
        for j in 0..n {
            for i in 0..n {
                let (h, c) = f(i as f32 / n as f32, j as f32 / n as f32);
                t.h.push(h);
                t.c.push(c);
            }
        }
        t
    }

    fn poser(&mut self, x: i64, y: i64, h: f32, c: [f32; 3]) {
        let n = self.n as i64;
        let k = (y.rem_euclid(n) * n + x.rem_euclid(n)) as usize;
        if h > self.h[k] {
            self.h[k] = h;
            self.c[k] = c;
        }
    }

    /// Un brin couché puis relevé : de `p`, cap `a`, longueur et largeur en texels, hauteur du pied à la pointe,
    /// courbure (rad). Nervure claire, bords sombres, pied à l'ombre.
    #[allow(clippy::too_many_arguments)]
    fn brin(
        &mut self,
        p: [f32; 2],
        a: f32,
        long: f32,
        large: f32,
        h: [f32; 2],
        courbe: f32,
        c: [f32; 3],
    ) {
        let pas = long.ceil().max(2.0) as usize;
        let (mut x, mut y) = (p[0], p[1]);
        for s in 0..pas {
            let t = s as f32 / pas as f32;
            let cap = a + courbe * t;
            let (dx, dy) = (cap.cos(), cap.sin());
            let demi = large * 0.5 * (1.0 - t * t).max(0.15);
            let z = h[0] + (h[1] - h[0]) * (1.0 - (1.0 - t) * (1.0 - t));
            let mut e = -demi;
            while e <= demi {
                let q = if demi > 0.0 { (e / demi).abs() } else { 0.0 };
                let jour = (0.55 + 0.55 * t.sqrt()) * (1.12 - 0.34 * q);
                self.poser(
                    (x - dy * e).round() as i64,
                    (y + dx * e).round() as i64,
                    z - q * large * 0.25,
                    c.map(|v| v * jour),
                );
                e += 0.7;
            }
            x += dx;
            y += dy;
        }
    }

    /// Un caillou au contour irrégulier. `plat` : 0 bombé, 1 à dessus plat (granulat roulé dans l'enrobé).
    #[allow(clippy::too_many_arguments)]
    fn caillou(
        &mut self,
        p: [f32; 2],
        r: f32,
        base: f32,
        relief: f32,
        plat: f32,
        irreg: f32,
        c: [f32; 3],
        g: &mut Hasard,
    ) {
        let lobes: [f32; 8] = std::array::from_fn(|_| 1.0 + irreg * (g.un() - 0.5) * 2.0);
        let grain = g.suivant();
        let portee = (r * (1.0 + irreg)).ceil() as i64;
        let (cx, cy) = (p[0].round() as i64, p[1].round() as i64);
        for dy in -portee..=portee {
            for dx in -portee..=portee {
                let (fx, fy) = (dx as f32, dy as f32);
                let tour = (fy.atan2(fx) / std::f32::consts::TAU).rem_euclid(1.0) * 8.0;
                let (i, f) = (tour as usize % 8, tour.fract());
                let bord = r * (lobes[i] + (lobes[(i + 1) % 8] - lobes[i]) * f);
                let d = (fx * fx + fy * fy).sqrt() / bord.max(0.5);
                if d >= 1.0 {
                    continue;
                }
                let dome = (1.0 - d * d).sqrt();
                let table = ((1.0 - d) * 3.5).min(1.0);
                let z = base + relief * (dome + (table - dome) * plat);
                let k = melange(grain ^ ((dx as u64) << 32 | (dy as u64 & 0xffff_ffff))) >> 40;
                // Le bas des flancs d'un caillou bombé voit moins de ciel que son sommet.
                let volume = 1.0 - (1.0 - plat) * 0.35 * (1.0 - dome);
                let mouche = (0.82 + 0.36 * (k as f32 / (1u64 << 24) as f32)) * volume;
                self.poser(cx + dx, cy + dy, z, c.map(|v| v * mouche));
            }
        }
    }

    /// Ombre des creux (bakée dans la couleur), normale tirée du relief, hauteur en alpha.
    fn finir(self, pente: f32, creux: f32) -> Matiere {
        let n = self.n;
        let flou = flou_periodique(&self.h, n, (n / 160).max(2));
        let (bas, haut) = self
            .h
            .iter()
            .fold((f32::MAX, f32::MIN), |(a, b), &v| (a.min(v), b.max(v)));
        let etendue = (haut - bas).max(1e-3);
        let mut couleur = Vec::with_capacity(n * n * 4);
        let mut relief = Vec::with_capacity(n * n * 4);
        for j in 0..n {
            for i in 0..n {
                let k = j * n + i;
                let ombre = (1.0 + creux * (self.h[k] - flou[k]) / etendue).clamp(0.45, 1.12);
                for v in self.c[k] {
                    couleur.push(vers_srgb(v * ombre));
                }
                couleur.push(255);
                let h = |a: usize, b: usize| self.h[(b % n) * n + a % n];
                let dx = (h(i + 1, j) - h(i + n - 1, j)) * 0.5 * pente;
                let dr = (h(i, j + 1) - h(i, j + n - 1)) * 0.5 * pente;
                // OpenGL : +y vers le haut de l'image, donc la dérivée selon les lignes garde son signe.
                let l = (dx * dx + dr * dr + 1.0).sqrt();
                for v in [-dx / l, dr / l, 1.0 / l] {
                    relief.push(((v * 0.5 + 0.5) * 255.0).round() as u8);
                }
                relief.push(((self.h[k] - bas) / etendue * 255.0).round() as u8);
            }
        }
        Matiere { n, couleur, relief }
    }
}

fn flou_periodique(h: &[f32], n: usize, r: usize) -> Vec<f32> {
    let mut a = h.to_vec();
    for axe in 0..2 {
        let source = a.clone();
        for ligne in 0..n {
            let lire = |k: usize| {
                let k = k % n;
                source[if axe == 0 {
                    ligne * n + k
                } else {
                    k * n + ligne
                }]
            };
            let mut s: f32 = (0..=2 * r).map(|d| lire(n + d - r)).sum();
            for k in 0..n {
                a[if axe == 0 {
                    ligne * n + k
                } else {
                    k * n + ligne
                }] = s / (2 * r + 1) as f32;
                s += lire(k + r + 1) - lire(n + k - r);
            }
        }
    }
    a
}

fn herbe(n: usize) -> Matiere {
    let mut g = Hasard(0x4845_5242);
    let terre = srgb(70, 58, 38);
    let mousse = srgb(78, 92, 38);
    let mut t = Toile::fond(n, |u, v| {
        let f = fbm(u, v, 6, 4, 11);
        (
            fbm(u, v, 40, 3, 12) * 3.0,
            mixer(terre, mousse, (f * 2.2 - 0.6).clamp(0.0, 1.0)),
        )
    });
    // Longueurs et largeurs en texels d'une tuile de 1024.
    let e = n as f32 / 1024.0;
    let position = |g: &mut Hasard| [g.un() * n as f32, g.un() * n as f32];
    // Chaumes morts, couchés.
    let pailles = [srgb(150, 130, 82), srgb(122, 102, 64), srgb(172, 156, 108)];
    for _ in 0..n * n / 110 {
        let p = position(&mut g);
        let (a, l) = (g.entre(0.0, std::f32::consts::TAU), g.entre(14.0, 40.0) * e);
        let c = g.parmi(&pailles);
        let z = g.entre(2.0, 6.0) * e;
        t.brin(p, a, l, 2.2 * e, [z, z + 2.0 * e], g.entre(-0.6, 0.6), c);
    }
    // Touffes : des brins qui rayonnent d'un même pied, plus sèches par endroits.
    let verts = [
        srgb(86, 116, 44),
        srgb(104, 134, 52),
        srgb(122, 144, 60),
        srgb(72, 102, 40),
        srgb(138, 152, 70),
    ];
    for _ in 0..n * n / 620 {
        let pied = position(&mut g);
        let sec = bruit(pied[0] / n as f32, pied[1] / n as f32, 5, 31);
        let c = g.parmi(&verts);
        let c = mixer(c, pailles[0], ((sec - 0.55) * 2.0).clamp(0.0, 0.7));
        let grand = g.entre(0.7, 1.25);
        for _ in 0..11 {
            let a = g.entre(0.0, std::f32::consts::TAU);
            let p = [
                pied[0] + g.entre(-5.0, 5.0) * e,
                pied[1] + g.entre(-5.0, 5.0) * e,
            ];
            let long = g.entre(16.0, 46.0) * grand * e;
            let ton = g.entre(0.85, 1.15);
            t.brin(
                p,
                a,
                long,
                g.entre(2.6, 4.6) * e,
                [g.entre(3.0, 9.0) * e, g.entre(12.0, 34.0) * grand * e],
                g.entre(-0.9, 0.9),
                c.map(|v| v * ton),
            );
        }
    }
    // Trèfles : trois folioles rondes, par plaques.
    let trefle = srgb(74, 122, 52);
    for _ in 0..n / 14 {
        let centre = position(&mut g);
        for _ in 0..g.entre(3.0, 14.0) as usize {
            let p = [
                centre[0] + g.entre(-34.0, 34.0) * e,
                centre[1] + g.entre(-34.0, 34.0) * e,
            ];
            let (a, r, z) = (
                g.entre(0.0, 2.0),
                g.entre(3.5, 5.5) * e,
                g.entre(16.0, 28.0) * e,
            );
            for k in 0..3 {
                let b = a + k as f32 * std::f32::consts::TAU / 3.0;
                let f = [p[0] + b.cos() * r, p[1] + b.sin() * r];
                t.caillou(f, r, z, 2.0 * e, 0.6, 0.1, trefle, &mut g);
            }
        }
    }
    t.finir(0.16 / e, 1.5)
}

fn terre(n: usize) -> Matiere {
    let mut g = Hasard(0x5445_5252);
    let (brune, claire) = (srgb(104, 80, 54), srgb(150, 124, 90));
    let mut t = Toile::fond(n, |u, v| {
        let f = fbm(u, v, 5, 5, 21);
        let fissure = (1.0 - (bruit(u, v, 14, 22) - 0.5).abs() * 14.0).max(0.0);
        (
            fbm(u, v, 24, 4, 23) * 14.0 - fissure * 6.0,
            mixer(brune, claire, (f * 2.4 - 0.7).clamp(0.0, 1.0)),
        )
    });
    let e = n as f32 / 1024.0;
    let mottes = [brune, claire, srgb(120, 94, 62), srgb(86, 66, 46)];
    let cailloux = [
        srgb(166, 156, 138),
        srgb(128, 118, 102),
        srgb(188, 176, 152),
    ];
    for (nombre, r, liste) in [
        (n / 2, [8.0, 22.0], &mottes[..]),
        (n * 6, [2.0, 7.0], &mottes[..]),
        (n * 2, [1.5, 5.0], &cailloux[..]),
    ] {
        for _ in 0..nombre {
            let p = [g.un() * n as f32, g.un() * n as f32];
            let r = g.entre(r[0], r[1]) * e;
            let c = g.parmi(liste);
            t.caillou(p, r, g.entre(3.0, 10.0) * e, r * 0.7, 0.2, 0.45, c, &mut g);
        }
    }
    t.finir(0.22 / e, 1.3)
}

fn enrobe(n: usize) -> Matiere {
    let mut g = Hasard(0x454E_524F);
    let liant = srgb(70, 70, 72);
    let mut t = Toile::fond(n, |u, v| {
        let f = fbm(u, v, 180, 2, 41);
        (f * 4.0, liant.map(|c| c * (0.6 + 0.8 * f)))
    });
    let e = n as f32 / 1024.0;
    let granulats = [
        srgb(92, 92, 94),
        srgb(104, 102, 100),
        srgb(80, 80, 83),
        srgb(118, 114, 107),
        srgb(96, 90, 86),
        srgb(132, 130, 124),
    ];
    for (nombre, r) in [(n * 12, [2.5, 6.5]), (n * 14, [1.2, 2.8])] {
        for _ in 0..nombre {
            let p = [g.un() * n as f32, g.un() * n as f32];
            let r = g.entre(r[0], r[1]) * e;
            let c = g.parmi(&granulats);
            t.caillou(p, r, g.entre(1.0, 3.0) * e, 3.0 * e, 0.92, 0.5, c, &mut g);
        }
    }
    t.finir(0.30 / e, 0.9)
}

fn gravier(n: usize) -> Matiere {
    let mut g = Hasard(0x4752_4156);
    let sable = srgb(158, 138, 108);
    let mut t = Toile::fond(n, |u, v| {
        let f = fbm(u, v, 160, 3, 51);
        (f * 5.0, sable.map(|c| c * (0.7 + 0.6 * f)))
    });
    let e = n as f32 / 1024.0;
    let pierres = [
        srgb(182, 170, 148),
        srgb(146, 134, 114),
        srgb(120, 112, 100),
        srgb(204, 196, 176),
        srgb(162, 132, 100),
        srgb(132, 130, 126),
    ];
    for (nombre, r) in [
        (n * 7, [2.0, 5.0]),
        (n * 2, [6.0, 12.0]),
        (n / 5, [13.0, 24.0]),
    ] {
        for _ in 0..nombre {
            let p = [g.un() * n as f32, g.un() * n as f32];
            let r = g.entre(r[0], r[1]) * e;
            let c = g.parmi(&pierres);
            t.caillou(p, r, g.entre(2.0, 6.0) * e, r * 0.75, 0.15, 0.4, c, &mut g);
        }
    }
    t.finir(0.24 / e, 1.4)
}

/// Profondeur des nervures de la tôle, rapportée à la largeur de la tuile.
pub const TOLE_PROFONDEUR: f32 = 0.032;

fn tole(n: usize) -> Matiere {
    let peinture = srgb(212, 214, 214);
    let salissure = srgb(150, 142, 128);
    let creux = TOLE_PROFONDEUR * n as f32;
    let t = Toile::fond(n, |u, v| {
        // Quatre nervures trapézoïdales par mètre.
        let x = (u * 4.0).fract();
        let profil = if x < 0.45 {
            0.0
        } else if x < 0.60 {
            (x - 0.45) / 0.15
        } else if x < 0.85 {
            1.0
        } else {
            (1.0 - x) / 0.15
        };
        // Coulures verticales, plus larges que hautes, et poussière par plaques.
        let coulure = (bruit(u * 8.0, v, 4, 61) - 0.55).max(0.0) * 1.6;
        let plaque = (fbm(u, v, 5, 4, 62) - 0.5).max(0.0) * 1.2;
        let mut c = mixer(peinture, salissure, (coulure + plaque).min(0.8));
        let grain = 0.95 + 0.10 * bruit(u, v, 256, 63);
        // Vis et rondelles sur le sommet des nervures, tous les demi-mètres.
        let (dx, dy) = ((x - 0.72) * 0.25, ((v * 2.0).fract() - 0.5) * 0.5);
        let vis = (dx * dx + dy * dy).sqrt();
        let mut h = profil * creux;
        if vis < 0.009 {
            h += 4.0 * n as f32 / 1024.0;
            c = if vis < 0.005 {
                srgb(92, 88, 84)
            } else {
                srgb(150, 148, 144)
            };
        }
        (h, c.map(|k| k * grain))
    });
    t.finir(1.0, 0.25)
}

/// Distance (en fraction de case) au bord le plus proche d'une case `[0, 1]`.
fn au_bord(x: f32) -> f32 {
    x.min(1.0 - x)
}

/// Nombre de 0 à 1 propre à la case `(i, j)`.
fn propre(i: i64, j: i64, graine: u64) -> f32 {
    (melange((i as u64) << 32 ^ j as u64 ^ graine << 48) >> 40) as f32 / (1u64 << 24) as f32
}

/// Maçonnerie : `rangs` assises par tuile, `par_rang` éléments en moyenne, joints de `joint` mètres en retrait de
/// `creux` mètres. `taille` fait varier la longueur des éléments (0 : identiques).
struct Appareil {
    cote: f32,
    rangs: i64,
    par_rang: i64,
    joint: f32,
    creux: f32,
    taille: f32,
    graine: u64,
}

impl Appareil {
    /// Au point `(u, v)` : part de joint (0 dans l'élément, 1 dans le mortier), nombre propre à l'élément, et position
    /// dans l'élément (0 à 1 dans les deux sens).
    fn lire(&self, u: f32, v: f32) -> (f32, f32, [f32; 2]) {
        let y = v * self.rangs as f32;
        let rang = y.floor() as i64;
        let fy = y - y.floor();
        let decale = 0.5 * (rang % 2) as f32 + self.taille * propre(rang, 7, self.graine);
        let x = u * self.par_rang as f32 + decale;
        let case = x.floor() as i64;
        // Frontières irrégulières : chaque joint montant se décale un peu, sauf pour des éléments calibrés.
        let bord = |k: i64| {
            k as f32
                + self.taille * (propre(rang, k.rem_euclid(self.par_rang), self.graine + 1) - 0.5)
        };
        let k = if x < bord(case) {
            case - 1
        } else if x >= bord(case + 1) {
            case + 1
        } else {
            case
        };
        let (a, b) = (bord(k), bord(k + 1));
        let fx = (x - a) / (b - a).max(1e-3);
        let metres_x = au_bord(fx.clamp(0.0, 1.0)) * (b - a) * self.cote / self.par_rang as f32;
        let metres_y = au_bord(fy) * self.cote / self.rangs as f32;
        let d = metres_x.min(metres_y);
        let j = 1.0 - ((d - self.joint * 0.35) / (self.joint * 0.3)).clamp(0.0, 1.0);
        (
            j,
            propre(rang, k.rem_euclid(self.par_rang), self.graine + 2),
            [fx, fy],
        )
    }
}

fn brique(n: usize) -> Matiere {
    let a = Appareil {
        cote: Genre::Brique.cote_m(),
        rangs: 16,
        par_rang: 5,
        joint: 0.012,
        creux: 0.006,
        taille: 0.0,
        graine: 71,
    };
    let texel = n as f32 / a.cote;
    let tons = [
        srgb(158, 78, 54),
        srgb(174, 94, 62),
        srgb(140, 66, 48),
        srgb(182, 112, 76),
        srgb(122, 62, 52),
        srgb(166, 86, 56),
    ];
    let t = Toile::fond(n, |u, v| {
        let (joint, id, _) = a.lire(u, v);
        let grain = bruit(u, v, 256, 72);
        let mouche = fbm(u, v, 40, 3, 73);
        let c = tons[(id * 6.0) as usize % 6].map(|k| k * (0.78 + 0.45 * mouche));
        let mortier = srgb(186, 176, 158).map(|k| k * (0.8 + 0.4 * grain));
        // Arêtes émoussées et face un peu gauche.
        let face = a.creux * texel * (1.0 + 0.25 * (mouche - 0.5)) + grain * 0.6;
        (
            face * (1.0 - joint) + grain * 0.8 * joint,
            mixer(c, mortier, joint),
        )
    });
    t.finir(1.0, 0.45)
}

fn pierre(n: usize) -> Matiere {
    let a = Appareil {
        cote: Genre::Pierre.cote_m(),
        rangs: 8,
        par_rang: 4,
        joint: 0.014,
        creux: 0.007,
        taille: 0.55,
        graine: 81,
    };
    let texel = n as f32 / a.cote;
    let t = Toile::fond(n, |u, v| {
        let (joint, id, [fx, fy]) = a.lire(u, v);
        let grain = bruit(u, v, 200, 82);
        let veine = fbm(u, v, 10, 4, 83);
        let base = mixer(srgb(202, 186, 148), srgb(224, 212, 178), id);
        let base = mixer(
            base,
            srgb(170, 156, 128),
            ((veine - 0.55) * 3.0).clamp(0.0, 1.0),
        );
        let mortier = srgb(196, 188, 170).map(|k| k * (0.85 + 0.3 * grain));
        // Pierre éclatée : le dessus ondule et penche un peu d'un bloc à l'autre.
        let penche = (id - 0.5) * (fx - 0.5) + (0.5 - id) * (fy - 0.5) * 0.6;
        let face = a.creux * texel + (fbm(u, v, 24, 3, 84) - 0.5) * 5.0 + penche * 3.0;
        (
            face * (1.0 - joint) + grain * joint,
            mixer(base.map(|k| k * (0.9 + 0.2 * grain)), mortier, joint),
        )
    });
    t.finir(1.0, 0.35)
}

/// Moellons en assises : des rangs à peu près horizontaux, de hauteurs inégales, faits de pierres de longueurs inégales,
/// parfois deux petites l'une sur l'autre ; joints à la chaux. Périodique dans les deux sens.
fn moellons(n: usize) -> Matiere {
    const RANGS: usize = 15;
    let cote = Genre::Moellons.cote_m();
    // Bords des assises : hauteurs tirées au sort puis ramenées au côté de l'image.
    let hauteurs: Vec<f32> = (0..RANGS)
        .map(|r| 0.62 + 0.76 * propre(r as i64, 0, 97))
        .collect();
    let total: f32 = hauteurs.iter().sum();
    let mut assises = vec![0.0f32];
    for h in &hauteurs {
        assises.push(assises[assises.len() - 1] + h * cote / total);
    }
    // Dans chaque assise : de 6 à 9 pierres, et un départ propre à l'assise pour que les joints se croisent.
    let pierres: Vec<(f32, Vec<f32>)> = (0..RANGS as i64)
        .map(|r| {
            let nb = 6 + (propre(r, 1, 98) * 4.0) as i64;
            let longueurs: Vec<f32> = (0..nb).map(|k| 0.5 + propre(r, k, 99)).collect();
            let total: f32 = longueurs.iter().sum();
            let mut x = vec![0.0f32];
            for l in &longueurs {
                x.push(x[x.len() - 1] + l * cote / total);
            }
            (propre(r, 2, 100) * cote, x)
        })
        .collect();
    let texel = n as f32 / cote;
    let t = Toile::fond(n, |u, v| {
        // Assises qui ondulent un peu, joints montants pas tout à fait droits.
        let y = (v * cote + (fbm(u, v, 7, 3, 106) - 0.5) * 0.06).rem_euclid(cote);
        let r = assises.partition_point(|&a| a <= y).clamp(1, RANGS) - 1;
        let (mut y0, mut y1) = (assises[r], assises[r + 1]);
        let (depart, x) = &pierres[r];
        let penche = (propre(r as i64, 3, 107) - 0.5) * 0.5;
        let xx = (u * cote - depart
            + penche * (y - 0.5 * (y0 + y1))
            + (fbm(u, v, 18, 3, 108) - 0.5) * 0.05)
            .rem_euclid(cote);
        let k = x.partition_point(|&a| a <= xx).clamp(1, x.len() - 1) - 1;
        let (i, mut j) = (k as i64, 2 * r as i64);
        // Une pierre sur cinq d'une assise haute est faite de deux petites.
        if y1 - y0 > 0.13 && propre(i, j, 109) > 0.8 {
            let milieu = y0 + (y1 - y0) * (0.4 + 0.2 * propre(i, j, 110));
            if y < milieu {
                y1 = milieu;
            } else {
                y0 = milieu;
                j += 1;
            }
        }
        // Distance au bord de la pierre, coins arrondis.
        let (dx, dy) = ((xx - x[k]).min(x[k + 1] - xx), (y - y0).min(y1 - y));
        const ROND: f32 = 0.035;
        let bord = if dx < ROND && dy < ROND {
            ROND - (ROND - dx).hypot(ROND - dy)
        } else {
            dx.min(dy)
        } + (fbm(u, v, 40, 2, 111) - 0.5) * 0.012;
        let joint = 1.0 - ((bord - 0.006) / 0.007).clamp(0.0, 1.0);
        let id = propre(i, j, 101);
        let autre = propre(i, j, 102);
        let grain = bruit(u, v, 210, 103);
        let veine = fbm(u, v, 12, 4, 104);
        let base = mixer(srgb(178, 160, 122), srgb(222, 208, 170), id);
        let base = mixer(
            base,
            srgb(158, 150, 134),
            ((autre - 0.72) * 3.0).clamp(0.0, 1.0),
        );
        let base = mixer(
            base,
            srgb(146, 128, 98),
            ((veine - 0.55) * 2.6).clamp(0.0, 1.0),
        );
        let mortier = srgb(190, 180, 156).map(|k| k * (0.82 + 0.36 * grain));
        // Chaque pierre bombe un peu, à sa façon.
        let bombe = (bord / 0.05).clamp(0.0, 1.0).sqrt();
        let face = (0.006 + 0.010 * autre) * texel * bombe + (fbm(u, v, 30, 3, 105) - 0.5) * 6.0;
        (
            face * (1.0 - joint) + grain * 1.2 * joint,
            mixer(base.map(|k| k * (0.86 + 0.28 * grain)), mortier, joint),
        )
    });
    t.finir(1.0, 0.45)
}

fn enduit(n: usize) -> Matiere {
    let t = Toile::fond(n, |u, v| {
        let grain = fbm(u, v, 90, 3, 91);
        let large = fbm(u, v, 4, 4, 92);
        let c = 0.80 * (0.90 + 0.18 * large) * (0.94 + 0.12 * grain);
        (grain * 2.6 + large * 1.5, [c, c * 0.995, c * 0.985])
    });
    t.finir(1.0, 0.18)
}

fn beton(n: usize) -> Matiere {
    let cote = Genre::Beton.cote_m();
    let texel = n as f32 / cote;
    let t = Toile::fond(n, |u, v| {
        let grain = bruit(u, v, 320, 95);
        let nuage = fbm(u, v, 5, 5, 96);
        // Coulures verticales sous les joints.
        let coulure = (bruit(u * 6.0, v, 4, 97) - 0.6).max(0.0) * 0.6;
        // Panneaux de 2,4 × 1,2 m et trous de banche tous les 0,6 m.
        let joint_v = au_bord((v * 2.0).fract()) * cote / 2.0;
        let joint_u = au_bord(u.fract()) * cote;
        let joint = 1.0 - ((joint_u.min(joint_v) - 0.002) / 0.006).clamp(0.0, 1.0);
        let trou = {
            let dx = ((u * 4.0).fract() - 0.5) * cote / 4.0;
            let dy = ((v * 4.0).fract() - 0.5) * cote / 4.0;
            1.0 - ((dx.hypot(dy) - 0.016) / 0.006).clamp(0.0, 1.0)
        };
        let bulle = (bruit(u, v, 180, 98) - 0.82).max(0.0) * 5.0;
        let c = 0.66 * (0.82 + 0.34 * nuage) * (0.94 + 0.12 * grain) * (1.0 - coulure);
        let h = grain * 0.8 - joint * 0.004 * texel - trou * 0.015 * texel - bulle * 2.0;
        let c = c * (1.0 - 0.35 * trou) * (1.0 - 0.25 * joint);
        (h, [c, c * 0.99, c * 0.96])
    });
    t.finir(1.0, 0.3)
}

/// Couverture : rangées qui se recouvrent, la pointe basse en relief (l'image a le faîtage en haut).
fn couverture(n: usize, genre: Genre, larges: i64, rangs: i64, epaisseur: f32) -> Matiere {
    let cote = genre.cote_m();
    let texel = n as f32 / cote;
    let ardoise = genre == Genre::Ardoise;
    let a = Appareil {
        cote,
        rangs,
        par_rang: larges,
        joint: if ardoise { 0.005 } else { 0.008 },
        creux: epaisseur,
        taille: if ardoise { 0.12 } else { 0.0 },
        graine: 101 + larges as u64,
    };
    let t = Toile::fond(n, |u, v| {
        let (_, id, [fx, fy]) = a.lire(u, v);
        let grain = bruit(u, v, 220, 102);
        let mousse = (fbm(u, v, 7, 4, 103) - 0.62).max(0.0) * 2.5;
        // Joint montant seulement : entre rangées, c'est le recouvrement qui fait l'ombre.
        let joint = 1.0
            - ((au_bord(fx.clamp(0.0, 1.0)) * cote / larges as f32 - 0.002) / 0.004)
                .clamp(0.0, 1.0);
        // La tuile descend en s'épaississant vers son bord bas (bas de l'image), puis retombe sur la suivante.
        let h = epaisseur * texel * fy.powf(0.7) * (1.0 - joint)
            + grain * if ardoise { 0.5 } else { 1.2 };
        let ombre = 1.0 - 0.45 * (1.0 - (fy / 0.16).min(1.0));
        let ton = if ardoise {
            0.62 + 0.3 * id
        } else {
            0.60 + 0.42 * id
        };
        let c = 0.95 * ton * (0.9 + 0.2 * grain) * ombre * (1.0 - 0.4 * joint);
        let c = mixer([c; 3], srgb(128, 132, 92), mousse.min(0.6));
        (h, c)
    });
    t.finir(1.0, 0.25)
}

/// Fabrique la matière `genre` en `n` × `n` texels (puissance de deux pour les textures du jeu).
pub fn synthetiser(genre: Genre, n: usize) -> Matiere {
    match genre {
        Genre::Herbe => herbe(n),
        Genre::Terre => terre(n),
        Genre::Enrobe => enrobe(n),
        Genre::Gravier => gravier(n),
        Genre::Tole => tole(n),
        Genre::Brique => brique(n),
        Genre::Pierre => pierre(n),
        Genre::Enduit => enduit(n),
        Genre::Beton => beton(n),
        Genre::Tuile => couverture(n, Genre::Tuile, 8, 12, 0.014),
        Genre::Ardoise => couverture(n, Genre::Ardoise, 6, 12, 0.007),
        Genre::Moellons => moellons(n),
    }
}

/// Les matières des bâtiments, dans l'ordre des couches du shader des façades : les quatre murs, les deux toits, puis les
/// moellons.
pub const BATI: [Genre; 7] = [
    Genre::Enduit,
    Genre::Brique,
    Genre::Pierre,
    Genre::Beton,
    Genre::Tuile,
    Genre::Ardoise,
    Genre::Moellons,
];

/// Les matières des bâtiments, chacune sur son fil.
pub fn du_bati(n: usize) -> [Matiere; 7] {
    std::thread::scope(|s| {
        BATI.map(|g| s.spawn(move || synthetiser(g, n)))
            .map(|t| t.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
    })
}

/// Les quatre matières du sol, chacune sur son fil.
pub fn toutes(n: usize) -> [Matiere; 4] {
    let genres = [Genre::Herbe, Genre::Terre, Genre::Enrobe, Genre::Gravier];
    std::thread::scope(|s| {
        genres
            .map(|g| s.spawn(move || synthetiser(g, n)))
            .map(|f| f.join().expect("une matière n'a pas pu être fabriquée"))
    })
}

#[cfg(test)]
mod tests_bati {
    use super::*;

    #[test]
    fn les_matieres_du_bati_se_raccordent_et_ont_du_relief() {
        for (g, m) in BATI.iter().zip(du_bati(128)) {
            assert_eq!(m.couleur.len(), 128 * 128 * 4, "{g:?}");
            // Le relief penche quelque part : la matière n'est pas plate.
            assert!(
                m.relief
                    .chunks(4)
                    .any(|p| p[0].abs_diff(128) > 12 || p[1].abs_diff(128) > 12),
                "{g:?} plat"
            );
        }
    }

    #[test]
    fn la_brique_a_des_joints_plus_clairs_et_en_retrait() {
        let m = synthetiser(Genre::Brique, 256);
        // Assises de 16 px : la ligne 0 est un joint, la ligne 8 le milieu des briques.
        let ligne = |j: usize| {
            (0..256).fold((0u32, 0u32), |(l, h), i| {
                let k = (j * 256 + i) * 4;
                (
                    l + u32::from(m.couleur[k + 1]),
                    h + u32::from(m.relief[k + 3]),
                )
            })
        };
        let (joint, brique) = (ligne(0), ligne(8));
        assert!(
            joint.0 > brique.0,
            "le mortier est plus clair que la brique"
        );
        assert!(joint.1 < brique.1, "le mortier est en retrait");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Couleur linéaire moyenne d'une matière.
    fn moyenne(m: &Matiere) -> [f32; 3] {
        let mut s = [0.0f64; 3];
        for p in m.couleur.as_chunks::<4>().0 {
            let c = srgb(p[0], p[1], p[2]);
            for (s, v) in s.iter_mut().zip(c) {
                *s += f64::from(v);
            }
        }
        s.map(|v| (v / (m.n * m.n) as f64) as f32)
    }

    #[test]
    fn les_matieres_sont_reproductibles_et_completes() {
        for m in toutes(128) {
            assert_eq!(m.couleur.len(), 128 * 128 * 4);
            assert_eq!(m.relief.len(), 128 * 128 * 4);
            let c = moyenne(&m);
            assert!(c.iter().all(|&v| v > 0.01 && v < 0.6), "{c:?}");
        }
        assert_eq!(synthetiser(Genre::Terre, 64), synthetiser(Genre::Terre, 64));
    }

    /// La tuile se répète : le bord droit doit continuer au bord gauche comme deux colonnes voisines.
    #[test]
    fn les_bords_se_raccordent() {
        let n = 256;
        for m in toutes(n) {
            let ecart = |a: usize, b: usize| {
                (0..n)
                    .map(|j| {
                        let (p, q) = ((j * n + a) * 4 + 1, (j * n + b) * 4 + 1);
                        u64::from(m.couleur[p].abs_diff(m.couleur[q]))
                    })
                    .sum::<u64>()
            };
            let au_milieu: u64 = (60..76).map(|i| ecart(i, i + 1)).sum::<u64>() / 16;
            assert!(
                ecart(n - 1, 0) < au_milieu * 2,
                "{} {au_milieu}",
                ecart(n - 1, 0)
            );
        }
    }

    #[test]
    fn l_herbe_est_verte_et_l_enrobe_gris() {
        let [herbe, _, enrobe, _] = toutes(128);
        let h = moyenne(&herbe);
        assert!(h[1] > h[0] && h[1] > 1.5 * h[2]);
        let [r, v, b] = moyenne(&enrobe);
        assert!((r - v).abs() < 0.02 && (v - b).abs() < 0.02);
    }

    #[test]
    fn la_tole_est_claire_et_ses_nervures_montent() {
        let m = synthetiser(Genre::Tole, 256);
        assert!(moyenne(&m).iter().all(|&v| v > 0.3));
        // La hauteur change en travers (x) des nervures, presque pas le long (y), vis exceptées.
        let h = |x: usize, y: usize| i32::from(m.relief[(y * 256 + x) * 4 + 3]);
        let le_long: i32 = (0..255).map(|y| (h(20, y + 1) - h(20, y)).abs()).sum();
        let en_travers: i32 = (0..255).map(|x| (h(x + 1, 20) - h(x, 20)).abs()).sum();
        assert!(en_travers > 4 * le_long.max(1), "{en_travers} {le_long}");
    }

    #[test]
    fn le_relief_a_des_normales_vers_le_haut() {
        let m = synthetiser(Genre::Gravier, 128);
        assert!(m.relief.as_chunks::<4>().0.iter().all(|p| p[2] > 127));
        // La hauteur en alpha couvre toute l'échelle.
        let h = m.relief.iter().skip(3).step_by(4);
        assert_eq!((h.clone().min(), h.max()), (Some(&0), Some(&255)));
    }
}
