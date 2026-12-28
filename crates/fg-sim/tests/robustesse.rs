//! CA-08 : robustesse du cœur sur des scénarios longs. Un « pilote fou » pseudo-aléatoire (graine fixe, donc reproductible) mène
//! chaque appareil dans des conditions variées (air calme, belle journée, journée violente), au vol libre à 800 m, en vol libre
//! rasant (50 m), et au départ en remorquage depuis le sol. Il ne cherche pas à bien voler : il secoue toutes les commandes.
//!
//! À chaque pas on vérifie, sur l'état publié :
//! - rien de non fini (NaN, infini) ; quaternion normé ; masse plausible ;
//! - **pas de pénétration du sol** (hauteur sol ≥ −2 m) ;
//! - **énergie non aberrante** : la variation d'énergie spécifique (`g·z + v²/2`) par pas ne dépasse pas 3 000 W/kg, un seuil
//!   fixé *avant* la mesure : plus de 30 fois le gain d'un thermique de 10 m/s, plus que le remorquage à pleine traction ;
//! - vitesse sol < 150 m/s, facteur de charge fini et borné à ±30 ;
//! - `Crashed` est absorbant ; une destruction par impact survient près du sol ; une collision près du remorqueur ;
//! - **pas de largage fantôme** : sans action du pilote ni panne ni rupture, le câble reste attelé jusqu'à la hauteur de
//!   largage automatique.
//!
//! Limites : un pilote aléatoire ne couvre pas les manœuvres d'un vrai pilote ; le terrain est le terrain procédural d'essai ;
//! pas de vent de cisaillement extrême ni de panne autre que celle du remorqueur ; passer ce test ne prouve pas la fidélité,
//! seulement l'absence de ces défauts sur ces scénarios.

use fg_sim::fg_atmo::Conditions;
use fg_sim::fg_base::DT;
use fg_sim::{AirframeKind, Controls, Scenario, Sim, Status, TowSetup, TowStatus};
use std::fmt::Write as _;

/// Variation d'énergie spécifique maximale tolérée (W/kg), fixée avant la mesure.
const PUISSANCE_SPECIFIQUE_MAX: f64 = 3_000.0;
const G: f64 = 9.806_65;
const DUREE_S: f64 = 300.0;

/// Générateur xorshift64* : suite reproductible sans dépendance.
struct Hasard(u64);

