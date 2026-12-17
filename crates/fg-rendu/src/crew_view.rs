//! Équipage au sol (visuel) : un **coureur d'aile** qui tient le bout d'aile gauche puis court avec le planeur jusqu'à ce
//! qu'il prenne de la vitesse, et un **signaleur** qui lève le bras tant que le remorqueur n'a pas démarré.
//!
//! Figures procédurales (capsules et sphère) : elles matérialisent les rôles, ce ne sont pas des modèles de personnes. Les
//! gestes (bras levé, geste de la main) sont des animations simples, **à valider avec les procédures du club**.
//! Affiché seulement pour un départ au sol (le remorqueur démarre à l'arrêt).

use bevy::prelude::*;
use fg_sim::fg_base::DVec3;

use crate::{Clock, RenderOrigin, to_render};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    WingRunner,
    Signaler,
    HookMarshall,
}

#[derive(Component)]
pub struct Crew {
    #[allow(dead_code)] // rôle conservé pour les gestes par rôle
    pub role: Role,
    pub idx: usize,
}

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum CrewJoint {
    Torso(usize),
    Head(usize),
    Thigh(usize, i8),
    Shin(usize, i8),
    UpperArm(usize, i8),
    Forearm(usize, i8),
}

/// Longueurs des segments du bras (m) : haut du bras + avant-bras.
const ARM_UPPER_LEN: f32 = 0.30;
const ARM_FOREARM_LEN: f32 = 0.28;
const SHOULDER_Y: f32 = 1.40;
const THIGH_LEN: f32 = 0.42;
const SHIN_LEN: f32 = 0.40;

/// Cinématique inverse analytique 2D dans le plan sagittal `(avant, haut)` depuis l'épaule.
/// Renvoie `(angle_epaule, angle_coude)` en radians pour une rotation autour de `+X` (bras pendant le long de `-Y`).
pub fn solve_arm_ik_2d(forward_m: f32, up_m: f32, l1: f32, l2: f32) -> (f32, f32) {
    let max_reach = (l1 + l2 - 0.015).max(0.05);
    let min_reach = (l1 - l2).abs() + 0.02;
    let d_raw = (forward_m * forward_m + up_m * up_m).sqrt();
    let d = d_raw.clamp(min_reach, max_reach);
    let scale = if d_raw > 1e-5 { d / d_raw } else { 1.0 };
    let fx = forward_m * scale;
    let fy = up_m * scale;

    // Angle vers la cible depuis la verticale descendante `-Y` (+X pivot vers `-Z` avant).
    let base_angle = fx.atan2(-fy);
    let cos_shoulder_off = ((l1 * l1 + d * d - l2 * l2) / (2.0 * l1 * d)).clamp(-1.0, 1.0);
    let cos_elbow = ((l1 * l1 + l2 * l2 - d * d) / (2.0 * l1 * l2)).clamp(-1.0, 1.0);
    let shoulder = base_angle - cos_shoulder_off.acos();
    let elbow = std::f32::consts::PI - cos_elbow.acos();
    (shoulder, elbow)
}

/// Calcule le point d'accroche réel du saumon gauche (ou crochet de nez) selon l'envergure et l'assiette en roulis.
pub fn wingtip_left_anchor(
    glider_pos: DVec3,
    heading: f64,
    roll_rad: f64,
    half_span_m: f64,
    ground_h: f64,
) -> DVec3 {
    let (c, s) = (heading.cos(), heading.sin());
    let left = (-s, c);
    let span_arm = (half_span_m - 0.35).max(3.5);
    let grip_z = (glider_pos.z - span_arm * roll_rad.sin()).max(ground_h + 0.95);
    DVec3::new(
        glider_pos.x + left.0 * span_arm,
        glider_pos.y + left.1 * span_arm,
        grip_z,
    )
}

