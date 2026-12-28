//! Affichage du remorquage : le remorqueur (formes simples) et le câble, coloré par sa tension.
//!
//! Le remorqueur affiché est un SUBSTITUT : des formes simples aux dimensions approximatives d'un Rallye. Ce n'est pas
//! le modèle réel de l'avion (règle du projet : d'après des plans et photos réels, jamais inventé).

use bevy::{
    asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology,
};
use fg_sim::{TOW_NODES, TowStatus};

use crate::{Clock, RenderOrigin, scene::quat_to_render, to_render};

#[derive(Component)]
pub struct TugRoot;

#[derive(Component)]
pub struct TugProp;

#[derive(Component)]
pub struct CableTube;

/// Rayon apparent du câble 3D (m) avec garde anti-scintillement en fonction de la distance caméra (NG-15).
pub fn cable_radius_at_distance(dist_m: f32) -> f32 {
    (0.012 + 0.0018 * dist_m.max(0.0)).clamp(0.014, 0.085)
}

/// Construit un maillage tubulaire 3D (prisme hexagonal par segment) pour le câble de remorquage (NG-15),
/// en omettant l'éventuel segment rompu pour représenter nettement les deux brins séparés.
pub fn build_cable_tube_mesh(nodes: &[Vec3], break_segment: Option<usize>, cam_pos: Vec3) -> Mesh {
    const SIDES: usize = 6;
    let seg_count = nodes.len().saturating_sub(1);
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(seg_count * SIDES * 2);
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(seg_count * SIDES * 2);
    let mut uvs: Vec<[f32; 2]> = Vec::with_capacity(seg_count * SIDES * 2);
    let mut indices: Vec<u32> = Vec::with_capacity(seg_count * SIDES * 6);

    for i in 0..seg_count {
        if break_segment == Some(i) {
            continue;
        }
        let a = nodes[i];
        let b = nodes[i + 1];
        let delta = b - a;
        let len = delta.length();
        if len < 1e-4 {
            continue;
        }
        let dir = delta / len;
        let ref_up = if dir.y.abs() < 0.92 { Vec3::Y } else { Vec3::X };
        let u_axis = dir.cross(ref_up).normalize();
        let v_axis = dir.cross(u_axis).normalize();

        let ra = cable_radius_at_distance(a.distance(cam_pos));
        let rb = cable_radius_at_distance(b.distance(cam_pos));
        let base = positions.len() as u32;

        for ring_i in 0..2 {
            let (center, radius, v_coord) = if ring_i == 0 {
                (a, ra, 0.0)
            } else {
                (b, rb, 1.0)
            };
            for s in 0..SIDES {
                let ang = (s as f32 / SIDES as f32) * std::f32::consts::TAU;
                let (sa, ca) = ang.sin_cos();
                let n = u_axis * ca + v_axis * sa;
                let p = center + n * radius;
                positions.push(p.to_array());
                normals.push(n.to_array());
                uvs.push([s as f32 / SIDES as f32, v_coord]);
            }
        }
        for s in 0..SIDES {
            let s_next = (s + 1) % SIDES;
            let i00 = base + s as u32;
            let i01 = base + s_next as u32;
            let i10 = base + (SIDES + s) as u32;
            let i11 = base + (SIDES + s_next) as u32;
            indices.extend_from_slice(&[i00, i10, i01, i01, i10, i11]);
        }
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

pub fn setup(
    mut commands: Commands,
    args: Res<crate::Args>,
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

    let dark = materials.add(StandardMaterial {
        base_color: Color::srgb(0.14, 0.15, 0.17),
        perceptual_roughness: 0.7,
        metallic: 0.25,
        ..default()
    });
    let prop = meshes.add(crate::models::tug_propeller());
    let tug_kind = args
        .lancement
        .tow
        .unwrap_or(fg_sim::fg_vol::tug::TugKind::Commodore180);
    let ac_tow = crate::ac3d::load_towplane_ac(tug_kind);
    if ac_tow.is_none() && args.lancement.tow.is_some() {
        eprintln!(
            "remorqueur {} : repli 3D [PROTOTYPE] procédural (NG-03, aucun remplacement silencieux par WT9)",
            tug_kind.name()
        );
    }

    commands
        .spawn((Transform::default(), Visibility::Hidden, TugRoot))
        .with_children(|p| {
            if let Some(ac) = ac_tow {
                p.spawn((
                    Mesh3d(meshes.add(ac.body)),
                    MeshMaterial3d(body.clone()),
                    Transform::default(),
                ));
                if let Some(trim_m) = ac.trim {
                    p.spawn((
                        Mesh3d(meshes.add(trim_m)),
                        MeshMaterial3d(accent),
                        Transform::default(),
                    ));
                }
                if let Some(dark_m) = ac.dark {
                    p.spawn((
                        Mesh3d(meshes.add(dark_m)),
                        MeshMaterial3d(dark),
                        Transform::default(),
                    ));
                }
                if let Some(canopy_m) = ac.canopy {
                    p.spawn((
                        Mesh3d(meshes.add(canopy_m)),
                        MeshMaterial3d(glass),
                        Transform::default(),
                    ));
                }
                p.spawn((
                    Mesh3d(prop),
                    MeshMaterial3d(body),
                    Transform::from_xyz(0.0, -0.04, -2.72),
                    TugProp,
                ));
            } else {
                // Repli procédural si le fichier `.ac` est absent.
                let fuselage = meshes.add(crate::models::tug_fuselage());
                let wing = meshes.add(crate::models::tug_wing());
                let tailplane = meshes.add(crate::models::tug_tailplane());
                let fin = meshes.add(crate::models::tug_fin());
                let canopy = meshes.add(crate::models::tug_canopy());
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
                    TugProp,
                ));
            }
        });

    let cable_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.25, 0.85, 0.25),
        perceptual_roughness: 0.72,
        metallic: 0.05,
        ..default()
    });
    let cable_mesh = meshes.add(build_cable_tube_mesh(
        &[Vec3::ZERO; TOW_NODES],
        None,
        Vec3::ZERO,
    ));
    commands.spawn((
        Mesh3d(cable_mesh),
        MeshMaterial3d(cable_mat),
        Transform::default(),
        Visibility::Hidden,
        CableTube,
    ));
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
    time: Res<Time>,
    clock: Res<Clock>,
    origin: Res<RenderOrigin>,
    mode: Res<crate::scene::CamMode>,
    mut tug: Query<
        (&mut Transform, &mut Visibility),
        (With<TugRoot>, Without<CableTube>, Without<TugProp>),
    >,
    mut props: Query<&mut Transform, (With<TugProp>, Without<TugRoot>, Without<CableTube>)>,
    mut tube: Query<
        (&Mesh3d, &MeshMaterial3d<StandardMaterial>, &mut Visibility),
        (With<CableTube>, Without<TugRoot>, Without<TugProp>),
    >,
    cams: Query<&GlobalTransform, With<Camera3d>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let _prof = crate::prof::scope("tow_view::update");
    for mut pt in &mut props {
        pt.rotate_z(time.delta_secs() * 32.0);
    }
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
        if let Ok((_, _, mut cvis)) = tube.single_mut() {
            *cvis = Visibility::Hidden;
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

    // Câble 3D tubulaire par segment avec garde anti-scintillement et rupture localisée (NG-15).
    let color = if cur.status == TowStatus::Attached {
        tension_color(cur.tension as f32, 6_000.0)
    } else {
        Color::srgb(0.55, 0.55, 0.55)
    };
    let mut nodes = [Vec3::ZERO; TOW_NODES];
    for i in 0..TOW_NODES {
        let p0 = to_render(prev.nodes[i], origin.0);
        let p1 = to_render(cur.nodes[i], origin.0);
        nodes[i] = p0.lerp(p1, a as f32);
    }
    let cam_pos = cams.iter().next().map_or(Vec3::ZERO, |g| g.translation());
    if let Ok((mesh_h, mat_h, mut cvis)) = tube.single_mut() {
        *cvis = Visibility::Visible;
        if let Some(m) = meshes.get_mut(&mesh_h.0).as_deref_mut() {
            *m = build_cable_tube_mesh(&nodes, cur.break_segment, cam_pos);
        }
        if let Some(mat) = materials.get_mut(&mat_h.0).as_deref_mut() {
            mat.base_color = color;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ng15_cable_3d_rayon_anti_scintillement_et_rupture_localisee() {
        assert!(cable_radius_at_distance(200.0) > cable_radius_at_distance(5.0));
        let nodes: Vec<Vec3> = (0..TOW_NODES)
            .map(|i| Vec3::new(0.0, 0.0, -(i as f32) * 3.5))
            .collect();
        let intact = build_cable_tube_mesh(&nodes, None, Vec3::ZERO);
        let broken = build_cable_tube_mesh(&nodes, Some(3), Vec3::ZERO);
        let idx_intact = intact.indices().expect("indices").len();
        let idx_broken = broken.indices().expect("indices").len();
        assert!(idx_intact > 0);
        assert!(idx_broken < idx_intact);
    }
}
