//! Briques communes à l'hôte et au client : suivi des numéros de séquence, estimation du RTT, statistiques.

/// Classement d'un paquet entrant selon son numéro de séquence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeqClass {
    /// Plus récent que tout ce qui a été vu (des numéros ont pu être sautés : ils sont peut-être perdus).
    InOrder,
    /// Plus ancien que le plus récent, mais jamais vu : arrivé en retard (réordonné).
    Late,
    /// Déjà vu (paquet dupliqué), ou si ancien qu'on ne peut plus le dire : à jeter.
    Duplicate,
}

/// Suit les numéros de séquence reçus d'un pair (fenêtre glissante de 64 numéros, arithmétique modulo 2³²).
#[derive(Clone, Debug, Default)]
pub struct SeqTracker {
    highest: u32,
    first: u32,
    /// Bit i : le numéro `highest − i` a été vu.
    window: u64,
    unique: u64,
    started: bool,
}

impl SeqTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn observe(&mut self, seq: u32) -> SeqClass {
        if !self.started {
            self.started = true;
            self.highest = seq;
            self.first = seq;
            self.window = 1;
            self.unique = 1;
            return SeqClass::InOrder;
        }
        let ahead = seq.wrapping_sub(self.highest);
        if ahead != 0 && ahead < 0x8000_0000 {
            self.window = if ahead >= 64 { 0 } else { self.window << ahead };
            self.window |= 1;
            self.highest = seq;
            self.unique += 1;
            return SeqClass::InOrder;
        }
        let back = self.highest.wrapping_sub(seq);
        if back >= 64 || self.window & (1u64 << back) != 0 {
            return SeqClass::Duplicate;
        }
        self.window |= 1u64 << back;
        self.unique += 1;
        SeqClass::Late
    }

    /// Paquets distincts reçus.
    pub fn received(&self) -> u64 {
        self.unique
    }

    /// Paquets manquants à ce jour : numéros attendus (du premier au plus récent) moins numéros vus. Un paquet en
    /// retard qui arrive ensuite fait redescendre ce nombre.
    pub fn missing(&self) -> u64 {
        if !self.started {
            return 0;
        }
        let expected = u64::from(self.highest.wrapping_sub(self.first)) + 1;
        expected.saturating_sub(self.unique)
    }
}

/// Estimation du temps d'aller-retour par ping/pong : dernière mesure, moyenne lissée (1/8, comme TCP, RFC 6298),
/// minimum et gigue (écart moyen lissé).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RttEstimator {
    last_us: Option<u64>,
    smoothed_us: f64,
    jitter_us: f64,
    min_us: u64,
    samples: u32,
}

impl RttEstimator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_sample(&mut self, rtt_us: u64) {
        let r = rtt_us as f64;
        if self.samples == 0 {
            self.smoothed_us = r;
            self.jitter_us = r / 2.0;
            self.min_us = rtt_us;
        } else {
            self.jitter_us += ((r - self.smoothed_us).abs() - self.jitter_us) / 4.0;
            self.smoothed_us += (r - self.smoothed_us) / 8.0;
            self.min_us = self.min_us.min(rtt_us);
        }
        self.last_us = Some(rtt_us);
        self.samples = self.samples.saturating_add(1);
    }

    /// Moyenne lissée (µs), `None` tant qu'aucun `Pong` n'est revenu.
    pub fn smoothed_us(&self) -> Option<u64> {
        (self.samples > 0).then(|| self.smoothed_us.round() as u64)
    }

    pub fn last_us(&self) -> Option<u64> {
        self.last_us
    }

    pub fn min_us(&self) -> Option<u64> {
        (self.samples > 0).then_some(self.min_us)
    }

    pub fn jitter_us(&self) -> Option<u64> {
        (self.samples > 0).then(|| self.jitter_us.round() as u64)
    }

    pub fn samples(&self) -> u32 {
        self.samples
    }
}

