//! Panne moteur du planeur motorisé (CA-08) : plus de carburant en montée, mât sorti, puis rentrée du mât et vol plané.
//!
//! Scénario : ASH 31 Mi, air calme, 600 m, mât sorti et moteur lancé, panne sèche à 20 s, ordre de rentrer le mât à 40 s. Le pilote est un
//! régulateur d'assiette dont la consigne dépend de l'écart à 28 m/s (un simple régulateur proportionnel sur la vitesse diverge en
//! phugoïde et finit par coincer le vérin du mât, rentré au-dessus de V_PO : mesuré, c'est un défaut du régulateur, pas du modèle).
//!
//! Seuils écrits d'après une première mesure (18/12/2026) : mât sorti moteur arrêté ≈ −1,27 m/s à 29,8 m/s ; mât rentré ≈ −0,55 m/s à
//! 30,6 m/s (finesse ≈ 55). Ces valeurs sont **mesurées sur le modèle, pas comparées à un manuel de vol** : le test vérifie la
//! cohérence (le vol continue, le mât se rentre, la traînée du mât sorti se voit) et non la fidélité à l'ASH 31 Mi réel.

use fg_atmo::Conditions;
use fg_base::DT;
use fg_sim::{Controls, Scenario, Sim, Status};
use fg_vol::powerplant::{EngineState, MastState};

const CIBLE_MS: f64 = 28.0;

fn commandes(t: f64, s: &fg_sim::Snapshot) -> Controls {
    let rentre = t >= 40.0;
    Controls {
        mast: if rentre { 0.0 } else { 1.0 },
        ignition: if rentre { 0.0 } else { 1.0 },
        throttle: if rentre { 0.0 } else { 1.0 },
        roll: (-2.0 * s.bank - 0.3 * s.omega.x).clamp(-1.0, 1.0),
        pitch: (4.0 * ((0.02 * (s.airspeed - CIBLE_MS)).clamp(-0.3, 0.3) - s.pitch)
            - 0.6 * s.omega.y)
            .clamp(-1.0, 1.0),
        ..Default::default()
    }
}

#[test]
fn apres_une_panne_seche_le_vol_continue_et_la_rentree_du_mat_rend_la_finesse() {
    let mut sc = Scenario::motoplaneur();
    sc.conditions = Conditions::air_calme();
    sc.start_agl = 600.0;
    let mut sim = Sim::new(sc);
    let (mut vz_sorti, mut n_sorti, mut vz_rentre, mut n_rentre) = (0.0, 0usize, 0.0, 0usize);
    let (mut v_sorti, mut v_rentre) = (0.0, 0.0);
    for i in 0..(140.0 / DT) as usize {
        let t = i as f64 * DT;
        if (t - 20.0).abs() < DT / 2.0 {
            sim.power.as_mut().expect("groupe motopropulseur").fuel_l = 0.02;
        }
        let s = sim.snapshot();
        sim.set_controls(commandes(t, &s));
        sim.step();
        let s = sim.snapshot();
        assert_eq!(
            s.status,
            Status::Flying,
            "le planeur vole encore à {t:.0} s"
        );
        if (36.0..46.0).contains(&t) {
            vz_sorti += s.vel.z;
            v_sorti += s.airspeed;
            n_sorti += 1;
        }
        if (100.0..140.0).contains(&t) {
            vz_rentre += s.vel.z;
            v_rentre += s.airspeed;
            n_rentre += 1;
        }
        if t > 25.0 {
            let p = s.power.expect("groupe motopropulseur");
            assert!(
                !matches!(p.engine, EngineState::Running),
                "moteur arrêté après la panne sèche, à {t:.0} s"
            );
            if t > 70.0 {
                assert_eq!(p.mast_state, MastState::Retracted, "mât rentré à {t:.0} s");
            }
        }
    }
    let (vz_sorti, v_sorti) = (vz_sorti / n_sorti as f64, v_sorti / n_sorti as f64);
    let (vz_rentre, v_rentre) = (vz_rentre / n_rentre as f64, v_rentre / n_rentre as f64);
    println!(
        "mât sorti : {vz_sorti:.2} m/s à {v_sorti:.1} m/s ; mât rentré : {vz_rentre:.2} m/s à {v_rentre:.1} m/s (finesse {:.0})",
        -v_rentre / vz_rentre
    );
    assert!(
        vz_rentre > -1.0,
        "mât rentré : chute {vz_rentre:.2} m/s (seuil −1,0)"
    );
    assert!(
        vz_sorti < 1.5 * vz_rentre,
        "la traînée du mât sorti doit se voir : {vz_sorti:.2} contre {vz_rentre:.2} m/s (au moins 1,5 fois)"
    );
}
