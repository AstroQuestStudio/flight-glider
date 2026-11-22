//! Variomètre sonore : le son que fait un vario de planeur.
//!
//! - **en montée** (au-dessus de +0,3 m/s) : des bips, d'autant plus aigus et plus rapprochés que la montée est forte ;
//! - **en descente forte** (sous −2 m/s) : un son grave continu, de plus en plus grave ;
//! - entre les deux : silence.
//!
//! Les lois (hauteur du bip, cadence, seuils) sont des **choix de réglage**, pas une copie d'un instrument précis : les
//! variomètres réels diffèrent d'un constructeur à l'autre (à ajuster avec des pilotes). Le générateur est pur : mêmes
//! entrées, mêmes échantillons.

use std::f64::consts::TAU;

/// En dessous de cette montée (m/s), pas de bip.
pub const CLIMB_THRESHOLD: f64 = 0.3;
/// En dessous de cette vitesse verticale (m/s), le son de descente est continu.
pub const SINK_THRESHOLD: f64 = -2.0;
/// Amplitude maximale (de 0 à 1) : on laisse de la marge au volume du système.
pub const MAX_AMPLITUDE: f64 = 0.5;

/// Hauteur du bip de montée (Hz) : 600 Hz à +0,3 m/s, 1 500 Hz à +6 m/s et au-delà.
pub fn climb_tone_hz(vz: f64) -> f64 {
    (600.0 + 160.0 * (vz - CLIMB_THRESHOLD)).clamp(600.0, 1_500.0)
}

/// Période du bip de montée (s) : 0,9 s à +0,3 m/s, 0,16 s à +6 m/s et au-delà.
pub fn beep_period_s(vz: f64) -> f64 {
    (0.9 - 0.13 * (vz - CLIMB_THRESHOLD)).clamp(0.16, 0.9)
}

/// Hauteur du son de descente (Hz) : 280 Hz à −2 m/s, 120 Hz à −6 m/s et au-delà (de plus en plus grave).
pub fn sink_tone_hz(vz: f64) -> f64 {
    (280.0 + 40.0 * (vz - SINK_THRESHOLD)).clamp(120.0, 280.0)
}

/// Profil sonore d'un variomètre. Certains planeurs ont un instrument électrique **sonore**, d'autres un variomètre
/// pneumatique (capsule, aiguille) sans aucun son : le profil est une propriété du planeur.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VarioProfile {
    /// Réglage maison (bips de 600 à 1 500 Hz, son grave sous −2 m/s) ; lois inventées.
    #[default]
    Generic,
    /// Comportement du variomètre audio de **XCSoar**, lu dans son code source (`VarioSynthesiser.cpp`,
    /// `VarioSettings.cpp`) : 200 / 500 / 1 500 Hz à −5 / 0 / +5 m/s, bips de période 600 ms (0 m/s) à 150 ms (+5 m/s)
    /// audibles les deux tiers de la période, son continu en descente, sinusoïde.
    XcSoar,
    /// Variomètre pneumatique ou instrument sans son : silence.
    None,
}

impl VarioProfile {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_lowercase().replace('é', "e").as_str() {
            "generique" | "generic" => Some(Self::Generic),
            "xcsoar" => Some(Self::XcSoar),
            "aucun" | "none" | "pneumatique" => Some(Self::None),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Generic => "générique",
            Self::XcSoar => "XCSoar",
            Self::None => "aucun (pneumatique)",
        }
    }
}

/// Fréquence XCSoar (Hz) pour la vitesse verticale `vz` (m/s) : 200 à −5, 500 à 0, 1 500 à +5, linéaire entre, bornée.
pub fn xcsoar_tone_hz(vz: f64) -> f64 {
    let v = vz.clamp(-5.0, 5.0);
    if v >= 0.0 {
        500.0 + v / 5.0 * 1_000.0
    } else {
        500.0 + v / 5.0 * 300.0
    }
}

/// Période du bip XCSoar (s) en montée : 600 ms à 0 m/s, 150 ms à +5 m/s et au-delà (linéaire).
pub fn xcsoar_period_s(vz: f64) -> f64 {
    (0.150 + (5.0 - vz.clamp(0.0, 5.0)) * 0.090).clamp(0.150, 0.600)
}

/// Générateur d'échantillons mono.
#[derive(Clone, Debug, Default)]
pub struct VarioVoice {
    profile: VarioProfile,
    phase: f64,
    /// Position dans le bip courant, en fraction de période (0..1).
    beep_clock: f64,
    /// Enveloppe lissée (0..1) : évite les claquements aux débuts et fins de bip.
    gain: f64,
}

impl VarioVoice {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_profile(profile: VarioProfile) -> Self {
        Self {
            profile,
            ..Self::default()
        }
    }

