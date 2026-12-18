//! Essais de bout en bout hors fenêtre : un hôte (`LanHost`, vrai `Sim` de remorquage) et un client (`LanViewer` ou
//! `fg_net::Client` brut) sur la boucle locale (`127.0.0.1`, ports éphémères), horloge virtuelle de 4 ms par tour
//! (≈ un pas de simulation), réseau dégradé de façon déterministe quand il le faut.

use fg_base::DVec3;
use fg_lan::{LanHost, LanHostConfig, LanViewer, LanViewerConfig, euler_of};
use fg_net::degraded::{Degraded, NetProfile};
use fg_net::reconcile::SampleKind;
use fg_net::{
    CableStatus, Client, ClientConfig, ClientStatus, HostEvent, LeaveCause, NetControls, Role,
    UdpTransport,
};
use fg_sim::{Controls, Difficulty, Scenario, Sim, Status, TowStatus, tow};

type Net = Degraded<UdpTransport>;

const FRAME_US: u64 = 4_000;
const T0_US: u64 = 1_000_000;
const DT: f64 = 1.0 / 240.0;

fn net(profile: NetProfile, seed: u64) -> Net {
    Degraded::new(
        UdpTransport::bind_loopback().expect("socket"),
        profile,
        seed,
    )
}

fn scenario_remorque() -> Scenario {
    Scenario {
        difficulty: Difficulty {
            auto_rudder: true,
            ..Difficulty::pilote()
        },
        ..Scenario::remorque()
    }
}

fn client_cfg(role: Role) -> ClientConfig {
    ClientConfig {
        nonce: 0x2000 + role as u32,
        ..ClientConfig::new(role)
    }
}

/// Vérité de l'hôte pas par pas (indexée par le pas de simulation), pour juger ce que le client a vu.
struct Trace {
    base: u64,
    tug: Vec<DVec3>,
    glider: Vec<DVec3>,
    tug_heading: Vec<f64>,
}

impl Trace {
    fn new(sim: &Sim) -> Self {
        let mut t = Self {
            base: sim.tick,
            tug: Vec::new(),
            glider: Vec::new(),
            tug_heading: Vec::new(),
        };
        t.push(sim);
        t
    }

    fn push(&mut self, sim: &Sim) {
        if sim.tick != self.base + self.tug.len() as u64 {
            return; // pas de pas nouveau depuis le dernier appel
        }
        let s = sim.snapshot();
        let tw = s.tow.expect("remorquage");
        self.tug.push(tw.tug_pos);
        self.glider.push(s.pos);
        self.tug_heading.push(tw.tug_heading);
    }

    /// Positions (remorqueur, planeur) au pas fractionnaire `tick`, interpolées entre deux pas simulés.
    fn at(&self, tick: f64) -> Option<(DVec3, DVec3)> {
        let rel = tick - self.base as f64;
        if rel < 0.0 || rel > (self.tug.len() - 1) as f64 {
            return None;
        }
        let i = (rel.floor() as usize).min(self.tug.len() - 2);
        let a = rel - i as f64;
        Some((
            self.tug[i].lerp(self.tug[i + 1], a),
            self.glider[i].lerp(self.glider[i + 1], a),
        ))
    }
}