/// Compteurs d'une extrémité (hôte : agrégés sur tous les clients ; client : sur le lien avec l'hôte).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LinkStats {
    pub rx_packets: u64,
    pub tx_packets: u64,
    /// Datagrammes que le décodeur a refusés (tronqués, corrompus, autre version…).
    pub rx_rejected: u64,
    /// Paquets valides jetés comme doublons.
    pub rx_duplicates: u64,
    /// Paquets arrivés en retard (réordonnés) mais encore utiles.
    pub rx_late: u64,
    /// `State` périmés (pas déjà dépassé) jetés par le client.
    pub rx_stale_states: u64,
    /// Paquets manquants d'après les numéros de séquence (estimation au moment de la lecture).
    pub rx_missing: u64,
    /// Envois que le système a refusés.
    pub tx_errors: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sequence_en_ordre() {
        let mut t = SeqTracker::new();
        for s in 10..200 {
            assert_eq!(t.observe(s), SeqClass::InOrder);
        }
        assert_eq!((t.received(), t.missing()), (190, 0));
    }

    #[test]
    fn doublons_retards_et_trous() {
        let mut t = SeqTracker::new();
        assert_eq!(t.observe(0), SeqClass::InOrder);
        assert_eq!(t.observe(1), SeqClass::InOrder);
        assert_eq!(t.observe(1), SeqClass::Duplicate);
        assert_eq!(t.observe(5), SeqClass::InOrder);
        assert_eq!(t.missing(), 3, "2, 3 et 4 manquent");
        assert_eq!(t.observe(3), SeqClass::Late);
        assert_eq!(t.observe(3), SeqClass::Duplicate);
        assert_eq!(t.missing(), 2);
        assert_eq!(t.observe(5), SeqClass::Duplicate);
        assert_eq!(t.observe(2), SeqClass::Late);
        assert_eq!(t.observe(4), SeqClass::Late);
        assert_eq!(t.missing(), 0);
    }

    #[test]
    fn un_paquet_tres_ancien_est_jete() {
        let mut t = SeqTracker::new();
        t.observe(0);
        t.observe(1000);
        assert_eq!(t.observe(5), SeqClass::Duplicate);
        // Un grand saut vide la fenêtre.
        assert_eq!(t.observe(1001), SeqClass::InOrder);
        assert_eq!(t.observe(1000), SeqClass::Duplicate);
        assert_eq!(t.observe(999), SeqClass::Late);
    }

    #[test]
    fn la_sequence_traverse_le_debordement_de_u32() {
        let mut t = SeqTracker::new();
        for s in [u32::MAX - 2, u32::MAX - 1, u32::MAX, 0, 1, 2] {
            assert_eq!(t.observe(s), SeqClass::InOrder);
        }
        assert_eq!(t.observe(u32::MAX), SeqClass::Duplicate);
        assert_eq!(t.observe(1), SeqClass::Duplicate);
        assert_eq!(t.missing(), 0);
        assert_eq!(t.observe(5), SeqClass::InOrder);
        assert_eq!(t.missing(), 2);
        assert_eq!(t.observe(4), SeqClass::Late);
    }

    #[test]
    fn numero_extreme_sans_panique() {
        let mut t = SeqTracker::new();
        t.observe(0);
        for s in [0x8000_0000, 0x7FFF_FFFF, 0x8000_0001, u32::MAX, 1, 0] {
            t.observe(s);
        }
    }

    #[test]
    fn rtt_lisse() {
        let mut r = RttEstimator::new();
        assert_eq!(r.smoothed_us(), None);
        r.add_sample(40_000);
        assert_eq!(r.smoothed_us(), Some(40_000));
        for _ in 0..100 {
            r.add_sample(20_000);
        }
        let s = r.smoothed_us().unwrap();
        assert!((s as i64 - 20_000).abs() < 100, "{s}");
        assert_eq!(r.min_us(), Some(20_000));
        assert_eq!(r.last_us(), Some(20_000));
        assert!(r.jitter_us().unwrap() < 100);
        assert_eq!(r.samples(), 101);
    }
}
