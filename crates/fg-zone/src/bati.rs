//! Bâtiments réels : emprises de la BD TOPO® de l'IGN (couche `BDTOPO_V3:batiment`, Licence Ouverte Etalab 2.0,
//! mention « Source : IGN »), téléchargées par `tools/telecharger-bati.ps1`, converties en **repère local** (x est,
//! y nord, origine = point de référence de `origine.txt`, comme le relief de [`crate::real`]) puis extrudées en
//! maillages prêts pour le rendu.
//!
//! Disposition du dossier de données :
//! - `origine.txt` : copie de celui du relief (`origine_x`, `origine_y` en Lambert-93, EPSG:2154) ;
//! - `<ix>_<iy>.geojson` : une tuile de 6,4 km (mêmes indices que le relief), `FeatureCollection` de `Polygon` ou
//!   `MultiPolygon` en Lambert-93, avec les propriétés `cleabs`, `hauteur` (m, à la gouttière), `nombre_d_etages`,
//!   `altitude_minimale_sol` (m) et celles de la fiche ([`crate::fiche`]). Les coordonnées portent une altitude Z,
//!   ignorée ici.
//!
//! Choix de modélisation :
//! - seul l'**anneau extérieur** de chaque polygone est gardé (les cours intérieures sont comblées) ;
//! - un `MultiPolygon` donne un [`Building`] par polygone ;
//! - un bâtiment à cheval sur deux tuiles figure dans les deux fichiers : il est dédoublonné par `cleabs` ;
//! - toit plat, triangulé par découpage d'oreilles ([`triangulate`], sans dépendance : les emprises sont de petits
//!   polygones simples, et le découpage d'oreilles écrit ici reste tolérant aux dégénérescences).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::fiche::{Fiche, Style, TOIT_PLAT};
use crate::real::parse_kv;

/// Hauteur d'un étage (m) quand le bâtiment n'a pas de `hauteur` mais un `nombre_d_etages`.
/// NON VÉRIFIÉ : ordre de grandeur courant, pas une valeur sourcée.
pub const FLOOR_HEIGHT: f64 = 3.0;
/// Hauteur par défaut (m) d'un bâtiment sans `hauteur` ni `nombre_d_etages`.
/// NON VÉRIFIÉ : valeur de repli choisie à l'estime (maison de plain-pied avec toit).
pub const DEFAULT_HEIGHT: f64 = 6.0;
/// Largeur d'une travée de façade (m) : une fenêtre par travée. NON VÉRIFIÉ : ordre de grandeur courant.
pub const BAY_WIDTH: f64 = 3.5;
/// Longueur (m) sous laquelle un mur ne reçoit pas de fenêtre : décrochements et angles coupés des emprises, où une
/// travée écrasée ferait une meurtrière. Choix d'habillage.
const MUR_SANS_FENETRE: f64 = 1.8;
/// Point de la texture de façade sans fenêtre : les toits et les pignons y sont plaqués (couleur unie).
pub const PLAIN_UV: [f32; 2] = [0.04, 0.04];
/// Surface minimale (m²) d'une emprise gardée : en dessous, la géométrie est jugée dégénérée. Tolérance numérique,
/// pas une grandeur physique.
const MIN_AREA: f64 = 0.01;
/// Deux points consécutifs plus proches que cela (m) sont fusionnés.
pub(crate) const MERGE_DIST: f64 = 1e-4;

/// Un bâtiment : emprise et hauteur, en repère local.
#[derive(Clone, Debug, PartialEq)]
pub struct Building {
    /// Anneau extérieur dans le repère local (x est, y nord), sans point répété (le dernier n'égale pas le premier).
    pub footprint: Vec<[f64; 2]>,
    /// Hauteur totale (m) : la `hauteur` à la gouttière de la BD TOPO (sinon `nombre_d_etages × FLOOR_HEIGHT`, sinon
    /// `DEFAULT_HEIGHT`), plus la montée mesurée du toit s'il est en pente.
    pub height: f64,
    /// Altitude du sol sous le bâtiment (m) : `altitude_minimale_sol` de la BD TOPO, 0 si inconnue.
    pub ground: f64,
    /// Matériaux, usage, année, montée du toit.
    pub fiche: Fiche,
}

/// Ce que contient le dossier chargé.
#[derive(Clone, Debug, PartialEq)]
pub struct BatiInfo {
    /// Fichiers `.geojson` lus.
    pub files: usize,
    /// Bâtiments gardés.
    pub buildings: usize,
    /// Objets ignorés car déjà vus dans une tuile voisine (même `cleabs`).
    pub duplicates: usize,
    /// Géométries ignorées (absentes, de mauvais type, moins de 3 points, surface nulle…).
    pub invalid: usize,
    /// Bâtiments dont la hauteur vient du nombre d'étages (NON VÉRIFIÉ : `FLOOR_HEIGHT`).
    pub height_from_floors: usize,
    /// Bâtiments à la hauteur par défaut (NON VÉRIFIÉ : `DEFAULT_HEIGHT`).
    pub height_default: usize,
    /// Origine du repère local en Lambert-93 (m).
    pub origin_l93: (f64, f64),
    /// Étendue des emprises (x min, y min, x max, y max) dans le repère local (m) ; nulle si aucun bâtiment.
    pub bounds: (f64, f64, f64, f64),
}

/// Maillage d'un bâtiment (ou d'un groupe), **dans le repère de rendu Bevy** : x est, y haut (altitude), z = −nord.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BuildingMesh {
    pub positions: Vec<[f32; 3]>,
    /// Normale plate par face (une par sommet : les sommets ne sont pas partagés entre faces).
    pub normals: Vec<[f32; 3]>,
    /// Coordonnées de texture : murs en mètres de façade (une travée en largeur = 1 en `u`, un étage en hauteur = 1 en `v`,
    /// pour une texture de façade qui se répète) ; toits et pignons au point fixe [`PLAIN_UV`] (mur sans fenêtre).
    pub uvs: Vec<[f32; 2]>,
    /// Rôle de chaque sommet pour la couleur ([`ROLE_WALL`], [`ROLE_BRICK`], [`ROLE_DOOR`]) ; vide ou de même longueur que
    /// `positions` (les maillages sans détail n'en ont pas : tout est « mur »).
    pub roles: Vec<u8>,
    pub indices: Vec<u32>,
}

/// Rôles de sommet : le toit et le mur se distinguent par la normale, ces rôles servent aux éléments de détail.
pub const ROLE_WALL: u8 = 0;
pub const ROLE_BRICK: u8 = 2;
pub const ROLE_DOOR: u8 = 3;
pub const ROLE_GLASS: u8 = 4;
/// Zinguerie : gouttières et descentes.
pub const ROLE_ZINC: u8 = 5;
/// Débord de toit (m) des maisons détaillées.
pub const DETAIL_OVERHANG: f64 = 0.4;

