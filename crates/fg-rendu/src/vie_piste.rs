//! La vie sur la piste : silhouettes humaines, remorques à planeur, voitures, pompe, caravane de départ et son petit
//! matériel, pneus qui lestent les bouts d'aile. Tout est fabriqué par le code, en couleurs de sommets.
//!
//! Les remorques, voitures et pompe d'un terrain viennent de sa fiche (positions relevées) ; le point de départ est un
//! habillage de club ordinaire, pas un relevé.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use fg_sim::fg_base::DVec3;
use std::f32::consts::TAU;

use crate::airfield_view::AirfieldProp;
use crate::{Clock, TerrainSeed};

const BLANC: [f32; 3] = [0.86, 0.87, 0.88];
const NOIR: [f32; 3] = [0.018, 0.019, 0.022];
const ACIER: [f32; 3] = [0.30, 0.31, 0.33];
const PEAU: [f32; 3] = [0.55, 0.31, 0.21];

/// Maillage à couleurs de sommets (couleurs linéaires).
#[derive(Default)]
pub struct Atelier {
    p: Vec<[f32; 3]>,
    n: Vec<[f32; 3]>,
    c: Vec<[f32; 4]>,
    i: Vec<u32>,
}

/// Anneau en « superellipse » autour de `centre`, dans le plan (`u`, `v`) : `e` = 2 donne une ellipse, plus grand
/// un rectangle aux angles arrondis.
fn anneau(centre: Vec3, u: Vec3, v: Vec3, e: f32, n: usize) -> Vec<Vec3> {
    (0..n)
        .map(|k| {
            let (s, c) = (TAU * k as f32 / n as f32).sin_cos();
            let p = |x: f32| x.signum() * x.abs().powf(2.0 / e);
            centre + u * p(c) + v * p(s)
        })
        .collect()
}

impl Atelier {
    fn sommet(&mut self, p: Vec3, n: Vec3, couleur: [f32; 3]) -> u32 {
        self.p.push(p.to_array());
        self.n.push(n.to_array());
        self.c.push([couleur[0], couleur[1], couleur[2], 1.0]);
        self.p.len() as u32 - 1
    }

    /// Relie des anneaux de même taille (flancs lissés), avec ou sans fonds plats.
    pub fn balayage(&mut self, anneaux: &[Vec<Vec3>], couleur: [f32; 3], fonds: bool) {
        let n = anneaux[0].len();
        let m = anneaux.len();
        let milieu: Vec3 = anneaux.iter().flatten().sum::<Vec3>() / (n * m) as f32;
        let mut faces = Vec::with_capacity(2 * n * (m - 1));
        for k in 0..m - 1 {
            for j in 0..n {
                let (a, b) = (k * n + j, k * n + (j + 1) % n);
                faces.push([a, b, b + n]);
                faces.push([a, b + n, a + n]);
            }
        }
        let at = |x: usize| anneaux[x / n][x % n];
        let volume: f32 = faces
            .iter()
            .map(|f| (at(f[0]) - milieu).dot((at(f[1]) - milieu).cross(at(f[2]) - milieu)))
            .sum();
        let sens = if volume < 0.0 { -1.0 } else { 1.0 };
        let mut normales = vec![Vec3::ZERO; n * m];
        for f in &faces {
            let nf = (at(f[1]) - at(f[0])).cross(at(f[2]) - at(f[0])) * sens;
            for &x in f {
                normales[x] += nf;
            }
        }
        let base = self.p.len() as u32;
        for (x, normale) in normales.iter().enumerate() {
            self.sommet(at(x), normale.normalize_or(Vec3::Y), couleur);
        }
        for f in faces {
            let [a, b, c] = f.map(|x| base + x as u32);
            let (b, c) = if sens < 0.0 { (c, b) } else { (b, c) };
            self.i.extend([a, b, c]);
        }
        if fonds {
            for (k, voisin) in [(0, 1), (m - 1, m - 2)] {
                let centre: Vec3 = anneaux[k].iter().sum::<Vec3>() / n as f32;
                let autre: Vec3 = anneaux[voisin].iter().sum::<Vec3>() / n as f32;
                let dehors = (centre - autre).normalize_or(Vec3::Y);
                let o = self.sommet(centre, dehors, couleur);
                for &p in &anneaux[k] {
                    self.sommet(p, dehors, couleur);
                }
                for j in 0..n {
                    let (a, b) = (o + 1 + j as u32, o + 1 + ((j + 1) % n) as u32);
                    let (pa, pb) = (anneaux[k][j], anneaux[k][(j + 1) % n]);
                    if (pa - centre).cross(pb - centre).dot(dehors) >= 0.0 {
                        self.i.extend([o, a, b]);
                    } else {
                        self.i.extend([o, b, a]);
                    }
                }
            }
        }
    }

