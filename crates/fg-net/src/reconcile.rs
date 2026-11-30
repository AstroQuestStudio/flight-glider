//! Réconciliation côté client : afficher un monde continu à partir d'instantanés qui arrivent en retard, dans le
//! désordre ou pas du tout.
//!
//! Principe (ADR 0006 §3) : le client dessine le monde **dans le passé**, avec un tampon de rendu d'environ 100 ms
//! (≈ 6 instantanés à 60 Hz). Il peut ainsi presque toujours interpoler entre deux instantanés reçus. Si le tampon est
//! vide du côté du futur (perte de plusieurs paquets d'affilée), il **extrapole** à vitesse constante, pendant 250 ms
//! au plus, puis fige l'image : mieux vaut un avion arrêté qu'un avion parti en ligne droite pendant une seconde.
//!
//! Toutes les fonctions de calcul sont pures (pas d'horloge, pas d'état) : [`lerp_state`], [`extrapolate_state`],
//! [`slerp`], [`sample_buffer`]. [`Interpolator`] ajoute le tampon trié et la synchronisation d'horloge.
//!
//! Limites assumées : l'extrapolation garde l'attitude du dernier instantané (la vitesse de rotation n'est pas dans le
//! paquet) ; la tension du câble et les commandes sont figées, pas extrapolées.

use std::collections::VecDeque;

use crate::SIM_HZ;
use crate::protocol::{AircraftState, CableState, NetControls, NetState};

/// Tampon de rendu par défaut (µs).
pub const DEFAULT_RENDER_DELAY_US: u64 = 100_000;
/// Durée maximale d'extrapolation par défaut (µs).
pub const DEFAULT_MAX_EXTRAPOLATION_US: u64 = 250_000;

const TICKS_PER_US: f64 = SIM_HZ as f64 / 1_000_000.0;

/// Interpolation sphérique de deux quaternions (x, y, z, w), par le plus court chemin ; le résultat est unitaire.
/// Pour des quaternions presque identiques, interpolation linéaire normalisée (même résultat, sans division par ~0).
pub fn slerp(a: [f32; 4], b: [f32; 4], t: f64) -> [f32; 4] {
    let a = a.map(f64::from);
    let mut b = b.map(f64::from);
    let mut dot: f64 = a.iter().zip(&b).map(|(x, y)| x * y).sum();
    if dot < 0.0 {
        b = b.map(|v| -v);
        dot = -dot;
    }
    let (wa, wb) = if dot > 0.9995 {
        (1.0 - t, t)
    } else {
        let theta = dot.clamp(-1.0, 1.0).acos();
        let s = theta.sin();
        (((1.0 - t) * theta).sin() / s, (t * theta).sin() / s)
    };
    let mut q = [0.0f64; 4];
    for i in 0..4 {
        q[i] = wa * a[i] + wb * b[i];
    }
    let n = q.iter().map(|v| v * v).sum::<f64>().sqrt();
    if n < 1e-12 {
        return [0.0, 0.0, 0.0, 1.0];
    }
    q.map(|v| (v / n) as f32)
}

fn lerp_aircraft(a: &AircraftState, b: &AircraftState, t: f64) -> AircraftState {
    let tf = t as f32;
    AircraftState {
        role: a.role,
        pos: [
            a.pos[0] + (b.pos[0] - a.pos[0]) * t,
            a.pos[1] + (b.pos[1] - a.pos[1]) * t,
            a.pos[2] + (b.pos[2] - a.pos[2]) * t,
        ],
        vel: [
            a.vel[0] + (b.vel[0] - a.vel[0]) * tf,
            a.vel[1] + (b.vel[1] - a.vel[1]) * tf,
            a.vel[2] + (b.vel[2] - a.vel[2]) * tf,
        ],
        quat: slerp(a.quat, b.quat, t),
        controls: a.controls.lerp(&b.controls, tf),
    }
}

