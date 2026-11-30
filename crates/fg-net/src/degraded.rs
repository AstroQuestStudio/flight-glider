//! Réseau dégradé pour les tests : une enveloppe de [`Transport`] qui perd, duplique, retarde et réordonne les paquets
//! **envoyés** (pour dégrader les deux sens, on enveloppe l'hôte et le client). Le tirage vient d'un générateur à graine
//! fixe et les retards se comptent sur l'horloge virtuelle passée à chaque appel : même graine, même histoire.

use std::io;
use std::net::SocketAddr;

use crate::transport::Transport;

/// Générateur SplitMix64 : petit, déterministe, sans dépendance.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Réel dans [0, 1).
    pub fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Défauts du réseau simulé.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NetProfile {
    /// Probabilité de perdre un paquet (0 à 1).
    pub loss: f64,
    /// Probabilité de l'envoyer deux fois.
    pub duplicate: f64,
    /// Retard fixe (µs).
    pub delay_us: u64,
    /// Gigue : retard supplémentaire tiré uniformément dans 0..=jitter_us (elle réordonne des paquets proches).
    pub jitter_us: u64,
    /// Probabilité de retarder un paquet de `reorder_extra_us` en plus (réordonnancement franc).
    pub reorder: f64,
    pub reorder_extra_us: u64,
}

impl NetProfile {
    /// Réseau parfait : ni perte, ni retard.
    pub const fn perfect() -> Self {
        Self {
            loss: 0.0,
            duplicate: 0.0,
            delay_us: 0,
            jitter_us: 0,
            reorder: 0.0,
            reorder_extra_us: 0,
        }
    }

    /// Perte, retard fixe et gigue (µs).
    pub const fn lossy(loss: f64, delay_us: u64, jitter_us: u64) -> Self {
        Self {
            loss,
            delay_us,
            jitter_us,
            ..Self::perfect()
        }
    }
}

