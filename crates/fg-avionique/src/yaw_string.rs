//! Modèle physique du fil de laine (NG-07) : vitesse air relative au point d'attache verrière
//! `v_rel = (v_cg - vent)_corps + ω × r_verrière`, filtrage du premier ordre, flottement aérodynamique
//! et butée de contact contre la verrière.

use glam::{DQuat, DVec3};

/// Paramètres géométriques et aérodynamiques du fil de laine monté sur la verrière.
#[derive(Clone, Copy, Debug)]
pub struct YawStringParams {
    /// Position du point d'attache par rapport au centre de gravité, en repère corps
    /// `(avant +X, droite +Y, bas +Z)` en mètres.
    pub mount_body: DVec3,
    /// Constante de temps aérodynamique (s) à vitesse de référence.
    pub tau_s: f64,
    /// Angle maximal de déviation contre la verrière (rad).
    pub max_deflection_rad: f64,
    /// Seuil minimal de vitesse air (m/s) en dessous duquel le fil retombe doucement.
    pub min_airspeed_ms: f64,
}

impl Default for YawStringParams {
    fn default() -> Self {
        Self {
            mount_body: DVec3::new(1.80, 0.0, -0.35),
            tau_s: 0.22,
            max_deflection_rad: 1.15,
            min_airspeed_ms: 0.5,
        }
    }
}

/// Vitesse air vue par le point d'attache verrière dans le repère corps `(avant +X, droite +Y, bas +Z)`.
///
/// Combine la vitesse relative au vent `(vel_world - wind_world)` tournée dans le repère corps et la
/// vitesse tangentielle de rotation `omega_body × mount_body` due au lacet/roulis/tangage.
pub fn relative_airflow_body(
    vel_world: DVec3,
    wind_world: DVec3,
    quat: DQuat,
    omega_body: DVec3,
    mount_body: DVec3,
) -> DVec3 {
    let v_cg_body = quat.conjugate() * (vel_world - wind_world);
    v_cg_body + omega_body.cross(mount_body)
}

/// Angle de dérapage local β (rad) au point d'attache verrière.
///
/// Positif lorsque le planeur dérape vers la droite (`v_body.y > 0`, vent relatif venant de la droite) ;
/// le fil s'oriente donc côté opposé (`-β`). Borné à `[-params.max_deflection_rad, +params.max_deflection_rad]`.
pub fn sideslip_at_canopy_rad(
    vel_world: DVec3,
    wind_world: DVec3,
    quat: DQuat,
    omega_body: DVec3,
    params: YawStringParams,
) -> f64 {
    if !vel_world.is_finite()
        || !wind_world.is_finite()
        || !omega_body.is_finite()
        || !quat.is_finite()
    {
        return 0.0;
    }
    let v_rel = relative_airflow_body(vel_world, wind_world, quat, omega_body, params.mount_body);
    let speed = v_rel.length();
    if speed < params.min_airspeed_ms {
        return 0.0;
    }
    let raw = v_rel.y.atan2(v_rel.x.max(1.0));
    let limit = params.max_deflection_rad.abs().max(0.05);
    raw.clamp(-limit, limit)
}

/// État filtré du fil de laine : inertie du brin, flottement borné et contact verrière.
#[derive(Clone, Copy, Debug)]
pub struct YawStringFilter {
    pub params: YawStringParams,
    filtered_beta: f64,
}

impl Default for YawStringFilter {
    fn default() -> Self {
        Self::new(YawStringParams::default())
    }
}

impl YawStringFilter {
    pub fn new(params: YawStringParams) -> Self {
        Self {
            params,
            filtered_beta: 0.0,
        }
    }

    pub fn filtered_beta(&self) -> f64 {
        self.filtered_beta
    }