    /// Échantillon suivant (−1..1) pour la vitesse verticale `vz` (m/s, positive en montée) à `sample_rate` Hz.
    pub fn sample(&mut self, vz: f64, sample_rate: f64) -> f32 {
        let dt = 1.0 / sample_rate;
        let (freq, target) = match self.profile {
            VarioProfile::None => (500.0, 0.0),
            VarioProfile::XcSoar => {
                if vz > 0.0 {
                    // Bip : audible les deux premiers tiers de la période, silence le dernier tiers.
                    self.beep_clock = (self.beep_clock + dt / xcsoar_period_s(vz)).fract();
                    (
                        xcsoar_tone_hz(vz),
                        if self.beep_clock < 2.0 / 3.0 {
                            1.0
                        } else {
                            0.0
                        },
                    )
                } else if vz < 0.0 {
                    self.beep_clock = 0.0;
                    (xcsoar_tone_hz(vz), 1.0)
                } else {
                    self.beep_clock = 0.0;
                    (xcsoar_tone_hz(0.0), 0.0)
                }
            }
            VarioProfile::Generic => self.generic_voice(vz, dt),
        };
        // Enveloppe : ≈ 8 ms de montée et de descente.
        let k = (dt / 0.008).min(1.0);
        self.gain += (target - self.gain) * k;
        self.phase = (self.phase + TAU * freq * dt).rem_euclid(TAU);
        (MAX_AMPLITUDE * self.gain * self.phase.sin()) as f32
    }

    /// Réglage maison : (fréquence, cible d'enveloppe).
    fn generic_voice(&mut self, vz: f64, dt: f64) -> (f64, f64) {
        let (freq, target) = if vz >= CLIMB_THRESHOLD {
            // Bip : actif la première moitié de la période.
            self.beep_clock = (self.beep_clock + dt / beep_period_s(vz)).fract();
            (
                climb_tone_hz(vz),
                if self.beep_clock < 0.5 { 1.0 } else { 0.0 },
            )
        } else if vz <= SINK_THRESHOLD {
            self.beep_clock = 0.0;
            (sink_tone_hz(vz), 1.0)
        } else {
            self.beep_clock = 0.0;
            (climb_tone_hz(CLIMB_THRESHOLD), 0.0)
        };
        (freq, target)
    }
}

/// Bruit de l'air autour du cockpit : un bruit blanc déterministe filtré (passe-bas du premier ordre) dont le volume
/// croît avec le carré de la vitesse et dont la fréquence de coupure monte avec elle. Silencieux à l'arrêt. Les lois
/// (270 km/h → amplitude maximale, coupures de 250 à 3 500 Hz) sont des **choix de réglage**, pas une mesure d'habitacle.
#[derive(Clone, Debug)]
pub struct WindVoice {
    rng: u64,
    lp1: f64,
    lp2: f64,
}

/// Vitesse (m/s) pour laquelle le bruit atteint son amplitude maximale : 270 km/h (V_NE de l'ASH 31 Mi).
pub const WIND_FULL_SPEED: f64 = 270.0 / 3.6;
/// Amplitude maximale du bruit de vent (de 0 à 1) : plus bas que le variomètre pour ne pas le couvrir.
pub const WIND_MAX_AMPLITUDE: f64 = 0.35;

impl Default for WindVoice {
    fn default() -> Self {
        Self::new()
    }
}

impl WindVoice {
    pub fn new() -> Self {
        Self {
            rng: 0x9E37_79B9_7F4A_7C15,
            lp1: 0.0,
            lp2: 0.0,
        }
    }