/// Mélange deux instantanés : `alpha` 0 donne `a`, 1 donne `b`. Les aéronefs sont appariés par rôle ; celui qui n'existe
/// que d'un côté est repris tel quel (côté `a` si `alpha < 0,5`, côté `b` sinon). Le statut du câble est celui du côté
/// le plus proche, sa tension est interpolée.
pub fn lerp_state(a: &NetState, b: &NetState, alpha: f64) -> NetState {
    let t = alpha.clamp(0.0, 1.0);
    let mut aircraft = Vec::with_capacity(a.aircraft.len().max(b.aircraft.len()));
    for x in &a.aircraft {
        match b.aircraft(x.role) {
            Some(y) => aircraft.push(lerp_aircraft(x, y, t)),
            None if t < 0.5 => aircraft.push(*x),
            None => {}
        }
    }
    if t >= 0.5 {
        for y in &b.aircraft {
            if a.aircraft(y.role).is_none() {
                aircraft.push(*y);
            }
        }
    }
    let nearest = if t < 0.5 { a } else { b };
    NetState {
        tick: a.tick + ((b.tick.saturating_sub(a.tick)) as f64 * t).round() as u64,
        acked_input_tick: nearest.acked_input_tick,
        aircraft,
        cable: CableState {
            status: nearest.cable.status,
            tension_n: a.cable.tension_n + (b.cable.tension_n - a.cable.tension_n) * t as f32,
        },
    }
}

