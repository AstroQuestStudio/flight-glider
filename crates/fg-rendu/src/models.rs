//! Maillages procéduraux du planeur (type ASH 31, 21 m) et du remorqueur (type Rallye / Pawnee).
//!
//! Remplace les capsules et les boîtes de substitution de `scene.rs` et `tow_view.rs` par des formes plus crédibles :
//! fuselages par balayage de sections elliptiques, ailes et empennages par balayage de profils symétriques
//! (épaisseur de type NACA 00xx, bord de fuite fermé), verrières en goutte, hélice vrillée.
//!
//! Ce sont toujours des SUBSTITUTS : ni le planeur ni l'avion ne sont des modèles réels (règle du projet : les
//! formes viennent de plans et de photos réels, jamais inventées). Les cotes ci-dessous sont des ordres de grandeur
//! cohérents avec les dimensions publiées, pas des relevés.
//!
//! # Repère
//!
//! Repère de rendu de Bevy : x à droite, y en haut, z vers l'arrière ; l'AVANT est donc `-Z`. Chaque maillage est
//! déjà positionné dans le repère de son véhicule (origine = centre de gravité approximatif) : on le crée avec
//! `Transform::default()` sous la racine du véhicule, sans décalage. Seule l'hélice est dans son propre repère
//! (axe Z, disque dans le plan XY) : la placer en `Transform::from_xyz(0.0, 0.02, -3.32)` sous la racine du
//! remorqueur, puis la faire tourner avec `Quat::from_rotation_z(angle)`.
//!
//! # Sens des triangles
//!
//! Toutes les surfaces sont fermées et orientées vers l'extérieur (face avant = sens anti-horaire, comme Bevy). La
//! demi-aile gauche est fournie par une fonction à part (`glider_half_wing_mirrored`) : ne PAS la remplacer par une
//! échelle `x = -1`, qui retournerait les triangles et obligerait à inverser le culling.
//!
//! Ces fonctions sont pures (aucune dépendance au monde ECS) et ne sont pas encore branchées dans `main.rs`.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::{
    asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology,
};

// ---------------------------------------------------------------------------------------------------------------
// Outils généraux
// ---------------------------------------------------------------------------------------------------------------

/// Interpolation linéaire.
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Géométrie brute d'un maillage : permet d'assembler plusieurs balayages dans un seul `Mesh`.
struct Geo {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

impl Geo {
    /// Ajoute une autre géométrie (les indices de `other` sont décalés).
    fn append(&mut self, other: Geo) {
        let base = self.positions.len() as u32;
        self.positions.extend(other.positions);
        self.normals.extend(other.normals);
        self.uvs.extend(other.uvs);
        self.indices
            .extend(other.indices.into_iter().map(|i| i + base));
    }

    /// Construit le `Mesh` Bevy (liste de triangles, données gardées côté rendu seulement, comme le terrain).
    fn into_mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
        .with_inserted_indices(Indices::U32(self.indices))
    }
}

