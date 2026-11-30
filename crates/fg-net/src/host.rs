//! L'hôte autoritaire (ADR 0006, option A) : il attribue les rôles, reçoit les commandes des clients, leur envoie les
//! instantanés de l'état qu'il calcule, détecte ceux qui disparaissent et mesure leur RTT.
//!
//! Aucun fil d'exécution : l'appelant (la boucle du simulateur) appelle [`Host::poll`] aussi souvent que possible
//! (au moins une fois par image) puis [`Host::send_state`] après chaque pas ou groupe de pas. Le temps est celui que
//! l'appelant passe (`now_us`, microsecondes monotones).

use std::net::SocketAddr;

use crate::link::{LinkStats, RttEstimator, SeqClass, SeqTracker};
use crate::protocol::{
    ByeReason, DecodeError, EncodeError, Header, InputEntry, Message, NetControls, NetState,
    RefuseReason, Role, Welcome, decode, encode,
};
use crate::transport::{RECV_BUFFER, Transport};

/// Identifiant d'un client connecté (= identifiant de session des paquets).
pub type ClientId = u32;

/// Datagrammes lus au plus par appel de `poll` (borne le temps passé si quelqu'un inonde l'hôte).
const MAX_RX_PER_POLL: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HostConfig {
    /// Fréquence d'envoi des `State` (Hz). Par défaut 60 ; 0 est ramené à 1.
    pub state_hz: u32,
    /// Silence d'un client au-delà duquel il est déclaré parti (µs). Par défaut 2 s.
    pub timeout_us: u64,
    /// Intervalle entre deux `Ping` à chaque client (µs). Par défaut 500 ms.
    pub ping_interval_us: u64,
    /// Nombre d'observateurs acceptés.
    pub max_observers: usize,
    /// Rôle tenu par le joueur local de l'hôte (aucun client ne peut le demander).
    pub local_role: Option<Role>,
}

