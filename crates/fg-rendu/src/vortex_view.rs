//! Filets de condensation / vortex aux bouts d'aile sous facteur de charge élevé (`load_factor > 1,35 g` ou forte
//! inclinaison). Rendu par rubans 3D continus à fondu alpha sans allocation par image en vol calme (NG-31).

use std::collections::VecDeque;

use bevy::{
    asset::RenderAssetUsages,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use fg_sim::fg_base::DVec3;

use crate::{Clock, RenderOrigin, scene::GliderRoot, to_render};

const MAX_POINTS: usize = 64;
const TRAIL_TTL_S: f32 = 1.8;
const HALF_SPAN_M: f32 = 10.5;
const RIBBON_HALF_WIDTH_M: f32 = 0.085;

#[derive(Clone, Copy)]
pub struct TipSample {
    pub left: DVec3,
    pub right: DVec3,
    pub age: f32,
    pub strength: f32,
}

#[derive(Resource, Default)]
pub struct VortexTrail {
    pub samples: VecDeque<TipSample>,
    accum: f32,
    left_ent: Option<Entity>,
    right_ent: Option<Entity>,
    left_mesh: Handle<Mesh>,
    right_mesh: Handle<Mesh>,
}

pub fn should_emit(load_factor: f64, bank_rad: f64) -> f32 {
    let g_excess = ((load_factor.abs() - 1.35) / 1.2).clamp(0.0, 1.0) as f32;
    let bank_excess = ((bank_rad.abs() - 0.65) / 0.6).clamp(0.0, 1.0) as f32;
    g_excess.max(bank_excess * 0.7)
}

/// Construit le maillage ruban lissé d'un bout d'aile (bande de triangles avec dégradé alpha vers la queue).
pub fn build_ribbon_mesh(
    samples: &VecDeque<TipSample>,
    left_side: bool,
    origin: DVec3,
    half_width_m: f32,
) -> Option<Mesh> {
    if samples.len() < 2 {
        return None;
    }
    let n = samples.len();
    let mut positions = Vec::with_capacity(n * 2);
    let mut normals = Vec::with_capacity(n * 2);
    let mut colors = Vec::with_capacity(n * 2);
    let mut indices = Vec::with_capacity((n - 1) * 6);

    for (i, s) in samples.iter().enumerate() {
        let p_cur = to_render(if left_side { s.left } else { s.right }, origin);
        let p_next = if i + 1 < n {
            to_render(
                if left_side {
                    samples[i + 1].left
                } else {
                    samples[i + 1].right
                },
                origin,
            )
        } else {
            p_cur
        };
        let p_prev = if i > 0 {
            to_render(
                if left_side {
                    samples[i - 1].left
                } else {
                    samples[i - 1].right
                },
                origin,
            )
        } else {
            p_cur
        };
        let tangent = (p_next - p_prev).try_normalize().unwrap_or(Vec3::Z);
        let side = tangent.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);

        let life = (1.0 - s.age / TRAIL_TTL_S).clamp(0.0, 1.0);
        // Effilement doux en pointe au tout début et en queue de traînée.
        let tip_ramp = ((i as f32 + 1.0) / 3.0).clamp(0.0, 1.0);
        let w = half_width_m * (0.28 + 0.72 * life) * tip_ramp;
        let break_gap = if i + 1 < n && (samples[i + 1].age - s.age).abs() > 0.14 {
            0.0
        } else {
            1.0
        };
        let alpha = life * life * s.strength * 0.46 * break_gap;

        positions.push((p_cur - side * w).to_array());
        positions.push((p_cur + side * w).to_array());
        normals.push([0.0, 1.0, 0.0]);
        normals.push([0.0, 1.0, 0.0]);
        colors.push([0.96, 0.98, 1.0, alpha]);
        colors.push([0.96, 0.98, 1.0, alpha]);
    }

    for i in 0..(n - 1) {
        if (samples[i + 1].age - samples[i].age).abs() > 0.14 {
            continue;
        }
        let b = (i * 2) as u32;
        indices.extend_from_slice(&[b, b + 1, b + 2, b + 1, b + 3, b + 2]);
    }
    if indices.is_empty() {
        return None;
    }

    Some(
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices)),
    )
}