/// Relie des anneaux de même nombre de sommets (balayage) et renvoie la géométrie.
///
/// * Chaque anneau est dupliqué à la couture (n + 1 sommets, coordonnée u de 0 à 1) pour que les UV soient continues ;
///   les normales de la couture sont ensuite fusionnées, donc l'ombrage reste lisse.
/// * Les normales sont lissées : somme des normales de faces pondérées par l'aire, sans dépendre de
///   `Mesh::compute_smooth_normals`.
/// * `close_ends` : ferme les deux extrémités par un éventail plat (sommets propres, normale plate, arête vive).
/// * Le sens des triangles est corrigé automatiquement d'après le signe du volume signé : quel que soit le sens de
///   parcours des anneaux, la surface fermée est orientée vers l'extérieur.
fn loft_geo(sections: &[Vec<[f32; 3]>], close_ends: bool) -> Geo {
    let m = sections.len();
    assert!(m >= 2, "loft : au moins deux sections");
    let n = sections[0].len();
    assert!(n >= 3, "loft : au moins trois sommets par anneau");
    assert!(
        sections.iter().all(|s| s.len() == n),
        "loft : anneaux de tailles différentes"
    );
    let stride = n + 1;

    // Sommets des flancs : anneau k, sommet i (le dernier recopie le premier).
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(m * stride + 2 * (n + 1));
    let mut uvs: Vec<[f32; 2]> = Vec::with_capacity(m * stride + 2 * (n + 1));
    for (k, ring) in sections.iter().enumerate() {
        let v = k as f32 / (m - 1) as f32;
        for i in 0..=n {
            positions.push(ring[i % n]);
            uvs.push([i as f32 / n as f32, v]);
        }
    }

    // Triangles des flancs : a = (k, i), b = (k, i+1), c = (k+1, i+1), d = (k+1, i).
    let mut indices: Vec<u32> = Vec::with_capacity(6 * n * (m - 1) + 6 * n);
    for k in 0..m - 1 {
        for i in 0..n {
            let a = (k * stride + i) as u32;
            let b = a + 1;
            let d = ((k + 1) * stride + i) as u32;
            let c = d + 1;
            indices.extend_from_slice(&[a, b, c, a, c, d]);
        }
    }

    // Fonds : éventail autour du centre de l'anneau, avec des sommets à part (normale plate).
    if close_ends {
        for (k, debut) in [(0usize, true), (m - 1, false)] {
            let ring = &sections[k];
            let mut centre = Vec3::ZERO;
            for p in ring {
                centre += Vec3::from(*p);
            }
            centre /= n as f32;
            let base = positions.len() as u32;
            positions.push(centre.to_array());
            uvs.push([0.5, 0.5]);
            for (i, p) in ring.iter().enumerate() {
                let a = TAU * i as f32 / n as f32;
                positions.push(*p);
                uvs.push([0.5 + 0.5 * a.cos(), 0.5 + 0.5 * a.sin()]);
            }
            for i in 0..n {
                let p = base + 1 + i as u32;
                let q = base + 1 + ((i + 1) % n) as u32;
                if debut {
                    indices.extend_from_slice(&[base, q, p]);
                } else {
                    indices.extend_from_slice(&[base, p, q]);
                }
            }
        }
    }

    // Orientation : volume signé (somme des tétraèdres depuis le centroïde) ; négatif = triangles à l'envers.
    let centroid =
        positions.iter().fold(Vec3::ZERO, |s, p| s + Vec3::from(*p)) / positions.len() as f32;
    let volume: f32 = indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| {
            let a = Vec3::from(positions[t[0] as usize]) - centroid;
            let b = Vec3::from(positions[t[1] as usize]) - centroid;
            let c = Vec3::from(positions[t[2] as usize]) - centroid;
            a.dot(b.cross(c))
        })
        .sum();
    if volume < 0.0 {
        for t in indices.as_chunks_mut::<3>().0.iter_mut() {
            t.swap(1, 2);
        }
    }

    // Normales lissées : somme des produits vectoriels des faces (donc pondérée par l'aire).
    let mut acc = vec![Vec3::ZERO; positions.len()];
    for t in indices.as_chunks::<3>().0.iter() {
        let (ia, ib, ic) = (t[0] as usize, t[1] as usize, t[2] as usize);
        let pa = Vec3::from(positions[ia]);
        let pb = Vec3::from(positions[ib]);
        let pc = Vec3::from(positions[ic]);
        let face = (pb - pa).cross(pc - pa);
        acc[ia] += face;
        acc[ib] += face;
        acc[ic] += face;
    }
    // Couture de chaque anneau : le premier et le dernier sommet partagent la même normale.
    for k in 0..m {
        let i0 = k * stride;
        let i1 = i0 + n;
        let s = acc[i0] + acc[i1];
        acc[i0] = s;
        acc[i1] = s;
    }
    let normals: Vec<[f32; 3]> = acc
        .into_iter()
        .map(|v| {
            let l = v.length();
            if l > 1e-12 {
                (v / l).to_array()
            } else {
                [0.0, 1.0, 0.0]
            }
        })
        .collect();

    Geo {
        positions,
        normals,
        uvs,
        indices,
    }
}

/// Balayage de sections : voir [`loft_geo`].
fn loft(sections: &[Vec<[f32; 3]>], close_ends: bool) -> Mesh {
    loft_geo(sections, close_ends).into_mesh()
}

/// Anneau elliptique dans un plan z = constante, centré en (0, cy), de demi-axes rx (largeur) et ry (hauteur).
fn ellipse_ring(z: f32, cy: f32, rx: f32, ry: f32, n: usize) -> Vec<[f32; 3]> {
    (0..n)
        .map(|i| {
            let a = TAU * i as f32 / n as f32;
            [rx * a.cos(), cy + ry * a.sin(), z]
        })
        .collect()
}

/// Nombre de points par face d'un profil (donc 2 × `FOIL_HALF` sommets par anneau de profil).
const FOIL_HALF: usize = 12;

/// Anneau de profil symétrique (épaisseur NACA 00xx, bord de fuite fermé), de `2 × FOIL_HALF` sommets.
///
/// * `le` : bord d'attaque ; `chord_dir` : direction bord d'attaque vers bord de fuite ; `thick_dir` : direction de
///   l'épaisseur (extrados) ; `chord` : corde (m) ; `t` : épaisseur relative (0,12 = 12 %).
/// * Le sommet 0 est le bord de fuite (c'est là que se trouve la couture), puis l'extrados vers le bord d'attaque,
///   puis l'intrados.
fn foil_ring(le: Vec3, chord_dir: Vec3, thick_dir: Vec3, chord: f32, t: f32) -> Vec<[f32; 3]> {
    let nc = FOIL_HALF;
    // Abscisses en cosinus : points serrés au bord d'attaque et au bord de fuite.
    let x_of = |i: usize| 0.5 * (1.0 - (PI * i as f32 / nc as f32).cos());
    let pt = |x: f32, side: f32| -> [f32; 3] {
        // Demi-épaisseur NACA (coefficient -0,1036 : bord de fuite fermé).
        let yt = 5.0
            * t
            * (0.2969 * x.sqrt() - 0.1260 * x - 0.3516 * x * x + 0.2843 * x * x * x
                - 0.1036 * x * x * x * x);
        (le + chord_dir * (x * chord) + thick_dir * (side * yt * chord)).to_array()
    };
    let mut ring = Vec::with_capacity(2 * nc);
    for i in (1..=nc).rev() {
        ring.push(pt(x_of(i), 1.0)); // extrados, du bord de fuite vers le bord d'attaque
    }
    ring.push(pt(0.0, 1.0)); // bord d'attaque
    for i in 1..nc {
        ring.push(pt(x_of(i), -1.0)); // intrados, vers le bord de fuite
    }
    ring
}

