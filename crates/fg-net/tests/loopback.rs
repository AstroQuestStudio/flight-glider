//! Essais de bout en bout sur la boucle locale (`127.0.0.1`, ports éphémères), avec une horloge virtuelle (1 ms par
//! tour) et, quand il le faut, un réseau dégradé de façon déterministe (graine fixe).

use std::net::SocketAddr;
use std::time::Duration;

use fg_net::client::{Client, ClientConfig, ClientEvent, ClientStatus, Disconnect};
use fg_net::degraded::{Degraded, NetProfile};
use fg_net::host::{Host, HostConfig, HostEvent, LeaveCause};
use fg_net::protocol::{
    AircraftState, ByeReason, CableState, CableStatus, Message, NetControls, NetState,
    RefuseReason, Role, decode,
};
use fg_net::reconcile::{InterpConfig, Interpolator, SampleKind};
use fg_net::transport::{RECV_BUFFER, Transport, UdpTransport};
use fg_net::{Clock, us_to_ticks};

type Net = Degraded<UdpTransport>;
const STEP_US: u64 = 1_000;

fn net(profile: NetProfile, seed: u64) -> Net {
    Degraded::new(
        UdpTransport::bind_loopback().expect("socket"),
        profile,
        seed,
    )
}

fn perfect() -> Net {
    net(NetProfile::perfect(), 0)
}

fn new_host(cfg: HostConfig, transport: Net) -> Host<Net> {
    Host::new(transport, cfg)
}

fn new_client(host: SocketAddr, role: Role, transport: Net) -> Client<Net> {
    Client::new(
        transport,
        host,
        ClientConfig {
            nonce: 0x1000 + role as u32,
            ..ClientConfig::new(role)
        },
    )
}

/// Monde de test : une horloge virtuelle, un hôte, des clients, et le journal de leurs événements.
struct World {
    now: u64,
    host: Host<Net>,
    clients: Vec<Client<Net>>,
    host_events: Vec<HostEvent>,
    client_events: Vec<Vec<ClientEvent>>,
}

impl World {
    fn new(host: Host<Net>) -> Self {
        Self {
            now: 1_000_000,
            host,
            clients: Vec::new(),
            host_events: Vec::new(),
            client_events: Vec::new(),
        }
    }

    fn add_client(&mut self, role: Role, transport: Net) -> usize {
        let addr = self.host.local_addr().unwrap();
        self.clients.push(new_client(addr, role, transport));
        self.client_events.push(Vec::new());
        self.clients.len() - 1
    }

    /// Un tour : 1 ms virtuelle, tout le monde lit son socket.
    fn step(&mut self) {
        self.now += STEP_US;
        let now = self.now;
        let ev = self.host.poll(now);
        self.host_events.extend(ev);
        for (c, log) in self.clients.iter_mut().zip(&mut self.client_events) {
            log.extend(c.poll(now));
        }
        // La remise des datagrammes par le noyau n'est pas instantanée à tous les coups.
        std::thread::yield_now();
    }

    fn run(&mut self, ms: u64) {
        for _ in 0..ms {
            self.step();
        }
    }

    fn run_until(&mut self, max_ms: u64, mut cond: impl FnMut(&World) -> bool) -> bool {
        for _ in 0..max_ms {
            if cond(self) {
                return true;
            }
            self.step();
        }
        cond(self)
    }
}

// --- trajectoire de référence : deux avions en cercle de 300 m à 30 m/s -------------------------------------------

const RAYON: f64 = 300.0;
const VITESSE: f64 = 30.0;

fn glider_state(t_s: f64, role: Role, avance_m: f64) -> AircraftState {
    let w = VITESSE / RAYON;
    let a = w * t_s + avance_m / RAYON;
    let cap = a + std::f64::consts::FRAC_PI_2;
    let h = (cap / 2.0) as f32;
    AircraftState {
        role,
        pos: [RAYON * a.cos(), RAYON * a.sin(), 400.0],
        vel: [(-VITESSE * a.sin()) as f32, (VITESSE * a.cos()) as f32, 0.0],
        quat: [0.0, 0.0, h.sin(), h.cos()],
        controls: NetControls {
            roll: (0.5 * (t_s).sin()) as f32,
            ..Default::default()
        },
    }
}

fn world_state(tick: u64) -> NetState {
    let t = tick as f64 / 240.0;
    NetState {
        tick,
        acked_input_tick: 0,
        aircraft: vec![
            glider_state(t, Role::Tug, 60.0),
            glider_state(t, Role::Glider, 0.0),
        ],
        cable: CableState {
            status: CableStatus::Taut,
            tension_n: 800.0 + 100.0 * (t).sin() as f32,
        },
    }
}

