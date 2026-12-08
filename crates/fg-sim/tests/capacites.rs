//! CA-05 : le cœur refuse les commandes que l'appareil n'a pas (train fixe, pas de volets, pas de ballast).
//! Un test par type de la flotte ; l'ASK 21 et l'ASH 31 Mi sont aussi essayés en vol.

use fg_sim::fg_atmo::Conditions;
use fg_sim::fg_base::DT;
use fg_sim::fg_vol::sdk;
use fg_sim::{AirframeKind, Controls, Scenario, Sim, capacites, capacites_simulees};

fn vol(sim: &mut Sim, c: Controls, secondes: f64) {
    sim.set_controls(c);
    for _ in 0..(secondes / DT) as usize {
        sim.step();
    }
}

fn scenario(airframe: AirframeKind) -> Scenario {
    let mut sc = Scenario::rigid();
    sc.airframe = airframe;
    sc.conditions = Conditions::air_calme();
    sc
}

/// Commandes de configuration extrêmes : train rentré, volets d'atterrissage, vidange ouverte, moteur demandé.
fn tout_demander() -> Controls {
    Controls {
        gear: 0.0,
        flap: 1.0,
        dump_water: 1.0,
        mast: 1.0,
        ignition: 1.0,
        throttle: 1.0,
        ..Controls::default()
    }
}

#[test]
fn ask21_train_fixe_touche_t_sans_effet() {
    let mut sim = Sim::new(scenario(AirframeKind::Ask21));
    vol(&mut sim, tout_demander(), 20.0);
    let s = sim.snapshot();
    // Le train fixe reste sorti, les volets neutres, la masse inchangée (pas de ballast), aucun groupe moteur.
    assert_eq!(s.gear, 1.0, "le train fixe de l'ASK 21 ne se rentre pas");
    assert_eq!(s.flap, 0.0, "pas de volets sur l'ASK 21");
    assert!(s.power.is_none());
    let neuf = Sim::new(scenario(AirframeKind::Ask21)).snapshot();
    assert_eq!(s.mass_kg, neuf.mass_kg, "pas de ballast sur l'ASK 21");
}

#[test]
fn ask21_le_contact_ne_bascule_jamais_au_ventre_train_demande_rentre() {
    // Le contact au sol dépend du train du corps rigide : un train fixe doit rester sorti même si on le demande rentré.
    let mut sim = Sim::new(scenario(AirframeKind::Ask21));
    vol(&mut sim, tout_demander(), 5.0);
    assert_eq!(sim.rigid.as_ref().expect("corps rigide").gear, 1.0);
}

#[test]
fn ask21_en_vol_la_polaire_ne_depend_pas_de_la_commande_de_train_ni_de_volets() {
    let mut a = Sim::new(scenario(AirframeKind::Ask21));
    let mut b = Sim::new(scenario(AirframeKind::Ask21));
    vol(&mut a, Controls::default(), 30.0);
    vol(&mut b, tout_demander(), 30.0);
    let (sa, sb) = (a.snapshot(), b.snapshot());
    assert_eq!(
        sa.pos, sb.pos,
        "des commandes sans objet ne changent pas la trajectoire"
    );
    assert_eq!(sa.airspeed, sb.airspeed);
}

#[test]
fn ash31_train_rentrant_volets_et_ballast_acceptes() {
    let mut sc = scenario(AirframeKind::Ash31Mi);
    sc.water_kg = 100.0;
    let mut sim = Sim::new(sc);
    let avant = sim.snapshot().mass_kg;
    vol(&mut sim, tout_demander(), 5.0);
    let s = sim.snapshot();
    assert_eq!(s.gear, 0.0, "le train de l'ASH 31 Mi se rentre");
    assert_eq!(s.flap, 1.0, "l'ASH 31 Mi a des volets");
    assert!(
        s.mass_kg < avant,
        "la vidange du ballast de l'ASH 31 Mi fonctionne"
    );
}

#[test]
fn le_filtre_du_cœur_est_celui_du_sdk() {
    let c = tout_demander();
    let ask = AirframeKind::Ask21.capacites().filtrer_commandes(c);
    assert_eq!(
        (ask.gear, ask.flap, ask.dump_water, ask.mast),
        (1.0, 0.0, 0.0, 0.0)
    );
    let ash = AirframeKind::Ash31Mi.capacites().filtrer_commandes(c);
    assert_eq!((ash.gear, ash.flap, ash.dump_water), (0.0, 1.0, 1.0));
}

#[test]
fn les_prototypes_volent_en_cellule_ash31_et_en_heritent_les_capacites() {
    for id in ["dg101g", "asw20", "discus2c", "ash31"] {
        assert_eq!(
            AirframeKind::pour_appareil(id),
            AirframeKind::Ash31Mi,
            "{id}"
        );
        assert_eq!(
            capacites_simulees(id),
            AirframeKind::Ash31Mi.capacites(),
            "{id}"
        );
    }
    assert_eq!(AirframeKind::pour_appareil("ask21"), AirframeKind::Ask21);
    assert!(!capacites_simulees("ask21").train_rentrant());
    assert!(!capacites_simulees("ask21").a_volets());
    assert!(!capacites_simulees("ask21").a_ballast_eau());
    // Les capacités déclarées d'un appareil du SDK restent celles de l'appareil réel, pas celles de la cellule.
    assert!(capacites("ask21").is_some());
    assert!(capacites("inconnu-xyz").is_none());
}

#[test]
fn chaque_appareil_du_sdk_a_une_cellule_ou_un_repli_documente() {
    for a in sdk::flotte() {
        let simulee = AirframeKind::pour_appareil(&a.id);
        // Tout appareil vole dans l'une des deux cellules : jamais dans une cellule sans manifeste.
        assert!(sdk::appareil(simulee.manifest_id()).is_some(), "{}", a.id);
    }
}

/// Un test par type de la flotte : (identifiant, train rentrant, volets, ballast d'eau, moteur), d'après les sources
/// citées dans chaque manifeste (TCDS EASA ou constructeur). Le train fixe rend la touche T sans effet.
#[test]
fn chaque_type_de_la_flotte_a_les_capacites_de_sa_source() {
    let attendu = [
        ("ask21", false, false, false, false),
        ("ash31", true, true, true, true),
        ("asw20", true, true, true, false),
        ("dg101g", true, false, true, false),
        ("discus2c", true, false, true, false),
        ("dr400_180r", false, true, false, true),
    ];
    assert_eq!(
        sdk::flotte().len(),
        attendu.len(),
        "type de flotte non couvert"
    );
    for (id, train, volets, eau, moteur) in attendu {
        let c = capacites(id).unwrap_or_else(|| panic!("{id} absent du SDK"));
        assert_eq!(c.train_rentrant(), train, "{id} : train");
        assert_eq!(c.a_volets(), volets, "{id} : volets");
        assert_eq!(c.a_ballast_eau(), eau, "{id} : ballast d'eau");
        assert_eq!(c.a_moteur(), moteur, "{id} : moteur");
        // La touche T (train = 0) n'a d'effet que sur un train rentrant ; sinon le cœur le garde sorti.
        let filtre = c.filtrer_commandes(Controls {
            gear: 0.0,
            ..Controls::default()
        });
        assert_eq!(filtre.gear == 0.0, train, "{id} : effet de la touche T");
    }
}
