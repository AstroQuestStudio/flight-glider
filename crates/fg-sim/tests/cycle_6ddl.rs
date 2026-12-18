//! CA-06 : le cycle d'attelage complet au sol (NG-08) avec le remorqueur à 6 degrés de liberté (NG-14), pour chaque remorqueur
//! de la flotte (`TugKind::ALL`). Le cycle est exécuté de bout en bout (parking, mise en place, câble libre, vérification du
//! crochet, reprise du mou, roulage, montée, largage, séparation, retour) avec l'autopilote de remorquage, et on vérifie :
//! - que toutes les phases sont atteintes dans l'ordre, sans interruption ni rupture ;
//! - rien de non fini, pas de pénétration du sol, pas de crash du planeur ;
//! - la tension du câble reste sous le faible maillon ;
//! - le rejeu est exact bit à bit.
//!
//! Le test `mesure_de_la_montee_3ddl_contre_6ddl` (ignoré par défaut, `--ignored --nocapture`) mesure en plus le temps pour
//! atteindre 60 m, qui n'est PAS le même dans les deux modèles (voir son commentaire).
//!
//! Limites : air calme, terrain d'essai, autopilote (pas un pilote humain) ; passer ce test ne dit pas que le modèle 6 DDL du
//! remorqueur est fidèle, seulement qu'il ne rend pas le cycle instable sur ce scénario.

use fg_sim::fg_atmo::Conditions;
use fg_sim::fg_vol::tug::TugKind;
use fg_sim::replay::Replay;
use fg_sim::tow::autopilot;
use fg_sim::{Controls, Recording, Scenario, Sim, Status, TowPhase, TowSetup};

/// Hauteur de largage (m) et temps maximal de montée avant d'abandonner (s).
const HAUTEUR_LARGAGE_M: f64 = 60.0;
const MONTEE_MAX_S: f64 = 240.0;

struct Cycle {
    sim: Sim,
    rec: Recording,
    sc: Scenario,
    phases: Vec<TowPhase>,
    tension_max: f64,
    /// Instants (s depuis le départ) où la phase `Climb` commence et où le planeur passe 20 m ; pour les mesures.
    t_envol: Option<f64>,
    t_20_m: Option<f64>,
}

impl Cycle {
    fn nouveau(tug: TugKind, tug_6dof: bool) -> Self {
        let mut sc = Scenario::remorque_sol_complet();
        sc.conditions = Conditions::air_calme();
        sc.tow = Some(TowSetup {
            tug,
            tug_6dof,
            ground_start: true,
            ground_cycle: true,
            ..TowSetup::commodore()
        });
        Self {
            sim: Sim::new(sc),
            rec: Recording::default(),
            sc,
            phases: Vec::new(),
            tension_max: 0.0,
            t_envol: None,
            t_20_m: None,
        }
    }

    fn phase(&self) -> Option<TowPhase> {
        self.sim.snapshot().tow.map(|t| t.phase)
    }

    /// Un pas de simulation avec les invariants vérifiés sur l'état publié.
    fn pas(&mut self, c: Controls) {
        self.rec.controls.push(c);
        self.sim.set_controls(c);
        self.sim.step();
        let s = self.sim.snapshot();
        assert!(
            s.pos.is_finite() && s.vel.is_finite() && s.airspeed.is_finite(),
            "état non fini à t = {:.1} s",
            s.time
        );
        assert!(
            s.agl > -2.0,
            "pénétration du sol : {} m à t = {:.1} s",
            s.agl,
            s.time
        );
        assert!(
            !matches!(s.status, Status::Crashed),
            "planeur détruit à t = {:.1} s, phase {:?}, cause {:?}, hauteur {:.1} m, n = {:.1}",
            s.time,
            s.tow.map(|t| t.phase),
            s.failure,
            s.agl,
            s.load_factor
        );
        if let Some(t) = s.tow {
            assert!(t.tension.is_finite());
            self.tension_max = self.tension_max.max(t.tension);
            if self.phases.last().copied() != Some(t.phase) {
                self.phases.push(t.phase);
            }
        }
    }

    /// Parking -> mise en place -> attache -> reprise du mou -> ordre de départ. Renvoie l'instant du départ (s).
    fn jusqu_au_depart(&mut self) -> f64 {
        for _ in 0..(240 * 20) {
            self.pas(Controls::default());
            if self.phase() == Some(TowPhase::CableFree) {
                break;
            }
        }
        let pret = Controls {
            tow_ready: 1.0,
            ..Controls::default()
        };
        self.pas(pret);
        for _ in 0..(240 * 25) {
            self.pas(Controls::default());
            if self.phase() == Some(TowPhase::ReadyForTakeoff) {
                break;
            }
        }
        self.pas(pret);
        self.sim.snapshot().time
    }

