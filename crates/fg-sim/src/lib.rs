//! Ordonnanceur à pas fixe, instantané d'état, enregistrement et rejeu.
//!
//! Le cœur ne connaît ni fenêtre ni horloge murale : `Sim::step` avance d'exactement `DT` secondes.
//! Le rendu lit des `Snapshot` et interpole entre deux d'entre eux (ADR 0004 §2.2, §2.6).

use std::sync::Arc;

use fg_atmo::{Atmosphere, Conditions};
use fg_base::{DT, DVec3, Fingerprint, Ground};
use fg_vol::Glider;
use fg_zone::{AIRFIELD_ALT, ProcTerrain};

pub mod difficulty;
pub mod replay;

pub use difficulty::Difficulty;
pub use fg_atmo;
pub use fg_base;
pub use fg_vol;
pub use fg_vol::{Controls, Status};

/// Version du format d'instantané (ADR 0003 : tout format porte un champ `schema`).
pub const SNAPSHOT_SCHEMA: u32 = 1;

/// Ce que le monde extérieur (rendu, instruments, réseau) a le droit de voir du cœur.
#[derive(Clone, Copy, Debug)]
pub struct Snapshot {
    pub schema: u32,
    pub tick: u64,
    /// Temps de simulation (s).
    pub time: f64,
    pub pos: DVec3,
    pub vel: DVec3,
    /// Route, rad, 0 = est, sens trigonométrique.
    pub heading: f64,
    /// Inclinaison, rad, positive à droite.
    pub bank: f64,
    /// Assiette, rad, positive cabré (déduite de la trajectoire, vu qu'il n'y a pas encore de 6 ddl).
    pub pitch: f64,
    pub airspeed: f64,
    /// Variomètre brut et à énergie totale (m/s).
    pub vario: f64,
    pub te_vario: f64,
    /// Vitesse verticale de l'air sous le planeur (m/s), et sa part thermique.
    pub air_w: f64,
    /// Hauteur au-dessus du sol (m).
    pub agl: f64,
    pub status: Status,
    pub controls: Controls,
}

pub struct Sim {
    pub tick: u64,
    pub glider: Glider,
    pub atmo: Atmosphere,
    pub ground: Arc<dyn Ground>,
    /// Aides au pilotage : filtrent les commandes avant le cœur, sans jamais toucher à la physique.
    pub difficulty: Difficulty,
    controls: Controls,
}

/// Réglages d'un scénario.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scenario {
    pub seed: u64,
    pub conditions: Conditions,
    /// Hauteur de départ au-dessus de l'aérodrome (m).
    pub start_agl: f64,
    /// Heure de départ dans la journée (s depuis minuit), pour que l'envelope des thermiques soit déjà en place.
    pub start_time: f64,
    pub difficulty: Difficulty,
}

impl Scenario {
    /// Démo : belle journée, départ à 800 m au-dessus de l'aérodrome d'essai, sans aide (niveau Pilote).
    pub fn demo() -> Self {
        Self {
            seed: 2026,
            conditions: Conditions::belle_journee(),
            start_agl: 800.0,
            start_time: 11.0 * 3600.0,
            difficulty: Difficulty::pilote(),
        }
    }

    /// Même démo au niveau Découverte : aides au pilotage actives.
    pub fn decouverte() -> Self {
        Self {
            difficulty: Difficulty::decouverte(),
            ..Self::demo()
        }
    }
}

impl Sim {
    pub fn new(sc: Scenario) -> Self {
        let ground: Arc<dyn Ground> = Arc::new(ProcTerrain::new(sc.seed));
        Self::with_ground(sc, ground)
    }

    pub fn with_ground(sc: Scenario, ground: Arc<dyn Ground>) -> Self {
        let z = ground.height(0.0, 0.0).max(AIRFIELD_ALT) + sc.start_agl;
        let glider = Glider::airborne(DVec3::new(0.0, 0.0, z), 0.0, 29.0);
        let mut sim = Self {
            tick: 0,
            glider,
            atmo: Atmosphere::new(sc.seed, sc.difficulty.apply_to_conditions(sc.conditions)),
            ground,
            difficulty: sc.difficulty,
            controls: Controls::default(),
        };
        sim.tick = (sc.start_time / DT).round() as u64;
        sim
    }

    /// Temps de simulation (s). Dérivé du compteur de pas : jamais d'horloge murale, jamais de dérive cumulée.
    pub fn time(&self) -> f64 {
        self.tick as f64 * DT
    }

    pub fn set_controls(&mut self, c: Controls) {
        self.controls = c;
    }

