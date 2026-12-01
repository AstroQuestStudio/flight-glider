//! Surfaces d'eau en 3D : plans d'eau (polygones de la BD TOPO) triangulés à altitude constante, cours d'eau (polylignes avec
//! une largeur) en rubans qui suivent l'altitude du terrain. Maillages **dans le repère de rendu Bevy** (x est, y haut,
//! z = −nord), relatifs à un centre, comme [`crate::bati::BuildingMesh`], toutes normales vers le haut.
//!
//! Les **îles** des plans d'eau sont découpées (chaque trou est relié à la rive par un pont avant la triangulation).
//! Limites assumées : les rubans de rivière n'ont pas de berges ; les largeurs viennent de la BD TOPO (`largeur` ou classe
//! de largeur, valeurs de repli **NON VÉRIFIÉES**, voir [`crate::vegetation::DEFAULT_RIVER_WIDTH`]).

use crate::bati::{signed_area, triangulate};
use crate::vegetation::{River, WaterBody};

/// Largeur minimale et maximale (m) d'un ruban de rivière : une donnée folle ne doit pas donner un fil ou un lac.
pub const MIN_RIVER_WIDTH: f64 = 1.0;
pub const MAX_RIVER_WIDTH: f64 = 250.0;
/// Largeur (m) de la bande de berge (sol humide) posée de chaque côté d'un ruban de rivière. **Supposée**, pas une donnée.
pub const BANK_WIDTH: f64 = 2.0;

/// Maillage d'une surface d'eau (repère de rendu, relatif à un centre).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WaterMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
}

impl WaterMesh {
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// Ajoute `other` à ce maillage (les deux partagent le même centre).
    pub fn append(&mut self, other: &WaterMesh) {
        let base = self.positions.len() as u32;
        self.positions.extend_from_slice(&other.positions);
        self.normals.extend_from_slice(&other.normals);
        self.indices.extend(other.indices.iter().map(|i| base + i));
    }
}

fn to_render(p: [f64; 2], alt: f64, center: [f64; 2]) -> [f32; 3] {
    [
        (p[0] - center[0]) as f32,
        alt as f32,
        (-(p[1] - center[1])) as f32,
    ]
}

fn dist2(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)
}

fn same(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9
}

/// Intersection **propre** (en un point intérieur aux deux) des segments [a, b] et [c, d].
fn segs_cross(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    let o = |p: [f64; 2], q: [f64; 2], r: [f64; 2]| {
        (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
    };
    o(a, b, c) * o(a, b, d) < 0.0 && o(c, d, a) * o(c, d, b) < 0.0
}

/// Le point est-il dans l'anneau (lancer de rayon vers l'est) ?
fn in_ring(ring: &[[f64; 2]], p: [f64; 2]) -> bool {
    let n = ring.len();
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
        {
            inside = !inside;
        }
    }
    inside
}

/// Fusionne un trou (anneau en sens horaire) dans l'anneau extérieur (sens trigonométrique) par un **pont** : un segment
/// aller-retour entre le sommet le plus à l'est du trou et le sommet extérieur visible le plus proche. Le résultat est un seul
/// polygone, faiblement simple (le pont est parcouru deux fois), que le découpage d'oreilles sait trianguler.
fn bridge_hole(outer: &[[f64; 2]], hole: &[[f64; 2]]) -> Option<Vec<[f64; 2]>> {
    let im = (0..hole.len()).max_by(|&a, &b| hole[a][0].total_cmp(&hole[b][0]))?;
    let m = hole[im];
    let mut order: Vec<usize> = (0..outer.len()).collect();
    order.sort_by(|&a, &b| dist2(outer[a], m).total_cmp(&dist2(outer[b], m)));
    for iv in order {
        let v = outer[iv];
        if same(v, m) {
            continue;
        }
        let blocked = |ring: &[[f64; 2]]| {
            (0..ring.len()).any(|k| {
                let (p, q) = (ring[k], ring[(k + 1) % ring.len()]);
                !same(p, v) && !same(q, v) && !same(p, m) && !same(q, m) && segs_cross(m, v, p, q)
            })
        };
        if blocked(outer) || blocked(hole) {
            continue;
        }
        // Le pont doit passer dans l'eau (pas par-dessus la rive d'un polygone concave).
        if !in_ring(outer, [(m[0] + v[0]) * 0.5, (m[1] + v[1]) * 0.5]) {
            continue;
        }
        let mut out = Vec::with_capacity(outer.len() + hole.len() + 3);
        out.extend_from_slice(&outer[..=iv]);
        for k in 0..=hole.len() {
            out.push(hole[(im + k) % hole.len()]);
        }
        out.push(v);
        out.extend_from_slice(&outer[iv + 1..]);
        return Some(out);
    }
    None
}

