//! Sillage remorqueur, gradient de vent logarithmique et effet de sol (NG-23).
//!
//! Paramètres sourcés (littérature aérologique standard : rugosité prairie `z0 = 0.05 m`,
//! corde de Prandtl `(pi/4) * envergure` pour les tourbillons marginaux de l'avion remorqueur,
//! réduction de traînée induite de Wieselsberger / Hoerner près du sol).

use fg_base::DVec3;

/// Longueur de rugosité aérodynamique typique d'une piste en herbe / prairie (`0,05 m`).
pub const Z0_PRAIRIE_M: f64 = 0.05;

/// Échantillon de champ de sillage en un point donné.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WakeSample {
    /// Vitesse induite ajoutée au vecteur vent local `(est, nord, haut)` en m/s.
    pub wind_delta: DVec3,
}

/// Gradient logarithmique du vent près du sol (référence 1,0 à `10 m` AGL).
pub fn wind_gradient_factor(agl_m: f64) -> f64 {
    if !agl_m.is_finite() {
        return 1.0;
    }
    if agl_m >= 25.0 {
        return 1.0 + ((agl_m - 25.0) / 300.0).min(0.20);
    }
    let z = agl_m.max(0.25);
    let ref_ln = (10.0 / Z0_PRAIRIE_M).ln();
    ((z / Z0_PRAIRIE_M).ln() / ref_ln).clamp(0.35, 1.35)
}

/// Facteur de réduction de la traînée induite par effet de sol (`1.0` hors sol, `< 1.0` près de la piste).
/// Formule classique de Prandtl / McCormick : `(16 * (h/b)^2) / (1 + 16 * (h/b)^2)`.
pub fn ground_effect_factor(agl_m: f64, wingspan_m: f64) -> f64 {
    if !agl_m.is_finite() || !wingspan_m.is_finite() || wingspan_m <= 1.0 {
        return 1.0;
    }
    let h = agl_m.max(0.0);
    if h >= wingspan_m {
        return 1.0;
    }
    let ratio = h / wingspan_m;
    let k = 16.0 * ratio * ratio;
    (k / (1.0 + k)).clamp(0.32, 1.0)
}

/// Sillage combiné du remorqueur (souffle d'hélice axial + paire de tourbillons marginaux contrarotatifs)
/// au point `point` (repère monde +Z haut). Retourne nul devant ou très loin du remorqueur.
pub fn tug_wake_field(point: DVec3, tug_pos: DVec3, tug_vel: DVec3, tug_span_m: f64) -> WakeSample {
    let v = tug_vel.length();
    if v < 8.0 || tug_span_m <= 1.0 {
        return WakeSample::default();
    }
    let fwd = tug_vel / v;
    let rel = point - tug_pos;
    // Distance en aval (`d_back > 0` derrière le remorqueur).
    let d_back = -rel.dot(fwd);
    if d_back <= 1.5 || d_back > 180.0 {
        return WakeSample::default();
    }
    let horiz_fwd = DVec3::new(fwd.x, fwd.y, 0.0)
        .try_normalize()
        .unwrap_or(DVec3::X);
    let right = DVec3::new(horiz_fwd.y, -horiz_fwd.x, 0.0);
    let up = DVec3::Z;

    let lat = rel.dot(right);
    let vert = rel.dot(up);

    // 1. Souffle d'hélice turbulent dans l'axe derrière le capot (rayon ~1,4 m, décroissant avec distance).
    let core_r2 = (1.35 + 0.035 * d_back).powi(2);
    let r2_prop = lat * lat + vert * vert;
    let prop_decay = (-d_back / 55.0).exp();
    let prop_amp = 4.2 * prop_decay * (-r2_prop / core_r2).exp();
    let mut wind_delta = -fwd * prop_amp;

    // 2. Tourbillons marginaux aux quarts d'envergure `b' = (pi/4) * b` (cœur Burnham-Hallock).
    let b_half = (std::f64::consts::PI * 0.25) * 0.5 * tug_span_m;
    let rc2 = (0.38 + 0.018 * d_back).powi(2);
    let gamma = (3.8 / (v * 0.04 + 0.5)).clamp(1.2, 4.2) * (-d_back / 120.0).exp();

    for sign in [-1.0, 1.0] {
        let dl = lat - sign * b_half;
        let dv = vert;
        let r2 = dl * dl + dv * dv;
        let denom = r2 + rc2;
        // Vitesse tangentielle Burnham-Hallock : `w_z < 0` (descendant) entre les saumons, `> 0` à l'extérieur.
        let v_theta_over_r = (gamma / (2.0 * std::f64::consts::PI)) / denom;
        let w_z = sign * v_theta_over_r * dl;
        let w_lat = -sign * v_theta_over_r * dv;
        wind_delta += right * w_lat + up * w_z;
    }

    WakeSample { wind_delta }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ng23_gradient_vent_et_effet_de_sol() {
        assert!((wind_gradient_factor(10.0) - 1.0).abs() < 1e-9);
        assert!(wind_gradient_factor(0.5) < 0.85);
        assert!(wind_gradient_factor(150.0) > 1.0);

        assert_eq!(ground_effect_factor(25.0, 17.0), 1.0);
        let close = ground_effect_factor(1.2, 17.0);
        assert!((0.32..0.55).contains(&close));
    }

    #[test]
    fn ng23_sillage_remorqueur_descendant_entre_saumons_et_nul_devant() {
        let tug_pos = DVec3::new(100.0, 200.0, 500.0);
        let tug_vel = DVec3::new(30.0, 0.0, 0.0);
        let ahead = tug_wake_field(tug_pos + DVec3::new(15.0, 0.0, 0.0), tug_pos, tug_vel, 8.72);
        assert_eq!(ahead.wind_delta, DVec3::ZERO);

        let behind = tug_wake_field(tug_pos - DVec3::new(45.0, 0.0, 0.0), tug_pos, tug_vel, 8.72);
        assert!(
            behind.wind_delta.z < -0.1,
            "descente attendue dans l'axe sillage: {:?}",
            behind
        );
        assert!(
            behind.wind_delta.x < -0.2,
            "souffle hélice vers l'arrière attendu"
        );
    }
}
