//! Détail fin du sol : matériau étendu qui ajoute, par shader (`ground_detail.wesl`), des détails plus fins que la photo
//! aérienne (herbe, sillons, mottes, gravillons), sans aucune texture en plus. La photo reste la source de couleur et de
//! classe de sol ; le détail est multiplicatif, s'efface avec la distance et s'éteint octave par octave quand il serait
//! plus fin qu'un pixel. `--sans-micro` le coupe. C'est aussi le point d'entrée des futurs packs de textures PBR.

use bevy::{
    asset::embedded_asset,
    pbr::{ExtendedMaterial, MaterialExtension, MaterialPlugin},
    prelude::*,
    reflect::TypePath,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};
use fg_sim::fg_base::DVec3;

use crate::RenderOrigin;

/// Force par défaut du détail (1 = amplitude nominale du shader) et distances (m) où il s'efface.
pub const DEFAULT_STRENGTH: f32 = 2.0;
pub const FADE_START_M: f32 = 120.0;
pub const FADE_END_M: f32 = 600.0;

/// Période (m) à laquelle l'origine de rendu est ramenée pour le bruit : assez grande pour ne rien répéter de visible,
/// assez petite pour que les nombres flottants du shader restent précis.
const ORIGIN_PERIOD: f64 = 8192.0;

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct GroundDetail {
    /// x : force (0 = coupé), y : début du fondu (m), z : fin du fondu (m), w : réservé.
    #[uniform(100)]
    pub tune: Vec4,
    /// xy : origine de rendu en repère local (m, est puis nord) modulo [`ORIGIN_PERIOD`], zw : réservé.
    #[uniform(100)]
    pub origin: Vec4,
}

impl Default for GroundDetail {
    fn default() -> Self {
        Self::new(DEFAULT_STRENGTH, DVec3::ZERO)
    }
}

impl GroundDetail {
    pub fn new(strength: f32, origin: DVec3) -> Self {
        Self {
            tune: Vec4::new(strength, FADE_START_M, FADE_END_M, 0.0),
            origin: origin_vec(origin),
        }
    }
}

impl MaterialExtension for GroundDetail {
    fn fragment_shader() -> ShaderRef {
        "embedded://fg_rendu/ground_detail.wesl".into()
    }
}

/// Matériau du sol : `StandardMaterial` (photo, éclairage cuit) plus le détail fin.
pub type GroundMaterial = ExtendedMaterial<StandardMaterial, GroundDetail>;

/// Origine de rendu ramenée modulo la période du bruit (le bruit est calculé en repère local : il ne saute pas quand
/// l'origine flottante du rendu est recentrée).
pub fn origin_vec(origin: DVec3) -> Vec4 {
    Vec4::new(
        origin.x.rem_euclid(ORIGIN_PERIOD) as f32,
        origin.y.rem_euclid(ORIGIN_PERIOD) as f32,
        0.0,
        0.0,
    )
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "ground_detail.wesl");
    app.add_plugins(MaterialPlugin::<GroundMaterial>::default());
}

/// Met à jour l'origine de tous les matériaux du sol quand le rendu est recentré (rare : tous les 6 km).
pub fn update_origin(origin: Res<RenderOrigin>, mut materials: ResMut<Assets<GroundMaterial>>) {
    if !origin.is_changed() {
        return;
    }
    let v = origin_vec(origin.0);
    let ids: Vec<_> = materials.ids().collect();
    for id in ids {
        if let Some(mut m) = materials.get_mut(id) {
            m.extension.origin = v;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn l_origine_est_ramenee_dans_la_periode_meme_negative() {
        for (x, y) in [(0.0, 0.0), (-100.0, 20_000.0), (123_456.0, -98_765.0)] {
            let v = origin_vec(DVec3::new(x, y, 0.0));
            assert!(
                (0.0..8192.0).contains(&v.x) && (0.0..8192.0).contains(&v.y),
                "{v:?}"
            );
        }
        // Deux origines distantes d'une période donnent le même bruit : pas de saut au recentrage entre elles.
        let a = origin_vec(DVec3::new(10.0, 20.0, 0.0));
        let b = origin_vec(DVec3::new(10.0 + 8192.0, 20.0 - 8192.0, 0.0));
        assert!((a - b).length() < 1e-3);
    }

    #[test]
    fn les_reglages_par_defaut_sont_coherents() {
        let d = GroundDetail::default();
        assert!(d.tune.x > 0.0 && d.tune.y < d.tune.z);
        assert_eq!(GroundDetail::new(0.0, DVec3::ZERO).tune.x, 0.0);
    }
}
