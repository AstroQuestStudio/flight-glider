//! Repères du paysage en 3D, d'après la BD TOPO de l'IGN (`fg_zone::reperes`) : murs, clochers, éoliennes (rotor qui
//! tourne face au vent), antennes, pylônes et lignes électriques, croix, cheminées, châteaux d'eau, transformateurs.
//! Les haies sont plantées avec la forêt (`foret_view`). Positions et hauteurs viennent de l'IGN ; les formes, sections
//! et teintes sont des valeurs d'habillage, NON VÉRIFIÉES.

use std::collections::HashMap;

use bevy::{
    asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology,
};
use fg_sim::fg_base::{DVec3, Ground};
use fg_sim::fg_zone::bati::PLAIN_UV;
use fg_sim::fg_zone::cadastre::Stationnement;
use fg_sim::fg_zone::reperes::{GenreMur, GenrePoint, LigneElectrique, Mur, Point, Reperes};

use crate::airfield_view::AirfieldProp;
use crate::{Clock, RenderOrigin, TerrainSeed, to_render};

/// Les repères du site en cours.
#[derive(Resource)]
pub struct ReperesData(pub Reperes);

#[derive(Component)]
pub struct Rotor {
    /// Vitesse de rotation (rad/s).
    vitesse: f32,
}

/// Côté (m) des cellules qui regroupent les murs en un seul maillage.
const CELLULE: f64 = 500.0;
/// Les clôtures de jardin, fines, ne sont construites qu'autour de la caméra : rayon (m), marge avant de les retirer, et
/// côté de leurs cellules.
const JARDINS_M: f64 = 1_500.0;
const JARDINS_MARGE_M: f64 = 250.0;
const JARDINS_CELLULE: f64 = 250.0;

const BETON_CLAIR: [f32; 4] = [0.62, 0.62, 0.60, 1.0];
const BLANC: [f32; 4] = [0.78, 0.80, 0.80, 1.0];
const ACIER: [f32; 4] = [0.30, 0.32, 0.33, 1.0];
const CABLE: [f32; 4] = [0.10, 0.11, 0.12, 1.0];
const ARDOISE: [f32; 4] = [0.055, 0.065, 0.085, 1.0];
const BRIQUE_ROUGE: [f32; 4] = [0.30, 0.09, 0.05, 1.0];
const PIERRE_GRISE: [f32; 4] = [0.30, 0.28, 0.25, 1.0];
/// Teinte des murs de pierre ; l'alpha désigne la matière « pierre » du shader des façades.
const MUR_PIERRE: [f32; 4] = [0.85, 0.80, 0.70, 1.0 - 2.0 / 8.0];

/// Murets de jardin : la même pierre, patinée.
const MUR_JARDIN: [f32; 4] = [0.60, 0.55, 0.46, 1.0 - 2.0 / 8.0];

/// Accumule des faces dans un seul maillage.
#[derive(Default)]
struct Atelier {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

impl Atelier {
    /// Face à quatre coins, dans le sens direct vue de l'extérieur.
    fn face(&mut self, p: [Vec3; 4], couleur: [f32; 4]) {
        let n = (p[1] - p[0])
            .cross(p[2] - p[0])
            .try_normalize()
            .or_else(|| (p[2] - p[0]).cross(p[3] - p[0]).try_normalize())
            .unwrap_or(Vec3::Y);
        let k = self.pos.len() as u32;
        for v in p {
            self.pos.push(v.to_array());
            self.nor.push(n.to_array());
            self.col.push(couleur);
        }
        self.idx.extend([k, k + 1, k + 2, k, k + 2, k + 3]);
    }

    /// Volume à huit coins : quatre en bas puis quatre en haut, dans le même ordre (direct vu de dessus).
    fn volume(&mut self, b: [Vec3; 4], h: [Vec3; 4], couleur: [f32; 4]) {
        for i in 0..4 {
            let j = (i + 1) % 4;
            self.face([b[i], b[j], h[j], h[i]], couleur);
        }
        self.face([h[0], h[1], h[2], h[3]], couleur);
        self.face([b[3], b[2], b[1], b[0]], couleur);
    }

    fn boite(&mut self, centre: Vec3, demi: Vec3, rot: Quat, couleur: [f32; 4]) {
        let c = |x: f32, y: f32, z: f32| centre + rot * (demi * Vec3::new(x, y, z));
        self.volume(
            [
                c(-1., -1., 1.),
                c(1., -1., 1.),
                c(1., -1., -1.),
                c(-1., -1., -1.),
            ],
            [
                c(-1., 1., 1.),
                c(1., 1., 1.),
                c(1., 1., -1.),
                c(-1., 1., -1.),
            ],
            couleur,
        );
    }

