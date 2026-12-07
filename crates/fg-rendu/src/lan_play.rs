//! Jeu en réseau local (ADR 0006) : `--heberger [port]` et `--rejoindre ip:port [--role …]`.
//!
//! * **Hôte** : il fait tourner le cœur comme d'habitude et pilote le planeur. Un client qui rejoint en « remorqueur »
//!   prend les commandes du remorqueur (virage, gaz, tangage) ; sans client, l'IA du remorqueur reste aux commandes.
//!   L'hôte est la seule source de vérité : il fusionne les commandes par rôle (`fg_lan::merge_controls`) et diffuse l'état.
//! * **Client** : aucune simulation locale. Il envoie les commandes de son rôle, reçoit l'état, l'interpole (100 ms de
//!   retard de rendu) et l'affiche. Les instruments qui ne voyagent pas sur le réseau (vitesse air, facteur de charge,
//!   nœuds du câble, nuages) ne sont pas ceux de l'hôte : voir l'ADR 0006 §7.
//!
//! Pas d'essai sur deux machines réelles à ce jour (boucle locale et réseau dégradé simulé dans `fg-net` et `fg-lan`).

use std::net::ToSocketAddrs;
use std::time::Instant;

use bevy::prelude::*;
use fg_lan::{
    LanViewer, LanViewerConfig, PartialControls, Pose, controls_from_role, euler_of,
    has_foreign_commands, merge_controls, partial_from_controls, state_from_snapshot,
};
use fg_net::discovery::{self, Announcement, Responder};
use fg_net::protocol::CableStatus;
use fg_net::{ClientConfig, Host, HostConfig, HostEvent, Role, UdpTransport};
use fg_sim::{Controls, Snapshot, Status, TowStatus};

use crate::{Args, Clock, Stick};

/// Port UDP par défaut de l'hôte.
pub const DEFAULT_PORT: u16 = 4777;

/// Côté hôte : sockets, commandes reçues par rôle.
pub struct HostSide {
    host: Host<UdpTransport>,
    /// Répond aux recherches de parties (`--rejoindre auto`, `--parties`) ; absent si le port de découverte est pris.
    discovery: Option<Responder>,
    game_port: u16,
    tug: Option<PartialControls>,
    glider: Option<PartialControls>,
    last_tick_tug: u64,
    last_tick_glider: u64,
    start: Instant,
}

/// Côté client : le visualiseur interpolé et le rôle joué.
pub struct ClientSide {
    /// Absent tant que la boucle de rendu n'est pas stable (le démarrage fige la fenêtre plusieurs secondes : l'hôte nous
    /// croirait parti), et recréé après une coupure (reconnexion automatique).
    viewer: Option<LanViewer<UdpTransport>>,
    host: std::net::SocketAddr,
    role: Role,
    start: Instant,
    /// Images consécutives assez rapides (< 50 ms) ; la connexion s'ouvre à 60.
    stable_frames: u32,
    /// Instant (s, horloge de Bevy) de la dernière tentative de reconnexion.
    last_try: f64,
}

/// Silence toléré par l'hôte avant de déclarer un client parti : large, car une fenêtre peut se figer quelques secondes
/// (chargement du relief) sans que la partie soit perdue.
const HOST_TIMEOUT_US: u64 = 8_000_000;

fn make_viewer(host: std::net::SocketAddr, role: Role) -> Option<LanViewer<UdpTransport>> {
    let t = UdpTransport::bind(("0.0.0.0", 0)).ok()?;
    Some(LanViewer::new(
        t,
        host,
        ClientConfig::new(role),
        LanViewerConfig::default(),
    ))
}

/// Mode réseau de cette instance.
#[derive(Resource, Default)]
pub enum Lan {
    #[default]
    Off,
    Host(Box<HostSide>),
    Client(Box<ClientSide>),
}

fn now_us(start: Instant) -> u64 {
    start.elapsed().as_micros() as u64
}

/// Cibles d'une recherche de parties : diffusion sur le réseau local, et cette machine (hôte lancé à côté).
fn scan_targets() -> [std::net::SocketAddr; 2] {
    [
        discovery::broadcast_target(),
        std::net::SocketAddr::from(([127, 0, 0, 1], discovery::DISCOVERY_PORT)),
    ]
}

/// Parties trouvées en 1,5 s (adresse de jeu et annonce).
pub fn scan_games() -> Vec<(std::net::SocketAddr, Announcement)> {
    discovery::scan(&scan_targets(), std::time::Duration::from_millis(1500)).unwrap_or_default()
}

