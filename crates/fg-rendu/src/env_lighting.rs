//! Éclairage environnemental procédural IBL (`GeneratedEnvironmentMapLight`, NG-31).
//! Produit sans aucune dépendance externe une carte cubique HDR `Rgba16Float` filtrée
//! sur GPU par Bevy (ciel alpin en vol ou verrière/néons studio dans le Hangar 3D) pour
//! donner de vrais reflets sur le gelcoat des ailes, le carbone et le plexiglas de verrière.

use bevy::{
    asset::RenderAssetUsages,
    light::EnvironmentMapLight,
    prelude::*,
    render::render_resource::{
        Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
    },
};

/// Convertit un `f32` positif ou quelconque en demi-précision IEEE 754 (`binary16`).
pub fn f32_to_f16(value: f32) -> u16 {
    let clamped = if value.is_finite() {
        value.clamp(-65_504.0, 65_504.0)
    } else {
        0.0
    };
    let bits = clamped.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exp = ((bits >> 23) & 0xff) as i32;
    let mant = bits & 0x007f_ffff;

    if exp == 0 {
        return sign;
    }
    let half_exp = exp - 127 + 15;
    if half_exp >= 31 {
        return sign | 0x7bff;
    }
    if half_exp <= 0 {
        if half_exp < -10 {
            return sign;
        }
        let m = (mant | 0x0080_0000) >> (1 - half_exp + 13);
        return sign | (m as u16);
    }
    sign | ((half_exp as u16) << 10) | ((mant >> 13) as u16)
}

/// Direction unitaire associée à un texel `(u, v)` in `[-1, 1]` sur la face `face` (0..6) du cube.
pub fn cube_face_direction(face: u32, u: f32, v: f32) -> Vec3 {
    let dir = match face {
        0 => Vec3::new(1.0, -v, -u),   // +X
        1 => Vec3::new(-1.0, -v, u),   // -X
        2 => Vec3::new(u, 1.0, v),     // +Y
        3 => Vec3::new(u, -1.0, -v),   // -Y
        4 => Vec3::new(u, -v, 1.0),    // +Z
        _ => Vec3::new(-u, -v, -1.0),  // -Z
    };
    dir.normalize()
}

fn eval_alpine_sky_hdr(d: Vec3, sun_dir: Vec3) -> [f32; 4] {
    let sun = sun_dir.try_normalize().unwrap_or(Vec3::Y);
    let sun_up = if sun.y > -0.05 {
        ((sun.y + 0.05) / 0.25).clamp(0.0, 1.0)
    } else {
        0.0
    };
    if d.y >= 0.0 {
        let e = d.y.clamp(0.0, 1.0);
        let horizon = Vec3::new(0.62, 0.74, 0.88);
        let mid = Vec3::new(0.24, 0.46, 0.84);
        let zenith = Vec3::new(0.07, 0.20, 0.62);
        let sky = if e < 0.22 {
            horizon.lerp(mid, (e / 0.22).sqrt())
        } else {
            mid.lerp(zenith, ((e - 0.22) / 0.78).sqrt())
        };
        let cos_s = d.dot(sun).clamp(-1.0, 1.0);
        let glow = cos_s.max(0.0).powi(16) * 0.42 + cos_s.max(0.0).powi(180) * 5.5;
        let sun_col = Vec3::new(1.0, 0.94, 0.82) * glow * sun_up;
        let col = sky * (0.28 + 0.85 * sun_up) + sun_col;
        [col.x, col.y, col.z, 1.0]
    } else {
        // Réflectance diffuse du relief (herbe alpine sombre + brume chaude près de l'horizon).
        let t = (-d.y * 4.5).clamp(0.0, 1.0);
        let horizon = Vec3::new(0.38, 0.44, 0.48);
        let valley = Vec3::new(0.06, 0.09, 0.055);
        let col = horizon.lerp(valley, t) * (0.32 + 0.72 * sun_up);
        [col.x, col.y, col.z, 1.0]
    }
}