    /// Profilé carré de `a` à `b`.
    fn barre(&mut self, a: Vec3, b: Vec3, cote: f32, couleur: [f32; 4]) {
        let d = b - a;
        let Some(dir) = d.try_normalize() else {
            return;
        };
        self.boite(
            (a + b) * 0.5,
            Vec3::new(cote * 0.5, d.length() * 0.5, cote * 0.5),
            Quat::from_rotation_arc(Vec3::Y, dir),
            couleur,
        );
    }

    /// Tronc de cône vertical à normales lisses, fermé en haut.
    fn tronc(&mut self, base: Vec3, hauteur: f32, r0: f32, r1: f32, n: u32, couleur: [f32; 4]) {
        let k = self.pos.len() as u32;
        let pente = (r0 - r1) / hauteur.max(1e-3);
        for i in 0..=n {
            let (s, c) = (i as f32 / n as f32 * std::f32::consts::TAU).sin_cos();
            let normale = Vec3::new(c, pente, -s).normalize();
            for (r, y) in [(r0, 0.0), (r1, hauteur)] {
                self.pos
                    .push((base + Vec3::new(c * r, y, -s * r)).to_array());
                self.nor.push(normale.to_array());
                self.col.push(couleur);
            }
        }
        for i in 0..n {
            let a = k + 2 * i;
            self.idx.extend([a, a + 2, a + 3, a, a + 3, a + 1]);
        }
        let haut = base + Vec3::Y * hauteur;
        for i in 0..n {
            let coin = |i: u32| {
                let (s, c) = (i as f32 / n as f32 * std::f32::consts::TAU).sin_cos();
                haut + Vec3::new(c * r1, 0.0, -s * r1)
            };
            self.face([haut, coin(i), coin(i + 1), haut], couleur);
        }
    }

    fn vide(&self) -> bool {
        self.idx.is_empty()
    }