/// Première partie trouvée (`--rejoindre auto`).
fn find_game() -> Option<std::net::SocketAddr> {
    let games = scan_games();
    match games.first() {
        Some((addr, a)) => {
            eprintln!(
                "partie trouvée : « {} » à {addr} ({} joueur(s))",
                a.name, a.players
            );
            Some(*addr)
        }
        None => {
            eprintln!("aucune partie trouvée sur le réseau local (l'hôte lance `--heberger`)");
            None
        }
    }
}

/// Rôle demandé par `--role` (remorqueur par défaut pour un client).
pub fn parse_role(s: &str) -> Option<Role> {
    match s {
        "remorqueur" | "tug" => Some(Role::Tug),
        "planeur" | "glider" => Some(Role::Glider),
        "observateur" | "observer" => Some(Role::Observer),
        _ => None,
    }
}

impl Lan {
    /// Construit le mode réseau d'après la ligne de commande ; `Off` si aucune option, ou si la prise réseau échoue.
    pub fn from_args(args: &Args) -> Self {
        if let Some(port) = args.lan_host {
            return match UdpTransport::bind(("0.0.0.0", port)) {
                Ok(t) => {
                    eprintln!(
                        "hôte LAN : UDP, port {port} ; un second joueur lance `fg-rendu --rejoindre <votre-ip>:{port}` (autoriser le pare-feu Windows)"
                    );
                    let cfg = HostConfig {
                        local_role: Some(Role::Glider),
                        timeout_us: HOST_TIMEOUT_US,
                        ..HostConfig::default()
                    };
                    let discovery = Responder::bind(("0.0.0.0", discovery::DISCOVERY_PORT)).ok();
                    if discovery.is_none() {
                        eprintln!(
                            "découverte LAN indisponible (port UDP {} pris) : les clients devront taper l'adresse",
                            discovery::DISCOVERY_PORT
                        );
                    }
                    Lan::Host(Box::new(HostSide {
                        host: Host::new(t, cfg),
                        discovery,
                        game_port: port,
                        tug: None,
                        glider: None,
                        last_tick_tug: 0,
                        last_tick_glider: 0,
                        start: Instant::now(),
                    }))
                }
                Err(e) => {
                    eprintln!("hôte LAN impossible (port {port}) : {e}");
                    Lan::Off
                }
            };
        }
        if let Some(addr) = args.lan_join.as_deref() {
            let role = args
                .lan_role
                .as_deref()
                .and_then(parse_role)
                .unwrap_or(Role::Tug);
            let found = if addr == "auto" {
                find_game()
            } else {
                addr.to_socket_addrs().ok().and_then(|mut a| a.next())
            };
            let Some(host) = found else {
                eprintln!(
                    "adresse de l'hôte illisible ou aucune partie trouvée : {addr} (attendu ip:port ou auto)"
                );
                return Lan::Off;
            };
            eprintln!(
                "client LAN : connexion à {host} en tant que {role:?} dès que la fenêtre est stable"
            );
            return Lan::Client(Box::new(ClientSide {
                viewer: None,
                host,
                role,
                start: Instant::now(),
                stable_frames: 0,
                last_try: -10.0,
            }));
        }
        Lan::Off
    }

    /// Ce client ne simule pas : le cœur local reste figé.
    pub fn is_client(&self) -> bool {
        matches!(self, Lan::Client(_))
    }

    /// Ligne d'état pour le HUD.
    pub fn label(&self) -> Option<String> {
        match self {
            Lan::Off => None,
            Lan::Host(h) => {
                let n = h.host.clients().len();
                Some(format!(
                    "LAN HÔTE : {n} joueur(s) connecté(s){}",
                    if n == 0 { " (attente)" } else { "" }
                ))
            }
            Lan::Client(c) => Some(match &c.viewer {
                None => format!("LAN CLIENT ({:?}) : en attente", c.role),
                Some(v) => format!(
                    "LAN CLIENT ({:?}) : {:?}{}",
                    c.role,
                    v.status(),
                    v.client()
                        .rtt_us()
                        .map(|r| format!(", {:.0} ms", r as f64 / 1000.0))
                        .unwrap_or_default()
                ),
            }),
        }
    }
}