/// Plan d'eau à l'altitude `level` (m), **îles comprises** (les anneaux suivants du `WaterBody` sont des trous : chacun est
/// relié à l'extérieur par un pont avant la triangulation). `None` si l'anneau extérieur a moins de 3 points, si `level` n'est
/// pas fini ou si une île ne peut pas être reliée (géométrie dégénérée : le plan d'eau est alors omis plutôt que faux).
/// Les trous dégénérés (moins de 3 points, aire nulle) sont ignorés.
pub fn pond_mesh(w: &WaterBody, level: f64, center: [f64; 2]) -> Option<WaterMesh> {
    if w.rings.is_empty() || !level.is_finite() {
        return None;
    }
    let mut ring = w.rings[0].clone();
    if ring.len() < 3 {
        return None;
    }
    // Sens trigonométrique en (est, nord) : face visible vue d'en haut.
    if signed_area(&ring) < 0.0 {
        ring.reverse();
    }
    // Trous en sens horaire, les plus à l'est d'abord (leurs ponts ne se croisent pas).
    let mut holes: Vec<Vec<[f64; 2]>> = w.rings[1..]
        .iter()
        .filter(|h| h.len() >= 3 && signed_area(h).abs() > 1e-9)
        .map(|h| {
            let mut h = h.clone();
            if signed_area(&h) > 0.0 {
                h.reverse();
            }
            h
        })
        .collect();
    let max_x = |h: &Vec<[f64; 2]>| h.iter().map(|p| p[0]).fold(f64::MIN, f64::max);
    holes.sort_by(|a, b| max_x(b).total_cmp(&max_x(a)));
    for h in &holes {
        ring = bridge_hole(&ring, h)?;
    }
    let tri = triangulate(&ring);
    if tri.is_empty() {
        return None;
    }
    let mut m = WaterMesh {
        positions: ring.iter().map(|p| to_render(*p, level, center)).collect(),
        normals: vec![[0.0, 1.0, 0.0]; ring.len()],
        indices: Vec::with_capacity(tri.len() * 3),
    };
    for t in tri {
        m.indices.extend(t);
    }
    Some(m)
}

/// Bandes de **berge** autour d'un plan d'eau : une bande de largeur `bank_w` le long de chaque anneau, du côté **opposé à
/// l'eau** (vers l'extérieur pour la rive, vers l'intérieur de l'île pour un trou), à la même altitude `level` que le plan
/// d'eau. Le décalage utilise la normale moyenne aux sommets (onglet limité à deux fois la largeur). `None` si `level` n'est
/// pas fini, si `bank_w` n'est pas strictement positif, ou si aucun anneau n'a trois sommets distincts. Les concavités plus
/// étroites que `bank_w` peuvent faire se recouvrir la bande (approximation, sans conséquence visible à 2 m).
pub fn pond_bank_mesh(
    w: &WaterBody,
    level: f64,
    center: [f64; 2],
    bank_w: f64,
) -> Option<WaterMesh> {
    if !level.is_finite() || !(bank_w.is_finite() && bank_w > 0.0) {
        return None;
    }
    let mut m = WaterMesh::default();
    for (k, raw) in w.rings.iter().enumerate() {
        // Sommets distincts consécutifs (l'anneau est implicitement fermé).
        let mut ring: Vec<[f64; 2]> = Vec::with_capacity(raw.len());
        for p in raw {
            if ring
                .last()
                .is_none_or(|q| (q[0] - p[0]).hypot(q[1] - p[1]) > 1e-3)
            {
                ring.push(*p);
            }
        }
        if ring.len() > 1
            && (ring[0][0] - ring[ring.len() - 1][0]).hypot(ring[0][1] - ring[ring.len() - 1][1])
                <= 1e-3
        {
            ring.pop();
        }
        let n = ring.len();
        let area = signed_area(&ring);
        if n < 3 || area.abs() < 1e-6 {
            continue;
        }
        // Normale gauche de chaque arête ; l'intérieur de l'anneau est à gauche si l'anneau est antihoraire. L'eau est à
        // l'intérieur de l'anneau extérieur et à l'extérieur d'un trou : la berge est du côté opposé à l'eau.
        let sgn = area.signum();
        let away = if k == 0 { -sgn } else { sgn };
        let edge_n: Vec<[f64; 2]> = (0..n)
            .map(|i| {
                let (p, q) = (ring[i], ring[(i + 1) % n]);
                let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
                let l = dx.hypot(dy);
                [-dy / l * away, dx / l * away]
            })
            .collect();
        let base = (m.positions.len()) as u32;
        for i in 0..n {
            let (a, b) = (edge_n[(i + n - 1) % n], edge_n[i]);
            let s = [a[0] + b[0], a[1] + b[1]];
            let l = s[0].hypot(s[1]);
            let off = if l < 1e-9 {
                [a[0] * bank_w, a[1] * bank_w]
            } else {
                let u = [s[0] / l, s[1] / l];
                let cos = (u[0] * a[0] + u[1] * a[1]).max(0.5);
                [u[0] / cos * bank_w, u[1] / cos * bank_w]
            };
            m.positions.push(to_render(ring[i], level, center));
            m.positions.push(to_render(
                [ring[i][0] + off[0], ring[i][1] + off[1]],
                level,
                center,
            ));
            m.normals.extend([[0.0, 1.0, 0.0]; 2]);
        }
        for i in 0..n as u32 {
            let j = (i + 1) % n as u32;
            let (p0, q0, p1, q1) = (
                base + 2 * i,
                base + 2 * i + 1,
                base + 2 * j,
                base + 2 * j + 1,
            );
            // Chaque triangle est orienté pour regarder vers le haut (y > 0), quel que soit le sens de l'anneau.
            for tri in [[p0, q0, q1], [p0, q1, p1]] {
                let pos = |t: u32| m.positions[t as usize];
                let (a, b, c) = (pos(tri[0]), pos(tri[1]), pos(tri[2]));
                let cross_y = (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]);
                if cross_y >= 0.0 {
                    m.indices.extend(tri);
                } else {
                    m.indices.extend([tri[0], tri[2], tri[1]]);
                }
            }
        }
    }
    (!m.is_empty()).then_some(m)
}

