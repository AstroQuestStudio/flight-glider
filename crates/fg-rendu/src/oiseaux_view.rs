//! Les buses de `fg_atmo` à l'écran : une silhouette brune (corps, queue en éventail, deux ailes à rémiges écartées),
//! à sa vraie taille. Envergure dessinée : 1,2 m ; les moyennes de la buse variable sont de 1,13 m chez le mâle et
//! 1,23 m chez la femelle (<https://en.wikipedia.org/wiki/Common_buzzard>).

use std::f64::consts::PI;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use fg_sim::fg_base::{DQuat, DVec3};

use crate::RenderOrigin;
use crate::scene::{MainCamera, quat_to_render};

/// Oiseaux dessinés au plus : les plus proches de la caméra.
const AU_PLUS: usize = 32;
/// Portée (m) au-delà de laquelle une buse fait moins d'un pixel.
const PORTEE_M: f64 = 2_000.0;

#[derive(Component)]
pub struct Oiseau(usize);

/// Aile d'un oiseau : rang de l'oiseau et côté (+1 à droite, −1 à gauche).
#[derive(Component)]
pub struct Aile(usize, f32);

/// Maillage plat à partir d'un contour en éventail autour du premier point, visible des deux côtés.
fn eventail(points: &[[f32; 3]]) -> Mesh {
    let n = points.len() as u32;
    let mut indices = Vec::new();
    for i in 1..n - 1 {
        indices.extend([0, i, i + 1]);
    }
    let mut m = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, points.to_vec());
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; points.len()]);
    m.insert_indices(Indices::U32(indices));
    m
}

/// Queue en éventail vue de dessus : nez vers −Z, envergure selon X (m).
const QUEUE: [[f32; 3]; 4] = [
    [0.0, 0.0, 0.12],
    [0.13, 0.0, 0.29],
    [0.0, 0.0, 0.32],
    [-0.13, 0.0, 0.29],
];

/// Corps en fuseau (bec, ventre, dos, flancs, croupion) : de profil, un oiseau plat disparaîtrait.
fn fuseau() -> Mesh {
    const P: [[f32; 3]; 6] = [
        [0.0, 0.0, -0.29],
        [0.085, 0.0, -0.04],
        [0.0, 0.075, -0.06],
        [-0.085, 0.0, -0.04],
        [0.0, -0.085, -0.04],
        [0.0, 0.0, 0.22],
    ];
    let mut positions = Vec::new();
    let mut normales = Vec::new();
    for k in 0..4 {
        let (a, b) = (1 + k, 1 + (k + 1) % 4);
        for tri in [[0, a, b], [5, b, a]] {
            let [u, v, w] = tri.map(|i| Vec3::from(P[i]));
            let n = (v - u).cross(w - u).normalize();
            positions.extend(tri.map(|i| P[i]));
            normales.extend([n.to_array(); 3]);
        }
    }
    let mut m = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normales);
    m
}

/// Aile droite, emplanture à l'origine ; les quatre dernières pointes sont les rémiges écartées.
const AILE: [[f32; 3]; 11] = [
    [0.09, 0.0, 0.0],
    [0.00, 0.0, -0.11],
    [0.27, 0.0, -0.15],
    [0.56, 0.0, -0.09],
    [0.51, 0.0, -0.05],
    [0.57, 0.0, -0.01],
    [0.49, 0.0, 0.02],
    [0.50, 0.0, 0.08],
    [0.27, 0.0, 0.11],
    [0.00, 0.0, 0.10],
    // Referme l'éventail à l'emplanture.
    [0.00, 0.0, -0.11],
];

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let plumes = materials.add(StandardMaterial {
        base_color: Color::srgb(0.13, 0.085, 0.055),
        perceptual_roughness: 0.9,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    let corps = meshes.add(fuseau());
    let queue = meshes.add(eventail(&QUEUE));
    let droite = meshes.add(eventail(&AILE));
    let gauche = meshes.add(eventail(&AILE.map(|[x, y, z]| [-x, y, z])));
    for i in 0..AU_PLUS {
        commands
            .spawn((
                Oiseau(i),
                Mesh3d(corps.clone()),
                MeshMaterial3d(plumes.clone()),
                Transform::default(),
                Visibility::Hidden,
            ))
            .with_children(|o| {
                o.spawn((
                    Mesh3d(queue.clone()),
                    MeshMaterial3d(plumes.clone()),
                    Transform::default(),
                ));
                for (aile, cote) in [(&droite, 1.0f32), (&gauche, -1.0)] {
                    o.spawn((
                        Aile(i, cote),
                        Mesh3d(aile.clone()),
                        MeshMaterial3d(plumes.clone()),
                        Transform::from_xyz(0.04 * cote, 0.0, -0.02),
                    ));
                }
            });
    }
}

pub fn update(
    clock: Res<crate::Clock>,
    origin: Res<RenderOrigin>,
    camera: Query<&Transform, (With<MainCamera>, Without<Oiseau>, Without<Aile>)>,
    mut oiseaux: Query<(&Oiseau, &mut Transform, &mut Visibility), Without<Aile>>,
    mut ailes: Query<(&Aile, &mut Transform)>,
) {
    let Ok(cam) = camera.single() else { return };
    // Caméra dans le repère du cœur (est, nord) : le rendu met le nord vers −Z, autour de l'origine flottante.
    let (cx, cy) = (
        origin.0.x + f64::from(cam.translation.x),
        origin.0.y - f64::from(cam.translation.z),
    );
    let rect = (cx - PORTEE_M, cy - PORTEE_M, cx + PORTEE_M, cy + PORTEE_M);
    let mut buses = clock.sim.atmo.buses_in(rect, clock.cur.time);
    buses.sort_by(|a, b| {
        (a.x - cx)
            .hypot(a.y - cy)
            .total_cmp(&(b.x - cx).hypot(b.y - cy))
    });
    for (o, mut t, mut visible) in &mut oiseaux {
        let Some(b) = buses.get(o.0) else {
            visible.set_if_neq(Visibility::Hidden);
            continue;
        };
        let z = clock.sim.ground.height(b.x, b.y) + b.agl;
        t.translation = crate::to_render(DVec3::new(b.x, b.y, z), origin.0);
        t.rotation =
            quat_to_render(DQuat::from_rotation_z(b.cap) * DQuat::from_rotation_x(PI + b.roulis));
        visible.set_if_neq(Visibility::Inherited);
    }
    for (a, mut t) in &mut ailes {
        if let Some(b) = buses.get(a.0) {
            t.rotation = Quat::from_rotation_z(a.1 * b.aile as f32);
        }
    }
}