impl HostSide {
    fn on_event(&mut self, ev: &HostEvent) {
        match ev {
            HostEvent::Input {
                role,
                tick,
                controls,
                ..
            } => {
                let (slot, last) = match role {
                    Role::Glider => (&mut self.glider, &mut self.last_tick_glider),
                    Role::Tug => (&mut self.tug, &mut self.last_tick_tug),
                    Role::Observer => return,
                };
                if *tick <= *last {
                    return;
                }
                *last = *tick;
                if has_foreign_commands(*role, controls) {
                    eprintln!(
                        "LAN : un client {role:?} a envoyé des commandes d'un autre rôle (ignorées)"
                    );
                }
                *slot = Some(controls_from_role(*role, controls));
            }
            HostEvent::Joined { role, .. } => {
                eprintln!("LAN : un joueur a rejoint en {role:?}");
                match role {
                    Role::Tug => {
                        self.tug = None;
                        self.last_tick_tug = 0;
                    }
                    Role::Glider => {
                        self.glider = None;
                        self.last_tick_glider = 0;
                    }
                    Role::Observer => {}
                }
            }
            HostEvent::Left { role, .. } => {
                eprintln!("LAN : le joueur {role:?} est parti (l'IA reprend)");
                match role {
                    Role::Tug => {
                        self.tug = None;
                        self.last_tick_tug = 0;
                    }
                    Role::Glider => {
                        self.glider = None;
                        self.last_tick_glider = 0;
                    }
                    Role::Observer => {}
                }
            }
            HostEvent::Refused { reason, .. } => eprintln!("LAN : connexion refusée ({reason:?})"),
        }
    }

    /// Fusionne les commandes locales du planeur avec celles du client remorqueur (s'il y en a un).
    pub fn merge(&self, local: &Controls) -> Controls {
        // Le joueur local de l'hôte tient le planeur (un client planeur serait refusé : le rôle est pris).
        let glider = Some(partial_from_controls(Role::Glider, local));
        merge_controls(glider, self.tug)
    }
}

/// Réseau de l'hôte : reçoit les commandes avant le pas de simulation.
pub fn host_poll(mut lan: ResMut<Lan>) {
    let _prof = crate::prof::scope("lan_play::host_poll");
    if let Lan::Host(h) = &mut *lan {
        if let Some(r) = &h.discovery {
            r.poll(&Announcement {
                game_port: h.game_port,
                players: h.host.clients().len().min(255) as u8,
                name: "flight-glider".into(),
            });
        }
        let events = h.host.poll(now_us(h.start));
        for ev in &events {
            h.on_event(ev);
        }
    }
}

/// Envoie l'état de l'hôte (appelé après les pas de simulation de l'image).
pub fn host_send(lan: &mut Lan, snap: &Snapshot) {
    if let Lan::Host(h) = lan {
        let state = state_from_snapshot(snap, snap.tick);
        let _ = h.host.send_state(now_us(h.start), &state);
    }
}

/// Snapshot affichable à partir d'une pose réseau (le reste vient du modèle `template`, sans valeur pour ces champs).
fn snapshot_from_pose(template: &Snapshot, p: &Pose, ground: &dyn Fn(f64, f64) -> f64) -> Snapshot {
    let mut s = *template;
    if let Some(g) = p.glider {
        s.pos = g.pos;
        s.vel = g.vel;
        s.quat = g.quat;
        let (heading, pitch, bank) = euler_of(g.quat);
        s.heading = heading;
        s.pitch = pitch;
        s.bank = bank;
        s.airspeed = g.ground_speed();
        s.vario = g.vel.z;
        s.te_vario = g.vel.z;
        s.agl = g.agl(ground);
        s.status = Status::Flying;
        s.tick = p.tick as u64;
    }
    match (p.tug, p.glider, s.tow.as_mut()) {
        (Some(t), Some(g), Some(tow)) => {
            tow.tug_pos = t.pos;
            tow.tug_vel = t.vel;
            tow.tug_quat = t.quat;
            let (heading, _, bank) = euler_of(t.quat);
            tow.tug_heading = heading;
            tow.tug_bank = bank;
            tow.tension = f64::from(p.cable.tension_n);
            tow.status = match p.cable.status {
                CableStatus::Released => TowStatus::Released,
                CableStatus::Broken => TowStatus::Broken,
                _ => TowStatus::Attached,
            };
            tow.phase = match p.cable.status {
                CableStatus::Released => fg_sim::TowPhase::Released,
                CableStatus::Broken => fg_sim::TowPhase::Broken,
                _ if tow.tug_on_runway => fg_sim::TowPhase::TakeoffRoll,
                _ => fg_sim::TowPhase::Climb,
            };
            // Le réseau ne porte pas les nœuds du câble : un fil droit du remorqueur au planeur.
            let n = tow.nodes.len();
            for (i, node) in tow.nodes.iter_mut().enumerate() {
                *node = t.pos.lerp(g.pos, i as f64 / (n - 1) as f64);
            }
        }
        (_, _, Some(_)) if p.cable.status == CableStatus::Absent => s.tow = None,
        _ => {}
    }
    s
}

