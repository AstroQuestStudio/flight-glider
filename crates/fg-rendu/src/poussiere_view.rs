//! Les tourbillons de poussière de `fg_atmo` à l'écran : une colonne évasée en cuvette au sol, penchée d'une dizaine de
//! degrés vers l'avant (McGinnigle 1966, cité par Balme et Greeley 2006), peinte par le matériau du tube de tornade.

use bevy::{light::NotShadowCaster, prelude::*};
use fg_sim::fg_base::DVec3;

use crate::{
    Clock, RenderOrigin,
    scene::MainCamera,
    to_render,
    tornade_view::{Tuba, revolution},
};

/// Nombre de tourbillons dessinés au plus, les plus proches d'abord.
const AU_PLUS: usize = 8;
/// Distance (m) au-delà de laquelle une colonne de quelques mètres ne se voit plus.
const PORTEE_M: f64 = 6_000.0;
/// Inclinaison vers l'avant (rad).
const PENCHE: f32 = 0.17;

#[derive(Component)]
pub struct Tourbillon(usize);

/// Profil `(hauteur, rayon)` en unités de la hauteur et du rayon de la colonne : une cuvette de poussière au pied, un col
/// étroit, puis la colonne qui s'évase.
const PROFIL: [(f32, f32); 14] = [
    (0.0, 3.0),
    (0.015, 2.4),
    (0.035, 1.3),
    (0.07, 0.7),
    (0.12, 0.55),
    (0.2, 0.55),
    (0.3, 0.62),
    (0.4, 0.68),
    (0.5, 0.78),
    (0.6, 0.9),
    (0.7, 1.05),
    (0.8, 1.25),
    (0.9, 1.5),
    (1.0, 1.8),
];

/// Les sinuosités que le cisaillement donne à la colonne (en rayons), nulles au pied.
fn ondulation(h: f32) -> Vec2 {
    Vec2::new((h * 8.5).sin(), (h * 6.0 + 1.0).sin() - 1.0f32.sin()) * 1.6 * h
}

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut matieres: ResMut<Assets<Tuba>>,
) {
    let anneaux: Vec<_> = PROFIL.iter().map(|&(h, r)| (h, r, ondulation(h))).collect();
    let Some(mesh) = revolution(&anneaux) else {
        return;
    };
    let mesh = meshes.add(mesh);
    // `x = 1` : poussière (voir `tuba.wesl`).
    let matiere = matieres.add(Tuba {
        reglage: Vec4::new(1.0, 0.0, 0.0, 0.0),
    });
    for i in 0..AU_PLUS {
        commands.spawn((
            Tourbillon(i),
            Mesh3d(mesh.clone()),
            MeshMaterial3d(matiere.clone()),
            Transform::default(),
            Visibility::Hidden,
            NotShadowCaster,
        ));
    }
}

pub fn update(
    clock: Res<Clock>,
    origin: Res<RenderOrigin>,
    camera: Query<&Transform, (With<MainCamera>, Without<Tourbillon>)>,
    mut vus: Query<(&Tourbillon, &mut Transform, &mut Visibility)>,
) {
    let Ok(cam) = camera.single() else { return };
    let (cx, cy) = (
        origin.0.x + f64::from(cam.translation.x),
        origin.0.y - f64::from(cam.translation.z),
    );
    let rect = (cx - PORTEE_M, cy - PORTEE_M, cx + PORTEE_M, cy + PORTEE_M);
    let mut liste = clock.sim.atmo.poussieres_in(rect, clock.cur.time);
    liste.sort_by(|a, b| {
        (a.x - cx)
            .hypot(a.y - cy)
            .total_cmp(&(b.x - cx).hypot(b.y - cy))
    });
    let (wx, wy) = clock.sim.atmo.cond.wind;
    let v = wx.hypot(wy);
    for (t, mut tf, mut visible) in &mut vus {
        let Some(p) = liste.get(t.0) else {
            visible.set_if_neq(Visibility::Hidden);
            continue;
        };
        let pied = DVec3::new(p.x, p.y, clock.sim.ground.height(p.x, p.y));
        tf.translation = to_render(pied, origin.0);
        // La naissance et la mort se voient à la taille : le matériau est partagé.
        let f = p.force as f32;
        let r = (p.diametre * 0.5) as f32 * (0.6 + 0.4 * f);
        tf.scale = Vec3::new(r, p.hauteur as f32 * f, r);
        // Penché dans le sens du vent (repère du rendu : nord vers −Z).
        tf.rotation = if v > 0.3 {
            let vers = Vec3::new((wx / v) as f32, 0.0, -(wy / v) as f32);
            Quat::from_axis_angle(Vec3::Y.cross(vers), PENCHE)
        } else {
            Quat::IDENTITY
        };
        visible.set_if_neq(Visibility::Inherited);
    }
}
