//! Tests d'intégration de la formation au remorquage : un par scénario, sans fenêtre.
//! Le planeur est piloté par `tow::autopilot`, le remorqueur par ses commandes par défaut (ou celles du test).

use fg_sim::training::*;
use fg_sim::{Controls, Sim, Snapshot, tow};

fn aucun(_: f64, _: &Snapshot, _: &mut Controls) {}

/// Virage brutal : `tug_turn` à fond, inversé toutes les secondes.
fn brutal(t: f64, _: &Snapshot, c: &mut Controls) {
    c.tug_turn = if (t as u64).is_multiple_of(2) {
        1.0
    } else {
        -1.0
    };
}

/// Vérifie les invariants communs à tout rapport.
fn controle_commun(r: &TowReport) {
    assert!(
        (0.0..=100.0).contains(&r.note),
        "note hors de [0, 100] : {}",
        r.note
    );
    assert!(!r.remarques.is_empty(), "au moins une remarque");
    assert!(r.avertissement.contains("pas une évaluation officielle"));
    assert!(r.texte().contains("pas une évaluation officielle"));
    // Aucun NaN ni infini nulle part (métriques et remarques).
    let dbg = format!("{r:?}");
    assert!(!dbg.contains("NaN") && !dbg.contains("inf"), "{dbg}");
    // Remarques triées par gravité décroissante.
    assert!(
        r.remarques.windows(2).all(|w| w[0].gravite >= w[1].gravite),
        "remarques mal triées : {:?}",
        r.remarques
    );
    assert!(r.remarques.iter().all(|x| x.penalite >= 0.0));
    assert!(r.metriques.observe_s > 0.0);
}

/// Fait voler le scénario deux fois : même rapport au bit près.
fn vole_deux_fois(
    sc: TrainingScenario,
    f: impl Fn(f64, &Snapshot, &mut Controls) + Copy,
) -> TowReport {
    let a = sc.vole(sc.duree_s(), f);
    let b = sc.vole(sc.duree_s(), f);
    assert_eq!(a, b, "{} : rapport non déterministe", sc.nom());
    controle_commun(&a);
    a
}

#[test]
fn standard_propre_note_au_moins_80_et_un_virage_brutal_note_moins() {
    let sc = TrainingScenario::Standard;
    let propre = vole_deux_fois(sc, aucun);
    println!("{}", propre.texte());
    assert!(propre.note >= 80.0, "note {}", propre.note);
    assert_eq!(propre.metriques.largage, Largage::EnCours);
    assert_eq!(propre.metriques.passages_mous, 0);
    assert!(propre.metriques.tension_max_frac < 0.6);

    let rude = vole_deux_fois(sc, brutal);
    println!("{}", rude.texte());
    assert!(
        rude.note < propre.note,
        "virage brutal {} contre standard {}",
        rude.note,
        propre.note
    );
    let m = &rude.metriques;
    assert!(m.taux_virage_max_rad_s > 0.1 && m.inclinaison_max_deg > 15.0);
    assert!(m.brutalite_max_rad_s2 > 0.3, "{}", m.brutalite_max_rad_s2);
    assert!(
        rude.remarques
            .iter()
            .any(|x| x.texte.contains("Virage brutal")),
        "{}",
        rude.texte()
    );
}

#[test]
fn un_virage_progressif_est_moins_brutal_qu_un_virage_a_coups() {
    let sc = TrainingScenario::Standard;
    let doux = sc.vole(60.0, |t, _, c| {
        // Rampe de 4 s vers 60 % du taux maximal, tenue 10 s, retour en 4 s.
        let x = match t {
            t if t < 20.0 => 0.0,
            t if t < 24.0 => (t - 20.0) / 4.0,
            t if t < 34.0 => 1.0,
            t if t < 38.0 => 1.0 - (t - 34.0) / 4.0,
            _ => 0.0,
        };
        c.tug_turn = 0.6 * x;
    });
    controle_commun(&doux);
    let rude = sc.vole(60.0, brutal);
    assert!(
        doux.metriques.brutalite_max_rad_s2 < 0.25 * rude.metriques.brutalite_max_rad_s2,
        "doux {} contre brutal {}",
        doux.metriques.brutalite_max_rad_s2,
        rude.metriques.brutalite_max_rad_s2
    );
    assert!(doux.note > rude.note);
}