/// Une ligne de profil de fuselage : z, centre en y, demi-largeur (x), demi-hauteur (y).
type Station = [f32; 4];

/// Interpolation linéaire du profil de fuselage (centre y, demi-largeur, demi-hauteur) à l'abscisse z ; constant
/// au-delà des extrémités du tableau.
fn profile_at(table: &[Station], z: f32) -> (f32, f32, f32) {
    let first = table[0];
    let last = table[table.len() - 1];
    if z <= first[0] {
        return (first[1], first[2], first[3]);
    }
    if z >= last[0] {
        return (last[1], last[2], last[3]);
    }
    for w in table.windows(2) {
        if z <= w[1][0] {
            let t = (z - w[0][0]) / (w[1][0] - w[0][0]);
            return (
                mix(w[0][1], w[1][1], t),
                mix(w[0][2], w[1][2], t),
                mix(w[0][3], w[1][3], t),
            );
        }
    }
    (last[1], last[2], last[3])
}

/// Sections d'un fuselage, de l'avant (`z_nose`) vers l'arrière (`z_tail`).
///
/// Le nez est un ellipsoïde sur `nose_len` (8 stations serrées vers la pointe, rayon relatif de `nose_floor` à 1), puis
/// `rest_steps` stations régulières interpolées dans `table`. Chaque anneau a `ring_n` sommets.
fn fuselage_sections(
    table: &[Station],
    z_nose: f32,
    nose_len: f32,
    nose_floor: f32,
    z_tail: f32,
    rest_steps: usize,
    ring_n: usize,
) -> Vec<Vec<[f32; 3]>> {
    const NOSE_STEPS: usize = 8;
    let mut out = Vec::with_capacity(NOSE_STEPS + rest_steps);
    for k in 0..NOSE_STEPS {
        let phi = FRAC_PI_2 * k as f32 / (NOSE_STEPS - 1) as f32;
        let z = z_nose + nose_len * (1.0 - phi.cos());
        let f = nose_floor + (1.0 - nose_floor) * phi.sin();
        let (cy, rx, ry) = profile_at(table, z);
        out.push(ellipse_ring(z, cy, rx * f, ry * f, ring_n));
    }
    let z0 = z_nose + nose_len;
    for j in 1..=rest_steps {
        let z = if j == rest_steps {
            z_tail
        } else {
            z0 + (z_tail - z0) * j as f32 / rest_steps as f32
        };
        let (cy, rx, ry) = profile_at(table, z);
        out.push(ellipse_ring(z, cy, rx, ry, ring_n));
    }
    out
}

/// Verrière en goutte allongée : ronde à l'avant, effilée vers l'arrière, entre `z0` (avant) et `z1` (arrière).
/// La moitié basse est cachée dans le fuselage ; seule la bulle qui dépasse du dessus se voit.
fn drop_canopy(z0: f32, z1: f32, cy: f32, rx_max: f32, ry_max: f32) -> Mesh {
    const STEPS: usize = 16;
    let sections: Vec<Vec<[f32; 3]>> = (0..=STEPS)
        .map(|k| {
            // Stations serrées vers l'avant (nez arrondi).
            let t = (k as f32 / STEPS as f32).powf(1.7);
            // Enveloppe 0 → 1 (maximum à t ≈ 0,33) → 0 ; pente infinie à l'avant = nez rond.
            let e = (PI * t.powf(0.6)).sin().max(0.0).powf(0.8);
            let z = mix(z0, z1, t);
            ellipse_ring(z, cy, (rx_max * e).max(0.01), (ry_max * e).max(0.01), 16)
        })
        .collect();
    loft(&sections, true)
}

/// Sections d'une dérive : profil dans le plan z/x (épaisseur selon x), empilé selon y de `y0` à `y0 + h`.
#[allow(clippy::too_many_arguments)]
fn fin_sections(
    y0: f32,
    h: f32,
    c0: f32,
    c1: f32,
    le0: f32,
    le1: f32,
    t: f32,
    steps: usize,
) -> Vec<Vec<[f32; 3]>> {
    (0..=steps)
        .map(|i| {
            let s = i as f32 / steps as f32;
            let c = mix(c0, c1, s);
            let le = Vec3::new(0.0, y0 + h * s, mix(le0, le1, s));
            foil_ring(le, Vec3::Z, Vec3::X, c, t)
        })
        .collect()
}

/// Symétrie d'axe x des sections (le sens des triangles est rétabli par `loft`).
fn mirror_x(sections: Vec<Vec<[f32; 3]>>) -> Vec<Vec<[f32; 3]>> {
    sections
        .into_iter()
        .map(|ring| ring.into_iter().map(|[x, y, z]| [-x, y, z]).collect())
        .collect()
}