    fn maillage(self) -> Mesh {
        let uv = vec![PLAIN_UV; self.pos.len()];
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
        .with_inserted_indices(Indices::U32(self.idx))
    }
}

/// Les murs d'une cellule, posés sur le sol affiché ; positions relatives à `centre` (altitude absolue).
fn murs(at: &mut Atelier, liste: &[&Mur], centre: [f64; 2], sol: &dyn Ground) {
    let pose = |x: f64, y: f64| {
        let z = crate::terrain::hauteur_maillage(sol, x, y);
        Vec3::new((x - centre[0]) as f32, z as f32, -(y - centre[1]) as f32)
    };
    for mur in liste {
        if mur.genre == GenreMur::Grillage {
            continue;
        }
        let (haut, demi) = match mur.genre {
            GenreMur::Muret => (1.1, 0.13),
            // Traité à part (`grillages`).
            GenreMur::Grillage => (0.0, 0.0),
            GenreMur::Mur => (2.0, 0.18),
            GenreMur::Soutenement => (1.6, 0.35),
            GenreMur::Ruine => (1.4, 0.3),
        };
        for s in mur.ligne.windows(2) {
            let (a, b) = (s[0], s[1]);
            let long = (b[0] - a[0]).hypot(b[1] - a[1]);
            // Le sol sous un muret de jardin se suit à 3 m près, un mur d'ouvrage à 2 m.
            let pas = if mur.genre == GenreMur::Muret {
                3.0
            } else {
                2.0
            };
            let n = (long / pas).ceil().max(1.0) as usize;
            let travers = [
                -(b[1] - a[1]) / long.max(1e-6) * demi,
                (b[0] - a[0]) / long.max(1e-6) * demi,
            ];
            // Ruines : la crête est ébréchée.
            let crete = |x: f64, y: f64| match mur.genre {
                GenreMur::Ruine => haut * (0.45 + 0.55 * ((x * 1.7 + y * 2.3).sin() as f32).abs()),
                _ => haut,
            };
            let coupe = |k: usize| {
                let t = k as f64 / n as f64;
                let (x, y) = (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t);
                let droite = pose(x - travers[0], y - travers[1]);
                let gauche = pose(x + travers[0], y + travers[1]);
                let h = Vec3::Y * crete(x, y);
                // Le pied descend un peu sous le sol pour ne jamais flotter.
                let bas = Vec3::Y * -0.3;
                ([droite + bas, gauche + bas], [droite + h, gauche + h])
            };
            for k in 0..n {
                let ((b0, h0), (b1, h1)) = (coupe(k), coupe(k + 1));
                // Deux flancs et le dessus ; les bouts seulement aux extrémités, rien sous terre.
                let teinte = if mur.genre == GenreMur::Muret {
                    MUR_JARDIN
                } else {
                    MUR_PIERRE
                };
                at.face([b0[0], b1[0], h1[0], h0[0]], teinte);
                at.face([b1[1], b0[1], h0[1], h1[1]], teinte);
                at.face([h0[0], h1[0], h1[1], h0[1]], teinte);
                if k + 1 == n {
                    at.face([b1[0], b1[1], h1[1], h1[0]], teinte);
                }
                if k == 0 {
                    at.face([b0[1], b0[0], h0[0], h0[1]], teinte);
                }
            }
        }
    }
}

/// Grillages : un poteau tous les 4 m et deux fils, d'un vert gris. Seuls les flancs sont faits (seize sommets par poteau
/// et par portée) : à plus de quelques mètres, on n'en voit que le trait.
fn grillages(at: &mut Atelier, liste: &[&Mur], centre: [f64; 2], sol: &dyn Ground) {
    const TEINTE: [f32; 4] = [0.12, 0.16, 0.13, 1.0];
    let pose = |x: f64, y: f64| {
        let z = crate::terrain::hauteur_maillage(sol, x, y);
        Vec3::new((x - centre[0]) as f32, z as f32, -(y - centre[1]) as f32)
    };
    for mur in liste.iter().filter(|m| m.genre == GenreMur::Grillage) {
        for s in mur.ligne.windows(2) {
            let (a, b) = (s[0], s[1]);
            let n = ((b[0] - a[0]).hypot(b[1] - a[1]) / 4.0).ceil().max(1.0) as usize;
            let poteau = |k: usize| {
                let t = k as f64 / n as f64;
                pose(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)
            };
            for k in 0..=n {
                let p = poteau(k);
                let coin = |i: usize| {
                    let (x, z) = [(-1.0, 1.0), (1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)][i % 4];
                    p + Vec3::new(x * 0.035, 0.0, z * 0.035)
                };
                for i in 0..4 {
                    let (bas, haut) = (Vec3::Y * -0.2, Vec3::Y * 1.3);
                    at.face(
                        [
                            coin(i) + bas,
                            coin(i + 1) + bas,
                            coin(i + 1) + haut,
                            coin(i) + haut,
                        ],
                        TEINTE,
                    );
                }
            }
            for k in 0..n {
                let (p, q) = (poteau(k), poteau(k + 1));
                // Fils : des rubans de 2,5 cm vus des deux côtés.
                for h in [0.6, 1.2] {
                    let (bas, haut) = (Vec3::Y * h, Vec3::Y * (h + 0.025));
                    at.face([p + bas, q + bas, q + haut, p + haut], TEINTE);
                    at.face([q + bas, p + bas, p + haut, q + haut], TEINTE);
                }
            }
        }
    }
}

/// Clocher : tour de pierre (dans `pierre`) et flèche d'ardoise (dans `lisse`).
fn clocher(pierre: &mut Atelier, lisse: &mut Atelier, hauteur: f32) {
    let (demi, fleche) = (2.6, 0.38 * hauteur);
    let tour = hauteur - fleche;
    pierre.boite(
        Vec3::Y * (tour * 0.5 - 0.5),
        Vec3::new(demi, tour * 0.5 + 0.5, demi),
        Quat::IDENTITY,
        MUR_PIERRE,
    );
    // Abat-son sur les quatre côtés.
    for i in 0..4 {
        let rot = Quat::from_rotation_y(i as f32 * std::f32::consts::FRAC_PI_2);
        lisse.boite(
            rot * Vec3::new(0.0, tour - 2.0, demi + 0.02),
            Vec3::new(0.6, 1.1, 0.05),
            rot,
            CABLE,
        );
    }
    let coins = [(-1.0, 1.0), (1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)]
        .map(|(x, z): (f32, f32)| Vec3::new(x * (demi + 0.25), tour, z * (demi + 0.25)));
    let pointe = Vec3::Y * hauteur;
    for i in 0..4 {
        lisse.face([coins[i], coins[(i + 1) % 4], pointe, pointe], ARDOISE);
    }
    lisse.barre(pointe, pointe + Vec3::Y * 1.2, 0.08, ACIER);
    lisse.barre(
        pointe + Vec3::new(-0.35, 0.75, 0.0),
        pointe + Vec3::new(0.35, 0.75, 0.0),
        0.08,
        ACIER,
    );
}

/// Pylône ou antenne en treillis : montants, ceintures et diagonales.
fn treillis(at: &mut Atelier, hauteur: f32, pied: f32, tete: f32, cotes: u32) {
    let coin = |i: u32, y: f32| {
        let r = pied + (tete - pied) * (y / hauteur);
        let (s, c) = ((i as f32 + 0.5) / cotes as f32 * std::f32::consts::TAU).sin_cos();
        Vec3::new(c * r, y, -s * r)
    };
    let etages = (hauteur / 3.0).round().max(2.0) as u32;
    for e in 0..etages {
        let (y0, y1) = (
            hauteur * e as f32 / etages as f32,
            hauteur * (e + 1) as f32 / etages as f32,
        );
        for i in 0..cotes {
            let j = (i + 1) % cotes;
            at.barre(coin(i, y0), coin(i, y1), 0.16, ACIER);
            at.barre(coin(i, y1), coin(j, y1), 0.07, ACIER);
            let (a, b) = if e % 2 == 0 { (i, j) } else { (j, i) };
            at.barre(coin(a, y0), coin(b, y1), 0.07, ACIER);
        }
    }
}

/// Mât d'éolienne et nacelle ; le rotor est à part. La hauteur IGN est lue comme la hauteur en bout de pale : mât aux
/// deux tiers, pales d'un tiers (hypothèse NON VÉRIFIÉE).
fn eolienne(at: &mut Atelier, hauteur: f32, face: Quat) -> (Vec3, f32) {
    let mat = hauteur * 0.66;
    at.tronc(
        Vec3::Y * -1.0,
        mat + 1.0,
        hauteur * 0.019,
        hauteur * 0.011,
        20,
        BLANC,
    );
    let echelle = hauteur / 120.0;
    at.boite(
        Vec3::Y * (mat + 1.6 * echelle) + face * Vec3::new(0.0, 0.0, -1.5 * echelle),
        Vec3::new(2.0, 1.9, 5.0) * echelle,
        face,
        BLANC,
    );
    let moyeu = Vec3::Y * (mat + 1.6 * echelle) + face * Vec3::new(0.0, 0.0, 4.6 * echelle);
    (moyeu, hauteur * 0.34)
}

/// Rotor : moyeu et trois pales vrillées, dans le plan XY, face vers +Z.
fn rotor(rayon: f32) -> Atelier {
    let mut at = Atelier::default();
    let k = rayon / 40.0;
    at.boite(Vec3::ZERO, Vec3::splat(1.1 * k), Quat::IDENTITY, BLANC);
    for p in 0..3 {
        let tour = Quat::from_rotation_z(p as f32 * std::f32::consts::TAU / 3.0);
        // Sections : (rayon relatif, corde en m à 40 m de rayon, vrillage en degrés).
        let sections: [(f32, f32, f32); 5] = [
            (0.03, 1.6, 22.0),
            (0.2, 3.4, 14.0),
            (0.45, 2.5, 7.0),
            (0.75, 1.5, 3.0),
            (1.0, 0.5, 1.0),
        ];
        let coins = |(r, corde, vrille): (f32, f32, f32)| {
            let q = Quat::from_rotation_y(vrille.to_radians());
            let centre = Vec3::Y * (r * rayon);
            let (c, e) = (corde * k * 0.5, corde * k * 0.07);
            [
                Vec3::new(-c, 0.0, e),
                Vec3::new(c, 0.0, e),
                Vec3::new(c, 0.0, -e),
                Vec3::new(-c, 0.0, -e),
            ]
            .map(|v| tour * (centre + q * v))
        };
        for w in sections.windows(2) {
            at.volume(coins(w[0]), coins(w[1]), BLANC);
        }
    }
    at
}

fn point(at: &mut Atelier, p: &Point) {
    let h = p.hauteur.map(|h| h as f32);
    match p.genre {
        GenrePoint::Antenne => {
            let h = h.unwrap_or(30.0).clamp(8.0, 250.0);
            treillis(at, h, h * 0.045 + 0.4, 0.4, 3);
            for i in 0..3 {
                let rot = Quat::from_rotation_y(i as f32 * std::f32::consts::TAU / 3.0);
                at.boite(
                    rot * Vec3::new(0.0, h - 1.5, 0.75),
                    Vec3::new(0.18, 1.1, 0.07),
                    rot,
                    BLANC,
                );
            }
            at.barre(Vec3::Y * h, Vec3::Y * (h + 2.5), 0.08, ACIER);
        }
        GenrePoint::Croix => {
            let h = h.unwrap_or(3.2).clamp(1.5, 12.0);
            at.boite(
                Vec3::Y * 0.3,
                Vec3::new(0.6, 0.5, 0.6),
                Quat::IDENTITY,
                PIERRE_GRISE,
            );
            at.barre(Vec3::Y * 0.6, Vec3::Y * h, 0.18, PIERRE_GRISE);
            let y = h - 0.22 * h;
            at.barre(
                Vec3::new(-0.2 * h, y, 0.0),
                Vec3::new(0.2 * h, y, 0.0),
                0.16,
                PIERRE_GRISE,
            );
        }
        GenrePoint::Cheminee => {
            let h = h.unwrap_or(30.0).clamp(8.0, 200.0);
            at.tronc(
                Vec3::Y * -0.5,
                h + 0.5,
                0.9 + h * 0.015,
                0.7 + h * 0.008,
                16,
                BRIQUE_ROUGE,
            );
            at.tronc(
                Vec3::Y * h,
                0.6,
                0.85 + h * 0.008,
                0.85 + h * 0.008,
                16,
                PIERRE_GRISE,
            );
        }
        GenrePoint::ChateauDEau => {
            let h = h.unwrap_or(35.0).clamp(10.0, 80.0);
            at.tronc(
                Vec3::Y * -0.5,
                h * 0.72 + 0.5,
                h * 0.07,
                h * 0.06,
                24,
                BETON_CLAIR,
            );
            at.tronc(
                Vec3::Y * (h * 0.72),
                h * 0.1,
                h * 0.06,
                h * 0.2,
                24,
                BETON_CLAIR,
            );
            at.tronc(
                Vec3::Y * (h * 0.82),
                h * 0.18,
                h * 0.2,
                h * 0.19,
                24,
                BETON_CLAIR,
            );
        }
        GenrePoint::Transformateur => {
            at.boite(
                Vec3::Y * 1.1,
                Vec3::new(1.4, 1.2, 1.0),
                Quat::IDENTITY,
                BETON_CLAIR,
            );
            at.boite(
                Vec3::Y * 2.45,
                Vec3::new(1.55, 0.15, 1.15),
                Quat::IDENTITY,
                ACIER,
            );
        }
        GenrePoint::Eolienne | GenrePoint::Clocher | GenrePoint::Pylone => {}
    }
}

/// Hauteur d'un pylône sans hauteur connue (m).
const PYLONE_DEFAUT: f32 = 26.0;

/// Pylônes et conducteurs. Les sommets des lignes IGN sont les supports : chaque pylône se tourne en travers de sa
/// ligne, et les câbles pendent d'un support au suivant.
fn electricite(
    at: &mut Atelier,
    pylones: &[Point],
    lignes: &[LigneElectrique],
    centre: [f64; 2],
    sol: &dyn Ground,
) {
    let rel =
        |x: f64, y: f64, z: f32| Vec3::new((x - centre[0]) as f32, z, -(y - centre[1]) as f32);
    let pres = |x: f64, y: f64| {
        pylones
            .iter()
            .map(|p| ((p.x - x).hypot(p.y - y), p))
            .filter(|(d, _)| *d < 25.0)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, p)| p)
    };
    // Travers de la ligne (vecteur unitaire, repère rendu) au sommet `k`.
    let travers = |l: &[[f64; 2]], k: usize| {
        let (a, b) = (l[k.saturating_sub(1)], l[(k + 1).min(l.len() - 1)]);
        Vec3::new((b[1] - a[1]) as f32, 0.0, (b[0] - a[0]) as f32).normalize_or(Vec3::X)
    };
    // Attaches d'un support : trois conducteurs et le câble de garde.
    let attaches = |l: &[[f64; 2]], k: usize| {
        let [x, y] = l[k];
        let p = pres(x, y);
        let (px, py) = p.map_or((x, y), |p| (p.x, p.y));
        let h = p
            .and_then(|p| p.hauteur)
            .map_or(PYLONE_DEFAUT, |h| h as f32);
        let pied = rel(px, py, sol.height(px, py) as f32);
        let t = travers(l, k);
        [
            pied + Vec3::Y * (h - 4.0) - t * 4.0,
            pied + Vec3::Y * (h - 4.0) + t * 4.0,
            pied + Vec3::Y * (h - 1.6) - t * 3.0,
            pied + Vec3::Y * h,
        ]
    };
    let mut poses = vec![false; pylones.len()];
    for ligne in lignes {
        let l = &ligne.ligne;
        for k in 0..l.len() {
            let [x, y] = l[k];
            if let Some(p) = pres(x, y) {
                let i = pylones.iter().position(|q| std::ptr::eq(q, p)).unwrap_or(0);
                if !std::mem::replace(&mut poses[i], true) {
                    pylone(
                        at,
                        p,
                        rel(p.x, p.y, sol.height(p.x, p.y) as f32),
                        travers(l, k),
                    );
                }
            }
            if k + 1 >= l.len() {
                continue;
            }
            for (a, b) in attaches(l, k).into_iter().zip(attaches(l, k + 1)) {
                let portee = a.distance(b);
                if portee > 1_200.0 {
                    continue;
                }
                // Flèche des câbles : environ 2,5 % de la portée.
                let point =
                    |t: f32| a.lerp(b, t) - Vec3::Y * (0.025 * portee * 4.0 * t * (1.0 - t));
                for s in 0..10 {
                    at.barre(
                        point(s as f32 / 10.0),
                        point((s + 1) as f32 / 10.0),
                        0.07,
                        CABLE,
                    );
                }
            }
        }
    }
    for (i, p) in pylones.iter().enumerate() {
        if !poses[i] {
            pylone(at, p, rel(p.x, p.y, sol.height(p.x, p.y) as f32), Vec3::X);
        }
    }
}

