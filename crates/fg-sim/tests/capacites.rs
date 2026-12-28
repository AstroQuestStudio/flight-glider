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
fn chaque_appareil_vole_dans_sa_propre_cellule_avec_ses_capacites() {
    for a in sdk::flotte() {
        if a.cellule_simulee == "remorqueur" {
            continue;
        }
        let simulee = AirframeKind::pour_appareil(&a.id);
        assert_eq!(simulee.manifest_id(), a.id, "{}", a.id);
        assert_eq!(
            simulee.manifeste().1,
            a.configurations.par_defaut().id,
            "{}",
            a.id
        );
        assert_eq!(capacites_simulees(&a.id), &a.capacites, "{}", a.id);
    }
    assert_eq!(
        AirframeKind::pour_appareil("inconnu-xyz"),
        AirframeKind::Ash31Mi
    );
    assert!(!capacites_simulees("ask21").train_rentrant());
    assert!(!capacites_simulees("ask21").a_volets());
    assert!(!capacites_simulees("ask21").a_ballast_eau());
    assert!(capacites("inconnu-xyz").is_none());
}

/// Chaque cellule a son numéro de rejeu, son envergure publiée et une polaire qui redonne la finesse et la chute mini
/// de son manifeste (les deux cellules détaillées, ASH 31 Mi 21 m et ASK 21, sont calées dans leurs propres tests).
#[test]
fn chaque_version_a_la_geometrie_et_la_polaire_de_son_manifeste() {
    for k in AirframeKind::TOUTES {
        assert_eq!(AirframeKind::from_u8(k as u8), Some(k));
        let (id, config) = k.manifeste();
        let c = sdk::configurations(id)
            .and_then(|c| c.trouver(config))
            .unwrap_or_else(|| panic!("{id} : configuration {config} absente"));
        let f = k.cellule();
        assert!(
            (f.span - c.envergure_m.connue().unwrap()).abs() < 1e-9,
            "{k:?} : envergure"
        );
        if matches!(k, AirframeKind::Ash31Mi | AirframeKind::Ask21) {
            continue;
        }
        let finesse = 1.0 / (2.0 * (f.cd0 * f.k_induced).sqrt());
        if let (Some(publiee), Some(mini)) = (c.finesse_max.connue(), c.chute_mini_ms.connue()) {
            assert!(
                (finesse - publiee).abs() < 1e-6,
                "{k:?} : finesse {finesse}"
            );
            // Chute mini de la polaire parabolique : au CL = √(3·CD0/k), à la masse de la cellule.
            let cl = (3.0 * f.cd0 / f.k_induced).sqrt();
            let v = (2.0 * f.mass * 9.80665 / (1.225 * f.wing_area * cl)).sqrt();
            let chute = v * 4.0 * f.cd0 / cl;
            assert!((chute - mini).abs() < 0.005, "{k:?} : chute mini {chute}");
        } else {
            // Polaire introuvable : déduite de la même famille, donc moins bonne avec moins d'envergure.
            let grand = AirframeKind::pour_appareil(id).cellule();
            assert_eq!(f.cd0, grand.cd0, "{k:?}");
            let reference = 1.0 / (2.0 * (grand.cd0 * grand.k_induced).sqrt());
            assert!(
                finesse < reference,
                "{k:?} : finesse {finesse} / {reference}"
            );
        }
        // Une aile plate et un fuselage de planeur : le coefficient d'Oswald reste plausible.
        let e = 1.0 / (std::f64::consts::PI * f.span * f.span / f.wing_area * f.k_induced);
        assert!((0.55..=1.1).contains(&e), "{k:?} : Oswald {e}");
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
        ("ask21mi", false, false, false, true),
        ("dg500", true, true, true, false),
        ("dg500t", false, false, false, false),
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
