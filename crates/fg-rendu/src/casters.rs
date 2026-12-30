//! Occulteurs des ombres cuites dans la texture du sol : bâtiments (BD TOPO) et arbres (forêts BD TOPO, mêmes arbres que
//! ceux de `trees_view.rs`). Le calcul du masque est `fg_zone::shadow` ; ce module sélectionne les occulteurs d'un carré de
//! terrain et règle la force de l'ombre. Tout se fait en tâche de fond, pendant la fabrication d'un morceau.
//!
//! Approximations (NON VÉRIFIÉES) : sol plat sous chaque objet ; ombres des arbres calculées pour toute la forêt, même
//! au-delà du rayon où les arbres sont dessinés ; pas d'ombre du relief ; la photo aérienne contient déjà ses propres
//! ombres (prises à une heure inconnue) : on n'ajoute donc que 75 % de l'ombre franche.

use std::collections::HashMap;
use std::sync::Arc;

use fg_sim::fg_base::Ground;
use fg_sim::fg_zone::bati::Building;
use fg_sim::fg_zone::shadow::{Occluder, Sun, shadow_mask, shadow_reach};
use fg_sim::fg_zone::vegetation::{Forest, Tree, apply_canopy, scatter_trees};

/// Côté (m) des cellules de l'index (le même que celui des vues du bâti et des arbres).
pub const CELL: f64 = 400.0;
/// Espacement et graine des arbres : ceux de `trees_view.rs`, pour que les ombres correspondent aux arbres dessinés.
const TREE_SPACING: f64 = 14.0;
const TREE_SEED: u64 = 1_234;
/// Hauteur (m) maximale supposée d'un occulteur pour choisir ceux dont l'ombre tombe dans un carré, et portée maximale (m)
/// de l'ombre retenue (un soleil rasant allongerait l'ombre sans limite).
const MAX_CASTER_HEIGHT: f64 = 60.0;
const MAX_REACH: f64 = 300.0;
/// Part (sur 4) de l'ombre franche ajoutée à la photo (qui a déjà ses ombres, et reçoit aussi la carte d'ombres du
/// soleil : à trois quarts, le cumul au soleil rasant donnait du noir).
const STRENGTH_QUARTERS: u16 = 2;

pub struct Casters {
    pub buildings: Arc<Vec<Building>>,
    pub building_cells: HashMap<(i64, i64), Vec<usize>>,
    pub forests: Arc<Vec<Forest>>,
    pub forest_cells: HashMap<(i64, i64), Vec<usize>>,
    /// Canopée mesurée : mêmes hauteurs d'arbres que `trees_view` pour que les ombres correspondent aux arbres dessinés.
    pub canopy: Option<Arc<dyn Ground>>,
}

impl Casters {
    /// `None` s'il n'y a ni bâtiment ni forêt.
    pub fn new(
        buildings: Arc<Vec<Building>>,
        building_cells: HashMap<(i64, i64), Vec<usize>>,
        forests: Arc<Vec<Forest>>,
        forest_cells: HashMap<(i64, i64), Vec<usize>>,
    ) -> Option<Self> {
        (!building_cells.is_empty() || !forest_cells.is_empty()).then_some(Self {
            buildings,
            building_cells,
            forests,
            forest_cells,
            canopy: None,
        })
    }

    pub fn with_canopy(mut self, canopy: Option<Arc<dyn Ground>>) -> Self {
        self.canopy = canopy;
        self
    }