fn pylone(at: &mut Atelier, p: &Point, pied: Vec3, travers: Vec3) {
    let h = p
        .hauteur
        .map_or(PYLONE_DEFAUT, |h| h as f32)
        .clamp(8.0, 100.0);
    let mut local = Atelier::default();
    treillis(&mut local, h, 2.6, 0.6, 4);
    // Consoles des conducteurs, portées par l'axe X local.
    local.barre(
        Vec3::new(-4.2, h - 4.0, 0.0),
        Vec3::new(4.2, h - 4.0, 0.0),
        0.2,
        ACIER,
    );
    local.barre(
        Vec3::new(-3.2, h - 1.6, 0.0),
        Vec3::new(0.0, h - 1.6, 0.0),
        0.2,
        ACIER,
    );
    let rot = Quat::from_rotation_arc(Vec3::X, travers);
    let base = at.pos.len() as u32;
    at.pos.extend(
        local
            .pos
            .iter()
            .map(|&v| (pied + rot * Vec3::from(v)).to_array()),
    );
    at.nor
        .extend(local.nor.iter().map(|&v| (rot * Vec3::from(v)).to_array()));
    at.col.extend(local.col);
    at.idx.extend(local.idx.iter().map(|&i| i + base));
}

/// Construit les repères au début du vol : quelques centaines d'objets, sans découpage en continu.
#[allow(clippy::too_many_arguments)]
pub fn setup(
    mut commands: Commands,
    data: Option<Res<ReperesData>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    bati: Option<Res<crate::bati_view::BatiView>>,
    ts: Res<TerrainSeed>,
    clock: Res<Clock>,
    origin: Res<RenderOrigin>,
) {
    let (Some(data), Some(bati)) = (data, bati) else {
        return;
    };
    let r = &data.0;
    let sol = ts.ground.as_ref();
    let lisse = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.6,
        reflectance: 0.3,
        ..default()
    });
    let pierre = bati.materiau();
    let mut pose = |at: Atelier, lisse_: bool, x: f64, y: f64, z: f64| {
        if at.vide() {
            return None;
        }
        let local_pos = DVec3::new(x, y, z);
        let mut e = commands.spawn((
            Mesh3d(meshes.add(at.maillage())),
            Transform::from_translation(to_render(local_pos, origin.0)),
            Visibility::default(),
            AirfieldProp { local_pos },
        ));
        if lisse_ {
            e.insert(MeshMaterial3d(lisse.clone()));
        } else {
            e.insert(MeshMaterial3d(pierre.clone()));
        }
        Some(e.id())
    };

    let mut cellules: HashMap<(i64, i64), Vec<&Mur>> = HashMap::new();
    // Les clôtures de jardin vont à part : construites au passage de la caméra (`clotures_autour`).
    let mut jardins: HashMap<(i64, i64), Vec<Mur>> = HashMap::new();
    for m in &r.murs {
        let case = |cote: f64| {
            (
                (m.ligne[0][0] / cote).floor() as i64,
                (m.ligne[0][1] / cote).floor() as i64,
            )
        };
        if matches!(m.genre, GenreMur::Muret | GenreMur::Grillage) {
            jardins
                .entry(case(JARDINS_CELLULE))
                .or_default()
                .push(m.clone());
        } else {
            cellules.entry(case(CELLULE)).or_default().push(m);
        }
    }
    for (c, liste) in cellules {
        let centre = [(c.0 as f64 + 0.5) * CELLULE, (c.1 as f64 + 0.5) * CELLULE];
        let mut at = Atelier::default();
        murs(&mut at, &liste, centre, sol);
        pose(at, false, centre[0], centre[1], 0.0);
    }

    // Le vent à hauteur de rotor oriente les éoliennes et règle leur vitesse (habillage).
    let (ve, vn) = clock.sim.atmo.mean_wind(80.0);
    let force = ve.hypot(vn) as f32;
    let face = Quat::from_rotation_y((-ve as f32).atan2(vn as f32));
    let tours_min = if force < 3.0 {
        0.6
    } else {
        (force * 1.6).clamp(5.0, 16.0)
    };
    let mut rotors: Vec<(DVec3, Vec3, f32)> = Vec::new();
    for p in &r.points {
        let z = sol.height(p.x, p.y);
        let mut at = Atelier::default();
        match p.genre {
            GenrePoint::Eolienne => {
                let h = p.hauteur.map_or(120.0, |h| h as f32).clamp(30.0, 260.0);
                let (moyeu, rayon) = eolienne(&mut at, h, face);
                rotors.push((DVec3::new(p.x, p.y, z), moyeu, rayon));
                pose(at, true, p.x, p.y, z);
            }
            GenrePoint::Clocher => {
                let mut tour = Atelier::default();
                clocher(
                    &mut tour,
                    &mut at,
                    p.hauteur.map_or(30.0, |h| h as f32).clamp(14.0, 90.0),
                );
                pose(tour, false, p.x, p.y, z);
                pose(at, true, p.x, p.y, z);
            }
            GenrePoint::Pylone => {}
            _ => {
                point(&mut at, p);
                pose(at, true, p.x, p.y, z);
            }
        }
    }

    let pylones: Vec<Point> = r
        .points
        .iter()
        .filter(|p| p.genre == GenrePoint::Pylone)
        .copied()
        .collect();
    let mut at = Atelier::default();
    electricite(&mut at, &pylones, &r.lignes, [0.0, 0.0], sol);
    pose(at, true, 0.0, 0.0, 0.0);

    for (k, (pied, moyeu, rayon)) in rotors.into_iter().enumerate() {
        let local_pos =
            pied + DVec3::new(f64::from(moyeu.x), f64::from(-moyeu.z), f64::from(moyeu.y));
        commands.spawn((
            Mesh3d(meshes.add(rotor(rayon).maillage())),
            MeshMaterial3d(lisse.clone()),
            Transform::from_translation(to_render(local_pos, origin.0))
                .with_rotation(face * Quat::from_rotation_z(k as f32 * 0.7)),
            AirfieldProp { local_pos },
            Rotor {
                vitesse: tours_min * std::f32::consts::TAU / 60.0,
            },
        ));
    }
    eprintln!(
        "repères : {} haies, {} murs, {} constructions, {} lignes électriques — source : IGN, BD TOPO et cadastre",
        r.haies.len(),
        r.murs.len(),
        r.points.len(),
        r.lignes.len()
    );
    let mut voitures: HashMap<(i64, i64), Vec<Stationnement>> = HashMap::new();
    for v in &r.voitures {
        let case = |x: f64| (x / JARDINS_CELLULE).floor() as i64;
        let c = (case(v.x), case(v.y));
        jardins.entry(c).or_default();
        voitures.entry(c).or_default().push(*v);
    }
    commands.insert_resource(Clotures {
        voitures,
        autos: std::array::from_fn(|k| meshes.add(crate::voitures::maillage(k))),
        // Une carrosserie brille plus qu'un mât ou qu'un grillage.
        peinture: materials.add(StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.28,
            reflectance: 0.5,
            ..default()
        }),
        a_poser: jardins,
        posees: HashMap::new(),
        pierre,
        lisse,
    });
}