/// Demi-largeur (m) d'un ruban de rivière, bornée.
fn river_half_width(r: &River) -> f64 {
    r.width_m.clamp(MIN_RIVER_WIDTH, MAX_RIVER_WIDTH) * 0.5
}

/// Nœud d'une rivière : (point, altitude, décalage latéral moyenné aux angles).
type RiverNode = ([f64; 2], f64, [f64; 2]);

/// Nœuds d'une rivière avec leur décalage latéral.
fn river_nodes(r: &River, levels: &[f64]) -> Option<Vec<RiverNode>> {
    let mut pts: Vec<([f64; 2], f64)> = Vec::with_capacity(r.line.len());
    for (p, &h) in r.line.iter().zip(levels) {
        if levels.len() == r.line.len()
            && h.is_finite()
            && pts
                .last()
                .is_none_or(|(q, _)| (q[0] - p[0]).hypot(q[1] - p[1]) > 1e-3)
        {
            pts.push((*p, h));
        }
    }
    if pts.len() < 2 {
        return None;
    }
    let seg_n: Vec<[f64; 2]> = pts
        .windows(2)
        .map(|w| {
            let (dx, dy) = (w[1].0[0] - w[0].0[0], w[1].0[1] - w[0].0[1]);
            let l = dx.hypot(dy);
            [-dy / l, dx / l]
        })
        .collect();
    Some(
        pts.iter()
            .enumerate()
            .map(|(i, (p, h))| {
                let n = match (i.checked_sub(1).map(|k| seg_n[k]), seg_n.get(i)) {
                    (Some(a), Some(b)) => {
                        let s = [a[0] + b[0], a[1] + b[1]];
                        let l = s[0].hypot(s[1]);
                        if l < 1e-9 {
                            a
                        } else {
                            let u = [s[0] / l, s[1] / l];
                            let cos = (u[0] * a[0] + u[1] * a[1]).max(0.5);
                            [u[0] / cos, u[1] / cos]
                        }
                    }
                    (Some(a), None) => a,
                    (None, Some(b)) => *b,
                    (None, None) => unreachable!("au moins deux nœuds"),
                };
                (*p, *h, n)
            })
            .collect(),
    )
}

/// Bandes de **berge** de part et d'autre du ruban de rivière : de la demi-largeur à la demi-largeur plus `bank_w`, à la même
/// altitude que le ruban (elles se raccordent à lui sans recouvrement ni trou). `None` dans les mêmes cas que
/// [`river_mesh`] ou si `bank_w` n'est pas un nombre strictement positif.
pub fn river_bank_mesh(
    r: &River,
    levels: &[f64],
    center: [f64; 2],
    bank_w: f64,
) -> Option<WaterMesh> {
    if !(bank_w.is_finite() && bank_w > 0.0) {
        return None;
    }
    let nodes = river_nodes(r, levels)?;
    let half = river_half_width(r);
    let mut m = WaterMesh::default();
    for (p, h, n) in &nodes {
        // Quatre sommets par nœud : berge gauche extérieure et intérieure, berge droite intérieure et extérieure.
        for d in [half + bank_w, half, -half, -(half + bank_w)] {
            m.positions
                .push(to_render([p[0] + n[0] * d, p[1] + n[1] * d], *h, center));
            m.normals.push([0.0, 1.0, 0.0]);
        }
    }
    for i in 0..nodes.len() as u32 - 1 {
        let (a, b) = (4 * i, 4 * i + 4);
        // Gauche : (extérieur, intérieur) ; droite : (intérieur, extérieur), même sens que le ruban (l, r).
        m.indices.extend([
            a,
            a + 1,
            b + 1,
            a,
            b + 1,
            b,
            a + 2,
            a + 3,
            b + 3,
            a + 2,
            b + 3,
            b + 2,
        ]);
    }
    Some(m)
}

