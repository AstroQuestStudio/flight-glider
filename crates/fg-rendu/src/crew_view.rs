//! Équipage au sol (visuel) : un **coureur d'aile** qui tient le bout d'aile gauche puis court avec le planeur jusqu'à ce
//! qu'il prenne de la vitesse, et un **signaleur** qui lève le bras tant que le remorqueur n'a pas démarré.
//!
//! Figures procédurales (capsules et sphère) : elles matérialisent les rôles, ce ne sont pas des modèles de personnes. Les
//! gestes (bras levé, geste de la main) sont des animations simples, **à valider avec les procédures du club**.
//! Affiché seulement pour un départ au sol (le remorqueur démarre à l'arrêt).

use bevy::prelude::*;
use fg_sim::fg_base::DVec3;

use crate::{Clock, RenderOrigin, to_render};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Role {
    WingRunner,
    Signaler,
}

#[derive(Component)]
pub struct Crew(pub Role);

/// Pivot du bras (tourne autour de l'axe X local de la figure).
#[derive(Component)]
pub struct Arm;

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let vest = materials.add(StandardMaterial {
        base_color: Color::srgb(0.95, 0.45, 0.05),
        emissive: LinearRgba::rgb(0.25, 0.10, 0.0),
        perceptual_roughness: 0.8,
        ..default()
    });
    let pants = materials.add(StandardMaterial {
        base_color: Color::srgb(0.12, 0.14, 0.22),
        perceptual_roughness: 0.9,
        ..default()
    });
    let skin = materials.add(StandardMaterial {
        base_color: Color::srgb(0.85, 0.68, 0.55),
        perceptual_roughness: 0.7,
        ..default()
    });
    let torso = meshes.add(Capsule3d::new(0.19, 0.50));
    let head = meshes.add(Sphere::new(0.12));
    let leg = meshes.add(Capsule3d::new(0.085, 0.72));
    let arm = meshes.add(Capsule3d::new(0.06, 0.52));
    for role in [Role::WingRunner, Role::Signaler] {
        commands
            .spawn((Transform::default(), Visibility::Hidden, Crew(role)))
            .with_children(|p| {
                p.spawn((
                    Mesh3d(torso.clone()),
                    MeshMaterial3d(vest.clone()),
                    Transform::from_xyz(0.0, 1.17, 0.0),
                ));
                p.spawn((
                    Mesh3d(head.clone()),
                    MeshMaterial3d(skin.clone()),
                    Transform::from_xyz(0.0, 1.68, 0.0),
                ));
                for s in [-1.0f32, 1.0] {
                    p.spawn((
                        Mesh3d(leg.clone()),
                        MeshMaterial3d(pants.clone()),
                        Transform::from_xyz(0.11 * s, 0.46, 0.0),
                    ));
                }
                // Bras droit (côté +X local) : pivot à l'épaule, le bras pend le long de −Y puis tourne autour de X.
                p.spawn((
                    Transform::from_xyz(0.26, 1.42, 0.0),
                    Visibility::Inherited,
                    Arm,
                ))
                .with_children(|a| {
                    a.spawn((
                        Mesh3d(arm.clone()),
                        MeshMaterial3d(vest.clone()),
                        Transform::from_xyz(0.0, -0.30, 0.0),
                    ));
                });
            });
    }
}

#[derive(Default)]
pub struct Memory {
    /// Position de départ du signaleur et du coureur (repère du cœur), fixée à la première image.
    runner_pos: Option<(f64, f64)>,
    runner_free: bool,
    signaler_pos: Option<(f64, f64)>,
    ground_start: Option<bool>,
}