// ---------------------------------------------------------------------------------------------------------------
// Planeur (ASH 31, 21 m)
// ---------------------------------------------------------------------------------------------------------------

/// Fuselage du planeur : (z, centre y, demi-largeur, demi-hauteur). Nez à z = -3,0 m ; au-delà de z = -2,1 m les
/// rayons sont ceux de ce tableau.
const GLIDER_FUSELAGE: [Station; 8] = [
    [-2.10, -0.02, 0.24, 0.27],
    [-1.20, 0.00, 0.30, 0.38], // cockpit : section maximale (0,60 m de large, 0,76 m de haut)
    [-0.20, 0.00, 0.30, 0.38],
    [0.80, 0.02, 0.24, 0.30],
    [2.00, 0.06, 0.16, 0.20],
    [3.50, 0.12, 0.10, 0.13],
    [5.00, 0.17, 0.07, 0.09],
    [5.70, 0.19, 0.05, 0.065], // bout de la poutre de queue
];

/// Fuselage du planeur : longueur 8,7 m, section ovale de 0,60 m de large, nez arrondi, poutre de queue effilée.
///
/// Boîte englobante : x ∈ [-0,30 ; 0,30], y ∈ [-0,38 ; 0,38], z ∈ [-3,0 ; 5,7]. L'avant est -Z (nez à z = -3,0).
/// Origine = centre de gravité approximatif (environ 1/3 de la longueur depuis le nez). 23 anneaux de 16 sommets.
pub fn glider_fuselage() -> Mesh {
    let sections = fuselage_sections(&GLIDER_FUSELAGE, -3.0, 0.9, 0.04, 5.7, 15, 16);
    loft(&sections, true)
}

// Demi-aile : cotes (m).
const GW_HALF_SPAN: f32 = 10.5; // envergure d'une demi-aile, winglet compris (mesurée selon x)
const GW_ROOT_Y: f32 = 0.20; // hauteur de l'emplanture (aile moyenne-haute, dans le fuselage)
const GW_ROOT_CHORD: f32 = 1.05;
const GW_TIP_CHORD: f32 = 0.35; // corde au saumon (raccord du winglet)
const GW_ROOT_THICK: f32 = 0.13;
const GW_TIP_THICK: f32 = 0.09;
const GW_DIHEDRAL_DEG: f32 = 3.0;
/// Position z du quart de corde à l'emplanture, puis recul de ce quart de corde au saumon (légère flèche).
const GW_ZQ0: f32 = -0.55;
const GW_SWEEP: f32 = 0.30;
/// Corde en haut du winglet et recul supplémentaire du quart de corde sur la hauteur du winglet.
const GW_WINGLET_TIP_CHORD: f32 = 0.20;
const GW_WINGLET_RAKE: f32 = 0.25;
const GW_MAIN_STATIONS: usize = 10;
const WINGLET_NW: usize = 8; // stations du winglet (en plus de celle du raccord)
const WINGLET_H: f32 = 0.6; // hauteur du winglet (m)

/// Angle de la trajectoire du winglet (rad) en fonction de l'avancement w ∈ [0, 1] : de 3° (le dièdre de l'aile)
/// à 78° (presque vertical), avec un virage serré au début (raccord arrondi).
fn winglet_theta(w: f32) -> f32 {
    let a0 = 3.0f32.to_radians();
    let a1 = 78.0f32.to_radians();
    a0 + (a1 - a0) * w.powf(0.6)
}

/// Trajectoire du winglet relative au raccord : (décalage en x, décalage en y, angle) à chaque station. La longueur
/// est ajustée pour que la hauteur totale soit exactement `WINGLET_H`.
fn winglet_path() -> Vec<(f32, f32, f32)> {
    const SUB: usize = 8;
    let nf = WINGLET_NW * SUB;
    let (mut x, mut y) = (0.0f32, 0.0f32);
    let mut cum = vec![(0.0f32, 0.0f32)];
    for j in 0..nf {
        let w = (j as f32 + 0.5) / nf as f32;
        let th = winglet_theta(w);
        x += th.cos() / nf as f32;
        y += th.sin() / nf as f32;
        if (j + 1) % SUB == 0 {
            cum.push((x, y));
        }
    }
    let k = WINGLET_H / y;
    cum.iter()
        .enumerate()
        .map(|(i, &(cx, cy))| (cx * k, cy * k, winglet_theta(i as f32 / WINGLET_NW as f32)))
        .collect()
}

