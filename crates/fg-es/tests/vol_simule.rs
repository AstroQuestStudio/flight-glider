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