impl BuildingMesh {
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    /// Boîte englobante (min, max) des positions, `None` si le maillage est vide.
    pub fn bounds(&self) -> Option<([f32; 3], [f32; 3])> {
        let first = *self.positions.first()?;
        Some(
            self.positions
                .iter()
                .fold((first, first), |(mut lo, mut hi), p| {
                    for k in 0..3 {
                        lo[k] = lo[k].min(p[k]);
                        hi[k] = hi[k].max(p[k]);
                    }
                    (lo, hi)
                }),
        )
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Géométrie 2D
// ---------------------------------------------------------------------------------------------------------------

/// Produit vectoriel 2D de (a − o) et (b − o) : positif si o → a → b tourne à gauche (sens trigonométrique).
fn cross(o: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

/// Aire signée d'un anneau (formule du lacet) : positive si l'anneau tourne dans le sens trigonométrique.
pub fn signed_area(ring: &[[f64; 2]]) -> f64 {
    let n = ring.len();
    (0..n)
        .map(|i| {
            let (p, q) = (ring[i], ring[(i + 1) % n]);
            p[0] * q[1] - q[0] * p[1]
        })
        .sum::<f64>()
        * 0.5
}

/// Centroïde d'une emprise (barycentre de la surface ; moyenne des sommets si la surface est nulle).
pub fn centroid(ring: &[[f64; 2]]) -> [f64; 2] {
    if ring.is_empty() {
        return [0.0, 0.0];
    }
    let n = ring.len();
    let a = signed_area(ring);
    if a.abs() > 1e-12 {
        let (mut cx, mut cy) = (0.0, 0.0);
        for i in 0..n {
            let (p, q) = (ring[i], ring[(i + 1) % n]);
            let w = p[0] * q[1] - q[0] * p[1];
            cx += (p[0] + q[0]) * w;
            cy += (p[1] + q[1]) * w;
        }
        return [cx / (6.0 * a), cy / (6.0 * a)];
    }
    let s = ring
        .iter()
        .fold([0.0, 0.0], |s, p| [s[0] + p[0], s[1] + p[1]]);
    [s[0] / n as f64, s[1] / n as f64]
}

/// Triangule un polygone simple (anneau sans trou) par découpage d'oreilles. Renvoie des triangles d'indices dans
/// `ring`, tous orientés dans le sens trigonométrique, quelle que soit l'orientation de l'anneau.
///
/// Robustesse : les sommets alignés ou confondus sont retirés sans produire de triangle ; si aucune oreille n'existe
/// (polygone auto-intersecté), on découpe au mieux au lieu de boucler. Complexité O(n²) à O(n³) : sans importance pour
/// des emprises de quelques dizaines de sommets.
pub fn triangulate(ring: &[[f64; 2]]) -> Vec<[u32; 3]> {
    let n = ring.len();
    if n < 3 {
        return Vec::new();
    }
    let mut idx: Vec<usize> = (0..n).collect();
    if signed_area(ring) < 0.0 {
        idx.reverse();
    }
    let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
    for p in ring {
        for k in 0..2 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    let extent = (hi[0] - lo[0]).max(hi[1] - lo[1]);
    let eps = 1e-12 * (extent * extent).max(1.0);
    // Point dans le triangle (a, b, c), bords compris, tourné dans le sens trigonométrique.
    let inside = |p: [f64; 2], a: [f64; 2], b: [f64; 2], c: [f64; 2]| {
        cross(a, b, p) >= -eps && cross(b, c, p) >= -eps && cross(c, a, p) >= -eps
    };
    let mut out = Vec::with_capacity(n - 2);
    while idx.len() > 3 {
        let m = idx.len();
        let corner = |k: usize| (idx[(k + m - 1) % m], idx[k], idx[(k + 1) % m]);
        let turn = |k: usize| {
            let (ia, ib, ic) = corner(k);
            cross(ring[ia], ring[ib], ring[ic])
        };
        // Sommet aligné ou pointe de largeur nulle : aucune aire, on le retire.
        if let Some(k) = (0..m).find(|&k| turn(k).abs() <= eps) {
            idx.remove(k);
            continue;
        }
        // Seuls les sommets rentrants (concaves) peuvent gêner une oreille ; un sommet posé sur le bord du triangle
        // la gêne aussi (sinon le triangle déborderait du polygone), sauf s'il en est un coin.
        let reflex: Vec<usize> = (0..m).filter(|&k| turn(k) < 0.0).map(|k| idx[k]).collect();
        let ear = (0..m).find(|&k| {
            let (ia, ib, ic) = corner(k);
            let (a, b, c) = (ring[ia], ring[ib], ring[ic]);
            turn(k) > 0.0
                && !reflex.iter().any(|&j| {
                    let p = ring[j];
                    j != ia
                        && j != ib
                        && j != ic
                        && p != a
                        && p != b
                        && p != c
                        && inside(p, a, b, c)
                })
        });
        match ear {
            Some(k) => {
                let (ia, ib, ic) = corner(k);
                out.push([ia as u32, ib as u32, ic as u32]);
                idx.remove(k);
            }
            None => {
                // Polygone auto-intersecté : on coupe au mieux le premier coin convexe, ou on retire un sommet,
                // plutôt que de boucler.
                if let Some(k) = (0..m).find(|&k| turn(k) > 0.0) {
                    let (ia, ib, ic) = corner(k);
                    out.push([ia as u32, ib as u32, ic as u32]);
                    idx.remove(k);
                } else {
                    idx.remove(0);
                }
            }
        }
    }
    if idx.len() == 3 && cross(ring[idx[0]], ring[idx[1]], ring[idx[2]]) > eps {
        out.push([idx[0] as u32, idx[1] as u32, idx[2] as u32]);
    }
    out
}

// ---------------------------------------------------------------------------------------------------------------
// Extrusion
// ---------------------------------------------------------------------------------------------------------------

/// Extrude un bâtiment du sol `ground_h` à `ground_h + height`, **centré sur le centroïde de son emprise** : les
/// positions horizontales sont relatives au centroïde (le rendu place l'objet au centroïde, x est, z = −nord), les
/// altitudes sont absolues. Voir [`extrude_at`] pour choisir un autre centre (par exemple celui d'une zone).
pub fn extrude(b: &Building, ground_h: f64) -> BuildingMesh {
    extrude_at(b, ground_h, centroid(&b.footprint))
}

/// Comme [`extrude`], mais les positions horizontales sont relatives à `center` (repère local, x est, y nord) : on
/// fabrique ainsi des maillages de bâtiments qui partagent un même centre avant de les fusionner avec [`merge`].
///
/// Murs verticaux (une face plate par arête, normale sortante) puis toit plat (normale +y) triangulé. Pas de plancher :
/// il n'est jamais vu. Triangles à l'endroit (sens trigonométrique vu de l'extérieur, convention de Bevy).
pub fn extrude_at(b: &Building, ground_h: f64, center: [f64; 2]) -> BuildingMesh {
    extrude_core(b, ground_h, center, true)
}

/// Murs et, si `flat_roof`, toit plat (voir [`extrude_at`]).
fn extrude_core(b: &Building, ground_h: f64, center: [f64; 2], flat_roof: bool) -> BuildingMesh {
    let mut ring: Vec<[f64; 2]> = b.footprint.clone();
    if ring.len() < 3 {
        return BuildingMesh::default();
    }
    if signed_area(&ring) < 0.0 {
        ring.reverse();
    }
    let bottom = ground_h;
    let top = ground_h + b.height.max(0.0);
    // Local (x est, y nord) → rendu (x est, altitude, −nord), relatif à `center`.
    let to_render = |p: [f64; 2], alt: f64| {
        [
            (p[0] - center[0]) as f32,
            alt as f32,
            (-(p[1] - center[1])) as f32,
        ]
    };
    let n = ring.len();
    let mut mesh = BuildingMesh {
        positions: Vec::with_capacity(5 * n),
        normals: Vec::with_capacity(5 * n),
        uvs: Vec::with_capacity(5 * n),
        roles: Vec::new(),
        indices: Vec::with_capacity(6 * n + 3 * (n - 2)),
    };
    for i in 0..n {
        let (p, q) = (ring[i], ring[(i + 1) % n]);
        let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
        let len = (dx * dx + dy * dy).sqrt();
        if len < MERGE_DIST {
            continue;
        }
        // Anneau trigonométrique : l'extérieur est à droite de l'arête, soit (dy, −dx) en (est, nord), c'est-à-dire
        // (dy, 0, dx) en repère de rendu (z = −nord).
        let normal = [(dy / len) as f32, 0.0, (dx / len) as f32];
        let base = mesh.positions.len() as u32;
        mesh.positions.extend([
            to_render(p, bottom),
            to_render(q, bottom),
            to_render(q, top),
            to_render(p, top),
        ]);
        mesh.normals.extend([normal; 4]);
        // Nombre entier de travées par mur (au moins une) : les fenêtres ne sont jamais coupées dans les angles.
        let bays = (len / BAY_WIDTH).round().max(1.0) as f32;
        let storeys = ((top - bottom) / FLOOR_HEIGHT).max(0.0) as f32;
        if len < MUR_SANS_FENETRE {
            mesh.uvs.extend([PLAIN_UV; 4]);
        } else {
            mesh.uvs
                .extend([[0.0, 0.0], [bays, 0.0], [bays, storeys], [0.0, storeys]]);
        }
        mesh.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    if !flat_roof {
        return mesh;
    }
    let roof = mesh.positions.len() as u32;
    for p in &ring {
        mesh.positions.push(to_render(*p, top));
        mesh.normals.push([0.0, 1.0, 0.0]);
        mesh.uvs.push(PLAIN_UV);
    }
    for t in triangulate(&ring) {
        mesh.indices.extend([roof + t[0], roof + t[1], roof + t[2]]);
    }
    mesh
}

/// Aire (m²) en dessous de laquelle une emprise rectangulaire reçoit un toit à deux pans (maisons, annexes).
pub const GABLE_MAX_AREA: f64 = 400.0;
/// Surface minimale (m²) d'un toit à deux pans (en dessous : cabanon, on garde le toit plat).
pub const GABLE_MIN_AREA: f64 = 25.0;
/// Hauteur maximale (m) d'un bâtiment à toit en pente (au-delà : immeuble, toit plat ou terrasse).
pub const GABLE_MAX_HEIGHT: f64 = 12.0;
/// Rapport hauteur du faîtage / largeur du bâtiment : pente de ≈ 35° pour 0,7 (tuiles canal du Lyonnais).
/// NON VÉRIFIÉ : ordre de grandeur courant, pas une valeur relevée sur le terrain ; la BD TOPO ne donne pas la forme du toit.
pub const GABLE_RISE_RATIO: f64 = 0.35;
/// Remplissage minimal (aire de l'emprise / aire du rectangle orienté) pour tenir l'emprise pour un rectangle.
const GABLE_MIN_FILL: f64 = 0.93;

/// Rectangle orienté qui enveloppe l'emprise : axe long unitaire `u`, centre, demi-longueur, demi-largeur et remplissage.
struct OrientedRect {
    centre: [f64; 2],
    u: [f64; 2],
    half_long: f64,
    half_short: f64,
    fill: f64,
}

fn oriented_rect(ring: &[[f64; 2]]) -> Option<OrientedRect> {
    let n = ring.len();
    if n < 3 {
        return None;
    }
    // L'axe de départ est la direction de la plus longue arête (les bâtiments sont presque tous rectilignes).
    let (mut best, mut axis) = (0.0f64, [1.0, 0.0]);
    for i in 0..n {
        let (p, q) = (ring[i], ring[(i + 1) % n]);
        let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
        let l = dx.hypot(dy);
        if l > best {
            best = l;
            axis = [dx / l, dy / l];
        }
    }
    if best < 1e-6 {
        return None;
    }
    let extent = |u: [f64; 2]| {
        let v = [-u[1], u[0]];
        let (mut u0, mut u1, mut v0, mut v1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for p in ring {
            let (a, b) = (p[0] * u[0] + p[1] * u[1], p[0] * v[0] + p[1] * v[1]);
            u0 = u0.min(a);
            u1 = u1.max(a);
            v0 = v0.min(b);
            v1 = v1.max(b);
        }
        (u0, u1, v0, v1)
    };
    let (mut u, mut e) = (axis, extent(axis));
    // Si l'étendue selon la perpendiculaire est la plus grande, c'est elle l'axe long.
    if e.3 - e.2 > e.1 - e.0 {
        u = [-axis[1], axis[0]];
        e = extent(u);
    }
    let v = [-u[1], u[0]];
    let (lu, lv) = (e.1 - e.0, e.3 - e.2);
    if lu < 1e-6 || lv < 1e-6 {
        return None;
    }
    let (mu, mv) = ((e.0 + e.1) * 0.5, (e.2 + e.3) * 0.5);
    Some(OrientedRect {
        centre: [mu * u[0] + mv * v[0], mu * u[1] + mv * v[1]],
        u,
        half_long: lu * 0.5,
        half_short: lv * 0.5,
        fill: signed_area(ring).abs() / (lu * lv),
    })
}

/// Hauteur du faîtage au-dessus de l'égout (m) si le bâtiment reçoit un toit à deux pans, sinon `None`.
/// Critères : aire entre [`GABLE_MIN_AREA`] et [`GABLE_MAX_AREA`], rectangle (remplissage ≥ 93 %), hauteur ≤
/// [`GABLE_MAX_HEIGHT`], largeur ≥ 3 m.
pub fn gable_rise(b: &Building) -> Option<f64> {
    let area = signed_area(&b.footprint).abs();
    if let Some(m) = b.fiche.toit {
        // Montée relevée par l'IGN : le toit est en pente si elle le dit, sur un rectangle à peu près propre.
        if m < TOIT_PLAT || !(GABLE_MIN_AREA..=MESURE_MAX_AREA).contains(&area) {
            return None;
        }
        let r = oriented_rect(&b.footprint)?;
        return (r.fill >= MESURE_MIN_FILL && r.half_short >= 1.5)
            .then(|| pente_mesuree(m, r.half_short) * r.half_short);
    }
    if !(GABLE_MIN_AREA..=GABLE_MAX_AREA).contains(&area)
        || !(3.0..=GABLE_MAX_HEIGHT).contains(&b.height)
    {
        return None;
    }
    let r = oriented_rect(&b.footprint)?;
    if r.fill < GABLE_MIN_FILL || r.half_short * 2.0 < 3.0 {
        return None;
    }
    // Le faîtage ne dépasse jamais la moitié de la hauteur totale (les murs gardent au moins 50 %).
    Some(
        (GABLE_RISE_RATIO * r.half_short * 2.0)
            .clamp(0.8, 3.5)
            .min(0.5 * b.height),
    )
}

/// Emprise (m²) et remplissage acceptés pour un toit en pente quand sa montée est mesurée (granges, hangars).
const MESURE_MAX_AREA: f64 = 3_000.0;
const MESURE_MIN_FILL: f64 = 0.88;

/// Pente (montée par mètre en travers) d'après la montée mesurée, bornée entre 11° et 48°.
fn pente_mesuree(montee: f32, demi_largeur: f64) -> f64 {
    (f64::from(montee) / demi_largeur).clamp(0.2, 1.1)
}

/// Hauteur (m) de l'égout au-dessus du pied du bâtiment pour un toit qui monte de `rise`.
fn egout(b: &Building, rise: f64) -> f64 {
    match b.fiche.toit {
        Some(m) if m >= TOIT_PLAT => (b.height - f64::from(m)).max(1.8),
        _ => b.height - rise,
    }
}

/// Ajoute une face plane convexe (3 ou 4 sommets) dont la normale est choisie du côté de `outward` (winding corrigé).
fn push_face(mesh: &mut BuildingMesh, pts: &[[f32; 3]], outward: [f32; 3]) {
    let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let (a, b, c) = (pts[0], pts[1], pts[2]);
    let (e1, e2) = (sub(b, a), sub(c, a));
    let mut n = [
        e1[1] * e2[2] - e1[2] * e2[1],
        e1[2] * e2[0] - e1[0] * e2[2],
        e1[0] * e2[1] - e1[1] * e2[0],
    ];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if len < 1e-9 {
        return;
    }
    n = [n[0] / len, n[1] / len, n[2] / len];
    let flip = n[0] * outward[0] + n[1] * outward[1] + n[2] * outward[2] < 0.0;
    if flip {
        n = [-n[0], -n[1], -n[2]];
    }
    let base = mesh.positions.len() as u32;
    for p in pts {
        mesh.positions.push(*p);
        mesh.normals.push(n);
        mesh.uvs.push(PLAIN_UV);
    }
    for k in 1..(pts.len() as u32 - 1) {
        if flip {
            mesh.indices.extend([base, base + k + 1, base + k]);
        } else {
            mesh.indices.extend([base, base + k, base + k + 1]);
        }
    }
}

/// Hauteur (m) au-dessus de laquelle un château découvert reçoit des créneaux.
const CRENEAUX_MIN_HAUTEUR: f64 = 7.0;
/// Un merlon (longueur, hauteur, épaisseur) et le vide qui le suit, en mètres (**supposés**).
const MERLON: [f64; 3] = [1.0, 0.9, 0.55];
const CRENEAU: f64 = 0.8;

/// Couronne un château découvert (donjon, tour) de merlons posés tout autour de son emprise.
fn creneler(mesh: &mut BuildingMesh, b: &Building, ground_h: f64, center: [f64; 2]) {
    if b.fiche.nature != crate::fiche::Nature::Chateau || b.height < CRENEAUX_MIN_HAUTEUR {
        return;
    }
    let mut ring = b.footprint.clone();
    if signed_area(&ring) < 0.0 {
        ring.reverse();
    }
    let avec_roles = !mesh.roles.is_empty();
    let [long, haut, epais] = MERLON;
    let top = ground_h + b.height;
    let h = top + haut;
    // On avance le long du périmètre : une tour ronde à petites facettes a des créneaux réguliers.
    let mut reste = 0.0;
    for i in 0..ring.len() {
        let (p, q) = (ring[i], ring[(i + 1) % ring.len()]);
        let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
        let len = dx.hypot(dy);
        if len < MERGE_DIST {
            continue;
        }
        let (u, dedans) = ([dx / len, dy / len], [-dy / len, dx / len]);
        let mut t = reste;
        while t < len {
            let t1 = (t + long).min(len + 0.3);
            let coin = |s: f64, e: f64, alt: f64| -> [f32; 3] {
                [
                    (p[0] + u[0] * s + dedans[0] * e - center[0]) as f32,
                    alt as f32,
                    (-(p[1] + u[1] * s + dedans[1] * e - center[1])) as f32,
                ]
            };
            let dehors = [-dedans[0] as f32, 0.0, dedans[1] as f32];
            let fil = [u[0] as f32, 0.0, -u[1] as f32];
            let faces = [
                ([(t, 0.0), (t1, 0.0)], dehors),
                ([(t1, epais), (t, epais)], [-dehors[0], 0.0, -dehors[2]]),
                ([(t1, 0.0), (t1, epais)], fil),
                ([(t, epais), (t, 0.0)], [-fil[0], 0.0, -fil[2]]),
            ];
            for ([(sa, ea), (sb, eb)], n) in faces {
                push_face(
                    mesh,
                    &[
                        coin(sa, ea, top),
                        coin(sb, eb, top),
                        coin(sb, eb, h),
                        coin(sa, ea, h),
                    ],
                    n,
                );
            }
            push_face(
                mesh,
                &[
                    coin(t, 0.0, h),
                    coin(t1, 0.0, h),
                    coin(t1, epais, h),
                    coin(t, epais, h),
                ],
                [0.0, 1.0, 0.0],
            );
            t += long + CRENEAU;
        }
        reste = (t - len).clamp(0.0, long + CRENEAU);
    }
    if avec_roles {
        mesh.roles.resize(mesh.positions.len(), ROLE_WALL);
    }
}

/// Comme [`extrude_at`], mais les petites emprises rectangulaires reçoivent un **toit à deux pans** (faîtage selon l'axe
/// long) : les murs montent à l'égout, le faîtage est à la hauteur totale du bâtiment (la `hauteur` de la BD TOPO est celle du
/// point haut). Les autres bâtiments gardent le toit plat. La forme du toit est une hypothèse de modélisation, **pas une
/// donnée** (voir [`GABLE_RISE_RATIO`]).
pub fn extrude_roofed_at(b: &Building, ground_h: f64, center: [f64; 2]) -> BuildingMesh {
    extrude_with_roof(b, ground_h, center, roof_kind(b))
}

/// Forme du toit en pente.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoofKind {
    /// Deux pans et deux pignons verticaux.
    Gable,
    /// Quatre pans de même pente (toit en croupe) ; pyramide si l'emprise est presque carrée.
    Hip,
}

/// Part (en %) des petits bâtiments rectangulaires qui reçoivent un toit en croupe plutôt qu'à deux pans.
/// NON VÉRIFIÉ : choix à l'estime, la BD TOPO ne donne pas la forme des toits.
pub const HIP_SHARE_PERCENT: u64 = 35;

/// Forme du toit d'un bâtiment : tirée de façon **déterministe** de la position de son centroïde (mêmes bâtiments, mêmes toits à
/// chaque lancement). Une hypothèse de modélisation, pas une donnée.
pub fn roof_kind(b: &Building) -> RoofKind {
    let [cx, cy] = centroid(&b.footprint);
    // Mélange de bits (type splitmix64) des coordonnées arrondies au demi-mètre.
    let mut h = ((cx * 2.0).floor() as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ ((cy * 2.0).floor() as i64 as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 30;
    h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^= h >> 31;
    // Les maisons d'avant-guerre ont surtout des pignons.
    let croupes = if (1..1945).contains(&b.fiche.annee) {
        HIP_SHARE_PERCENT / 2
    } else {
        HIP_SHARE_PERCENT
    };
    if h % 100 < croupes {
        RoofKind::Hip
    } else {
        RoofKind::Gable
    }
}

/// Comme [`extrude_roofed_at`] avec une forme de toit imposée (si le bâtiment est éligible au toit en pente, sinon toit plat).
pub fn extrude_with_roof(
    b: &Building,
    ground_h: f64,
    center: [f64; 2],
    kind: RoofKind,
) -> BuildingMesh {
    if gable_rise(b).is_some() {
        return roof_mesh(b, ground_h, center, kind, 0.0);
    }
    match toits_a_ailes(b) {
        Some(t) => mesh_a_ailes(b, &t, ground_h, center, 0.0),
        None => mesh_en_biais(b, ground_h, center)
            .or_else(|| toit_en_retrait(b, ground_h, center, 0.0))
            .unwrap_or_else(|| {
                let mut m = extrude_at(b, ground_h, center);
                creneler(&mut m, b, ground_h, center);
                m
            }),
    }
}

/// Contour décalé de `d` mètres vers l'intérieur (vers l'extérieur si `d` est négatif), sommet pour sommet. `ring` est
/// parcouru dans le sens direct. `None` si un angle est trop aigu pour se décaler.
fn decale(ring: &[[f64; 2]], d: f64) -> Option<Vec<[f64; 2]>> {
    let n = ring.len();
    let normale = |a: [f64; 2], b: [f64; 2]| {
        let (x, y) = (b[0] - a[0], b[1] - a[1]);
        let l = x.hypot(y).max(1e-9);
        [-y / l, x / l]
    };
    (0..n)
        .map(|i| {
            let (avant, p, apres) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
            let (a, b) = (normale(avant, p), normale(p, apres));
            let k = 1.0 + a[0] * b[0] + a[1] * b[1];
            (k > 0.3).then(|| [p[0] + d * (a[0] + b[0]) / k, p[1] + d * (a[1] + b[1]) / k])
        })
        .collect()
}

fn se_croisent(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    cross(a, b, c) * cross(a, b, d) < 0.0 && cross(c, d, a) * cross(c, d, b) < 0.0
}

/// Le contour rentré reste-t-il une figure simple, dans le même sens que l'original ?
fn retrait_sain(ring: &[[f64; 2]], rentre: &[[f64; 2]]) -> bool {
    let n = ring.len();
    let meme_sens = (0..n).all(|i| {
        let j = (i + 1) % n;
        (ring[j][0] - ring[i][0]) * (rentre[j][0] - rentre[i][0])
            + (ring[j][1] - ring[i][1]) * (rentre[j][1] - rentre[i][1])
            > 0.0
    });
    let sans_croisement = (0..n).all(|i| {
        (i + 2..n).all(|j| {
            (i == 0 && j == n - 1)
                || !se_croisent(
                    rentre[i],
                    rentre[(i + 1) % n],
                    rentre[j],
                    rentre[(j + 1) % n],
                )
        })
    });
    meme_sens && sans_croisement && rentre.iter().all(|&p| dans_anneau(ring, p))
}

/// Contour d'une maison au toit en retrait : sens direct, sans les points doublés ni ceux posés au milieu d'un mur
/// droit. Une arête très courte s'effondre dès qu'on rentre le contour et arrêterait le toit bien avant le faîte : on la
/// gomme. Les murs, la porte et le toit suivent **ce** contour : un mur laissé à l'emprise brute percerait le toit.
fn contour_simplifie(footprint: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut ring = footprint.to_vec();
    if signed_area(&ring) < 0.0 {
        ring.reverse();
    }
    ring.dedup_by(|a, b| (a[0] - b[0]).hypot(a[1] - b[1]) < 0.9);
    if ring.len() > 3 {
        let (a, z) = (ring[0], ring[ring.len() - 1]);
        if (a[0] - z[0]).hypot(a[1] - z[1]) < 0.9 {
            ring.pop();
        }
    }
    let mut i = 0;
    while ring.len() > 3 && i < ring.len() {
        let n = ring.len();
        let (a, p, c) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
        let longueurs = (p[0] - a[0]).hypot(p[1] - a[1]) * (c[0] - p[0]).hypot(c[1] - p[1]);
        if cross(a, p, c).abs() < 0.05 * longueurs {
            ring.remove(i);
        } else {
            i += 1;
        }
    }
    ring
}

/// Toit d'une maison au plan quelconque : un pan le long de chaque mur, qui rentre jusqu'à un petit faîte plat. Sans lui
/// ces maisons restent des boîtes. Pas pour les monuments, hangars et commerces, ni pour un toit relevé plat par l'IGN.
fn toit_en_retrait(
    b: &Building,
    ground_h: f64,
    center: [f64; 2],
    overhang: f64,
) -> Option<BuildingMesh> {
    use crate::fiche::Style;
    let aire = signed_area(&b.footprint);
    let style = crate::fiche::style(&b.fiche, aire.abs(), house_hash(b));
    let ecarte = match b.fiche.toit {
        Some(m) => m < TOIT_PLAT || !(GABLE_MIN_AREA..=MESURE_MAX_AREA).contains(&aire.abs()),
        None => !(GABLE_MIN_AREA..=BIAIS_MAX_AREA).contains(&aire.abs()),
    };
    // Les rectangles sont jugés par [`gable_rise`] : un grand rectangle reste plat à dessein.
    // Un toit relevé par l'IGN vaut aussi pour les grandes maisons de ville, plus hautes.
    let haut_max = if b.fiche.toit.is_some() {
        25.0
    } else {
        GABLE_MAX_HEIGHT
    };
    if ecarte
        || matches!(style, Style::Monument | Style::Hangar | Style::Commerce)
        || !(2.5..=haut_max).contains(&b.height)
        || oriented_rect(&b.footprint).is_none_or(|r| r.fill >= GABLE_MIN_FILL)
    {
        return None;
    }
    let ring = contour_simplifie(&b.footprint);
    if ring.len() < 3 {
        return None;
    }
    let perimetre: f64 = (0..ring.len())
        .map(|i| {
            let (a, c) = (ring[i], ring[(i + 1) % ring.len()]);
            (c[0] - a[0]).hypot(c[1] - a[1])
        })
        .sum();
    let large = signed_area(&ring).abs() / perimetre;
    // Le retrait le plus grand qui laisse un contour simple, trouvé par dichotomie : les pans montent alors jusqu'à une
    // arête de faîte étroite, et non jusqu'à une terrasse.
    let rentre = |d: f64| decale(&ring, d).filter(|r| retrait_sain(&ring, r));
    rentre(0.3 * large)?;
    let (mut bas_d, mut haut_d) = (0.3 * large, 2.0 * large);
    for _ in 0..14 {
        let m = 0.5 * (bas_d + haut_d);
        if rentre(m).is_some() {
            bas_d = m;
        } else {
            haut_d = m;
        }
    }
    let d = 0.95 * bas_d;
    let faite = rentre(d)?;
    let rise = b
        .fiche
        .toit
        .map_or(0.9 * d, f64::from)
        .clamp(0.6, 5.0)
        .min(0.45 * b.height);
    let egout_m = b.height - rise;
    let eave = Building {
        footprint: ring.clone(),
        height: egout_m,
        ground: b.ground,
        fiche: b.fiche,
    };
    let mut mesh = extrude_core(&eave, ground_h, center, false);
    let pt = |p: [f64; 2], alt: f64| -> [f32; 3] {
        [
            (p[0] - center[0]) as f32,
            alt as f32,
            (-(p[1] - center[1])) as f32,
        ]
    };
    // Sur une bande étroite et longue (murs non parallèles), le haut sera un petit faîtage, pris sur la montée : le point
    // haut reste la hauteur donnée.
    let faitage = oriented_rect(&faite)
        .filter(|r| r.half_short <= 1.6 && r.half_long >= 1.5 * r.half_short)
        .map(|r| {
            let cap = (0.5 * r.half_short).min(0.4).min(0.4 * rise);
            (r, cap)
        });
    let montee = rise - faitage.as_ref().map_or(0.0, |f| f.1);
    let haut = ground_h + egout_m + montee;
    let debord = decale(&ring, -overhang).unwrap_or_else(|| ring.clone());
    let bas = ground_h + egout_m - overhang * montee / d;
    let n = ring.len();
    let egout_alt = ground_h + egout_m;
    for i in 0..n {
        let j = (i + 1) % n;
        // Débord puis pan : la couverture passe exactement par le haut du mur, quelle que soit la pente du pan. D'un seul
        // tenant du débord au faîte, un faîte resserré la ferait passer dessous et le mur la percerait.
        push_face(
            &mut mesh,
            &[
                pt(debord[i], bas),
                pt(debord[j], bas),
                pt(ring[j], egout_alt),
                pt(ring[i], egout_alt),
            ],
            [0.0, 1.0, 0.0],
        );
        push_face(
            &mut mesh,
            &[
                pt(ring[i], egout_alt),
                pt(ring[j], egout_alt),
                pt(faite[j], haut),
            ],
            [0.0, 1.0, 0.0],
        );
        push_face(
            &mut mesh,
            &[
                pt(ring[i], egout_alt),
                pt(faite[j], haut),
                pt(faite[i], haut),
            ],
            [0.0, 1.0, 0.0],
        );
    }
    // Le haut : un petit faîtage à deux versants le long de l'axe, ou, sur un plan en L au haut large, un dessus plat.
    // Les pans restent plans dans les deux cas.
    match faitage {
        Some((r, cap)) => {
            // Le faîtage s'arrête avant les bouts : ils finissent en croupe, pas en petit pignon.
            let demi = (r.half_long - r.half_short).max(0.0);
            let sur_axe = |q: [f64; 2]| {
                let t = (q[0] - r.centre[0]) * r.u[0] + (q[1] - r.centre[1]) * r.u[1];
                let t = t.clamp(-demi, demi);
                [r.centre[0] + t * r.u[0], r.centre[1] + t * r.u[1]]
            };
            let arete = haut + cap;
            for i in 0..n {
                let j = (i + 1) % n;
                let (pi, pj) = (sur_axe(faite[i]), sur_axe(faite[j]));
                push_face(
                    &mut mesh,
                    &[pt(faite[i], haut), pt(faite[j], haut), pt(pj, arete)],
                    [0.0, 1.0, 0.0],
                );
                push_face(
                    &mut mesh,
                    &[pt(faite[i], haut), pt(pj, arete), pt(pi, arete)],
                    [0.0, 1.0, 0.0],
                );
            }
        }
        None => {
            for t in triangulate(&faite) {
                push_face(
                    &mut mesh,
                    &[
                        pt(faite[t[0] as usize], haut),
                        pt(faite[t[1] as usize], haut),
                        pt(faite[t[2] as usize], haut),
                    ],
                    [0.0, 1.0, 0.0],
                );
            }
        }
    }
    Some(mesh)
}

/// Les bouches des souches de cheminée de la maison détaillée, dans le repère de [`extrude_detailed_at`] : d'où sort la
/// fumée. `sol` est l'altitude du terrain au centre du bâtiment.
pub fn cheminees(b: &Building, sol: f64, center: [f64; 2]) -> Vec<[f32; 3]> {
    let m = extrude_detailed_at(b, sol, center, sol);
    let briques: Vec<[f32; 3]> = m
        .positions
        .iter()
        .zip(&m.roles)
        .filter(|(_, r)| **r == ROLE_BRICK)
        .map(|(p, _)| *p)
        .collect();
    // Une souche fait cinq faces de quatre sommets, le dessus en dernier.
    briques
        .as_chunks::<20>()
        .0
        .iter()
        .map(|s| std::array::from_fn(|k| s[16..].iter().map(|p| p[k]).sum::<f32>() / 4.0))
        .collect()
}

/// Souche de cheminée en brique, carrée de `2 × hw`, centrée sur `c` (plan) et orientée selon `u`, de `bas` à `haut`.
fn souche(
    mesh: &mut BuildingMesh,
    c: [f64; 2],
    u: [f64; 2],
    hw: f64,
    [bas, haut]: [f64; 2],
    center: [f64; 2],
) {
    let v = [-u[1], u[0]];
    let coin = |a: f64, b: f64, alt: f64| -> [f32; 3] {
        [
            (c[0] + a * u[0] + b * v[0] - center[0]) as f32,
            alt as f32,
            (-(c[1] + a * u[1] + b * v[1] - center[1])) as f32,
        ]
    };
    let coins = [(-hw, -hw), (hw, -hw), (hw, hw), (-hw, hw)];
    let dehors = [[-v[0], -v[1]], u, v, [-u[0], -u[1]]];
    mesh.roles.resize(mesh.positions.len(), ROLE_WALL);
    for k in 0..4 {
        let ((a1, b1), (a2, b2)) = (coins[k], coins[(k + 1) % 4]);
        push_face(
            mesh,
            &[
                coin(a1, b1, bas),
                coin(a2, b2, bas),
                coin(a2, b2, haut),
                coin(a1, b1, haut),
            ],
            [dehors[k][0] as f32, 0.0, -dehors[k][1] as f32],
        );
    }
    let dessus: Vec<[f32; 3]> = coins.iter().map(|&(a, b)| coin(a, b, haut)).collect();
    push_face(mesh, &dessus, [0.0, 1.0, 0.0]);
    mesh.roles.resize(mesh.positions.len(), ROLE_BRICK);
}

/// Cheminée et porte d'une maison au toit en retrait : la souche près d'un bout du faîte, la porte sur le plus long mur.
fn equiper_en_retrait(
    mesh: &mut BuildingMesh,
    b: &Building,
    ground_h: f64,
    center: [f64; 2],
    floor_alt: f64,
) {
    use crate::fiche::Style;
    let h = house_hash(b);
    let aire = signed_area(&b.footprint);
    let style = crate::fiche::style(&b.fiche, aire.abs(), h);
    if matches!(style, Style::Annexe) {
        return;
    }
    let contour = contour_simplifie(&b.footprint);
    let n = contour.len();
    let mur = |i: usize| {
        let (a, c) = (contour[i], contour[(i + 1) % n]);
        (a, c, (c[0] - a[0]).hypot(c[1] - a[1]))
    };
    let Some((a, c, l)) = (0..n).map(mur).max_by(|x, y| x.2.total_cmp(&y.2)) else {
        return;
    };
    if l < 2.5 {
        return;
    }
    let u = [(c[0] - a[0]) / l, (c[1] - a[1]) / l];
    // Normale sortante : à droite de l'arête (le contour est direct).
    let dehors = [u[1], -u[0]];
    if h % 100 < CHIMNEY_SHARE_PERCENT {
        // Du milieu du plus long mur vers le centre : sous le pan, la souche le traverse.
        let m = [(a[0] + c[0]) / 2.0, (a[1] + c[1]) / 2.0];
        let g = centroid(&b.footprint);
        let p = [m[0] + 0.75 * (g[0] - m[0]), m[1] + 0.75 * (g[1] - m[1])];
        if dans_anneau(&contour, p) {
            let top = ground_h + b.height;
            souche(mesh, p, u, 0.3, [top - 1.6, top + 0.8], center);
        }
    }
    let au_mur = |t: f64, alt: f64| -> [f32; 3] {
        [
            (a[0] + t * u[0] + 0.04 * dehors[0] - center[0]) as f32,
            alt as f32,
            (-(a[1] + t * u[1] + 0.04 * dehors[1] - center[1])) as f32,
        ]
    };
    let t = l * if (h >> 9) & 1 == 0 { 0.65 } else { 0.35 };
    mesh.roles.resize(mesh.positions.len(), ROLE_WALL);
    push_face(
        mesh,
        &[
            au_mur(t - 0.5, floor_alt),
            au_mur(t + 0.5, floor_alt),
            au_mur(t + 0.5, floor_alt + 2.1),
            au_mur(t - 0.5, floor_alt + 2.1),
        ],
        [dehors[0] as f32, 0.0, -dehors[1] as f32],
    );
    mesh.roles.resize(mesh.positions.len(), ROLE_DOOR);
}

/// Murs et toit en pente avec un débord de `overhang` mètres (la pente est conservée : l'égout descend d'autant).
fn roof_mesh(
    b: &Building,
    ground_h: f64,
    center: [f64; 2],
    kind: RoofKind,
    overhang: f64,
) -> BuildingMesh {
    let Some(rise) = gable_rise(b) else {
        return extrude_at(b, ground_h, center);
    };
    let Some(r) = oriented_rect(&b.footprint) else {
        return extrude_at(b, ground_h, center);
    };
    let eave = Building {
        footprint: b.footprint.clone(),
        height: egout(b, rise),
        ground: b.ground,
        fiche: b.fiche,
    };
    let mut mesh = extrude_core(&eave, ground_h, center, false);
    let hip = kind == RoofKind::Hip;
    pans(
        &mut mesh,
        &r,
        center,
        ground_h + eave.height + rise,
        rise,
        overhang,
        [hip, hip],
    );
    mesh
}

/// Toit d'un rectangle : deux pans le long de l'axe long, et à chaque bout un pignon vertical ou une croupe (`hip`), avec
/// un débord de `overhang` mètres (la pente est conservée : l'égout descend d'autant). `top_alt` : altitude du faîtage.
fn pans(
    mesh: &mut BuildingMesh,
    r: &OrientedRect,
    center: [f64; 2],
    top_alt: f64,
    rise: f64,
    overhang: f64,
    hip: [bool; 2],
) {
    let v = [-r.u[1], r.u[0]];
    // Point du rectangle : a le long de l'axe long, bb sur la perpendiculaire (depuis le centre), puis repère de rendu.
    let pt = |a: f64, bb: f64, alt: f64| -> [f32; 3] {
        let x = r.centre[0] + a * r.u[0] + bb * v[0];
        let y = r.centre[1] + a * r.u[1] + bb * v[1];
        [
            (x - center[0]) as f32,
            alt as f32,
            (-(y - center[1])) as f32,
        ]
    };
    let ov = overhang.max(0.0);
    let (hl, hs) = (r.half_long + ov, r.half_short + ov);
    let eave_alt = top_alt - rise - ov * rise / r.half_short;
    let (ur, vr) = (
        [r.u[0] as f32, 0.0, -r.u[1] as f32],
        [v[0] as f32, 0.0, -v[1] as f32],
    );
    let (a, b2, c, d) = (
        pt(-hl, -hs, eave_alt),
        pt(hl, -hs, eave_alt),
        pt(hl, hs, eave_alt),
        pt(-hl, hs, eave_alt),
    );
    // Une croupe raccourcit le faîtage de la demi-largeur : les pans ont tous la même pente.
    let mut lo = if hip[0] { -hl + hs } else { -hl };
    let mut hi = if hip[1] { hl - hs } else { hl };
    if hi - lo < 0.1 {
        (lo, hi) = ((lo + hi) * 0.5, (lo + hi) * 0.5);
    }
    let (r1, r2) = (pt(lo, 0.0, top_alt), pt(hi, 0.0, top_alt));
    let sud = [-vr[0], 1.0, -vr[2]];
    let nord = [vr[0], 1.0, vr[2]];
    if hi - lo < 0.1 {
        push_face(mesh, &[a, b2, r1], sud);
        push_face(mesh, &[c, d, r1], nord);
    } else {
        push_face(mesh, &[a, b2, r2, r1], sud);
        push_face(mesh, &[c, d, r1, r2], nord);
    }
    // Bouts : pan de croupe, ou pignon vertical à l'aplomb du mur (le toit le déborde, pas la maçonnerie).
    let mur_alt = top_alt - rise;
    for (bout, sens, croupe) in [(0, -1.0, [d, a, r1]), (1, 1.0, [b2, c, r2])] {
        if hip[bout] {
            push_face(mesh, &croupe, [sens * ur[0], 1.0, sens * ur[2]]);
        } else {
            let au_mur = f64::from(sens) * r.half_long;
            push_face(
                mesh,
                &[
                    pt(au_mur, -r.half_short, mur_alt),
                    pt(au_mur, r.half_short, mur_alt),
                    pt(au_mur, 0.0, top_alt),
                ],
                [sens * ur[0], 0.0, sens * ur[2]],
            );
        }
    }
}

/// Aire (m²) maximale d'une emprise à plusieurs ailes qui reçoit des toits en pente (fermes, longères, églises).
pub const AILES_MAX_AREA: f64 = 1_500.0;
/// Hauteur maximale (m) d'un bâtiment à ailes et toits en pente (une nef d'église).
pub const AILES_MAX_HEIGHT: f64 = 15.0;

/// Une aile : rectangle aligné sur les axes du bâtiment, en `(a, b)` : le long de la plus longue arête et en travers.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Aile {
    a: [f64; 2],
    b: [f64; 2],
}

/// Toits d'une emprise à angles droits (L, T, U, décrochements) que le rectangle simple ne couvre pas.
struct Toits {
    /// Axe des `a`, en repère local.
    u: [f64; 2],
    /// Les ailes, la plus grande d'abord. Elles se recouvrent : leur réunion forme les noues.
    ailes: Vec<Aile>,
    /// Montée (m) par mètre en travers, commune à toutes les ailes, pour que les pans se rejoignent.
    pente: f64,
    /// Hauteur (m) du plus haut faîtage au-dessus de l'égout.
    montee: f64,
}

impl Toits {
    /// Le rectangle orienté d'une aile (axe long en premier).
    fn rectangle(&self, w: &Aile) -> OrientedRect {
        let v = [-self.u[1], self.u[0]];
        let (ma, mb) = ((w.a[0] + w.a[1]) * 0.5, (w.b[0] + w.b[1]) * 0.5);
        let (la, lb) = (w.a[1] - w.a[0], w.b[1] - w.b[0]);
        let centre = [ma * self.u[0] + mb * v[0], ma * self.u[1] + mb * v[1]];
        let (u, long, court) = if la >= lb {
            (self.u, la, lb)
        } else {
            (v, lb, la)
        };
        OrientedRect {
            centre,
            u,
            half_long: long * 0.5,
            half_short: court * 0.5,
            fill: 1.0,
        }
    }

    /// Croupe ou pignon à chaque bout de l'aile `i` : un pignon seulement là où aucune autre aile ne s'appuie, et si le
    /// bâtiment est à pignons.
    fn bouts(&self, i: usize, pignons: bool) -> [bool; 2] {
        let w = &self.ailes[i];
        let en_a = w.a[1] - w.a[0] >= w.b[1] - w.b[0];
        [0, 1].map(|bout| {
            let touchee = self.ailes.iter().enumerate().any(|(j, o)| {
                let (long, court, o_long, o_court) = if en_a {
                    (w.a, w.b, o.a, o.b)
                } else {
                    (w.b, w.a, o.b, o.a)
                };
                let x = long[bout];
                j != i
                    && o_long[0] < x + 0.3
                    && o_long[1] > x - 0.3
                    && o_court[0] < court[1] - 0.1
                    && o_court[1] > court[0] + 0.1
            });
            touchee || !pignons
        })
    }
}

/// Le point est-il dans l'anneau ? (parité des arêtes croisées).
fn dans_anneau(ring: &[[f64; 2]], p: [f64; 2]) -> bool {
    let mut dedans = false;
    for i in 0..ring.len() {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
        {
            dedans = !dedans;
        }
    }
    dedans
}

/// Rectangles maximaux qui couvrent une emprise (déjà en repère `(a, b)`) à angles droits, le plus grand d'abord ; `None`
/// si un mur d'au moins 2 m est en biais ou si l'emprise est trop découpée.
fn ailes(local: &[[f64; 2]]) -> Option<Vec<Aile>> {
    /// Sinus de l'écart toléré à l'angle droit (environ 14°).
    const BIAIS: f64 = 0.25;
    /// Deux décrochements plus proches que cela (m) sont le même mur.
    const CRAN: f64 = 1.2;
    const CRANS_MAX: usize = 16;
    for i in 0..local.len() {
        let (p, q) = (local[i], local[(i + 1) % local.len()]);
        let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
        let len = dx.hypot(dy);
        if len > 2.0 && dx.abs().min(dy.abs()) > BIAIS * len {
            return None;
        }
    }
    let crans = |axe: usize| {
        let mut v: Vec<f64> = local.iter().map(|p| p[axe]).collect();
        v.sort_by(f64::total_cmp);
        let mut groupes: Vec<(f64, f64, f64)> = Vec::new(); // début, somme, nombre
        for x in v {
            match groupes.last_mut() {
                Some(g) if x - g.0 < CRAN => {
                    g.1 += x;
                    g.2 += 1.0;
                }
                _ => groupes.push((x, x, 1.0)),
            }
        }
        groupes.iter().map(|g| g.1 / g.2).collect::<Vec<f64>>()
    };
    let (ca, cb) = (crans(0), crans(1));
    if !(2..=CRANS_MAX).contains(&ca.len()) || !(2..=CRANS_MAX).contains(&cb.len()) {
        return None;
    }
    let (nx, ny) = (ca.len() - 1, cb.len() - 1);
    let plein: Vec<bool> = (0..nx * ny)
        .map(|k| {
            let (i, j) = (k % nx, k / nx);
            dans_anneau(
                local,
                [(ca[i] + ca[i + 1]) * 0.5, (cb[j] + cb[j + 1]) * 0.5],
            )
        })
        .collect();
    let colonne = |i: usize, j0: usize, j1: usize| (j0..=j1).all(|j| plein[j * nx + i]);
    let mut rects: Vec<(f64, [usize; 4])> = Vec::new();
    for i0 in 0..nx {
        for i1 in i0..nx {
            let mut j = 0;
            while j < ny {
                let ligne = |j: usize| (i0..=i1).all(|i| plein[j * nx + i]);
                if !ligne(j) {
                    j += 1;
                    continue;
                }
                let j0 = j;
                while j + 1 < ny && ligne(j + 1) {
                    j += 1;
                }
                // Maximal : ni élargissable à gauche, ni à droite.
                if !(i0 > 0 && colonne(i0 - 1, j0, j) || i1 + 1 < nx && colonne(i1 + 1, j0, j)) {
                    let aire = (ca[i1 + 1] - ca[i0]) * (cb[j + 1] - cb[j0]);
                    rects.push((aire, [i0, i1, j0, j]));
                }
                j += 1;
            }
        }
    }
    rects.sort_by(|x, y| y.0.total_cmp(&x.0));
    let mut couvert = vec![false; nx * ny];
    let mut out = Vec::new();
    for (_, [i0, i1, j0, j1]) in rects {
        let mut utile = false;
        for j in j0..=j1 {
            for i in i0..=i1 {
                utile |= !couvert[j * nx + i];
                couvert[j * nx + i] = true;
            }
        }
        if utile {
            out.push(Aile {
                a: [ca[i0], ca[i1 + 1]],
                b: [cb[j0], cb[j1 + 1]],
            });
        }
    }
    (!out.is_empty()).then_some(out)
}

/// Toits à plusieurs ailes d'un bâtiment que [`gable_rise`] laisse plat, sinon `None`.
fn toits_a_ailes(b: &Building) -> Option<Toits> {
    let area = signed_area(&b.footprint).abs();
    let ecarte = match b.fiche.toit {
        Some(m) => m < TOIT_PLAT || !(GABLE_MIN_AREA..=MESURE_MAX_AREA).contains(&area),
        None => {
            !(GABLE_MIN_AREA..=AILES_MAX_AREA).contains(&area)
                || !(3.0..=AILES_MAX_HEIGHT).contains(&b.height)
        }
    };
    if ecarte {
        return None;
    }
    let u = oriented_rect(&b.footprint)?.u;
    let local: Vec<[f64; 2]> = b
        .footprint
        .iter()
        .map(|p| [p[0] * u[0] + p[1] * u[1], p[1] * u[0] - p[0] * u[1]])
        .collect();
    // Une seule aile : c'est un rectangle, jugé par [`gable_rise`] (un immeuble rectangulaire garde son toit plat).
    let ailes = ailes(&local).filter(|a| a.len() >= 2)?;
    let demi = |w: &Aile| (w.a[1] - w.a[0]).min(w.b[1] - w.b[0]) * 0.5;
    let large = ailes.iter().map(demi).fold(0.0, f64::max);
    if large < 1.5 {
        return None;
    }
    // Même pente pour toutes : 35° au plus, moins si le faîtage montait de plus de 5 m ou de la moitié de la hauteur.
    let pente = match b.fiche.toit {
        Some(m) => pente_mesuree(m, large),
        None => (2.0 * GABLE_RISE_RATIO)
            .min(5.0 / large)
            .min(0.5 * b.height / large),
    };
    Some(Toits {
        u,
        montee: pente * large,
        pente,
        ailes,
    })
}

/// Aire (m²) maximale d'un quadrilatère en biais qui reçoit deux pans.
pub const BIAIS_MAX_AREA: f64 = 600.0;

/// Les quatre coins d'une emprise convexe à quatre côtés (sommets alignés et arêtes minuscules ignorés), sens direct.
fn quadrilatere(ring: &[[f64; 2]]) -> Option<[[f64; 2]; 4]> {
    let mut r: Vec<[f64; 2]> = ring.to_vec();
    if signed_area(&r) < 0.0 {
        r.reverse();
    }
    let tour = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| {
        let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
        (u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1])
    };
    // On retire un à un les sommets qui ne tournent presque pas (moins de 12°).
    while r.len() > 4 {
        let n = r.len();
        let (i, t) = (0..n)
            .map(|i| (i, tour(r[(i + n - 1) % n], r[i], r[(i + 1) % n]).abs()))
            .min_by(|a, b| a.1.total_cmp(&b.1))?;
        if t > 0.21 {
            return None;
        }
        r.remove(i);
    }
    let convexe = r.len() == 4 && (0..4).all(|i| tour(r[i], r[(i + 1) % 4], r[(i + 2) % 4]) > 0.3);
    convexe.then(|| [r[0], r[1], r[2], r[3]])
}

/// Deux pans sur un quadrilatère en biais : le faîtage joint les milieux des deux côtés les plus courts, qui portent les
/// pignons. `None` si le bâtiment ne s'y prête pas.
fn mesh_en_biais(b: &Building, ground_h: f64, center: [f64; 2]) -> Option<BuildingMesh> {
    let area = signed_area(&b.footprint).abs();
    let ecarte = match b.fiche.toit {
        Some(m) => m < TOIT_PLAT || !(GABLE_MIN_AREA..=MESURE_MAX_AREA).contains(&area),
        None => {
            !(GABLE_MIN_AREA..=BIAIS_MAX_AREA).contains(&area)
                || !(3.0..=GABLE_MAX_HEIGHT).contains(&b.height)
        }
    };
    if ecarte {
        return None;
    }
    // Un rectangle est jugé par [`gable_rise`] : ici, seulement les emprises vraiment en biais.
    if oriented_rect(&b.footprint)?.fill >= GABLE_MIN_FILL {
        return None;
    }
    let mut q = quadrilatere(&b.footprint)?;
    let long = |a: [f64; 2], b: [f64; 2]| (b[0] - a[0]).hypot(b[1] - a[1]);
    // Les pignons sur les côtés 1-2 et 3-0 : les plus courts.
    if long(q[1], q[2]) + long(q[3], q[0]) > long(q[0], q[1]) + long(q[2], q[3]) {
        q.rotate_left(1);
    }
    let largeur = (long(q[1], q[2]) + long(q[3], q[0])) * 0.5;
    if largeur < 3.0 {
        return None;
    }
    let rise = match b.fiche.toit {
        Some(m) => pente_mesuree(m, largeur * 0.5) * largeur * 0.5,
        None => (GABLE_RISE_RATIO * largeur)
            .clamp(0.8, 3.5)
            .min(0.5 * b.height),
    };
    let eave = Building {
        footprint: b.footprint.clone(),
        height: egout(b, rise),
        ground: b.ground,
        fiche: b.fiche,
    };
    let mut mesh = extrude_core(&eave, ground_h, center, true);
    let (egout, faite) = (ground_h + eave.height, ground_h + eave.height + rise);
    let pt = |p: [f64; 2], alt: f64| -> [f32; 3] {
        [
            (p[0] - center[0]) as f32,
            alt as f32,
            (-(p[1] - center[1])) as f32,
        ]
    };
    let milieu = |a: [f64; 2], b: [f64; 2]| [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
    let (m1, m2) = (milieu(q[1], q[2]), milieu(q[3], q[0]));
    // L'extérieur d'un côté du sens direct est à sa droite ; en repère de rendu, z = −nord.
    let dehors = |a: [f64; 2], b: [f64; 2], monte: f32| {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l = dx.hypot(dy).max(1e-9);
        [(dy / l) as f32, monte, (dx / l) as f32]
    };
    for (a, b, pres_de_a, pres_de_b) in [(q[0], q[1], m2, m1), (q[2], q[3], m1, m2)] {
        push_face(
            &mut mesh,
            &[
                pt(a, egout),
                pt(b, egout),
                pt(pres_de_b, faite),
                pt(pres_de_a, faite),
            ],
            dehors(a, b, 1.0),
        );
    }
    for (a, b, m) in [(q[1], q[2], m1), (q[3], q[0], m2)] {
        push_face(
            &mut mesh,
            &[pt(a, egout), pt(b, egout), pt(m, faite)],
            dehors(a, b, 0.0),
        );
    }
    Some(mesh)
}

/// Murs jusqu'à l'égout puis les toits des ailes.
fn mesh_a_ailes(
    b: &Building,
    t: &Toits,
    ground_h: f64,
    center: [f64; 2],
    overhang: f64,
) -> BuildingMesh {
    let eave = Building {
        footprint: b.footprint.clone(),
        height: egout(b, t.montee),
        ground: b.ground,
        fiche: b.fiche,
    };
    // Le plafond plat à l'égout bouche tout jour entre les ailes ; il est caché sous elles.
    let mut mesh = extrude_core(&eave, ground_h, center, true);
    let pignons = roof_kind(b) == RoofKind::Gable;
    let egout = ground_h + eave.height;
    for (i, w) in t.ailes.iter().enumerate() {
        let r = t.rectangle(w);
        let rise = t.pente * r.half_short;
        pans(
            &mut mesh,
            &r,
            center,
            egout + rise,
            rise,
            overhang,
            t.bouts(i, pignons),
        );
    }
    mesh
}

/// Hachage déterministe de l'emprise (centroïde arrondi au demi-mètre) pour les choix de détail (cheminée, côté).
pub fn house_hash(b: &Building) -> u64 {
    let [cx, cy] = centroid(&b.footprint);
    let mut h = ((cx * 2.0).floor() as i64 as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ ((cy * 2.0).floor() as i64 as u64).wrapping_mul(0xA076_1D64_78BD_642F);
    h ^= h >> 32;
    h = h.wrapping_mul(0xE703_7ED1_A0B4_28DB);
    h ^ (h >> 29)
}

/// Part (en %) des maisons détaillées assez grandes qui ont une lucarne sur le pan sud. NON VÉRIFIÉ : choix à l'estime.
pub const DORMER_SHARE_PERCENT: u64 = 40;

/// Part (en %) des maisons détaillées qui ont une cheminée. NON VÉRIFIÉ : choix à l'estime.
pub const CHIMNEY_SHARE_PERCENT: u64 = 70;

/// Hauteur minimale (m) d'un immeuble pour recevoir des balcons : trois étages au moins.
pub const BALCONY_MIN_HEIGHT: f64 = 3.0 * FLOOR_HEIGHT - 0.5;
/// Longueur minimale (m) de la façade sud pour recevoir des balcons.
pub const BALCONY_MIN_FACADE: f64 = 8.0;
/// Profondeur (m) d'un balcon, épaisseur de sa dalle et hauteur de son garde-corps (**supposées**, pas des données).
pub const BALCONY_DEPTH: f64 = 1.2;
pub const BALCONY_SLAB: f64 = 0.15;
pub const BALCONY_RAIL: f64 = 1.0;

/// Ajoute des **balcons** sur la façade sud d'un immeuble rectangulaire à toit plat : à chaque étage sauf le rez-de-chaussée,
/// une travée sur deux (la parité vient du hachage de la position), une dalle (rôle mur) et un garde-corps vitré (rôle verre)
/// sur trois côtés. Ne fait rien pour un bâtiment de moins de [`BALCONY_MIN_HEIGHT`], de façade de moins de
/// [`BALCONY_MIN_FACADE`] ou à toit en pente (les maisons ont leurs propres éléments). Position, taille et répartition sont
/// **supposées** : la BD TOPO ne donne ni balcons ni façades.
fn add_balconies(
    mesh: &mut BuildingMesh,
    b: &Building,
    ground_h: f64,
    floor_alt: f64,
    center: [f64; 2],
    r: &OrientedRect,
) {
    let len = r.half_long * 2.0;
    // Les étages se comptent depuis le sol **visible** `floor_alt` (le pied du mur `ground_h` peut être enfoncé : la vue enterre
    // les bâtiments de 3 m et les rallonge d'autant, un étage enterré ne porte pas de balcon).
    let visible = ground_h + b.height - floor_alt;
    if visible < BALCONY_MIN_HEIGHT || len < BALCONY_MIN_FACADE {
        return;
    }
    mesh.roles.resize(mesh.positions.len(), ROLE_WALL);
    let v = [-r.u[1], r.u[0]];
    let pt = |a: f64, bb: f64, alt: f64| -> [f32; 3] {
        let x = r.centre[0] + a * r.u[0] + bb * v[0];
        let y = r.centre[1] + a * r.u[1] + bb * v[1];
        [
            (x - center[0]) as f32,
            alt as f32,
            (-(y - center[1])) as f32,
        ]
    };
    let (ur, vr) = (
        [r.u[0] as f32, 0.0, -r.u[1] as f32],
        [v[0] as f32, 0.0, -v[1] as f32],
    );
    // Vers le sud : direction −v (comme la lucarne et la porte des maisons).
    let south = [-vr[0], 0.0, -vr[2]];
    let storeys = ((visible / FLOOR_HEIGHT).floor() as usize).min(12);
    let bays = (len / BAY_WIDTH).floor().max(1.0) as usize;
    let bay_w = len / bays as f64;
    let hw = (bay_w * 0.35).min(1.2);
    let parity = (house_hash(b) & 1) as usize;
    let (b0, b1) = (-r.half_short, -r.half_short - BALCONY_DEPTH);
    for bay in (0..bays).filter(|i| i % 2 == parity) {
        let a0 = -r.half_long + (bay as f64 + 0.5) * bay_w;
        let (al, ar) = (a0 - hw, a0 + hw);
        for floor in 1..storeys {
            let z = floor_alt + floor as f64 * FLOOR_HEIGHT;
            let (zb, zr) = (z - BALCONY_SLAB, z + BALCONY_RAIL);
            let start = mesh.positions.len();
            // Dalle : dessus, dessous, front, deux côtés.
            push_face(
                mesh,
                &[pt(al, b0, z), pt(ar, b0, z), pt(ar, b1, z), pt(al, b1, z)],
                [0.0, 1.0, 0.0],
            );
            push_face(
                mesh,
                &[
                    pt(al, b0, zb),
                    pt(ar, b0, zb),
                    pt(ar, b1, zb),
                    pt(al, b1, zb),
                ],
                [0.0, -1.0, 0.0],
            );
            push_face(
                mesh,
                &[pt(al, b1, zb), pt(ar, b1, zb), pt(ar, b1, z), pt(al, b1, z)],
                south,
            );
            push_face(
                mesh,
                &[pt(al, b0, zb), pt(al, b1, zb), pt(al, b1, z), pt(al, b0, z)],
                [-ur[0], 0.0, -ur[2]],
            );
            push_face(
                mesh,
                &[pt(ar, b0, zb), pt(ar, b1, zb), pt(ar, b1, z), pt(ar, b0, z)],
                ur,
            );
            mesh.roles.resize(mesh.positions.len(), ROLE_WALL);
            let rail = mesh.positions.len();
            // Garde-corps vitré : front et deux côtés, au-dessus de la dalle.
            push_face(
                mesh,
                &[pt(al, b1, z), pt(ar, b1, z), pt(ar, b1, zr), pt(al, b1, zr)],
                south,
            );
            push_face(
                mesh,
                &[pt(al, b0, z), pt(al, b1, z), pt(al, b1, zr), pt(al, b0, zr)],
                [-ur[0], 0.0, -ur[2]],
            );
            push_face(
                mesh,
                &[pt(ar, b0, z), pt(ar, b1, z), pt(ar, b1, zr), pt(ar, b0, zr)],
                ur,
            );
            debug_assert!(rail > start);
            mesh.roles.resize(mesh.positions.len(), ROLE_GLASS);
        }
    }
}

/// Maison de **palier de détail proche** : [`extrude_with_roof`] avec débord de toit ([`DETAIL_OVERHANG`]), plus une cheminée
/// en brique sur le faîtage (pour [`CHIMNEY_SHARE_PERCENT`] % des maisons) et une porte sur la face sud. `floor_alt` est l'altitude
/// du sol visible (la porte y repose) ; `ground_h` celle du pied du mur (enfoncé). Les bâtiments qui n'ont pas de toit en pente
/// restent identiques à [`extrude_at`]. Éléments de forme et de position **supposés** (la BD TOPO ne les donne pas).
pub fn extrude_detailed_at(
    b: &Building,
    ground_h: f64,
    center: [f64; 2],
    floor_alt: f64,
) -> BuildingMesh {
    // La maison simple, ou la plus grande aile d'une maison à plusieurs ailes, porte cheminée et porte.
    let simple = gable_rise(b).zip(oriented_rect(&b.footprint));
    let (mut mesh, r, rise, kind, top_alt, lucarne) = if let Some((rise, r)) = simple {
        let kind = roof_kind(b);
        let mesh = roof_mesh(b, ground_h, center, kind, DETAIL_OVERHANG);
        (mesh, r, rise, kind, ground_h + egout(b, rise) + rise, true)
    } else if let Some(t) = toits_a_ailes(b) {
        let mesh = mesh_a_ailes(b, &t, ground_h, center, DETAIL_OVERHANG);
        let r = t.rectangle(&t.ailes[0]);
        let rise = t.pente * r.half_short;
        let [bas, haut] = t.bouts(0, roof_kind(b) == RoofKind::Gable);
        let kind = if bas || haut {
            RoofKind::Hip
        } else {
            RoofKind::Gable
        };
        let top = ground_h + egout(b, t.montee) + rise;
        (mesh, r, rise, kind, top, false)
    } else if let Some(mut mesh) = mesh_en_biais(b, ground_h, center) {
        mesh.roles.resize(mesh.positions.len(), ROLE_WALL);
        return mesh;
    } else if let Some(mut mesh) = toit_en_retrait(b, ground_h, center, DETAIL_OVERHANG) {
        equiper_en_retrait(&mut mesh, b, ground_h, center, floor_alt);
        mesh.roles.resize(mesh.positions.len(), ROLE_WALL);
        return mesh;
    } else {
        // Pas de toit en pente : un immeuble rectangulaire (pas un bâti connu d'avant-guerre) reçoit des balcons, le reste
        // reste identique à `extrude_at`.
        let mut mesh = extrude_at(b, ground_h, center);
        if b.fiche.nature == crate::fiche::Nature::Chateau {
            creneler(&mut mesh, b, ground_h, center);
        } else if let Some(r) =
            oriented_rect(&b.footprint).filter(|_| !(1..1945).contains(&b.fiche.annee))
        {
            add_balconies(&mut mesh, b, ground_h, floor_alt, center, &r);
        }
        return mesh;
    };
    mesh.roles.resize(mesh.positions.len(), ROLE_WALL);
    let v = [-r.u[1], r.u[0]];
    let pt = |a: f64, bb: f64, alt: f64| -> [f32; 3] {
        let x = r.centre[0] + a * r.u[0] + bb * v[0];
        let y = r.centre[1] + a * r.u[1] + bb * v[1];
        [
            (x - center[0]) as f32,
            alt as f32,
            (-(y - center[1])) as f32,
        ]
    };
    let (ur, vr) = (
        [r.u[0] as f32, 0.0, -r.u[1] as f32],
        [v[0] as f32, 0.0, -v[1] as f32],
    );
    let h = house_hash(b);

    // Cheminée en brique, sur le faîtage (au quart de sa longueur, d'un côté ou de l'autre).
    let style = crate::fiche::style(&b.fiche, signed_area(&b.footprint).abs(), h);
    let ancien = matches!(style, Style::Ancien | Style::Reconstruction);
    let cheminees: &[f64] = if matches!(style, Style::Hangar | Style::Annexe | Style::Monument) {
        &[]
    } else if ancien && kind == RoofKind::Gable && r.half_long >= 3.5 {
        // Une souche à chaque pignon, comme sur les longères.
        &[1.0, -1.0]
    } else if h % 100 < CHIMNEY_SHARE_PERCENT {
        if (h >> 8) & 1 == 0 { &[0.5] } else { &[-0.5] }
    } else {
        &[]
    };
    for &place in cheminees {
        let ridge_half = match kind {
            RoofKind::Gable => r.half_long,
            RoofKind::Hip => (r.half_long - r.half_short).max(0.0),
        };
        let hw = 0.3;
        // Au pignon, la souche affleure le mur.
        let a0 = if place.abs() >= 1.0 {
            (ridge_half - hw - 0.05) * place
        } else {
            ridge_half * place
        };
        let c = [r.centre[0] + a0 * r.u[0], r.centre[1] + a0 * r.u[1]];
        souche(
            &mut mesh,
            c,
            r.u,
            hw,
            [top_alt - 0.8, top_alt + 1.0],
            center,
        );
    }

    // Gouttières le long des deux égouts et une descente à deux angles opposés.
    if lucarne && !matches!(style, Style::Annexe | Style::Monument) {
        let start = mesh.positions.len();
        let k = rise / r.half_short;
        let alt = top_alt - rise - DETAIL_OVERHANG * k;
        let (hl, hs) = (
            r.half_long + DETAIL_OVERHANG,
            r.half_short + DETAIL_OVERHANG,
        );
        for cote in [-1.0, 1.0] {
            let (dedans, dehors) = (cote * (hs - 0.02), cote * (hs + 0.11));
            let n = [vr[0] * cote as f32, 0.0, vr[2] * cote as f32];
            push_face(
                &mut mesh,
                &[
                    pt(-hl, dehors, alt - 0.11),
                    pt(hl, dehors, alt - 0.11),
                    pt(hl, dehors, alt + 0.02),
                    pt(-hl, dehors, alt + 0.02),
                ],
                n,
            );
            push_face(
                &mut mesh,
                &[
                    pt(-hl, dedans, alt - 0.11),
                    pt(hl, dedans, alt - 0.11),
                    pt(hl, dehors, alt - 0.11),
                    pt(-hl, dehors, alt - 0.11),
                ],
                [0.0, -1.0, 0.0],
            );
            // Descente, devant le mur.
            let a = cote * (r.half_long - 0.15);
            let (b0, b1) = (cote * (r.half_short + 0.02), cote * (r.half_short + 0.11));
            let bas = floor_alt - 0.2;
            let haut = alt - 0.05;
            if haut > bas + 1.0 {
                for (da, sens) in [(-0.045, -1.0), (0.045, 1.0)] {
                    push_face(
                        &mut mesh,
                        &[
                            pt(a + da, b0, bas),
                            pt(a + da, b1, bas),
                            pt(a + da, b1, haut),
                            pt(a + da, b0, haut),
                        ],
                        [ur[0] * sens, 0.0, ur[2] * sens],
                    );
                }
                push_face(
                    &mut mesh,
                    &[
                        pt(a - 0.045, b1, bas),
                        pt(a + 0.045, b1, bas),
                        pt(a + 0.045, b1, haut),
                        pt(a - 0.045, b1, haut),
                    ],
                    n,
                );
            }
        }
        mesh.roles.resize(start, ROLE_WALL);
        mesh.roles.resize(mesh.positions.len(), ROLE_ZINC);
    }

    // Lucarne sur le pan sud (b < 0) : mur de façade avec fenêtre, deux joues, petit toit à deux pans qui rejoint le grand
    // pan. Hauteurs déduites de la pente du pan (`rise / demi-largeur`) pour que la lucarne repose bien sur lui.
    let ridge_half = match kind {
        RoofKind::Gable => r.half_long,
        RoofKind::Hip => (r.half_long - r.half_short).max(0.0),
    };
    if lucarne
        && !matches!(style, Style::Hangar | Style::Annexe | Style::Monument)
        && (h >> 12) % 100 < DORMER_SHARE_PERCENT
        && r.half_long * 2.0 >= 8.0
        && ridge_half >= 2.0
    {
        let k = rise / r.half_short; // pente du pan (m d'altitude par m de distance au faîtage)
        let slope_alt = |bb: f64| top_alt - bb.abs() * k;
        let a0 = ridge_half * 0.4 * if (h >> 20) & 1 == 0 { 1.0 } else { -1.0 };
        let hw = 0.55; // demi-largeur
        let b_f = -0.8 * r.half_short; // pied de la façade, vers l'égout
        let alt_f = slope_alt(b_f);
        let wall_top = alt_f + 1.0;
        let ridge_alt = wall_top + 0.4;
        // Où l'égout (wall_top) et le faîtage de la lucarne (ridge_alt) rejoignent le grand pan.
        let b_e = -((top_alt - wall_top) / k);
        let b_b = -((top_alt - ridge_alt) / k);
        if b_b.abs() >= 0.6 && b_e.abs() > b_b.abs() && b_f.abs() > b_e.abs() {
            let start = mesh.positions.len();
            // Façade (pentagone : rectangle et pignon), vers le sud.
            push_face(
                &mut mesh,
                &[
                    pt(a0 - hw, b_f, alt_f),
                    pt(a0 + hw, b_f, alt_f),
                    pt(a0 + hw, b_f, wall_top),
                    pt(a0, b_f, ridge_alt),
                    pt(a0 - hw, b_f, wall_top),
                ],
                [-vr[0], 0.0, -vr[2]],
            );
            // Joues (triangles verticaux entre le pied de la façade, l'égout et le grand pan).
            for (side, sg) in [(a0 - hw, -1.0f32), (a0 + hw, 1.0)] {
                push_face(
                    &mut mesh,
                    &[
                        pt(side, b_f, alt_f),
                        pt(side, b_f, wall_top),
                        pt(side, b_e, wall_top),
                    ],
                    [ur[0] * sg, 0.0, ur[2] * sg],
                );
            }
            // Toit de la lucarne : deux pans, chacun en deux triangles (le quadrilatère gauche n'est pas plan).
            for sg in [-1.0, 1.0] {
                let side = a0 + sg * hw;
                let up = [(sg as f32) * ur[0] * 0.0, 1.0, (sg as f32) * ur[2] * 0.0];
                push_face(
                    &mut mesh,
                    &[
                        pt(side, b_f, wall_top),
                        pt(a0, b_f, ridge_alt),
                        pt(a0, b_b, ridge_alt),
                    ],
                    up,
                );
                push_face(
                    &mut mesh,
                    &[
                        pt(side, b_f, wall_top),
                        pt(a0, b_b, ridge_alt),
                        pt(side, b_e, wall_top),
                    ],
                    up,
                );
            }
            mesh.roles.resize(start, ROLE_WALL);
            mesh.roles.resize(mesh.positions.len(), ROLE_WALL);
            // Fenêtre de la lucarne : verre posé juste devant la façade.
            let gstart = mesh.positions.len();
            push_face(
                &mut mesh,
                &[
                    pt(a0 - 0.32, b_f - 0.03, alt_f + 0.22),
                    pt(a0 + 0.32, b_f - 0.03, alt_f + 0.22),
                    pt(a0 + 0.32, b_f - 0.03, alt_f + 0.85),
                    pt(a0 - 0.32, b_f - 0.03, alt_f + 0.85),
                ],
                [-vr[0], 0.0, -vr[2]],
            );
            mesh.roles.resize(gstart, ROLE_WALL);
            mesh.roles.resize(mesh.positions.len(), ROLE_GLASS);
        }
    }

    // Porte sur la face sud locale (b = −demi-largeur), un peu décalée du milieu ; 1 m × 2,1 m, posée sur le sol visible.
    if r.half_long * 2.0 >= 6.0 {
        let a0 = r.half_long * 0.3 * if (h >> 9) & 1 == 0 { 1.0 } else { -1.0 };
        let bb = -r.half_short - 0.04;
        let start = mesh.positions.len();
        push_face(
            &mut mesh,
            &[
                pt(a0 - 0.5, bb, floor_alt),
                pt(a0 + 0.5, bb, floor_alt),
                pt(a0 + 0.5, bb, floor_alt + 2.1),
                pt(a0 - 0.5, bb, floor_alt + 2.1),
            ],
            [-vr[0], 0.0, -vr[2]],
        );
        mesh.roles.resize(start, ROLE_WALL);
        mesh.roles.resize(mesh.positions.len(), ROLE_DOOR);
    }
    mesh
}

/// Concatène des maillages en un seul (un maillage par zone). Les positions sont recopiées telles quelles : les
/// maillages à fusionner doivent partager le même centre (voir [`extrude_at`]).
pub fn merge(meshes: &[BuildingMesh]) -> BuildingMesh {
    let vertices: usize = meshes.iter().map(|m| m.positions.len()).sum();
    let indices: usize = meshes.iter().map(|m| m.indices.len()).sum();
    let mut out = BuildingMesh {
        positions: Vec::with_capacity(vertices),
        normals: Vec::with_capacity(vertices),
        uvs: Vec::with_capacity(vertices),
        roles: Vec::with_capacity(vertices),
        indices: Vec::with_capacity(indices),
    };
    for m in meshes {
        let base = out.positions.len() as u32;
        out.positions.extend_from_slice(&m.positions);
        out.normals.extend_from_slice(&m.normals);
        out.uvs.extend_from_slice(&m.uvs);
        if m.roles.len() == m.positions.len() {
            out.roles.extend_from_slice(&m.roles);
        } else {
            out.roles
                .extend(std::iter::repeat_n(ROLE_WALL, m.positions.len()));
        }
        out.indices.extend(m.indices.iter().map(|i| base + i));
    }
    out
}

/// Indice de la cellule carrée de `cell` mètres qui contient le point (x, y) du repère local.
pub fn cell_of(x: f64, y: f64, cell: f64) -> (i64, i64) {
    ((x / cell).floor() as i64, (y / cell).floor() as i64)
}

/// Index spatial : indices des bâtiments rangés par cellule de `cell` mètres. Un bâtiment est rangé dans la cellule de
/// son **centroïde** (une seule cellule) : pour tout ce qui touche un disque de rayon R, le rendu doit parcourir les
/// cellules couvrant R plus une cellule de marge, ou R plus la plus grande demi-emprise. Renvoie une table vide si
/// `cell` n'est pas un nombre strictement positif.
pub fn grid(buildings: &[Building], cell: f64) -> HashMap<(i64, i64), Vec<usize>> {
    let mut map: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    if !(cell.is_finite() && cell > 0.0) {
        return map;
    }
    for (i, b) in buildings.iter().enumerate() {
        let c = centroid(&b.footprint);
        map.entry(cell_of(c[0], c[1], cell)).or_default().push(i);
    }
    map
}

// ---------------------------------------------------------------------------------------------------------------
// Lecture
// ---------------------------------------------------------------------------------------------------------------

pub(crate) fn number(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite())
}

/// Anneau GeoJSON (Lambert-93, 2 ou 3 coordonnées par point) → anneau local nettoyé et orienté dans le sens
/// trigonométrique ; `None` si la géométrie est invalide.
pub(crate) fn read_ring(v: &Value, origin: (f64, f64)) -> Option<Vec<[f64; 2]>> {
    let mut ring: Vec<[f64; 2]> = Vec::new();
    for pt in v.as_array()? {
        let c = pt.as_array()?;
        let p = [number(c.first())? - origin.0, number(c.get(1))? - origin.1];
        // Points consécutifs confondus fusionnés.
        if ring
            .last()
            .is_none_or(|q| (q[0] - p[0]).hypot(q[1] - p[1]) >= MERGE_DIST)
        {
            ring.push(p);
        }
    }
    // Anneau fermé : le dernier point répète le premier.
    while ring.len() > 1 {
        let (f, l) = (ring[0], ring[ring.len() - 1]);
        if (f[0] - l[0]).hypot(f[1] - l[1]) < MERGE_DIST {
            ring.pop();
        } else {
            break;
        }
    }
    if ring.len() < 3 {
        return None;
    }
    let a = signed_area(&ring);
    if a.abs() < MIN_AREA {
        return None;
    }
    if a < 0.0 {
        ring.reverse();
    }
    Some(ring)
}

/// Anneaux extérieurs d'une géométrie `Polygon` ou `MultiPolygon` : (anneaux valides, nombre d'invalides).
fn read_outer_rings(geom: &Value, origin: (f64, f64)) -> (Vec<Vec<[f64; 2]>>, usize) {
    let coords = geom.get("coordinates");
    // Liste de polygones, chacun étant une liste d'anneaux dont le premier est l'extérieur.
    let polygons: Vec<&Value> = match geom.get("type").and_then(Value::as_str) {
        Some("Polygon") => coords.into_iter().collect(),
        Some("MultiPolygon") => coords
            .and_then(Value::as_array)
            .map(|a| a.iter().collect())
            .unwrap_or_default(),
        _ => return (Vec::new(), 1),
    };
    if polygons.is_empty() {
        return (Vec::new(), 1);
    }
    let (mut rings, mut invalid) = (Vec::new(), 0);
    for poly in polygons {
        match poly
            .as_array()
            .and_then(|r| r.first())
            .and_then(|outer| read_ring(outer, origin))
        {
            Some(r) => rings.push(r),
            None => invalid += 1,
        }
    }
    (rings, invalid)
}

/// Lit un fichier GeoJSON de bâtiments et ajoute ses bâtiments à `out`.
fn read_geojson(
    bytes: &[u8],
    origin: (f64, f64),
    seen: &mut HashSet<String>,
    out: &mut Vec<Building>,
    info: &mut BatiInfo,
) -> Result<(), String> {
    let root: Value = serde_json::from_slice(bytes).map_err(|e| format!("JSON invalide : {e}"))?;
    let features = root
        .get("features")
        .and_then(Value::as_array)
        .ok_or("pas de tableau `features`")?;
    for f in features {
        let props = f.get("properties");
        if let Some(id) = props.and_then(|p| p.get("cleabs")).and_then(Value::as_str)
            && !seen.insert(id.to_string())
        {
            info.duplicates += 1;
            continue;
        }
        let Some(geom) = f.get("geometry").filter(|g| !g.is_null()) else {
            info.invalid += 1;
            continue;
        };
        let (rings, invalid) = read_outer_rings(geom, origin);
        info.invalid += invalid;
        let get = |k: &str| number(props.and_then(|p| p.get(k)));
        let (height, source) = match (get("hauteur"), get("nombre_d_etages")) {
            (Some(h), _) if h > 0.0 => (h, 0),
            (_, Some(e)) if e > 0.0 => (e * FLOOR_HEIGHT, 1),
            _ => (DEFAULT_HEIGHT, 2),
        };
        let ground = get("altitude_minimale_sol").unwrap_or(0.0);
        let fiche = Fiche::lire(props);
        // `hauteur` s'arrête à la gouttière : le faîtage est au-dessus.
        let height = match fiche.toit {
            Some(m) if m >= TOIT_PLAT => height + f64::from(m),
            _ => height,
        };
        for footprint in rings {
            match source {
                1 => info.height_from_floors += 1,
                2 => info.height_default += 1,
                _ => {}
            }
            out.push(Building {
                footprint,
                height,
                ground,
                fiche,
            });
        }
    }
    Ok(())
}

/// Lit `origine.txt` d'un dossier de tuiles GeoJSON et liste ses fichiers `.geojson` (triés). Partagé avec
/// [`crate::vegetation`], dont les dossiers ont la même disposition.
pub(crate) fn open_dir(dir: &Path) -> Result<((f64, f64), Vec<PathBuf>), String> {
    let meta_path = dir.join("origine.txt");
    let meta = std::fs::read_to_string(&meta_path)
        .map_err(|e| format!("{} : {e}", meta_path.display()))?;
    let origin = (parse_kv(&meta, "origine_x")?, parse_kv(&meta, "origine_y")?);
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("{} : {e}", dir.display()))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("geojson"))
        .collect();
    if files.is_empty() {
        return Err(format!("aucun fichier .geojson dans {}", dir.display()));
    }
    files.sort();
    Ok((origin, files))
}

/// Charge tous les fichiers `.geojson` du dossier (voir l'en-tête du module pour la disposition). Les géométries
/// invalides sont comptées dans [`BatiInfo::invalid`] et ignorées ; un fichier illisible ou qui n'est pas du GeoJSON
/// est une erreur.
pub fn load_dir(dir: &Path) -> Result<(Vec<Building>, BatiInfo), String> {
    let (origin, files) = open_dir(dir)?;
    let mut info = BatiInfo {
        files: files.len(),
        buildings: 0,
        duplicates: 0,
        invalid: 0,
        height_from_floors: 0,
        height_default: 0,
        origin_l93: origin,
        bounds: (0.0, 0.0, 0.0, 0.0),
    };
    let mut buildings = Vec::new();
    let mut seen = HashSet::new();
    for path in &files {
        let bytes = std::fs::read(path).map_err(|e| format!("{} : {e}", path.display()))?;
        read_geojson(&bytes, origin, &mut seen, &mut buildings, &mut info)
            .map_err(|e| format!("{} : {e}", path.display()))?;
    }
    info.buildings = buildings.len();
    let mut bounds = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for p in buildings.iter().flat_map(|b| &b.footprint) {
        bounds = (
            bounds.0.min(p[0]),
            bounds.1.min(p[1]),
            bounds.2.max(p[0]),
            bounds.3.max(p[1]),
        );
    }
    if !buildings.is_empty() {
        info.bounds = bounds;
    }
    Ok((buildings, info))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Une maison au plan quelconque n'est plus une boîte : toit à pans, et au niveau détaillé porte et brique.
    #[test]
    fn un_plan_irregulier_recoit_un_toit_en_retrait() {
        let mut b = block(12.0, 9.0, 0.0);
        b.footprint = vec![
            [0.0, 0.0],
            [12.0, 0.0],
            [12.0, 5.0],
            [8.0, 9.0],
            [3.0, 6.5],
            [0.0, 8.0],
        ];
        b.height = 6.0;
        assert!(gable_rise(&b).is_none() && toits_a_ailes(&b).is_none());
        let c = centroid(&b.footprint);
        assert!(mesh_en_biais(&b, 0.0, c).is_none());
        let m = extrude_roofed_at(&b, 0.0, c);
        let pentes = m
            .normals
            .iter()
            .filter(|n| n[1] > 0.3 && n[1] < 0.99)
            .count();
        assert!(pentes >= 4 * b.footprint.len(), "{pentes}");
        let haut = m.positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        assert!((haut - 6.0).abs() < 0.05, "{haut}");
        let d = extrude_detailed_at(&b, 0.0, c, 0.0);
        assert_eq!(d.roles.len(), d.positions.len());
        assert_eq!(d.roles.iter().filter(|r| **r == ROLE_DOOR).count(), 4);
    }

    fn maison_en_l() -> Building {
        Building {
            footprint: vec![
                [0.0, 0.0],
                [14.0, 0.0],
                [14.0, 6.0],
                [6.0, 6.0],
                [6.0, 12.0],
                [0.0, 12.0],
            ],
            height: 7.0,
            ground: 0.0,
            fiche: Default::default(),
        }
    }

    #[test]
    fn une_maison_en_l_a_deux_ailes_et_un_toit_en_pente() {
        let b = maison_en_l();
        assert!(gable_rise(&b).is_none());
        let t = toits_a_ailes(&b).expect("toits");
        assert_eq!(t.ailes.len(), 2);
        // Le toit monte jusqu'à la hauteur du bâtiment, et aucun sommet ne la dépasse.
        let m = extrude_roofed_at(&b, 0.0, [0.0, 0.0]);
        let haut = m.positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        assert!((haut - 7.0).abs() < 1e-4, "{haut}");
        // Des pans inclinés existent.
        assert!(m.normals.iter().any(|n| n[1] > 0.3 && n[1] < 0.99));
        let d = extrude_detailed_at(&b, 0.0, [0.0, 0.0], 0.0);
        assert_eq!(d.positions.len(), d.roles.len());
        assert!(d.roles.contains(&ROLE_DOOR));
    }

    #[test]
    fn un_donjon_est_crenele_tout_autour() {
        let mut b = Building {
            footprint: vec![[0.0, 0.0], [20.0, 0.0], [20.0, 16.0], [0.0, 16.0]],
            height: 24.0,
            ground: 0.0,
            fiche: Default::default(),
        };
        let nu = extrude_roofed_at(&b, 0.0, [0.0, 0.0]);
        b.fiche.nature = crate::fiche::Nature::Chateau;
        let m = extrude_roofed_at(&b, 0.0, [0.0, 0.0]);
        // 72 m de tour, un merlon tous les 1,8 m, 5 faces de 4 sommets.
        assert_eq!((m.positions.len() - nu.positions.len()) / 20, 40);
        let haut = m.positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        assert!((haut - 24.9).abs() < 1e-4, "{haut}");
        // Les merlons restent dans l'emprise (au plus 0,3 m de débord au bout d'un côté).
        assert!(m.positions.iter().all(|p| (-0.31..=20.31).contains(&p[0])));
        let d = extrude_detailed_at(&b, 0.0, [0.0, 0.0], 0.0);
        assert!(d.positions.len() >= m.positions.len());
    }

    #[test]
    fn un_quadrilatere_en_biais_recoit_deux_pans() {
        let b = Building {
            footprint: vec![[0.0, 0.0], [14.0, 0.0], [10.0, 7.0], [0.0, 7.0]],
            height: 7.0,
            ground: 0.0,
            fiche: Default::default(),
        };
        assert!(gable_rise(&b).is_none() && toits_a_ailes(&b).is_none());
        let m = extrude_roofed_at(&b, 0.0, [0.0, 0.0]);
        let haut = m.positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        assert!((haut - 7.0).abs() < 1e-4, "{haut}");
        assert!(m.normals.iter().any(|n| n[1] > 0.3 && n[1] < 0.99));
        // Un triangle garde son toit plat.
        assert!(quadrilatere(&[[0.0, 0.0], [14.0, 0.0], [8.0, 9.0]]).is_none());
    }

    fn temp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fg-zone-bati-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn square(w: f64) -> Vec<[f64; 2]> {
        vec![[0.0, 0.0], [w, 0.0], [w, w], [0.0, w]]
    }

    /// Emprise carrée de côté `w` (m), hauteur `h`, sol à `ground`.
    fn block(w: f64, h: f64, ground: f64) -> Building {
        Building {
            footprint: square(w),
            height: h,
            ground,
            fiche: Default::default(),
        }
    }

    /// Aire du toit d'un maillage extrudé : somme des triangles dont la normale géométrique est vers le haut.
    fn roof_area(m: &BuildingMesh) -> f64 {
        m.indices
            .chunks(3)
            .map(|t| {
                let p: Vec<[f64; 3]> = t
                    .iter()
                    .map(|&i| m.positions[i as usize].map(f64::from))
                    .collect();
                let (a, b) = (sub(p[1], p[0]), sub(p[2], p[0]));
                let n = cross3(a, b);
                if n[1] > 0.0 && n[0].abs() < 1e-9 && n[2].abs() < 1e-9 {
                    n[1] * 0.5
                } else {
                    0.0
                }
            })
            .sum()
    }

    fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
        [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
    }

    fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    }

    fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }

    /// Vérifie les invariants d'un maillage : indices valides, normales unitaires, normale géométrique de chaque
    /// triangle égale à la normale stockée (donc triangles à l'endroit, vus de l'extérieur).
    fn check_mesh(m: &BuildingMesh) {
        assert_eq!(m.positions.len(), m.normals.len());
        assert_eq!(m.indices.len() % 3, 0);
        assert!(m.indices.iter().all(|&i| (i as usize) < m.positions.len()));
        for n in &m.normals {
            let l = n.map(f64::from);
            assert!((dot3(l, l).sqrt() - 1.0).abs() < 1e-6, "normale {n:?}");
        }
        for t in m.indices.chunks(3) {
            let p: Vec<[f64; 3]> = t
                .iter()
                .map(|&i| m.positions[i as usize].map(f64::from))
                .collect();
            let g = cross3(sub(p[1], p[0]), sub(p[2], p[0]));
            let len = dot3(g, g).sqrt();
            assert!(len > 1e-9, "triangle dégénéré {t:?}");
            let stored = m.normals[t[0] as usize].map(f64::from);
            assert!(
                dot3(g, stored) / len > 1.0 - 1e-5,
                "triangle {t:?} à l'envers : géométrique {g:?}, stockée {stored:?}"
            );
        }
    }

    fn area_of_triangles(ring: &[[f64; 2]], tris: &[[u32; 3]]) -> f64 {
        tris.iter()
            .map(|t| {
                let c = cross(
                    ring[t[0] as usize],
                    ring[t[1] as usize],
                    ring[t[2] as usize],
                );
                assert!(c > 0.0, "triangle {t:?} non trigonométrique ({c})");
                c * 0.5
            })
            .sum()
    }

    fn check_triangulation(ring: &[[f64; 2]], expected_area: f64) {
        let tris = triangulate(ring);
        assert!(tris.iter().flatten().all(|&i| (i as usize) < ring.len()));
        let a = area_of_triangles(ring, &tris);
        assert!(
            (a - expected_area).abs() < 1e-9 * expected_area.max(1.0),
            "aire des triangles {a} au lieu de {expected_area}"
        );
        // Un polygone simple de n sommets (sans sommet aligné) donne n − 2 triangles.
        assert!(tris.len() <= ring.len() - 2);
        // Même résultat si l'anneau est donné à l'envers.
        let mut rev = ring.to_vec();
        rev.reverse();
        let a2 = area_of_triangles(&rev, &triangulate(&rev));
        assert!((a2 - expected_area).abs() < 1e-9 * expected_area.max(1.0));
    }

    #[test]
    fn un_carre_donne_deux_triangles() {
        let r = square(10.0);
        let t = triangulate(&r);
        assert_eq!(t.len(), 2);
        check_triangulation(&r, 100.0);
        assert!(triangulate(&r[..2]).is_empty());
    }

    #[test]
    fn un_l_et_des_polygones_concaves_sont_tries() {
        // L : carré 20 × 20 privé d'un carré 10 × 10 (aire 300).
        let l = [
            [0.0, 0.0],
            [20.0, 0.0],
            [20.0, 10.0],
            [10.0, 10.0],
            [10.0, 20.0],
            [0.0, 20.0],
        ];
        check_triangulation(&l, 300.0);
        assert_eq!(triangulate(&l).len(), 4);
        // U (aire 20·20 − 10·15 = 250), concave avec deux coins rentrants.
        let u = [
            [0.0, 0.0],
            [20.0, 0.0],
            [20.0, 20.0],
            [15.0, 20.0],
            [15.0, 5.0],
            [5.0, 5.0],
            [5.0, 20.0],
            [0.0, 20.0],
        ];
        check_triangulation(&u, 250.0);
        // Étoile à 12 branches : rayons alternés 10 et 4, aire = Σ des 24 triangles du centre.
        let star: Vec<[f64; 2]> = (0..24)
            .map(|k| {
                let a = k as f64 * std::f64::consts::TAU / 24.0;
                let r = if k % 2 == 0 { 10.0 } else { 4.0 };
                [r * a.cos(), r * a.sin()]
            })
            .collect();
        check_triangulation(&star, signed_area(&star));
        // Sommets alignés (milieu des côtés d'un carré) : aire conservée, pas de triangle plat.
        let aligned = [
            [0.0, 0.0],
            [5.0, 0.0],
            [10.0, 0.0],
            [10.0, 5.0],
            [10.0, 10.0],
            [0.0, 10.0],
        ];
        let tris = triangulate(&aligned);
        assert!((area_of_triangles(&aligned, &tris) - 100.0).abs() < 1e-9);
        // Triangle dégénéré (aligné) : aucun triangle, et la fonction se termine.
        assert!(triangulate(&[[0.0, 0.0], [1.0, 1.0], [2.0, 2.0]]).is_empty());
    }

    #[test]
    fn un_polygone_auto_intersecte_ne_boucle_pas() {
        // Nœud papillon : le résultat n'est pas garanti correct, mais la fonction doit se terminer.
        let bow = [[0.0, 0.0], [10.0, 10.0], [10.0, 0.0], [0.0, 10.0]];
        let t = triangulate(&bow);
        assert!(t.iter().flatten().all(|&i| i < 4));
    }

    #[test]
    fn le_centroide_est_celui_de_la_surface() {
        let c = centroid(&square(10.0));
        assert!((c[0] - 5.0).abs() < 1e-9 && (c[1] - 5.0).abs() < 1e-9);
        // L : barycentre pondéré par les aires (carré 20×20 moins le carré 10×10 en haut à droite).
        let l = [
            [0.0, 0.0],
            [20.0, 0.0],
            [20.0, 10.0],
            [10.0, 10.0],
            [10.0, 20.0],
            [0.0, 20.0],
        ];
        let c = centroid(&l);
        let expected = (400.0 * 10.0 - 100.0 * 15.0) / 300.0;
        assert!((c[0] - expected).abs() < 1e-9 && (c[1] - expected).abs() < 1e-9);
        // Anneau orienté dans le sens horaire : même résultat.
        let mut r = l.to_vec();
        r.reverse();
        let c2 = centroid(&r);
        assert!((c2[0] - expected).abs() < 1e-9);
    }

    #[test]
    fn un_prisme_a_le_bon_volume_et_la_bonne_boite() {
        let b = Building {
            footprint: vec![
                [100.0, 200.0],
                [112.0, 200.0],
                [112.0, 210.0],
                [100.0, 210.0],
            ],
            height: 7.5,
            ground: 230.0,
            fiche: Default::default(),
        };
        let m = extrude(&b, b.ground);
        check_mesh(&m);
        // 4 murs de 2 triangles + toit de 2 triangles.
        assert_eq!(m.triangle_count(), 10);
        // Boîte : centrée sur le centroïde (106, 205), x est, y altitude, z = −nord.
        let (lo, hi) = m.bounds().unwrap();
        assert_eq!(lo, [-6.0, 230.0, -5.0]);
        assert_eq!(hi, [6.0, 237.5, 5.0]);
        // Volume par le théorème de la divergence (origine à la hauteur du sol : le plancher, absent, n'y contribue
        // pas car il est dans le plan y = 0) : 12 × 10 × 7,5 = 900.
        let vol: f64 = m
            .indices
            .chunks(3)
            .map(|t| {
                let p: Vec<[f64; 3]> = t
                    .iter()
                    .map(|&i| {
                        let q = m.positions[i as usize].map(f64::from);
                        [q[0], q[1] - 230.0, q[2]]
                    })
                    .collect();
                dot3(p[0], cross3(p[1], p[2])) / 6.0
            })
            .sum();
        assert!((vol - 900.0).abs() < 1e-3, "volume {vol}");
        assert!((roof_area(&m) - 120.0).abs() < 1e-6);
    }

    #[test]
    fn le_toit_d_un_l_et_l_orientation_sont_corrects() {
        // Même L donné dans les deux orientations : maillages équivalents (aire du toit, normales sortantes).
        let l = vec![
            [0.0, 0.0],
            [20.0, 0.0],
            [20.0, 10.0],
            [10.0, 10.0],
            [10.0, 20.0],
            [0.0, 20.0],
        ];
        let mut rev = l.clone();
        rev.reverse();
        for ring in [l, rev] {
            let b = Building {
                footprint: ring,
                height: 9.0,
                ground: 0.0,
                fiche: Default::default(),
            };
            let m = extrude(&b, 100.0);
            check_mesh(&m);
            assert!((roof_area(&m) - 300.0).abs() < 1e-4, "{}", roof_area(&m));
            // 6 murs × 2 + 4 triangles de toit.
            assert_eq!(m.triangle_count(), 16);
            let (lo, hi) = m.bounds().unwrap();
            assert_eq!((lo[1], hi[1]), (100.0, 109.0));
        }
    }

    #[test]
    fn un_batiment_degenere_donne_un_maillage_vide() {
        let b = Building {
            footprint: vec![[0.0, 0.0], [1.0, 1.0]],
            height: 5.0,
            ground: 0.0,
            fiche: Default::default(),
        };
        assert_eq!(extrude(&b, 0.0), BuildingMesh::default());
        assert!(BuildingMesh::default().bounds().is_none());
    }

    #[test]
    fn la_fusion_decale_les_indices() {
        let a = extrude_at(&block(10.0, 5.0, 0.0), 0.0, [0.0, 0.0]);
        let b = extrude_at(&block(4.0, 3.0, 0.0), 20.0, [50.0, 0.0]);
        let m = merge(&[a.clone(), b.clone()]);
        check_mesh(&m);
        assert_eq!(m.positions.len(), a.positions.len() + b.positions.len());
        assert_eq!(m.triangle_count(), a.triangle_count() + b.triangle_count());
        // Les indices du second maillage sont décalés, ses positions inchangées.
        let off = a.positions.len() as u32;
        assert_eq!(m.indices[a.indices.len()], b.indices[0] + off);
        assert_eq!(m.positions[a.positions.len()], b.positions[0]);
        // Le second bâtiment est à 50 m à l'ouest du centre commun (x = −50 + 0 .. −50 + 4).
        assert_eq!(b.positions[0][0], -50.0);
        assert!(merge(&[]).positions.is_empty());
    }

    #[test]
    fn l_index_spatial_range_chaque_batiment_dans_la_cellule_de_son_centroide() {
        let shift = |b: &Building, dx: f64, dy: f64| Building {
            footprint: b.footprint.iter().map(|p| [p[0] + dx, p[1] + dy]).collect(),
            ..b.clone()
        };
        let base = block(10.0, 5.0, 0.0);
        // Centroïdes (5, 5), (305, 5), (−95, −195), (5, 5) à nouveau.
        let bs = vec![
            shift(&base, 0.0, 0.0),
            shift(&base, 300.0, 0.0),
            shift(&base, -100.0, -200.0),
            shift(&base, 0.0, 0.0),
        ];
        let g = grid(&bs, 100.0);
        assert_eq!(g.len(), 3);
        assert_eq!(g[&(0, 0)], vec![0, 3]);
        assert_eq!(g[&(3, 0)], vec![1]);
        assert_eq!(g[&(-1, -2)], vec![2]);
        assert_eq!(cell_of(-0.1, 99.9, 100.0), (-1, 0));
        assert!(grid(&bs, 0.0).is_empty());
        assert!(grid(&bs, f64::NAN).is_empty());
    }

    const TUILE_A: &str = r#"{"type":"FeatureCollection","features":[
      {"type":"Feature","geometry":{"type":"MultiPolygon","coordinates":[[[
          [1100.0,2200.0,50.0],[1110.0,2200.0,50.0],[1110.0,2210.0,50.5],[1100.0,2210.0,50.0],[1100.0,2200.0,50.0]]]]},
       "properties":{"cleabs":"A","hauteur":8.0,"nombre_d_etages":2,"altitude_minimale_sol":48.5}},
      {"type":"Feature","geometry":{"type":"MultiPolygon","coordinates":[
         [[[1300,2300],[1320,2300],[1320,2320],[1300,2320],[1300,2300]],
          [[1305,2305],[1310,2305],[1310,2310],[1305,2310],[1305,2305]]],
         [[[1400,2300],[1400,2310],[1410,2310],[1410,2300],[1400,2300]]]]},
       "properties":{"cleabs":"B","hauteur":null,"nombre_d_etages":4,"altitude_minimale_sol":null}},
      {"type":"Feature","geometry":{"type":"Polygon","coordinates":[[[1000,2000],[1030,2000],[1030,2040],[1000,2000]]]},
       "properties":{"cleabs":"C"}},
      {"type":"Feature","geometry":{"type":"Polygon","coordinates":[[[0,0],[1,1],[0,0]]]},"properties":{"cleabs":"D"}},
      {"type":"Feature","geometry":{"type":"Point","coordinates":[1,2]},"properties":{"cleabs":"E"}},
      {"type":"Feature","geometry":null,"properties":{"cleabs":"F"}},
      {"type":"Feature","geometry":{"type":"Polygon","coordinates":[[[5,5],[5,5],[5,5],[5,5]]]},"properties":{"cleabs":"G"}}
    ]}"#;