#[test]
fn vent_de_travers() {
    let sc = TrainingScenario::VentDeTravers;
    // Le vent est bien perpendiculaire à la piste.
    let s = sc.scenario();
    let (wx, wy) = s.conditions.wind;
    let (sin, cos) = s.start_heading.sin_cos();
    assert!(
        (wx * cos + wy * sin).abs() < 1e-9,
        "composante le long de la piste"
    );
    assert!(((wx * wx + wy * wy).sqrt() - 8.0).abs() < 1e-9);
    let r = vole_deux_fois(sc, aucun);
    println!("{}", r.texte());
    assert!(r.metriques.s_gauche + r.metriques.s_droite > 0.0);
}

#[test]
fn turbulence() {
    let sc = TrainingScenario::Turbulence;
    let standard = TrainingScenario::Standard.scenario().conditions;
    assert!(sc.scenario().conditions.turbulence > standard.turbulence);
    let r = vole_deux_fois(sc, aucun);
    println!("{}", r.texte());
}

#[test]
fn rupture_du_faible_maillon() {
    let sc = TrainingScenario::RuptureDuFaibleMaillon;
    let r = vole_deux_fois(sc, aucun);
    println!("{}", r.texte());
    let m = &r.metriques;
    assert_eq!(m.largage, Largage::RuptureFaibleMaillon);
    let t = m.largage_t_s.expect("instant de la rupture");
    assert!(
        (29.0..32.0).contains(&t),
        "rupture programmée à 30 s, observée à {t} s"
    );
    assert!(m.largage_agl_m.expect("hauteur") > 60.0);
    assert!(
        r.remarques[0].texte.contains("Rupture du câble"),
        "{}",
        r.remarques[0].texte
    );
    assert!(
        r.remarques[0].texte.contains("de lui-même"),
        "la traction reste sous le faible maillon : {}",
        r.remarques[0].texte
    );
    assert!(r.note < 80.0, "note {}", r.note);
}

#[test]
fn largage_premature_du_planeur() {
    let sc = TrainingScenario::LargagePrematureDuPlaneur;
    let r = vole_deux_fois(sc, aucun);
    println!("{}", r.texte());
    let m = &r.metriques;
    assert_eq!(m.largage, Largage::Propre);
    let t = m.largage_t_s.expect("instant du largage");
    assert!((24.0..27.0).contains(&t), "largage à {t} s");
    assert!(m.largage_agl_m.unwrap() < 300.0);
    assert!(
        r.remarques
            .iter()
            .any(|x| x.texte.starts_with("Largage propre à") && x.texte.contains("note partielle")),
        "{}",
        r.texte()
    );
}

#[test]
fn cable_mou() {
    let sc = TrainingScenario::CableMou;
    let r = vole_deux_fois(sc, aucun);
    println!("{}", r.texte());
    assert!(r.metriques.passages_mous >= 1, "le câble doit se détendre");
    assert!(
        r.remarques.iter().any(|x| x.texte.contains("Câble mou")),
        "{}",
        r.texte()
    );
}