/// Variation totale d'un angle (rad) sur une série, sans saut de ±2π.
fn variation(angles: &[f64]) -> f64 {
    angles
        .windows(2)
        .map(|w| {
            let d = w[1] - w[0];
            (d + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI
        })
        .sum()
}

/// Une partie : hôte, client éventuel, horloge virtuelle, vérité et poses vues par le client.
struct Run {
    now: u64,
    host: LanHost<Net>,
    viewer: Option<LanViewer<Net>>,
    /// Le client agit (poll, envoi) tant que ce drapeau est vrai ; faux = client disparu sans prévenir.
    client_alive: bool,
    trace: Trace,
    /// (heure, pose, genre, pas de l'hôte à cette heure) vus par le client à chaque tour.
    poses: Vec<(u64, fg_lan::Pose, SampleKind, u64)>,
    host_events: Vec<HostEvent>,
    controls_log: Vec<Controls>,
}

impl Run {
    fn new(cfg: LanHostConfig, host_net: Net) -> Self {
        let host = LanHost::new(scenario_remorque(), host_net, cfg);
        let trace = Trace::new(host.sim());
        Self {
            now: T0_US,
            host,
            viewer: None,
            client_alive: true,
            trace,
            poses: Vec::new(),
            host_events: Vec::new(),
            controls_log: Vec::new(),
        }
    }

    fn add_viewer(&mut self, role: Role, transport: Net) {
        let addr = self.host.local_addr().unwrap();
        self.viewer = Some(LanViewer::new(
            transport,
            addr,
            client_cfg(role),
            LanViewerConfig::default(),
        ));
    }

    /// Un tour de 4 ms : le client lit et envoie, l'hôte lit, simule et diffuse, le client regarde.
    /// `client` donne les commandes du client d'après le pas de l'hôte qu'il estime.
    fn step(&mut self, client: &dyn Fn(u64) -> Controls) {
        self.now += FRAME_US;
        let now = self.now;
        if self.client_alive
            && let Some(v) = self.viewer.as_mut()
        {
            v.poll(now);
            let tick = v.client().estimated_host_tick(now);
            v.send_controls(now, &client(tick));
        }
        // Le joueur local de l'hôte (planeur) est ici le pilote automatique de remorquage, qui suit le remorqueur.
        let local = tow::autopilot_with(&self.host.sim().snapshot(), false);
        let rep = self.host.step_frame(now, &local);
        self.host_events.extend(rep.events);
        self.trace.push(self.host.sim());
        let s = self.host.sim().snapshot();
        let tw = s.tow.unwrap();
        for v in [
            s.pos.x,
            s.pos.y,
            s.pos.z,
            s.vel.x,
            s.vel.y,
            s.vel.z,
            tw.tug_pos.x,
            tw.tug_pos.y,
            tw.tug_pos.z,
            tw.tug_heading,
            tw.tension,
        ] {
            assert!(v.is_finite(), "valeur non finie à t = {}", s.time);
        }
        self.controls_log.push(s.controls);
        if self.client_alive
            && let Some(v) = self.viewer.as_mut()
            && let Some(p) = v.pose(now)
        {
            self.poses
                .push((now, p, v.last_kind().unwrap(), self.host.sim().tick));
        }
        // La remise des datagrammes par le noyau n'est pas instantanée à tous les coups.
        std::thread::yield_now();
    }

    fn run(&mut self, secondes: f64, client: &dyn Fn(u64) -> Controls) {
        for _ in 0..(secondes * 1e6 / FRAME_US as f64) as usize {
            self.step(client);
        }
    }

    fn run_until_connected(&mut self) {
        for _ in 0..1000 {
            self.step(&|_| Controls::default());
            if self.viewer.as_ref().is_some_and(|v| v.is_connected()) {
                return;
            }
        }
        panic!(
            "pas connecté : {:?}",
            self.viewer.as_ref().map(|v| v.status())
        );
    }
}

/// Erreur maximale (m) entre la pose vue par le client et la vérité de l'hôte au même pas, après `apres_us` de
/// partie, hors extrapolation. Renvoie (erreur max remorqueur, erreur max planeur, nombre de poses comparées).
fn ecart_client_hote(run: &Run, apres_us: u64) -> (f64, f64, usize) {
    let (mut e_tug, mut e_gl, mut n) = (0.0f64, 0.0f64, 0usize);
    for (t, pose, kind, _) in &run.poses {
        if *t < apres_us || *kind != SampleKind::Interpolated {
            continue;
        }
        let Some((vt, vg)) = run.trace.at(pose.tick) else {
            continue;
        };
        e_tug = e_tug.max((pose.tug.unwrap().pos - vt).length());
        e_gl = e_gl.max((pose.glider.unwrap().pos - vg).length());
        n += 1;
    }
    (e_tug, e_gl, n)
}

/// Retard de l'image du client sur l'hôte (ms) : (médian, maximal), après `apres_us` de partie.
fn retard_ms(run: &Run, apres_us: u64) -> (f64, f64) {
    let mut v: Vec<f64> = run
        .poses
        .iter()
        .filter(|(t, ..)| *t >= apres_us)
        .map(|(_, p, _, hote)| (*hote as f64 - p.tick) / 240.0 * 1000.0)
        .collect();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    (v[v.len() / 2], *v.last().unwrap())
}

// ---------------------------------------------------------------------------------------------------------------

/// (a) Hôte planeur local + client remorqueur qui braque à fond à droite pendant 20 s.
#[test]
fn le_client_remorqueur_vire_et_voit_la_meme_chose_que_l_hote() {
    let mut run = Run::new(LanHostConfig::default(), net(NetProfile::perfect(), 1));
    run.add_viewer(Role::Tug, net(NetProfile::perfect(), 2));
    run.run_until_connected();
    assert_eq!(run.viewer.as_ref().unwrap().role(), Some(Role::Tug));
    let t_virage = run.now;
    let i_virage = run.trace.tug_heading.len();

    // Le client tente aussi de larguer et de piloter le planeur : seule sa part (tug_*) est émise, et l'hôte l'ignorerait.
    let braque = |_: u64| Controls {
        tug_turn: 1.0,
        release: 1.0,
        roll: 1.0,
        airbrake: 1.0,
        ..Controls::default()
    };
    run.run(20.0, &braque);

    let cap = &run.trace.tug_heading[i_virage..];
    let dcap = variation(cap);
    let s = run.host.sim().snapshot();
    let tw = s.tow.unwrap();
    println!(
        "(a) cap du remorqueur : {:.0}° en 20 s (virage à droite : négatif), câble {:?}, planeur {:?}, tension {:.0} N",
        dcap.to_degrees(),
        tw.status,
        s.status,
        tw.tension
    );
    assert!(
        dcap < -1.0,
        "le remorqueur vire à droite (cap qui diminue) : {dcap} rad"
    );
    assert!(
        dcap > -4.5,
        "à 0,22 rad/s au plus (`TUG_MAX_TURN_RATE`), 20 s font moins de 4,4 rad : {dcap}"
    );
    assert_eq!(tw.status, TowStatus::Attached, "le câble tient");
    assert_eq!(s.status, Status::Flying);

    // Le client ne largue pas : `release` ne vient que du planeur.
    assert!(run.controls_log.iter().all(|c| c.release == 0.0));
    assert!(run.controls_log.iter().all(|c| c.airbrake == 0.0));
    assert!(run.controls_log.iter().any(|c| c.tug_turn == 1.0));
    let st = run.host.stats();
    assert_eq!(st.foreign_inputs, 0, "le client n'émet que son rôle");
    assert!(st.inputs_applied > 600, "{st:?}");

    // Ce que le client a vu : le même virage, et les mêmes positions que l'hôte (écart < 1 m).
    let vu: Vec<f64> = run
        .poses
        .iter()
        .filter(|(t, _, _, _)| *t >= t_virage)
        .map(|(_, p, _, _)| euler_of(p.tug.unwrap().quat).0)
        .collect();
    let dcap_vu = variation(&vu);
    println!("(a) cap vu par le client : {:.0}°", dcap_vu.to_degrees());
    assert!(
        (dcap_vu - dcap).abs() < 0.15,
        "{dcap_vu} contre {dcap} (le client retarde de 100 ms ≈ 0,015 rad)"
    );
    let (e_tug, e_gl, n) = ecart_client_hote(&run, T0_US + 1_500_000);
    println!("(a) écart client/hôte : remorqueur {e_tug:.4} m, planeur {e_gl:.4} m sur {n} poses");
    assert!(n > 4000);
    assert!(e_tug < 1.0 && e_gl < 1.0, "{e_tug} / {e_gl}");
    // Le client est en retard de ≈ 100 ms (tampon d'interpolation) + une demi-période d'envoi, pas davantage.
    let (med, max) = retard_ms(&run, T0_US + 1_500_000);
    println!("(a) retard de l'image du client : médian {med:.0} ms, maximal {max:.0} ms");
    assert!((90.0..150.0).contains(&med) && max < 200.0, "{med} / {max}");

    // (e) Le rejeu exact des commandes fusionnées retrouve l'état final.
    let rec = run.host.recording();
    assert_eq!(
        rec.controls.len() as u64,
        run.host.sim().tick - run.trace.base,
        "une commande enregistrée par pas simulé"
    );
    assert_eq!(run.host.replay_fingerprint(), run.host.fingerprint());
}

/// (b) Un client remorqueur qui tente de larguer et de piloter le planeur est ignoré : l'état final est bit à bit celui
/// d'une partie sans client.
#[test]
fn un_client_remorqueur_ne_peut_ni_larguer_ni_piloter_le_planeur() {
    let n_tours = 2500; // 10 s
    // Référence : la même partie sans personne.
    let mut seul = Run::new(LanHostConfig::default(), net(NetProfile::perfect(), 1));
    for _ in 0..n_tours {
        seul.step(&|_| Controls::default());
    }

    // Partie avec un client « brut » qui émet des commandes planeur hostiles.
    let mut run = Run::new(LanHostConfig::default(), net(NetProfile::perfect(), 1));
    let addr = run.host.local_addr().unwrap();
    let mut hostile = Client::new(net(NetProfile::perfect(), 2), addr, client_cfg(Role::Tug));
    let mut dernier = 0u64;
    let mut envoyes = 0;
    for _ in 0..n_tours {
        // Le client brut passe avant l'hôte, comme dans `Run::step`.
        let now = run.now + FRAME_US;
        hostile.poll(now);
        if hostile.is_connected() && now.is_multiple_of(16_000) {
            let tick = hostile.estimated_host_tick(now).max(dernier + 1);
            let nc = NetControls {
                release: 1.0,
                roll: 1.0,
                pitch: 1.0,
                airbrake: 1.0,
                rudder: -1.0,
                throttle: 1.0,
                flap: 1.0,
                gear: 0.0,
                dump_water: 1.0,
                // La seule commande légitime : le remorqueur garde ses réglages neutres.
                ..NetControls::default()
            };
            if hostile.send_input(now, tick, nc).unwrap() {
                dernier = tick;
                envoyes += 1;
            }
        }
        run.step(&|_| Controls::default());
    }
    assert!(matches!(hostile.status(), ClientStatus::Connected { .. }));
    let st = run.host.stats();
    println!("(b) {envoyes} paquets hostiles envoyés ; {st:?}");
    assert!(envoyes > 100);
    assert!(st.inputs_applied > 100, "ils sont arrivés : {st:?}");
    assert_eq!(st.foreign_inputs, st.inputs_applied, "tous détectés");
    assert!(run.controls_log.iter().all(|c| c.release == 0.0));
    assert_eq!(
        run.controls_log, seul.controls_log,
        "les commandes fusionnées sont celles d'une partie sans client"
    );
    assert_eq!(run.host.fingerprint(), seul.host.fingerprint());
    let tw = run.host.sim().snapshot().tow.unwrap();
    assert_eq!(tw.status, TowStatus::Attached, "pas de largage");
}

/// (b bis) L'inverse : un client planeur ne peut pas toucher aux commandes du remorqueur (hôte remorqueur).
#[test]
fn un_client_planeur_ne_pilote_pas_le_remorqueur() {
    let cfg = LanHostConfig {
        local_role: Role::Tug,
        ..LanHostConfig::default()
    };
    let mut run = Run::new(cfg, net(NetProfile::perfect(), 1));
    let addr = run.host.local_addr().unwrap();
    let mut client = Client::new(
        net(NetProfile::perfect(), 2),
        addr,
        client_cfg(Role::Glider),
    );
    let mut dernier = 0u64;
    for _ in 0..1500 {
        let now = run.now + FRAME_US;
        client.poll(now);
        if client.is_connected() && now.is_multiple_of(16_000) {
            let tick = client.estimated_host_tick(now).max(dernier + 1);
            let nc = NetControls {
                roll: 0.2,
                tug_turn: 1.0,
                tug_throttle: 0.0,
                tug_pitch: 1.0,
                ..NetControls::default()
            };
            if client.send_input(now, tick, nc).unwrap() {
                dernier = tick;
            }
        }
        // L'hôte joue le remorqueur et ne touche à rien (le `local` de `Run::step` est celui du planeur, ignoré ici).
        run.step(&|_| Controls::default());
    }
    let st = run.host.stats();
    assert!(
        st.inputs_applied > 50 && st.foreign_inputs == st.inputs_applied,
        "{st:?}"
    );
    assert!(
        run.controls_log
            .iter()
            .all(|c| c.tug_turn == 0.0 && c.tug_throttle == 1.0 && c.tug_pitch == 0.0),
        "le remorqueur garde ses commandes neutres"
    );
    assert!(
        run.controls_log.iter().any(|c| (c.roll - 0.2).abs() < 1e-6),
        "le planeur obéit à son client"
    );
}

/// (c) Le client remorqueur disparaît (au revoir, puis silence) : l'hôte retombe sur l'IA du remorqueur, sans NaN.
#[test]
fn la_deconnexion_du_remorqueur_rend_la_main_a_l_ia() {
    for propre in [true, false] {
        let mut run = Run::new(LanHostConfig::default(), net(NetProfile::perfect(), 1));
        run.add_viewer(Role::Tug, net(NetProfile::perfect(), 2));
        run.run_until_connected();
        run.run(8.0, &|_| Controls {
            tug_turn: 0.8,
            ..Controls::default()
        });
        let n_virage = run.controls_log.len();
        assert!(run.controls_log[n_virage - 1].tug_turn > 0.7);
        if propre {
            let now = run.now;
            run.viewer.as_mut().unwrap().disconnect(now);
        }
        run.client_alive = false;
        let i_depart = run.trace.tug_heading.len();
        run.run(10.0, &|_| Controls::default());

        let left: Vec<_> = run
            .host_events
            .iter()
            .filter_map(|e| match e {
                HostEvent::Left { role, cause, .. } => Some((*role, *cause)),
                _ => None,
            })
            .collect();
        let cause = if propre {
            LeaveCause::Bye
        } else {
            LeaveCause::Timeout
        };
        assert_eq!(left, vec![(Role::Tug, cause)], "propre = {propre}");
        // Dès que l'hôte sait que le client est parti, le remorqueur est à ses commandes d'origine (IA).
        let last = run.controls_log.last().unwrap();
        assert_eq!(
            (last.tug_turn, last.tug_throttle, last.tug_pitch),
            (0.0, 1.0, 0.0)
        );
        // Le cap ne bouge plus (après la coupure : 2 s de délai + 1 s de marge pour le cas silencieux).
        let marge = if propre { 1.0 } else { 3.5 };
        let apres = i_depart + (marge * 240.0) as usize;
        let dcap = variation(&run.trace.tug_heading[apres..]);
        let tw = run.host.sim().snapshot().tow.unwrap();
        println!(
            "(c) propre = {propre} : cap {:.1}° sur les {:.1} dernières secondes, câble {:?}",
            dcap.to_degrees(),
            (10.0 - marge),
            tw.status
        );
        assert!(dcap.abs() < 0.05, "le remorqueur vole droit : {dcap} rad");
        assert_eq!(tw.status, TowStatus::Attached);
        assert_eq!(run.host.sim().snapshot().status, Status::Flying);
        // Le rejeu exact fonctionne aussi avec un départ de joueur au milieu de la partie.
        assert_eq!(run.host.replay_fingerprint(), run.host.fingerprint());
    }
}

/// (d) 20 % de perte et 50 ms de gigue dans les deux sens : le remorquage reste cohérent et proche du vol sans réseau.
#[test]
fn avec_20_pour_cent_de_perte_et_50_ms_de_gigue_le_remorquage_reste_coherent() {
    let profil = NetProfile::lossy(0.20, 5_000, 50_000);
    let mut run = Run::new(LanHostConfig::default(), net(profil, 11));
    run.add_viewer(Role::Tug, net(profil, 22));
    run.run_until_connected();
    let tick0 = run.host.sim().tick;
    // Virage à demi-course de 5 s à 25 s de partie (en pas de simulation : la référence sans réseau fait pareil).
    let (debut, fin) = (tick0 + 5 * 240, tick0 + 25 * 240);
    let virage = move |tick: u64| {
        if (debut..fin).contains(&tick) {
            0.5
        } else {
            0.0
        }
    };
    run.run(30.0, &|tick| Controls {
        tug_turn: virage(tick),
        ..Controls::default()
    });
    let ecoule = (run.host.sim().tick - tick0) as f64 * DT;

    // Le même vol, sans réseau : `Sim` piloté directement jusqu'au même pas, avec le même virage (daté en pas).
    let mut ref_sim = Sim::new(scenario_remorque());
    while ref_sim.tick < run.host.sim().tick {
        let mut c = tow::autopilot_with(&ref_sim.snapshot(), false);
        c.tug_turn = virage(ref_sim.tick);
        ref_sim.set_controls(c);
        ref_sim.step();
    }

    let s = run.host.sim().snapshot();
    let r = ref_sim.snapshot();
    let (tw, tr) = (s.tow.unwrap(), r.tow.unwrap());
    let ecart_remorqueur = (tw.tug_pos - tr.tug_pos).length();
    let ecart_planeur = (s.pos - r.pos).length();
    let ecart_cap = (tw.tug_heading - tr.tug_heading).abs();
    let (e_tug, e_gl, n) = ecart_client_hote(&run, T0_US + 3_000_000);
    let st = run.host.stats();
    let dh = run.host.host().transport().stats();
    let dc = run.viewer.as_ref().unwrap().client().transport().stats();
    println!(
        "(d) perte réseau hôte {}/{}, client {}/{} ; commandes appliquées {} (sur ≈ {} pas)",
        dh.lost,
        dh.sent,
        dc.lost,
        dc.sent,
        st.inputs_applied,
        run.controls_log.len()
    );
    println!(
        "(d) fin de partie ({ecoule:.1} s) : écart au vol sans réseau : remorqueur {ecart_remorqueur:.2} m, planeur {ecart_planeur:.2} m, cap {:.2}° ; câble {:?}/{:?}, tension {:.0}/{:.0} N",
        ecart_cap.to_degrees(),
        tw.status,
        tr.status,
        tw.tension,
        tr.tension
    );
    println!(
        "(d) vue du client : écart max à la vérité de l'hôte : remorqueur {e_tug:.4} m, planeur {e_gl:.4} m sur {n} poses interpolées"
    );
    assert!(dh.lost > 100 && dc.lost > 100, "la perte est bien simulée");
    assert_eq!(tw.status, TowStatus::Attached, "câble non rompu");
    assert_eq!(
        tr.status,
        TowStatus::Attached,
        "référence : non rompu non plus"
    );
    assert_eq!(s.status, Status::Flying);
    assert!(
        run.controls_log.iter().any(|c| c.tug_turn == 0.5),
        "le virage a été joué"
    );
    assert!(run.controls_log.iter().all(|c| c.release == 0.0));
    assert!(ecart_remorqueur < 8.0, "{ecart_remorqueur}");
    assert!(ecart_planeur < 8.0, "{ecart_planeur}");
    assert!(ecart_cap < 0.03, "{ecart_cap}");
    assert!(n > 3000);
    assert!(e_tug < 2.0 && e_gl < 2.0, "{e_tug} / {e_gl}");
    let (med, max) = retard_ms(&run, T0_US + 3_000_000);
    println!("(d) retard de l'image du client : médian {med:.0} ms, maximal {max:.0} ms");

    // (e) Le rejeu exact des commandes fusionnées (celles qui sont réellement arrivées) donne la même empreinte.
    assert_eq!(run.host.replay_fingerprint(), run.host.fingerprint());
}

/// (e) Déterminisme : mêmes commandes fusionnées ⇒ même empreinte, et l'empreinte change si les commandes changent.
#[test]
fn le_rejeu_des_commandes_fusionnees_est_exact() {
    let mut run = Run::new(LanHostConfig::default(), net(NetProfile::perfect(), 1));
    run.add_viewer(Role::Tug, net(NetProfile::perfect(), 2));
    run.run_until_connected();
    run.run(15.0, &|tick| Controls {
        tug_turn: ((tick / 480) % 2) as f64 * 2.0 - 1.0,
        tug_throttle: 0.7 + 0.3 * ((tick / 300) % 2) as f64,
        tug_pitch: 0.3,
        ..Controls::default()
    });
    let empreinte = run.host.fingerprint();
    assert_eq!(run.host.replay_fingerprint(), empreinte);
    // Le rejeu à la main, avec `fg_sim::Recording`, donne la même chose.
    let rec = run.host.recording();
    assert_eq!(rec.replay(*run.host.scenario()), empreinte);
    // Une commande modifiée change l'empreinte (le test n'est pas trivial).
    let mut autre = rec.clone();
    autre.controls[1000].tug_turn += 0.5;
    assert_ne!(autre.replay(*run.host.scenario()), empreinte);
    // Les commandes enregistrées contiennent bien celles du client.
    assert!(
        rec.controls
            .iter()
            .any(|c| (c.tug_pitch - 0.3).abs() < 1e-6)
    );
}

/// Le planeur peut aussi être tenu par un client : l'hôte remorqueur voit largage et manche passer.
#[test]
fn un_client_planeur_largue_et_l_hote_joue_le_remorqueur() {
    let cfg = LanHostConfig {
        local_role: Role::Tug,
        ..LanHostConfig::default()
    };
    let mut run = Run::new(cfg, net(NetProfile::perfect(), 1));
    run.add_viewer(Role::Glider, net(NetProfile::perfect(), 2));
    run.run_until_connected();
    run.run(5.0, &|_| Controls {
        roll: 0.1,
        ..Controls::default()
    });
    assert_eq!(
        run.host.sim().snapshot().tow.unwrap().status,
        TowStatus::Attached
    );
    run.run(1.0, &|_| Controls {
        release: 1.0,
        ..Controls::default()
    });
    let tw = run.host.sim().snapshot().tow.unwrap();
    assert_eq!(tw.status, TowStatus::Released, "le planeur a largué");
    let pose = run.poses.last().unwrap().1;
    assert!(
        matches!(pose.cable.status, CableStatus::Released),
        "{:?}",
        pose.cable
    );
    assert_eq!(run.host.replay_fingerprint(), run.host.fingerprint());
}

/// Une image très longue ne fait pas simuler d'un coup une éternité : la simulation ralentit.
#[test]
fn une_image_tres_longue_ne_fait_pas_exploser_la_simulation() {
    let cfg = LanHostConfig {
        max_steps_per_frame: 30,
        ..LanHostConfig::default()
    };
    let mut run = Run::new(cfg, net(NetProfile::perfect(), 1));
    run.step(&|_| Controls::default());
    let tick = run.host.sim().tick;
    run.now += 5_000_000; // 5 s d'arrêt (fenêtre déplacée)
    run.step(&|_| Controls::default());
    assert_eq!(run.host.sim().tick - tick, 30);
    assert!(run.host.stats().dropped_steps > 1000);
    // Et ensuite elle reprend au rythme normal, sans rattrapage.
    let tick = run.host.sim().tick;
    run.run(1.0, &|_| Controls::default());
    let pas = run.host.sim().tick - tick;
    assert!((239..=241).contains(&pas), "{pas}");
}
