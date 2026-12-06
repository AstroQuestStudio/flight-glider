//! Éléments 3D de l'aérodrome de Lyon-Corbas (LFHJ) : manche à air animée par le vent réel de l'atmosphère,
//! balises latérales de piste 18/36 et aire d'attente texturée.
//!
//! Chaque objet est placé en coordonnées locales Lambert-93 par rapport à `RenderOrigin` et suit l'altitude réelle
//! du terrain (`TerrainSeed::ground`).

use bevy::{
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use fg_sim::fg_base::DVec3;

use crate::{Clock, RenderOrigin, TerrainSeed, to_render};

#[derive(Component)]
pub struct WindsockPivot {
    pub local_pos: DVec3,
}

#[derive(Component)]
pub struct AirfieldProp {
    pub local_pos: DVec3,
}

fn load_gen_texture(
    images: &mut Assets<Image>,
    path: &str,
    fallback_rgba: [u8; 4],
) -> Handle<Image> {
    if let Ok(bytes) = std::fs::read(path)
        && let Ok(dyn_img) = image::load_from_memory(&bytes)
    {
        let rgba = dyn_img.to_rgba8();
        let (w, h) = rgba.dimensions();
        let mut im = Image::new(
            Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            rgba.into_raw(),
            TextureFormat::Rgba8UnormSrgb,
            bevy::asset::RenderAssetUsages::RENDER_WORLD,
        );
        im.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::Repeat,
            address_mode_v: ImageAddressMode::Repeat,
            ..ImageSamplerDescriptor::linear()
        });
        return images.add(im);
    }
    images.add(Image::new(
        Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        fallback_rgba.to_vec(),
        TextureFormat::Rgba8UnormSrgb,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    ))
}

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    ts: Res<TerrainSeed>,
) {
    // 1. Manche à air près du seuil 36 (côté ouest de la piste, visible dès le roulage).
    let sock_tex = load_gen_texture(
        &mut images,
        "assets/textures/gen/manche_a_air.jpg",
        [240, 100, 20, 255],
    );
    let sock_mat = materials.add(StandardMaterial {
        base_color_texture: Some(sock_tex),
        perceptual_roughness: 0.75,
        cull_mode: None,
        double_sided: true,
        ..default()
    });
    let mast_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.90, 0.90, 0.92),
        perceptual_roughness: 0.4,
        metallic: 0.3,
        ..default()
    });

    let (sx, sy) = (-26.0, 45.0);
    let sz = ts.ground.height(sx, sy);
    let mast_mesh = meshes.add(Cylinder::new(0.08, 6.5));
    commands.spawn((
        Mesh3d(mast_mesh),
        MeshMaterial3d(mast_mat),
        Transform::default(),
        AirfieldProp {
            local_pos: DVec3::new(sx, sy, sz + 3.25),
        },
    ));

    // Cône ouvert de la manche à air (le sommet pivote selon le vent).
    let sock_mesh = meshes.add(Cone::new(0.42, 2.6));
    commands.spawn((
        Mesh3d(sock_mesh),
        MeshMaterial3d(sock_mat),
        Transform::default(),
        WindsockPivot {
            local_pos: DVec3::new(sx, sy, sz + 6.3),
        },
    ));

    // 2. Aire d'accès / marquage asphalte au seuil de piste (texture générée piste_asphalte_marquage.jpg).
    let runway_tex = load_gen_texture(
        &mut images,
        "assets/textures/gen/piste_asphalte_marquage.jpg",
        [60, 60, 62, 255],
    );
    let runway_mat = materials.add(StandardMaterial {
        base_color_texture: Some(runway_tex),
        perceptual_roughness: 0.85,
        ..default()
    });
    let apron_mesh = meshes.add(Cuboid::new(14.0, 0.08, 42.0));
    let ap_z = ts.ground.height(-36.0, 20.0);
    commands.spawn((
        Mesh3d(apron_mesh),
        MeshMaterial3d(runway_mat),
        Transform::default(),
        AirfieldProp {
            local_pos: DVec3::new(-36.0, 20.0, ap_z + 0.03),
        },
    ));

    // 3. Balises latérales de piste (cônes blancs et orange tous les 120 m le long de la piste 18/36).
    let cone_mesh = meshes.add(Cone::new(0.35, 0.55));
    let white_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.95, 0.95, 0.96),
        perceptual_roughness: 0.6,
        ..default()
    });
    let orange_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.96, 0.42, 0.06),
        perceptual_roughness: 0.6,
        ..default()
    });

    for step in -1..=7 {
        let y = (step as f64) * 120.0;
        for &x in &[-19.0_f64, 19.0_f64] {
            let z = ts.ground.height(x, y);
            let mat = if step <= 0 || step >= 7 {
                orange_mat.clone()
            } else {
                white_mat.clone()
            };
            commands.spawn((
                Mesh3d(cone_mesh.clone()),
                MeshMaterial3d(mat),
                Transform::default(),
                AirfieldProp {
                    local_pos: DVec3::new(x, y, z + 0.25),
                },
            ));
        }
    }
}