    /// Pavé aux faces planes : centre, demi-côtés, orientation.
    pub fn pave(&mut self, centre: Vec3, demi: Vec3, tour: Quat, couleur: [f32; 3]) {
        let axes = [tour * Vec3::X, tour * Vec3::Y, tour * Vec3::Z];
        let d = [demi.x, demi.y, demi.z];
        for a in 0..3 {
            let (b, c) = ((a + 1) % 3, (a + 2) % 3);
            for s in [-1.0f32, 1.0] {
                let n = axes[a] * s;
                let o = centre + n * d[a];
                let (u, v) = (axes[b] * d[b] * s, axes[c] * d[c]);
                let base = self.p.len() as u32;
                for p in [o - u - v, o + u - v, o + u + v, o - u + v] {
                    self.sommet(p, n, couleur);
                }
                self.i
                    .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
            }
        }
    }

    /// Tube rond de `a` à `b`, de rayon `ra` puis `rb`, fermé.
    pub fn tube(&mut self, a: Vec3, b: Vec3, ra: f32, rb: f32, couleur: [f32; 3]) {
        let axe = (b - a).normalize_or(Vec3::Y);
        let u = axe.any_orthonormal_vector();
        let v = axe.cross(u);
        let cote = if ra.max(rb) > 0.15 { 14 } else { 8 };
        self.balayage(
            &[
                anneau(a, u * ra, v * ra, 2.0, cote),
                anneau(b, u * rb, v * rb, 2.0, cote),
            ],
            couleur,
            true,
        );
    }

    /// Ellipsoïde de demi-axes `r`.
    pub fn boule(&mut self, c: Vec3, r: Vec3, couleur: [f32; 3]) {
        let anneaux: Vec<_> = [-1.0f32, -0.82, -0.45, 0.0, 0.45, 0.82, 1.0]
            .iter()
            .map(|&h| {
                let k = (1.0 - h * h).max(0.02).sqrt();
                anneau(
                    c + Vec3::Y * h * r.y,
                    Vec3::X * r.x * k,
                    Vec3::Z * r.z * k,
                    2.0,
                    10,
                )
            })
            .collect();
        self.balayage(&anneaux, couleur, true);
    }

    /// Pneu couché à plat.
    pub fn pneu(&mut self, c: Vec3, rayon: f32, boudin: f32, couleur: [f32; 3]) {
        let anneaux: Vec<_> = (0..=14)
            .map(|k| {
                let (s, co) = (TAU * k as f32 / 14.0).sin_cos();
                let dehors = Vec3::new(co, 0.0, s);
                anneau(
                    c + dehors * rayon,
                    dehors * boudin,
                    Vec3::Y * boudin,
                    2.0,
                    8,
                )
            })
            .collect();
        self.balayage(&anneaux, couleur, false);
    }

    /// Roue debout, d'axe X : pneu, jante et moyeu.
    pub fn roue(&mut self, c: Vec3, rayon: f32, large: f32) {
        let x = Vec3::X * (large * 0.5);
        self.tube(c - x, c + x, rayon, rayon, NOIR);
        self.tube(
            c - x * 1.06,
            c + x * 1.06,
            rayon * 0.55,
            rayon * 0.55,
            ACIER,
        );
    }

    /// Ajoute `autre`, tourné puis déplacé.
    pub fn ajouter(&mut self, autre: &Atelier, pos: Vec3, tour: Quat) {
        let base = self.p.len() as u32;
        self.p.extend(
            autre
                .p
                .iter()
                .map(|&p| (tour * Vec3::from(p) + pos).to_array()),
        );
        self.n
            .extend(autre.n.iter().map(|&n| (tour * Vec3::from(n)).to_array()));
        self.c.extend_from_slice(&autre.c);
        self.i.extend(autre.i.iter().map(|&i| i + base));
    }

    pub fn maillage(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.p)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.n)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.c)
        .with_inserted_indices(Indices::U32(self.i))
    }
}

// ---------------------------------------------------------------- Silhouettes

/// Tenue d'une personne (couleurs linéaires).
#[derive(Clone, Copy)]
pub struct Tenue {
    pub haut: [f32; 3],
    pub bas: [f32; 3],
    pub cheveux: [f32; 3],
    pub casquette: Option<[f32; 3]>,
}

/// Longueurs des segments (m), accordées aux articulations de l'équipage.
pub const CUISSE: f32 = 0.42;
pub const TIBIA: f32 = 0.40;
pub const BRAS: f32 = 0.30;
pub const AVANT_BRAS: f32 = 0.28;
pub const HANCHE_Y: f32 = 0.84;
pub const TORSE_Y: f32 = 1.15;

/// Section ronde d'un membre suivant Y : liste de (hauteur, largeur, profondeur).
fn membre(a: &mut Atelier, profil: &[(f32, f32, f32)], couleur: [f32; 3]) {
    let anneaux: Vec<_> = profil
        .iter()
        .map(|&(y, l, p)| anneau(Vec3::Y * y, Vec3::X * l, Vec3::Z * p, 2.4, 10))
        .collect();
    a.balayage(&anneaux, couleur, true);
}