impl Default for HostConfig {
    fn default() -> Self {
        Self {
            state_hz: 60,
            timeout_us: 2_000_000,
            ping_interval_us: 500_000,
            max_observers: 8,
            local_role: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeaveCause {
    /// Le client a envoyé `Bye` (ou s'est reconnecté sous un autre rôle).
    Bye,
    /// Le client s'est tu plus longtemps que le délai d'attente.
    Timeout,
}

#[derive(Clone, Debug, PartialEq)]
pub enum HostEvent {
    Joined {
        client: ClientId,
        role: Role,
        addr: SocketAddr,
    },
    Refused {
        addr: SocketAddr,
        reason: RefuseReason,
    },
    Left {
        client: ClientId,
        role: Role,
        cause: LeaveCause,
    },
    /// Commandes d'un joueur, **une seule fois** par pas (les doublons de la redondance sont éliminés), dans l'ordre
    /// croissant des pas. Un pas déjà dépassé qui arrive en retard est ignoré.
    Input {
        client: ClientId,
        role: Role,
        tick: u64,
        controls: NetControls,
    },
}

/// Vue d'un client connecté.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClientInfo {
    pub id: ClientId,
    pub role: Role,
    pub addr: SocketAddr,
    /// RTT lissé mesuré par l'hôte (µs), après le premier `Pong`.
    pub rtt_us: Option<u64>,
    /// Dernier pas de commandes reçu (0 si aucun).
    pub last_input_tick: u64,
    /// Dernières commandes reçues.
    pub last_controls: Option<NetControls>,
    /// Dernier pas d'instantané que le client dit avoir reçu.
    pub last_known_state_tick: u64,
    pub stats: LinkStats,
}

struct Slot {
    id: ClientId,
    addr: SocketAddr,
    role: Role,
    nonce: u32,
    last_rx_us: u64,
    next_ping_us: u64,
    in_seq: SeqTracker,
    out_seq: u32,
    last_input_tick: u64,
    last_controls: Option<NetControls>,
    last_known_state_tick: u64,
    rtt: RttEstimator,
    stats: LinkStats,
}

pub struct Host<T: Transport> {
    transport: T,
    cfg: HostConfig,
    slots: Vec<Slot>,
    next_session: u32,
    tick: u64,
    next_state_us: Option<u64>,
    buf: Vec<u8>,
    stats: LinkStats,
}

impl<T: Transport> Host<T> {
    pub fn new(transport: T, mut cfg: HostConfig) -> Self {
        cfg.state_hz = cfg.state_hz.max(1);
        Self {
            transport,
            cfg,
            slots: Vec::new(),
            next_session: 1,
            tick: 0,
            next_state_us: None,
            buf: vec![0u8; RECV_BUFFER],
            stats: LinkStats::default(),
        }
    }

    pub fn local_addr(&self) -> std::io::Result<SocketAddr> {
        self.transport.local_addr()
    }

    /// Le transport (pour lire les compteurs d'une enveloppe de test, par exemple).
    pub fn transport(&self) -> &T {
        &self.transport
    }

    pub fn config(&self) -> &HostConfig {
        &self.cfg
    }

    /// Compteurs globaux (tous clients confondus, y compris les datagrammes d'inconnus).
    pub fn stats(&self) -> LinkStats {
        self.stats
    }

    /// Horloge de simulation de l'hôte (celle du dernier `State` envoyé), écrite dans l'en-tête des paquets.
    pub fn tick(&self) -> u64 {
        self.tick
    }

    pub fn set_tick(&mut self, tick: u64) {
        self.tick = tick;
    }

    /// Clients connectés, dans l'ordre d'arrivée.
    pub fn clients(&self) -> Vec<ClientInfo> {
        self.slots
            .iter()
            .map(|s| {
                let mut stats = s.stats;
                stats.rx_missing = s.in_seq.missing();
                ClientInfo {
                    id: s.id,
                    role: s.role,
                    addr: s.addr,
                    rtt_us: s.rtt.smoothed_us(),
                    last_input_tick: s.last_input_tick,
                    last_controls: s.last_controls,
                    last_known_state_tick: s.last_known_state_tick,
                    stats,
                }
            })
            .collect()
    }

    /// Le client qui tient ce rôle, s'il y en a un (le joueur local de l'hôte n'est pas un client).
    pub fn client_with_role(&self, role: Role) -> Option<ClientInfo> {
        self.clients().into_iter().find(|c| c.role == role)
    }

    /// Traite tout ce qui est arrivé, détecte les coupures et envoie les pings. À appeler à chaque tour de boucle.
    pub fn poll(&mut self, now_us: u64) -> Vec<HostEvent> {
        let mut events = Vec::new();
        for _ in 0..MAX_RX_PER_POLL {
            let (n, from) = match self.transport.recv_from(&mut self.buf, now_us) {
                Ok(Some(r)) => r,
                Ok(None) | Err(_) => break,
            };
            self.stats.rx_packets += 1;
            match decode(&self.buf[..n]) {
                Ok(p) => self.handle(now_us, from, p.header, p.message, &mut events),
                Err(e) => {
                    self.stats.rx_rejected += 1;
                    // Un client d'une autre version qui se présente reçoit un refus lisible (dans notre version).
                    if let DecodeError::UnsupportedVersion(_) = e
                        && self.buf[5] == 1
                    {
                        let w = Message::Welcome(Welcome {
                            nonce: 0,
                            result: Err(RefuseReason::UnsupportedVersion),
                            state_hz: 0,
                        });
                        self.send_unattached(now_us, from, &w);
                        events.push(HostEvent::Refused {
                            addr: from,
                            reason: RefuseReason::UnsupportedVersion,
                        });
                    }
                }
            }
        }
        self.expire_and_ping(now_us, &mut events);
        events
    }

    /// Envoie un instantané à chaque client, si l'intervalle de `state_hz` est écoulé depuis le dernier. Renvoie
    /// `true` s'il est parti. Chaque client reçoit sa propre copie (avec l'acquittement de ses commandes).
    pub fn send_state(&mut self, now_us: u64, state: &NetState) -> Result<bool, EncodeError> {
        let interval = 1_000_000 / u64::from(self.cfg.state_hz);
        if let Some(due) = self.next_state_us
            && now_us < due
        {
            return Ok(false);
        }
        self.next_state_us = Some(match self.next_state_us {
            // On garde la cadence, mais après une longue pause on repart de maintenant.
            Some(due) if now_us < due + interval => due + interval,
            _ => now_us + interval,
        });
        self.tick = state.tick;
        for idx in 0..self.slots.len() {
            let mut s = state.clone();
            s.acked_input_tick = self.slots[idx].last_input_tick;
            self.send_to_slot(idx, now_us, &Message::State(s))?;
        }
        Ok(true)
    }

    /// Prévient tous les clients que la partie s'arrête et les oublie.
    pub fn shutdown(&mut self, now_us: u64) {
        for idx in 0..self.slots.len() {
            let _ = self.send_to_slot(idx, now_us, &Message::Bye(ByeReason::HostStopped));
        }
        self.slots.clear();
    }

    // -----------------------------------------------------------------------------------------------------------

    fn handle(
        &mut self,
        now_us: u64,
        from: SocketAddr,
        header: Header,
        message: Message,
        events: &mut Vec<HostEvent>,
    ) {
        if let Message::Hello(h) = message {
            self.on_hello(now_us, from, h.role, h.nonce, events);
            return;
        }
        let Some(idx) = self.slots.iter().position(|s| s.addr == from) else {
            // Inconnu (hôte redémarré, ou client trop longtemps silencieux) : on le lui dit, sauf s'il part.
            if !matches!(message, Message::Bye(_)) {
                self.send_unattached(now_us, from, &Message::Bye(ByeReason::UnknownSession));
            }
            return;
        };
        if self.slots[idx].id != header.session {
            self.stats.rx_rejected += 1;
            return;
        }
        let slot = &mut self.slots[idx];
        slot.last_rx_us = now_us;
        slot.stats.rx_packets += 1;
        match slot.in_seq.observe(header.seq) {
            SeqClass::Duplicate => {
                slot.stats.rx_duplicates += 1;
                self.stats.rx_duplicates += 1;
                return;
            }
            SeqClass::Late => {
                slot.stats.rx_late += 1;
                self.stats.rx_late += 1;
            }
            SeqClass::InOrder => {}
        }
        match message {
            Message::Input(m) => {
                slot.last_known_state_tick = slot.last_known_state_tick.max(m.last_known_tick);
                if !slot.role.is_pilot() {
                    return;
                }
                // Les redondances ramènent les pas déjà vus : seuls les nouveaux sont transmis, du plus ancien au
                // plus récent.
                let fresh: Vec<InputEntry> = m
                    .entries
                    .into_iter()
                    .filter(|e| e.tick > slot.last_input_tick)
                    .collect();
                for e in fresh {
                    slot.last_input_tick = e.tick;
                    slot.last_controls = Some(e.controls);
                    events.push(HostEvent::Input {
                        client: slot.id,
                        role: slot.role,
                        tick: e.tick,
                        controls: e.controls,
                    });
                }
            }
            Message::Ping(t) => {
                let _ = self.send_to_slot(idx, now_us, &Message::Pong(t));
            }
            Message::Pong(t) => {
                if let Some(rtt) = now_us.checked_sub(t) {
                    slot.rtt.add_sample(rtt);
                }
            }
            Message::Bye(_) => {
                let s = self.slots.remove(idx);
                events.push(HostEvent::Left {
                    client: s.id,
                    role: s.role,
                    cause: LeaveCause::Bye,
                });
            }
            // Un client n'envoie ni `Welcome` ni `State` ; `Hello` est traité plus haut.
            Message::Welcome(_) | Message::State(_) | Message::Hello(_) => {}
        }
    }

    fn on_hello(
        &mut self,
        now_us: u64,
        from: SocketAddr,
        role: Role,
        nonce: u32,
        events: &mut Vec<HostEvent>,
    ) {
        if let Some(idx) = self.slots.iter().position(|s| s.addr == from) {
            let s = &mut self.slots[idx];
            if s.nonce == nonce && s.role == role {
                // Le `Welcome` s'est perdu : on le renvoie, sans rien changer.
                s.last_rx_us = now_us;
                let w = self.welcome(Ok(role), nonce);
                let _ = self.send_to_slot(idx, now_us, &w);
                return;
            }
            // Le client repart de zéro (relancé, ou autre rôle) : l'ancienne place est libérée.
            let old = self.slots.remove(idx);
            events.push(HostEvent::Left {
                client: old.id,
                role: old.role,
                cause: LeaveCause::Bye,
            });
        }
        let refusal = if role.is_pilot()
            && (self.cfg.local_role == Some(role) || self.slots.iter().any(|s| s.role == role))
        {
            Some(RefuseReason::RoleTaken)
        } else if role == Role::Observer
            && self
                .slots
                .iter()
                .filter(|s| s.role == Role::Observer)
                .count()
                >= self.cfg.max_observers
        {
            Some(RefuseReason::HostFull)
        } else {
            None
        };
        if let Some(reason) = refusal {
            let w = self.welcome(Err(reason), nonce);
            self.send_unattached(now_us, from, &w);
            events.push(HostEvent::Refused { addr: from, reason });
            return;
        }
        let id = self.next_session;
        self.next_session = self.next_session.wrapping_add(1).max(1);
        self.slots.push(Slot {
            id,
            addr: from,
            role,
            nonce,
            last_rx_us: now_us,
            next_ping_us: now_us + self.cfg.ping_interval_us,
            in_seq: SeqTracker::new(),
            out_seq: 0,
            last_input_tick: 0,
            last_controls: None,
            last_known_state_tick: 0,
            rtt: RttEstimator::new(),
            stats: LinkStats::default(),
        });
        let idx = self.slots.len() - 1;
        let w = self.welcome(Ok(role), nonce);
        let _ = self.send_to_slot(idx, now_us, &w);
        events.push(HostEvent::Joined {
            client: id,
            role,
            addr: from,
        });
    }

    fn welcome(&self, result: Result<Role, RefuseReason>, nonce: u32) -> Message {
        Message::Welcome(Welcome {
            nonce,
            result,
            state_hz: self.cfg.state_hz.min(u32::from(u16::MAX)) as u16,
        })
    }

    fn expire_and_ping(&mut self, now_us: u64, events: &mut Vec<HostEvent>) {
        let timeout = self.cfg.timeout_us;
        let mut i = 0;
        while i < self.slots.len() {
            if now_us.saturating_sub(self.slots[i].last_rx_us) > timeout {
                let s = self.slots.remove(i);
                events.push(HostEvent::Left {
                    client: s.id,
                    role: s.role,
                    cause: LeaveCause::Timeout,
                });
            } else {
                i += 1;
            }
        }
        for idx in 0..self.slots.len() {
            if now_us >= self.slots[idx].next_ping_us {
                self.slots[idx].next_ping_us = now_us + self.cfg.ping_interval_us;
                let _ = self.send_to_slot(idx, now_us, &Message::Ping(now_us));
            }
        }
    }

    /// Envoie à un client connecté (numéro de séquence et session de son flux).
    fn send_to_slot(&mut self, idx: usize, now_us: u64, msg: &Message) -> Result<(), EncodeError> {
        let slot = &mut self.slots[idx];
        let header = Header {
            session: slot.id,
            seq: slot.out_seq,
            tick: self.tick,
        };
        let bytes = encode(&header, msg)?;
        slot.out_seq = slot.out_seq.wrapping_add(1);
        slot.stats.tx_packets += 1;
        self.stats.tx_packets += 1;
        if self.transport.send_to(&bytes, slot.addr, now_us).is_err() {
            self.stats.tx_errors += 1;
        }
        Ok(())
    }

    /// Envoie à une adresse qui n'a pas (ou plus) de place : session 0, séquence 0.
    fn send_unattached(&mut self, now_us: u64, addr: SocketAddr, msg: &Message) {
        let header = Header {
            session: 0,
            seq: 0,
            tick: self.tick,
        };
        if let Ok(bytes) = encode(&header, msg) {
            self.stats.tx_packets += 1;
            if self.transport.send_to(&bytes, addr, now_us).is_err() {
                self.stats.tx_errors += 1;
            }
        }
    }
}
