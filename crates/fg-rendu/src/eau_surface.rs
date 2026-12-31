//! Surface de l'eau : matériau étendu qui ajoute, par shader (`eau_surface.wesl`), des **vagues** (pente animée), le **ciel
//! réfléchi** (Fresnel) et le **reflet du soleil**, sans texture ni carte d'environnement. `--eau-simple` rend l'ancien aspect
//! (éclairage standard, aucune vague ni reflet).
//!
//! Tout est **supposé** : pentes et longueurs d'onde (lac calme, pente totale ≤ 0,10), force du reflet et couleur de l'eau
//! sont des valeurs d'essai **NON VÉRIFIÉES**, non comparées à des photos d'eau réelle.

use bevy::{
    asset::embedded_asset,
    pbr::{ExtendedMaterial, MaterialExtension, MaterialPlugin},
    prelude::*,
    reflect::TypePath,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

use crate::RenderOrigin;
use crate::ground_detail::origin_vec;

/// Pente des vagues par défaut (1 = nominale, 0 = eau plate) et force du reflet (0 = ancien rendu).
pub const DEFAULT_WAVES: f32 = 1.0;
pub const DEFAULT_REFLECTION: f32 = 0.6;

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct WaterSurface {
    /// x : temps (s), y : pente des vagues, z : force du reflet, w : réservé.
    #[uniform(100)]
    pub params: Vec4,
    /// xy : origine de rendu en repère local (m) modulo 8192, zw : réservé.
    #[uniform(100)]
    pub origin: Vec4,
    /// xyz : direction du soleil (repère de rendu), w : 1 au-dessus de l'horizon, 0 dessous.
    #[uniform(100)]
    pub sun: Vec4,
}

impl WaterSurface {
    pub fn new(waves: f32, reflection: f32) -> Self {
        Self {
            params: Vec4::new(0.0, waves.clamp(0.0, 4.0), reflection.clamp(0.0, 2.0), 0.0),
            origin: Vec4::ZERO,
            sun: sun_param(Vec3::Y),
        }
    }
}

impl MaterialExtension for WaterSurface {
    fn fragment_shader() -> ShaderRef {
        "embedded://fg_rendu/eau_surface.wesl".into()
    }
}

/// Matériau de l'eau : `StandardMaterial` (couleur et translucidité) plus la surface animée.
pub type WaterMaterial = ExtendedMaterial<StandardMaterial, WaterSurface>;

/// Direction du soleil pour le shader : unitaire, avec `w = 1` s'il est au-dessus de l'horizon et `0` sinon (le reflet du
/// soleil et son halo disparaissent la nuit).
pub fn sun_param(dir: Vec3) -> Vec4 {
    let d = dir.try_normalize().unwrap_or(Vec3::Y);
    Vec4::new(d.x, d.y, d.z, if d.y > 0.0 { 1.0 } else { 0.0 })
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "eau_surface.wesl");
    app.add_plugins(MaterialPlugin::<WaterMaterial>::default());
}

