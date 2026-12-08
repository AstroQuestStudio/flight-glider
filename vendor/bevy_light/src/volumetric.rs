use bevy_asset::Handle;
use bevy_camera::visibility::Visibility;
use bevy_color::Color;
use bevy_ecs::prelude::*;
use bevy_image::Image;
use bevy_math::{UVec3, Vec3};
use bevy_reflect::prelude::*;
use bevy_transform::components::Transform;

/// Add this component to a [`DirectionalLight`](crate::DirectionalLight) with a shadow map
/// (`shadow_maps_enabled: true`) to make volumetric fog interact with it.
///
/// This allows the light to generate light shafts/god rays.
#[derive(Clone, Copy, Component, Default, Debug, Reflect)]
#[reflect(Component, Default, Debug, Clone)]
pub struct VolumetricLight;

/// When placed on a [`bevy_camera::Camera3d`], enables
/// volumetric fog and volumetric lighting, also known as light shafts or god
/// rays.
///
/// Requires using WebGPU on Wasm builds.
#[derive(Clone, Copy, Component, Debug, Reflect)]
#[reflect(Component, Default, Debug, Clone)]
pub struct VolumetricFog {
    /// Color of the ambient light.
    ///
    /// This is separate from Bevy's [`AmbientLight`](crate::AmbientLight) because an
    /// [`EnvironmentMapLight`](crate::EnvironmentMapLight) is
    /// still considered an ambient light for the purposes of volumetric fog. If you're using a
    /// [`EnvironmentMapLight`](crate::EnvironmentMapLight), for best results,
    /// this should be a good approximation of the average color of the environment map.
    ///
    /// Defaults to white.
    pub ambient_color: Color,

    /// The brightness of the ambient light.
    ///
    /// If there's no [`EnvironmentMapLight`](crate::EnvironmentMapLight),
    /// set this to 0.
    ///
    /// Defaults to 0.1.
    pub ambient_intensity: f32,

    /// The maximum distance to offset the ray origin randomly by, in meters.
    ///
    /// This is intended for use with temporal antialiasing. It helps fog look
    /// less blocky by varying the start position of the ray, using interleaved
    /// gradient noise.
    pub jitter: f32,

    /// The number of raymarching steps to perform.
    ///
    /// Higher values produce higher-quality results with less banding, but
    /// reduce performance.
    ///
    /// The default value is 64.
    pub step_count: u32,

    /// Veystralis (M-20) : utilise le moteur à froxels (grille 160x90x64 exponentielle, injection + intégration + composition,
    /// accumulation temporelle) au lieu du raymarch plein écran d'origine. Défaut `false` : comportement Bevy d'origine.
    pub froxel: bool,

    /// Veystralis (M-20) : portée en mètres de la grille de froxels (au-delà, le brouillard est celui de la dernière tranche).
    pub froxel_far: f32,

    /// Veystralis (M-20) : poids de l'historique de l'accumulation temporelle des froxels (0 = aucune, 0,9 par défaut).
    pub froxel_temporal: f32,

    /// Veystralis (M-20b) : gain des lumières ponctuelles et projecteurs dans le brouillard (froxels). 1 par défaut.
    pub froxel_local_gain: f32,

    /// Veystralis (M-20b) : gain des lumières directionnelles (soleil) dans le brouillard (froxels). 1 par défaut.
    pub froxel_dir_gain: f32,

    /// Veystralis (M-20b) : asymétrie de Henyey-Greenstein du lobe avant des lumières locales (0,7 : les cônes ressortent
    /// quand on regarde vers la lampe). Le lobe arrière est isotrope.
    pub froxel_local_g: f32,

    /// Veystralis (M-20b) : poids du lobe avant (0 = isotrope, 1 = tout en avant) de la phase des lumières locales.
    pub froxel_local_mix: f32,

    /// Veystralis (M-20c) : dimensions de la grille de froxels (x, y, tranches). Les tranches sont arrondies au multiple
    /// de 8 supérieur (atlas de 8 tuiles de large). Défaut 160x90x64 ; paliers de qualité côté jeu (`volumetrique.rs`).
    pub froxel_grid: UVec3,

    /// Veystralis (M-20c) : ombres des lumières ponctuelles et projecteurs dans le brouillard (coupées au palier Bas).
    pub froxel_local_shadows: bool,

    /// Veystralis (M-20c) : poussière animée des volumes (bruit 3D ; coupée au palier Bas).
    pub froxel_dust: bool,
}

