//! Le client : il demande un rôle à l'hôte, lui envoie ses commandes (les 4 dernières dans chaque paquet, pour
//! tolérer la perte), reçoit les instantanés et mesure le RTT.
//!
//! Même principe que l'hôte : aucun fil d'exécution, l'appelant appelle [`Client::poll`] à chaque tour de boucle avec
//! l'heure en microsecondes monotones.

use std::collections::VecDeque;
use std::hash::{BuildHasher, Hasher};
use std::net::SocketAddr;

use crate::link::{LinkStats, RttEstimator, SeqClass, SeqTracker};
use crate::protocol::{
    ByeReason, DecodeError, EncodeError, Header, InputEntry, InputMsg, MAX_INPUTS, Message,
    NetControls, NetState, RefuseReason, Role, decode, encode,
};
use crate::transport::{RECV_BUFFER, Transport};
use crate::us_to_ticks;

const MAX_RX_PER_POLL: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClientConfig {
    /// Rôle demandé.
    pub role: Role,
    /// Nombre qui identifie cette demande (le `Welcome` le renvoie). Tiré au hasard par [`ClientConfig::new`].
    pub nonce: u32,
    /// Silence de l'hôte au-delà duquel la liaison est déclarée coupée (µs). Par défaut 2 s.
    pub timeout_us: u64,
    /// Intervalle entre deux `Hello` tant que l'hôte n'a pas répondu (µs). Par défaut 250 ms.
    pub hello_retry_us: u64,
    /// Intervalle entre deux `Ping` (µs). Par défaut 500 ms.
    pub ping_interval_us: u64,
}

impl ClientConfig {
    pub fn new(role: Role) -> Self {
        Self {
            role,
            nonce: random_nonce(),
            timeout_us: 2_000_000,
            hello_retry_us: 250_000,
            ping_interval_us: 500_000,
        }
    }
}

