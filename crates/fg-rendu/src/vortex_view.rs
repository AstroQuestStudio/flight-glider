//! Filets de condensation / vortex aux bouts d'aile sous facteur de charge élevé (`load_factor > 1,35 g` ou forte
//! inclinaison). Coût quasi nul en vol calme (tampon circulaire léger, tracé par gizmos).

use std::collections::VecDeque;

use bevy::prelude::*;
use fg_sim::fg_base::DVec3;

use crate::{Clock, RenderOrigin, scene::GliderRoot, to_render};

const MAX_POINTS: usize = 64;
const TRAIL_TTL_S: f32 = 1.6;
const HALF_SPAN_M: f32 = 10.5;

#[derive(Clone, Copy)]
struct TipSample {
    left: DVec3,
    right: DVec3,
    age: f32,
    strength: f32,
}

#[derive(Resource, Default)]
pub struct VortexTrail {
    samples: VecDeque<TipSample>,
    accum: f32,
}

pub fn should_emit(load_factor: f64, bank_rad: f64) -> f32 {
    let g_excess = ((load_factor.abs() - 1.35) / 1.2).clamp(0.0, 1.0) as f32;
    let bank_excess = ((bank_rad.abs() - 0.65) / 0.6).clamp(0.0, 1.0) as f32;
    g_excess.max(bank_excess * 0.7)
}

pub fn update(
    time: Res<Time>,
    clock: Res<Clock>,
    origin: Res<RenderOrigin>,
    glider: Query<&GlobalTransform, With<GliderRoot>>,
    mut trail: ResMut<VortexTrail>,
    mut gizmos: Gizmos,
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
        if trail.accum >= 0.03 {
            trail.accum = 0.0;
            let tf = gt.compute_transform();
            let wing_right = tf.rotation * Vec3::X * HALF_SPAN_M;
            let pos = clock.cur.pos;
            // Conversion rendu (+X est, +Y haut, -Z nord) -> local Lambert-93 (+X est, +Y nord, +Z haut).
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
        return;
    }
    for win in trail.samples.iter().collect::<Vec<_>>().windows(2) {
        let (a, b) = (win[0], win[1]);
        if (b.age - a.age).abs() > 0.12 {
            continue;
        }
        let fade = (1.0 - b.age / TRAIL_TTL_S).clamp(0.0, 1.0);
        let alpha = fade * fade * b.strength * 0.55;
        if alpha < 0.01 {
            continue;
        }
        let col = Color::srgba(0.95, 0.97, 1.0, alpha);
        gizmos.line(
            to_render(a.left, origin.0),
            to_render(b.left, origin.0),
            col,
        );
        gizmos.line(
            to_render(a.right, origin.0),
            to_render(b.right, origin.0),
            col,
        );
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
}