/// Déplacement continu sans téléportation sur le plan horizontal : borne par `max_speed_ms * dt`.
pub fn step_towards_xy(
    cur: (f64, f64),
    target: (f64, f64),
    max_speed_ms: f64,
    dt: f64,
) -> ((f64, f64), f64) {
    let dx = target.0 - cur.0;
    let dy = target.1 - cur.1;
    let dist = (dx * dx + dy * dy).sqrt();
    if dist < 1e-6 || max_speed_ms <= 0.0 || dt <= 0.0 {
        return (cur, 0.0);
    }
    let step = (max_speed_ms * dt).min(dist);
    let ratio = step / dist;
    (
        (cur.0 + dx * ratio, cur.1 + dy * ratio),
        step / dt.max(1e-4),
    )
}

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let vest = materials.add(StandardMaterial {
        base_color: Color::srgb(0.95, 0.45, 0.05),
        emissive: LinearRgba::rgb(0.20, 0.08, 0.0),
        perceptual_roughness: 0.78,
        ..default()
    });
    let jacket_blue = materials.add(StandardMaterial {
        base_color: Color::srgb(0.16, 0.32, 0.62),
        perceptual_roughness: 0.82,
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
    let torso = meshes.add(Capsule3d::new(0.18, 0.48));
    let head = meshes.add(Sphere::new(0.115));
    let thigh_m = meshes.add(Capsule3d::new(0.085, THIGH_LEN - 0.10));
    let shin_m = meshes.add(Capsule3d::new(0.068, SHIN_LEN - 0.08));
    let upper_arm_m = meshes.add(Capsule3d::new(0.056, ARM_UPPER_LEN - 0.08));
    let forearm_m = meshes.add(Capsule3d::new(0.048, ARM_FOREARM_LEN - 0.08));

    let roles = [
        (0usize, Role::WingRunner, vest.clone()),
        (1usize, Role::Signaler, vest.clone()),
        (2usize, Role::HookMarshall, jacket_blue),
    ];
    for (idx, role, coat) in roles {
        commands
            .spawn((Transform::default(), Visibility::Hidden, Crew { role, idx }))
            .with_children(|p| {
                // Tronc + tête + bras articulés (épaule -> coude).
                p.spawn((
                    Mesh3d(torso.clone()),
                    MeshMaterial3d(coat.clone()),
                    Transform::from_xyz(0.0, 1.15, 0.0),
                    CrewJoint::Torso(idx),
                ))
                .with_children(|t| {
                    t.spawn((
                        Mesh3d(head.clone()),
                        MeshMaterial3d(skin.clone()),
                        Transform::from_xyz(0.0, 0.52, 0.0),
                        CrewJoint::Head(idx),
                    ));
                    for side in [-1i8, 1i8] {
                        t.spawn((
                            Transform::from_xyz(0.24 * side as f32, 0.25, 0.0),
                            Visibility::Inherited,
                            CrewJoint::UpperArm(idx, side),
                        ))
                        .with_children(|ua| {
                            ua.spawn((
                                Mesh3d(upper_arm_m.clone()),
                                MeshMaterial3d(coat.clone()),
                                Transform::from_xyz(0.0, -0.5 * ARM_UPPER_LEN, 0.0),
                            ));
                            ua.spawn((
                                Transform::from_xyz(0.0, -ARM_UPPER_LEN, 0.0),
                                Visibility::Inherited,
                                CrewJoint::Forearm(idx, side),
                            ))
                            .with_children(|fa| {
                                fa.spawn((
                                    Mesh3d(forearm_m.clone()),
                                    MeshMaterial3d(skin.clone()),
                                    Transform::from_xyz(0.0, -0.5 * ARM_FOREARM_LEN, 0.0),
                                ));
                            });
                        });
                    }
                });
                // Jambes articulées (hanche -> genou).
                for side in [-1i8, 1i8] {
                    p.spawn((
                        Transform::from_xyz(0.11 * side as f32, 0.84, 0.0),
                        Visibility::Inherited,
                        CrewJoint::Thigh(idx, side),
                    ))
                    .with_children(|th| {
                        th.spawn((
                            Mesh3d(thigh_m.clone()),
                            MeshMaterial3d(pants.clone()),
                            Transform::from_xyz(0.0, -0.5 * THIGH_LEN, 0.0),
                        ));
                        th.spawn((
                            Transform::from_xyz(0.0, -THIGH_LEN, 0.0),
                            Visibility::Inherited,
                            CrewJoint::Shin(idx, side),
                        ))
                        .with_children(|sh| {
                            sh.spawn((
                                Mesh3d(shin_m.clone()),
                                MeshMaterial3d(pants.clone()),
                                Transform::from_xyz(0.0, -0.5 * SHIN_LEN, 0.0),
                            ));
                        });
                    });
                }
            });
    }
}

#[derive(Default)]
pub struct Memory {
    /// Positions courantes continues sur la piste (aucune téléportation).
    pos: [Option<(f64, f64)>; 3],
    stride_phase: [f32; 3],
    speed: [f32; 3],
    runner_free: bool,
    signaler_start: Option<(f64, f64)>,
    ground_start: Option<bool>,
}

#[derive(Clone, Copy)]
struct PoseTarget {
    pos: (f64, f64),
    facing: (f64, f64),
    arm_r: (f32, f32),
    arm_l: (f32, f32),
    arm_roll_r: f32,
}

pub fn update(
    time: Res<Time>,
    clock: Res<Clock>,
    origin: Res<RenderOrigin>,
    args: Res<crate::Args>,
    mut mem: Local<Memory>,
    mut roots: Query<(&Crew, &mut Transform, &mut Visibility), Without<CrewJoint>>,
    mut joints: Query<(&CrewJoint, &mut Transform), Without<Crew>>,
) {
    let _prof = crate::prof::scope("crew_view::update");
    let s = &clock.cur;
    let Some(tow) = s.tow else {
        return;
    };
    let dt = time.delta_secs().min(0.1) as f64;
    let ground_start = *mem.ground_start.get_or_insert(tow.tug_on_runway);
    let psi = tow.heading0;
    let (c, sn) = (psi.cos(), psi.sin());
    let left = (-sn, c);
    let t = time.elapsed_secs();

    let glider_kind = args.lancement.glider_kind();
    let half_span = (crate::ac3d::target_wingspan_m(glider_kind) * 0.5) as f64;

    let gv = s.vel.truncate().length();
    let tug_moving = tow.tug_vel.truncate().length() > 1.0;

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

    // 1. Coureur d'aile : suit le vrai saumon gauche calculé d'après l'envergure du planeur.
    let gh_glider = clock.sim.ground.height(s.pos.x, s.pos.y);
    let tip = wingtip_left_anchor(s.pos, psi, s.bank, half_span, gh_glider);
    let tip_ground_stand = (tip.x + left.0 * 0.45, tip.y + left.1 * 0.45);
    let runner_cur = *mem.pos[0].get_or_insert(tip_ground_stand);
    let (runner_pos, runner_spd) = if mem.runner_free {
        // S'écarte en marchant légèrement vers le bord gauche, sans téléportation.
        let safe_pos = (runner_cur.0 + left.0 * 0.0, runner_cur.1 + left.1 * 0.0);
        step_towards_xy(runner_cur, safe_pos, 3.0, dt)
    } else if prep_or_ready || tow.phase == TowPhase::TakeoffRoll {
        step_towards_xy(runner_cur, tip_ground_stand, 9.5, dt)
    } else {
        (runner_cur, 0.0)
    };
    mem.pos[0] = Some(runner_pos);
    mem.speed[0] = runner_spd as f32;
    mem.stride_phase[0] += (runner_spd * dt * 3.1) as f32;

    let gh_runner = clock.sim.ground.height(runner_pos.0, runner_pos.1);
    let runner_ik_up = ((tip.z - (gh_runner + SHOULDER_Y as f64)) as f32).clamp(-0.45, 0.45);
    let runner_ik_fwd = if mem.runner_free { 0.12 } else { 0.42 };
    let runner_arm_r = if tow.phase == TowPhase::Aborted {
        (2.4 + 0.35 * (t * 10.0).sin(), 0.25)
    } else if mem.runner_free {
        (1.8 + 0.3 * (t * 5.0).sin(), 0.35)
    } else {
        solve_arm_ik_2d(runner_ik_fwd, runner_ik_up, ARM_UPPER_LEN, ARM_FOREARM_LEN)
    };

    // 2. Signaleur : poste fixe devant/gauche du remorqueur, gestes codifiés.
    let sig_pos = *mem.signaler_start.get_or_insert((
        tow.tug_pos.x + left.0 * 9.0 + c * 8.0,
        tow.tug_pos.y + left.1 * 9.0 + sn * 8.0,
    ));
    mem.pos[1] = Some(sig_pos);
    mem.speed[1] = 0.0;
    let sig_arm_r = match tow.phase {
        TowPhase::TugTaxi | TowPhase::SlackTakeup => (1.7 + 0.35 * (t * 5.0).sin(), 0.45),
        TowPhase::ReadyForTakeoff => (2.95, 0.15),
        TowPhase::Parking | TowPhase::CableFree | TowPhase::HookCheck if !tug_moving => (2.2, 0.35),
        TowPhase::Aborted => (2.6 + 0.5 * (t * 10.0).sin(), 0.40),
        _ if tug_moving => (0.25, 0.20),
        _ => (2.8, 0.15),
    };

    // 3. Accrocheur de câble au crochet de nez : vérifie l'anneau puis se retire en marchant (sans téléportation).
    let hook_stand = (
        s.pos.x + c * 2.4 + left.0 * 1.15,
        s.pos.y + sn * 2.4 + left.1 * 1.15,
    );
    let hook_clear = (
        s.pos.x + c * 1.0 + left.0 * 10.5,
        s.pos.y + sn * 1.0 + left.1 * 10.5,
    );
    let hook_target = if matches!(
        tow.phase,
        TowPhase::Parking | TowPhase::TugTaxi | TowPhase::CableFree | TowPhase::HookCheck
    ) {
        hook_stand
    } else {
        hook_clear
    };
    let hook_cur = *mem.pos[2].get_or_insert(hook_stand);
    let (hook_pos, hook_spd) = step_towards_xy(hook_cur, hook_target, 4.2, dt);
    mem.pos[2] = Some(hook_pos);
    mem.speed[2] = hook_spd as f32;
    mem.stride_phase[2] += (hook_spd * dt * 3.1) as f32;
    let hook_arm_r = if tow.phase == TowPhase::HookCheck {
        solve_arm_ik_2d(0.42, -0.45, ARM_UPPER_LEN, ARM_FOREARM_LEN)
    } else {
        (
            0.25 + 0.3 * (mem.stride_phase[2]).sin() * (hook_spd as f32 / 4.2).min(1.0),
            0.35,
        )
    };

    let poses = [
        PoseTarget {
            pos: runner_pos,
            facing: (-left.0, -left.1),
            arm_r: runner_arm_r,
            arm_l: (
                0.15 - 0.35 * mem.stride_phase[0].sin() * (mem.speed[0] / 6.0).min(1.0),
                0.30,
            ),
            arm_roll_r: if mem.runner_free { 0.25 } else { 0.0 },
        },
        PoseTarget {
            pos: sig_pos,
            facing: (-left.0, -left.1),
            arm_r: sig_arm_r,
            arm_l: if tow.phase == TowPhase::Aborted {
                (2.6 - 0.5 * (t * 10.0).sin(), 0.40)
            } else {
                (0.15, 0.20)
            },
            arm_roll_r: 0.35,
        },
        PoseTarget {
            pos: hook_pos,
            facing: if hook_spd > 0.4 {
                ((hook_target.0 - hook_cur.0), (hook_target.1 - hook_cur.1))
            } else {
                (-left.0, -left.1)
            },
            arm_r: hook_arm_r,
            arm_l: (
                0.15 - 0.3 * mem.stride_phase[2].sin() * (mem.speed[2] / 4.2).min(1.0),
                0.25,
            ),
            arm_roll_r: 0.0,
        },
    ];

    for (crew, mut tr, mut vis) in &mut roots {
        *vis = if ground_start && s.agl < 120.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        let p = poses[crew.idx.min(2)];
        let gh = clock.sim.ground.height(p.pos.0, p.pos.1);
        let bounce = if mem.speed[crew.idx.min(2)] > 0.25 {
            0.035 * (mem.stride_phase[crew.idx.min(2)] * 2.0).sin().abs()
        } else {
            0.0
        };
        tr.translation = to_render(DVec3::new(p.pos.0, p.pos.1, gh + bounce as f64), origin.0);
        let dir = Vec3::new(p.facing.0 as f32, 0.0, -(p.facing.1 as f32));
        tr.rotation = Quat::from_rotation_arc(Vec3::NEG_Z, dir.normalize_or_zero());
    }

    for (joint, mut jtr) in &mut joints {
        match *joint {
            CrewJoint::Torso(idx) => {
                let spd = mem.speed[idx.min(2)];
                jtr.rotation = Quat::from_rotation_x(-0.04 * spd.min(5.0));
            }
            CrewJoint::Head(idx) => {
                let yaw = if idx == 0 { 0.25 } else { 0.0 };
                jtr.rotation = Quat::from_rotation_y(yaw);
            }
            CrewJoint::Thigh(idx, side) => {
                let i = idx.min(2);
                let amp = (mem.speed[i] / 5.0).clamp(0.0, 1.0) * 0.65;
                let phase = mem.stride_phase[i] + if side < 0 { std::f32::consts::PI } else { 0.0 };
                jtr.rotation = Quat::from_rotation_x(amp * phase.sin());
            }
            CrewJoint::Shin(idx, side) => {
                let i = idx.min(2);
                let amp = (mem.speed[i] / 5.0).clamp(0.0, 1.0);
                let phase = mem.stride_phase[i] + if side < 0 { std::f32::consts::PI } else { 0.0 };
                let knee = -(0.85 * (-phase.cos()).max(0.0) * amp);
                jtr.rotation = Quat::from_rotation_x(knee);
            }
            CrewJoint::UpperArm(idx, side) => {
                let p = poses[idx.min(2)];
                let (sh, roll) = if side > 0 {
                    (p.arm_r.0, -p.arm_roll_r)
                } else {
                    (p.arm_l.0, p.arm_roll_r * 0.4)
                };
                jtr.rotation = Quat::from_rotation_x(sh) * Quat::from_rotation_z(roll);
            }
            CrewJoint::Forearm(idx, side) => {
                let p = poses[idx.min(2)];
                let el = if side > 0 { p.arm_r.1 } else { p.arm_l.1 };
                jtr.rotation = Quat::from_rotation_x(el);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ng16_ik_bras_atteint_saumon_et_envergure_reelle() {
        let (sh, el) = solve_arm_ik_2d(0.35, -0.15, ARM_UPPER_LEN, ARM_FOREARM_LEN);
        let p_elbow = Vec2::new(ARM_UPPER_LEN * sh.sin(), -ARM_UPPER_LEN * sh.cos());
        let p_hand = p_elbow
            + Vec2::new(
                ARM_FOREARM_LEN * (sh + el).sin(),
                -ARM_FOREARM_LEN * (sh + el).cos(),
            );
        assert!((p_hand - Vec2::new(0.35, -0.15)).length() < 1e-3);

        let ask21_tip = wingtip_left_anchor(DVec3::new(0.0, 0.0, 100.0), 0.0, 0.0, 8.5, 100.0);
        let ash31_tip = wingtip_left_anchor(DVec3::new(0.0, 0.0, 100.0), 0.0, 0.0, 10.5, 100.0);
        assert!((ask21_tip.y - 8.15).abs() < 1e-6);
        assert!((ash31_tip.y - 10.15).abs() < 1e-6);
    }

    #[test]
    fn ng16_pas_de_teleportation_deplacement_borne() {
        let (next, spd) = step_towards_xy((0.0, 0.0), (50.0, 0.0), 4.0, 0.25);
        assert!((next.0 - 1.0).abs() < 1e-6);
        assert!((spd - 4.0).abs() < 1e-6);
    }
}