/// Buste, centré à [`TORSE_Y`] : bassin, taille, poitrine, épaules et cou.
pub fn torse(t: Tenue) -> Atelier {
    let mut a = Atelier::default();
    membre(
        &mut a,
        &[
            (-0.37, 0.11, 0.08),
            (-0.30, 0.165, 0.11),
            (-0.19, 0.150, 0.102),
        ],
        t.bas,
    );
    membre(
        &mut a,
        &[
            (-0.20, 0.158, 0.110),
            (-0.09, 0.150, 0.104),
            (0.08, 0.172, 0.122),
            (0.21, 0.205, 0.122),
            (0.29, 0.208, 0.104),
            (0.34, 0.135, 0.085),
            (0.37, 0.065, 0.062),
        ],
        t.haut,
    );
    membre(&mut a, &[(0.35, 0.050, 0.050), (0.45, 0.047, 0.047)], PEAU);
    a
}

/// Tête centrée sur l'origine, regard vers -Z.
pub fn tete(t: Tenue) -> Atelier {
    let mut a = Atelier::default();
    a.boule(Vec3::ZERO, Vec3::new(0.084, 0.112, 0.098), PEAU);
    a.boule(
        Vec3::new(0.0, -0.008, -0.094),
        Vec3::new(0.016, 0.026, 0.02),
        PEAU,
    );
    match t.casquette {
        Some(c) => {
            a.boule(
                Vec3::new(0.0, 0.052, 0.006),
                Vec3::new(0.092, 0.075, 0.104),
                c,
            );
            a.pave(
                Vec3::new(0.0, 0.066, -0.115),
                Vec3::new(0.055, 0.006, 0.05),
                Quat::from_rotation_x(-0.12),
                c,
            );
            a.boule(
                Vec3::new(0.0, 0.0, 0.045),
                Vec3::new(0.088, 0.085, 0.066),
                t.cheveux,
            );
        }
        None => a.boule(
            Vec3::new(0.0, 0.035, 0.022),
            Vec3::new(0.094, 0.098, 0.096),
            t.cheveux,
        ),
    }
    a
}

/// Cuisse centrée sur son milieu.
pub fn cuisse(t: Tenue) -> Atelier {
    let mut a = Atelier::default();
    let h = CUISSE * 0.5;
    membre(
        &mut a,
        &[
            (-h - 0.02, 0.055, 0.058),
            (0.0, 0.072, 0.075),
            (h, 0.085, 0.088),
        ],
        t.bas,
    );
    a
}

/// Jambe et chaussure, centrées sur le milieu du tibia.
pub fn tibia(t: Tenue) -> Atelier {
    let mut a = Atelier::default();
    let h = TIBIA * 0.5;
    membre(
        &mut a,
        &[
            (-h, 0.045, 0.048),
            (-0.04, 0.052, 0.056),
            (0.09, 0.062, 0.068),
            (h + 0.02, 0.054, 0.056),
        ],
        t.bas,
    );
    let pied: Vec<_> = [
        (0.062f32, 0.042f32, 0.040f32),
        (0.02, 0.056, 0.048),
        (-0.11, 0.054, 0.038),
        (-0.17, 0.040, 0.022),
    ]
    .iter()
    .map(|&(z, l, haut)| {
        anneau(
            Vec3::new(0.0, -h - 0.02 + haut, z),
            Vec3::X * l,
            Vec3::Y * haut,
            3.0,
            10,
        )
    })
    .collect();
    a.balayage(&pied, NOIR, true);
    a
}

/// Haut du bras centré sur son milieu.
pub fn bras(t: Tenue) -> Atelier {
    let mut a = Atelier::default();
    let h = BRAS * 0.5;
    membre(
        &mut a,
        &[
            (-h - 0.01, 0.040, 0.042),
            (0.04, 0.047, 0.050),
            (h, 0.058, 0.060),
            (h + 0.035, 0.035, 0.040),
        ],
        t.haut,
    );
    a
}

/// Avant-bras et main, centrés sur le milieu de l'avant-bras.
pub fn avant_bras(t: Tenue) -> Atelier {
    let mut a = Atelier::default();
    let h = AVANT_BRAS * 0.5;
    membre(
        &mut a,
        &[(-h, 0.028, 0.030), (0.03, 0.037, 0.040), (h, 0.041, 0.043)],
        t.haut,
    );
    a.boule(
        Vec3::new(0.0, -h - 0.055, 0.0),
        Vec3::new(0.024, 0.062, 0.043),
        PEAU,
    );
    a
}

/// Attitude d'une personne debout : angles (épaule, coude, écart) de chaque bras et tour de tête.
#[derive(Clone, Copy)]
struct Posture {
    droit: (f32, f32, f32),
    gauche: (f32, f32, f32),
    tete: f32,
}