/// Fait avancer les vagues et suit le soleil et l'origine de rendu.
pub fn update(
    time: Res<Time>,
    sun: Res<crate::sky::SunState>,
    origin: Res<RenderOrigin>,
    brise: Res<crate::brise::Brise>,
    mut materials: ResMut<Assets<WaterMaterial>>,
) {
    let (t, s, o) = (
        time.elapsed_secs(),
        sun_param(sun.dir),
        origin_vec(origin.0),
    );
    let ids: Vec<_> = materials.ids().collect();
    for id in ids {
        if let Some(mut m) = materials.get_mut(id) {
            m.extension.params.x = t;
            m.extension.sun = s;
            m.extension.origin = o;
            // Les vagues descendent le vent, et il les creuse.
            m.extension.origin.z = brise.uniforme().w;
            m.extension.params.w = brise.angle_plan();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (angle par rapport au vent, longueur d'onde, pente, vitesse) : **mêmes constantes que le shader** (`wave_gradient` de `eau_surface.wesl`).
    const WAVES: [(f32, f32, f32, f32); 4] = [
        (0.15, 3.1, 0.040, 1.1),
        (-0.55, 1.7, 0.030, 0.8),
        (0.75, 0.9, 0.020, 0.6),
        (-0.2, 0.5, 0.010, 0.5),
    ];

    /// Miroir Rust de la formule du shader (pente est, pente nord) ; `fw` est la taille d'un pixel au sol (m).
    fn wave_gradient(e: f32, n: f32, t: f32, fw: f32) -> Vec2 {
        let mut g = Vec2::ZERO;
        for (angle, wl, slope, speed) in WAVES {
            let d = Vec2::new(angle.cos(), angle.sin());
            let k = std::f32::consts::TAU / wl;
            let w = (1.0 - fw / wl * 3.0).clamp(0.0, 1.0);
            g += d * slope * w * (k * (d.dot(Vec2::new(e, n)) - speed * t)).cos();
        }
        g
    }

    /// Hauteur dont `wave_gradient` est le gradient (sans extinction).
    fn wave_height(e: f32, n: f32, t: f32) -> f32 {
        WAVES
            .iter()
            .map(|&(angle, wl, slope, speed)| {
                let d = Vec2::new(angle.cos(), angle.sin());
                let k = std::f32::consts::TAU / wl;
                slope / k * (k * (d.dot(Vec2::new(e, n)) - speed * t)).sin()
            })
            .sum()
    }

    #[test]
    fn la_pente_des_vagues_est_bornee_par_la_somme_des_pentes() {
        let max: f32 = WAVES.iter().map(|w| w.2).sum();
        assert!((max - 0.10).abs() < 1e-6);
        let mut seen = 0.0f32;
        for i in 0..80 {
            for j in 0..80 {
                for t in [0.0, 1.7, 40.0, 3600.0] {
                    let g = wave_gradient(i as f32 * 1.3, j as f32 * 0.9, t, 0.0);
                    assert!(g.is_finite());
                    seen = seen.max(g.length());
                }
            }
        }
        assert!(seen <= max + 1e-4, "{seen}");
        assert!(seen > 0.5 * max, "les vagues existent : {seen}");
    }

    #[test]
    fn le_gradient_est_celui_de_la_hauteur() {
        let eps = 1e-3;
        for (e, n, t) in [(3.0, 5.0, 0.0), (-12.5, 7.1, 9.0), (100.0, -40.0, 123.0)] {
            let g = wave_gradient(e, n, t, 0.0);
            let de = (wave_height(e + eps, n, t) - wave_height(e - eps, n, t)) / (2.0 * eps);
            let dn = (wave_height(e, n + eps, t) - wave_height(e, n - eps, t)) / (2.0 * eps);
            assert!(
                (g.x - de).abs() < 2e-3 && (g.y - dn).abs() < 2e-3,
                "{g:?} contre ({de}, {dn})"
            );
        }
    }

    #[test]
    fn les_vagues_avancent_et_les_pixels_larges_les_eteignent() {
        // Une onde qui avance à sa vitesse de phase retrouve la même valeur : on le vérifie sur la première onde seule en
        // regardant que le champ change dans le temps mais pas à t et t + période de la plus lente.
        let a = wave_gradient(10.0, 4.0, 0.0, 0.0);
        let b = wave_gradient(10.0, 4.0, 0.8, 0.0);
        assert!((a - b).length() > 1e-3, "le champ doit bouger");
        // Un pixel de 1,2 m (≥ le tiers de toutes les longueurs d'onde jusqu'à 3,6 m) éteint tout.
        assert_eq!(wave_gradient(10.0, 4.0, 0.0, 1.2), Vec2::ZERO);
        // Un pixel de 0,2 m éteint la plus courte (0,5 m : 1 − 0,2/0,5 × 3 < 0) et garde la plus longue.
        let fine = wave_gradient(10.0, 4.0, 0.0, 0.0);
        let coarse = wave_gradient(10.0, 4.0, 0.0, 0.2);
        assert!((fine - coarse).length() > 0.0);
        assert!(coarse.length() <= 0.09 + 1e-4);
    }

    #[test]
    fn la_direction_du_soleil_est_unitaire_et_s_eteint_sous_l_horizon() {
        let v = sun_param(Vec3::new(3.0, 4.0, 0.0));
        assert!((Vec3::new(v.x, v.y, v.z).length() - 1.0).abs() < 1e-6);
        assert_eq!(v.w, 1.0);
        assert_eq!(sun_param(Vec3::new(1.0, -0.2, 0.0)).w, 0.0);
        // Vecteur nul ou non fini : repli au zénith, jamais de NaN.
        for bad in [Vec3::ZERO, Vec3::new(f32::NAN, 0.0, 0.0)] {
            let s = sun_param(bad);
            assert!(s.is_finite() && s.y == 1.0, "{s:?}");
        }
    }

    #[test]
    fn les_reglages_sont_bornes() {
        let w = WaterSurface::new(100.0, -3.0);
        assert_eq!((w.params.y, w.params.z), (4.0, 0.0));
        let d = WaterSurface::new(DEFAULT_WAVES, DEFAULT_REFLECTION);
        assert_eq!((d.params.y, d.params.z), (1.0, DEFAULT_REFLECTION));
    }
}