impl Default for VolumetricFog {
    fn default() -> Self {
        Self {
            step_count: 64,
            // Matches `AmbientLight` defaults.
            ambient_color: Color::WHITE,
            ambient_intensity: 0.1,
            jitter: 0.0,
            froxel: false,
            froxel_far: 120.0,
            froxel_temporal: 0.9,
            froxel_local_gain: 1.0,
            froxel_dir_gain: 1.0,
            froxel_local_g: 0.7,
            froxel_local_mix: 0.5,
            froxel_grid: UVec3::new(160, 90, 64),
            froxel_local_shadows: true,
            froxel_dust: true,
        }
    }
}

/// A unit cube of fog at the origin. Can be positioned and scaled with a [`Transform`].
/// Only visible by cameras with a [`VolumetricFog`] component when lit by a directional light with [`VolumetricLight`].
#[derive(Clone, Component, Debug, Reflect)]
#[reflect(Component, Default, Debug, Clone)]
#[require(Transform, Visibility)]
pub struct FogVolume {
    /// The color of the fog.
    ///
    /// Note that the fog must be lit by a [`VolumetricLight`] or ambient light
    /// in order for this color to appear.
    ///
    /// Defaults to white.
    pub fog_color: Color,

    /// The density of fog, which measures how dark the fog is.
    ///
    /// The default value is 0.1.
    pub density_factor: f32,

    /// Optional 3D voxel density texture for the fog.
    pub density_texture: Option<Handle<Image>>,

    /// Configurable offset of the density texture in UVW coordinates.
    ///
    /// This can be used to scroll a repeating density texture in a direction over time
    /// to create effects like fog moving in the wind. Make sure to configure the texture
    /// to use `ImageAddressMode::Repeat` if this is your intention.
    ///
    /// Has no effect when no density texture is present.
    ///
    /// The default value is (0, 0, 0).
    pub density_texture_offset: Vec3,

    /// The absorption coefficient, which measures what fraction of light is
    /// absorbed by the fog at each step.
    ///
    /// Increasing this value makes the fog darker.
    ///
    /// The default value is 0.3.
    pub absorption: f32,

    /// The scattering coefficient, which measures the fraction of light that's
    /// scattered toward, and away from, the viewer.
    ///
    /// The default value is 0.3.
    pub scattering: f32,

    /// Measures the fraction of light that's scattered *toward* the camera, as
    /// opposed to *away* from the camera.
    ///
    /// Increasing this value makes light shafts become more prominent when the
    /// camera is facing toward their source and less prominent when the camera
    /// is facing away. Essentially, a high value here means the light shafts
    /// will fade into view as the camera focuses on them and fade away when the
    /// camera is pointing away.
    ///
    /// The default value is 0.8.
    pub scattering_asymmetry: f32,

    /// Applies a nonphysical color to the light.
    ///
    /// This can be useful for artistic purposes but is nonphysical.
    ///
    /// The default value is white.
    pub light_tint: Color,

    /// Scales the light by a fixed fraction.
    ///
    /// This can be useful for artistic purposes but is nonphysical.
    ///
    /// The default value is 1.0, which results in no adjustment.
    pub light_intensity: f32,

    /// Veystralis (M-20, froxels seulement) : décroissance exponentielle de la densité avec la hauteur, en 1/m, à partir
    /// du « sol » du volume (densité multipliée par `exp(-falloff * max(hauteur, 0))`). 0 = densité uniforme.
    pub height_falloff: f32,

    /// Veystralis (M-20b, froxels) : direction « haut » du volume dans le monde (norme quelconque, normalisée à l'usage).
    /// +Y par défaut ; sur une planète : le haut radial (origine flottante : à mettre à jour avec la caméra).
    pub up: Vec3,

    /// Veystralis (M-20b, froxels) : hauteur du « sol » du volume (où la décroissance en hauteur vaut 1), en mètres le long
    /// de `up` à partir du centre du volume. `None` : le bas du volume, soit `-0,5 * échelle.y`.
    pub ground_offset: Option<f32>,

    /// Veystralis (M-20b, froxels) : amplitude de la poussière (bruit 3D, 0 = aucune, 1 = densité qui varie de 0 à 2x).
    pub dust: f32,

    /// Veystralis (M-20b, froxels) : fréquence de la poussière, en 1/m (0,3 = nuages de 3 m).
    pub dust_scale: f32,

    /// Veystralis (M-20b, froxels) : vitesse de dérive de la poussière, en m/s.
    pub dust_speed: f32,
}

impl Default for FogVolume {
    fn default() -> Self {
        Self {
            absorption: 0.3,
            scattering: 0.3,
            density_factor: 0.1,
            density_texture: None,
            density_texture_offset: Vec3::ZERO,
            scattering_asymmetry: 0.5,
            fog_color: Color::WHITE,
            light_tint: Color::WHITE,
            light_intensity: 1.0,
            height_falloff: 0.0,
            up: Vec3::Y,
            ground_offset: None,
            dust: 0.0,
            dust_scale: 0.3,
            dust_speed: 0.05,
        }
    }
}