/// Sections de la demi-aile droite (x ≥ 0) : partie principale puis winglet (19 anneaux de 24 sommets).
fn glider_wing_sections() -> Vec<Vec<[f32; 3]>> {
    let dih = GW_DIHEDRAL_DEG.to_radians();
    let (sin_d, cos_d, tan_d) = (dih.sin(), dih.cos(), dih.tan());
    // L'épaisseur est perpendiculaire à la ligne de l'aile : (-sin d, cos d) dans le plan x/y.
    let path = winglet_path();
    // Le winglet s'écarte un peu vers l'extérieur : la partie principale s'arrête avant 10,5 m.
    let x_j = GW_HALF_SPAN - path[WINGLET_NW].0;
    let y_j = GW_ROOT_Y + x_j * tan_d;
    let mut out = Vec::with_capacity(GW_MAIN_STATIONS + WINGLET_NW + 1);

    for i in 0..GW_MAIN_STATIONS {
        let s = i as f32 / GW_MAIN_STATIONS as f32;
        let x = x_j * s;
        let c = mix(GW_ROOT_CHORD, GW_TIP_CHORD, s);
        let t = mix(GW_ROOT_THICK, GW_TIP_THICK, s);
        let zq = GW_ZQ0 + GW_SWEEP * s;
        let le = Vec3::new(x, GW_ROOT_Y + x * tan_d, zq - 0.25 * c);
        // L'épaisseur est perpendiculaire à la ligne de l'aile (inclinée du dièdre).
        out.push(foil_ring(le, Vec3::Z, Vec3::new(-sin_d, cos_d, 0.0), c, t));
    }
    for (i, &(dx, dy, th)) in path.iter().enumerate() {
        let w = i as f32 / WINGLET_NW as f32;
        let c = mix(GW_TIP_CHORD, GW_WINGLET_TIP_CHORD, w);
        let zq = GW_ZQ0 + GW_SWEEP + GW_WINGLET_RAKE * w;
        let le = Vec3::new(x_j + dx, y_j + dy, zq - 0.25 * c);
        out.push(foil_ring(
            le,
            Vec3::Z,
            Vec3::new(-th.sin(), th.cos(), 0.0),
            c,
            GW_TIP_THICK,
        ));
    }
    out
}

/// Demi-aile DROITE du planeur (x ≥ 0) : 10,5 m (winglet compris), corde 1,05 m → 0,35 m, épaisseur 13 % → 9 %,
/// flèche de 0,30 m du quart de corde, dièdre de 3°, winglet relevé de 0,6 m en bout.
///
/// Boîte englobante : x ∈ [0 ; 10,5], y ∈ [0,13 ; 1,33], z ∈ [-0,81 ; 0,24]. L'emplanture (x = 0) est enfouie dans
/// le fuselage ; le bord d'attaque est à l'avant (-Z).
pub fn glider_half_wing() -> Mesh {
    loft(&glider_wing_sections(), true)
}

/// Demi-aile GAUCHE du planeur (x ≤ 0) : symétrique de [`glider_half_wing`], triangles déjà orientés vers
/// l'extérieur (ne pas utiliser d'échelle négative).
///
/// Boîte englobante : x ∈ [-10,5 ; 0], y ∈ [0,13 ; 1,33], z ∈ [-0,81 ; 0,24].
pub fn glider_half_wing_mirrored() -> Mesh {
    loft(&mirror_x(glider_wing_sections()), true)
}

/// Empennage horizontal en T du planeur : envergure 3,2 m, corde 0,50 m → 0,35 m aux bouts, profil mince (8 %),
/// quart de corde droit à z = 5,30, à la hauteur y = 1,42 (haut de la dérive).
///
/// Boîte englobante : x ∈ [-1,6 ; 1,6], y ∈ [1,40 ; 1,44], z ∈ [5,18 ; 5,68].
pub fn glider_tailplane() -> Mesh {
    let sections: Vec<Vec<[f32; 3]>> = (0..=16)
        .map(|i| {
            let s = i as f32 / 8.0 - 1.0; // -1 (bout gauche) à +1 (bout droit)
            let c = mix(0.50, 0.35, s.abs());
            let le = Vec3::new(1.6 * s, 1.42, 5.30 - 0.25 * c);
            foil_ring(le, Vec3::Z, Vec3::Y, c, 0.08)
        })
        .collect();
    loft(&sections, true)
}

/// Dérive du planeur : 1,4 m de haut (de y = 0,10, enfouie dans la poutre de queue, à y = 1,50), corde 1,15 m →
/// 0,55 m, profil de 10 %, bord d'attaque en flèche.
///
/// Boîte englobante : x ∈ [-0,057 ; 0,057], y ∈ [0,10 ; 1,50], z ∈ [4,40 ; 5,55].
pub fn glider_fin() -> Mesh {
    loft(
        &fin_sections(0.10, 1.40, 1.15, 0.55, 4.40, 4.95, 0.10, 8),
        true,
    )
}

/// Verrière du planeur : goutte allongée au-dessus du cockpit (l'œil de la caméra cockpit, en (0 ; 0,42 ; -0,9), est
/// à l'intérieur).
///
/// Boîte englobante : x ∈ [-0,23 ; 0,23], y ∈ [-0,18 ; 0,62] (la moitié basse est dans le fuselage), z ∈ [-1,70 ; -0,05].
pub fn glider_canopy() -> Mesh {
    drop_canopy(-1.70, -0.05, 0.22, 0.23, 0.40)
}

// ---------------------------------------------------------------------------------------------------------------
// Remorqueur (type Rallye / Pawnee)
// ---------------------------------------------------------------------------------------------------------------