impl Hasard {
    fn suivant(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let v = self.0.wrapping_mul(0x2545_F491_4F6C_DD1D);
        (v >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Valeur uniforme dans [−1, 1].
    fn signe(&mut self) -> f64 {
        2.0 * self.suivant() - 1.0
    }
}

/// Une consigne aléatoire, tirée une fois par seconde ; les commandes de configuration ne changent que rarement.
fn tirer(h: &mut Hasard, courantes: &Controls, remorque: bool) -> Controls {
    let mut c = *courantes;
    // Commandes de vol : extrêmes fréquents (un tiers du temps, plein débattement).
    let extreme = |h: &mut Hasard| {
        let v = h.signe();
        if h.suivant() < 0.33 {
            v.signum()
        } else {
            v * 0.5
        }
    };
    c.roll = extreme(h);
    c.pitch = extreme(h);
    c.rudder = extreme(h);
    c.airbrake = if h.suivant() < 0.3 { h.suivant() } else { 0.0 };
    // Configuration : on bascule rarement.
    if h.suivant() < 0.05 {
        c.flap = (h.signe() * 1.5).clamp(-1.0, 1.0).round();
    }
    if h.suivant() < 0.03 {
        c.gear = f64::from(h.suivant() < 0.5);
    }
    if h.suivant() < 0.04 {
        c.dump_water = f64::from(h.suivant() < 0.5);
    }
    if h.suivant() < 0.05 {
        c.mast = f64::from(h.suivant() < 0.5);
        c.ignition = f64::from(h.suivant() < 0.5);
        c.throttle = h.suivant();
    }
    // La poignée de largage reste tirée par le pilote seulement quand le scénario ne teste pas le largage fantôme.
    c.release = if remorque {
        0.0
    } else {
        f64::from(h.suivant() < 0.02)
    };
    c
}

/// Pilote automatique minimal : ailes à plat, vitesse tenue, cap tenu pendant le roulage, plus une perturbation aléatoire qui
/// change chaque seconde. Il garde le planeur en vol assez longtemps pour exercer le remorquage et son largage automatique.
fn stabiliser(s: &fg_sim::Snapshot, cap0: f64, perturbation: (f64, f64)) -> Controls {
    let ecart_cap = (cap0 - s.heading + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)
        - std::f64::consts::PI;
    Controls {
        roll: (-2.0 * s.bank - 0.3 * s.omega.x + perturbation.0).clamp(-1.0, 1.0),
        pitch: (0.06 * (s.airspeed - 30.0) + perturbation.1).clamp(-1.0, 1.0),
        rudder: if s.agl < 2.0 {
            (-2.0 * ecart_cap).clamp(-1.0, 1.0)
        } else {
            0.0
        },
        ..Controls::default()
    }
}

struct Resume {
    nom: String,
    pas: usize,
    statut: Status,
    echec: String,
    vitesse_max: f64,
    charge_min: f64,
    charge_max: f64,
    agl_min: f64,
    puissance_max: f64,
    /// Hauteur sol (m) au premier largage du câble, s'il a eu lieu.
    largage_agl: Option<f64>,
}

fn finis(vals: &[f64]) -> bool {
    vals.iter().all(|v| v.is_finite())
}

fn jouer(nom: &str, sc: Scenario, graine: u64, prudent: bool) -> Resume {
    let remorque = sc.tow.is_some();
    let release_agl = sc.tow.map(|t| t.release_agl);
    let mut sim = Sim::new(sc);
    let mut h = Hasard(graine | 1);
    let mut c = Controls::default();
    let mut r = Resume {
        nom: nom.to_owned(),
        pas: 0,
        statut: Status::Flying,
        echec: String::from("—"),
        vitesse_max: 0.0,
        charge_min: f64::MAX,
        charge_max: f64::MIN,
        agl_min: f64::MAX,
        puissance_max: 0.0,
        largage_agl: None,
    };
    let pas_par_seconde = (1.0 / DT).round() as usize;
    let mut precedent = sim.snapshot();
    let cap0 = precedent.heading;
    let mut perturbation = (0.0, 0.0);
    let mut ecrase = false;
    let mut detruit_apres_pas = None;
    for pas in 0..(DUREE_S / DT) as usize {
        if prudent {
            if pas % pas_par_seconde == 0 {
                perturbation = (0.15 * h.signe(), 0.1 * h.signe());
            }
            if pas % (pas_par_seconde / 10) == 0 {
                sim.set_controls(stabiliser(&precedent, cap0, perturbation));
            }
        } else if pas % pas_par_seconde == 0 {
            c = tirer(&mut h, &c, remorque);
            sim.set_controls(c);
        }
        sim.step();
        let s = sim.snapshot();
        r.pas = pas + 1;
        let ou = || format!("{nom} au pas {pas} (t = {:.1} s)", s.time);

        assert!(
            finis(&[
                s.pos.x,
                s.pos.y,
                s.pos.z,
                s.vel.x,
                s.vel.y,
                s.vel.z,
                s.omega.x,
                s.omega.y,
                s.omega.z,
                s.airspeed,
                s.alpha,
                s.load_factor,
                s.vario,
                s.te_vario,
                s.agl,
                s.mass_kg,
                s.quat.x,
                s.quat.y,
                s.quat.z,
                s.quat.w,
            ]),
            "valeur non finie : {} : {s:?}",
            ou()
        );
        assert!(
            (s.quat.length() - 1.0).abs() < 1e-6,
            "quaternion non normé ({}) : {}",
            s.quat.length(),
            ou()
        );
        assert!(
            (200.0..=900.0).contains(&s.mass_kg),
            "masse {} kg : {}",
            s.mass_kg,
            ou()
        );
        assert!(
            s.agl >= -2.0,
            "pénétration du sol de {:.2} m : {}",
            -s.agl,
            ou()
        );
        let vitesse = s.vel.length();
        assert!(vitesse < 150.0, "vitesse sol {vitesse:.0} m/s : {}", ou());
        assert!(
            s.load_factor.abs() <= 30.0,
            "facteur de charge {:.1} : {}",
            s.load_factor,
            ou()
        );

        let energie = |p: &fg_sim::Snapshot| G * p.pos.z + 0.5 * p.vel.length_squared();
        let puissance = (energie(&s) - energie(&precedent)) / DT;
        assert!(
            puissance <= PUISSANCE_SPECIFIQUE_MAX,
            "gain d'énergie de {puissance:.0} W/kg (max {PUISSANCE_SPECIFIQUE_MAX}) : {}",
            ou()
        );

        if precedent.status == Status::Crashed {
            assert_eq!(
                s.status,
                Status::Crashed,
                "Crashed doit être absorbant : {}",
                ou()
            );
        }
        if s.status == Status::Flying {
            assert!(
                s.failure.is_none(),
                "destruction signalée en vol : {}",
                ou()
            );
        }
        if s.failure.is_some() && !ecrase {
            ecrase = true;
            detruit_apres_pas = Some(pas);
            match s.failure {
                Some(fg_sim::fg_vol::rigid::Failure::Impact) => {
                    // Un bout d'aile peut toucher le sol bien avant le centre de gravité : demi-envergure (10,5 m pour
                    // l'ASH 31) + marge.
                    assert!(
                        precedent.agl < 12.0,
                        "impact à {:.1} m du sol : {}",
                        precedent.agl,
                        ou()
                    );
                }
                Some(fg_sim::fg_vol::rigid::Failure::Collision) => {
                    let tow = s.tow.expect("collision sans remorqueur");
                    let d = (tow.tug_pos - s.pos).length();
                    assert!(d < 40.0, "collision à {d:.0} m du remorqueur : {}", ou());
                }
                _ => {}
            }
        }

        // Largage fantôme : tant que le pilote n'a pas tiré, que le remorqueur n'est pas en panne et que la hauteur de largage
        // n'est pas atteinte, le câble reste attelé (ou se rompt : le faible maillon).
        if let (Some(t), Some(agl_largage)) = (s.tow, release_agl)
            && t.status == TowStatus::Released
            && !t.tug_failed
            && s.status == Status::Flying
        {
            assert!(
                s.agl >= agl_largage - 20.0,
                "largage fantôme à {:.0} m (auto à {agl_largage:.0} m) : {}",
                s.agl,
                ou()
            );
        }

        if r.largage_agl.is_none() && s.tow.is_some_and(|w| w.status == TowStatus::Released) {
            r.largage_agl = Some(s.agl);
        }
        r.vitesse_max = r.vitesse_max.max(vitesse);
        r.charge_min = r.charge_min.min(s.load_factor);
        r.charge_max = r.charge_max.max(s.load_factor);
        r.agl_min = r.agl_min.min(s.agl);
        r.puissance_max = r.puissance_max.max(puissance);
        r.statut = s.status;
        if let Some(f) = s.failure {
            r.echec = format!("{f:?} (pas {})", detruit_apres_pas.unwrap_or(pas));
        }
        precedent = s;
    }
    r
}

fn conditions(i: usize) -> (&'static str, Conditions) {
    match i {
        0 => ("air calme", Conditions::air_calme()),
        1 => ("belle journée", Conditions::belle_journee()),
        _ => (
            "journée violente",
            Conditions {
                zi: 3_200.0,
                wstar: 4.0,
                wind: (12.0, -6.0),
                trigger: 0.9,
                lcl: 2_800.0,
                turbulence: 2.0,
                // Ciel violent : orages, pluie et rafales.
                ciel: fg_sim::fg_atmo::ciel::Ciel {
                    t_sol: 32.0,
                    inversion: 0.3,
                    gradient: 7.5,
                    humidite: 0.7,
                    ..Default::default()
                },
            },
        ),
    }
}

fn scenarios() -> Vec<(String, Scenario)> {
    let mut v: Vec<(String, Scenario)> = Vec::new();
    for (afn, nom_cellule) in [
        (AirframeKind::Ask21, "ASK 21"),
        (AirframeKind::Ash31Mi, "ASH 31 Mi"),
    ] {
        for ic in 0..3 {
            let (nom_cond, cond) = conditions(ic);
            for (depart, nom_depart) in [
                (800.0, "vol libre 800 m"),
                (50.0, "vol libre 50 m"),
                (-1.0, "remorquage depuis le sol"),
            ] {
                let mut sc = Scenario::rigid();
                sc.airframe = afn;
                sc.conditions = cond;
                sc.seed = 1_000 + (ic as u64) * 10;
                if depart < 0.0 {
                    sc.start_agl = 0.5;
                    sc.tow = Some(TowSetup {
                        ground_start: true,
                        ..TowSetup::commodore()
                    });
                } else {
                    sc.start_agl = depart;
                }
                if afn == AirframeKind::Ash31Mi {
                    sc.powered = true;
                    sc.water_kg = 140.0;
                }
                v.push((format!("{nom_cellule} · {nom_cond} · {nom_depart}"), sc));
            }
        }
    }
    // Les autres versions : un vol libre chacune, avec leur eau et leur moteur quand elles en ont.
    for (n, afn) in AirframeKind::TOUTES.into_iter().enumerate().skip(2) {
        let (nom_cond, cond) = conditions(n % 3);
        let mut sc = Scenario::rigid();
        sc.airframe = afn;
        sc.conditions = cond;
        sc.seed = 2_000 + n as u64;
        sc.start_agl = 800.0;
        sc.powered = afn.capacites().a_moteur();
        sc.water_kg = afn.cellule().water_capacity;
        v.push((format!("{afn:?} · {nom_cond} · vol libre 800 m"), sc));
    }
    v
}

#[test]
fn le_pilote_fou_ne_casse_jamais_le_coeur() {
    let mut rapport = String::from(
        "# Robustesse du cœur sur scénarios longs (CA-08)\n\nPilote pseudo-aléatoire reproductible, 300 s simulées par scénario, 240 Hz. Vérifications à chaque pas : voir `crates/fg-sim/tests/robustesse.rs`.\n\n| Scénario | Statut final | Destruction | V max (km/h) | n min / max | Hauteur min (m) | Gain d'énergie max (W/kg) | Largage du câble (m) |\n|---|---|---|---|---|---|---|---|\n",
    );
    let mut largages_automatiques = 0;
    for (i, (nom, sc)) in scenarios().into_iter().enumerate() {
        for prudent in [false, true] {
            // Le pilote prudent ne sert qu'aux vols qui peuvent durer : pas au vol rasant de 50 m.
            if prudent && sc.tow.is_none() && sc.start_agl < 100.0 {
                continue;
            }
            let nom = format!(
                "{nom} · {}",
                if prudent {
                    "pilote stabilisé"
                } else {
                    "pilote fou"
                }
            );
            let r = jouer(&nom, sc, 0x9E37_79B9_7F4A_7C15 ^ (i as u64 * 7919), prudent);
            let _ = writeln!(
                rapport,
                "| {} | {:?} | {} | {:.0} | {:.1} / {:.1} | {:.1} | {:.0} | {} |",
                r.nom,
                r.statut,
                r.echec,
                r.vitesse_max * 3.6,
                r.charge_min,
                r.charge_max,
                r.agl_min,
                r.puissance_max,
                r.largage_agl
                    .map_or(String::from("—"), |a| format!("{a:.0}"))
            );
            assert!(r.pas > 0);
            largages_automatiques += usize::from(r.largage_agl.is_some() && prudent);
        }
    }
    rapport.push_str(concat!(
        "\n## Lecture\n\n",
        "- **Vérifié** : sur ces scénarios, aucune valeur non finie, aucun quaternion dénormé, aucune pénétration du sol de plus de 2 m, ",
        "aucun gain d'énergie spécifique au-delà de 3 000 W/kg par pas (seuil fixé avant la mesure ; maximum observé dans le tableau), ",
        "aucun largage fantôme, `Crashed` absorbant, destructions par impact près du sol et par collision près du remorqueur.\n",
        "- **Pilote fou** : secoue toutes les commandes ; il finit presque toujours détruit, ce qui est attendu. Il sert à mettre le cœur ",
        "sous contrainte, pas à mesurer quoi que ce soit de réaliste.\n",
        "- **Pilote stabilisé** : ailes à plat, vitesse 30 m/s, cap tenu au roulage, plus une perturbation aléatoire. C'est un ",
        "régulateur proportionnel très simple : plusieurs de ses vols finissent détruits (oscillation de vitesse après une rafale, ",
        "surtout sur l'ASH 31 chargé). **Ce n'est pas une mesure de la qualité de pilotage du simulateur**, seulement de sa robustesse numérique.\n",
        "- **Largage du câble** : renseigné quand le remorquage va jusqu'au largage automatique ; le test exige qu'au moins un vol y parvienne, ",
        "sinon le contrôle du largage fantôme ne serait pas exercé.\n",
        "- **Non couvert** : pannes autres que celle du remorqueur, cisaillement extrême, vol d'onde ou de pente, atterrissage en ",
        "campagne, réseau, 5 000 s de vol continu ; un seul terrain (procédural d'essai) ; aucune revue par un instructeur.\n",
        "- Les trajectoires dépendent de la plate-forme (libm) : ce tableau a été produit sous Windows ; le test, lui, n'asserte que ",
        "les invariants et non ces valeurs.\n",
    ));
    assert!(
        largages_automatiques > 0,
        "aucun remorquage n'est allé jusqu'au largage automatique : le contrôle du largage fantôme n'est pas exercé"
    );
    println!("{rapport}");
    if std::env::var_os("FG_ROBUSTESSE_ECRIRE").is_some() {
        std::fs::write(
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../docs/mesures/robustesse-coeur.md"
            ),
            &rapport,
        )
        .expect("écriture du rapport");
    }
}