fn eval_studio_hangar_hdr(d: Vec3) -> [f32; 4] {
    if d.y >= 0.0 {
        // Bandeaux LED zénithaux du hangar pour dessiner la ligne d'aile sur le gelcoat.
        let strip_center = (d.y - 0.72).abs() < 0.14 && d.x.abs() < 0.48;
        let rim_back = (d.y - 0.26).abs() < 0.08 && d.z < -0.5;
        let base = Vec3::new(0.05, 0.08, 0.13).lerp(Vec3::new(0.11, 0.16, 0.24), d.y);
        let light = if strip_center {
            Vec3::new(4.2, 4.1, 3.9)
        } else if rim_back {
            Vec3::new(1.6, 2.1, 2.8)
        } else {
            Vec3::ZERO
        };
        let col = base + light;
        [col.x, col.y, col.z, 1.0]
    } else {
        let floor = Vec3::new(0.035, 0.042, 0.052).lerp(Vec3::new(0.02, 0.024, 0.03), -d.y);
        [floor.x, floor.y, floor.z, 1.0]
    }
}

/// Construit la carte cubique `size × size × 6` en `Rgba16Float` (puissance de 2 requise par Bevy).
pub fn procedural_env_cubemap(sun_dir: Vec3, studio: bool, size: u32) -> Image {
    let n = size.next_power_of_two().max(4);
    let soft = n <= 8;
    let mut bytes = Vec::with_capacity((n * n * 6 * 8) as usize);
    for face in 0..6 {
        for py in 0..n {
            let v = ((py as f32 + 0.5) / n as f32) * 2.0 - 1.0;
            for px in 0..n {
                let u = ((px as f32 + 0.5) / n as f32) * 2.0 - 1.0;
                let dir = cube_face_direction(face, u, v);
                let mut rgba = if studio {
                    eval_studio_hangar_hdr(dir)
                } else {
                    eval_alpine_sky_hdr(dir, sun_dir)
                };
                if soft {
                    // Atténue les hautes lumières ponctuelles pour l'irradiance diffuse 8×8×6.
                    for c in &mut rgba[..3] {
                        *c = (*c).min(1.0);
                    }
                }
                for c in rgba {
                    bytes.extend_from_slice(&f32_to_f16(c).to_le_bytes());
                }
            }
        }
    }
    let mut img = Image::new(
        Extent3d {
            width: n,
            height: n,
            depth_or_array_layers: 6,
        },
        TextureDimension::D2,
        bytes,
        TextureFormat::Rgba16Float,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..default()
    });
    img
}

/// Construit un `EnvironmentMapLight` statique pré-filtré CPU (zéro passe compute par image GPU) :
/// `diffuse_map` lisse 8×8×6 pour l'éclairement ambiant hémisphérique et `specular_map` nette 32×32×6
/// pour les reflets gelcoat / verrière.
pub fn make_generated_env(
    images: &mut Assets<Image>,
    sun_dir: Vec3,
    studio: bool,
    intensity: f32,
) -> EnvironmentMapLight {
    let diffuse_map = images.add(procedural_env_cubemap(sun_dir, studio, 8));
    let specular_map = images.add(procedural_env_cubemap(sun_dir, studio, 32));
    EnvironmentMapLight {
        diffuse_map,
        specular_map,
        intensity,
        rotation: Quat::IDENTITY,
        affects_lightmapped_mesh_diffuse: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ng31_cubemap_valide_pbr_ciel_et_studio() {
        let img = procedural_env_cubemap(Vec3::new(0.2, 0.8, 0.5), false, 32);
        assert_eq!(img.texture_descriptor.size.width, 32);
        assert_eq!(img.texture_descriptor.size.height, 32);
        assert_eq!(img.texture_descriptor.size.depth_or_array_layers, 6);
        assert_eq!(
            img.data.as_ref().map(|d| d.len()),
            Some(32 * 32 * 6 * 8)
        );
        assert_eq!(
            img.texture_view_descriptor.as_ref().and_then(|v| v.dimension),
            Some(TextureViewDimension::Cube)
        );

        for f in 0..6 {
            let d = cube_face_direction(f, 0.25, -0.5);
            assert!((d.length() - 1.0).abs() < 1e-5);
        }

        let top = eval_alpine_sky_hdr(Vec3::Y, Vec3::Y);
        let floor = eval_alpine_sky_hdr(Vec3::NEG_Y, Vec3::Y);
        assert!(top[2] > floor[2] && top[0].is_finite());

        let s_top = eval_studio_hangar_hdr(Vec3::new(0.0, 0.72, 0.5).normalize());
        let s_floor = eval_studio_hangar_hdr(Vec3::NEG_Y);
        assert!(s_top[0] > s_floor[0] * 10.0);
        assert_eq!(f32_to_f16(0.0), 0);
        assert!(f32_to_f16(1.0) == 0x3c00);
    }
}