impl Default for NetProfile {
    fn default() -> Self {
        Self::perfect()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DegradedStats {
    pub sent: u64,
    pub lost: u64,
    pub duplicated: u64,
    pub delivered: u64,
}

struct Pending {
    release_us: u64,
    order: u64,
    addr: SocketAddr,
    data: Vec<u8>,
}

/// Enveloppe qui dégrade les paquets envoyés par le transport enveloppé.
pub struct Degraded<T: Transport> {
    inner: T,
    profile: NetProfile,
    rng: Rng,
    queue: Vec<Pending>,
    order: u64,
    stats: DegradedStats,
}

impl<T: Transport> Degraded<T> {
    pub fn new(inner: T, profile: NetProfile, seed: u64) -> Self {
        Self {
            inner,
            profile,
            rng: Rng::new(seed),
            queue: Vec::new(),
            order: 0,
            stats: DegradedStats::default(),
        }
    }

    pub fn set_profile(&mut self, profile: NetProfile) {
        self.profile = profile;
    }

    pub fn stats(&self) -> DegradedStats {
        self.stats
    }

    pub fn inner(&self) -> &T {
        &self.inner
    }

    /// Paquets encore en vol (retardés).
    pub fn in_flight(&self) -> usize {
        self.queue.len()
    }

    /// Remet au transport enveloppé tout paquet dont l'heure est venue, dans l'ordre d'arrivée simulé.
    fn flush(&mut self, now_us: u64) {
        if self.queue.is_empty() {
            return;
        }
        let mut due: Vec<Pending> = Vec::new();
        let mut i = 0;
        while i < self.queue.len() {
            if self.queue[i].release_us <= now_us {
                due.push(self.queue.swap_remove(i));
            } else {
                i += 1;
            }
        }
        due.sort_by_key(|p| (p.release_us, p.order));
        for p in due {
            // Une erreur d'envoi est une perte de plus, comme sur un vrai réseau.
            if self.inner.send_to(&p.data, p.addr, now_us).is_ok() {
                self.stats.delivered += 1;
            }
        }
    }

    fn delay(&mut self) -> u64 {
        let p = self.profile;
        let mut d = p.delay_us;
        if p.jitter_us > 0 {
            d += self.rng.next_u64() % (p.jitter_us + 1);
        }
        if p.reorder > 0.0 && self.rng.next_f64() < p.reorder {
            d += p.reorder_extra_us;
        }
        d
    }
}

impl<T: Transport> Transport for Degraded<T> {
    fn local_addr(&self) -> io::Result<SocketAddr> {
        self.inner.local_addr()
    }

    fn send_to(&mut self, buf: &[u8], addr: SocketAddr, now_us: u64) -> io::Result<()> {
        self.stats.sent += 1;
        let p = self.profile;
        if p.loss > 0.0 && self.rng.next_f64() < p.loss {
            self.stats.lost += 1;
        } else {
            let copies = if p.duplicate > 0.0 && self.rng.next_f64() < p.duplicate {
                self.stats.duplicated += 1;
                2
            } else {
                1
            };
            for _ in 0..copies {
                let release_us = now_us + self.delay();
                self.order += 1;
                self.queue.push(Pending {
                    release_us,
                    order: self.order,
                    addr,
                    data: buf.to_vec(),
                });
            }
        }
        self.flush(now_us);
        Ok(())
    }

    fn recv_from(
        &mut self,
        buf: &mut [u8],
        now_us: u64,
    ) -> io::Result<Option<(usize, SocketAddr)>> {
        self.flush(now_us);
        self.inner.recv_from(buf, now_us)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::{RECV_BUFFER, UdpTransport};

    #[test]
    fn le_generateur_est_deterministe_et_uniforme() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        assert!((0..100).all(|_| a.next_u64() == b.next_u64()));
        let mut r = Rng::new(1);
        let moyenne: f64 = (0..20_000).map(|_| r.next_f64()).sum::<f64>() / 20_000.0;
        assert!((moyenne - 0.5).abs() < 0.01, "moyenne {moyenne}");
        assert!((0..1000).all(|_| (0.0..1.0).contains(&r.next_f64())));
    }

    /// Envoie `n` datagrammes numérotés à travers l'enveloppe, une milliseconde virtuelle entre deux, et renvoie
    /// l'ordre dans lequel le destinataire les voit.
    fn passer(profile: NetProfile, seed: u64, n: u32) -> (Vec<u32>, DegradedStats) {
        let mut rx = UdpTransport::bind_loopback().unwrap();
        let mut tx = Degraded::new(UdpTransport::bind_loopback().unwrap(), profile, seed);
        let dest = rx.local_addr().unwrap();
        let mut vus = Vec::new();
        let mut buf = [0u8; RECV_BUFFER];
        let mut now = 0u64;
        let mut lire = |now: u64, vus: &mut Vec<u32>, rx: &mut UdpTransport| {
            while let Some((len, _)) = rx.recv_from(&mut buf, now).unwrap() {
                vus.push(u32::from_le_bytes(buf[..len].try_into().unwrap()));
            }
        };
        for i in 0..n {
            tx.send_to(&i.to_le_bytes(), dest, now).unwrap();
            now += 1000;
            tx.send_to(&u32::MAX.to_le_bytes(), dest, now).unwrap(); // pousse la file
            // Vide la boucle locale : la remise au noyau est asynchrone.
            std::thread::yield_now();
            lire(now, &mut vus, &mut rx);
        }
        // Laisse partir ce qui est encore retardé.
        for _ in 0..200 {
            now += 1000;
            tx.recv_from(&mut [0u8; RECV_BUFFER], now).unwrap();
            std::thread::yield_now();
            lire(now, &mut vus, &mut rx);
        }
        assert_eq!(tx.in_flight(), 0);
        // Laisse au noyau le temps de remettre les derniers datagrammes.
        std::thread::sleep(std::time::Duration::from_millis(30));
        lire(now, &mut vus, &mut rx);
        vus.retain(|v| *v != u32::MAX);
        (vus, tx.stats())
    }

    #[test]
    fn un_reseau_parfait_ne_change_rien() {
        let (vus, s) = passer(NetProfile::perfect(), 1, 100);
        assert_eq!(vus, (0..100).collect::<Vec<_>>());
        assert_eq!((s.lost, s.duplicated), (0, 0));
    }

    #[test]
    fn la_perte_suit_le_taux_demande_et_la_graine() {
        let (a, sa) = passer(NetProfile::lossy(0.3, 0, 0), 9, 400);
        let (b, _) = passer(NetProfile::lossy(0.3, 0, 0), 9, 400);
        assert_eq!(a, b, "même graine, même histoire");
        assert!(sa.lost > 0);
        // 800 envois (dont 400 de poussée), 30 % de perte attendue.
        let taux = sa.lost as f64 / sa.sent as f64;
        assert!((taux - 0.3).abs() < 0.06, "taux {taux}");
        assert!(a.len() < 400);
    }

    #[test]
    fn la_duplication_et_le_reordonnancement_se_produisent() {
        let profil = NetProfile {
            duplicate: 0.2,
            reorder: 0.3,
            reorder_extra_us: 5_000,
            ..NetProfile::lossy(0.0, 1_000, 3_000)
        };
        let (vus, s) = passer(profil, 5, 300);
        assert!(s.duplicated > 20, "{} doublons", s.duplicated);
        let doublons = vus.len() - {
            let mut u = vus.clone();
            u.sort_unstable();
            u.dedup();
            u.len()
        };
        assert!(doublons > 0);
        assert!(
            vus.windows(2).any(|w| w[1] < w[0]),
            "aucun paquet réordonné"
        );
        // Rien ne se perd.
        let mut u = vus;
        u.sort_unstable();
        u.dedup();
        assert_eq!(u, (0..300).collect::<Vec<_>>());
    }

    #[test]
    fn le_retard_se_compte_sur_l_horloge_virtuelle() {
        let mut rx = UdpTransport::bind_loopback().unwrap();
        let mut tx = Degraded::new(
            UdpTransport::bind_loopback().unwrap(),
            NetProfile::lossy(0.0, 20_000, 0),
            3,
        );
        let dest = rx.local_addr().unwrap();
        let mut buf = [0u8; RECV_BUFFER];
        tx.send_to(b"x", dest, 1_000).unwrap();
        assert_eq!(tx.in_flight(), 1);
        tx.recv_from(&mut buf, 20_999).unwrap();
        assert_eq!(tx.in_flight(), 1, "pas encore l'heure");
        tx.recv_from(&mut buf, 21_000).unwrap();
        assert_eq!(tx.in_flight(), 0);
        let mut ok = false;
        for _ in 0..2000 {
            if rx.recv_from(&mut buf, 0).unwrap().is_some() {
                ok = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(ok);
    }
}