/// Ruban de rivière : `levels[i]` est l'altitude (m) du nœud `i` de la polyligne. `None` si moins de 2 nœuds distincts ou si
/// `levels` n'a pas la bonne longueur. Aux angles, le décalage latéral est moyenné (onglet limité à 2 fois la demi-largeur).
pub fn river_mesh(r: &River, levels: &[f64], center: [f64; 2]) -> Option<WaterMesh> {
    let nodes = river_nodes(r, levels)?;
    let half = river_half_width(r);
    let mut m = WaterMesh::default();
    for (p, h, n) in &nodes {
        let left = [p[0] + n[0] * half, p[1] + n[1] * half];
        let right = [p[0] - n[0] * half, p[1] - n[1] * half];
        m.positions.push(to_render(left, *h, center));
        m.positions.push(to_render(right, *h, center));
        m.normals.extend([[0.0, 1.0, 0.0]; 2]);
    }
    for i in 0..nodes.len() as u32 - 1 {
        let (l0, r0, l1, r1) = (2 * i, 2 * i + 1, 2 * i + 2, 2 * i + 3);
        m.indices.extend([l0, r0, r1, l0, r1, l1]);
    }
    Some(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pond(ring: Vec<[f64; 2]>) -> WaterBody {
        WaterBody {
            id: "t".into(),
            nature: String::new(),
            rings: vec![ring],
        }
    }

    fn river(line: Vec<[f64; 2]>, width_m: f64) -> River {
        River {
            id: "r".into(),
            width_m,
            line,
        }
    }

    /// Aire et normale géométrique (haut = +y) de chaque triangle.
    fn tri_up_areas(m: &WaterMesh) -> Vec<f64> {
        m.indices
            .chunks(3)
            .map(|t| {
                let (a, b, c) = (
                    m.positions[t[0] as usize],
                    m.positions[t[1] as usize],
                    m.positions[t[2] as usize],
                );
                let (e1, e2) = ([b[0] - a[0], b[2] - a[2]], [c[0] - a[0], c[2] - a[2]]);
                // Produit vectoriel, composante y (vers le haut quand le triangle est à l'endroit vu d'en haut).
                let cy = e1[1] * e2[0] - e1[0] * e2[1];
                0.5 * f64::from(cy)
            })
            .collect()
    }

    #[test]
    fn un_plan_d_eau_est_plat_a_l_endroit_et_d_aire_exacte_dans_les_deux_sens() {
        let sq = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        let mut rev = sq.clone();
        rev.reverse();
        for ring in [sq, rev] {
            let m = pond_mesh(&pond(ring), 123.0, [5.0, 5.0]).unwrap();
            assert!(m.positions.iter().all(|p| (p[1] - 123.0).abs() < 1e-4));
            let areas = tri_up_areas(&m);
            assert!(
                areas.iter().all(|a| *a > 0.0),
                "triangle à l'envers : {areas:?}"
            );
            assert!((areas.iter().sum::<f64>() - 100.0).abs() < 1e-3);
            assert!(m.normals.iter().all(|n| *n == [0.0, 1.0, 0.0]));
        }
    }

    fn up_area(m: &WaterMesh) -> f64 {
        tri_up_areas(m).iter().sum()
    }

    #[test]
    fn les_iles_sont_decoupees_et_l_aire_est_exacte() {
        let outer = vec![[0.0, 0.0], [20.0, 0.0], [20.0, 20.0], [0.0, 20.0]];
        // Une île triangulaire (aire 4,5) donnée dans un sens ou dans l'autre.
        for island in [
            vec![[5.0, 5.0], [8.0, 5.0], [8.0, 8.0]],
            vec![[8.0, 8.0], [8.0, 5.0], [5.0, 5.0]],
        ] {
            let mut w = pond(outer.clone());
            w.rings.push(island);
            let m = pond_mesh(&w, 0.0, [0.0, 0.0]).expect("plan d'eau avec île");
            let areas = tri_up_areas(&m);
            assert!(
                areas.iter().all(|a| *a >= -1e-9),
                "triangle à l'envers : {areas:?}"
            );
            assert!(
                (up_area(&m) - (400.0 - 4.5)).abs() < 1e-6,
                "{}",
                up_area(&m)
            );
        }
        // Une grande île carrée de 6 × 6 au centre et une petite île à l'est : 400 − 36 − 4.
        let mut w = pond(outer.clone());
        w.rings
            .push(vec![[7.0, 7.0], [13.0, 7.0], [13.0, 13.0], [7.0, 13.0]]);
        w.rings
            .push(vec![[16.0, 3.0], [18.0, 3.0], [18.0, 5.0], [16.0, 5.0]]);
        let m = pond_mesh(&w, 0.0, [0.0, 0.0]).unwrap();
        assert!(
            (up_area(&m) - (400.0 - 36.0 - 4.0)).abs() < 1e-6,
            "{}",
            up_area(&m)
        );
        // Aucun triangle ne recouvre le centre de l'île : le point (10, 10) n'est dans aucun triangle.
        let inside = m.indices.chunks(3).any(|t| {
            let p = |i: u32| {
                let q = m.positions[i as usize];
                [f64::from(q[0]), f64::from(-q[2])]
            };
            let (a, b, c) = (p(t[0]), p(t[1]), p(t[2]));
            let o = |p: [f64; 2], q: [f64; 2], r: [f64; 2]| {
                (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
            };
            let x = [10.0, 10.0];
            let (d1, d2, d3) = (o(a, b, x), o(b, c, x), o(c, a, x));
            (d1 >= 0.0 && d2 >= 0.0 && d3 >= 0.0) || (d1 <= 0.0 && d2 <= 0.0 && d3 <= 0.0)
        });
        assert!(!inside, "l'île est recouverte d'eau");
    }

    #[test]
    fn un_plan_d_eau_concave_avec_ile_et_les_cas_degeneres() {
        // Un « C » avec une île dans la branche du bas.
        let mut c = pond(vec![
            [0.0, 0.0],
            [30.0, 0.0],
            [30.0, 8.0],
            [8.0, 8.0],
            [8.0, 16.0],
            [30.0, 16.0],
            [30.0, 24.0],
            [0.0, 24.0],
        ]);
        c.rings
            .push(vec![[14.0, 2.0], [20.0, 2.0], [20.0, 5.0], [14.0, 5.0]]);
        let want = 30.0 * 24.0 - 22.0 * 8.0 - 18.0;
        let m = pond_mesh(&c, 0.0, [0.0, 0.0]).expect("C avec île");
        assert!(
            (up_area(&m) - want).abs() < 1e-6,
            "{} contre {want}",
            up_area(&m)
        );
        // Trou dégénéré ou réduit à deux points : ignoré, plan d'eau entier.
        let mut d = pond(vec![[0.0, 0.0], [20.0, 0.0], [20.0, 20.0], [0.0, 20.0]]);
        d.rings.push(vec![[5.0, 5.0], [6.0, 6.0]]);
        d.rings.push(vec![[9.0, 9.0], [10.0, 10.0], [11.0, 11.0]]);
        assert!((up_area(&pond_mesh(&d, 0.0, [0.0, 0.0]).unwrap()) - 400.0).abs() < 1e-6);
        // Anneau extérieur dégénéré ou altitude folle : rien.
        assert!(pond_mesh(&pond(vec![[0.0, 0.0], [1.0, 1.0]]), 0.0, [0.0, 0.0]).is_none());
        let ok = pond(vec![[0.0, 0.0], [4.0, 0.0], [4.0, 4.0]]);
        assert!(pond_mesh(&ok, f64::NAN, [0.0, 0.0]).is_none());
    }

    #[test]
    fn une_riviere_droite_fait_un_ruban_de_la_bonne_largeur_a_l_endroit() {
        let r = river(vec![[0.0, 0.0], [100.0, 0.0], [200.0, 0.0]], 10.0);
        let m = river_mesh(&r, &[50.0, 51.0, 52.0], [0.0, 0.0]).unwrap();
        // 200 m × 10 m = 2000 m² ; 2 triangles par segment.
        let areas = tri_up_areas(&m);
        assert_eq!(areas.len(), 4);
        assert!(areas.iter().all(|a| *a > 0.0), "{areas:?}");
        assert!((areas.iter().sum::<f64>() - 2000.0).abs() < 1e-2);
        // L'altitude suit les nœuds.
        assert_eq!(m.positions[0][1], 50.0);
        assert_eq!(m.positions[4][1], 52.0);
    }

    #[test]
    fn un_coude_garde_la_largeur_sans_trou_ni_valeur_folle() {
        let r = river(vec![[0.0, 0.0], [100.0, 0.0], [100.0, 100.0]], 10.0);
        let m = river_mesh(&r, &[0.0, 0.0, 0.0], [0.0, 0.0]).unwrap();
        assert!(m.positions.iter().all(|p| p.iter().all(|v| v.is_finite())));
        let areas = tri_up_areas(&m);
        assert!(areas.iter().all(|a| *a > 0.0), "{areas:?}");
        // Environ 200 m × 10 m, à l'angle près (l'onglet ajoute ou retire un peu).
        let total: f64 = areas.iter().sum();
        assert!((1900.0..2100.0).contains(&total), "{total}");
        // Largeurs folles bornées, doublons ignorés, longueur d'altitudes fausse refusée.
        let thin = river(vec![[0.0, 0.0], [0.0, 0.0], [50.0, 0.0]], 1.0e-9);
        let m = river_mesh(&thin, &[0.0, 0.0, 0.0], [0.0, 0.0]).unwrap();
        assert!((tri_up_areas(&m).iter().sum::<f64>() - 50.0 * MIN_RIVER_WIDTH).abs() < 1e-3);
        assert!(river_mesh(&thin, &[0.0], [0.0, 0.0]).is_none());
        assert!(river_mesh(&river(vec![[1.0, 1.0]], 5.0), &[0.0], [0.0, 0.0]).is_none());
    }

    #[test]
    fn le_centre_decale_les_positions_et_les_maillages_se_concatenent() {
        let sq = pond(vec![
            [100.0, 200.0],
            [110.0, 200.0],
            [110.0, 210.0],
            [100.0, 210.0],
        ]);
        let a = pond_mesh(&sq, 5.0, [100.0, 200.0]).unwrap();
        // Repère de rendu : x est, z = −nord, relatifs au centre.
        assert!(a.positions.contains(&[0.0, 5.0, 0.0]));
        assert!(a.positions.contains(&[10.0, 5.0, -10.0]));
        let mut all = a.clone();
        all.append(&a);
        assert_eq!(all.positions.len(), 8);
        assert_eq!(all.indices.len(), 12);
        assert!(all.indices.iter().all(|&i| (i as usize) < 8));
    }

    /// Mesure sur les vraies données (`cargo test -p fg-zone --release eau_reelle -- --ignored --nocapture`) ; dossier des
    /// données dans `FG_DATA` (par défaut `../../data`).
    #[test]
    #[ignore = "demande data/eau (FG_DATA pour la situer)"]
    fn mesure_sur_la_vraie_eau() {
        let root = std::env::var("FG_DATA").unwrap_or_else(|_| "../../data".into());
        let (ponds, info) = crate::vegetation::load_water(&std::path::Path::new(&root).join("eau"))
            .expect("data/eau");
        let (mut with_holes, mut built, mut failed, mut bad_area) = (0, 0, 0, 0);
        let mut worst = 0.0f64;
        for p in &ponds {
            let holes = p.rings.len() > 1;
            with_holes += usize::from(holes);
            // Aire attendue : extérieur moins trous valides (sans recouvrement, hypothèse de la BD TOPO).
            let want = signed_area(&p.rings[0]).abs()
                - p.rings[1..]
                    .iter()
                    .filter(|h| h.len() >= 3)
                    .map(|h| signed_area(h).abs())
                    .sum::<f64>();
            match pond_mesh(p, 0.0, [0.0, 0.0]) {
                Some(m) => {
                    built += 1;
                    let got = up_area(&m);
                    let rel = (got - want).abs() / want.abs().max(1.0);
                    worst = worst.max(rel);
                    if rel > 1e-3 {
                        bad_area += 1;
                    }
                }
                None => failed += 1,
            }
        }
        // Où se trouve le plus grand plan d'eau avec îles (pour une capture : `--pos x y`).
        if let Some(p) = ponds.iter().filter(|p| p.rings.len() > 1).max_by(|a, b| {
            signed_area(&a.rings[0])
                .abs()
                .total_cmp(&signed_area(&b.rings[0]).abs())
        }) && let Some((x0, y0, x1, y1)) = p.bounds()
        {
            eprintln!(
                "plus grand plan d'eau avec îles : centre ({:.0}, {:.0}), {} île(s), aire {:.0} m²",
                (x0 + x1) * 0.5,
                (y0 + y1) * 0.5,
                p.rings.len() - 1,
                signed_area(&p.rings[0]).abs()
            );
        }
        eprintln!(
            "eau réelle : {} plans d'eau ({} fichiers), {} avec îles ; construits {built}, omis {failed} ; aire fausse (> 0,1 %) : {bad_area} ; pire écart relatif {worst:.2e}",
            ponds.len(),
            info.files,
            with_holes
        );
        assert!(
            failed * 20 <= ponds.len().max(1),
            "plus de 5 % omis : {failed}"
        );
        assert!(
            bad_area * 20 <= built.max(1),
            "plus de 5 % d'aires fausses : {bad_area}"
        );
    }

    #[test]
    fn les_berges_bordent_le_ruban_sans_recouvrement_ni_trou() {
        // Rivière droite de 100 m vers l'est, large de 10 m (demi-largeur 5), berges de 2 m, altitude 7.
        let r = river(vec![[0.0, 0.0], [50.0, 0.0], [100.0, 0.0]], 10.0);
        let levels = [7.0; 3];
        let ribbon = river_mesh(&r, &levels, [0.0, 0.0]).unwrap();
        let banks = river_bank_mesh(&r, &levels, [0.0, 0.0], 2.0).unwrap();
        // Aires : ruban 100 × 10, deux berges 100 × 2.
        let area = |m: &WaterMesh| -> f64 {
            m.indices
                .chunks(3)
                .map(|t| {
                    let p = |i: u32| m.positions[i as usize];
                    let (a, b, c) = (p(t[0]), p(t[1]), p(t[2]));
                    let (u, v) = ([b[0] - a[0], b[2] - a[2]], [c[0] - a[0], c[2] - a[2]]);
                    0.5 * (u[0] * v[1] - u[1] * v[0]).abs() as f64
                })
                .sum()
        };
        assert!((area(&ribbon) - 1000.0).abs() < 1e-3, "{}", area(&ribbon));
        assert!((area(&banks) - 400.0).abs() < 1e-3, "{}", area(&banks));
        // Chaque triangle de berge regarde vers le haut (y > 0) et toutes les altitudes valent 7.
        for t in banks.indices.chunks(3) {
            let p = |i: u32| banks.positions[i as usize];
            let (a, b, c) = (p(t[0]), p(t[1]), p(t[2]));
            let n = [
                (b[1] - a[1]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[1] - a[1]),
                (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]),
                (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]),
            ];
            assert!(n[1] > 0.0, "normale {n:?}");
        }
        assert!(banks.positions.iter().all(|p| (p[1] - 7.0).abs() < 1e-5));
        // Dans le repère de rendu (z = −nord), les berges occupent |z| de 5 à 7 de chaque côté : rien dans le ruban.
        assert!(
            banks
                .positions
                .iter()
                .all(|p| (5.0 - 1e-4..=7.0 + 1e-4).contains(&p[2].abs()))
        );
        assert_eq!(banks.normals.len(), banks.positions.len());
        assert!(
            banks
                .indices
                .iter()
                .all(|&i| (i as usize) < banks.positions.len())
        );
    }

    #[test]
    fn les_berges_refusent_les_cas_invalides() {
        let r = river(vec![[0.0, 0.0], [10.0, 0.0]], 4.0);
        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert!(
                river_bank_mesh(&r, &[1.0, 1.0], [0.0, 0.0], bad).is_none(),
                "{bad}"
            );
        }
        // Un seul nœud distinct, ou niveaux de mauvaise longueur : comme le ruban.
        let un = river(vec![[0.0, 0.0], [0.0, 0.0]], 4.0);
        assert!(river_bank_mesh(&un, &[1.0, 1.0], [0.0, 0.0], 2.0).is_none());
        assert!(river_bank_mesh(&r, &[1.0], [0.0, 0.0], 2.0).is_none());
    }

    #[test]
    fn les_berges_suivent_un_coude_sans_valeur_non_finie() {
        let r = river(
            vec![[0.0, 0.0], [30.0, 0.0], [30.0, 30.0], [0.0, 30.0]],
            6.0,
        );
        let m = river_bank_mesh(&r, &[1.0, 2.0, 3.0, 4.0], [15.0, 15.0], BANK_WIDTH).unwrap();
        assert!(m.positions.iter().all(|p| p.iter().all(|v| v.is_finite())));
        assert_eq!(m.indices.len(), 3 * 4 * 3);
    }

    /// Écrit une rivière sinueuse avec ses berges en OBJ (deux objets : `ruban`, `berges`) pour la regarder hors du moteur :
    /// `cargo test -p fg-zone exporter_riviere_berges -- --ignored`.
    #[test]
    #[ignore = "export manuel vers _agents/riviere.obj"]
    fn exporter_riviere_berges_en_obj() {
        let line: Vec<[f64; 2]> = (0..=40)
            .map(|i| {
                let x = f64::from(i) * 5.0;
                [x, 18.0 * (x / 32.0).sin() + 6.0 * (x / 11.0).sin()]
            })
            .collect();
        let r = river(line.clone(), 10.0);
        let levels = vec![5.0; line.len()];
        let ribbon = river_mesh(&r, &levels, [100.0, 0.0]).unwrap();
        let banks = river_bank_mesh(&r, &levels, [100.0, 0.0], BANK_WIDTH).unwrap();
        let mut out = String::new();
        let mut base = 1;
        for (name, m) in [("ruban", &ribbon), ("berges", &banks)] {
            out += &format!(
                "o {name}
"
            );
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
                    t[0] + base,
                    t[1] + base,
                    t[2] + base
                );
            }
            base += m.positions.len() as u32;
        }
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../_agents");
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(format!("{dir}/riviere.obj"), out).unwrap();
    }

    /// Liste les cours d'eau et plans d'eau les plus proches de l'origine locale (données réelles `data/cours_eau` et
    /// `data/eau`, ou `FG_DATA`) avec un point du tracé : `cargo test -p fg-zone lister_eau_proche -- --ignored --nocapture`.
    /// Sert à cadrer des captures rapprochées.
    #[test]
    #[ignore = "demande data/cours_eau et data/eau"]
    fn lister_eau_proche() {
        let root = std::env::var("FG_DATA").unwrap_or_else(|_| "../../data".into());
        let root = std::path::Path::new(&root);
        if let Ok((rivers, _)) = crate::vegetation::load_rivers(&root.join("cours_eau")) {
            let mut near: Vec<(f64, [f64; 2], f64)> = rivers
                .iter()
                .filter_map(|r| {
                    r.line
                        .iter()
                        .map(|p| (p[0].hypot(p[1]), *p, r.width_m))
                        .min_by(|a, b| a.0.total_cmp(&b.0))
                })
                .collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (d, p, w) in near.iter().take(6) {
                println!(
                    "rivière à {d:.0} m : point ({:.1}, {:.1}), largeur {w:.1} m",
                    p[0], p[1]
                );
            }
        }
        if let Ok((ponds, _)) = crate::vegetation::load_water(&root.join("eau")) {
            let mut near: Vec<(f64, [f64; 2])> = ponds
                .iter()
                .filter_map(|b| {
                    b.rings[0]
                        .iter()
                        .map(|p| (p[0].hypot(p[1]), *p))
                        .min_by(|a, c| a.0.total_cmp(&c.0))
                })
                .collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (d, p) in near.iter().take(6) {
                println!(
                    "plan d'eau à {d:.0} m : point du bord ({:.1}, {:.1})",
                    p[0], p[1]
                );
            }
        }
    }

    /// Anneau régulier de `n` côtés de rayon `r` autour de `c`, antihoraire.
    fn disque(c: [f64; 2], r: f64, n: usize) -> Vec<[f64; 2]> {
        (0..n)
            .map(|i| {
                let a = std::f64::consts::TAU * i as f64 / n as f64;
                [c[0] + r * a.cos(), c[1] + r * a.sin()]
            })
            .collect()
    }

    #[test]
    fn la_berge_d_un_etang_entoure_la_rive_dans_les_deux_sens() {
        let mut cw = disque([0.0, 0.0], 50.0, 96);
        let ccw = cw.clone();
        cw.reverse();
        let area_ref = std::f64::consts::PI * ((52.0f64).powi(2) - 50.0f64.powi(2));
        for ring in [ccw, cw] {
            let m = pond_bank_mesh(&pond(ring), 12.0, [0.0, 0.0], 2.0).unwrap();
            let areas = tri_up_areas(&m);
            assert!(areas.iter().all(|a| *a > 0.0), "triangle à l'envers");
            // Aire de la couronne de 2 m (polygone à 96 côtés : écart de l'ordre du pour cent).
            assert!(
                (areas.iter().sum::<f64>() / area_ref - 1.0).abs() < 0.03,
                "{}",
                areas.iter().sum::<f64>()
            );
            // Altitude constante ; tous les points à un rayon de 50 à 52 m (donc hors de l'eau) ; normales vers le haut.
            assert!(m.positions.iter().all(|p| (p[1] - 12.0).abs() < 1e-4));
            assert!(m.positions.iter().all(|p| {
                let r = f64::from(p[0]).hypot(f64::from(p[2]));
                (49.9..=52.4).contains(&r)
            }));
            assert!(m.normals.iter().all(|n| *n == [0.0, 1.0, 0.0]));
        }
    }

    #[test]
    fn la_berge_d_une_ile_est_dans_l_ile_pas_dans_l_eau() {
        let w = WaterBody {
            id: "i".into(),
            nature: String::new(),
            rings: vec![disque([0.0, 0.0], 50.0, 64), disque([5.0, 0.0], 10.0, 48)],
        };
        let m = pond_bank_mesh(&w, 3.0, [0.0, 0.0], 2.0).unwrap();
        // Deux anneaux : 64 + 48 sommets, deux sommets par nœud.
        assert_eq!(m.positions.len(), 2 * (64 + 48));
        // Les points de la berge de l'île sont entre 8 m et 10 m du centre de l'île (dans l'île, côté opposé à l'eau).
        let isl: Vec<&[f32; 3]> = m
            .positions
            .iter()
            .filter(|p| (f64::from(p[0]) - 5.0).hypot(f64::from(p[2])) < 11.0)
            .collect();
        assert_eq!(isl.len(), 2 * 48);
        assert!(isl.iter().all(|p| {
            let r = (f64::from(p[0]) - 5.0).hypot(f64::from(p[2]));
            (7.9..=10.1).contains(&r)
        }));
        assert!(tri_up_areas(&m).iter().all(|a| *a > 0.0));
    }

    #[test]
    fn la_berge_d_un_etang_refuse_les_cas_invalides() {
        let ring = disque([0.0, 0.0], 10.0, 16);
        for bad in [0.0, -2.0, f64::NAN, f64::INFINITY] {
            assert!(pond_bank_mesh(&pond(ring.clone()), 1.0, [0.0, 0.0], bad).is_none());
        }
        assert!(pond_bank_mesh(&pond(ring.clone()), f64::NAN, [0.0, 0.0], 2.0).is_none());
        // Moins de trois sommets distincts, anneau dégénéré (aire nulle) : rien.
        assert!(
            pond_bank_mesh(&pond(vec![[0.0, 0.0], [1.0, 1.0]]), 1.0, [0.0, 0.0], 2.0).is_none()
        );
        assert!(
            pond_bank_mesh(
                &pond(vec![[0.0, 0.0], [1.0, 0.0], [2.0, 0.0]]),
                1.0,
                [0.0, 0.0],
                2.0
            )
            .is_none()
        );
        // Anneau fermé explicitement (dernier point = premier) : même résultat que non fermé.
        let mut closed = ring.clone();
        closed.push(ring[0]);
        let a = pond_bank_mesh(&pond(ring), 1.0, [0.0, 0.0], 2.0).unwrap();
        let b = pond_bank_mesh(&pond(closed), 1.0, [0.0, 0.0], 2.0).unwrap();
        assert_eq!(a.positions.len(), b.positions.len());
    }
}