#[test]
fn les_scenarios_sont_documentes_et_distincts() {
    let mut noms: Vec<&str> = TrainingScenario::TOUS.iter().map(|s| s.nom()).collect();
    noms.sort_unstable();
    noms.dedup();
    assert_eq!(noms.len(), TrainingScenario::TOUS.len());
    for sc in TrainingScenario::TOUS {
        assert!(!sc.description().is_empty());
        assert!(sc.scenario().tow.is_some(), "{} sans remorquage", sc.nom());
        assert!(sc.duree_s() > 0.0);
    }
    // Les deux scénarios qui remplacent une panne absente du cœur le disent ; la rupture du câble existe maintenant dans le cœur.
    assert!(TrainingScenario::RuptureDuFaibleMaillon.a_faire().is_none());
    assert!(
        TrainingScenario::LargagePrematureDuPlaneur
            .a_faire()
            .is_some()
    );
    assert!(TrainingScenario::CableMou.a_faire().is_some());
    assert!(TrainingScenario::Standard.a_faire().is_none());
}

#[test]
fn tension_mesuree_sur_des_instantanes_synthetiques() {
    let sc = TrainingScenario::Standard;
    let sim = Sim::new(sc.scenario());
    let base = sim.snapshot();
    let wl = sc.formateur().config().faible_maillon_n;
    let mut f = sc.formateur();
    let dt = 1.0 / 60.0;
    let pas = |f: &mut TowTrainer, secondes: f64, frac: f64| {
        for _ in 0..(secondes / dt).round() as usize {
            let mut s = base;
            s.tow.as_mut().unwrap().tension = frac * wl;
            f.observe(&s, dt);
        }
    };
    pas(&mut f, 6.0, 0.3);
    pas(&mut f, 10.0, 0.7);
    pas(&mut f, 3.0, 0.95);
    pas(&mut f, 2.0, 0.3);
    // Le câble se détend, puis un à-coup.
    pas(&mut f, 1.0, 0.0);
    pas(&mut f, 3.0, 0.3);
    pas(&mut f, 1.0, 0.7);
    let r = f.rapport();
    let m = &r.metriques;
    assert!(
        (m.s_tension_haute - 14.0).abs() < 0.1,
        "{}",
        m.s_tension_haute
    );
    assert!(
        (m.s_tension_critique - 3.0).abs() < 0.1,
        "{}",
        m.s_tension_critique
    );
    assert_eq!(m.passages_mous, 1);
    assert!(m.chocs >= 1);
    assert!((m.tension_max_frac - 0.95).abs() < 1e-9);
    controle_commun(&r);
    let texte = r.texte();
    assert!(texte.contains("Câble trop tendu 14 s"), "{texte}");
    assert!(texte.contains("Câble presque à la rupture"), "{texte}");
}

#[test]
fn des_donnees_invalides_sont_ignorees_sans_nan() {
    let sc = TrainingScenario::Standard;
    let sim = Sim::new(sc.scenario());
    let mut f = sc.formateur();
    let base = sim.snapshot();
    let dt = 1.0 / 240.0;
    for k in 0..2400 {
        let mut s = base;
        match k % 4 {
            1 => s.tow.as_mut().unwrap().tension = f64::NAN,
            2 => s.pos.x = f64::INFINITY,
            3 => s.tow.as_mut().unwrap().tug_heading = f64::NAN,
            _ => {}
        }
        f.observe(&s, dt);
    }
    // Un dt invalide est ignoré aussi.
    f.observe(&base, f64::NAN);
    f.observe(&base, -1.0);
    let r = f.rapport();
    assert_eq!(r.metriques.pas_ignores, 1800 + 2);
    controle_commun(&r);
}

#[test]
fn le_formateur_n_altere_pas_la_simulation() {
    // Observer ne change rien au cœur : même empreinte avec et sans formateur.
    let sc = TrainingScenario::Standard;
    let empreinte = |observe: bool| {
        let mut sim = Sim::new(sc.scenario());
        let mut f = sc.formateur();
        for _ in 0..(20.0 * 240.0) as usize {
            sim.set_controls(tow::autopilot(&sim.snapshot()));
            sim.step();
            if observe {
                f.observe(&sim.snapshot(), 1.0 / 240.0);
            }
        }
        let mut fp = fg_sim::fg_base::Fingerprint::default();
        sim.fingerprint(&mut fp);
        fp.0
    };
    assert_eq!(empreinte(false), empreinte(true));
}