pub fn update(
    time: Res<Time>,
    clock: Res<Clock>,
    origin: Res<RenderOrigin>,
    mut mem: Local<Memory>,
    mut people: Query<(&Crew, &mut Transform, &mut Visibility, &Children), Without<Arm>>,
    mut arms: Query<&mut Transform, With<Arm>>,
) {
    let _prof = crate::prof::scope("crew_view::update");
    let s = &clock.cur;
    let Some(tow) = s.tow else {
        return;
    };
    // Départ au sol : le remorqueur est sur la piste à la première image.
    let ground_start = *mem.ground_start.get_or_insert(tow.tug_on_runway);
    let psi = tow.heading0;
    let (c, sn) = (psi.cos(), psi.sin());
    let left = (-sn, c); // normale gauche de l'axe de piste
    let t = time.elapsed_secs();

    // Planeur : vitesse sol et position.
    let gv = s.vel.truncate().length();
    let tug_moving = tow.tug_vel.truncate().length() > 1.0;

    // Positions initiales.
    let runner_start = *mem
        .runner_pos
        .get_or_insert((s.pos.x + left.0 * 10.0, s.pos.y + left.1 * 10.0));
    let sig_start = *mem.signaler_pos.get_or_insert((
        tow.tug_pos.x + left.0 * 9.0 + c * 8.0,
        tow.tug_pos.y + left.1 * 9.0 + sn * 8.0,
    ));
    // Coureur d'aile & signaleur pilotés par `TowPhase` (NG-08).
    use fg_sim::TowPhase;
    let prep_or_ready = matches!(
        tow.phase,
        TowPhase::Parking
            | TowPhase::TugTaxi
            | TowPhase::CableFree
            | TowPhase::HookCheck
            | TowPhase::SlackTakeup
            | TowPhase::ReadyForTakeoff
    );
    if !prep_or_ready && (gv > 9.0 || tow.phase == TowPhase::Aborted) {
        mem.runner_free = true;
    }
    let runner = if mem.runner_free {
        mem.runner_pos.unwrap_or(runner_start)
    } else if gv > 0.5 && tow.phase == TowPhase::TakeoffRoll {
        let p = (s.pos.x + left.0 * 10.0, s.pos.y + left.1 * 10.0);
        mem.runner_pos = Some(p);
        p
    } else {
        runner_start
    };
    if mem.runner_free && mem.runner_pos.is_none() {
        mem.runner_pos = Some(runner_start);
    }

    for (crew, mut tr, mut vis, children) in &mut people {
        *vis = if ground_start && s.agl < 120.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        let (pos, facing, arm_angle) = match crew.0 {
            Role::WingRunner => {
                // Tient l'aile pendant l'attelage et le début du roulage ; libre ou interrompu, il salue/signale.
                let face = (-left.0, -left.1);
                let arm = if tow.phase == TowPhase::Aborted {
                    2.9 + 0.4 * (t * 10.0).sin()
                } else if mem.runner_free {
                    2.6 + 0.35 * (t * 6.0).sin()
                } else if tow.phase == TowPhase::HookCheck {
                    1.05
                } else {
                    1.45
                };
                (runner, face, arm)
            }
            Role::Signaler => {
                // Signaux : geste d'alignement au taxi, bras levé prêt au départ, baissé au roulage.
                let face = (-left.0, -left.1);
                let arm = match tow.phase {
                    TowPhase::TugTaxi | TowPhase::SlackTakeup => 1.9 + 0.35 * (t * 5.0).sin(),
                    TowPhase::ReadyForTakeoff => 3.0,
                    TowPhase::Parking | TowPhase::CableFree | TowPhase::HookCheck if !tug_moving => {
                        2.3
                    }
                    TowPhase::Aborted => 2.8 + 0.5 * (t * 10.0).sin(),
                    _ if tug_moving => 0.2,
                    _ => 3.0,
                };
                (sig_start, face, arm)
            }
        };
        let gh = clock.sim.ground.height(pos.0, pos.1);
        tr.translation = to_render(DVec3::new(pos.0, pos.1, gh), origin.0);
        // Orientation : l'avant de la figure est −Z du rendu ; on le tourne vers `facing` (repère du cœur → rendu).
        let dir = Vec3::new(facing.0 as f32, 0.0, -(facing.1 as f32));
        tr.rotation = Quat::from_rotation_arc(Vec3::NEG_Z, dir.normalize_or_zero());
        for ch in children.iter() {
            if let Ok(mut a) = arms.get_mut(ch) {
                // Le bras pend le long de −Y ; une rotation autour de −Z (vers l'avant de la figure) le lève de côté.
                a.rotation = Quat::from_rotation_z(arm_angle);
            }
        }
    }
}
