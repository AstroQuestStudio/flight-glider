//! Le client : il ne simule rien. Il reçoit les `State` de l'hôte, les range dans le tampon d'interpolation et donne à
//! chaque image la [`Pose`] interpolée (ou extrapolée de façon bornée), puis envoie les commandes de son rôle.

use std::net::SocketAddr;

use fg_net::reconcile::{InterpConfig, Interpolator, SampleKind};
use fg_net::{Client, ClientConfig, ClientEvent, ClientStatus, Role, Transport};
use fg_sim::Controls;

use crate::controls::{net_from_partial, partial_from_controls};
use crate::state::{Pose, pose_from_state};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LanViewerConfig {
    /// Tampon d'interpolation (retard de rendu de 100 ms par défaut).
    pub interp: InterpConfig,
    /// Cadence maximale d'envoi des commandes (Hz). 60 par défaut ; 0 est ramené à 1. Au plus 240 : au-delà, la
    /// datation des commandes (pas de l'hôte estimé) dériverait.
    pub input_hz: u32,
}

impl Default for LanViewerConfig {
    fn default() -> Self {
        Self {
            interp: InterpConfig::default(),
            input_hz: 60,
        }
    }
}

pub struct LanViewer<T: Transport> {
    client: Client<T>,
    interp: Interpolator,
    cfg: LanViewerConfig,
    last_input_us: Option<u64>,
    last_input_tick: u64,
    last_kind: Option<SampleKind>,
    states_received: u64,
}

impl<T: Transport> LanViewer<T> {
    pub fn new(transport: T, host: SocketAddr, net: ClientConfig, cfg: LanViewerConfig) -> Self {
        let mut cfg = cfg;
        cfg.input_hz = cfg.input_hz.clamp(1, 240);
        Self {
            client: Client::new(transport, host, net),
            interp: Interpolator::new(cfg.interp),
            cfg,
            last_input_us: None,
            last_input_tick: 0,
            last_kind: None,
            states_received: 0,
        }
    }

    pub fn client(&self) -> &Client<T> {
        &self.client
    }

    pub fn status(&self) -> ClientStatus {
        self.client.status()
    }

    pub fn is_connected(&self) -> bool {
        self.client.is_connected()
    }

    /// Rôle attribué par l'hôte (une fois connecté).
    pub fn role(&self) -> Option<Role> {
        self.client.role()
    }

    /// Instantanés reçus (doublons de paquet exclus).
    pub fn states_received(&self) -> u64 {
        self.states_received
    }

    /// Manière dont la dernière pose a été obtenue (interpolée, extrapolée, figée).
    pub fn last_kind(&self) -> Option<SampleKind> {
        self.last_kind
    }

    /// Lit le réseau : connexion, instantanés (rangés dans le tampon), coupure. À appeler à chaque image.
    pub fn poll(&mut self, now_us: u64) -> Vec<ClientEvent> {
        let events = self.client.poll(now_us);
        for ev in &events {
            if let ClientEvent::State {
                state, received_us, ..
            } = ev
            {
                self.states_received += 1;
                // Les instantanés arrivés dans le désordre sont remis à leur place par le tampon.
                self.interp.push(*received_us, state.clone());
            }
        }
        events
    }

    /// La pose à dessiner à l'heure locale `now_us` : interpolée entre deux instantanés reçus, extrapolée à vitesse
    /// constante (bornée) s'il n'y en a plus de récent. `None` tant qu'aucun instantané n'est arrivé.
    pub fn pose(&mut self, now_us: u64) -> Option<Pose> {
        let tick = self.interp.render_tick(now_us)?;
        let sample = self.interp.sample(tick)?;
        self.last_kind = Some(sample.kind);
        let mut pose = pose_from_state(&sample.state);
        pose.tick = tick;
        Some(pose)
    }

    /// Envoie les commandes du joueur local, **réduites à son rôle** (le reste n'est jamais émis) et assainies, au plus
    /// à `input_hz`. Renvoie `true` si un paquet est parti.
    pub fn send_controls(&mut self, now_us: u64, c: &Controls) -> bool {
        let Some(role) = self.client.role() else {
            return false;
        };
        let interval = 1_000_000 / u64::from(self.cfg.input_hz);
        if let Some(last) = self.last_input_us
            && now_us.saturating_sub(last) < interval
        {
            return false;
        }
        let net = net_from_partial(&partial_from_controls(role, c));
        // Pas de l'hôte estimé, strictement croissant : l'hôte écarte les pas qui ne dépassent pas le dernier.
        let tick = self
            .client
            .estimated_host_tick(now_us)
            .max(self.last_input_tick + 1);
        match self.client.send_input(now_us, tick, net) {
            Ok(true) => {
                self.last_input_us = Some(now_us);
                self.last_input_tick = tick;
                true
            }
            _ => false,
        }
    }

    /// Une image complète : lecture du réseau, envoi des commandes, pose à dessiner.
    pub fn frame(&mut self, now_us: u64, c: &Controls) -> Option<Pose> {
        self.poll(now_us);
        self.send_controls(now_us, c);
        self.pose(now_us)
    }

    /// Prévient l'hôte qu'on part.
    pub fn disconnect(&mut self, now_us: u64) {
        self.client.disconnect(now_us);
    }
}
