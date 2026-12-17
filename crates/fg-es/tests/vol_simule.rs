//! Vérifie le débrief sur un vol réellement produit par le simulateur : position (plan local → Lambert-93 → longitude et
//! latitude IGC → distance), altitude arrondie au mètre et arrondi des coordonnées au millième de minute ne doivent pas
//! fausser la finesse mesurée à partir de la seule trace.

use fg_es::{FeedSample, GeoAnchor, analyse, feed_fix, format_b};
use fg_sim::{Controls, Scenario, Sim, fg_atmo::Conditions, fg_base::DT};

#[test]
fn la_finesse_lue_dans_la_trace_igc_est_celle_du_vol_simule() {
    let sc = Scenario {
        start_agl: 1_500.0,
        conditions: Conditions::air_calme(),
        ..Scenario::rigid()
    };
    let mut sim = Sim::new(sc);
    let ancre = GeoAnchor::corbas();
    let mut texte = String::from("HFDTE211126\n");
    let (mut premier, mut dernier) = (None, None);
    let par_seconde = DT.recip().round() as usize;
    for i in 0..(300.0 / DT) as usize {
        // Pilote minimal : ailes à plat (un planeur sans pilote s'enroule en spirale, ce qui n'est pas ce qu'on mesure ici).
        let s = sim.snapshot();
        sim.set_controls(Controls {
            roll: (-1.5 * s.bank - 0.4 * s.omega.x).clamp(-1.0, 1.0),
            ..Controls::default()
        });
        sim.step();
        if i % par_seconde == 0 {
            let s = sim.snapshot();
            let fix = feed_fix(
                &ancre,
                &FeedSample {
                    time_s: 36_000.0 + s.time,
                    x: s.pos.x,
                    y: s.pos.y,
                    alt_m: s.pos.z,
                    vx: s.vel.x,
                    vy: s.vel.y,
                    vario: s.vario,
                    ias_ms: s.airspeed,
                    heading_deg: 0.0,
                },
            );
            texte.push_str(&format_b(&fix));
            texte.push('\n');
            premier.get_or_insert((s.pos, s.time));
            dernier = Some((s.pos, s.time));
        }
    }
    let ((p0, t0), (p1, t1)) = (premier.unwrap(), dernier.unwrap());
    let finesse_directe = (p1 - p0).truncate().length() / (p0.z - p1.z);
    assert!(
        p0.z - p1.z > 100.0,
        "le planeur doit descendre : {} m",
        p0.z - p1.z
    );

    let a = analyse::analyser(&analyse::lire_igc(&texte));
    assert!(a.montees.is_empty(), "{a:#?}");
    let f = a.finesse_transitions().expect("finesse de la trace");
    let ecart = (f - finesse_directe).abs() / finesse_directe;
    assert!(
        ecart < 0.03,
        "finesse lue dans l'IGC {f:.2} contre {finesse_directe:.2} dans la simulation ({:.1} %)",
        100.0 * ecart
    );
    assert!(
        (a.duree_s - (t1 - t0)).abs() < 5.0,
        "durée {} contre {}",
        a.duree_s,
        t1 - t0
    );
    println!("finesse simulation {finesse_directe:.2}, lue dans l'IGC {f:.2}");
}

/// Vol simulé avec thermiques : un pilote minimal vole droit, puis spirale (35° d'inclinaison) dès que le variomètre à
/// énergie totale dépasse +1 m/s, et sort de la spirale quand la montée tombe sous +0,3 m/s. Chaque ascendance détectée doit tomber sur un moment où le planeur
/// spirale réellement. Le pilote est rudimentaire (gains de 0,1 à 0,4 m/s mesurés) : ce test valide la détection, pas la qualité du pilotage.
#[test]
fn les_ascendances_detectees_sur_un_vol_simule_sont_de_vraies_spirales() {
    let sc = Scenario {
        start_agl: 1_200.0,
        conditions: Conditions::belle_journee(),
        ..Scenario::rigid()
    };
    let mut sim = Sim::new(sc);
    let ancre = GeoAnchor::corbas();
    let mut texte = String::from("HFDTE211126\n");
    let par_seconde = DT.recip().round() as usize;
    let (mut spirale, mut depuis_s) = (false, 0.0f64);
    let mut te_lisse = 0.0f64;
    // Vérité terrain : à chaque seconde, le planeur est-il réellement incliné de plus de 20° ?
    let mut incline: std::collections::HashMap<u32, bool> = Default::default();
    for i in 0..(1_500.0 / DT) as usize {
        let s = sim.snapshot();
        te_lisse += (s.te_vario - te_lisse) * DT / 3.0;
        depuis_s += DT;
        if !spirale && te_lisse > 1.0 {
            (spirale, depuis_s) = (true, 0.0);
        } else if spirale && depuis_s > 40.0 && te_lisse < 0.3 {
            (spirale, depuis_s) = (false, 0.0);
        }
        let bank_voulue = if spirale { 35f64.to_radians() } else { 0.0 };
        sim.set_controls(Controls {
            roll: (1.5 * (bank_voulue - s.bank) - 0.4 * s.omega.x).clamp(-1.0, 1.0),
            ..Controls::default()
        });
        sim.step();
        if i % par_seconde == 0 {
            let s = sim.snapshot();
            let fix = feed_fix(
                &ancre,
                &FeedSample {
                    time_s: 36_000.0 + s.time,
                    x: s.pos.x,
                    y: s.pos.y,
                    alt_m: s.pos.z,
                    vx: s.vel.x,
                    vy: s.vel.y,
                    vario: s.vario,
                    ias_ms: s.airspeed,
                    heading_deg: 0.0,
                },
            );
            incline.insert(fix.time_s, s.bank.abs() > 20f64.to_radians());
            texte.push_str(&format_b(&fix));
            texte.push('\n');
        }
        if s.status != fg_sim::fg_vol::Status::Flying {
            break;
        }
    }
    let a = analyse::analyser(&analyse::lire_igc(&texte));
    println!("{}", analyse::rapport(&a));
    // Les trajectoires du simulateur diffèrent d'une plate-forme à l'autre (libm) : selon la machine, le pilote rencontre ou
    // non un thermique. On n'exige donc pas d'ascendance ; la vérification est qu'aucune ascendance détectée n'est fausse
    // (contrôle de cohérence ci-dessous). Les cas où une ascendance doit être trouvée sont couverts par la trace synthétique.
    let secondes_inclinees = incline.values().filter(|&&b| b).count();
    let gain_en_spirale = a.montees.iter().map(|m| m.gain_m).sum::<f64>();
    println!(
        "{secondes_inclinees} s inclinées, {} ascendance(s), gain {gain_en_spirale:.0} m",
        a.montees.len()
    );
    assert!(
        a.montees
            .iter()
            .all(|m| m.taux_ms > 0.0 && m.duree_s >= 20.0)
    );
    // Chaque ascendance détectée tombe sur un moment où le planeur spirale vraiment (au moins 80 % de sa durée).
    for m in &a.montees {
        let secondes: Vec<u32> = (m.debut_s..m.debut_s + m.duree_s as u32).collect();
        let vraies = secondes
            .iter()
            .filter(|t| incline.get(t).copied().unwrap_or(false))
            .count();
        assert!(
            vraies as f64 >= 0.8 * secondes.len() as f64,
            "ascendance à {} s : seulement {vraies}/{} s réellement inclinées",
            m.debut_s,
            secondes.len()
        );
    }
}
