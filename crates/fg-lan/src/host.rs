//! L'hôte autoritaire : un `Sim`, un `fg_net::Host`, et la colle entre les deux.
//!
//! À chaque image, [`LanHost::step_frame`] : lit le réseau, retient les dernières commandes de chaque rôle, fait avancer
//! la simulation du nombre de pas de 1/240 s qui correspond à l'horloge, puis envoie l'instantané à la cadence
//! configurée. L'hôte est **la seule source de vérité** : les clients n'ont pas de simulation.
//!
//! **Fusion des commandes** : à chaque pas, la part planeur vient du joueur planeur (le joueur local de l'hôte ou un
//! client), la part remorqueur du joueur remorqueur ; un rôle sans joueur retombe sur son défaut (remorqueur : l'IA
//! d'origine ; planeur : le pilote automatique de remorquage, ou des commandes neutres, selon la configuration). Le
//! `Controls` fusionné réellement appliqué est **enregistré à chaque pas** : [`LanHost::recording`] le rejoue
//! exactement avec `fg_sim::Recording::replay`.

use fg_base::Fingerprint;
use fg_net::{Host, HostConfig, HostEvent, Role, Transport, us_to_ticks};
use fg_sim::{Controls, Recording, Scenario, Sim, tow};

use crate::controls::{
    PartialControls, controls_from_role, has_foreign_commands, merge_controls,
    partial_from_controls,
};
use crate::state::state_from_snapshot;

/// Ce que fait le planeur quand personne ne le pilote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GliderFallback {
    /// Commandes neutres du planeur (il ne suit pas le remorqueur : le câble finit par casser ou par tomber).
    Neutral,
    /// Le pilote automatique de remorquage de `fg_sim::tow` (garde le planeur derrière le remorqueur et largue en
    /// cas d'anomalie). Ses commandes passent par la même fusion et sont enregistrées comme les autres.
    TowAutopilot,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LanHostConfig {
    /// Réglages de la couche réseau (cadence des `State`, délai de coupure…). `local_role` y est écrasé par le champ
    /// ci-dessous.
    pub net: HostConfig,
    /// Rôle du joueur local de l'hôte (Planeur par défaut). `Observer` : hôte sans pilote local, les deux rôles
    /// peuvent être pris par des clients.
    pub local_role: Role,
    /// Comportement du planeur sans pilote.
    pub glider_fallback: GliderFallback,
    /// Pas simulés au plus par appel de `step_frame`. Au-delà (image très longue : fenêtre déplacée, point d'arrêt),
    /// l'excédent est abandonné et la simulation ralentit au lieu de s'emballer.
    pub max_steps_per_frame: u32,
    /// Enregistrer les commandes fusionnées appliquées (≈ 112 octets par pas, 27 ko/s).
    pub record: bool,
}

impl Default for LanHostConfig {
    fn default() -> Self {
        Self {
            net: HostConfig::default(),
            local_role: Role::Glider,
            glider_fallback: GliderFallback::TowAutopilot,
            max_steps_per_frame: 120,
            record: true,
        }
    }
}

/// Compteurs de l'hôte.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LanHostStats {
    /// Pas de simulation exécutés par l'hôte.
    pub steps: u64,
    /// Pas abandonnés (ralentissement : voir `max_steps_per_frame`).
    pub dropped_steps: u64,
    /// Paquets de commandes pris en compte (un par pas de client, doublons de redondance exclus).
    pub inputs_applied: u64,
    /// Commandes ignorées parce qu'elles ne sont pas plus récentes que la dernière du rôle.
    pub inputs_stale: u64,
    /// Paquets de commandes qui contenaient des champs de l'autre rôle (ignorés).
    pub foreign_inputs: u64,
    /// `State` envoyés.
    pub states_sent: u64,
    /// Erreurs d'encodage d'un `State` (valeur non finie, trop grand).
    pub send_errors: u64,
}

/// Résultat d'une image.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FrameReport {
    /// Pas simulés pendant cette image.
    pub steps: u32,
    /// Événements du réseau (arrivées, départs, refus, commandes), pour l'interface.
    pub events: Vec<HostEvent>,
}

pub struct LanHost<T: Transport> {
    sim: Sim,
    scenario: Scenario,
    host: Host<T>,
    cfg: LanHostConfig,
    /// Dernières commandes du client planeur / remorqueur (`None` : pas de client, ou rien reçu).
    client_glider: Option<PartialControls>,
    client_tug: Option<PartialControls>,
    last_tick_glider: u64,
    last_tick_tug: u64,
    /// (heure de la première image, pas de simulation à cet instant) : la simulation suit l'horloge de là.
    origin: Option<(u64, u64)>,
    last_sent_tick: Option<u64>,
    recording: Vec<Controls>,
    stats: LanHostStats,
}

impl<T: Transport> LanHost<T> {
    /// Hôte d'une simulation neuve de `scenario`.
    pub fn new(scenario: Scenario, transport: T, cfg: LanHostConfig) -> Self {
        Self::with_sim(Sim::new(scenario), scenario, transport, cfg)
    }

    /// Hôte d'une simulation déjà construite (terrain particulier, par exemple). `scenario` sert au rejeu : il doit
    /// être celui qui a produit `sim`.
    pub fn with_sim(sim: Sim, scenario: Scenario, transport: T, mut cfg: LanHostConfig) -> Self {
        cfg.net.local_role = cfg.local_role.is_pilot().then_some(cfg.local_role);
        cfg.max_steps_per_frame = cfg.max_steps_per_frame.max(1);
        Self {
            sim,
            scenario,
            host: Host::new(transport, cfg.net),
            cfg,
            client_glider: None,
            client_tug: None,
            last_tick_glider: 0,
            last_tick_tug: 0,
            origin: None,
            last_sent_tick: None,
            recording: Vec::new(),
            stats: LanHostStats::default(),
        }
    }