    /// Avance l'état du fil de `dt` secondes et renvoie l'angle d'orientation du brin (rad) dans le
    /// repère verrière (positif vers la droite du pilote, négatif vers la gauche : `-β + flottement`).
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        vel_world: DVec3,
        wind_world: DVec3,
        quat: DQuat,
        omega_body: DVec3,
        alpha_rad: f64,
        elapsed_s: f64,
        dt: f64,
    ) -> f64 {
        let beta = sideslip_at_canopy_rad(vel_world, wind_world, quat, omega_body, self.params);
        let dt = if dt.is_finite() && dt > 0.0 { dt } else { 0.0 };
        let tau = self.params.tau_s.max(0.02);
        let k = 1.0 - libm::exp(-dt / tau);
        self.filtered_beta += (beta - self.filtered_beta) * k;

        let v_rel = relative_airflow_body(
            vel_world,
            wind_world,
            quat,
            omega_body,
            self.params.mount_body,
        );
        let speed = v_rel.length();
        let airflow_gain = (speed / 12.0).clamp(0.0, 1.0);
        let alpha_mag = if alpha_rad.is_finite() {
            alpha_rad.abs().min(0.6)
        } else {
            0.0
        };
        let t = if elapsed_s.is_finite() {
            elapsed_s
        } else {
            0.0
        };
        let flutter = 0.5
            * (libm::sin(t * 9.0) + libm::sin(t * 14.3 + 1.7))
            * airflow_gain
            * (0.025 + 0.22 * alpha_mag);

        let limit = self.params.max_deflection_rad.abs().max(0.05);
        (-self.filtered_beta + flutter).clamp(-limit, limit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fg_vol::rigid::RigidState;

    #[test]
    fn ng07_vent_traversier_sans_derapage_garde_le_fil_centre() {
        // Planeur orienté cap Est (+X) avec vent traversier plein Nord (+Y, 12 m/s),
        // animé d'une vitesse sol telle que sa vitesse air relative est purement axiale (+25 m/s sur +X).
        let q = RigidState::attitude(0.0, 0.0, 0.0);
        let wind = DVec3::new(0.0, 12.0, 0.0);
        let vel = DVec3::new(25.0, 0.0, 0.0) + wind;

        let beta = sideslip_at_canopy_rad(vel, wind, q, DVec3::ZERO, YawStringParams::default());
        assert!(beta.abs() < 1e-12, "dérapage attendu nul, lu={beta}");

        let mut filter = YawStringFilter::default();
        let mut out = 0.0;
        for i in 0..120 {
            out = filter.step(vel, wind, q, DVec3::ZERO, 0.0, i as f64 / 60.0, 1.0 / 60.0);
        }
        assert!(
            filter.filtered_beta().abs() < 1e-9,
            "filtre doit rester centré : {}",
            filter.filtered_beta()
        );
        assert!(
            out.abs() < 0.04,
            "angle total centré à faible incidence malgré 12 m/s de vent traversier : {out}"
        );
    }

    #[test]
    fn ng07_vent_nul_avec_derapage_devie_et_bute_sur_verriere() {
        // Vent nul, le planeur glisse vers la droite (v_y > 0 en repère corps = vent relatif vient de la droite) :
        // le brin part vers la gauche (-angle) et est borné par la verrière.
        let q = RigidState::attitude(0.0, 0.0, 0.0);
        // Pour heading=0, body +X = world +X, body +Y = world -Y (sud = droite quand on regarde vers l'est).
        // Donc déraper vers la droite (+Y corps) correspond à world vel.y < 0.
        let vel_right_slip = DVec3::new(25.0, -5.0, 0.0);
        let params = YawStringParams::default();
        let beta = sideslip_at_canopy_rad(vel_right_slip, DVec3::ZERO, q, DVec3::ZERO, params);
        assert!(
            beta > 0.15,
            "β doit être positif en glissade droite : {beta}"
        );

        let mut filter = YawStringFilter::default();
        let mut angle = 0.0;
        for i in 0..180 {
            angle = filter.step(
                vel_right_slip,
                DVec3::ZERO,
                q,
                DVec3::ZERO,
                0.08,
                i as f64 / 60.0,
                1.0 / 60.0,
            );
        }
        assert!(
            angle < -0.10,
            "le fil doit être dévié côté gauche (sous le vent) : {angle}"
        );

        // Glissade extrême : doit rester strictement borné par la butée verrière.
        let vel_extreme = DVec3::new(3.0, -30.0, 0.0);
        let beta_extreme = sideslip_at_canopy_rad(vel_extreme, DVec3::ZERO, q, DVec3::ZERO, params);
        assert!(
            (beta_extreme - params.max_deflection_rad).abs() < 1e-12,
            "butée verrière non respectée : {beta_extreme}"
        );
    }

    #[test]
    fn ng07_rotation_omega_et_valeurs_non_finies() {
        let q = RigidState::attitude(0.0, 0.0, 0.0);
        let params = YawStringParams::default();
        let vel = DVec3::new(25.0, 0.0, 0.0);
        // Taux de lacet positif (nez tourne vers la droite, ω_z > 0) devant le CG donne +v_y à l'avant.
        let beta = sideslip_at_canopy_rad(vel, DVec3::ZERO, q, DVec3::new(0.0, 0.0, 1.0), params);
        assert!(beta > 0.05, "ω × r doit contribuer : {beta}");

        assert_eq!(
            sideslip_at_canopy_rad(
                DVec3::NAN,
                DVec3::ZERO,
                q,
                DVec3::ZERO,
                YawStringParams::default()
            ),
            0.0
        );
    }
}