/// Un nombre quelconque sans dépendance : `RandomState` est initialisé au hasard par le système.
fn random_nonce() -> u32 {
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u8(1);
    h.finish() as u32
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Disconnect {
    /// L'hôte ne répond plus depuis le délai d'attente.
    Timeout,
    /// L'hôte a envoyé `Bye`.
    Host(ByeReason),
    /// Départ demandé par ce client.
    Local,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClientStatus {
    /// `Hello` envoyé, pas encore de réponse.
    Connecting,
    Connected {
        role: Role,
        session: u32,
    },
    Refused(RefuseReason),
    Disconnected(Disconnect),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ClientEvent {
    Connected {
        role: Role,
        session: u32,
        /// Cadence d'envoi annoncée par l'hôte (Hz).
        state_hz: u16,
    },
    Refused(RefuseReason),
    /// Instantané reçu (les doublons de paquet sont déjà éliminés). `received_us` : heure de réception ; `newest` :
    /// plus récent que tous les précédents (faux s'il est arrivé dans le désordre : à ranger dans le tampon
    /// d'interpolation, pas à afficher comme « dernier état »).
    State {
        state: NetState,
        received_us: u64,
        newest: bool,
    },
    Disconnected(Disconnect),
}

pub struct Client<T: Transport> {
    transport: T,
    host: SocketAddr,
    cfg: ClientConfig,
    status: ClientStatus,
    started: bool,
    last_rx_us: u64,
    next_hello_us: u64,
    next_ping_us: u64,
    out_seq: u32,
    in_seq: SeqTracker,
    inputs: VecDeque<InputEntry>,
    last_state_tick: u64,
    have_state: bool,
    last_state_rx_us: u64,
    host_state_hz: u16,
    rtt: RttEstimator,
    stats: LinkStats,
    buf: Vec<u8>,
}

impl<T: Transport> Client<T> {
    pub fn new(transport: T, host: SocketAddr, cfg: ClientConfig) -> Self {
        Self {
            transport,
            host,
            cfg,
            status: ClientStatus::Connecting,
            started: false,
            last_rx_us: 0,
            next_hello_us: 0,
            next_ping_us: 0,
            out_seq: 0,
            in_seq: SeqTracker::new(),
            inputs: VecDeque::with_capacity(MAX_INPUTS),
            last_state_tick: 0,
            have_state: false,
            last_state_rx_us: 0,
            host_state_hz: 0,
            rtt: RttEstimator::new(),
            stats: LinkStats::default(),
            buf: vec![0u8; RECV_BUFFER],
        }
    }

    pub fn local_addr(&self) -> std::io::Result<SocketAddr> {
        self.transport.local_addr()
    }

    /// Le transport (pour lire les compteurs d'une enveloppe de test, par exemple).
    pub fn transport(&self) -> &T {
        &self.transport
    }

    pub fn status(&self) -> ClientStatus {
        self.status
    }

    pub fn is_connected(&self) -> bool {
        matches!(self.status, ClientStatus::Connected { .. })
    }

    /// Rôle attribué par l'hôte.
    pub fn role(&self) -> Option<Role> {
        match self.status {
            ClientStatus::Connected { role, .. } => Some(role),
            _ => None,
        }
    }

    /// RTT lissé par ping/pong (µs), après le premier `Pong`.
    pub fn rtt_us(&self) -> Option<u64> {
        self.rtt.smoothed_us()
    }

    pub fn rtt(&self) -> &RttEstimator {
        &self.rtt
    }

    pub fn stats(&self) -> LinkStats {
        let mut s = self.stats;
        s.rx_missing = self.in_seq.missing();
        s
    }

    /// Cadence d'envoi des `State` annoncée par l'hôte (0 tant que non connecté).
    pub fn host_state_hz(&self) -> u16 {
        self.host_state_hz
    }

    /// Pas du dernier instantané accepté (0 si aucun).
    pub fn last_state_tick(&self) -> u64 {
        self.last_state_tick
    }

    /// Estimation du pas actuel de l'hôte : dernier instantané plus le temps écoulé depuis sa réception. Sert à
    /// dater les commandes envoyées.
    pub fn estimated_host_tick(&self, now_us: u64) -> u64 {
        if !self.have_state {
            return 0;
        }
        self.last_state_tick + us_to_ticks(now_us.saturating_sub(self.last_state_rx_us))
    }

    /// Traite ce qui est arrivé, réessaie le `Hello`, envoie les pings, détecte la coupure.
    pub fn poll(&mut self, now_us: u64) -> Vec<ClientEvent> {
        let mut events = Vec::new();
        if !self.started {
            self.started = true;
            self.last_rx_us = now_us;
            self.next_hello_us = now_us;
            self.next_ping_us = now_us + self.cfg.ping_interval_us;
        }
        for _ in 0..MAX_RX_PER_POLL {
            let (n, from) = match self.transport.recv_from(&mut self.buf, now_us) {
                Ok(Some(r)) => r,
                Ok(None) | Err(_) => break,
            };
            if from != self.host {
                continue;
            }
            self.stats.rx_packets += 1;
            match decode(&self.buf[..n]) {
                Ok(p) => self.handle(now_us, p.header, p.message, &mut events),
                Err(e) => {
                    self.stats.rx_rejected += 1;
                    if let DecodeError::UnsupportedVersion(_) = e
                        && matches!(self.status, ClientStatus::Connecting)
                    {
                        self.status = ClientStatus::Refused(RefuseReason::UnsupportedVersion);
                        events.push(ClientEvent::Refused(RefuseReason::UnsupportedVersion));
                    }
                }
            }
        }
        match self.status {
            ClientStatus::Connecting => {
                if now_us.saturating_sub(self.last_rx_us) > self.cfg.timeout_us {
                    self.status = ClientStatus::Disconnected(Disconnect::Timeout);
                    events.push(ClientEvent::Disconnected(Disconnect::Timeout));
                } else if now_us >= self.next_hello_us {
                    self.next_hello_us = now_us + self.cfg.hello_retry_us;
                    let hello = Message::Hello(crate::protocol::Hello {
                        role: self.cfg.role,
                        nonce: self.cfg.nonce,
                    });
                    let _ = self.send(now_us, 0, 0, &hello);
                }
            }
            ClientStatus::Connected { session, .. } => {
                if now_us.saturating_sub(self.last_rx_us) > self.cfg.timeout_us {
                    self.status = ClientStatus::Disconnected(Disconnect::Timeout);
                    events.push(ClientEvent::Disconnected(Disconnect::Timeout));
                } else if now_us >= self.next_ping_us {
                    self.next_ping_us = now_us + self.cfg.ping_interval_us;
                    let tick = self.estimated_host_tick(now_us);
                    let _ = self.send(now_us, session, tick, &Message::Ping(now_us));
                }
            }
            ClientStatus::Refused(_) | ClientStatus::Disconnected(_) => {}
        }
        events
    }

    /// Envoie les commandes du pas `tick` avec les 3 précédentes (redondance contre la perte). Renvoie `Ok(false)`
    /// sans rien envoyer si le client n'est pas connecté, s'il est observateur, ou si `tick` n'est pas plus récent
    /// que le dernier pas envoyé (un même pas peut être renvoyé avec d'autres commandes : il remplace le précédent).
    pub fn send_input(
        &mut self,
        now_us: u64,
        tick: u64,
        controls: NetControls,
    ) -> Result<bool, EncodeError> {
        let ClientStatus::Connected { role, session } = self.status else {
            return Ok(false);
        };
        if !role.is_pilot() {
            return Ok(false);
        }
        match self.inputs.back_mut() {
            Some(last) if last.tick == tick => last.controls = controls,
            Some(last) if last.tick > tick => return Ok(false),
            _ => {
                if self.inputs.len() == MAX_INPUTS {
                    self.inputs.pop_front();
                }
                self.inputs.push_back(InputEntry { tick, controls });
            }
        }
        let msg = Message::Input(InputMsg {
            last_known_tick: self.last_state_tick,
            entries: self.inputs.iter().copied().collect(),
        });
        self.send(now_us, session, tick, &msg)?;
        Ok(true)
    }

    /// Prévient l'hôte qu'on part.
    pub fn disconnect(&mut self, now_us: u64) {
        if let ClientStatus::Connected { session, .. } = self.status {
            let tick = self.estimated_host_tick(now_us);
            let _ = self.send(now_us, session, tick, &Message::Bye(ByeReason::Normal));
        }
        self.status = ClientStatus::Disconnected(Disconnect::Local);
    }

    // -----------------------------------------------------------------------------------------------------------

    fn handle(
        &mut self,
        now_us: u64,
        header: Header,
        message: Message,
        events: &mut Vec<ClientEvent>,
    ) {
        match (self.status, message) {
            (ClientStatus::Connecting, Message::Welcome(w)) => {
                if w.nonce != self.cfg.nonce {
                    return;
                }
                self.last_rx_us = now_us;
                match w.result {
                    Ok(role) => {
                        self.in_seq.observe(header.seq);
                        self.host_state_hz = w.state_hz;
                        self.status = ClientStatus::Connected {
                            role,
                            session: header.session,
                        };
                        self.next_ping_us = now_us;
                        events.push(ClientEvent::Connected {
                            role,
                            session: header.session,
                            state_hz: w.state_hz,
                        });
                    }
                    Err(reason) => {
                        self.status = ClientStatus::Refused(reason);
                        events.push(ClientEvent::Refused(reason));
                    }
                }
            }
            (ClientStatus::Connected { session, .. }, message) => {
                // Un `Bye(UnknownSession)` d'un hôte qui ne nous connaît plus porte la session 0.
                if header.session != session
                    && !(header.session == 0 && matches!(message, Message::Bye(_)))
                {
                    self.stats.rx_rejected += 1;
                    return;
                }
                if header.session != 0 {
                    self.last_rx_us = now_us;
                    match self.in_seq.observe(header.seq) {
                        SeqClass::Duplicate => {
                            self.stats.rx_duplicates += 1;
                            return;
                        }
                        SeqClass::Late => self.stats.rx_late += 1,
                        SeqClass::InOrder => {}
                    }
                }
                match message {
                    Message::State(s) => {
                        // Un instantané arrivé dans le désordre reste utile à l'interpolation (le rendu est dans le
                        // passé) : il est transmis, mais ne fait pas avancer « le dernier pas connu ».
                        let newest = !self.have_state || s.tick > self.last_state_tick;
                        if newest {
                            self.last_state_tick = s.tick;
                            self.have_state = true;
                            self.last_state_rx_us = now_us;
                        } else {
                            self.stats.rx_stale_states += 1;
                        }
                        events.push(ClientEvent::State {
                            state: s,
                            received_us: now_us,
                            newest,
                        });
                    }
                    Message::Ping(t) => {
                        let tick = self.estimated_host_tick(now_us);
                        let _ = self.send(now_us, session, tick, &Message::Pong(t));
                    }
                    Message::Pong(t) => {
                        if let Some(rtt) = now_us.checked_sub(t) {
                            self.rtt.add_sample(rtt);
                        }
                    }
                    Message::Bye(reason) => {
                        self.status = ClientStatus::Disconnected(Disconnect::Host(reason));
                        events.push(ClientEvent::Disconnected(Disconnect::Host(reason)));
                    }
                    // `Welcome` en double (notre `Hello` a été répété) ; le reste ne vient pas d'un hôte.
                    Message::Welcome(_) | Message::Hello(_) | Message::Input(_) => {}
                }
            }
            _ => {}
        }
    }

    fn send(
        &mut self,
        now_us: u64,
        session: u32,
        tick: u64,
        msg: &Message,
    ) -> Result<(), EncodeError> {
        let header = Header {
            session,
            seq: self.out_seq,
            tick,
        };
        let bytes = encode(&header, msg)?;
        self.out_seq = self.out_seq.wrapping_add(1);
        self.stats.tx_packets += 1;
        if self.transport.send_to(&bytes, self.host, now_us).is_err() {
            self.stats.tx_errors += 1;
        }
        Ok(())
    }
}