const POSTURES: [Posture; 5] = [
    // Bras le long du corps.
    Posture {
        droit: (0.05, 0.12, 0.10),
        gauche: (-0.04, 0.18, 0.10),
        tete: 0.2,
    },
    // Mains sur les hanches.
    Posture {
        droit: (-0.45, 1.5, 0.55),
        gauche: (-0.45, 1.5, 0.55),
        tete: -0.3,
    },
    // Bras croisés.
    Posture {
        droit: (0.25, 1.7, -0.12),
        gauche: (0.30, 1.6, -0.12),
        tete: 0.1,
    },
    // Montre quelque chose dans le ciel.
    Posture {
        droit: (2.0, 0.15, 0.15),
        gauche: (0.0, 0.15, 0.10),
        tete: 0.0,
    },
    // Main en visière.
    Posture {
        droit: (1.35, 2.1, 0.45),
        gauche: (0.0, 0.2, 0.12),
        tete: 0.0,
    },
];

/// Personne entière, pieds à l'origine, regard vers -Z.
fn personne(t: Tenue, posture: usize) -> Atelier {
    let pose = POSTURES[posture % POSTURES.len()];
    let mut a = Atelier::default();
    let buste = Vec3::Y * TORSE_Y;
    a.ajouter(&torse(t), buste, Quat::IDENTITY);
    a.ajouter(
        &tete(t),
        buste + Vec3::Y * 0.52,
        Quat::from_rotation_y(pose.tete),
    );
    for (cote, (epaule, coude, ecart)) in [(1.0f32, pose.droit), (-1.0, pose.gauche)] {
        let o = buste + Vec3::new(0.232 * cote, 0.26, 0.0);
        let r1 = Quat::from_rotation_z(cote * ecart) * Quat::from_rotation_x(epaule);
        a.ajouter(&bras(t), o + r1 * (Vec3::NEG_Y * BRAS * 0.5), r1);
        let c = o + r1 * (Vec3::NEG_Y * BRAS);
        // Le coude plie vers l'avant ; les mains sur les hanches ou croisées reviennent vers le corps.
        let r2 =
            r1 * Quat::from_rotation_z(if coude > 1.0 {
                -cote * ecart * 2.0
            } else {
                0.0
            }) * Quat::from_rotation_x(coude);
        a.ajouter(
            &avant_bras(t),
            c + r2 * (Vec3::NEG_Y * AVANT_BRAS * 0.5),
            r2,
        );
    }
    for cote in [-1.0f32, 1.0] {
        let h = Vec3::new(0.095 * cote, HANCHE_Y, 0.0);
        a.ajouter(&cuisse(t), h - Vec3::Y * CUISSE * 0.5, Quat::IDENTITY);
        a.ajouter(
            &tibia(t),
            h - Vec3::Y * (CUISSE + TIBIA * 0.5),
            Quat::from_rotation_y(cote * -0.12),
        );
    }
    a
}

const TENUES: [Tenue; 6] = [
    Tenue {
        haut: [0.03, 0.07, 0.20],
        bas: [0.02, 0.025, 0.04],
        cheveux: [0.04, 0.022, 0.01],
        casquette: Some([0.75, 0.75, 0.72]),
    },
    Tenue {
        haut: [0.30, 0.03, 0.02],
        bas: [0.10, 0.08, 0.05],
        cheveux: [0.22, 0.14, 0.05],
        casquette: None,
    },
    Tenue {
        haut: [0.65, 0.66, 0.68],
        bas: [0.03, 0.06, 0.12],
        cheveux: [0.012, 0.01, 0.01],
        casquette: Some([0.02, 0.05, 0.16]),
    },
    Tenue {
        haut: [0.04, 0.13, 0.07],
        bas: [0.16, 0.13, 0.08],
        cheveux: [0.30, 0.29, 0.27],
        casquette: None,
    },
    Tenue {
        haut: [0.85, 0.33, 0.02],
        bas: [0.02, 0.025, 0.04],
        cheveux: [0.06, 0.03, 0.012],
        casquette: Some([0.60, 0.05, 0.02]),
    },
    Tenue {
        haut: [0.07, 0.07, 0.08],
        bas: [0.05, 0.09, 0.17],
        cheveux: [0.10, 0.055, 0.02],
        casquette: None,
    },
];

// ---------------------------------------------------------------- Matériel