    /// Échantillon suivant (−1..1) pour la vitesse air `airspeed` (m/s) à `sample_rate` Hz.
    pub fn sample(&mut self, airspeed: f64, sample_rate: f64) -> f32 {
        let k = (airspeed / WIND_FULL_SPEED).clamp(0.0, 1.0);
        // Bruit blanc uniforme (xorshift64), de −1 à 1.
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        let white = (self.rng >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0;
        // Deux passe-bas en cascade : coupure de 250 Hz (calme) à 3 500 Hz (vitesse maximale).
        let cutoff = 250.0 + 3_250.0 * k;
        let a = 1.0 - (-TAU * cutoff / sample_rate).exp();
        self.lp1 += a * (white - self.lp1);
        self.lp2 += a * (self.lp1 - self.lp2);
        // Le filtre retire de l'énergie : on compense grossièrement pour garder un niveau comparable.
        let gain = 2.2 * WIND_MAX_AMPLITUDE * k * k;
        (gain * self.lp2).clamp(-1.0, 1.0) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f64 = 44_100.0;

    fn render_wind(v: f64, seconds: f64) -> Vec<f32> {
        let mut w = WindVoice::new();
        (0..(seconds * SR) as usize)
            .map(|_| w.sample(v, SR))
            .collect()
    }

    /// Part de l'énergie au-dessus de ≈ 1 kHz, estimée par l'énergie de la différence première (filtre passe-haut).
    fn brightness(x: &[f32]) -> f64 {
        let e: f64 = x.iter().map(|s| (*s as f64).powi(2)).sum();
        let d: f64 = x.windows(2).map(|w| ((w[1] - w[0]) as f64).powi(2)).sum();
        d / e.max(1e-12)
    }

    #[test]
    fn le_bruit_du_vent_croit_avec_la_vitesse_et_s_eclaircit() {
        let (lent, moyen, vite) = (
            render_wind(15.0, 1.0),
            render_wind(40.0, 1.0),
            render_wind(75.0, 1.0),
        );
        let (r1, r2, r3) = (rms(&lent), rms(&moyen), rms(&vite));
        assert!(r1 < r2 && r2 < r3, "{r1} {r2} {r3}");
        // À l'arrêt : silence ; à pleine vitesse : fort mais borné.
        assert!(rms(&render_wind(0.0, 0.5)) < 1e-9);
        assert!(r3 > 0.05 && r3 <= WIND_MAX_AMPLITUDE * 1.01, "{r3}");
        // Plus rapide = plus aigu (la coupure monte).
        assert!(
            brightness(&vite) > brightness(&lent),
            "{} {}",
            brightness(&vite),
            brightness(&lent)
        );
    }

    #[test]
    fn le_bruit_du_vent_est_deterministe_et_borne() {
        for v in [5.0, 30.0, 90.0, 500.0] {
            let x = render_wind(v, 0.5);
            assert_eq!(x, render_wind(v, 0.5));
            assert!(x.iter().all(|s| s.abs() <= 1.0 && s.is_finite()));
        }
    }

    fn render(vz: f64, seconds: f64) -> Vec<f32> {
        let mut v = VarioVoice::new();
        (0..(seconds * SR) as usize)
            .map(|_| v.sample(vz, SR))
            .collect()
    }

    fn rms(x: &[f32]) -> f64 {
        (x.iter().map(|s| (*s as f64).powi(2)).sum::<f64>() / x.len() as f64).sqrt()
    }

    /// Nombre de bips : fronts montants de l'enveloppe (fenêtres de 10 ms au-dessus d'un seuil).
    fn count_beeps(x: &[f32]) -> usize {
        let win = (SR * 0.010) as usize;
        let on: Vec<bool> = x.chunks(win).map(|c| rms(c) > 0.1).collect();
        on.windows(2).filter(|w| !w[0] && w[1]).count()
    }

    /// Fréquence dominante (Hz) : passages à zéro montants, comptés seulement dans les fenêtres de 10 ms assez fortes.
    fn zero_cross_hz(x: &[f32]) -> f64 {
        // Fenêtre de 10,7 ms : pas multiple des périodes testées, sinon un front tombe toujours sur le bord.
        let win = (SR * 0.0107) as usize;
        let (mut n, mut secs) = (0usize, 0.0);
        for c in x.chunks_exact(win).filter(|c| rms(c) > 0.1) {
            n += c.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
            secs += win as f64 / SR;
        }
        n as f64 / secs
    }
    fn render_profile(p: VarioProfile, vz: f64, seconds: f64) -> Vec<f32> {
        let mut v = VarioVoice::with_profile(p);
        (0..(seconds * SR) as usize)
            .map(|_| v.sample(vz, SR))
            .collect()
    }

    #[test]
    fn le_profil_xcsoar_suit_les_valeurs_du_code_source() {
        // 200 / 500 / 1 500 Hz à −5 / 0 / +5 m/s ; périodes 600 ms (0 m/s) et 150 ms (+5 m/s).
        assert_eq!(xcsoar_tone_hz(-5.0), 200.0);
        assert_eq!(xcsoar_tone_hz(0.0), 500.0);
        assert_eq!(xcsoar_tone_hz(5.0), 1_500.0);
        assert_eq!(xcsoar_tone_hz(2.5), 1_000.0);
        assert_eq!(xcsoar_tone_hz(99.0), 1_500.0, "borné");
        assert!((xcsoar_period_s(0.0) - 0.600).abs() < 1e-12);
        assert!((xcsoar_period_s(5.0) - 0.150).abs() < 1e-12);
        // Bips mesurés : à +2,5 m/s la période est 0,15 + 2,5 × 0,09 = 0,375 s : 8 bips en 3 s.
        let x = render_profile(VarioProfile::XcSoar, 2.5, 3.0);
        let n = count_beeps(&x);
        assert!((7..=9).contains(&n), "{n} bips");
        // Deux tiers audibles : part des fenêtres de 10 ms actives ≈ 0,67.
        let win = (SR * 0.010) as usize;
        let on =
            x.chunks(win).filter(|c| rms(c) > 0.1).count() as f64 / x.chunks(win).count() as f64;
        assert!((on - 2.0 / 3.0).abs() < 0.08, "part audible {on}");
        // Descente : son continu (aucune fenêtre silencieuse hors démarrage).
        let d = render_profile(VarioProfile::XcSoar, -3.0, 1.0);
        assert_eq!(d.chunks(win).skip(2).filter(|c| rms(c) < 0.1).count(), 0);
        // Air calme (0 m/s) : silence.
        assert!(rms(&render_profile(VarioProfile::XcSoar, 0.0, 0.5)) < 1e-3);
    }

    #[test]
    fn un_variometre_pneumatique_ne_fait_aucun_bruit() {
        for vz in [-6.0, -1.0, 0.0, 1.0, 4.0] {
            assert!(
                rms(&render_profile(VarioProfile::None, vz, 0.5)) < 1e-9,
                "vz {vz}"
            );
        }
        assert_eq!(VarioProfile::parse("XCSoar"), Some(VarioProfile::XcSoar));
        assert_eq!(
            VarioProfile::parse("Générique"),
            Some(VarioProfile::Generic)
        );
        assert_eq!(VarioProfile::parse("pneumatique"), Some(VarioProfile::None));
        assert_eq!(VarioProfile::parse("x"), None);
        // Le profil générique reste identique à l'ancien comportement.
        assert_eq!(
            render_profile(VarioProfile::Generic, 2.0, 0.5),
            render(2.0, 0.5)
        );
    }

    #[test]
    fn silence_dans_la_zone_morte() {
        for vz in [-1.9, -0.5, 0.0, 0.2] {
            let x = render(vz, 1.0);
            assert!(rms(&x) < 1e-3, "vz {vz}: {}", rms(&x));
        }
    }

    #[test]
    fn la_montee_fait_des_bips_de_plus_en_plus_rapproches_et_aigus() {
        let (lent, vite) = (render(1.0, 6.0), render(4.0, 6.0));
        let (n1, n4) = (count_beeps(&lent), count_beeps(&vite));
        // Période 0,9 − 0,13 × 0,7 = 0,81 s → ≈ 7 bips en 6 s ; à +4 m/s : 0,9 − 0,13 × 3,7 = 0,42 s → ≈ 14.
        assert!((6..=8).contains(&n1), "bips à +1 m/s : {n1}");
        assert!((13..=15).contains(&n4), "bips à +4 m/s : {n4}");
        assert!(n4 > n1);
        // Hauteur : 600 + 160 × 0,7 = 712 Hz à +1 m/s ; 600 + 160 × 3,7 = 1 192 Hz à +4 m/s.
        let (f1, f4) = (zero_cross_hz(&lent), zero_cross_hz(&vite));
        assert!((f1 - 712.0).abs() < 40.0, "{f1}");
        assert!((f4 - 1_192.0).abs() < 60.0, "{f4}");
    }

    #[test]
    fn la_descente_forte_fait_un_son_grave_continu() {
        let x = render(-4.0, 2.0);
        // Continu : toutes les fenêtres de 10 ms sont actives (hors les 8 ms de montée du début).
        let win = (SR * 0.010) as usize;
        let quiet = x.chunks(win).skip(2).filter(|c| rms(c) < 0.1).count();
        assert_eq!(quiet, 0, "le son de descente a des trous");
        let f = zero_cross_hz(&x);
        assert!(
            (f - 200.0).abs() < 10.0,
            "{f} Hz au lieu de 200 Hz (280 + 40 × (−4 + 2))"
        );
        // Plus la descente est forte, plus c'est grave.
        assert!(zero_cross_hz(&render(-6.0, 2.0)) < f);
    }

    #[test]
    fn l_amplitude_est_bornee_et_le_signal_deterministe() {
        for vz in [-8.0, -3.0, 0.5, 2.0, 8.0] {
            let x = render(vz, 1.0);
            assert!(x.iter().all(|s| s.abs() <= MAX_AMPLITUDE as f32 + 1e-6));
            assert_eq!(x, render(vz, 1.0));
        }
        // Les lois sont monotones.
        assert!(climb_tone_hz(5.0) > climb_tone_hz(1.0) && beep_period_s(5.0) < beep_period_s(1.0));
        assert!(sink_tone_hz(-6.0) < sink_tone_hz(-3.0));
    }
}
