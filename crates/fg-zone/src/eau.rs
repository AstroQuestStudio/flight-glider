//! Surfaces d'eau en 3D : plans d'eau (polygones de la BD TOPO) triangulés à altitude constante, cours d'eau (polylignes avec
//! une largeur) en rubans qui suivent l'altitude du terrain. Maillages **dans le repère de rendu Bevy** (x est, y haut,
//! z = −nord), relatifs à un centre, comme [`crate::bati::BuildingMesh`], toutes normales vers le haut.
//!
//! Limites assumées : les **îles** d'un plan d'eau ne sont pas gérées (un plan d'eau avec trou est laissé de côté plutôt que
//! recouvrir l'île) ; les rubans de rivière n'ont pas de berges ; les largeurs viennent de la BD TOPO (`largeur` ou classe
//! de largeur, valeurs de repli **NON VÉRIFIÉES**, voir [`crate::vegetation::DEFAULT_RIVER_WIDTH`]).

use crate::bati::{signed_area, triangulate};
use crate::vegetation::{River, WaterBody};

/// Largeur minimale et maximale (m) d'un ruban de rivière : une donnée folle ne doit pas donner un fil ou un lac.
pub const MIN_RIVER_WIDTH: f64 = 1.0;
pub const MAX_RIVER_WIDTH: f64 = 250.0;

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

/// Plan d'eau à l'altitude `level` (m). `None` si l'objet a des îles (trous), pas d'anneau ou moins de 3 points.
pub fn pond_mesh(w: &WaterBody, level: f64, center: [f64; 2]) -> Option<WaterMesh> {
    if w.rings.len() != 1 || !level.is_finite() {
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

/// Ruban de rivière : `levels[i]` est l'altitude (m) du nœud `i` de la polyligne. `None` si moins de 2 nœuds distincts ou si
/// `levels` n'a pas la bonne longueur. Aux angles, le décalage latéral est moyenné (onglet limité à 2 fois la demi-largeur).
pub fn river_mesh(r: &River, levels: &[f64], center: [f64; 2]) -> Option<WaterMesh> {
    // Points distincts consécutifs, avec leur altitude.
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
    let half = r.width_m.clamp(MIN_RIVER_WIDTH, MAX_RIVER_WIDTH) * 0.5;
    // Normale gauche unitaire de chaque segment.
    let seg_n: Vec<[f64; 2]> = pts
        .windows(2)
        .map(|w| {
            let (dx, dy) = (w[1].0[0] - w[0].0[0], w[1].0[1] - w[0].0[1]);
            let l = dx.hypot(dy);
            [-dy / l, dx / l]
        })
        .collect();
    let mut m = WaterMesh::default();
    for (i, (p, h)) in pts.iter().enumerate() {
        // Décalage latéral du nœud : moyenne des normales des deux segments voisins, rallongée pour garder la largeur.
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
        let left = [p[0] + n[0] * half, p[1] + n[1] * half];
        let right = [p[0] - n[0] * half, p[1] - n[1] * half];
        m.positions.push(to_render(left, *h, center));
        m.positions.push(to_render(right, *h, center));
        m.normals.extend([[0.0, 1.0, 0.0]; 2]);
    }
    for i in 0..pts.len() as u32 - 1 {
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

    #[test]
    fn les_plans_d_eau_avec_ile_ou_degeneres_sont_laisses_de_cote() {
        let mut with_island = pond(vec![[0.0, 0.0], [20.0, 0.0], [20.0, 20.0], [0.0, 20.0]]);
        with_island
            .rings
            .push(vec![[5.0, 5.0], [8.0, 5.0], [8.0, 8.0]]);
        assert!(pond_mesh(&with_island, 0.0, [0.0, 0.0]).is_none());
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
}