    /// Masque d'ombre (`n × n`, 255 = soleil) du carré de côté `size` (coin sud-ouest `(x0, y0)`), pour un soleil donné en
    /// repère de rendu (x est, y haut, z sud). `None` si le soleil est trop bas ou s'il n'y a rien à ombrer.
    pub fn mask(
        &self,
        x0: f64,
        y0: f64,
        size: f64,
        n: usize,
        sun_render: [f32; 3],
    ) -> Option<Vec<u8>> {
        // Rendu (x, y haut, z sud) vers local (x est, y nord, z haut).
        let sun = Sun::new([
            f64::from(sun_render[0]),
            -f64::from(sun_render[2]),
            f64::from(sun_render[1]),
        ])?;
        let margin = shadow_reach(MAX_CASTER_HEIGHT, &sun).min(MAX_REACH);
        // Cellules dont un occulteur peut jeter son ombre dans le carré : l'ombre va à l'opposé du soleil, mais on prend
        // toutes les directions (simple, et la marge est petite devant le carré).
        let (i0, i1) = (
            ((x0 - margin) / CELL).floor() as i64,
            ((x0 + size + margin) / CELL).floor() as i64,
        );
        let (j0, j1) = (
            ((y0 - margin) / CELL).floor() as i64,
            ((y0 + size + margin) / CELL).floor() as i64,
        );
        let mut trees: Vec<Tree> = Vec::new();
        let mut footprints: Vec<&Building> = Vec::new();
        for j in j0..=j1 {
            for i in i0..=i1 {
                if let Some(ids) = self.building_cells.get(&(i, j)) {
                    footprints.extend(ids.iter().map(|&k| &self.buildings[k]));
                }
                if let Some(ids) = self.forest_cells.get(&(i, j)) {
                    let rect = (
                        i as f64 * CELL,
                        j as f64 * CELL,
                        (i + 1) as f64 * CELL,
                        (j + 1) as f64 * CELL,
                    );
                    for &k in ids {
                        let mut cell_trees =
                            scatter_trees(&self.forests[k], rect, TREE_SPACING, TREE_SEED);
                        if let Some(c) = &self.canopy {
                            cell_trees = apply_canopy(cell_trees, c.as_ref());
                        }
                        trees.extend(cell_trees);
                    }
                }
            }
        }
        if footprints.is_empty() && trees.is_empty() {
            return None;
        }
        let occluders: Vec<Occluder> = footprints
            .iter()
            .map(|b| Occluder::from_building(b))
            .chain(trees.iter().map(Occluder::from_tree))
            .collect();
        let mut mask = shadow_mask(x0, y0, size, n, &sun, &occluders);
        // Ombre adoucie : la photo a déjà ses ombres.
        for m in &mut mask {
            let dark = 255 - u16::from(*m);
            *m = (255 - dark * STRENGTH_QUARTERS / 4) as u8;
        }
        Some(mask)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fg_sim::fg_zone::bati::Building;

    fn immeuble() -> Building {
        Building {
            footprint: vec![[10.0, 10.0], [30.0, 10.0], [30.0, 30.0], [10.0, 30.0]],
            height: 20.0,
            ground: 0.0,
            fiche: Default::default(),
        }
    }

    fn casters() -> Casters {
        let b = vec![immeuble()];
        let cells = fg_sim::fg_zone::bati::grid(&b, CELL);
        Casters::new(Arc::new(b), cells, Arc::new(Vec::new()), HashMap::new()).unwrap()
    }

    #[test]
    fn sans_rien_pas_de_casters() {
        assert!(
            Casters::new(
                Arc::new(vec![]),
                HashMap::new(),
                Arc::new(vec![]),
                HashMap::new()
            )
            .is_none()
        );
    }

    #[test]
    fn un_batiment_projette_une_ombre_adoucie_du_cote_oppose_au_soleil() {
        let c = casters();
        // Soleil au sud, à 45° (repère de rendu : x est, y haut, z sud) : l'ombre tombe au nord de l'immeuble.
        let s = (0.5f32).sqrt();
        let n = 128;
        let m = c.mask(0.0, 0.0, 127.0, n, [0.0, s, s]).unwrap();
        // Texel (r, c) ↔ x = c, y = 127 − r (carré de 127 m en 128 texels).
        let at = |x: usize, y: usize| m[(127 - y) * n + x];
        assert!(at(20, 20) < 255, "sous le toit");
        assert!(
            at(20, 40) < 255,
            "ombre au nord de l'immeuble : {}",
            at(20, 40)
        );
        assert_eq!(at(20, 90), 255, "loin de l'ombre");
        assert_eq!(at(20, 2), 255, "au sud, au soleil");
        // Ombre adoucie : jamais plus sombre que 255 − 135 × 3/4 ≈ 154.
        assert!(m.iter().all(|&v| v >= 150), "{:?}", m.iter().min());
    }

    #[test]
    fn soleil_trop_bas_ou_sous_l_horizon_pas_d_ombre() {
        let c = casters();
        assert!(c.mask(0.0, 0.0, 100.0, 16, [1.0, 0.0, 0.0]).is_none());
        assert!(c.mask(0.0, 0.0, 100.0, 16, [0.0, -1.0, 0.0]).is_none());
    }

    #[test]
    fn un_carre_loin_de_tout_n_a_pas_de_masque() {
        let c = casters();
        let s = (0.5f32).sqrt();
        assert!(c.mask(50_000.0, 50_000.0, 100.0, 16, [0.0, s, s]).is_none());
    }
}