/// Fuselage du remorqueur : (z, centre y, demi-largeur, demi-hauteur). Nez (capot) à z = -3,3 m.
const TUG_FUSELAGE: [Station; 8] = [
    [-2.75, 0.02, 0.46, 0.48],
    [-1.90, 0.03, 0.54, 0.55], // capot moteur puis cloison pare-feu
    [-0.60, 0.08, 0.55, 0.60], // cabine : section maximale
    [-0.20, 0.08, 0.55, 0.60],
    [0.80, 0.12, 0.42, 0.48],
    [2.00, 0.18, 0.26, 0.30],
    [3.00, 0.22, 0.16, 0.19],
    [3.70, 0.25, 0.09, 0.11], // bout du cône arrière
];

/// Fuselage du remorqueur : longueur 7 m, capot moteur arrondi à l'avant (face avant plate de 0,28 m cachée par le
/// cône de l'hélice), cabine, cône arrière effilé. La cabine vitrée plus haute est fournie par [`tug_canopy`].
///
/// Boîte englobante : x ∈ [-0,55 ; 0,55], y ∈ [-0,52 ; 0,68], z ∈ [-3,3 ; 3,7]. L'avant est -Z. 22 anneaux de 16 sommets.
pub fn tug_fuselage() -> Mesh {
    let sections = fuselage_sections(&TUG_FUSELAGE, -3.3, 0.55, 0.3, 3.7, 14, 16);
    loft(&sections, true)
}

/// Cabine vitrée du remorqueur : bulle en goutte qui dépasse du dessus du fuselage (matériau « verre »).
///
/// Boîte englobante : x ∈ [-0,46 ; 0,46], y ∈ [-0,32 ; 0,92] (la moitié basse est dans le fuselage ; le sommet
/// dépasse d'environ 0,26 m), z ∈ [-1,45 ; 0,55].
pub fn tug_canopy() -> Mesh {
    drop_canopy(-1.45, 0.55, 0.30, 0.46, 0.62)
}

/// Aile basse rectangulaire du remorqueur : envergure 9,7 m, corde 1,5 m, profil épais de 12 %, bouts arrondis
/// (la corde se réduit sur les 0,35 m extérieurs), sans dièdre. Centre de corde à z = -0,30, hauteur y = -0,40.
///
/// Boîte englobante : x ∈ [-4,85 ; 4,85], y ∈ [-0,49 ; -0,31], z ∈ [-1,05 ; 0,45].
pub fn tug_wing() -> Mesh {
    const HALF: f32 = 4.85;
    const ROUND: f32 = 0.35;
    // Abscisses relatives à la demi-envergure, de -1 à 1, serrées vers les bouts.
    const FR: [f32; 13] = [
        -1.0, -0.97, -0.9, -0.75, -0.5, -0.25, 0.0, 0.25, 0.5, 0.75, 0.9, 0.97, 1.0,
    ];
    let sections: Vec<Vec<[f32; 3]>> = FR
        .iter()
        .map(|&fr| {
            let x = HALF * fr;
            // Bout arrondi : la corde suit un quart de cercle sur les derniers 0,35 m.
            let q = ((x.abs() - (HALF - ROUND)) / ROUND).max(0.0);
            let f = (1.0 - q * q).max(0.0).sqrt().max(0.15);
            let c = 1.5 * f;
            let le = Vec3::new(x, -0.40, -0.30 - 0.5 * c);
            foil_ring(le, Vec3::Z, Vec3::Y, c, 0.12)
        })
        .collect();
    loft(&sections, true)
}

/// Empennage horizontal du remorqueur : envergure 3,0 m, corde 0,85 m → 0,60 m, profil de 9 %, quart de corde droit
/// à z = 3,05, hauteur y = 0,25.
///
/// Boîte englobante : x ∈ [-1,5 ; 1,5], y ∈ [0,21 ; 0,29], z ∈ [2,84 ; 3,69].
pub fn tug_tailplane() -> Mesh {
    let sections: Vec<Vec<[f32; 3]>> = (0..=12)
        .map(|i| {
            let s = i as f32 / 6.0 - 1.0; // -1 à +1
            let c = mix(0.85, 0.60, s.abs());
            let le = Vec3::new(1.5 * s, 0.25, 3.05 - 0.25 * c);
            foil_ring(le, Vec3::Z, Vec3::Y, c, 0.09)
        })
        .collect();
    loft(&sections, true)
}

/// Dérive du remorqueur : 1,3 m de haut (de y = 0,15, enfouie dans le fuselage, à y = 1,45), corde 1,1 m → 0,6 m,
/// profil de 9 %.
///
/// Boîte englobante : x ∈ [-0,049 ; 0,049], y ∈ [0,15 ; 1,45], z ∈ [2,55 ; 3,65].
pub fn tug_fin() -> Mesh {
    loft(
        &fin_sections(0.15, 1.30, 1.10, 0.60, 2.55, 3.05, 0.09, 8),
        true,
    )
}