    /// Départ puis montée jusqu'à `HAUTEUR_LARGAGE_M`. Renvoie le temps de montée depuis le départ (s), ou `None` si la
    /// hauteur n'est pas atteinte en `MONTEE_MAX_S`.
    fn jusqu_au_largage(&mut self) -> Option<f64> {
        let t_depart = self.jusqu_au_depart();
        for _ in 0..(240.0 * MONTEE_MAX_S) as usize {
            let snap = self.sim.snapshot();
            let mut c = autopilot(&snap);
            c.release = 0.0;
            self.pas(c);
            let ecoule = self.sim.snapshot().time - t_depart;
            if self.t_envol.is_none() && snap.tow.is_some_and(|t| t.phase == TowPhase::Climb) {
                self.t_envol = Some(ecoule);
            }
            if self.t_20_m.is_none() && snap.agl > 20.0 {
                self.t_20_m = Some(ecoule);
            }
            if snap.tow.is_some_and(|t| t.phase == TowPhase::Climb) && snap.agl > HAUTEUR_LARGAGE_M
            {
                return Some(self.sim.snapshot().time - t_depart);
            }
        }
        None
    }

    /// Largage -> séparation -> retour du remorqueur.
    fn apres_largage(&mut self) {
        self.pas(Controls {
            release: 1.0,
            ..Controls::default()
        });
        for _ in 0..(240 * 20) {
            self.pas(Controls::default());
            if self.phase() == Some(TowPhase::TugReturn) {
                break;
            }
        }
    }
}

fn verifier(tug: TugKind) {
    let mut c = Cycle::nouveau(tug, true);
    let montee = c.jusqu_au_largage();
    assert!(
        montee.is_some(),
        "{tug:?} : {HAUTEUR_LARGAGE_M} m non atteints en {MONTEE_MAX_S} s ; un largage plus bas ne testerait plus la même chose"
    );
    c.apres_largage();
    let attendues = [
        TowPhase::Parking,
        TowPhase::TugTaxi,
        TowPhase::CableFree,
        TowPhase::HookCheck,
        TowPhase::SlackTakeup,
        TowPhase::ReadyForTakeoff,
        TowPhase::TakeoffRoll,
        TowPhase::Climb,
        TowPhase::Released,
        TowPhase::Separation,
        TowPhase::TugReturn,
    ];
    let mut reste = c.phases.iter();
    for p in attendues {
        assert!(
            reste.any(|v| *v == p),
            "{tug:?} : phase {p:?} manquante ou hors ordre dans {:?}",
            c.phases
        );
    }
    let faible_maillon = c.sc.tow.as_ref().unwrap().weak_link_n;
    assert!(
        c.tension_max < faible_maillon,
        "{tug:?} : tension max {:.0} N au-dessus du faible maillon {faible_maillon:.0} N",
        c.tension_max
    );
    let replay = Replay::record(c.sc, c.rec);
    let relu = Replay::from_bytes(&replay.to_bytes()).expect("FGR1 valide");
    assert!(
        relu.verify(),
        "{tug:?} : rejeu du cycle avec 6 DDL non déterministe"
    );
}

#[test]
fn le_cycle_complet_tient_avec_chaque_remorqueur_de_la_flotte_en_6ddl() {
    // Avant la correction du crochet, le WT9 Dynamic cassait le câble à la bascule sol -> vol : le crochet du modèle simple
    // (codé en dur) différait de 0,3 m de celui de son profil 6 DDL ; seul le Commodore, dont les deux valeurs coïncidaient,
    // passait. Avant la correction de la portance, de la vitesse et du tangage, le Commodore 150 n'atteignait pas 60 m en
    // 240 s. Chaque type est essayé : la liste vient de `TugKind::ALL`, un type ajouté plus tard l'est aussi.
    for tug in TugKind::ALL {
        verifier(tug);
    }
}

#[test]
#[ignore = "mesure, pas une vérification : temps de montée à 60 m, 3 DDL contre 6 DDL"]
fn mesure_de_la_montee_3ddl_contre_6ddl() {
    // Le modèle simple est recalé sur des montées publiées ; le 6 DDL ne l'est pas. Une ligne par remorqueur : durée jusqu'à
    // 60 m, durée du roulage (jusqu'à la phase `Climb`) et taux de montée moyen entre 20 et 60 m.
    for tug in TugKind::ALL {
        let mut sortie = Vec::new();
        for six in [false, true] {
            let mut c = Cycle::nouveau(tug, six);
            let t60 = c.jusqu_au_largage();
            let taux = match (t60, c.t_20_m) {
                (Some(t60), Some(t20)) if t60 > t20 => format!("{:.2}", 40.0 / (t60 - t20)),
                _ => "n/d".to_string(),
            };
            let roulage = c
                .t_envol
                .map_or_else(|| "n/d".to_string(), |v| format!("{v:.0}"));
            let t60 = t60.map_or_else(|| format!("> {MONTEE_MAX_S:.0}"), |v| format!("{v:.0}"));
            sortie.push(format!(
                "{t60} s (roulage {roulage} s, montée 20-60 m {taux} m/s)"
            ));
        }
        println!("MESURE {tug:?} : 3 DDL {} | 6 DDL {}", sortie[0], sortie[1]);
    }
}