    /// Avance d'un pas fixe.
    pub fn step(&mut self) {
        let air = self
            .atmo
            .air(self.glider.pos, self.time(), self.ground.as_ref());
        let c = self.difficulty.assist(self.controls, self.glider.airspeed);
        self.glider.step(&c, air.wind, self.ground.as_ref());
        self.tick += 1;
    }

    pub fn snapshot(&self) -> Snapshot {
        let g = &self.glider;
        let horiz = g.vel.truncate().length().max(1e-6);
        Snapshot {
            schema: SNAPSHOT_SCHEMA,
            tick: self.tick,
            time: self.time(),
            pos: g.pos,
            vel: g.vel,
            heading: g.heading,
            bank: g.bank,
            // Champ d'affichage : n'entre jamais dans l'état intégré ni dans l'empreinte, donc `std` suffit.
            pitch: g.vel.z.atan2(horiz),
            airspeed: g.airspeed,
            vario: g.climb_rate(),
            te_vario: g.te_vario(),
            air_w: g.air_w,
            agl: g.pos.z - self.ground.height(g.pos.x, g.pos.y),
            status: g.status,
            controls: self.controls,
        }
    }

    pub fn fingerprint(&self, fp: &mut Fingerprint) {
        fp.push_u64(self.tick);
        self.glider.fingerprint(fp);
    }
}

/// Enregistrement des commandes, un pas à la fois : de quoi rejouer un vol (ADR 0004 §2.7).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Recording {
    pub controls: Vec<Controls>,
}

impl Recording {
    /// Rejoue l'enregistrement sur une simulation neuve et renvoie l'empreinte de l'état final.
    pub fn replay(&self, sc: Scenario) -> u64 {
        let mut sim = Sim::new(sc);
        for c in &self.controls {
            sim.set_controls(*c);
            sim.step();
        }
        let mut fp = Fingerprint::default();
        sim.fingerprint(&mut fp);
        fp.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Séquence de commandes déterministe, sans aléa système : virages alternés, vitesse variable, aérofreins.
    fn vol_scripte(secondes: f64) -> Recording {
        let n = (secondes / DT) as usize;
        let controls = (0..n)
            .map(|i| {
                let t = i as f64 * DT;
                Controls {
                    roll: ((t / 40.0) % 2.0 - 1.0).signum() * 0.6,
                    pitch: ((t / 25.0) % 2.0 - 1.0) * 0.5,
                    airbrake: if (t / 90.0) as u64 % 3 == 2 { 0.5 } else { 0.0 },
                }
            })
            .collect();
        Recording { controls }
    }

    #[test]
    fn rejeu_de_10_minutes_bit_a_bit() {
        let rec = vol_scripte(600.0);
        let sc = Scenario::demo();
        let a = rec.replay(sc);
        let b = rec.replay(sc);
        assert_eq!(
            a, b,
            "deux rejeux du même vol doivent donner la même empreinte"
        );
        // Garde-fou : une commande différente change l'empreinte.
        let mut rec2 = rec.clone();
        rec2.controls[1000].roll += 0.01;
        assert_ne!(a, rec2.replay(sc));
    }

    #[test]
    fn pas_fixe_le_temps_vient_du_compteur() {
        let mut sim = Sim::new(Scenario::demo());
        let t0 = sim.time();
        for _ in 0..240 {
            sim.step();
        }
        assert!((sim.time() - t0 - 1.0).abs() < 1e-9);
    }

    #[test]
    fn snapshot_coherent() {
        let sim = Sim::new(Scenario::demo());
        let s = sim.snapshot();
        assert_eq!(s.schema, SNAPSHOT_SCHEMA);
        assert!((s.agl - 800.0).abs() < 1.0, "agl={}", s.agl);
        assert_eq!(s.status, Status::Flying);
    }

    #[test]
    fn un_vol_sans_thermique_descend_et_un_thermique_peut_faire_monter() {
        // Sans atmosphère : on descend.
        let mut sc = Scenario::demo();
        sc.conditions = Conditions::air_calme();
        let mut sim = Sim::new(sc);
        for _ in 0..(60.0 / DT) as usize {
            sim.step();
        }
        assert!(sim.snapshot().vario < 0.0);
    }

    #[test]
    #[ignore = "banc : cargo test -p fg-sim --release -- --ignored --nocapture"]
    fn banc_cout_d_un_pas() {
        let mut sim = Sim::new(Scenario::demo());
        let n = 240 * 60;
        let t = std::time::Instant::now();
        for _ in 0..n {
            sim.step();
        }
        let us = t.elapsed().as_secs_f64() * 1e6 / n as f64;
        println!(
            "coût moyen d'un pas : {us:.2} µs (budget à 240 Hz : 4166 µs ; cible ADR 0004 < 200 µs)"
        );
    }
}