/// Calcule l'orientation de la manche à air (lacet vers où souffle le vent, inclinaison selon la vitesse du vent).
pub fn windsock_rotation(wind_east: f32, wind_north: f32, time_s: f32) -> Quat {
    let speed = wind_east.hypot(wind_north);
    // Direction vers où souffle le vent en repère rendu (+X est, -Z nord).
    let dir = if speed > 0.2 {
        Vec3::new(wind_east, 0.0, -wind_north).normalize()
    } else {
        Vec3::new(0.0, 0.0, -1.0)
    };
    let yaw = (-dir.x).atan2(-dir.z);
    // À vent faible (< 2 m/s), la manche pend ; à >= 8 m/s elle est presque horizontale.
    let lift = (speed / 8.0).clamp(0.08, 1.0);
    let droop = (1.0 - lift) * 1.15;
    let flutter = (time_s * (3.5 + speed * 0.6)).sin() * 0.07 * lift;
    // Le cône pointe vers +Y par défaut : on le bascule de +90° (PI/2) pour l'allonger horizontalement vers -Z.
    Quat::from_rotation_y(yaw + flutter)
        * Quat::from_rotation_x(-(std::f32::consts::FRAC_PI_2 - droop))
}

pub fn update(
    time: Res<Time>,
    clock: Res<Clock>,
    origin: Res<RenderOrigin>,
    mut props: Query<(&AirfieldProp, &mut Transform), Without<WindsockPivot>>,
    mut socks: Query<(&WindsockPivot, &mut Transform), Without<AirfieldProp>>,
) {
    for (p, mut tf) in &mut props {
        tf.translation = to_render(p.local_pos, origin.0);
    }
    let (we, wn) = clock.sim.atmo.mean_wind(10.0);
    let rot = windsock_rotation(we as f32, wn as f32, time.elapsed_secs());
    for (s, mut tf) in &mut socks {
        let base = to_render(s.local_pos, origin.0);
        // Décaler le centre du cône de la moitié de sa longueur dans la direction du vent pour qu'il pivote au mât.
        let tip_offset = rot * Vec3::new(0.0, -1.25, 0.0);
        tf.translation = base + tip_offset;
        tf.rotation = rot;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manche_a_air_reagit_au_vent() {
        let calm = windsock_rotation(0.0, 0.0, 0.0);
        let strong = windsock_rotation(10.0, 0.0, 0.0);
        assert_ne!(calm, strong);
        // Vecteur pointe (+Y local du cône) dirigé vers l'est (+X rendu) quand wind_east = 10.
        let axis = strong * Vec3::Y;
        assert!(axis.x > 0.7, "doit pointer vers l'est, reçu {axis:?}");
    }
}