/// Remorque à planeur fermée, de `long` mètres, attelage vers -Z, roues au sol à y = 0.
pub fn remorque(long: f32) -> Atelier {
    let mut a = Atelier::default();
    let h = long * 0.5;
    let coque: Vec<_> = [
        (-h, 0.30f32, 0.34f32, 1.02f32),
        (-h + 0.45, 0.56, 0.62, 1.10),
        (-h + 1.3, 0.72, 0.76, 1.19),
        (h - 0.25, 0.72, 0.76, 1.19),
        (h, 0.66, 0.70, 1.19),
    ]
    .iter()
    .map(|&(z, l, haut, y)| anneau(Vec3::new(0.0, y, z), Vec3::X * l, Vec3::Y * haut, 4.0, 20))
    .collect();
    a.balayage(&coque, BLANC, true);
    for s in [-1.0f32, 1.0] {
        a.pave(
            Vec3::new(s * 0.722, 1.02, 0.45),
            Vec3::new(0.004, 0.035, h - 1.0),
            Quat::IDENTITY,
            [0.03, 0.08, 0.22],
        );
        a.roue(Vec3::new(s * 0.80, 0.29, 0.5), 0.29, 0.19);
        a.pave(
            Vec3::new(s * 0.80, 0.63, 0.5),
            Vec3::new(0.13, 0.025, 0.38),
            Quat::IDENTITY,
            NOIR,
        );
        a.pave(
            Vec3::new(s * 0.45, 0.62, h + 0.012),
            Vec3::new(0.09, 0.05, 0.012),
            Quat::IDENTITY,
            [0.5, 0.01, 0.01],
        );
    }
    let boule = Vec3::new(0.0, 0.42, -h - 1.0);
    for s in [-1.0f32, 1.0] {
        a.tube(
            Vec3::new(s * 0.45, 0.46, -h + 0.7),
            boule,
            0.028,
            0.028,
            ACIER,
        );
    }
    a.tube(
        boule + Vec3::Z * 0.35,
        boule - Vec3::Y * 0.30,
        0.025,
        0.025,
        ACIER,
    );
    a.roue(boule + Vec3::new(0.0, -0.30, 0.0), 0.12, 0.07);
    a
}

/// Voiture compacte, avant vers -Z : (carrosserie et roues, vitrage).
pub fn voiture(peinture: [f32; 3]) -> (Atelier, Atelier) {
    let mut a = Atelier::default();
    let mut vitres = Atelier::default();
    let coupes = |liste: &[(f32, f32, f32, f32)], e: f32| -> Vec<Vec<Vec3>> {
        liste
            .iter()
            .map(|&(z, l, bas, haut)| {
                anneau(
                    Vec3::new(0.0, (bas + haut) * 0.5, z),
                    Vec3::X * l,
                    Vec3::Y * ((haut - bas) * 0.5),
                    e,
                    20,
                )
            })
            .collect()
    };
    a.balayage(
        &coupes(
            &[
                (-2.08, 0.66, 0.42, 0.66),
                (-1.95, 0.83, 0.33, 0.76),
                (-1.00, 0.89, 0.30, 0.93),
                (1.75, 0.89, 0.31, 0.98),
                (2.06, 0.80, 0.40, 0.92),
            ],
            5.0,
        ),
        peinture,
        true,
    );
    vitres.balayage(
        &coupes(
            &[
                (-1.02, 0.74, 0.86, 0.95),
                (-0.38, 0.74, 0.88, 1.44),
                (1.25, 0.74, 0.90, 1.47),
                (1.98, 0.70, 0.88, 1.02),
            ],
            4.0,
        ),
        [0.0, 0.0, 0.0],
        true,
    );
    // Pavillon et montants par-dessus le vitrage.
    a.balayage(
        &coupes(
            &[
                (-0.42, 0.70, 1.40, 1.48),
                (0.10, 0.73, 1.44, 1.54),
                (1.30, 0.71, 1.43, 1.52),
            ],
            4.0,
        ),
        peinture,
        true,
    );
    for s in [-1.0f32, 1.0] {
        a.tube(
            Vec3::new(s * 0.745, 0.92, 0.42),
            Vec3::new(s * 0.72, 1.46, 0.42),
            0.04,
            0.035,
            NOIR,
        );
        for z in [-1.32f32, 1.32] {
            a.roue(Vec3::new(s * 0.82, 0.32, z), 0.32, 0.22);
        }
        a.pave(
            Vec3::new(s * 0.52, 0.66, -2.075),
            Vec3::new(0.14, 0.055, 0.02),
            Quat::IDENTITY,
            [0.85, 0.85, 0.78],
        );
        a.pave(
            Vec3::new(s * 0.58, 0.78, 2.055),
            Vec3::new(0.10, 0.09, 0.02),
            Quat::IDENTITY,
            [0.45, 0.01, 0.01],
        );
        a.pave(
            Vec3::new(s * 0.90, 1.00, -0.82),
            Vec3::new(0.07, 0.055, 0.045),
            Quat::IDENTITY,
            peinture,
        );
    }
    for z in [-2.07f32, 2.05] {
        a.pave(
            Vec3::new(0.0, 0.42, z),
            Vec3::new(0.72, 0.07, 0.04),
            Quat::IDENTITY,
            NOIR,
        );
    }
    (a, vitres)
}

