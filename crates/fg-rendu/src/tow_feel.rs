//! Tension du câble ressentie : en remorquage, le poste de pilotage vibre légèrement avec la tension du câble et sursaute
//! aux à-coups (câble qui se tend d'un coup, rafale derrière le remorqueur). Effet **visuel**, appliqué à la caméra du
//! pilote ; il n'agit pas sur le vol (la dynamique du câble est dans `fg-vol::cable`).
//!
//! **NON VÉRIFIÉ** : les amplitudes et fréquences sont choisies pour que l'effet soit lisible sans gêner, pas mesurées sur un
//! vrai remorquage. Le faible maillon est pris à 6 000 N d'après l'affichage de tension du HUD (`TENSION n N (x % du faible
//! maillon)`).

use bevy::prelude::*;

use crate::{Clock, scene::CamMode, scene::MainCamera};

/// Tension de rupture du faible maillon (N), celle de l'affichage du HUD.
pub const WEAK_LINK_N: f64 = 6_000.0;
/// Amplitude maximale de la vibration due à la tension (m) à la tension du faible maillon.
const HUM_MAX: f32 = 0.004;
/// Amplitude maximale du sursaut dû aux à-coups (m).
const JERK_MAX: f32 = 0.012;
/// Variation de tension (N/s) qui donne le sursaut maximal.
const JERK_FULL: f64 = 4_000.0;

/// État du ressenti : dernière tension et niveau de sursaut lissé.
#[derive(Resource, Default, Debug, Clone, Copy)]
pub struct TowFeel {
    prev: f64,
    jerk: f32,
    /// Phase du bourdonnement (rad).
    phase: f32,
}

impl TowFeel {
    /// Avance d'un pas `dt` avec la tension courante (N, 0 si pas de câble tendu) ; renvoie l'amplitude de vibration (m)
    /// due à la tension et celle du sursaut (m).
    pub fn update(&mut self, tension: f64, dt: f64) -> (f32, f32) {
        let tension = if tension.is_finite() {
            tension.clamp(0.0, 2.0 * WEAK_LINK_N)
        } else {
            0.0
        };
        let dt = dt.clamp(1e-4, 0.25);
        let rate = ((tension - self.prev) / dt).abs();
        self.prev = tension;
        // Le sursaut monte tout de suite et retombe en ≈ 0,25 s.
        let target = (rate / JERK_FULL).min(1.0) as f32;
        let decay = (-dt as f32 / 0.25).exp();
        self.jerk = target.max(self.jerk * decay);
        self.phase = (self.phase + 2.0 * std::f32::consts::PI * 11.0 * dt as f32)
            % (2.0 * std::f32::consts::PI);
        let hum = ((tension / WEAK_LINK_N).min(1.0) as f32).sqrt() * HUM_MAX;
        (hum, self.jerk * JERK_MAX)
    }

    /// Niveau de sursaut lissé (0 à 1), partagé avec le son du câble.
    pub fn jerk_level(&self) -> f32 {
        self.jerk
    }

    /// Décalage de la caméra (m) dans ses axes (droite, haut, avant) : somme de sinusoïdes incommensurables, donc sans
    /// rythme répétitif visible.
    pub fn offset(&self, hum: f32, jerk: f32, t: f32) -> Vec3 {
        let h = hum * self.phase.sin();
        Vec3::new(
            h + jerk * (t * 37.0).sin(),
            0.7 * h * (t * 1.3).cos() + jerk * (t * 29.0).cos(),
            0.3 * jerk * (t * 23.0).sin(),
        )
    }
}

/// Applique le ressenti à la caméra du pilote (vues cockpit, décor et poursuite) pendant un remorquage câble tendu.
pub fn apply(
    clock: Res<Clock>,
    time: Res<Time>,
    mode: Res<CamMode>,
    mut feel: ResMut<TowFeel>,
    mut cam: Query<&mut Transform, With<MainCamera>>,
) {
    let tension = match clock.cur.tow {
        Some(t) if matches!(t.status, fg_sim::TowStatus::Attached) => t.tension,
        _ => 0.0,
    };
    let (hum, jerk) = feel.update(tension, time.delta_secs_f64());
    if !matches!(
        *mode,
        CamMode::Cockpit | CamMode::Wool | CamMode::Scenery | CamMode::Chase
    ) || (hum + jerk) < 1e-6
    {
        return;
    }
    if let Ok(mut t) = cam.single_mut() {
        let local = feel.offset(hum, jerk, time.elapsed_secs());
        let shift = t.rotation * local;
        t.translation += shift;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sans_cable_tendu_il_n_y_a_rien_a_ressentir() {
        let mut f = TowFeel::default();
        for _ in 0..100 {
            assert_eq!(f.update(0.0, 0.016), (0.0, 0.0));
        }
    }

    #[test]
    fn la_vibration_croit_avec_la_tension_et_reste_bornee() {
        let level = |tension: f64| {
            let mut f = TowFeel::default();
            // Tension établie depuis longtemps : plus de sursaut.
            for _ in 0..400 {
                f.update(tension, 0.016);
            }
            f.update(tension, 0.016)
        };
        let (h1, j1) = level(500.0);
        let (h2, _) = level(3_000.0);
        let (h3, _) = level(6_000.0);
        let (h4, _) = level(60_000.0);
        assert!(h1 < h2 && h2 < h3, "{h1} {h2} {h3}");
        assert!((h3 - HUM_MAX).abs() < 1e-6 && (h4 - HUM_MAX).abs() < 1e-6);
        assert!(j1 < 1e-6, "tension stable : pas de sursaut ({j1})");
    }

    #[test]
    fn un_a_coup_donne_un_sursaut_qui_retombe() {
        let mut f = TowFeel::default();
        for _ in 0..100 {
            f.update(300.0, 0.016);
        }
        // Le câble se tend d'un coup : +3 000 N en un pas.
        let (_, j0) = f.update(3_300.0, 0.016);
        assert!(j0 > 0.9 * JERK_MAX, "{j0}");
        let mut last = j0;
        for _ in 0..80 {
            let (_, j) = f.update(3_300.0, 0.016);
            assert!(j <= last + 1e-9);
            last = j;
        }
        assert!(last < 0.05 * JERK_MAX, "{last}");
    }

    #[test]
    fn les_valeurs_folles_ne_cassent_rien() {
        let mut f = TowFeel::default();
        for v in [f64::NAN, f64::INFINITY, -5.0, 1.0e12] {
            let (h, j) = f.update(v, 0.0);
            assert!(h.is_finite() && j.is_finite() && h <= HUM_MAX + 1e-6 && j <= JERK_MAX + 1e-6);
        }
        let o = f.offset(HUM_MAX, JERK_MAX, 12.3);
        assert!(o.is_finite() && o.length() < 0.03, "{o:?}");
    }
}
