//! Matériau UI verre dépoli GPU (`UiMaterial`) et utilitaires visuels de l'interface (NG-32).

use bevy::{
    asset::embedded_asset,
    prelude::*,
    reflect::TypePath,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
    ui_render::{
        UiMaterialPlugin,
        ui_material::{MaterialNode, UiMaterial},
    },
};

use crate::menu_data::GliderKind;

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct GlassPanelMaterial {
    #[uniform(0)]
    pub tint: LinearRgba,
    #[uniform(0)]
    pub rim: LinearRgba,
    #[uniform(0)]
    pub state: Vec4,
}

impl Default for GlassPanelMaterial {
    fn default() -> Self {
        Self::panel(false)
    }
}

impl GlassPanelMaterial {
    pub fn panel(accent: bool) -> Self {
        if accent {
            Self {
                tint: LinearRgba::new(0.88, 0.44, 0.06, 0.88),
                rim: LinearRgba::new(1.0, 0.80, 0.42, 1.0),
                state: Vec4::new(0.0, 0.0, 1.0, 0.5),
            }
        } else {
            Self {
                tint: LinearRgba::new(0.025, 0.048, 0.095, 0.72),
                rim: LinearRgba::new(0.42, 0.78, 0.98, 1.0),
                state: Vec4::new(0.0, 0.0, 0.0, 0.0),
            }
        }
    }

    pub fn card() -> Self {
        Self {
            tint: LinearRgba::new(0.018, 0.036, 0.072, 0.78),
            rim: LinearRgba::new(0.48, 0.82, 1.0, 0.9),
            state: Vec4::new(0.25, 0.0, 0.0, 0.0),
        }
    }
}

impl UiMaterial for GlassPanelMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://fg_rendu/ui_glass.wesl".into()
    }
}

pub fn shadow_depth(accent: bool) -> BoxShadow {
    BoxShadow(vec![ShadowStyle {
        color: if accent {
            Color::srgba(1.0, 0.55, 0.12, 0.28)
        } else {
            Color::srgba(0.0, 0.02, 0.06, 0.48)
        },
        x_offset: px(0.0),
        y_offset: px(if accent { 6.0 } else { 8.0 }),
        spread_radius: px(if accent { 2.0 } else { 0.0 }),
        blur_radius: px(if accent { 18.0 } else { 20.0 }),
    }])
}

pub fn glass_node(
    mats: &mut Assets<GlassPanelMaterial>,
    mat: GlassPanelMaterial,
) -> (MaterialNode<GlassPanelMaterial>, Handle<GlassPanelMaterial>) {
    let h = mats.add(mat);
    (MaterialNode(h.clone()), h)
}

/// Points d'aperçu de la polaire pour les cartes appareils du Hangar (vitesse km/h, taux de chute m/s, finesse).
#[derive(Clone, Copy, Debug)]
pub struct PolarPoint {
    pub speed_kmh: f32,
    #[allow(dead_code)] // taux de chute conservé pour la polaire affichée
    pub sink_ms: f32,
    pub glide_ratio: f32,
}

pub fn polar_preview(kind: GliderKind) -> ([PolarPoint; 6], f32, f32) {
    let (best_ld, best_v, vmin_sink, k_high) = match kind {
        GliderKind::Ask21 => (34.0, 90.0, 0.65, 1.0),
        GliderKind::Dg101g => (39.0, 100.0, 0.62, 0.88),
        GliderKind::Asw20 => (42.5, 105.0, 0.59, 0.78),
        GliderKind::Ash31Mi => (56.0, 112.0, 0.47, 0.55),
    };
    let speeds = [75.0f32, 90.0, 105.0, 120.0, 140.0, 165.0];
    let mut pts = [PolarPoint {
        speed_kmh: 0.0,
        sink_ms: 0.0,
        glide_ratio: 0.0,
    }; 6];
    for (slot, &v_kmh) in speeds.iter().enumerate() {
        let dv = (v_kmh - best_v) / 60.0;
        let sink = (vmin_sink + k_high * dv * dv * 0.95).max(vmin_sink);
        let ld = (v_kmh / 3.6) / sink;
        pts[slot] = PolarPoint {
            speed_kmh: v_kmh,
            sink_ms: sink,
            glide_ratio: ld.min(best_ld),
        };
    }
    (pts, best_ld, vmin_sink)
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "ui_glass.wesl");
    app.add_plugins(UiMaterialPlugin::<GlassPanelMaterial>::default());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ng32_polaire_apercu_respecte_ask21_et_materiaux_verre() {
        let (pts, ld, vmin) = polar_preview(GliderKind::Ask21);
        assert!((ld - 34.0).abs() < 0.1);
        assert!((vmin - 0.65).abs() < 0.05);
        assert!(pts[5].sink_ms > pts[1].sink_ms);
        let p = GlassPanelMaterial::panel(true);
        assert!(p.state.z > 0.5);
    }
}