/// Client : envoie les commandes de son rôle, reçoit et affiche l'état interpolé de l'hôte.
pub fn client_frame(
    mut lan: ResMut<Lan>,
    mut clock: ResMut<Clock>,
    stick: Res<Stick>,
    time: Res<Time>,
    mut last_log: Local<f64>,
) {
    let _prof = crate::prof::scope("lan_play::client_frame");
    let Lan::Client(c) = &mut *lan else { return };
    let t = time.elapsed_secs_f64();
    // Connexion différée : on attend 60 images rapides d'affilée ; reconnexion automatique après une coupure.
    if time.delta_secs() < 0.05 {
        c.stable_frames = c.stable_frames.saturating_add(1);
    } else {
        c.stable_frames = 0;
    }
    let dropped = c
        .viewer
        .as_ref()
        .is_some_and(|v| matches!(v.status(), fg_net::ClientStatus::Disconnected(_)));
    if dropped && t - c.last_try >= 2.0 {
        eprintln!("LAN client : liaison perdue, nouvelle tentative");
        c.viewer = None;
        c.stable_frames = 60;
    }
    if c.viewer.is_none() && c.stable_frames >= 60 {
        c.viewer = make_viewer(c.host, c.role);
        c.last_try = t;
        c.start = Instant::now();
    }
    let Some(viewer) = c.viewer.as_mut() else {
        return;
    };
    // Journal de la liaison toutes les 5 s (diagnostic sans fenêtre).
    if t - *last_log >= 5.0 {
        *last_log = t;
        eprintln!(
            "LAN client : {:?}, {} états reçus, RTT {}",
            viewer.status(),
            viewer.states_received(),
            viewer
                .client()
                .rtt_us()
                .map_or("?".into(), |r| format!("{:.1} ms", r as f64 / 1000.0))
        );
    }
    let controls = Controls {
        roll: stick.roll,
        pitch: stick.pitch,
        airbrake: stick.brake,
        rudder: stick.rudder,
        release: stick.release,
        flap: stick.flap,
        gear: 1.0 - stick.gear_up,
        tug_turn: stick.roll,
        tug_throttle: 1.0 - stick.tug_throttle_cut,
        tug_pitch: stick.pitch,
        ..Controls::default()
    };
    let Some(pose) = viewer.frame(now_us(c.start), &controls) else {
        return;
    };
    let ground = clock.sim.ground.clone();
    let snap = snapshot_from_pose(&clock.cur, &pose, &|x, y| ground.height(x, y));
    clock.prev = snap;
    clock.cur = snap;
    clock.acc = 0.0;
}

#[cfg(test)]
mod tests {
    use super::*;
    use fg_sim::{Scenario, Sim};

    fn modele() -> Snapshot {
        Sim::new(Scenario::remorque()).snapshot()
    }

    #[test]
    fn les_roles_se_lisent_en_francais_et_en_anglais() {
        assert_eq!(parse_role("remorqueur"), Some(Role::Tug));
        assert_eq!(parse_role("planeur"), Some(Role::Glider));
        assert_eq!(parse_role("observateur"), Some(Role::Observer));
        assert_eq!(parse_role("tug"), Some(Role::Tug));
        assert_eq!(parse_role("capitaine"), None);
    }

    #[test]
    fn une_pose_reseau_se_retrouve_dans_le_snapshot() {
        let m = modele();
        let pose = fg_lan::pose_from_state(&state_from_snapshot(&m, m.tick));
        let s = snapshot_from_pose(&m, &pose, &|_, _| 0.0);
        assert!((s.pos - m.pos).length() < 1e-6, "{:?} {:?}", s.pos, m.pos);
        let (tug, tug_ref) = (s.tow.unwrap(), m.tow.unwrap());
        assert!((tug.tug_pos - tug_ref.tug_pos).length() < 1e-6);
        // Fil droit entre le remorqueur et le planeur : premier nœud au remorqueur, dernier au planeur.
        assert!((tug.nodes[0] - tug_ref.tug_pos).length() < 1e-6);
        assert!((tug.nodes[tug.nodes.len() - 1] - m.pos).length() < 1e-6);
        assert!(s.agl.is_finite() && s.airspeed.is_finite());
    }

    #[test]
    fn sans_aeronef_le_snapshot_ne_change_pas() {
        let m = modele();
        let pose = Pose {
            tick: 0.0,
            glider: None,
            tug: None,
            cable: Default::default(),
        };
        let s = snapshot_from_pose(&m, &pose, &|_, _| 0.0);
        assert_eq!(s.pos, m.pos);
    }
}
