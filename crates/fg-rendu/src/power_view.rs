//! Affichage du groupe motopropulseur : le mât qui sort du fuselage, l'hélice (pales à l'arrêt, disque flou en rotation).
//!
//! Formes simples : substitut, pas le modèle réel du mât de l'ASH 31 Mi.

use bevy::prelude::*;

use crate::{Clock, scene::GliderRoot};

#[derive(Component)]
pub struct MastNode;

#[derive(Component)]
pub struct PropBlades;

#[derive(Component)]
pub struct PropDisc;

/// Position du mât dans le repère du modèle (m) : derrière la verrière (+Z = arrière), sur le dessus du fuselage.
const MAST_BASE: Vec3 = Vec3::new(0.0, 0.25, 0.9);
const MAST_HEIGHT: f32 = 1.05;

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    glider: Query<Entity, With<GliderRoot>>,
) {
    let Ok(root) = glider.single() else {
        return;
    };
    let metal = materials.add(StandardMaterial {
        base_color: Color::srgb(0.30, 0.31, 0.34),
        perceptual_roughness: 0.5,
        metallic: 0.6,
        ..default()
    });
    let blade = materials.add(StandardMaterial {
        base_color: Color::srgb(0.08, 0.08, 0.09),
        perceptual_roughness: 0.6,
        ..default()
    });
    let blur = materials.add(StandardMaterial {
        base_color: Color::srgba(0.12, 0.12, 0.14, 0.28),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        double_sided: true,
        ..default()
    });
    let mast = meshes.add(Cylinder::new(0.07, MAST_HEIGHT));
    let blades = meshes.add(Cuboid::new(1.53, 0.12, 0.03));
    let disc = meshes.add(Circle::new(0.765));

    commands.entity(root).with_children(|p| {
        p.spawn((
            Mesh3d(mast),
            MeshMaterial3d(metal),
            Transform::from_translation(MAST_BASE).with_scale(Vec3::new(1.0, 0.0, 1.0)),
            Visibility::Hidden,
            MastNode,
        ));
        p.spawn((
            Mesh3d(blades),
            MeshMaterial3d(blade),
            Transform::from_translation(MAST_BASE),
            Visibility::Hidden,
            PropBlades,
        ));
        p.spawn((
            Mesh3d(disc),
            MeshMaterial3d(blur),
            Transform::from_translation(MAST_BASE),
            Visibility::Hidden,
            PropDisc,
        ));
    });
}

pub fn update(
    clock: Res<Clock>,
    time: Res<Time>,
    mut angle: Local<f32>,
    mut mast: Query<
        (&mut Transform, &mut Visibility),
        (With<MastNode>, Without<PropBlades>, Without<PropDisc>),
    >,
    mut blades: Query<
        (&mut Transform, &mut Visibility),
        (With<PropBlades>, Without<MastNode>, Without<PropDisc>),
    >,
    mut disc: Query<
        (&mut Transform, &mut Visibility),
        (With<PropDisc>, Without<MastNode>, Without<PropBlades>),
    >,
) {
    let _prof = crate::prof::scope("power_view::update");
    let Some(p) = clock.cur.power else {
        return;
    };
    let m = p.mast as f32;
    let tip = MAST_BASE + Vec3::Y * (MAST_HEIGHT * m);
    for (mut t, mut v) in &mut mast {
        // Le mât grandit depuis sa base ; il est caché tant qu'il est quasiment rentré.
        t.translation = MAST_BASE + Vec3::Y * (MAST_HEIGHT * m * 0.5);
        t.scale = Vec3::new(1.0, m.max(0.001), 1.0);
        *v = if m > 0.02 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    // Hélice : tourne autour de l'axe du corps (−Z du modèle). Au-delà de 800 tr/min, disque flou ; en dessous, pales.
    let rpm = p.rpm as f32;
    *angle += (rpm / 2.7 / 60.0) * std::f32::consts::TAU * time.delta_secs();
    let spin = Quat::from_rotation_z(*angle);
    let deployed = m > 0.98;
    for (mut t, mut v) in &mut blades {
        t.translation = tip;
        t.rotation = spin;
        *v = if deployed && rpm < 800.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    for (mut t, mut v) in &mut disc {
        t.translation = tip;
        *v = if deployed && rpm >= 800.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}