/// Les clôtures de jardin : par cellule, ce qu'il y a à construire et les entités en place.
#[derive(Resource)]
pub struct Clotures {
    a_poser: HashMap<(i64, i64), Vec<Mur>>,
    voitures: HashMap<(i64, i64), Vec<Stationnement>>,
    /// Un maillage de voiture par teinte.
    autos: [Handle<Mesh>; crate::voitures::TEINTES.len()],
    peinture: Handle<StandardMaterial>,
    posees: HashMap<(i64, i64), Vec<Entity>>,
    pierre: Handle<crate::toits_tuiles::BuildingMaterial>,
    lisse: Handle<StandardMaterial>,
}

/// Construit la cellule de clôtures la plus proche qui manque (une par image), et retire celles qui sont loin.
pub fn clotures_autour(
    mut commands: Commands,
    clotures: Option<ResMut<Clotures>>,
    mut meshes: ResMut<Assets<Mesh>>,
    cam: Res<crate::CameraSim>,
    ts: Option<Res<TerrainSeed>>,
    origin: Res<RenderOrigin>,
) {
    let (Some(mut clotures), Some(ts)) = (clotures, ts) else {
        return;
    };
    let sol = ts.ground.as_ref();
    let haut = cam.pos.z - sol.height(cam.pos.x, cam.pos.y);
    let centre = |c: (i64, i64)| {
        [
            (c.0 as f64 + 0.5) * JARDINS_CELLULE,
            (c.1 as f64 + 0.5) * JARDINS_CELLULE,
        ]
    };
    let distance = |c: (i64, i64)| {
        let [x, y] = centre(c);
        (x - cam.pos.x).hypot(y - cam.pos.y).hypot(haut)
    };
    let loin: Vec<_> = clotures
        .posees
        .keys()
        .copied()
        .filter(|&c| distance(c) > JARDINS_M + JARDINS_MARGE_M)
        .collect();
    for c in loin {
        for e in clotures.posees.remove(&c).unwrap_or_default() {
            commands.entity(e).try_despawn();
        }
    }
    let Some(c) = clotures
        .a_poser
        .keys()
        .copied()
        .filter(|c| !clotures.posees.contains_key(c) && distance(*c) < JARDINS_M)
        .min_by(|&a, &b| distance(a).total_cmp(&distance(b)))
    else {
        return;
    };
    let [x, y] = centre(c);
    let liste: Vec<&Mur> = clotures.a_poser[&c].iter().collect();
    let (mut pierres, mut fils) = (Atelier::default(), Atelier::default());
    murs(&mut pierres, &liste, [x, y], sol);
    grillages(&mut fils, &liste, [x, y], sol);
    let local_pos = DVec3::new(x, y, 0.0);
    let socle = || {
        (
            Transform::from_translation(to_render(local_pos, origin.0)),
            Visibility::default(),
            AirfieldProp { local_pos },
        )
    };
    let mut entites = Vec::new();
    if !pierres.vide() {
        let maille = Mesh3d(meshes.add(pierres.maillage()));
        let matiere = MeshMaterial3d(clotures.pierre.clone());
        entites.push(commands.spawn((maille, matiere, socle())).id());
    }
    if !fils.vide() {
        let maille = Mesh3d(meshes.add(fils.maillage()));
        let matiere = MeshMaterial3d(clotures.lisse.clone());
        entites.push(commands.spawn((maille, matiere, socle())).id());
    }
    for v in clotures.voitures.get(&c).map_or(&[][..], Vec::as_slice) {
        // La teinte vient de la place : toujours la même voiture au même endroit.
        let k = ((v.x * 7.3 + v.y * 13.1).abs() as usize) % clotures.autos.len();
        let z = crate::terrain::hauteur_maillage(sol, v.x, v.y);
        let local_pos = DVec3::new(v.x, v.y, z);
        entites.push(
            commands
                .spawn((
                    Mesh3d(clotures.autos[k].clone()),
                    MeshMaterial3d(clotures.peinture.clone()),
                    Transform::from_translation(to_render(local_pos, origin.0))
                        .with_rotation(Quat::from_rotation_y(v.cap as f32)),
                    AirfieldProp { local_pos },
                ))
                .id(),
        );
    }
    clotures.posees.insert(c, entites);
}

