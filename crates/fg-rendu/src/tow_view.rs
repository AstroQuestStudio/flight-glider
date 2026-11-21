//! Affichage du remorquage : le remorqueur (formes simples) et le câble, coloré par sa tension.
//!
//! Le remorqueur affiché est un SUBSTITUT : des formes simples aux dimensions approximatives d'un Rallye. Ce n'est pas
//! le modèle réel de l'avion (règle du projet : d'après des plans et photos réels, jamais inventé).

use bevy::prelude::*;
use fg_sim::{TOW_NODES, TowStatus};

use crate::{Clock, RenderOrigin, scene::quat_to_render, to_render};

#[derive(Component)]
pub struct TugRoot;

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let body = materials.add(StandardMaterial {
        base_color: Color::srgb(0.88, 0.90, 0.95),
        perceptual_roughness: 0.4,
        ..default()
    });
    let accent = materials.add(StandardMaterial {
        base_color: Color::srgb(0.16, 0.32, 0.68),
        perceptual_roughness: 0.5,
        ..default()
    });
    let glass = materials.add(StandardMaterial {
        base_color: Color::srgb(0.10, 0.14, 0.20),
        perceptual_roughness: 0.1,
        metallic: 0.3,
        ..default()
    });

    // Fuselage le long de -Z (nez à l'avant), aile basse, empennage, hélice.
    let fuselage = meshes.add(Capsule3d::new(0.55, 5.6));
    let wing = meshes.add(Cuboid::new(9.7, 0.14, 1.5));
    let tailplane = meshes.add(Cuboid::new(3.0, 0.06, 0.9));
    let fin = meshes.add(Cuboid::new(0.08, 1.3, 1.1));
    let cabin = meshes.add(Sphere::new(0.5));
    let prop = meshes.add(Cuboid::new(2.0, 0.12, 0.06));

    commands
        .spawn((Transform::default(), Visibility::Hidden, TugRoot))
        .with_children(|p| {
            p.spawn((
                Mesh3d(fuselage),
                MeshMaterial3d(body.clone()),
                Transform::from_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
            ));
            p.spawn((
                Mesh3d(wing),
                MeshMaterial3d(body.clone()),
                Transform::from_xyz(0.0, -0.45, -0.3),
            ));
            p.spawn((
                Mesh3d(tailplane),
                MeshMaterial3d(body.clone()),
                Transform::from_xyz(0.0, 0.15, 3.3),
            ));
            p.spawn((
                Mesh3d(fin),
                MeshMaterial3d(accent),
                Transform::from_xyz(0.0, 0.85, 3.2),
            ));
            p.spawn((
                Mesh3d(cabin),
                MeshMaterial3d(glass),
                Transform::from_xyz(0.0, 0.45, -0.6).with_scale(Vec3::new(0.9, 0.8, 1.8)),
            ));
            p.spawn((
                Mesh3d(prop),
                MeshMaterial3d(body),
                Transform::from_xyz(0.0, 0.0, -3.0),
            ));
        });
}

/// Couleur du câble selon sa tension : vert (peu tendu), jaune, rouge (près du faible maillon).
fn tension_color(tension: f32, weak_link: f32) -> Color {
    let k = (tension / weak_link).clamp(0.0, 1.0);
    if k < 0.5 {
        Color::srgb(0.2 + 1.6 * k, 0.9, 0.2)
    } else {
        Color::srgb(1.0, 0.9 - 1.6 * (k - 0.5), 0.2)
    }
}

pub fn update(
    clock: Res<Clock>,
    origin: Res<RenderOrigin>,
    mut tug: Query<(&mut Transform, &mut Visibility), With<TugRoot>>,
    mut gizmos: Gizmos,
) {
    let Ok((mut t, mut vis)) = tug.single_mut() else {
        return;
    };
    let (Some(prev), Some(cur)) = (clock.prev.tow, clock.cur.tow) else {
        *vis = match clock.cur.tow {
            Some(_) => Visibility::Visible,
            None => Visibility::Hidden,
        };
        if let Some(cur) = clock.cur.tow {
            t.translation = to_render(cur.tug_pos, origin.0);
            t.rotation = quat_to_render(cur.tug_quat);
        }
        return;
    };
    let a = clock.alpha();
    *vis = Visibility::Visible;
    t.translation = to_render(prev.tug_pos.lerp(cur.tug_pos, a), origin.0);
    t.rotation = quat_to_render(prev.tug_quat.slerp(cur.tug_quat, a).normalize());

    // Câble : une ligne par segment, interpolée comme le reste. Un câble largué ou rompu est gris et ne porte plus de tension.
    let color = if cur.status == TowStatus::Attached {
        tension_color(cur.tension as f32, 6_000.0)
    } else {
        Color::srgb(0.55, 0.55, 0.55)
    };
    for i in 0..TOW_NODES - 1 {
        let p = |s: &fg_sim::TowSnapshot, k: usize| to_render(s.nodes[k], origin.0);
        let (a0, a1) = (
            p(&prev, i).lerp(p(&cur, i), a as f32),
            p(&prev, i + 1).lerp(p(&cur, i + 1), a as f32),
        );
        gizmos.line(a0, a1, color);
    }
}