/// Pompe d'avitaillement et son flexible.
fn pompe() -> Atelier {
    let mut a = Atelier::default();
    let t = Quat::IDENTITY;
    a.pave(
        Vec3::new(0.0, 0.08, 0.0),
        Vec3::new(0.75, 0.08, 0.5),
        t,
        ACIER,
    );
    a.pave(
        Vec3::new(0.0, 0.91, 0.0),
        Vec3::new(0.48, 0.75, 0.28),
        t,
        BLANC,
    );
    a.pave(
        Vec3::new(0.0, 1.45, 0.0),
        Vec3::new(0.50, 0.14, 0.30),
        t,
        [0.55, 0.02, 0.015],
    );
    a.pave(
        Vec3::new(0.0, 1.08, -0.285),
        Vec3::new(0.24, 0.12, 0.008),
        t,
        NOIR,
    );
    let points = [
        Vec3::new(0.50, 1.05, 0.0),
        Vec3::new(0.68, 0.55, -0.05),
        Vec3::new(0.82, 0.22, -0.30),
        Vec3::new(0.62, 0.19, -0.55),
        Vec3::new(0.52, 0.92, -0.20),
    ];
    for p in points.windows(2) {
        a.tube(p[0], p[1], 0.028, 0.028, NOIR);
    }
    a
}

/// Caravane de départ, porte côté +X : (caisse, vitrage).
fn caravane() -> (Atelier, Atelier) {
    let mut a = Atelier::default();
    let mut vitres = Atelier::default();
    let caisse: Vec<_> = [
        (-1.95f32, 0.80f32, 0.62f32, 1.42f32),
        (-1.70, 1.00, 0.88, 1.46),
        (1.60, 1.00, 0.88, 1.46),
        (1.92, 0.86, 0.72, 1.46),
    ]
    .iter()
    .map(|&(z, l, h, y)| anneau(Vec3::new(0.0, y, z), Vec3::X * l, Vec3::Y * h, 5.0, 24))
    .collect();
    a.balayage(&caisse, [0.78, 0.77, 0.71], true);
    let t = Quat::IDENTITY;
    a.pave(
        Vec3::new(1.0, 1.32, 0.95),
        Vec3::new(0.008, 0.72, 0.32),
        t,
        [0.45, 0.44, 0.40],
    );
    for (x, z, demi) in [(1.004f32, -0.55f32, 0.55f32), (-1.004, 0.2, 0.7)] {
        vitres.pave(
            Vec3::new(x, 1.70, z),
            Vec3::new(0.006, 0.28, demi),
            t,
            [0.0; 3],
        );
    }
    for s in [-1.0f32, 1.0] {
        a.pave(
            Vec3::new(s * 1.002, 1.18, -0.2),
            Vec3::new(0.004, 0.06, 1.55),
            t,
            [0.55, 0.14, 0.02],
        );
        a.roue(Vec3::new(s * 0.98, 0.33, 0.25), 0.33, 0.2);
    }
    a.tube(
        Vec3::new(0.0, 0.55, -1.9),
        Vec3::new(0.0, 0.42, -2.8),
        0.04,
        0.04,
        ACIER,
    );
    a.tube(
        Vec3::new(0.0, 0.42, -2.6),
        Vec3::new(0.0, 0.0, -2.6),
        0.03,
        0.03,
        ACIER,
    );
    // Antenne radio et sa hampe.
    a.tube(
        Vec3::new(-0.5, 2.3, -1.4),
        Vec3::new(-0.5, 3.6, -1.4),
        0.012,
        0.006,
        ACIER,
    );
    (a, vitres)
}

/// Table, parasol et quatre chaises pliantes.
fn coin_pause() -> Atelier {
    let mut a = Atelier::default();
    a.tube(Vec3::ZERO, Vec3::Y * 2.25, 0.022, 0.022, ACIER);
    for k in 0..8 {
        let couleur = if k % 2 == 0 {
            [0.55, 0.03, 0.02]
        } else {
            BLANC
        };
        let bord = |j: usize| {
            let (s, c) = (TAU * j as f32 / 8.0).sin_cos();
            Vec3::new(c * 1.25, 1.95, s * 1.25)
        };
        let cime = Vec3::Y * 2.35;
        let (b0, b1) = (bord(k), bord(k + 1));
        let mut n = (b1 - cime).cross(b0 - cime).normalize_or(Vec3::Y);
        if n.y < 0.0 {
            n = -n;
        }
        // Les deux faces : on voit le parasol par-dessus et par-dessous.
        for dessus in [n, -n] {
            let i = [cime, b0, b1].map(|p| a.sommet(p, dessus, couleur));
            let ordre = (b0 - cime).cross(b1 - cime).dot(dessus) >= 0.0;
            a.i.extend(if ordre {
                [i[0], i[1], i[2]]
            } else {
                [i[0], i[2], i[1]]
            });
        }
    }
    let t = Quat::IDENTITY;
    a.tube(Vec3::Y * 0.70, Vec3::Y * 0.74, 0.55, 0.55, BLANC);
    for k in 0..4 {
        let tour = Quat::from_rotation_y(TAU * (k as f32 + 0.3) / 4.0);
        let assise = tour * Vec3::new(0.0, 0.45, 0.95);
        let toile = [0.02, 0.07, 0.22];
        a.pave(assise, Vec3::new(0.23, 0.015, 0.21), tour * t, toile);
        a.pave(
            assise + tour * Vec3::new(0.0, 0.27, 0.23),
            Vec3::new(0.23, 0.20, 0.012),
            tour * Quat::from_rotation_x(0.18),
            toile,
        );
        for x in [-0.20f32, 0.20] {
            for z in [-0.18f32, 0.18] {
                a.tube(
                    assise + tour * Vec3::new(x, 0.0, z),
                    assise + tour * Vec3::new(x * 1.15, -0.45, z * 1.3),
                    0.012,
                    0.012,
                    ACIER,
                );
            }
        }
    }
    a
}