/// Hélice bipale du remorqueur : deux pales fines vrillées (pas de 30° à la base, 10° en bout), rayon 1,0 m, plus un
/// cône d'hélice. Axe = Z, disque dans le plan XY, cône vers -Z, base du cône en z = +0,02.
///
/// Boîte englobante : x ∈ [-1,0 ; 1,0], y ∈ [-0,13 ; 0,13] (le cône), z ∈ [-0,28 ; +0,04]. À placer en
/// `Transform::from_xyz(0.0, 0.02, -3.32)` sous la racine du remorqueur et à faire tourner autour de Z.
pub fn tug_propeller() -> Mesh {
    const STATIONS: usize = 8;
    let blade: Vec<Vec<[f32; 3]>> = (0..STATIONS)
        .map(|i| {
            let u = i as f32 / (STATIONS - 1) as f32;
            let r = mix(0.10, 1.0, u);
            let c = 0.13 * (1.0 - 0.45 * u.powf(1.3));
            let t = mix(0.10, 0.06, u);
            // Vrille : le calage diminue de la base vers le bout.
            let beta = mix(30.0f32, 10.0, u).to_radians();
            let chord_dir = Vec3::new(0.0, -beta.cos(), beta.sin());
            let thick_dir = Vec3::new(0.0, beta.sin(), beta.cos());
            // Corde centrée sur la ligne de pale (y = z = 0).
            let le = Vec3::new(r, 0.0, 0.0) - chord_dir * (0.5 * c);
            foil_ring(le, chord_dir, thick_dir, c, t)
        })
        .collect();
    // Seconde pale : rotation de 180° autour de Z (rotation propre, le sens des triangles est conservé).
    let blade2: Vec<Vec<[f32; 3]>> = blade
        .iter()
        .map(|ring| ring.iter().map(|&[x, y, z]| [-x, -y, z]).collect())
        .collect();
    // Cône d'hélice : ellipsoïde de 0,30 m de long et 0,13 m de rayon.
    let spinner: Vec<Vec<[f32; 3]>> = (0..8)
        .map(|k| {
            let phi = FRAC_PI_2 * k as f32 / 7.0;
            let z = -0.28 + 0.30 * (1.0 - phi.cos());
            let r = 0.13 * (0.05 + 0.95 * phi.sin());
            ellipse_ring(z, 0.0, r, r, 12)
        })
        .collect();

    let mut geo = loft_geo(&blade, true);
    geo.append(loft_geo(&blade2, true));
    geo.append(loft_geo(&spinner, true));
    geo.into_mesh()
}