    pub fn sim(&self) -> &Sim {
        &self.sim
    }

    pub fn host(&self) -> &Host<T> {
        &self.host
    }

    pub fn config(&self) -> &LanHostConfig {
        &self.cfg
    }

    pub fn stats(&self) -> LanHostStats {
        self.stats
    }

    pub fn local_addr(&self) -> std::io::Result<std::net::SocketAddr> {
        self.host.local_addr()
    }

    pub fn scenario(&self) -> &Scenario {
        &self.scenario
    }

    /// Les `Controls` fusionnés appliqués à chaque pas depuis le début (vide si `record` est faux).
    pub fn recording(&self) -> Recording {
        Recording {
            controls: self.recording.clone(),
        }
    }

    /// Empreinte de l'état courant de la simulation (celle que `Recording::replay` doit retrouver).
    pub fn fingerprint(&self) -> u64 {
        let mut fp = Fingerprint::default();
        self.sim.fingerprint(&mut fp);
        fp.0
    }

    /// Rejoue l'enregistrement sur une simulation neuve et renvoie l'empreinte finale : égale à
    /// [`LanHost::fingerprint`] si l'hôte est resté sur la simulation du `scenario` (et n'a pas été modifié à la main).
    pub fn replay_fingerprint(&self) -> u64 {
        Recording {
            controls: self.recording.clone(),
        }
        .replay(self.scenario)
    }

    /// Prévient les clients que la partie s'arrête.
    pub fn shutdown(&mut self, now_us: u64) {
        self.host.shutdown(now_us);
    }

    /// Une image : réseau, simulation, envoi. `local` = les commandes du joueur local de l'hôte (seule la part de son
    /// rôle compte ; ignorées pour un hôte observateur).
    pub fn step_frame(&mut self, now_us: u64, local: &Controls) -> FrameReport {
        let events = self.host.poll(now_us);
        for ev in &events {
            self.on_event(ev);
        }

        let (origin_us, base) = self.origin.get_or_insert((now_us, self.sim.tick));
        let target = *base + us_to_ticks(now_us.saturating_sub(*origin_us));
        let due = target.saturating_sub(self.sim.tick);
        let max = u64::from(self.cfg.max_steps_per_frame);
        let n = due.min(max);
        if due > max {
            // La simulation ralentit : on recale l'horloge sur ce qu'on a réellement simulé.
            *base = base.saturating_sub(due - max);
            self.stats.dropped_steps += due - max;
        }

        let local_partial = partial_from_controls(self.cfg.local_role, local);
        for _ in 0..n {
            let c = self.merged(local_partial);
            if self.cfg.record {
                self.recording.push(c);
            }
            self.sim.set_controls(c);
            self.sim.step();
            self.stats.steps += 1;
        }

        if n > 0 || self.last_sent_tick.is_none() {
            self.send_state(now_us);
        }
        FrameReport {
            steps: n as u32,
            events,
        }
    }

    /// Les commandes fusionnées du pas qui vient.
    fn merged(&self, local: PartialControls) -> Controls {
        let local_role = self.cfg.local_role;
        let planeur = if local_role == Role::Glider {
            Some(local)
        } else {
            self.client_glider
        };
        let remorqueur = if local_role == Role::Tug {
            Some(local)
        } else {
            self.client_tug
        };
        let planeur = planeur.or_else(|| match self.cfg.glider_fallback {
            GliderFallback::Neutral => None,
            GliderFallback::TowAutopilot => {
                let c = tow::autopilot(&self.sim.snapshot());
                Some(partial_from_controls(Role::Glider, &c))
            }
        });
        merge_controls(planeur, remorqueur)
    }

    fn on_event(&mut self, ev: &HostEvent) {
        match ev {
            HostEvent::Input {
                role,
                tick,
                controls,
                ..
            } => {
                let (slot, last) = match role {
                    Role::Glider => (&mut self.client_glider, &mut self.last_tick_glider),
                    Role::Tug => (&mut self.client_tug, &mut self.last_tick_tug),
                    Role::Observer => return,
                };
                // Un seul jeu de commandes par pas : le réseau l'assure déjà, on le garantit encore ici.
                if *tick <= *last {
                    self.stats.inputs_stale += 1;
                    return;
                }
                *last = *tick;
                if has_foreign_commands(*role, controls) {
                    self.stats.foreign_inputs += 1;
                }
                *slot = Some(controls_from_role(*role, controls));
                self.stats.inputs_applied += 1;
            }
            HostEvent::Joined { role, .. } | HostEvent::Left { role, .. } => {
                // Nouvelle arrivée ou départ : on repart de zéro (un joueur parti n'est plus obéi, son rôle retombe
                // sur le défaut ; un nouvel arrivant n'hérite pas des dernières commandes de son prédécesseur).
                match role {
                    Role::Glider => {
                        self.client_glider = None;
                        self.last_tick_glider = 0;
                    }
                    Role::Tug => {
                        self.client_tug = None;
                        self.last_tick_tug = 0;
                    }
                    Role::Observer => {}
                }
            }
            HostEvent::Refused { .. } => {}
        }
    }

    fn send_state(&mut self, now_us: u64) {
        if self.host.clients().is_empty() || self.last_sent_tick == Some(self.sim.tick) {
            return;
        }
        let state = state_from_snapshot(&self.sim.snapshot(), self.sim.tick);
        match self.host.send_state(now_us, &state) {
            Ok(true) => {
                self.stats.states_sent += 1;
                self.last_sent_tick = Some(self.sim.tick);
            }
            Ok(false) => {}
            Err(_) => self.stats.send_errors += 1,
        }
    }
}