/// Cône de balisage.
fn cone() -> Atelier {
    let mut a = Atelier::default();
    let orange = [0.80, 0.16, 0.01];
    a.pave(
        Vec3::Y * 0.02,
        Vec3::new(0.18, 0.02, 0.18),
        Quat::IDENTITY,
        NOIR,
    );
    a.tube(Vec3::Y * 0.04, Vec3::Y * 0.28, 0.13, 0.085, orange);
    a.tube(Vec3::Y * 0.28, Vec3::Y * 0.40, 0.085, 0.063, BLANC);
    a.tube(Vec3::Y * 0.40, Vec3::Y * 0.55, 0.063, 0.028, orange);
    a
}

/// Pneu de lestage d'un bout d'aile.
pub fn lest() -> Mesh {
    let mut a = Atelier::default();
    a.pneu(Vec3::ZERO, 0.20, 0.075, NOIR);
    a.maillage()
}

// ---------------------------------------------------------------- Pose

/// Matières communes : peinture (couleurs de sommets) et vitrage.
pub struct Matieres {
    pub peint: Handle<StandardMaterial>,
    pub verre: Handle<StandardMaterial>,
}

pub fn matieres(materials: &mut Assets<StandardMaterial>) -> Matieres {
    Matieres {
        peint: materials.add(StandardMaterial {
            perceptual_roughness: 0.55,
            ..default()
        }),
        verre: materials.add(StandardMaterial {
            base_color: Color::srgb(0.07, 0.11, 0.14),
            perceptual_roughness: 0.08,
            reflectance: 0.9,
            ..default()
        }),
    }
}

fn dresser(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mat: &Handle<StandardMaterial>,
    objet: Atelier,
    pos: DVec3,
    cap_deg: f32,
) {
    commands.spawn((
        Mesh3d(meshes.add(objet.maillage())),
        MeshMaterial3d(mat.clone()),
        Transform::from_rotation(Quat::from_rotation_y(-cap_deg.to_radians())),
        AirfieldProp { local_pos: pos },
    ));
}

const PEINTURES: [[f32; 3]; 5] = [
    [0.78, 0.79, 0.80],
    [0.16, 0.18, 0.21],
    [0.35, 0.02, 0.015],
    [0.80, 0.81, 0.82],
    [0.03, 0.10, 0.28],
];

/// Remorques, voitures et pompe relevées sur le terrain.
pub fn poser(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    ts: &TerrainSeed,
    site: (f64, f64),
    fiche: &crate::aerodrome::Fiche,
) {
    let m = matieres(materials);
    let local = |q: (f64, f64)| crate::monde_stream::local_site(site, q.0, q.1);
    let sol = |p: (f64, f64)| crate::terrain::hauteur_maillage(&*ts.ground, p.0, p.1);
    for &(a, b) in &fiche.remorques {
        let (a, b) = (local(a), local(b));
        let c = ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5);
        let long = (b.0 - a.0).hypot(b.1 - a.1) as f32;
        let cap = (b.0 - a.0).atan2(b.1 - a.1).to_degrees() as f32;
        dresser(
            commands,
            meshes,
            &m.peint,
            remorque(long.clamp(6.0, 12.0)),
            DVec3::new(c.0, c.1, sol(c)),
            cap,
        );
    }
    for (k, &(p, cap)) in fiche.voitures.iter().enumerate() {
        let p = local(p);
        let (caisse, vitres) = voiture(PEINTURES[k % PEINTURES.len()]);
        let pos = DVec3::new(p.0, p.1, sol(p));
        dresser(commands, meshes, &m.peint, caisse, pos, cap as f32);
        dresser(commands, meshes, &m.verre, vitres, pos, cap as f32);
    }
    if let Some((p, cap)) = fiche.pompe {
        let p = local(p);
        dresser(
            commands,
            meshes,
            &m.peint,
            pompe(),
            DVec3::new(p.0, p.1, sol(p)),
            cap as f32,
        );
    }
}