/// Tick de l'hôte pour une heure virtuelle (commence à 1 s : le pas 0 est réservé au « rien reçu »).
fn tick_at(now_us: u64) -> u64 {
    us_to_ticks(now_us) + 1
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn connect(w: &mut World, c: usize) {
    assert!(
        w.run_until(3000, |w| w.clients[c].is_connected()),
        "le client {c} n'a pas été accepté : {:?}",
        w.clients[c].status()
    );
}

// --- 1. poignée de main --------------------------------------------------------------------------------------------

#[test]
fn poignee_de_main_attribue_le_role_demande() {
    let mut w = World::new(new_host(HostConfig::default(), perfect()));
    let c = w.add_client(Role::Glider, perfect());
    assert_eq!(w.clients[c].status(), ClientStatus::Connecting);
    connect(&mut w, c);
    w.run(50);
    let ClientStatus::Connected { role, session } = w.clients[c].status() else {
        panic!("non connecté");
    };
    assert_eq!(role, Role::Glider);
    assert_ne!(session, 0);
    assert_eq!(w.clients[c].role(), Some(Role::Glider));
    assert_eq!(w.clients[c].host_state_hz(), 60);
    // Un seul `Joined` côté hôte.
    let joined: Vec<_> = w
        .host_events
        .iter()
        .filter(|e| matches!(e, HostEvent::Joined { .. }))
        .collect();
    assert_eq!(joined.len(), 1);
    let infos = w.host.clients();
    assert_eq!(infos.len(), 1);
    assert_eq!((infos[0].role, infos[0].id), (Role::Glider, session));
    assert_eq!(infos[0].addr, w.clients[c].local_addr().unwrap());
    // Les évènements du client : `Connected` d'abord.
    assert!(matches!(
        w.client_events[c][0],
        ClientEvent::Connected {
            role: Role::Glider,
            ..
        }
    ));
}

#[test]
fn le_hello_perdu_est_repete_sans_creer_de_doublon() {
    // 60 % de perte dans le sens client → hôte, et dans le sens hôte → client.
    let mut w = World::new(new_host(
        HostConfig::default(),
        net(NetProfile::lossy(0.6, 0, 0), 11),
    ));
    let addr = w.host.local_addr().unwrap();
    w.clients.push(Client::new(
        net(NetProfile::lossy(0.6, 0, 0), 12),
        addr,
        ClientConfig {
            timeout_us: 60_000_000,
            ..ClientConfig::new(Role::Tug)
        },
    ));
    w.client_events.push(Vec::new());
    let c = 0;
    assert!(
        w.run_until(30_000, |w| w.clients[c].is_connected()),
        "pas connecté en 30 s virtuelles"
    );
    w.run(200);
    let joined = w
        .host_events
        .iter()
        .filter(|e| matches!(e, HostEvent::Joined { .. }))
        .count();
    assert_eq!(joined, 1, "les Hello répétés ne créent qu'une place");
    assert_eq!(w.host.clients().len(), 1);
}

// --- 2. refus de rôle ----------------------------------------------------------------------------------------------

#[test]
fn le_role_deja_pris_est_refuse_proprement() {
    let cfg = HostConfig {
        local_role: Some(Role::Tug),
        max_observers: 1,
        ..Default::default()
    };
    let mut w = World::new(new_host(cfg, perfect()));
    // Le remorqueur est tenu par le joueur de l'hôte.
    let a = w.add_client(Role::Tug, perfect());
    assert!(w.run_until(2000, |w| {
        matches!(w.clients[a].status(), ClientStatus::Refused(_))
    }));
    assert_eq!(
        w.clients[a].status(),
        ClientStatus::Refused(RefuseReason::RoleTaken)
    );
    assert!(w.host_events.iter().any(|e| matches!(
        e,
        HostEvent::Refused {
            reason: RefuseReason::RoleTaken,
            ..
        }
    )));
    // Planeur : accepté ; un deuxième planeur : refusé, le premier n'est pas touché.
    let g1 = w.add_client(Role::Glider, perfect());
    connect(&mut w, g1);
    let g2 = w.add_client(Role::Glider, perfect());
    assert!(w.run_until(2000, |w| {
        matches!(w.clients[g2].status(), ClientStatus::Refused(_))
    }));
    assert_eq!(
        w.clients[g2].status(),
        ClientStatus::Refused(RefuseReason::RoleTaken)
    );
    assert!(w.clients[g1].is_connected());
    assert_eq!(w.host.clients().len(), 1);
    // Observateurs : un seul permis.
    let o1 = w.add_client(Role::Observer, perfect());
    connect(&mut w, o1);
    let o2 = w.add_client(Role::Observer, perfect());
    assert!(w.run_until(2000, |w| {
        matches!(w.clients[o2].status(), ClientStatus::Refused(_))
    }));
    assert_eq!(
        w.clients[o2].status(),
        ClientStatus::Refused(RefuseReason::HostFull)
    );
    // Un client refusé n'envoie plus rien et n'est jamais « connecté ».
    assert_eq!(
        w.clients[a].send_input(w.now, 1, NetControls::default()),
        Ok(false)
    );
    assert_eq!(w.host.clients().len(), 2);
}

#[test]
fn la_place_se_libere_au_depart_et_peut_etre_reprise() {
    let mut w = World::new(new_host(HostConfig::default(), perfect()));
    let a = w.add_client(Role::Glider, perfect());
    connect(&mut w, a);
    w.clients[a].disconnect(w.now);
    assert_eq!(
        w.clients[a].status(),
        ClientStatus::Disconnected(Disconnect::Local)
    );
    assert!(w.run_until(1000, |w| w.host.clients().is_empty()));
    assert!(w.host_events.iter().any(|e| matches!(
        e,
        HostEvent::Left {
            role: Role::Glider,
            cause: LeaveCause::Bye,
            ..
        }
    )));
    let b = w.add_client(Role::Glider, perfect());
    connect(&mut w, b);
}

#[test]
fn une_autre_version_du_protocole_recoit_un_refus_lisible() {
    let mut w = World::new(new_host(HostConfig::default(), perfect()));
    let addr = w.host.local_addr().unwrap();
    let mut intrus = UdpTransport::bind_loopback().unwrap();
    // Un Hello valide d'une version 2 imaginaire (CRC recalculé).
    let mut hello = fg_net::protocol::encode(
        &Default::default(),
        &Message::Hello(fg_net::protocol::Hello {
            role: Role::Glider,
            nonce: 77,
        }),
    )
    .unwrap();
    hello[4] = 2;
    let n = hello.len() - 4;
    let crc = fg_net::crc::crc32(&hello[..n]);
    hello[n..].copy_from_slice(&crc.to_le_bytes());
    intrus.send_to(&hello, addr, 0).unwrap();
    // Du bruit, aussi : l'hôte le compte et continue.
    intrus.send_to(&[1, 2, 3], addr, 0).unwrap();
    intrus.send_to(&[0xFF; 300], addr, 0).unwrap();
    let mut reponse = None;
    let mut buf = [0u8; RECV_BUFFER];
    for _ in 0..2000 {
        w.step();
        if let Some((len, _)) = intrus.recv_from(&mut buf, 0).unwrap() {
            reponse = Some(decode(&buf[..len]).expect("réponse décodable"));
            break;
        }
    }
    let p = reponse.expect("réponse de l'hôte");
    match p.message {
        Message::Welcome(wl) => assert_eq!(wl.result, Err(RefuseReason::UnsupportedVersion)),
        m => panic!("réponse inattendue : {m:?}"),
    }
    assert!(w.host.clients().is_empty());
    w.run(50);
    assert!(w.host.stats().rx_rejected >= 3);
    // L'hôte fonctionne toujours.
    let c = w.add_client(Role::Glider, perfect());
    connect(&mut w, c);
}

// --- 3. 600 State dans l'ordre, sans perte -------------------------------------------------------------------------

#[test]
fn six_cents_etats_recus_dans_l_ordre_sans_perte() {
    let mut w = World::new(new_host(HostConfig::default(), perfect()));
    let c = w.add_client(Role::Glider, perfect());
    connect(&mut w, c);
    let mut envoyes = Vec::new();
    while envoyes.len() < 600 {
        let s = world_state(tick_at(w.now));
        if w.host.send_state(w.now, &s).unwrap() {
            envoyes.push(s);
        }
        w.step();
        assert!(w.now < 60_000_000, "emballement");
    }
    w.run(100);
    let recus: Vec<&NetState> = w.client_events[c]
        .iter()
        .filter_map(|e| match e {
            ClientEvent::State { state, newest, .. } => {
                assert!(*newest, "aucun instantané ne doit arriver dans le désordre");
                Some(state)
            }
            _ => None,
        })
        .collect();
    assert_eq!(recus.len(), 600);
    for (r, e) in recus.iter().zip(&envoyes) {
        assert_eq!(r.tick, e.tick);
        assert_eq!(r.aircraft.len(), 2);
        assert_eq!(r.aircraft[1].pos, e.aircraft[1].pos);
        assert_eq!(r.cable, e.cable);
    }
    assert!(recus.windows(2).all(|p| p[0].tick < p[1].tick));
    let st = w.clients[c].stats();
    assert_eq!(
        (st.rx_missing, st.rx_duplicates, st.rx_late, st.rx_rejected),
        (0, 0, 0, 0)
    );
    // 600 États à 60 Hz = 10 s de temps virtuel.
    let duree_s = (envoyes.last().unwrap().tick - envoyes[0].tick) as f64 / 240.0;
    println!("600 États en {duree_s:.2} s de temps de simulation (60 Hz)");
    assert!((duree_s - 599.0 / 60.0).abs() < 0.1);
}

#[test]
fn la_cadence_des_etats_est_configurable() {
    for hz in [20u32, 30, 120] {
        let cfg = HostConfig {
            state_hz: hz,
            ..Default::default()
        };
        let mut w = World::new(new_host(cfg, perfect()));
        let c = w.add_client(Role::Observer, perfect());
        connect(&mut w, c);
        let debut = w.now;
        let mut n: usize = 0;
        while w.now < debut + 2_000_000 {
            if w.host
                .send_state(w.now, &world_state(tick_at(w.now)))
                .unwrap()
            {
                n += 1;
            }
            w.step();
        }
        let attendu = 2 * hz as usize;
        assert!(n.abs_diff(attendu) <= 2, "{hz} Hz : {n} envois en 2 s");
        assert_eq!(w.clients[c].host_state_hz(), hz as u16);
    }
}

// --- 4. perte de 20 %, gigue de 50 ms : l'interpolation reste continue ----------------------------------------------

#[test]
fn interpolation_continue_avec_20_pour_cent_de_perte_et_50_ms_de_gigue() {
    // Le réseau dégrade les paquets de l'hôte vers le client : 20 % perdus, 5 ms + 0 à 50 ms de retard.
    let profil = NetProfile::lossy(0.2, 5_000, 50_000);
    let mut w = World::new(new_host(HostConfig::default(), net(profil, 2024)));
    let c = w.add_client(Role::Glider, perfect());
    // Le Welcome peut se perdre : le Hello est répété, on attend.
    assert!(w.run_until(10_000, |w| w.clients[c].is_connected()));

    let mut interp = Interpolator::new(InterpConfig::default());
    let mut lus = 0;
    let mut previous: Option<[f64; 3]> = None;
    let mut naif: Option<[f64; 3]> = None;
    let mut previous_naif: Option<[f64; 3]> = None;
    let (mut max_saut, mut max_saut_naif, mut max_ecart) = (0.0f64, 0.0f64, 0.0f64);
    let (mut interpolees, mut extrapolees, mut figees, mut maintenues) = (0, 0, 0, 0);
    let mut images = 0;
    let debut = w.now;
    let mut prochaine_image = debut + 1_500_000; // 1,5 s de mise en route du tampon
    let mut envoyes = 0;
    while w.now < debut + 14_000_000 {
        let s = world_state(tick_at(w.now));
        if w.host.send_state(w.now, &s).unwrap() {
            envoyes += 1;
        }
        w.step();
        for e in &w.client_events[c][lus..] {
            if let ClientEvent::State {
                state,
                received_us,
                newest,
            } = e
            {
                interp.push(*received_us, state.clone());
                if *newest {
                    naif = state.aircraft(Role::Glider).map(|a| a.pos);
                }
            }
        }
        lus = w.client_events[c].len();
        if w.now >= prochaine_image {
            prochaine_image += 16_667; // 60 images/s
            images += 1;
            let t = interp.render_tick(w.now).expect("horloge de rendu");
            let sample = interp.sample(t).expect("échantillon");
            match sample.kind {
                SampleKind::Interpolated => interpolees += 1,
                SampleKind::Extrapolated => extrapolees += 1,
                SampleKind::Frozen => figees += 1,
                SampleKind::Held => maintenues += 1,
            }
            let pos = sample.state.aircraft(Role::Glider).unwrap().pos;
            if let Some(p) = previous {
                max_saut = max_saut.max(dist(p, pos));
            }
            previous = Some(pos);
            // Écart à la vérité (la trajectoire analytique au pas de rendu).
            let reel = glider_state(t / 240.0, Role::Glider, 0.0).pos;
            max_ecart = max_ecart.max(dist(pos, reel));
            // Sans interpolation : on afficherait le dernier état reçu.
            if let (Some(n), Some(pn)) = (naif, previous_naif) {
                max_saut_naif = max_saut_naif.max(dist(n, pn));
            }
            previous_naif = naif;
        }
    }
    let stats = w.host.transport().stats();
    let client = w.clients[c].stats();
    println!(
        "perte simulée {:.1} % ({} sur {} paquets de l'hôte), {} États reçus sur {} envoyés",
        100.0 * stats.lost as f64 / stats.sent as f64,
        stats.lost,
        stats.sent,
        w.client_events[c]
            .iter()
            .filter(|e| matches!(e, ClientEvent::State { .. }))
            .count(),
        envoyes
    );
    println!(
        "{images} images : {interpolees} interpolées, {extrapolees} extrapolées, {figees} figées, {maintenues} tenues ; \
         saut max {max_saut:.3} m/image (sans tampon : {max_saut_naif:.2} m), écart max à la trajectoire vraie {max_ecart:.3} m ; \
         {} paquets en retard, {} manquants à la fin",
        client.rx_late, client.rx_missing
    );
    let taux = stats.lost as f64 / stats.sent as f64;
    assert!((taux - 0.2).abs() < 0.05, "perte simulée {taux}");
    assert!(images > 700);
    // Mouvement normal : 30 m/s × 16,7 ms = 0,5 m par image. Le seuil laisse 0,15 m de marge (dont 5 % de glissement
    // d'horloge permis) ; sans tampon, le même flux fait sauter l'image de plusieurs mètres.
    assert!(max_saut < 0.70, "saut de {max_saut} m entre deux images");
    assert!(
        max_saut_naif > 1.0,
        "l'essai ne prouverait rien si le dernier état reçu suffisait ({max_saut_naif} m)"
    );
    assert!(
        max_ecart < 0.3,
        "écart à la trajectoire vraie : {max_ecart} m"
    );
    assert_eq!(figees, 0, "aucune image figée avec 20 % de perte");
    assert!(
        interpolees > images * 9 / 10,
        "{interpolees} images interpolées sur {images}"
    );
    assert!(
        client.rx_late > 10,
        "la gigue devait réordonner des paquets"
    );
}

// --- 5. coupure -------------------------------------------------------------------------------------------------

#[test]
fn la_coupure_est_detectee_apres_le_delai_et_pas_avant() {
    // Pas de ping de l'hôte : seuls les États font vivre la liaison, le dernier d'entre eux date la coupure.
    let cfg = HostConfig {
        ping_interval_us: 1_000_000_000,
        ..Default::default()
    };
    let mut w = World::new(new_host(cfg, perfect()));
    let c = w.add_client(Role::Glider, perfect());
    connect(&mut w, c);
    // Une seconde de vol normal.
    for _ in 0..1000 {
        w.host
            .send_state(w.now, &world_state(tick_at(w.now)))
            .unwrap();
        w.step();
    }
    assert!(w.clients[c].is_connected());
    let derniere_reception = w.client_events[c]
        .iter()
        .rev()
        .find_map(|e| match e {
            ClientEvent::State { received_us, .. } => Some(*received_us),
            _ => None,
        })
        .expect("des États reçus");
    // Coupure : l'hôte ne parle plus (il n'est plus ni sondé ni servi), le client continue de tourner.
    let mut deconnecte_a = None;
    for _ in 0..3000 {
        w.now += STEP_US;
        let ev = w.clients[c].poll(w.now);
        w.client_events[c].extend(ev.clone());
        if ev
            .iter()
            .any(|e| matches!(e, ClientEvent::Disconnected(Disconnect::Timeout)))
        {
            deconnecte_a = Some(w.now);
            break;
        }
        std::thread::yield_now();
    }
    let t = deconnecte_a.expect("coupure non détectée") - derniere_reception;
    println!(
        "coupure détectée {} ms après le dernier paquet reçu (délai configuré : 2000 ms)",
        t / 1000
    );
    assert!(t > 2_000_000, "détectée trop tôt : {t} µs");
    assert!(t <= 2_001_000, "détectée trop tard : {t} µs");
    assert_eq!(
        w.clients[c].status(),
        ClientStatus::Disconnected(Disconnect::Timeout)
    );
    // L'événement n'est émis qu'une fois.
    for _ in 0..100 {
        w.now += STEP_US;
        assert!(w.clients[c].poll(w.now).is_empty());
    }
}

#[test]
fn le_delai_de_coupure_est_configurable_cote_client() {
    let mut w = World::new(new_host(HostConfig::default(), perfect()));
    let addr = w.host.local_addr().unwrap();
    w.clients.push(Client::new(
        perfect(),
        addr,
        ClientConfig {
            timeout_us: 300_000,
            ..ClientConfig::new(Role::Observer)
        },
    ));
    w.client_events.push(Vec::new());
    connect(&mut w, 0);
    let debut = w.now;
    for _ in 0..400 {
        w.now += STEP_US;
        w.clients[0].poll(w.now);
    }
    assert_eq!(
        w.clients[0].status(),
        ClientStatus::Disconnected(Disconnect::Timeout)
    );
    assert!(w.now - debut >= 300_000);
}

#[test]
fn l_hote_detecte_le_client_disparu_et_libere_sa_place() {
    let cfg = HostConfig {
        timeout_us: 1_000_000,
        ..Default::default()
    };
    let mut w = World::new(new_host(cfg, perfect()));
    let c = w.add_client(Role::Tug, perfect());
    connect(&mut w, c);
    w.run(1500); // les pings du client le maintiennent en vie
    assert_eq!(w.host.clients().len(), 1);
    let rtt = w.host.clients()[0].rtt_us;
    assert!(rtt.is_some(), "l'hôte a aussi mesuré un RTT");
    // Le client « débranche » : on ne l'appelle plus.
    let t0 = w.now;
    let mut parti_a = None;
    for _ in 0..3000 {
        w.now += STEP_US;
        let ev = w.host.poll(w.now);
        if ev.iter().any(|e| {
            matches!(
                e,
                HostEvent::Left {
                    cause: LeaveCause::Timeout,
                    role: Role::Tug,
                    ..
                }
            )
        }) {
            parti_a = Some(w.now);
            break;
        }
        std::thread::yield_now();
    }
    let t = parti_a.expect("départ non détecté") - t0;
    println!(
        "client disparu : détecté {} ms après son dernier paquet (délai 1000 ms)",
        t / 1000
    );
    assert!(
        (1_000_000 - 520_000..=1_000_000 + 30_000).contains(&t),
        "{t}"
    );
    assert!(w.host.clients().is_empty());
    // Le rôle est de nouveau disponible.
    let d = w.add_client(Role::Tug, perfect());
    connect(&mut w, d);
}

#[test]
fn l_arret_de_l_hote_previent_les_clients() {
    let mut w = World::new(new_host(HostConfig::default(), perfect()));
    let a = w.add_client(Role::Glider, perfect());
    let b = w.add_client(Role::Observer, perfect());
    connect(&mut w, a);
    connect(&mut w, b);
    w.host.shutdown(w.now);
    assert!(w.run_until(1000, |w| {
        w.clients
            .iter()
            .all(|c| matches!(c.status(), ClientStatus::Disconnected(_)))
    }));
    assert_eq!(
        w.clients[a].status(),
        ClientStatus::Disconnected(Disconnect::Host(ByeReason::HostStopped))
    );
}

// --- 6. deux clients simultanés -----------------------------------------------------------------------------------

#[test]
fn remorqueur_et_planeur_simultanes_sans_interference() {
    let mut w = World::new(new_host(HostConfig::default(), perfect()));
    let tug = w.add_client(Role::Tug, perfect());
    let glider = w.add_client(Role::Glider, perfect());
    let obs = w.add_client(Role::Observer, perfect());
    for c in [tug, glider, obs] {
        connect(&mut w, c);
    }
    assert_eq!(w.host.clients().len(), 3);
    let mut envoyes = [0u32; 2];
    let mut n = 0u64;
    let mut prochain = w.now;
    while envoyes[0] < 300 {
        // Commandes à 60 Hz ; les pas du remorqueur sont ≡ 1 (mod 4), ceux du planeur ≡ 2 : l'acquittement
        // de chacun ne peut pas être confondu avec celui de l'autre.
        if w.now >= prochain {
            prochain += 16_667;
            n += 1;
            let t = NetControls {
                tug_throttle: 0.5,
                tug_turn: 0.25,
                ..Default::default()
            };
            let g = NetControls {
                roll: -0.3,
                release: 1.0,
                ..Default::default()
            };
            if w.clients[tug].send_input(w.now, n * 4 + 1, t).unwrap() {
                envoyes[0] += 1;
            }
            if w.clients[glider].send_input(w.now, n * 4 + 2, g).unwrap() {
                envoyes[1] += 1;
            }
            // L'observateur ne pilote rien : son envoi est refusé côté client, et un paquet forgé serait ignoré.
            assert_eq!(
                w.clients[obs].send_input(w.now, n * 4 + 3, NetControls::default()),
                Ok(false)
            );
        }
        w.host
            .send_state(w.now, &world_state(tick_at(w.now)))
            .unwrap();
        w.step();
    }
    w.run(100);
    assert_eq!(envoyes, [300, 300]);
    let (mut vus_tug, mut vus_glider) = (Vec::new(), Vec::new());
    for e in &w.host_events {
        if let HostEvent::Input {
            role,
            tick,
            controls,
            client,
        } = e
        {
            match role {
                Role::Tug => {
                    assert_eq!(*client, w.host.client_with_role(Role::Tug).unwrap().id);
                    assert_eq!((controls.tug_throttle, controls.tug_turn), (0.5, 0.25));
                    assert_eq!(
                        controls.roll, 0.0,
                        "les commandes du planeur n'ont pas fuité"
                    );
                    vus_tug.push(*tick);
                }
                Role::Glider => {
                    assert_eq!((controls.roll, controls.release), (-0.3, 1.0));
                    assert_eq!(controls.tug_throttle, 1.0, "défaut du remorqueur intact");
                    vus_glider.push(*tick);
                }
                Role::Observer => panic!("un observateur ne produit pas de commandes"),
            }
        }
    }
    assert_eq!(vus_tug.len(), 300);
    assert_eq!(vus_glider.len(), 300);
    assert!(vus_tug.windows(2).all(|p| p[0] < p[1]));
    assert!(vus_tug.iter().all(|t| t % 4 == 1));
    assert!(vus_glider.iter().all(|t| t % 4 == 2));
    // Chacun voit les deux avions et l'acquittement de SES commandes.
    for (c, mod4) in [(tug, 1u64), (glider, 2)] {
        let dernier = w.client_events[c]
            .iter()
            .rev()
            .find_map(|e| match e {
                ClientEvent::State { state, .. } => Some(state.clone()),
                _ => None,
            })
            .expect("états reçus");
        assert_eq!(dernier.aircraft.len(), 2);
        assert_eq!(dernier.acked_input_tick % 4, mod4, "acquittement croisé");
        assert!(dernier.acked_input_tick >= 298 * 4);
    }
    let infos = w.host.clients();
    assert_eq!(infos.iter().filter(|i| i.role.is_pilot()).count(), 2);
    let obs_info = infos.iter().find(|i| i.role == Role::Observer).unwrap();
    assert_eq!(obs_info.last_input_tick, 0);
    // L'observateur reçoit les États comme les autres.
    assert!(
        w.client_events[obs]
            .iter()
            .filter(|e| matches!(e, ClientEvent::State { .. }))
            .count()
            > 100
    );
    // Chaque client a un RTT mesuré.
    for c in [tug, glider, obs] {
        assert!(w.clients[c].rtt_us().is_some());
    }
}

// --- 7. redondance des commandes ----------------------------------------------------------------------------------

#[test]
fn les_quatre_dernieres_commandes_compensent_la_perte() {
    let mut w = World::new(new_host(HostConfig::default(), perfect()));
    // 25 % de perte sur le chemin client → hôte (le Hello est répété jusqu'à ce qu'il passe).
    let addr = w.host.local_addr().unwrap();
    w.clients.push(Client::new(
        net(NetProfile::lossy(0.25, 0, 0), 77),
        addr,
        ClientConfig::new(Role::Glider),
    ));
    w.client_events.push(Vec::new());
    let c = 0;
    assert!(w.run_until(20_000, |w| w.clients[c].is_connected()));
    let avant = w
        .host_events
        .iter()
        .filter(|e| matches!(e, HostEvent::Input { .. }))
        .count();
    assert_eq!(avant, 0);
    let mut prochain = w.now;
    let mut n = 0u64;
    while n < 600 {
        if w.now >= prochain {
            prochain += 16_667;
            n += 1;
            let ctl = NetControls {
                roll: (n % 100) as f32 / 100.0,
                ..Default::default()
            };
            w.clients[c].send_input(w.now, n, ctl).unwrap();
        }
        w.step();
    }
    w.run(100);
    let ticks: Vec<u64> = w
        .host_events
        .iter()
        .filter_map(|e| match e {
            HostEvent::Input { tick, controls, .. } => {
                assert_eq!(controls.roll, (tick % 100) as f32 / 100.0);
                Some(*tick)
            }
            _ => None,
        })
        .collect();
    assert!(ticks.windows(2).all(|p| p[0] < p[1]), "ordre et unicité");
    let paquets_recus = w.host.clients()[0].stats.rx_packets;
    println!(
        "perte simulée 25 % des paquets de commandes : {} pas de commandes reçus sur 600 ({} paquets reçus) ; sans redondance on en attendrait ≈ 450",
        ticks.len(),
        paquets_recus
    );
    assert!(ticks.len() >= 590, "{} pas reçus sur 600", ticks.len());
    assert!(
        paquets_recus < 520,
        "la perte a bien eu lieu : {paquets_recus} paquets"
    );
    assert_eq!(w.host.clients()[0].last_input_tick, *ticks.last().unwrap());
}

// --- 8. doublons et retards au niveau du réseau --------------------------------------------------------------------

#[test]
fn les_paquets_dupliques_sont_jetes_et_les_retardataires_comptes() {
    let profil = NetProfile {
        duplicate: 0.3,
        reorder: 0.2,
        reorder_extra_us: 40_000,
        ..NetProfile::lossy(0.0, 2_000, 4_000)
    };
    let mut w = World::new(new_host(HostConfig::default(), net(profil, 31)));
    let c = w.add_client(Role::Observer, perfect());
    assert!(w.run_until(10_000, |w| w.clients[c].is_connected()));
    let mut n = 0;
    while n < 400 {
        if w.host
            .send_state(w.now, &world_state(tick_at(w.now)))
            .unwrap()
        {
            n += 1;
        }
        w.step();
    }
    w.run(300);
    let mut ticks: Vec<u64> = w.client_events[c]
        .iter()
        .filter_map(|e| match e {
            ClientEvent::State { state, .. } => Some(state.tick),
            _ => None,
        })
        .collect();
    let st = w.clients[c].stats();
    println!(
        "doublons jetés : {}, paquets en retard acceptés : {}, États périmés : {}",
        st.rx_duplicates, st.rx_late, st.rx_stale_states
    );
    assert!(st.rx_duplicates > 30);
    assert!(st.rx_late > 10);
    assert_eq!(st.rx_missing, 0, "rien n'est perdu, tout est arrivé");
    let total = ticks.len();
    ticks.sort_unstable();
    ticks.dedup();
    assert_eq!(
        ticks.len(),
        total,
        "aucun État livré deux fois à l'appelant"
    );
    assert_eq!(total, 400);
}

// --- 9. RTT -------------------------------------------------------------------------------------------------------

#[test]
fn le_rtt_estime_suit_le_retard_du_reseau() {
    // 20 ms dans chaque sens, sans gigue : RTT = 40 ms (à la milliseconde virtuelle près).
    let p = NetProfile::lossy(0.0, 20_000, 0);
    let mut w = World::new(new_host(HostConfig::default(), net(p, 1)));
    let c = w.add_client(Role::Glider, net(p, 2));
    connect(&mut w, c);
    w.run(5_000);
    let r = w.clients[c].rtt_us().expect("RTT client");
    let h = w.host.clients()[0].rtt_us.expect("RTT hôte");
    println!("RTT simulé de 40 ms : client {r} µs, hôte {h} µs");
    for v in [r, h] {
        assert!((40_000..=42_500).contains(&v), "RTT {v} µs");
    }
    assert!(w.clients[c].rtt().samples() >= 8);
}

#[test]
fn le_rtt_reel_sur_la_boucle_locale() {
    let clock = Clock::new();
    let mut host = new_host(HostConfig::default(), perfect());
    let addr = host.local_addr().unwrap();
    let mut client = Client::new(
        perfect(),
        addr,
        ClientConfig {
            ping_interval_us: 5_000,
            ..ClientConfig::new(Role::Glider)
        },
    );
    let fin = clock.now_us() + 600_000;
    while clock.now_us() < fin {
        let now = clock.now_us();
        host.poll(now);
        client.poll(now);
        std::thread::sleep(Duration::from_micros(100));
    }
    let r = client.rtt();
    println!(
        "RTT réel (boucle locale, {} mesures) : min {} µs, lissé {} µs, gigue {} µs",
        r.samples(),
        r.min_us().unwrap(),
        r.smoothed_us().unwrap(),
        r.jitter_us().unwrap()
    );
    assert!(r.samples() >= 10);
    assert!(r.smoothed_us().unwrap() < 50_000, "boucle locale : < 50 ms");
}