/// Prolonge `a` de `dt_ticks` pas à vitesse constante, borné à `max_ticks` (et jamais vers le passé). L'attitude, les
/// commandes et le câble restent ceux de `a`.
pub fn extrapolate_state(a: &NetState, dt_ticks: f64, max_ticks: f64) -> NetState {
    let dt = dt_ticks.clamp(0.0, max_ticks.max(0.0));
    let secs = dt / SIM_HZ as f64;
    let mut s = a.clone();
    s.tick = a.tick + dt.round() as u64;
    for ac in &mut s.aircraft {
        for i in 0..3 {
            ac.pos[i] += f64::from(ac.vel[i]) * secs;
        }
    }
    s
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SampleKind {
    /// Entre deux instantanés reçus.
    Interpolated,
    /// Plus récent que le dernier instantané reçu : prolongé à vitesse constante.
    Extrapolated,
    /// Plus loin que la durée d'extrapolation permise : l'image est figée sur la limite.
    Frozen,
    /// Plus ancien que tout le tampon : on garde le plus ancien instantané.
    Held,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    pub state: NetState,
    pub kind: SampleKind,
}

/// État à afficher au pas `tick` (fractionnaire), d'après des instantanés **triés par pas croissant**. `None` si la
/// liste est vide.
pub fn sample_buffer(
    states: &[NetState],
    tick: f64,
    max_extrapolation_ticks: f64,
) -> Option<Sample> {
    let (first, last) = (states.first()?, states.last()?);
    if tick <= first.tick as f64 {
        return Some(Sample {
            state: first.clone(),
            kind: SampleKind::Held,
        });
    }
    if tick >= last.tick as f64 {
        let dt = tick - last.tick as f64;
        let kind = if dt == 0.0 {
            SampleKind::Interpolated
        } else if dt <= max_extrapolation_ticks {
            SampleKind::Extrapolated
        } else {
            SampleKind::Frozen
        };
        return Some(Sample {
            state: extrapolate_state(last, dt, max_extrapolation_ticks),
            kind,
        });
    }
    // Ici first.tick < tick < last.tick : il y a un instantané de chaque côté.
    let hi = states.partition_point(|s| (s.tick as f64) <= tick);
    let (a, b) = (&states[hi - 1], &states[hi]);
    let alpha = (tick - a.tick as f64) / (b.tick - a.tick) as f64;
    Some(Sample {
        state: lerp_state(a, b, alpha),
        kind: SampleKind::Interpolated,
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InterpConfig {
    /// Retard de rendu (µs) : le monde est dessiné « il y a » ce délai. Par défaut 100 ms.
    pub render_delay_us: u64,
    /// Extrapolation maximale (µs). Par défaut 250 ms.
    pub max_extrapolation_us: u64,
    /// Nombre d'instantanés gardés.
    pub capacity: usize,
    /// Correction maximale de l'horloge de rendu, en fraction du temps écoulé (0,05 = elle peut aller 5 % plus vite ou
    /// plus lentement, jamais d'à-coup).
    pub max_slew: f64,
}

impl Default for InterpConfig {
    fn default() -> Self {
        Self {
            render_delay_us: DEFAULT_RENDER_DELAY_US,
            max_extrapolation_us: DEFAULT_MAX_EXTRAPOLATION_US,
            capacity: 64,
            max_slew: 0.05,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PushOutcome {
    Inserted,
    /// Un instantané de ce pas est déjà là.
    Duplicate,
    /// Plus ancien que tout un tampon plein.
    TooOld,
}

/// Tampon d'instantanés trié, avec synchronisation de l'horloge de l'hôte.
///
/// Horloge : à chaque instantané on connaît (pas de l'hôte − heure locale de réception). Le retard réseau ne peut
/// qu'*agrandir* l'heure locale, donc la meilleure estimation du décalage est le **maximum** observé (le paquet le plus
/// rapide), avec une très lente décroissance pour suivre la dérive des horloges. Le décalage appliqué rejoint cette
/// estimation en glissant (au plus `max_slew` du temps écoulé), de sorte que l'image ne saute jamais.
#[derive(Clone, Debug)]
pub struct Interpolator {
    cfg: InterpConfig,
    buf: VecDeque<NetState>,
    target_offset: Option<f64>,
    applied_offset: f64,
    last_render_us: u64,
}

/// Décroissance de l'estimation du décalage, en pas par instantané reçu (suit une dérive d'horloge, sans réagir à la
/// gigue : 0,01 pas ≈ 40 µs par instantané).
const OFFSET_DECAY_TICKS: f64 = 0.01;

impl Interpolator {
    pub fn new(cfg: InterpConfig) -> Self {
        Self {
            cfg,
            buf: VecDeque::with_capacity(cfg.capacity + 1),
            target_offset: None,
            applied_offset: 0.0,
            last_render_us: 0,
        }
    }

    pub fn config(&self) -> &InterpConfig {
        &self.cfg
    }

    pub fn len(&self) -> usize {
        self.buf.len()
    }

    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    pub fn clear(&mut self) {
        self.buf.clear();
        self.target_offset = None;
    }

    /// Range un instantané reçu à l'heure locale `now_us`. Les instantanés arrivés dans le désordre sont remis à leur
    /// place ; les doublons sont refusés.
    pub fn push(&mut self, now_us: u64, state: NetState) -> PushOutcome {
        let pos = self.buf.partition_point(|s| s.tick < state.tick);
        if self.buf.get(pos).is_some_and(|s| s.tick == state.tick) {
            return PushOutcome::Duplicate;
        }
        if pos == 0 && self.buf.len() >= self.cfg.capacity {
            return PushOutcome::TooOld;
        }
        let sample = state.tick as f64 - now_us as f64 * TICKS_PER_US;
        match self.target_offset {
            None => {
                self.target_offset = Some(sample);
                self.applied_offset = sample;
                self.last_render_us = now_us;
            }
            Some(t) => self.target_offset = Some(sample.max(t - OFFSET_DECAY_TICKS)),
        }
        self.buf.insert(pos, state);
        while self.buf.len() > self.cfg.capacity {
            self.buf.pop_front();
        }
        PushOutcome::Inserted
    }

    /// Pas (fractionnaire) de l'hôte à dessiner à l'heure locale `now_us`, ou `None` tant qu'aucun instantané n'est
    /// arrivé. L'horloge avance de 1 pas par 1/240 s de temps local, à ± `max_slew` près : elle est strictement
    /// monotone. À appeler avec des heures croissantes.
    pub fn render_tick(&mut self, now_us: u64) -> Option<f64> {
        let target = self.target_offset?;
        let dt_ticks = now_us.saturating_sub(self.last_render_us) as f64 * TICKS_PER_US;
        let max_step = self.cfg.max_slew * dt_ticks;
        self.applied_offset += (target - self.applied_offset).clamp(-max_step, max_step);
        self.last_render_us = self.last_render_us.max(now_us);
        let delay = self.cfg.render_delay_us as f64 * TICKS_PER_US;
        Some(now_us as f64 * TICKS_PER_US + self.applied_offset - delay)
    }

    /// État à dessiner à un pas donné (sans toucher à l'horloge).
    pub fn sample(&mut self, tick: f64) -> Option<Sample> {
        let max = self.cfg.max_extrapolation_us as f64 * TICKS_PER_US;
        sample_buffer(self.buf.make_contiguous(), tick, max)
    }

    /// `render_tick` puis `sample`.
    pub fn render(&mut self, now_us: u64) -> Option<Sample> {
        let t = self.render_tick(now_us)?;
        self.sample(t)
    }
}

/// Commandes d'un instantané pour un rôle, pratique pour afficher les gouvernes.
pub fn controls_of(state: &NetState, role: crate::protocol::Role) -> Option<NetControls> {
    state.aircraft(role).map(|a| a.controls)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{CableStatus, Role};

    fn aeronef(role: Role, x: f64, vx: f32, yaw: f64) -> AircraftState {
        let h = (yaw / 2.0) as f32;
        AircraftState {
            role,
            pos: [x, 0.0, 100.0],
            vel: [vx, 0.0, 0.0],
            quat: [0.0, 0.0, h.sin(), h.cos()],
            controls: NetControls::default(),
        }
    }

    fn etat(tick: u64, x: f64) -> NetState {
        NetState {
            tick,
            acked_input_tick: 0,
            aircraft: vec![aeronef(Role::Glider, x, 24.0, 0.0)],
            cable: CableState {
                status: CableStatus::Taut,
                tension_n: 1000.0,
            },
        }
    }

    #[test]
    fn slerp_identite_milieu_et_plus_court_chemin() {
        let id = [0.0, 0.0, 0.0, 1.0];
        let quart = [0.0, 0.0, (0.5f32).sin(), (0.5f32).cos()]; // lacet de 1 rad
        assert_eq!(slerp(id, quart, 0.0), id);
        let m = slerp(id, quart, 0.5);
        let attendu = (0.25f32).sin();
        assert!((m[2] - attendu).abs() < 1e-6, "{m:?}");
        // q et −q sont la même rotation : le milieu ne passe pas par le long chemin.
        let neg = quart.map(|v| -v);
        let m2 = slerp(id, neg, 0.5);
        assert!((m2[2].abs() - attendu).abs() < 1e-6, "{m2:?}");
        for t in [0.0, 0.1, 0.5, 0.9, 1.0] {
            let q = slerp(id, quart, t);
            let n: f32 = q.iter().map(|v| v * v).sum();
            assert!((n - 1.0).abs() < 1e-6);
        }
        // Quaternions presque identiques : pas de NaN.
        let q = slerp(id, id, 0.3);
        assert!(q.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn lerp_au_milieu_et_aux_bornes() {
        let a = etat(100, 0.0);
        let mut b = etat(104, 10.0);
        b.cable.tension_n = 2000.0;
        let m = lerp_state(&a, &b, 0.5);
        assert_eq!(m.tick, 102);
        assert!((m.aircraft[0].pos[0] - 5.0).abs() < 1e-12);
        assert!((m.cable.tension_n - 1500.0).abs() < 1e-3);
        assert_eq!(lerp_state(&a, &b, 0.0).aircraft[0].pos[0], 0.0);
        assert_eq!(lerp_state(&a, &b, 1.0).aircraft[0].pos[0], 10.0);
        // alpha hors de [0, 1] : borné.
        assert_eq!(lerp_state(&a, &b, 7.0).aircraft[0].pos[0], 10.0);
        assert_eq!(lerp_state(&a, &b, -1.0).aircraft[0].pos[0], 0.0);
    }

    #[test]
    fn aeronef_present_d_un_seul_cote() {
        let a = etat(0, 0.0);
        let mut b = etat(4, 4.0);
        b.aircraft.push(aeronef(Role::Tug, 50.0, 30.0, 0.0));
        assert_eq!(lerp_state(&a, &b, 0.25).aircraft.len(), 1);
        assert_eq!(lerp_state(&a, &b, 0.75).aircraft.len(), 2);
        assert_eq!(lerp_state(&b, &a, 0.25).aircraft.len(), 2);
        assert_eq!(lerp_state(&b, &a, 0.75).aircraft.len(), 1);
    }

    #[test]
    fn extrapolation_a_vitesse_constante_et_bornee() {
        let a = etat(240, 0.0); // 24 m/s
        let e = extrapolate_state(&a, 24.0, 60.0); // 0,1 s
        assert!((e.aircraft[0].pos[0] - 2.4).abs() < 1e-5);
        assert_eq!(e.tick, 264);
        // Au-delà de la borne (60 pas = 250 ms) : figé.
        let f = extrapolate_state(&a, 10_000.0, 60.0);
        assert!((f.aircraft[0].pos[0] - 6.0).abs() < 1e-5);
        // Jamais vers le passé.
        assert_eq!(extrapolate_state(&a, -5.0, 60.0).aircraft[0].pos[0], 0.0);
    }

    #[test]
    fn echantillonnage_du_tampon() {
        assert!(sample_buffer(&[], 5.0, 60.0).is_none());
        let v = vec![etat(100, 0.0), etat(104, 4.0), etat(112, 20.0)];
        let s = sample_buffer(&v, 102.0, 60.0).unwrap();
        assert_eq!(s.kind, SampleKind::Interpolated);
        assert!((s.state.aircraft[0].pos[0] - 2.0).abs() < 1e-12);
        // Le trou 104 → 112 est comblé linéairement.
        let s = sample_buffer(&v, 108.0, 60.0).unwrap();
        assert!((s.state.aircraft[0].pos[0] - 12.0).abs() < 1e-12);
        // Exactement sur un nœud.
        let s = sample_buffer(&v, 104.0, 60.0).unwrap();
        assert!((s.state.aircraft[0].pos[0] - 4.0).abs() < 1e-12);
        // Avant : tenu. Après : extrapolé puis figé.
        assert_eq!(
            sample_buffer(&v, 50.0, 60.0).unwrap().kind,
            SampleKind::Held
        );
        let s = sample_buffer(&v, 130.0, 60.0).unwrap();
        assert_eq!(s.kind, SampleKind::Extrapolated);
        assert!(s.state.aircraft[0].pos[0] > 20.0);
        assert_eq!(
            sample_buffer(&v, 500.0, 60.0).unwrap().kind,
            SampleKind::Frozen
        );
        // Un seul instantané : tenu avant, extrapolé après.
        let un = vec![etat(100, 0.0)];
        assert_eq!(
            sample_buffer(&un, 90.0, 60.0).unwrap().kind,
            SampleKind::Held
        );
        assert_eq!(
            sample_buffer(&un, 110.0, 60.0).unwrap().kind,
            SampleKind::Extrapolated
        );
    }

    #[test]
    fn continuite_aux_noeuds_entre_interpolation_et_extrapolation() {
        let v = vec![etat(100, 0.0), etat(104, 0.4)]; // 24 m/s = 0,1 m par pas
        let juste_avant = sample_buffer(&v, 103.999, 60.0).unwrap().state.aircraft[0].pos[0];
        let juste_apres = sample_buffer(&v, 104.001, 60.0).unwrap().state.aircraft[0].pos[0];
        assert!((juste_apres - juste_avant).abs() < 1e-3);
    }

    #[test]
    fn le_tampon_remet_les_instantanes_en_ordre_et_refuse_les_doublons() {
        let mut i = Interpolator::new(InterpConfig::default());
        assert!(i.is_empty());
        for (n, t) in [100u64, 108, 104, 112, 104].into_iter().enumerate() {
            let r = i.push(n as u64 * 10_000, etat(t, t as f64));
            assert_eq!(
                r,
                if n == 4 {
                    PushOutcome::Duplicate
                } else {
                    PushOutcome::Inserted
                }
            );
        }
        let ticks: Vec<u64> = i.buf.iter().map(|s| s.tick).collect();
        assert_eq!(ticks, vec![100, 104, 108, 112]);
    }

    #[test]
    fn le_tampon_est_borne_et_refuse_le_trop_vieux() {
        let mut i = Interpolator::new(InterpConfig {
            capacity: 4,
            ..Default::default()
        });
        for t in 100..110u64 {
            i.push(t * 1000, etat(t, t as f64));
        }
        assert_eq!(i.len(), 4);
        assert_eq!(i.buf.front().unwrap().tick, 106);
        assert_eq!(i.push(0, etat(50, 0.0)), PushOutcome::TooOld);
        assert_eq!(i.len(), 4);
    }

    #[test]
    fn horloge_de_rendu_monotone_et_sans_a_coup_malgre_la_gigue() {
        // Instantanés à 60 Hz (un tous les 4 pas) arrivant avec 0 à 50 ms de retard tiré de façon déterministe.
        let mut rng = crate::degraded::Rng::new(3);
        let mut i = Interpolator::new(InterpConfig::default());
        let mut arrivees: Vec<(u64, NetState)> = (0..300u64)
            .map(|n| {
                let tick = 240 + n * 4;
                let envoi_us = crate::ticks_to_us(tick);
                (
                    envoi_us + rng.next_u64() % 50_001,
                    etat(tick, tick as f64 * 0.1),
                )
            })
            .collect();
        arrivees.sort_by_key(|(t, _)| *t);
        let mut prochain = 0;
        let mut dernier: Option<f64> = None;
        let mut max_pas = 0.0f64;
        let mut now = arrivees[0].0;
        while now < arrivees.last().unwrap().0 {
            while prochain < arrivees.len() && arrivees[prochain].0 <= now {
                i.push(arrivees[prochain].0, arrivees[prochain].1.clone());
                prochain += 1;
            }
            if let Some(t) = i.render_tick(now) {
                if let Some(d) = dernier {
                    assert!(t > d, "l'horloge de rendu doit être strictement monotone");
                    // 1 ms de temps local = 0,24 pas ; le glissement ajoute au plus 5 %.
                    max_pas = max_pas.max(t - d);
                }
                dernier = Some(t);
            }
            now += 1000;
        }
        assert!(
            max_pas <= 0.24 * 1.05 + 1e-9,
            "à-coup d'horloge : {max_pas} pas"
        );
    }

    #[test]
    fn le_decalage_suit_le_paquet_le_plus_rapide() {
        let mut i = Interpolator::new(InterpConfig::default());
        // Premier paquet : 40 ms de retard ; ensuite un paquet sans retard.
        i.push(crate::ticks_to_us(1000) + 40_000, etat(1000, 0.0));
        let lent = i.target_offset.unwrap();
        i.push(crate::ticks_to_us(1004), etat(1004, 0.0));
        let rapide = i.target_offset.unwrap();
        assert!(rapide > lent + 9.0, "{lent} puis {rapide}");
    }
}