// ---------------------------------------------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn positions(m: &Mesh) -> &[[f32; 3]] {
        m.attribute(Mesh::ATTRIBUTE_POSITION)
            .expect("positions")
            .as_float3()
            .expect("positions en float3")
    }

    fn normales(m: &Mesh) -> &[[f32; 3]] {
        m.attribute(Mesh::ATTRIBUTE_NORMAL)
            .expect("normales")
            .as_float3()
            .expect("normales en float3")
    }

    fn nb_uv(m: &Mesh) -> usize {
        m.attribute(Mesh::ATTRIBUTE_UV_0).expect("uv").len()
    }

    /// Boîte englobante (min, max).
    fn boite(m: &Mesh) -> (Vec3, Vec3) {
        let mut mn = Vec3::splat(f32::MAX);
        let mut mx = Vec3::splat(f32::MIN);
        for p in positions(m) {
            let v = Vec3::from(*p);
            mn = mn.min(v);
            mx = mx.max(v);
        }
        (mn, mx)
    }

    /// Volume signé de la surface (positif = triangles vers l'extérieur).
    fn volume(m: &Mesh) -> f32 {
        let pos = positions(m);
        let c = pos.iter().fold(Vec3::ZERO, |s, p| s + Vec3::from(*p)) / pos.len() as f32;
        let idx: Vec<usize> = m.indices().expect("indices").iter().collect();
        idx.as_chunks::<3>()
            .0
            .iter()
            .map(|t| {
                let a = Vec3::from(pos[t[0]]) - c;
                let b = Vec3::from(pos[t[1]]) - c;
                let d = Vec3::from(pos[t[2]]) - c;
                a.dot(b.cross(d)) / 6.0
            })
            .sum()
    }

    fn tous() -> Vec<(&'static str, Mesh)> {
        vec![
            ("glider_fuselage", glider_fuselage()),
            ("glider_half_wing", glider_half_wing()),
            ("glider_half_wing_mirrored", glider_half_wing_mirrored()),
            ("glider_tailplane", glider_tailplane()),
            ("glider_fin", glider_fin()),
            ("glider_canopy", glider_canopy()),
            ("tug_fuselage", tug_fuselage()),
            ("tug_canopy", tug_canopy()),
            ("tug_wing", tug_wing()),
            ("tug_tailplane", tug_tailplane()),
            ("tug_fin", tug_fin()),
            ("tug_propeller", tug_propeller()),
        ]
    }

    #[test]
    fn maillages_bien_formes() {
        for (nom, m) in tous() {
            let pos = positions(&m);
            let nrm = normales(&m);
            assert!(!pos.is_empty(), "{nom} : aucun sommet");
            assert_eq!(pos.len(), nrm.len(), "{nom} : positions et normales");
            assert_eq!(pos.len(), nb_uv(&m), "{nom} : positions et UV");
            let idx = m.indices().expect("indices");
            assert!(!idx.is_empty(), "{nom} : aucun indice");
            assert_eq!(idx.len() % 3, 0, "{nom} : indices non multiple de 3");
            assert!(
                idx.iter().all(|i| i < pos.len()),
                "{nom} : indice hors limites"
            );
            for p in pos {
                assert!(
                    p.iter().all(|c| c.is_finite()),
                    "{nom} : position NaN {p:?}"
                );
            }
            for n in nrm {
                assert!(n.iter().all(|c| c.is_finite()), "{nom} : normale NaN {n:?}");
                let l = Vec3::from(*n).length();
                assert!((l - 1.0).abs() < 1e-3, "{nom} : normale de longueur {l}");
            }
        }
    }

    #[test]
    fn surfaces_orientees_vers_l_exterieur() {
        for (nom, m) in tous() {
            let v = volume(&m);
            assert!(v > 0.0, "{nom} : volume signé {v} (triangles à l'envers)");
        }
    }

    fn proche(nom: &str, axe: &str, obtenu: f32, attendu: f32, etendue: f32) {
        // ±5 % de l'étendue, avec un plancher de 1,2 cm pour les dimensions très minces.
        let tol = (0.05 * etendue).max(0.012);
        assert!(
            (obtenu - attendu).abs() <= tol,
            "{nom} {axe} : obtenu {obtenu}, attendu {attendu} ± {tol}"
        );
    }

    #[test]
    fn boites_englobantes_conformes() {
        // (nom, mesh, min attendu, max attendu), repère de rendu : l'avant est -Z.
        let cas: Vec<(&str, Mesh, [f32; 3], [f32; 3])> = vec![
            (
                "glider_fuselage",
                glider_fuselage(),
                [-0.30, -0.38, -3.0],
                [0.30, 0.38, 5.7],
            ),
            (
                "glider_half_wing",
                glider_half_wing(),
                [0.0, 0.1325, -0.8125],
                [10.5, 1.3255, 0.2375],
            ),
            (
                "glider_half_wing_mirrored",
                glider_half_wing_mirrored(),
                [-10.5, 0.1325, -0.8125],
                [0.0, 1.3255, 0.2375],
            ),
            (
                "glider_tailplane",
                glider_tailplane(),
                [-1.6, 1.4002, 5.175],
                [1.6, 1.4398, 5.675],
            ),
            (
                "glider_fin",
                glider_fin(),
                [-0.057, 0.10, 4.40],
                [0.057, 1.50, 5.55],
            ),
            (
                "glider_canopy",
                glider_canopy(),
                [-0.23, -0.18, -1.70],
                [0.23, 0.62, -0.05],
            ),
            (
                "tug_fuselage",
                tug_fuselage(),
                [-0.55, -0.52, -3.3],
                [0.55, 0.68, 3.7],
            ),
            (
                "tug_canopy",
                tug_canopy(),
                [-0.46, -0.32, -1.45],
                [0.46, 0.92, 0.55],
            ),
            (
                "tug_wing",
                tug_wing(),
                [-4.85, -0.489, -1.05],
                [4.85, -0.311, 0.45],
            ),
            (
                "tug_tailplane",
                tug_tailplane(),
                [-1.5, 0.212, 2.8375],
                [1.5, 0.288, 3.6875],
            ),
            (
                "tug_fin",
                tug_fin(),
                [-0.049, 0.15, 2.55],
                [0.049, 1.45, 3.65],
            ),
        ];
        for (nom, m, mn, mx) in cas {
            let (bmin, bmax) = boite(&m);
            let axes = ["x", "y", "z"];
            for a in 0..3 {
                let etendue = mx[a] - mn[a];
                proche(nom, &format!("min {}", axes[a]), bmin[a], mn[a], etendue);
                proche(nom, &format!("max {}", axes[a]), bmax[a], mx[a], etendue);
            }
        }
    }

    #[test]
    fn helice_conforme() {
        let (bmin, bmax) = boite(&tug_propeller());
        // Rayon de 1,0 m (diamètre 2,0 m, ±5 %).
        proche("tug_propeller", "min x", bmin.x, -1.0, 2.0);
        proche("tug_propeller", "max x", bmax.x, 1.0, 2.0);
        // Le cône (rayon 0,13 m) domine en y ; les pales sont fines.
        assert!(
            bmax.y <= 0.14 && bmin.y >= -0.14,
            "y : {} {}",
            bmin.y,
            bmax.y
        );
        // Cône vers l'avant (-Z) : pointe à -0,28 ; les pales dépassent à peine derrière la base.
        assert!((bmin.z + 0.28).abs() < 0.012, "z min : {}", bmin.z);
        assert!(bmax.z < 0.07, "z max : {}", bmax.z);
    }

    #[test]
    fn les_deux_demi_ailes_sont_symetriques() {
        let (dmin, dmax) = boite(&glider_half_wing());
        let (gmin, gmax) = boite(&glider_half_wing_mirrored());
        assert!((dmin.x + gmax.x).abs() < 1e-4 && (dmax.x + gmin.x).abs() < 1e-4);
        assert!((dmin.y - gmin.y).abs() < 1e-4 && (dmax.y - gmax.y).abs() < 1e-4);
        assert!((dmin.z - gmin.z).abs() < 1e-4 && (dmax.z - gmax.z).abs() < 1e-4);
    }
}