    /// Deuxième tuile : le bâtiment A (à cheval sur la limite) et un bâtiment sans cleabs, hauteur nulle.
    const TUILE_B: &str = r#"{"type":"FeatureCollection","features":[
      {"type":"Feature","geometry":{"type":"Polygon","coordinates":[[[1100.0,2200.0],[1110.0,2200.0],[1110.0,2210.0],[1100.0,2210.0],[1100.0,2200.0]]]},
       "properties":{"cleabs":"A","hauteur":8.0}},
      {"type":"Feature","geometry":{"type":"Polygon","coordinates":[[[1500,2500],[1500,2510],[1520,2510],[1520,2500],[1500,2500]]]},
       "properties":{"hauteur":0,"nombre_d_etages":0}}
    ]}"#;

    fn synthetic_dir(name: &str) -> PathBuf {
        let d = temp_dir(name);
        std::fs::write(
            d.join("origine.txt"),
            "origine_x=1000\norigine_y=2000\nmaille=25\ncellules=256\n",
        )
        .unwrap();
        std::fs::write(d.join("0_0.geojson"), TUILE_A).unwrap();
        std::fs::write(d.join("1_0.geojson"), TUILE_B).unwrap();
        std::fs::write(d.join("notes.txt"), "ignoré").unwrap();
        d
    }

    #[test]
    fn la_lecture_gere_polygon_multipolygon_et_hauteur_absente() {
        let d = synthetic_dir("lecture");
        let (bs, info) = load_dir(&d).unwrap();
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(info.files, 2);
        assert_eq!(info.origin_l93, (1000.0, 2000.0));
        // A (1), B (2 polygones), C (triangle), sans cleabs (1) : 5 ; A dupliqué ignoré.
        assert_eq!(bs.len(), 5, "{bs:?}");
        assert_eq!(info.buildings, 5);
        assert_eq!(info.duplicates, 1);
        // D (surface nulle), E (Point), F (null), G (points confondus).
        assert_eq!(info.invalid, 4);

        // A : conversion Lambert-93 → local (x − 1000, y − 2000), anneau sans point répété.
        let a = &bs[0];
        assert_eq!(
            a.footprint,
            vec![
                [100.0, 200.0],
                [110.0, 200.0],
                [110.0, 210.0],
                [100.0, 210.0]
            ]
        );
        assert_eq!(a.height, 8.0, "`hauteur` l'emporte sur le nombre d'étages");
        assert_eq!(a.ground, 48.5);
        // B : deux polygones (le trou du premier est ignoré), hauteur = 4 étages × 3 m, sol inconnu.
        let (b1, b2) = (&bs[1], &bs[2]);
        assert_eq!(b1.footprint[0], [300.0, 300.0]);
        assert_eq!(b2.footprint.len(), 4);
        assert!(signed_area(&b1.footprint) > 0.0 && signed_area(&b2.footprint) > 0.0);
        assert_eq!(signed_area(&b1.footprint), 400.0);
        assert_eq!(b1.height, 4.0 * FLOOR_HEIGHT);
        assert_eq!(b1.ground, 0.0);
        // C : ni hauteur ni étages → défaut (NON VÉRIFIÉ).
        assert_eq!(bs[3].height, DEFAULT_HEIGHT);
        // Dernier : hauteur et étages nuls → défaut aussi, anneau horaire remis à l'endroit.
        assert_eq!(bs[4].height, DEFAULT_HEIGHT);
        assert!(signed_area(&bs[4].footprint) > 0.0);
        assert_eq!(info.height_from_floors, 2);
        assert_eq!(info.height_default, 2);
        // Étendue : de (0, 0) (le triangle C) à (520, 510).
        assert_eq!(info.bounds, (0.0, 0.0, 520.0, 510.0));
    }

    #[test]
    fn un_dossier_sans_donnees_ou_un_json_casse_donnent_une_erreur_claire() {
        let d = temp_dir("erreurs");
        let e = load_dir(&d).err().unwrap();
        assert!(e.contains("origine.txt"), "{e}");
        std::fs::write(d.join("origine.txt"), "origine_x=0\norigine_y=0\n").unwrap();
        let e = load_dir(&d).err().unwrap();
        assert!(e.contains("aucun fichier .geojson"), "{e}");
        std::fs::write(d.join("0_0.geojson"), "{pas du json").unwrap();
        let e = load_dir(&d).err().unwrap();
        assert!(
            e.contains("0_0.geojson") && e.contains("JSON invalide"),
            "{e}"
        );
        std::fs::write(d.join("0_0.geojson"), r#"{"type":"FeatureCollection"}"#).unwrap();
        assert!(load_dir(&d).err().unwrap().contains("features"));
        // Collection vide : zéro bâtiment, sans erreur.
        std::fs::write(
            d.join("0_0.geojson"),
            r#"{"type":"FeatureCollection","features":[]}"#,
        )
        .unwrap();
        let (bs, info) = load_dir(&d).unwrap();
        assert!(bs.is_empty());
        assert_eq!(info.bounds, (0.0, 0.0, 0.0, 0.0));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Mesure sur les vrais bâtiments (ignorée si `data/bati` est absent) : nombre, hauteur médiane, temps de chargement,
    /// d'extrusion, et cohérence de la triangulation sur toutes les emprises réelles.
    #[test]
    fn mesure_sur_les_vrais_batiments() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/bati");
        if !dir.join("origine.txt").exists() {
            eprintln!("bâtiments absents : test ignoré");
            return;
        }
        let t0 = std::time::Instant::now();
        let (bs, info) = load_dir(&dir).unwrap();
        let load = t0.elapsed();
        if bs.is_empty() {
            return;
        }
        let mut heights: Vec<f64> = bs.iter().map(|b| b.height).collect();
        heights.sort_by(|a, b| a.total_cmp(b));
        let median = heights[heights.len() / 2];
        println!(
            "bâtiments réels : {} fichiers, {} bâtiments, {} doublons, {} géométries invalides ; hauteur médiane {median} m \
             (max {} m) ; {} hauteurs par étages, {} par défaut ; chargé en {:.0} ms ; étendue {:?}",
            info.files,
            info.buildings,
            info.duplicates,
            info.invalid,
            heights[heights.len() - 1],
            info.height_from_floors,
            info.height_default,
            load.as_secs_f64() * 1000.0,
            info.bounds
        );
        assert!(median > 0.0 && heights[0] > 0.0);

        let t1 = std::time::Instant::now();
        let meshes: Vec<BuildingMesh> = bs.iter().map(|b| extrude(b, b.ground)).collect();
        let merged = merge(&meshes);
        let extrude_time = t1.elapsed();
        let mut bad = 0usize;
        for (b, m) in bs.iter().zip(&meshes) {
            let want = signed_area(&b.footprint);
            if (roof_area(m) - want).abs() > 1e-3 * want.max(1.0) {
                bad += 1;
            }
        }
        let cells = grid(&bs, 200.0);
        println!(
            "extrusion + fusion : {:.0} ms, {} sommets, {} triangles ; toits d'aire inexacte (> 0,1 %) : {bad} sur {} ; \
             {} cellules de 200 m",
            extrude_time.as_secs_f64() * 1000.0,
            merged.positions.len(),
            merged.triangle_count(),
            bs.len(),
            cells.len()
        );
        assert!(
            merged
                .indices
                .iter()
                .all(|&i| (i as usize) < merged.positions.len())
        );
        assert!(
            bad * 100 <= bs.len(),
            "plus de 1 % de toits mal triangulés : {bad} sur {}",
            bs.len()
        );
    }

    fn rect(w: f64, d: f64, rot: f64, height: f64) -> Building {
        let (c, s) = (rot.cos(), rot.sin());
        let pts = [[0.0, 0.0], [w, 0.0], [w, d], [0.0, d]];
        Building {
            footprint: pts
                .iter()
                .map(|p| [100.0 + p[0] * c - p[1] * s, 200.0 + p[0] * s + p[1] * c])
                .collect(),
            height,
            ground: 0.0,
            fiche: Default::default(),
        }
    }

    fn tri_normal_and_area(m: &BuildingMesh, t: &[u32]) -> ([f32; 3], f64) {
        let (a, b, c) = (
            m.positions[t[0] as usize],
            m.positions[t[1] as usize],
            m.positions[t[2] as usize],
        );
        let (e1, e2) = (
            [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
            [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
        );
        let cr = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        let l = (cr[0] * cr[0] + cr[1] * cr[1] + cr[2] * cr[2]).sqrt();
        (cr, 0.5 * f64::from(l))
    }

    #[test]
    fn une_maison_rectangulaire_recoit_un_toit_a_deux_pans_dans_toute_orientation() {
        for rot in [0.0, 0.4, 1.0, 2.3, -0.7] {
            let b = rect(12.0, 8.0, rot, 7.0);
            let rise = gable_rise(&b).expect("maison à toit en pente");
            // Largeur 8 m : faîtage 0,35 × 8 = 2,8 m.
            assert!((rise - 2.8).abs() < 1e-9, "{rise}");
            let m = extrude_with_roof(&b, 0.0, centroid(&b.footprint), RoofKind::Gable);
            // Le point le plus haut est le faîtage (hauteur totale), les murs montent à l'égout.
            let max_y = m.positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
            let min_y = m.positions.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
            assert!(
                (max_y - 7.0).abs() < 1e-4 && min_y.abs() < 1e-4,
                "{max_y} {min_y}"
            );
            // Normales unitaires ; les pans (normale vers le haut) ont une pente de ≈ 35° : y entre 0,7 et 0,95.
            for n in &m.normals {
                let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                assert!((l - 1.0).abs() < 1e-4);
            }
            let slopes: Vec<&[f32; 3]> = m.normals.iter().filter(|n| n[1] > 0.3).collect();
            assert_eq!(slopes.len(), 8, "deux pans de 4 sommets");
            assert!(
                slopes.iter().all(|n| n[1] > 0.7 && n[1] < 0.95),
                "{slopes:?}"
            );
            // Aire des pans = aire du rectangle / cos(pente) : 96 m² / (4 / hypot(4 ; 2,8)).
            let area: f64 = m
                .indices
                .chunks(3)
                .filter(|t| m.normals[t[0] as usize][1] > 0.3)
                .map(|t| tri_normal_and_area(&m, t).1)
                .sum();
            let want = 96.0 / (4.0f64 / (4.0f64.powi(2) + 2.8f64.powi(2)).sqrt());
            assert!((area - want).abs() < 0.05, "{area} contre {want}");
            // Triangles à l'endroit : la normale géométrique va du côté de la normale déclarée.
            for t in m.indices.chunks(3) {
                let (cr, _) = tri_normal_and_area(&m, t);
                let n = m.normals[t[0] as usize];
                assert!(
                    cr[0] * n[0] + cr[1] * n[1] + cr[2] * n[2] > 0.0,
                    "triangle à l'envers"
                );
            }
        }
    }

    #[test]
    fn les_autres_batiments_gardent_le_toit_plat() {
        // Trop grand, trop haut, trop petit, trop étroit : pas de toit en pente, maillage identique à l'extrusion plate.
        for b in [
            rect(40.0, 30.0, 0.3, 7.0), // 1200 m²
            rect(12.0, 8.0, 0.3, 20.0), // immeuble
            rect(4.0, 4.0, 0.3, 3.5),   // cabanon (16 m²)
            rect(30.0, 2.5, 0.3, 6.0),  // 2,5 m de large
        ] {
            assert!(gable_rise(&b).is_none(), "{:?}", b.footprint);
            let c = centroid(&b.footprint);
            assert_eq!(extrude_roofed_at(&b, 0.0, c), extrude_at(&b, 0.0, c));
        }
        // Un « L » (remplissage trop faible) reste plat.
        let l = Building {
            footprint: vec![
                [0.0, 0.0],
                [20.0, 0.0],
                [20.0, 6.0],
                [6.0, 6.0],
                [6.0, 16.0],
                [0.0, 16.0],
            ],
            height: 7.0,
            ground: 0.0,
            fiche: Default::default(),
        };
        assert!(gable_rise(&l).is_none());
        // Une maison basse : le faîtage ne dépasse pas la moitié de la hauteur.
        let low = rect(12.0, 8.0, 0.0, 3.0);
        assert!((gable_rise(&low).unwrap() - 1.5).abs() < 1e-9);
    }

    #[test]
    fn les_murs_ont_des_uv_de_facade_et_les_toits_un_point_uni() {
        // Maison 12 × 8 m, 6 m de haut, toit plat : 4 murs puis le toit.
        let b = rect(12.0, 8.0, 0.0, 6.0);
        let m = extrude_at(&b, 0.0, centroid(&b.footprint));
        assert_eq!(m.uvs.len(), m.positions.len());
        // Murs : 12 m = 3,43 travées → 3 ; 8 m = 2,29 → 2 ; hauteur 6 m = 2 étages.
        let walls = &m.uvs[..16];
        let wide = walls.iter().map(|u| u[0]).fold(0.0f32, f32::max);
        assert_eq!(wide, 3.0);
        assert!(
            walls.iter().all(|u| u[0] == u[0].round()),
            "travées entières"
        );
        assert_eq!(walls.iter().map(|u| u[1]).fold(0.0f32, f32::max), 2.0);
        // Toit : toujours le point sans fenêtre.
        assert!(m.uvs[16..].iter().all(|u| *u == PLAIN_UV));
        // Toit à deux pans : pans et pignons au point uni, murs inchangés.
        let g = extrude_roofed_at(&b, 0.0, centroid(&b.footprint));
        assert_eq!(g.uvs.len(), g.positions.len());
        assert!(g.uvs.iter().filter(|u| **u == PLAIN_UV).count() >= 14);
        // Fusion : les UV suivent les sommets.
        let all = merge(&[m.clone(), g.clone()]);
        assert_eq!(all.uvs.len(), all.positions.len());
        assert_eq!(&all.uvs[..m.uvs.len()], &m.uvs[..]);
        // Mur très court : au moins une travée.
        let tiny = rect(2.0, 1.0, 0.0, 3.0);
        let t = extrude_at(&tiny, 0.0, centroid(&tiny.footprint));
        assert!(t.uvs[..16].iter().all(|u| u[0] <= 1.0));
    }

    #[test]
    fn le_toit_en_croupe_a_quatre_pans_de_meme_pente_et_l_aire_attendue() {
        for rot in [0.0, 0.7, 2.0] {
            let b = rect(12.0, 8.0, rot, 7.0);
            let m = extrude_with_roof(&b, 0.0, centroid(&b.footprint), RoofKind::Hip);
            let max_y = m.positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
            assert!((max_y - 7.0).abs() < 1e-4, "{max_y}");
            // Quatre pans inclinés (4 + 4 + 3 + 3 sommets), tous à ≈ 35° : normale verticale entre 0,78 et 0,86.
            let slopes: Vec<&[f32; 3]> = m.normals.iter().filter(|n| n[1] > 0.3).collect();
            assert_eq!(slopes.len(), 14, "{slopes:?}");
            assert!(
                slopes.iter().all(|n| (0.78..0.86).contains(&n[1])),
                "{slopes:?}"
            );
            // Aire des pans = aire du rectangle / cos(pente), comme pour le toit à deux pans (même pente partout).
            let area: f64 = m
                .indices
                .chunks(3)
                .filter(|t| m.normals[t[0] as usize][1] > 0.3)
                .map(|t| tri_normal_and_area(&m, t).1)
                .sum();
            let want = 96.0 / (4.0f64 / (4.0f64.powi(2) + 2.8f64.powi(2)).sqrt());
            assert!((area - want).abs() < 0.05, "{area} contre {want}");
            // Triangles à l'endroit.
            for t in m.indices.chunks(3) {
                let (cr, _) = tri_normal_and_area(&m, t);
                let n = m.normals[t[0] as usize];
                assert!(
                    cr[0] * n[0] + cr[1] * n[1] + cr[2] * n[2] > 0.0,
                    "triangle à l'envers"
                );
            }
        }
    }

    #[test]
    fn un_batiment_presque_carre_a_un_toit_en_pyramide() {
        let b = rect(8.0, 8.0, 0.3, 6.0);
        let m = extrude_with_roof(&b, 0.0, centroid(&b.footprint), RoofKind::Hip);
        // Un seul sommet à la hauteur totale (le sommet de la pyramide, répété par face : 4 faces de 3 sommets).
        let tops = m
            .positions
            .iter()
            .filter(|p| (p[1] - 6.0).abs() < 1e-4)
            .count();
        assert_eq!(tops, 4);
        let slopes = m.normals.iter().filter(|n| n[1] > 0.3).count();
        assert_eq!(slopes, 12);
    }

    #[test]
    fn la_forme_du_toit_est_deterministe_et_la_part_de_croupes_est_celle_prevue() {
        let b = rect(12.0, 8.0, 0.0, 7.0);
        assert_eq!(roof_kind(&b), roof_kind(&b.clone()));
        assert_eq!(
            extrude_roofed_at(&b, 0.0, centroid(&b.footprint)),
            extrude_roofed_at(&b, 0.0, centroid(&b.footprint))
        );
        // Sur 4 000 bâtiments répartis, la part de croupes est celle fixée (35 %, à ± 3 points).
        let hips = (0..4_000)
            .filter(|i| {
                let mut h = rect(12.0, 8.0, 0.0, 7.0);
                for p in &mut h.footprint {
                    p[0] += f64::from(i % 80) * 17.3;
                    p[1] += f64::from(i / 80) * 13.1;
                }
                roof_kind(&h) == RoofKind::Hip
            })
            .count();
        let share = hips as f64 / 4_000.0;
        assert!((share - 0.35).abs() < 0.03, "{share}");
        // `extrude_roofed_at` choisit bien l'une des deux formes (jamais autre chose).
        let m = extrude_roofed_at(&b, 0.0, centroid(&b.footprint));
        let expect = extrude_with_roof(&b, 0.0, centroid(&b.footprint), roof_kind(&b));
        assert_eq!(m, expect);
    }

    #[test]
    fn un_immeuble_haut_recoit_des_balcons_a_chaque_etage_sauf_le_rez_de_chaussee() {
        // 30 m de façade, 12 m de profondeur, 18 m de haut : 6 étages ; toit plat (aire > 400 m²).
        let b = rect(30.0, 12.0, 0.0, 18.0);
        let c = centroid(&b.footprint);
        let simple = extrude_at(&b, 0.0, c);
        let m = extrude_detailed_at(&b, 0.0, c, 0.0);
        assert!(m.positions.len() > simple.positions.len());
        assert_eq!(m.roles.len(), m.positions.len());
        assert_eq!(m.uvs.len(), m.positions.len());
        assert_eq!(m.normals.len(), m.positions.len());
        // Le début du maillage est celui de l'immeuble simple, inchangé.
        assert_eq!(
            &m.positions[..simple.positions.len()],
            &simple.positions[..]
        );
        assert_eq!(&m.indices[..simple.indices.len()], &simple.indices[..]);
        // Un balcon = 5 faces de dalle + 3 de garde-corps (4 sommets) : 12 sommets de verre par face de garde-corps ×.
        let glass = m.roles.iter().filter(|r| **r == ROLE_GLASS).count();
        assert!(glass > 0 && glass % 12 == 0, "{glass} sommets de verre");
        let balconies = glass / 12;
        // 8 travées (30 / 3,5 = 8,57 → 8) : 4 colonnes, 5 étages (1 à 5) → 20 balcons.
        assert_eq!(balconies, 4 * 5, "{balconies} balcons");
        // Aucun balcon au rez-de-chaussée : le plus bas sommet ajouté est sous la dalle du 1er étage (3 − 0,15).
        let low = m.positions[simple.positions.len()..]
            .iter()
            .map(|p| p[1])
            .fold(f32::MAX, f32::min);
        assert!((low - 2.85).abs() < 1e-4, "{low}");
        // Tout dépasse de la façade sud d'au plus la profondeur du balcon ; indices valides, normales unitaires.
        assert!(m.indices.iter().all(|&i| (i as usize) < m.positions.len()));
        assert_eq!(m.indices.len() % 3, 0);
        for n in &m.normals {
            let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            assert!((l - 1.0).abs() < 1e-4, "{n:?}");
        }
        assert!(m.positions.iter().all(|p| p.iter().all(|v| v.is_finite())));
        // Déterminisme.
        assert_eq!(m, extrude_detailed_at(&b, 0.0, c, 0.0));
    }

    /// Écrit l'immeuble à balcons en OBJ pour le regarder hors du moteur :
    /// `cargo test -p fg-zone exporter_immeuble_balcons -- --ignored`.
    #[test]
    #[ignore = "export manuel vers _agents/balcons.obj"]
    fn exporter_immeuble_balcons_en_obj() {
        let b = rect(30.0, 12.0, 0.0, 18.0);
        let m = extrude_detailed_at(&b, 0.0, centroid(&b.footprint), 0.0);
        let mut out = String::new();
        for p in &m.positions {
            out += &format!(
                "v {} {} {}
",
                p[0], p[1], p[2]
            );
        }
        for t in m.indices.chunks(3) {
            out += &format!(
                "f {} {} {}
",
                t[0] + 1,
                t[1] + 1,
                t[2] + 1
            );
        }
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../_agents/balcons.obj");
        std::fs::create_dir_all(concat!(env!("CARGO_MANIFEST_DIR"), "/../../_agents")).unwrap();
        std::fs::write(path, out).unwrap();
    }

    #[test]
    fn les_balcons_se_comptent_depuis_le_sol_visible_pas_depuis_le_pied_enfonce() {
        // Cas de la vue : immeuble enfoncé de 3 m (hauteur 15, pied à −3, sol visible à 0) : douze mètres visibles, donc quatre
        // étages et des balcons aux étages 1 à 3 (z = 3, 6 et 9), aucun à l'étage enterré ni au ras du sol. Toit plat (aire de
        // 360 m² mais plus de 12 m de haut : pas de toit en pente).
        let b = rect(30.0, 12.0, 0.0, 15.0);
        let c = centroid(&b.footprint);
        let simple = extrude_at(&b, -3.0, c);
        let m = extrude_detailed_at(&b, -3.0, c, 0.0);
        assert!(m.positions.len() > simple.positions.len());
        let added = &m.positions[simple.positions.len()..];
        let low = added.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        let high = added.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        assert!(
            (low - 2.85).abs() < 1e-4,
            "dalle la plus basse à {low} (attendu 2,85)"
        );
        assert!(
            (high - 10.0).abs() < 1e-4,
            "garde-corps le plus haut à {high} (attendu 10)"
        );
        // 8 travées : 4 colonnes × 3 étages = 12 balcons (12 sommets de verre chacun).
        let glass = m.roles.iter().filter(|r| **r == ROLE_GLASS).count();
        assert_eq!(glass / 12, 4 * 3, "{glass} sommets de verre");
    }

    #[test]
    fn les_balcons_ne_s_ajoutent_ni_aux_petits_immeubles_ni_aux_facades_courtes() {
        // Deux étages (6 m) : rien, le maillage est celui de l'immeuble simple.
        let bas = rect(40.0, 12.0, 0.0, 6.0);
        let c = centroid(&bas.footprint);
        assert_eq!(
            extrude_detailed_at(&bas, 0.0, c, 0.0),
            extrude_at(&bas, 0.0, c)
        );
        // Façade de 6 m (carré de 6 m sur 18 m de haut) : rien.
        let carre = rect(6.0, 6.0, 0.0, 18.0);
        let c = centroid(&carre.footprint);
        assert_eq!(
            extrude_detailed_at(&carre, 0.0, c, 0.0),
            extrude_at(&carre, 0.0, c)
        );
    }

    #[test]
    fn les_bouches_des_cheminees_sont_au_dessus_du_toit() {
        let mut avec = 0;
        for k in 0..20 {
            let mut b = rect(12.0, 8.0, 0.2, 7.0);
            for p in &mut b.footprint {
                p[0] += f64::from(k) * 37.0;
            }
            for [_, y, _] in cheminees(&b, 100.0, centroid(&b.footprint)) {
                avec += 1;
                assert!((107.0..108.5).contains(&y), "{y}");
            }
        }
        assert!(avec > 8, "{avec}");
    }

    #[test]
    fn la_maison_detaillee_a_debord_cheminee_porte_et_roles_alignes() {
        let (mut with_chimney, mut total) = (0, 0);
        for i in 0..300 {
            let mut b = rect(12.0, 8.0, 0.2, 7.0);
            for p in &mut b.footprint {
                p[0] += f64::from(i % 20) * 23.7;
                p[1] += f64::from(i / 20) * 19.3;
            }
            let c = centroid(&b.footprint);
            let simple = extrude_roofed_at(&b, 0.0, c);
            let m = extrude_detailed_at(&b, 0.0, c, 3.0);
            total += 1;
            // Plus de détail que la version simple ; rôles de même longueur que les sommets.
            assert!(m.positions.len() > simple.positions.len());
            assert_eq!(m.roles.len(), m.positions.len());
            assert_eq!(m.uvs.len(), m.positions.len());
            // La porte existe toujours (face de 12 m), 4 sommets.
            assert_eq!(m.roles.iter().filter(|r| **r == ROLE_DOOR).count(), 4);
            let bricks = m.roles.iter().filter(|r| **r == ROLE_BRICK).count();
            let max_y = m.positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
            if bricks > 0 {
                with_chimney += 1;
                // Une souche (4 faces et le dessus), ou une à chaque pignon sur les maisons anciennes.
                assert!(bricks == 20 || bricks == 40, "{bricks}");
                assert!(
                    (max_y - 8.0).abs() < 1e-4,
                    "cheminée 1 m au-dessus du faîtage : {max_y}"
                );
            } else {
                assert!((max_y - 7.0).abs() < 1e-4, "{max_y}");
            }
            // Le débord : le toit dépasse des murs d'au moins 0,3 m (étendue plus grande que la version simple).
            let ext = |mm: &BuildingMesh| {
                let xs: Vec<f32> = mm.positions.iter().map(|p| p[0]).collect();
                let zs: Vec<f32> = mm.positions.iter().map(|p| p[2]).collect();
                (xs.iter().cloned().fold(f32::MIN, f32::max)
                    - xs.iter().cloned().fold(f32::MAX, f32::min))
                .max(
                    zs.iter().cloned().fold(f32::MIN, f32::max)
                        - zs.iter().cloned().fold(f32::MAX, f32::min),
                )
            };
            assert!(
                ext(&m) > ext(&simple) + 0.3,
                "{} contre {}",
                ext(&m),
                ext(&simple)
            );
            // Normales unitaires et triangles à l'endroit.
            for n in &m.normals {
                let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                assert!((l - 1.0).abs() < 1e-4);
            }
            for t in m.indices.chunks(3) {
                let (cr, area) = tri_normal_and_area(&m, t);
                if area > 1e-9 {
                    let n = m.normals[t[0] as usize];
                    assert!(
                        cr[0] * n[0] + cr[1] * n[1] + cr[2] * n[2] > 0.0,
                        "triangle à l'envers"
                    );
                }
            }
        }
        let share = f64::from(with_chimney) / f64::from(total);
        assert!((share - 0.70).abs() < 0.08, "{share}");
    }

    #[test]
    fn la_maison_detaillee_se_deduit_du_toit_en_pente_et_la_fusion_garde_les_roles() {
        // Pas de toit en pente (trop grand) : identique au maillage plat, sans rôles.
        let big = rect(40.0, 30.0, 0.3, 7.0);
        let c = centroid(&big.footprint);
        assert_eq!(
            extrude_detailed_at(&big, 0.0, c, 3.0),
            extrude_at(&big, 0.0, c)
        );
        // Fusion : maison détaillée + maillage sans rôles → rôles alignés sur les sommets.
        let h = rect(12.0, 8.0, 0.0, 7.0);
        let hc = centroid(&h.footprint);
        let d = extrude_detailed_at(&h, 0.0, hc, 3.0);
        let flat = extrude_at(&big, 0.0, hc);
        let all = merge(&[d.clone(), flat.clone()]);
        assert_eq!(all.roles.len(), all.positions.len());
        assert_eq!(&all.roles[..d.roles.len()], &d.roles[..]);
        assert!(all.roles[d.roles.len()..].iter().all(|r| *r == ROLE_WALL));
        // Maison étroite (< 6 m de long) : pas de porte.
        let small = rect(5.5, 5.0, 0.0, 5.0);
        let sm = extrude_detailed_at(&small, 0.0, centroid(&small.footprint), 3.0);
        assert!(sm.roles.iter().all(|r| *r != ROLE_DOOR));
    }

    #[test]
    fn les_lucarnes_reposent_sur_le_pan_et_gardent_les_roles_alignes() {
        let (mut with_dormer, mut eligible) = (0, 0);
        for i in 0..400 {
            let mut b = rect(14.0, 8.0, 0.35, 7.0);
            for p in &mut b.footprint {
                p[0] += f64::from(i % 20) * 21.1;
                p[1] += f64::from(i / 20) * 17.9;
            }
            let c = centroid(&b.footprint);
            let m = extrude_detailed_at(&b, 0.0, c, 3.0);
            eligible += 1;
            assert_eq!(m.roles.len(), m.positions.len());
            assert_eq!(m.uvs.len(), m.positions.len());
            let glass = m.roles.iter().filter(|r| **r == ROLE_GLASS).count();
            let max_y = m.positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
            if glass > 0 {
                with_dormer += 1;
                assert_eq!(glass, 4, "une fenêtre de lucarne");
                // La lucarne ne dépasse jamais le faîtage (la cheminée seule peut le faire : 8 m au plus).
                assert!(max_y <= 8.0 + 1e-4, "{max_y}");
            }
            // Tous les triangles non dégénérés sont à l'endroit, les normales unitaires.
            for t in m.indices.chunks(3) {
                let (cr, area) = tri_normal_and_area(&m, t);
                if area > 1e-9 {
                    let n = m.normals[t[0] as usize];
                    assert!(
                        cr[0] * n[0] + cr[1] * n[1] + cr[2] * n[2] > 0.0,
                        "triangle à l'envers"
                    );
                }
            }
            for n in &m.normals {
                let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                assert!((l - 1.0).abs() < 1e-4);
            }
        }
        let share = f64::from(with_dormer) / f64::from(eligible);
        assert!((share - 0.40).abs() < 0.08, "{share}");
        // Une petite maison (moins de 8 m) n'a jamais de lucarne.
        let small = rect(7.0, 6.0, 0.0, 6.0);
        let sm = extrude_detailed_at(&small, 0.0, centroid(&small.footprint), 3.0);
        assert!(sm.roles.iter().all(|r| *r != ROLE_GLASS));
    }

    /// Liste les maisons à toit en pente les plus proches de l'origine locale (données réelles `data/bati`, ou `FG_DATA`) :
    /// `cargo test -p fg-zone lister_maisons_proches -- --ignored --nocapture`. Sert à cadrer des captures.
    #[test]
    #[ignore = "demande data/bati"]
    fn lister_maisons_proches() {
        let dir = std::env::var("FG_DATA")
            .map(|d| std::path::PathBuf::from(d).join("bati"))
            .unwrap_or_else(|_| {
                std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/bati"))
            });
        let Ok((all, _)) = load_dir(&dir) else {
            println!("pas de données dans {dir:?}");
            return;
        };
        let mut near: Vec<(f64, [f64; 2], f64, f64)> = all
            .iter()
            .filter(|b| gable_rise(b).is_some())
            .map(|b| {
                let c = centroid(&b.footprint);
                let r = oriented_rect(&b.footprint).unwrap();
                (c[0].hypot(c[1]), c, r.half_long * 2.0, b.height)
            })
            .filter(|t| t.2 >= 9.0)
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (d, c, l, h) in near.iter().take(8) {
            println!(
                "à {d:.0} m : centre ({:.1}, {:.1}), long {l:.1} m, haut {h:.1} m",
                c[0], c[1]
            );
        }
    }

    /// Liste les immeubles qui reçoivent des balcons (toit plat, au moins trois étages, façade assez longue) les plus proches de
    /// l'origine locale, avec le centre de leur façade sud (là où se posent les balcons) :
    /// `cargo test -p fg-zone lister_immeubles_proches -- --ignored --nocapture`. Sert à cadrer des captures.
    #[test]
    #[ignore = "demande data/bati"]
    fn lister_immeubles_proches() {
        let dir = std::env::var("FG_DATA")
            .map(|d| std::path::PathBuf::from(d).join("bati"))
            .unwrap_or_else(|_| {
                std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/bati"))
            });
        let Ok((all, _)) = load_dir(&dir) else {
            println!("pas de données dans {dir:?}");
            return;
        };
        // (distance à l'origine, centre, longueur, hauteur, milieu de la façade sud)
        type Candidat = (f64, [f64; 2], f64, f64, [f64; 2]);
        let mut near: Vec<Candidat> = all
            .iter()
            .filter(|b| gable_rise(b).is_none() && b.height >= BALCONY_MIN_HEIGHT)
            .filter_map(|b| {
                let r = oriented_rect(&b.footprint)?;
                (r.half_long * 2.0 >= BALCONY_MIN_FACADE).then(|| {
                    let c = centroid(&b.footprint);
                    // Façade sud : côté −v de l'axe long.
                    let v = [-r.u[1], r.u[0]];
                    let south = [
                        r.centre[0] - v[0] * r.half_short,
                        r.centre[1] - v[1] * r.half_short,
                    ];
                    (c[0].hypot(c[1]), c, r.half_long * 2.0, b.height, south)
                })
            })
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (d, c, l, h, south) in near.iter().take(10) {
            println!(
                "à {d:.0} m : centre ({:.1}, {:.1}), long {l:.1} m, haut {h:.1} m, milieu façade sud ({:.1}, {:.1})",
                c[0], c[1], south[0], south[1]
            );
        }
    }

    /// Aire au sol (m²) des triangles de `m` tournés vers le ciel à la verticale : la partie plate d'un toit.
    fn aire_plate(m: &BuildingMesh) -> f32 {
        m.indices
            .as_chunks::<3>()
            .0
            .iter()
            .filter(|t| m.normals[t[0] as usize][1] > 0.999)
            .map(|t| {
                let [a, b, c] = [0, 1, 2].map(|k| m.positions[t[k] as usize]);
                0.5 * ((b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2])).abs()
            })
            .sum()
    }

    #[test]
    fn le_toit_en_retrait_finit_en_arete_et_un_pan_coupe_reste_aveugle() {
        // Maison réelle près de Falaise (BD TOPO, recalée à l'origine), avec ses arêtes de 22 et 41 cm.
        let mut b = block(18.0, 8.0, 0.0);
        b.footprint = vec![
            [18.4, 6.3],
            [18.2, 6.4],
            [11.6, 7.9],
            [11.2, 8.0],
            [0.0, 6.1],
            [1.3, 0.0],
            [13.3, 1.7],
            [18.8, 1.2],
        ];
        b.height = 10.8;
        let c = centroid(&b.footprint);
        let m = toit_en_retrait(&b, 0.0, c, DETAIL_OVERHANG).unwrap();
        // Une terrasse de 2 m de large ferait plus de 25 m² : ici le haut est un petit faîtage, sans rien de plat.
        assert!(aire_plate(&m) < 0.5, "{}", aire_plate(&m));
        // Aucun pan du toit n'est vrillé au point de devenir presque vertical.
        for n in m.normals.iter().filter(|n| n[1] > 0.05) {
            assert!(n[1] > 0.45, "pan trop raide : {n:?}");
        }
        // Les murs suivent le contour du toit : les arêtes de 22 et 41 cm ont disparu, aucun mur ne perce le toit.
        let contour = contour_simplifie(&b.footprint);
        assert_eq!(contour.len(), 6);
        for (p, n) in m.positions.iter().zip(&m.normals) {
            if n[1].abs() < 0.1 {
                let sur_le_contour = contour.iter().any(|q| {
                    (f64::from(p[0]) - (q[0] - c[0])).hypot(f64::from(p[2]) + (q[1] - c[1])) < 0.01
                });
                assert!(sur_le_contour, "mur hors contour : {p:?}");
            }
        }
    }
}
