//! Couche réseau LAN du simulateur (ADR 0006, option A : hôte autoritaire en UDP).
//!
//! Le crate ne dépend que de `std` : ni Bevy, ni le cœur de simulation. Il fournit :
//! - [`protocol`] : paquets binaires versionnés (en-tête, CRC-32, `Hello`/`Welcome`/`Input`/`State`/`Ping`/`Pong`/`Bye`),
//!   décodage qui refuse sans panique tout paquet tronqué, corrompu, trop long ou d'une autre version ;
//! - [`transport`] : le trait [`transport::Transport`] et son implémentation `UdpSocket` non bloquante ;
//! - [`degraded`] : enveloppe de transport qui perd, duplique, retarde et réordonne les paquets de façon déterministe
//!   (graine fixe), pour les tests ;
//! - [`link`] : suivi des numéros de séquence (retard, doublons, pertes), estimation du RTT, statistiques ;
//! - [`host`] et [`client`] : les deux extrémités, pilotées par l'appelant (`poll(now_us)`), sans fil d'exécution ;
//! - [`reconcile`] : interpolation côté client (tampon de rendu ~100 ms) et extrapolation bornée, fonctions pures.
//!
//! **Horloge** : aucune fonction ne lit l'heure elle-même. L'appelant passe `now_us`, des microsecondes monotones
//! (voir [`Clock`] pour une horloge réelle). Les tests utilisent une horloge virtuelle : ils sont déterministes.
//!
//! **État de la couche** : elle n'est branchée sur rien. Le cœur `Sim` n'a encore qu'un planeur et un remorqueur
//! cinématique ; les types du protocole (`NetControls`, `NetState`) sont donc propres au crate, la conversion depuis
//! `fg_vol::Controls` et `fg_sim::Snapshot` se fera lors du branchement.

pub mod client;
pub mod crc;
pub mod degraded;
pub mod discovery;
pub mod host;
pub mod link;
pub mod protocol;
pub mod reconcile;
pub mod transport;

use std::time::Instant;

pub use client::{Client, ClientConfig, ClientEvent, ClientStatus, Disconnect};
pub use host::{ClientInfo, Host, HostConfig, HostEvent, LeaveCause};
pub use protocol::{
    AircraftState, ByeReason, CableState, CableStatus, DecodeError, Message, NetControls, NetState,
    RefuseReason, Role,
};
pub use transport::{Transport, UdpTransport};

/// Cadence du pas de simulation (Hz). Copie de `fg_base::SIM_HZ` (le test `cadence_identique_au_coeur` le vérifie).
pub const SIM_HZ: u64 = 240;

/// Convertit une durée en microsecondes en pas de simulation (arrondi à l'inférieur).
pub fn us_to_ticks(us: u64) -> u64 {
    (u128::from(us) * u128::from(SIM_HZ) / 1_000_000) as u64
}

/// Convertit un nombre de pas en microsecondes (arrondi au supérieur : `us_to_ticks(ticks_to_us(n)) == n`).
pub fn ticks_to_us(ticks: u64) -> u64 {
    (u128::from(ticks) * 1_000_000).div_ceil(u128::from(SIM_HZ)) as u64
}

/// Horloge réelle monotone, en microsecondes depuis sa création, pour l'usage hors tests.
#[derive(Clone, Copy, Debug)]
pub struct Clock {
    origin: Instant,
}

impl Clock {
    pub fn new() -> Self {
        Self {
            origin: Instant::now(),
        }
    }

    /// Microsecondes écoulées depuis la création.
    pub fn now_us(&self) -> u64 {
        self.origin.elapsed().as_micros() as u64
    }
}

impl Default for Clock {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cadence_identique_au_coeur() {
        assert_eq!(SIM_HZ as f64, fg_base::SIM_HZ);
    }

    #[test]
    fn conversions_de_pas() {
        assert_eq!(us_to_ticks(1_000_000), 240);
        assert_eq!(us_to_ticks(100_000), 24);
        assert_eq!(ticks_to_us(240), 1_000_000);
        assert_eq!(us_to_ticks(ticks_to_us(1234)), 1234);
        // Pas de dépassement sur les grandes valeurs.
        assert!(us_to_ticks(u64::MAX) > 0);
    }

    #[test]
    fn l_horloge_reelle_est_monotone() {
        let c = Clock::new();
        let a = c.now_us();
        let b = c.now_us();
        assert!(b >= a);
    }
}