/// Fait tourner les rotors (sens horaire vu du vent).
pub fn tourner(time: Res<Time>, mut rotors: Query<(&Rotor, &mut Transform)>) {
    for (r, mut t) in &mut rotors {
        t.rotate_local_z(-r.vitesse * time.delta_secs());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chaque face d'un volume regarde vers l'extérieur.
    #[test]
    fn les_faces_d_une_boite_regardent_dehors() {
        let mut at = Atelier::default();
        at.boite(
            Vec3::new(3.0, 1.0, -2.0),
            Vec3::new(1.0, 2.0, 0.5),
            Quat::from_rotation_y(0.7),
            BLANC,
        );
        assert_eq!(at.idx.len(), 36);
        for (p, n) in at.pos.iter().zip(&at.nor) {
            assert!((Vec3::from(*p) - Vec3::new(3.0, 1.0, -2.0)).dot(Vec3::from(*n)) > 0.0);
        }
    }

    #[test]
    fn un_tronc_de_cone_a_ses_triangles_tournes_dehors() {
        let mut at = Atelier::default();
        at.tronc(Vec3::ZERO, 10.0, 2.0, 1.0, 12, BLANC);
        for t in at.idx.as_chunks::<3>().0 {
            let p = t.map(|i| Vec3::from(at.pos[i as usize]));
            let face = (p[1] - p[0]).cross(p[2] - p[0]);
            if face.length_squared() > 1e-8 {
                assert!(face.dot(Vec3::from(at.nor[t[0] as usize])) > 0.0, "{p:?}");
            }
        }
    }

    #[test]
    fn les_pales_tiennent_dans_le_rayon() {
        let at = rotor(40.0);
        let loin = at
            .pos
            .iter()
            .map(|p| p[0].hypot(p[1]))
            .fold(0.0f32, f32::max);
        assert!((39.0..41.0).contains(&loin), "{loin}");
    }
}
