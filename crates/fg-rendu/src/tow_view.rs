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

    // Maillages procéduraux (voir `models.rs`) : nez vers -Z, origine au centre de gravité approximatif.
    let fuselage = meshes.add(crate::models::tug_fuselage());
    let wing = meshes.add(crate::models::tug_wing());
    let tailplane = meshes.add(crate::models::tug_tailplane());
    let fin = meshes.add(crate::models::tug_fin());
    let canopy = meshes.add(crate::models::tug_canopy());
    let prop = meshes.add(crate::models::tug_propeller());

    commands
        .spawn((Transform::default(), Visibility::Hidden, TugRoot))
        .with_children(|p| {
            p.spawn((
                Mesh3d(fuselage),
                MeshMaterial3d(body.clone()),
                Transform::default(),
            ));
            p.spawn((
                Mesh3d(wing),
                MeshMaterial3d(body.clone()),
                Transform::default(),
            ));
            p.spawn((
                Mesh3d(tailplane),
                MeshMaterial3d(body.clone()),
                Transform::default(),
            ));
            p.spawn((Mesh3d(fin), MeshMaterial3d(accent), Transform::default()));
            p.spawn((Mesh3d(canopy), MeshMaterial3d(glass), Transform::default()));
            p.spawn((
                Mesh3d(prop),
                MeshMaterial3d(body),
                Transform::from_xyz(0.0, 0.02, -3.32),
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
    mode: Res<crate::scene::CamMode>,
    mut tug: Query<(&mut Transform, &mut Visibility), With<TugRoot>>,
    mut gizmos: Gizmos,
) {
    let _prof = crate::prof::scope("tow_view::update");
    let Ok((mut t, mut vis)) = tug.single_mut() else {
        return;
    };
    let (Some(prev), Some(cur)) = (clock.prev.tow, clock.cur.tow) else {
        *vis = match clock.cur.tow {
            Some(_) if *mode != crate::scene::CamMode::Tug => Visibility::Visible,
            Some(_) => Visibility::Hidden,
            None => Visibility::Hidden,
        };
        if let Some(cur) = clock.cur.tow {
            t.translation = to_render(cur.tug_pos, origin.0);
            t.rotation = quat_to_render(cur.tug_quat);
        }
        return;
    };
    let a = clock.alpha();
    // Vue depuis le remorqueur : on est dedans, son maillage (sans cockpit modélisé) boucherait la vue.
    *vis = if *mode == crate::scene::CamMode::Tug {
        Visibility::Hidden
    } else {
        Visibility::Visible
    };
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
