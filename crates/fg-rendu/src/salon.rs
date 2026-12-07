//! Mode Salon (NG-20), Aides modulaires runtime (NG-19) et Checklist Académie (NG-21).
//!
//! Fonctionnement 100 % hors-ligne : sessions courtes 3 à 8 min, micro-tutoriel 30 s et
//! réinitialisation opérateur rapide sans perturber les lois physiques du cœur.

use bevy::prelude::*;
use fg_sim::{
    difficulty::ModularAssists,
    training::{AcademyLesson, PreFlightChecklist},
};

#[derive(Resource, Clone, Copy, Debug)]
pub struct RuntimeAssists(pub ModularAssists);

impl Default for RuntimeAssists {
    fn default() -> Self {
        Self(ModularAssists::expert())
    }
}

#[derive(Resource, Clone, Debug)]
pub struct SalonMode {
    pub active: bool,
    /// Durée cible d'une session Salon, bornée entre 3 et 8 minutes (180..=480 s).
    pub duration_limit_s: f64,
    pub elapsed_s: f64,
}

impl Default for SalonMode {
    fn default() -> Self {
        Self {
            active: false,
            duration_limit_s: 300.0,
            elapsed_s: 0.0,
        }
    }
}

impl SalonMode {
    pub fn enabled(minutes_or_sec: Option<f64>) -> Self {
        let secs = minutes_or_sec.unwrap_or(300.0).clamp(180.0, 480.0);
        Self {
            active: true,
            duration_limit_s: secs,
            elapsed_s: 0.0,
        }
    }

    pub fn remaining_s(&self) -> f64 {
        (self.duration_limit_s - self.elapsed_s).max(0.0)
    }

    pub fn is_expired(&self) -> bool {
        self.active && self.elapsed_s >= self.duration_limit_s
    }

    pub fn reset(&mut self) {
        self.elapsed_s = 0.0;
    }

    /// Tutoriel actif sur les 30 premières secondes de la session Salon.
    pub fn tutorial_hint(&self, agl: f64, tow_attached: bool) -> &'static str {
        if !self.active {
            return "";
        }
        if self.is_expired() {
            return "Fin de session Salon · appuyez sur R pour relancer une session";
        }
        if self.elapsed_s < 10.0 {
            if tow_attached {
                "Tuto 1/3 · Manche doux : gardez le remorqueur juste au-dessus de l'horizon"
            } else {
                "Tuto 1/3 · Inclinez à 25° et suivez la bande verte pour prendre de la hauteur"
            }
        } else if self.elapsed_s < 20.0 {
            if tow_attached && agl > 250.0 {
                "Tuto 2/3 · Poignée jaune ou L pour larguer le câble en sécurité"
            } else {
                "Tuto 2/3 · Maintenez le fil de laine au centre et la vitesse ~95 km/h"
            }
        } else if self.elapsed_s < 30.0 {
            "Tuto 3/3 · Spiralez dans les ascendances affichées · R réinitialise la session"
        } else {
            "Session Salon active · R pour remise à zéro opérateur rapide"
        }
    }
}

#[derive(Resource, Clone, Debug, Default)]
pub struct AcademyState {
    pub checklist: PreFlightChecklist,
    pub lesson: Option<AcademyLesson>,
}

pub fn update_academy_and_salon(
    time: Res<Time>,
    clock: Res<crate::Clock>,
    stick: Res<crate::Stick>,
    inst: Option<Res<crate::Instruments>>,
    mut salon: ResMut<SalonMode>,
    mut academy: ResMut<AcademyState>,
) {
    if salon.active && !clock.paused {
        salon.elapsed_s += time.delta_secs_f64().min(0.25) * clock.speed;
    }
    let master_on = inst.as_ref().is_none_or(|i| i.0.bus.master_on);
    let qnh_touched = inst
        .as_ref()
        .is_some_and(|i| (i.0.altimeter.qnh_hpa - 1013.25).abs() > 0.2);
    let ctrl = fg_sim::Controls {
        roll: stick.roll,
        pitch: stick.pitch,
        airbrake: stick.brake,
        rudder: stick.rudder,
        release: stick.release,
        mast: stick.mast,
        ignition: stick.ignition,
        throttle: stick.throttle,
        flap: stick.flap,
        gear: 1.0 - stick.gear_up,
        dump_water: stick.dump,
        ..Default::default()
    };
    academy
        .checklist
        .update_from_state(&clock.cur, &ctrl, master_on, qnh_touched);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ng20_mode_salon_duree_bornee_et_tutoriel_30s() {
        let mut s = SalonMode::enabled(Some(60.0));
        assert_eq!(s.duration_limit_s, 180.0);
        assert!(s.tutorial_hint(100.0, true).contains("Tuto 1/3"));
        s.elapsed_s = 15.0;
        assert!(s.tutorial_hint(400.0, true).contains("Tuto 2/3"));
        s.elapsed_s = 25.0;
        assert!(s.tutorial_hint(400.0, false).contains("Tuto 3/3"));
        s.elapsed_s = 181.0;
        assert!(s.is_expired());
        s.reset();
        assert!(!s.is_expired());
        assert_eq!(s.elapsed_s, 0.0);
    }
}