fn ensure_ribbon_entities(
    commands: &mut Commands,
    trail: &mut VortexTrail,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    if trail.left_ent.is_some() {
        return;
    }
    let mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        double_sided: true,
        ..default()
    });
    let dummy = || {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
        )
    };
    trail.left_mesh = meshes.add(dummy());
    trail.right_mesh = meshes.add(dummy());
    trail.left_ent = Some(
        commands
            .spawn((
                Mesh3d(trail.left_mesh.clone()),
                MeshMaterial3d(mat.clone()),
                Visibility::Hidden,
                NotShadowCaster,
            ))
            .id(),
    );
    trail.right_ent = Some(
        commands
            .spawn((
                Mesh3d(trail.right_mesh.clone()),
                MeshMaterial3d(mat),
                Visibility::Hidden,
                NotShadowCaster,
            ))
            .id(),
    );
}

pub fn update(
    mut commands: Commands,
    time: Res<Time>,
    clock: Res<Clock>,
    origin: Res<RenderOrigin>,
    glider: Query<&GlobalTransform, With<GliderRoot>>,
    mut trail: ResMut<VortexTrail>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut vis_q: Query<&mut Visibility>,
) {
    let dt = time.delta_secs();
    for s in &mut trail.samples {
        s.age += dt;
    }
    while trail.samples.front().is_some_and(|s| s.age > TRAIL_TTL_S) {
        trail.samples.pop_front();
    }

    let strength = should_emit(clock.cur.load_factor, clock.cur.bank);
    if strength > 0.02
        && !clock.paused
        && let Ok(gt) = glider.single()
    {
        trail.accum += dt;
        if trail.accum >= 0.025 {
            trail.accum = 0.0;
            let tf = gt.compute_transform();
            let wing_right = tf.rotation * Vec3::X * HALF_SPAN_M;
            let pos = clock.cur.pos;
            let to_local = |v: Vec3| DVec3::new(f64::from(v.x), f64::from(-v.z), f64::from(v.y));
            trail.samples.push_back(TipSample {
                left: pos - to_local(wing_right),
                right: pos + to_local(wing_right),
                age: 0.0,
                strength,
            });
            while trail.samples.len() > MAX_POINTS {
                trail.samples.pop_front();
            }
        }
    }

    if trail.samples.len() < 2 {
        for ent in [trail.left_ent, trail.right_ent].into_iter().flatten() {
            if let Ok(mut v) = vis_q.get_mut(ent) {
                *v = Visibility::Hidden;
            }
        }
        return;
    }

    ensure_ribbon_entities(&mut commands, &mut trail, &mut meshes, &mut materials);

    for (left_side, ent, handle) in [
        (true, trail.left_ent, trail.left_mesh.clone()),
        (false, trail.right_ent, trail.right_mesh.clone()),
    ] {
        let Some(ent) = ent else { continue };
        match build_ribbon_mesh(&trail.samples, left_side, origin.0, RIBBON_HALF_WIDTH_M) {
            Some(new_mesh) => {
                if let Some(mut m) = meshes.get_mut(&handle) {
                    *m = new_mesh;
                }
                if let Ok(mut v) = vis_q.get_mut(ent) {
                    *v = Visibility::Visible;
                }
            }
            None => {
                if let Ok(mut v) = vis_q.get_mut(ent) {
                    *v = Visibility::Hidden;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vortex_inactif_en_vol_calme_et_actif_sous_facteur_de_charge() {
        assert_eq!(should_emit(1.0, 0.0), 0.0);
        assert!(should_emit(2.2, 0.0) > 0.5);
        assert!(should_emit(1.0, 1.0) > 0.3);
    }

    #[test]
    fn ng31_ruban_vortex_maillage_valide_et_fondu_alpha() {
        let mut q = VecDeque::new();
        for i in 0..8 {
            q.push_back(TipSample {
                left: DVec3::new(0.0, i as f64 * 4.0, 500.0),
                right: DVec3::new(20.0, i as f64 * 4.0, 500.0),
                age: (7 - i) as f32 * 0.05,
                strength: 0.9,
            });
        }
        let mesh = build_ribbon_mesh(&q, true, DVec3::ZERO, RIBBON_HALF_WIDTH_M).unwrap();
        assert_eq!(mesh.count_vertices(), 16);
        let Some(bevy::mesh::VertexAttributeValues::Float32x4(cols)) =
            mesh.attribute(Mesh::ATTRIBUTE_COLOR)
        else {
            panic!("couleurs ruban manquantes");
        };
        assert!(cols[14][3] > cols[2][3]);
        assert!(cols[14][3] <= 0.5 && cols[2][3] >= 0.0);
    }
}