/// Au premier départ au sol : la caravane, son coin d'ombre, les cônes et les membres du club, à droite du planeur.
pub fn depart(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    clock: Res<Clock>,
    ts: Res<TerrainSeed>,
    mut fait: Local<bool>,
) {
    if *fait {
        return;
    }
    let s = &clock.cur;
    *fait = true;
    // Seulement pour un départ au sol (remorqué ou non).
    if s.agl > 3.0 || s.vel.length() > 2.0 {
        return;
    }
    let cap = s.heading;
    let (c, sn) = (cap.cos(), cap.sin());
    // Repère du départ : `av` mètres vers l'avant, `dr` mètres vers la droite.
    let en = |av: f64, dr: f64| {
        let p = (s.pos.x + c * av + sn * dr, s.pos.y + sn * av - c * dr);
        DVec3::new(
            p.0,
            p.1,
            crate::terrain::hauteur_maillage(&*ts.ground, p.0, p.1),
        )
    };
    // Cap compas (degrés) du vol, et cap d'un objet tourné vers la piste (la gauche).
    let route = 90.0 - (cap.to_degrees() as f32);
    let vers_piste = route - 90.0;
    let m = matieres(&mut materials);
    let (caisse, vitres) = caravane();
    // La porte (+X) regarde la piste quand la caravane est dans l'axe, attelage vers l'arrière.
    dresser(
        &mut commands,
        &mut meshes,
        &m.peint,
        caisse,
        en(-4.0, 33.0),
        route + 180.0,
    );
    dresser(
        &mut commands,
        &mut meshes,
        &m.verre,
        vitres,
        en(-4.0, 33.0),
        route + 180.0,
    );
    dresser(
        &mut commands,
        &mut meshes,
        &m.peint,
        coin_pause(),
        en(1.5, 31.0),
        route,
    );
    let (voit, verre) = voiture(PEINTURES[2]);
    dresser(
        &mut commands,
        &mut meshes,
        &m.peint,
        voit,
        en(-13.0, 31.0),
        route + 12.0,
    );
    dresser(
        &mut commands,
        &mut meshes,
        &m.verre,
        verre,
        en(-13.0, 31.0),
        route + 12.0,
    );
    for (av, dr) in [(6.0, 14.0), (-2.0, 14.5), (-10.0, 15.0), (14.0, 13.5)] {
        dresser(
            &mut commands,
            &mut meshes,
            &m.peint,
            cone(),
            en(av, dr),
            0.0,
        );
    }
    // Les membres du club : debout près du coin d'ombre ou en bord de piste, tournés vers le départ.
    let groupe = [
        (2.6, 29.4, 0, 0, -20.0),
        (3.3, 28.3, 1, 1, 35.0),
        (-0.8, 28.6, 2, 2, 10.0),
        (-6.0, 22.0, 3, 3, -15.0),
        (-7.2, 22.6, 4, 4, 5.0),
        (8.5, 20.5, 5, 1, -30.0),
    ];
    for (av, dr, tenue, posture, biais) in groupe {
        dresser(
            &mut commands,
            &mut meshes,
            &m.peint,
            personne(TENUES[tenue], posture),
            en(av, dr),
            vers_piste + biais,
        );
    }
    let mut pneus = Atelier::default();
    for k in 0..3 {
        pneus.pneu(Vec3::Y * (0.08 + k as f32 * 0.15), 0.20, 0.075, NOIR);
    }
    dresser(
        &mut commands,
        &mut meshes,
        &m.peint,
        pneus,
        en(-3.0, 27.0),
        0.0,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boite(a: &Atelier) -> (Vec3, Vec3) {
        a.p.iter()
            .map(|&p| Vec3::from(p))
            .fold((Vec3::MAX, Vec3::MIN), |(b, h), p| (b.min(p), h.max(p)))
    }

    /// Volume signé : positif si toutes les faces regardent dehors.
    fn volume(a: &Atelier) -> f32 {
        a.i.as_chunks::<3>()
            .0
            .iter()
            .map(|t| {
                let [x, y, z] = t.map(|i| Vec3::from(a.p[i as usize]));
                x.dot(y.cross(z)) / 6.0
            })
            .sum()
    }

    #[test]
    fn un_pave_et_un_tube_regardent_dehors() {
        let mut a = Atelier::default();
        a.pave(Vec3::ONE, Vec3::ONE, Quat::IDENTITY, BLANC);
        assert!((volume(&a) - 8.0).abs() < 1e-3, "{}", volume(&a));
        let mut t = Atelier::default();
        t.tube(Vec3::ZERO, Vec3::Y, 0.5, 0.5, BLANC);
        assert!((volume(&t) - 0.77).abs() < 0.03, "{}", volume(&t));
        let mut p = Atelier::default();
        p.pneu(Vec3::ZERO, 0.2, 0.075, NOIR);
        assert!(volume(&p) > 0.0);
    }

    #[test]
    fn une_personne_a_taille_humaine_et_les_pieds_au_sol() {
        for (k, &tenue) in TENUES.iter().enumerate() {
            let (bas, haut) = boite(&personne(tenue, k));
            assert!(bas.y.abs() < 0.06, "{bas:?}");
            assert!(haut.y > 1.68 && haut.y < 2.1, "{haut:?}");
        }
    }

    #[test]
    fn le_materiel_est_posé_au_sol() {
        for a in [
            remorque(9.5),
            voiture(BLANC).0,
            caravane().0,
            cone(),
            pompe(),
        ] {
            let (bas, _) = boite(&a);
            assert!(bas.y.abs() < 0.03, "{bas:?}");
        }
    }
}
