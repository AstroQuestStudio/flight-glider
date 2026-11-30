//! Variomètre sonore : le son que fait un vario de planeur.
//!
//! - **en montée** (au-dessus de +0,3 m/s) : des bips, d'autant plus aigus et plus rapprochés que la montée est forte ;
//! - **en descente forte** (sous −2 m/s) : un son grave continu, de plus en plus grave ;
//! - entre les deux : silence.
//!
//! Les lois du profil [`VarioProfile::Generic`] (hauteur du bip, cadence, seuils) sont des **choix de réglage**, pas une
//! copie d'un instrument précis : les variomètres réels diffèrent d'un constructeur à l'autre (à ajuster avec des
//! pilotes). Les profils `XcSoar`, `Lxnav` et `Borgelt` suivent des sources documentées (`docs/recherche/15-sons-vario.md`) ;
//! ce que les sources ne donnent pas est marqué **NON VÉRIFIÉ** dans la documentation de la constante concernée.
//! [`VarioSpec`] décrit le variomètre d'un planeur (profil, volume, filtre, bande morte) ; [`StfVoice`] joue le son de
//! vitesse à adopter. Les générateurs sont purs : mêmes entrées, mêmes échantillons.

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

/// Nœud en m/s (1 kt = 1 852 m / 3 600 s).
pub const KT_MS: f64 = 1852.0 / 3600.0;

/// Profil sonore d'un variomètre. Certains planeurs ont un instrument électrique **sonore**, d'autres un variomètre
/// pneumatique (capsule, aiguille) sans aucun son : le profil est une propriété du planeur.
///
/// Les profils reprennent des comportements **documentés** (voir `docs/recherche/15-sons-vario.md`) ; tout chiffre
/// que la recherche n'a pas trouvé est marqué « NON VÉRIFIÉ » à l'endroit où il est défini.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VarioProfile {
    /// Réglage maison (bips de 600 à 1 500 Hz, son grave sous −2 m/s) ; lois inventées.
    #[default]
    Generic,
    /// Comportement du variomètre audio de **XCSoar**, lu dans son code source (`VarioSynthesiser.cpp`,
    /// `VarioSettings.cpp`) : 200 / 500 / 1 500 Hz à −5 / 0 / +5 m/s, bips de période 600 ms (0 m/s) à 150 ms (+5 m/s)
    /// audibles les deux tiers de la période, son continu en descente, sinusoïde.
    XcSoar,
    /// Mode « Linear positive » des **LXNAV** (manuels V7 FR et 80xx/90xx DE) : en montée, ton interrompu dont la
    /// cadence des coupures croît avec la fréquence ; à zéro et en descente, ton continu dont la fréquence baisse
    /// linéairement. Les réglages (fréquences à 0 %, +100 %, −100 %) sont dans [`LxnavTuning`] ; **leurs valeurs par
    /// défaut, l'échelle de 100 % et la cadence des coupures sont NON VÉRIFIÉES** (absentes des manuels lus).
    Lxnav,
    /// Variomètre **Borgelt** B50 (manuel) : ton haché en montée, saturant à 15 kt (≈ 7,7 m/s) ; ton plein en descente,
    /// qui devient des « clics » au-delà de −5 kt (≈ −2,6 m/s). **Fréquences et cadences NON VÉRIFIÉES** (le manuel
    /// n'en donne aucune) : voir les constantes `BORGELT_*`.
    Borgelt,
    /// Variomètre pneumatique ou instrument sans son : silence.
    None,
}

impl VarioProfile {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_lowercase().replace('é', "e").as_str() {
            "generique" | "generic" => Some(Self::Generic),
            "xcsoar" => Some(Self::XcSoar),
            "lxnav" => Some(Self::Lxnav),
            "borgelt" => Some(Self::Borgelt),
            "aucun" | "none" | "pneumatique" => Some(Self::None),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Generic => "générique",
            Self::XcSoar => "XCSoar",
            Self::Lxnav => "LXNAV (Linear positive)",
            Self::Borgelt => "Borgelt",
            Self::None => "aucun (pneumatique)",
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Réglages du mode LXNAV « Linear positive »
// ---------------------------------------------------------------------------------------------------------------

/// Fréquence à 0 % (Hz). **NON VÉRIFIÉ** : le manuel ne donne pas la valeur par défaut, choix plausible.
pub const LXNAV_FREQ_ZERO_HZ: f64 = 600.0;
/// Fréquence à +100 % (Hz). **NON VÉRIFIÉ** : choix plausible.
pub const LXNAV_FREQ_PLUS_HZ: f64 = 1_200.0;
/// Fréquence à −100 % (Hz). **NON VÉRIFIÉ** : choix plausible.
pub const LXNAV_FREQ_MINUS_HZ: f64 = 200.0;
/// Vitesse verticale (m/s) qui correspond à ±100 %. **NON VÉRIFIÉ** : le manuel ne dit pas à quelle échelle se
/// rapporte le pourcentage ; 5 m/s est repris de l'échelle de XCSoar.
pub const LXNAV_FULL_SCALE_MS: f64 = 5.0;
/// Cadence des coupures (Hz) juste au-dessus de 0 m/s. **NON VÉRIFIÉ** : la fiche dit seulement qu'elle croît avec la
/// fréquence, sans chiffre.
pub const LXNAV_CHOP_MIN_HZ: f64 = 1.5;
/// Cadence des coupures (Hz) à +100 %. **NON VÉRIFIÉ**.
pub const LXNAV_CHOP_MAX_HZ: f64 = 8.0;
/// Durée de chaque coupure (s). Le manuel V7 parle d'une interruption de « quelques ms » ; 40 ms est **NON VÉRIFIÉ**.
pub const LXNAV_GAP_S: f64 = 0.040;

/// Les trois fréquences réglables du mode LXNAV (« Freq at 0 % », « Freq at +100 % », « Freq at −100 % ») et l'échelle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LxnavTuning {
    /// Fréquence à 0 % (Hz).
    pub freq_zero_hz: f64,
    /// Fréquence à +100 % (Hz).
    pub freq_plus_hz: f64,
    /// Fréquence à −100 % (Hz).
    pub freq_minus_hz: f64,
    /// Vitesse verticale (m/s) qui vaut 100 %.
    pub full_scale_ms: f64,
}

impl Default for LxnavTuning {
    /// Valeurs par défaut **NON VÉRIFIÉES** (voir les constantes `LXNAV_*`).
    fn default() -> Self {
        Self {
            freq_zero_hz: LXNAV_FREQ_ZERO_HZ,
            freq_plus_hz: LXNAV_FREQ_PLUS_HZ,
            freq_minus_hz: LXNAV_FREQ_MINUS_HZ,
            full_scale_ms: LXNAV_FULL_SCALE_MS,
        }
    }
}

impl LxnavTuning {
    /// Valeurs finies et dans des bornes raisonnables (fréquences 20 à 8 000 Hz, échelle 1 à 20 m/s).
    fn sanitized(self) -> Self {
        let d = Self::default();
        let f = |v: f64, def: f64| {
            if v.is_finite() {
                v.clamp(20.0, 8_000.0)
            } else {
                def
            }
        };
        Self {
            freq_zero_hz: f(self.freq_zero_hz, d.freq_zero_hz),
            freq_plus_hz: f(self.freq_plus_hz, d.freq_plus_hz),
            freq_minus_hz: f(self.freq_minus_hz, d.freq_minus_hz),
            full_scale_ms: if self.full_scale_ms.is_finite() {
                self.full_scale_ms.clamp(1.0, 20.0)
            } else {
                d.full_scale_ms
            },
        }
    }
}

/// Fréquence (Hz) du mode LXNAV « Linear positive » : `freq_zero_hz` à 0, `freq_plus_hz` à +`full_scale_ms`,
/// `freq_minus_hz` à −`full_scale_ms`, linéaire entre les trois et bornée au-delà.
pub fn lxnav_tone_hz(t: &LxnavTuning, vz: f64) -> f64 {
    let x = (vz / t.full_scale_ms).clamp(-1.0, 1.0);
    if x >= 0.0 {
        t.freq_zero_hz + x * (t.freq_plus_hz - t.freq_zero_hz)
    } else {
        t.freq_zero_hz + x * (t.freq_zero_hz - t.freq_minus_hz)
    }
}

/// Cadence (Hz) des coupures du ton en montée : de [`LXNAV_CHOP_MIN_HZ`] (juste au-dessus de 0) à
/// [`LXNAV_CHOP_MAX_HZ`] (+100 % et au-delà), linéaire. Croît donc avec la fréquence (si `freq_plus_hz` > `freq_zero_hz`).
pub fn lxnav_chop_rate_hz(t: &LxnavTuning, vz: f64) -> f64 {
    let x = (vz / t.full_scale_ms).clamp(0.0, 1.0);
    LXNAV_CHOP_MIN_HZ + x * (LXNAV_CHOP_MAX_HZ - LXNAV_CHOP_MIN_HZ)
}

// ---------------------------------------------------------------------------------------------------------------
// Borgelt B50
// ---------------------------------------------------------------------------------------------------------------

/// Montée (m/s) à partir de laquelle le ton haché sature : 15 kt (manuel B50, **sourcé**).
pub const BORGELT_CLIMB_SATURATION_MS: f64 = 15.0 * KT_MS;
/// Descente (m/s, négative) au-delà de laquelle le ton plein devient des clics : −5 kt (manuel B50, **sourcé**).
pub const BORGELT_CLICK_THRESHOLD_MS: f64 = -5.0 * KT_MS;
/// Fréquence du ton haché à 0 m/s (Hz). **NON VÉRIFIÉ** : le manuel ne donne aucune fréquence.
pub const BORGELT_CLIMB_HZ_MIN: f64 = 600.0;
/// Fréquence du ton haché à saturation (Hz). **NON VÉRIFIÉ**.
pub const BORGELT_CLIMB_HZ_MAX: f64 = 1_200.0;
/// Cadence du hachage juste au-dessus de 0 m/s (Hz). **NON VÉRIFIÉ**.
pub const BORGELT_CHOP_MIN_HZ: f64 = 2.0;
/// Cadence du hachage à saturation (Hz). **NON VÉRIFIÉ**.
pub const BORGELT_CHOP_MAX_HZ: f64 = 8.0;
/// Fréquence du ton plein de descente à 0 m/s (Hz). **NON VÉRIFIÉ**.
pub const BORGELT_SINK_HZ_ZERO: f64 = 450.0;
/// Fréquence du ton plein au seuil des clics (Hz). **NON VÉRIFIÉ**.
pub const BORGELT_SINK_HZ_AT_CLICK: f64 = 200.0;
/// Fréquence des clics (Hz). **NON VÉRIFIÉ**.
pub const BORGELT_CLICK_HZ: f64 = 150.0;
/// Cadence des clics (par seconde). **NON VÉRIFIÉ**.
pub const BORGELT_CLICK_RATE_HZ: f64 = 8.0;
/// Durée d'un clic (s). **NON VÉRIFIÉ**.
pub const BORGELT_CLICK_LEN_S: f64 = 0.015;

/// Fréquence du ton Borgelt (Hz) pour `vz` : haché en montée (de [`BORGELT_CLIMB_HZ_MIN`] à
/// [`BORGELT_CLIMB_HZ_MAX`], saturé à [`BORGELT_CLIMB_SATURATION_MS`]), plein de 0 au seuil des clics
/// (de [`BORGELT_SINK_HZ_ZERO`] à [`BORGELT_SINK_HZ_AT_CLICK`]), puis [`BORGELT_CLICK_HZ`] en dessous.
pub fn borgelt_tone_hz(vz: f64) -> f64 {
    if vz > 0.0 {
        let x = (vz / BORGELT_CLIMB_SATURATION_MS).clamp(0.0, 1.0);
        BORGELT_CLIMB_HZ_MIN + x * (BORGELT_CLIMB_HZ_MAX - BORGELT_CLIMB_HZ_MIN)
    } else if vz >= BORGELT_CLICK_THRESHOLD_MS {
        let x = vz / BORGELT_CLICK_THRESHOLD_MS; // 0 à 1
        BORGELT_SINK_HZ_ZERO + x * (BORGELT_SINK_HZ_AT_CLICK - BORGELT_SINK_HZ_ZERO)
    } else {
        BORGELT_CLICK_HZ
    }
}

/// Cadence (Hz) du hachage en montée, de [`BORGELT_CHOP_MIN_HZ`] à [`BORGELT_CHOP_MAX_HZ`] (saturée à 15 kt).
pub fn borgelt_chop_rate_hz(vz: f64) -> f64 {
    let x = (vz / BORGELT_CLIMB_SATURATION_MS).clamp(0.0, 1.0);
    BORGELT_CHOP_MIN_HZ + x * (BORGELT_CHOP_MAX_HZ - BORGELT_CHOP_MIN_HZ)
}

/// Vrai si la descente est assez forte pour que le son devienne des clics (strictement au-delà de −5 kt).
pub fn borgelt_is_click(vz: f64) -> bool {
    vz < BORGELT_CLICK_THRESHOLD_MS
}

// ---------------------------------------------------------------------------------------------------------------
// Description du variomètre d'un planeur
// ---------------------------------------------------------------------------------------------------------------

/// Bornes de la constante de temps du filtre du vario sonore (s) : 0,1 à 5 s (manuels LXNAV).
pub const VARIO_FILTER_MIN_S: f64 = 0.1;
pub const VARIO_FILTER_MAX_S: f64 = 5.0;
/// Constante de temps par défaut du filtre en mode LXNAV : 1,5 s (manuel 80xx/90xx, **sourcé**).
pub const VARIO_FILTER_DEFAULT_S: f64 = 1.5;
/// Bande morte par défaut de XCSoar (m/s) : silence de −0,30 à +0,10 m/s (code source ; **désactivée** par défaut).
pub const XCSOAR_DEADBAND: (f64, f64) = (-0.30, 0.10);

/// Le variomètre sonore d'un planeur donné : quel son (profil), à quel volume, avec quel filtre, quelle bande morte et
/// quel son de vitesse à adopter. Un planeur à variomètre pneumatique a [`VarioSpec::pneumatic`] (silence).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VarioSpec {
    pub profile: VarioProfile,
    /// Volume de 0 à 1 (1 = amplitude maximale [`MAX_AMPLITUDE`]).
    pub volume: f64,
    /// Constante de temps (s, 0,1 à 5) d'un filtre passe-bas du premier ordre sur la vitesse verticale ; `None` = pas
    /// de filtre. Appliqué avant tout le reste, comme le « Vario sound filter » des LXNAV.
    pub filter_s: Option<f64>,
    /// Bande morte : silence si la vitesse verticale (filtrée) est dans `[min, max]` (m/s). `None` = aucune.
    pub deadband: Option<(f64, f64)>,
    /// Réglages du mode LXNAV (ignorés par les autres profils).
    pub lxnav: LxnavTuning,
    /// Style du son de vitesse à adopter de cet instrument ; `None` = l'instrument n'en a pas (ou non documenté).
    pub stf: Option<StfStyle>,
}

impl Default for VarioSpec {
    fn default() -> Self {
        Self::new(VarioProfile::Generic)
    }
}

impl VarioSpec {
    /// Réglages d'usine du profil. Le filtre n'est actif par défaut qu'en mode LXNAV (1,5 s) ; la bande morte n'est
    /// jamais active par défaut ; le son de vitesse à adopter n'existe que pour XCSoar et Borgelt (le sens des tons
    /// « SC » des LXNAV est MANQUANT dans la recherche).
    pub fn new(profile: VarioProfile) -> Self {
        Self {
            profile,
            volume: 1.0,
            filter_s: (profile == VarioProfile::Lxnav).then_some(VARIO_FILTER_DEFAULT_S),
            deadband: None,
            lxnav: LxnavTuning::default(),
            stf: match profile {
                VarioProfile::XcSoar => Some(StfStyle::XcSoar),
                VarioProfile::Borgelt => Some(StfStyle::Borgelt),
                _ => None,
            },
        }
    }

    /// Instrument pneumatique : aucun son, aucun son de vitesse.
    pub fn pneumatic() -> Self {
        Self::new(VarioProfile::None)
    }

    /// Volume de 0 à 1 (borné ; NaN ignoré).
    pub fn with_volume(mut self, volume: f64) -> Self {
        if !volume.is_nan() {
            self.volume = volume.clamp(0.0, 1.0);
        }
        self
    }

    /// Constante de temps du filtre en secondes, bornée à 0,1–5 s ; `None` retire le filtre.
    pub fn with_filter(mut self, tau_s: Option<f64>) -> Self {
        self.filter_s = tau_s.map(|t| {
            if t.is_nan() {
                VARIO_FILTER_DEFAULT_S
            } else {
                t.clamp(VARIO_FILTER_MIN_S, VARIO_FILTER_MAX_S)
            }
        });
        self
    }

    /// Bande morte `(min, max)` en m/s (remise dans l'ordre si besoin) ; `None` la retire.
    pub fn with_deadband(mut self, band: Option<(f64, f64)>) -> Self {
        self.deadband = band;
        self.sanitized_in_place()
    }

    pub fn with_lxnav(mut self, tuning: LxnavTuning) -> Self {
        self.lxnav = tuning.sanitized();
        self
    }

    pub fn with_stf(mut self, style: Option<StfStyle>) -> Self {
        self.stf = style;
        self
    }

    /// Copie dont tous les champs sont finis et dans leurs bornes (les champs sont publics : on ne leur fait pas
    /// confiance).
    pub fn sanitized(self) -> Self {
        self.sanitized_in_place()
    }

    fn sanitized_in_place(mut self) -> Self {
        self = self.with_volume(self.volume);
        if !self.volume.is_finite() {
            self.volume = 1.0;
        }
        self.filter_s = self.filter_s.map(|t| {
            if t.is_nan() {
                VARIO_FILTER_DEFAULT_S
            } else {
                t.clamp(VARIO_FILTER_MIN_S, VARIO_FILTER_MAX_S)
            }
        });
        self.deadband = match self.deadband {
            Some((a, b)) if a.is_finite() && b.is_finite() => Some((a.min(b), a.max(b))),
            _ => None,
        };
        self.lxnav = self.lxnav.sanitized();
        self
    }
}

/// Vitesse verticale (m/s) rendue finie et bornée à ±1 000 (NaN → 0).
fn sanitize_vz(v: f64) -> f64 {
    if v.is_nan() { 0.0 } else { v.clamp(-1e3, 1e3) }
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
    spec: VarioSpec,
    phase: f64,
    /// Position dans le bip courant, en fraction de période (0..1).
    beep_clock: f64,
    /// Enveloppe lissée (0..1) : évite les claquements aux débuts et fins de bip.
    gain: f64,
    /// Vitesse verticale filtrée (m/s) ; valide quand `filter_ready`.
    vz_filtered: f64,
    filter_ready: bool,
}

impl VarioVoice {
    pub fn new() -> Self {
        Self::default()
    }

    /// Voix aux réglages d'usine du profil (voir [`VarioSpec::new`]).
    pub fn with_profile(profile: VarioProfile) -> Self {
        Self::with_spec(VarioSpec::new(profile))
    }

    /// Voix du variomètre décrit par `spec` (les valeurs hors bornes sont ramenées dans les bornes).
    pub fn with_spec(spec: VarioSpec) -> Self {
        Self {
            spec: spec.sanitized(),
            ..Self::default()
        }
    }

    /// Réglages en vigueur.
    pub fn spec(&self) -> &VarioSpec {
        &self.spec
    }

    /// Dernière vitesse verticale filtrée (m/s) : celle qui pilote le son.
    pub fn filtered_vz(&self) -> f64 {
        self.vz_filtered
    }

    /// Filtre passe-bas du premier ordre ; le premier échantillon initialise l'état (pas de rampe depuis zéro).
    fn filter(&mut self, vz: f64, dt: f64) -> f64 {
        match self.spec.filter_s {
            Some(tau) if self.filter_ready => {
                self.vz_filtered += (1.0 - (-dt / tau).exp()) * (vz - self.vz_filtered);
            }
            _ => self.vz_filtered = vz,
        }
        self.filter_ready = true;
        self.vz_filtered
    }

    /// Échantillon suivant (−1..1) pour la vitesse verticale `vz` (m/s, positive en montée) à `sample_rate` Hz.
    /// Une entrée non finie donne un son fini (NaN compté pour 0, infini borné) ; une cadence invalide donne le silence.
    pub fn sample(&mut self, vz: f64, sample_rate: f64) -> f32 {
        if !(sample_rate.is_finite() && sample_rate > 0.0) {
            return 0.0;
        }
        let dt = 1.0 / sample_rate;
        let vz = self.filter(sanitize_vz(vz), dt);
        let in_deadband = self
            .spec
            .deadband
            .is_some_and(|(lo, hi)| (lo..=hi).contains(&vz));
        let (freq, target) = if in_deadband {
            self.beep_clock = 0.0;
            (500.0, 0.0)
        } else {
            self.tone(vz, dt)
        };
        // Enveloppe : ≈ 8 ms de montée et de descente.
        let k = (dt / 0.008).min(1.0);
        self.gain += (target - self.gain) * k;
        self.phase = (self.phase + TAU * freq * dt).rem_euclid(TAU);
        (MAX_AMPLITUDE * self.spec.volume * self.gain * self.phase.sin()).clamp(-1.0, 1.0) as f32
    }

    /// (fréquence, cible d'enveloppe) du profil pour la vitesse verticale (déjà filtrée) `vz`.
    fn tone(&mut self, vz: f64, dt: f64) -> (f64, f64) {
        match self.spec.profile {
            VarioProfile::None => (500.0, 0.0),
            VarioProfile::Lxnav => {
                let t = self.spec.lxnav;
                let freq = lxnav_tone_hz(&t, vz);
                if vz > 0.0 {
                    // Ton interrompu : audible sauf pendant une coupure brève à la fin de chaque période.
                    let rate = lxnav_chop_rate_hz(&t, vz);
                    self.beep_clock = (self.beep_clock + dt * rate).fract();
                    let gap = (LXNAV_GAP_S * rate).min(0.5);
                    (
                        freq,
                        if self.beep_clock < 1.0 - gap {
                            1.0
                        } else {
                            0.0
                        },
                    )
                } else {
                    // À zéro et en descente : ton continu.
                    self.beep_clock = 0.0;
                    (freq, 1.0)
                }
            }
            VarioProfile::Borgelt => {
                let freq = borgelt_tone_hz(vz);
                if vz > 0.0 {
                    // Ton haché : moitié du temps audible.
                    self.beep_clock = (self.beep_clock + dt * borgelt_chop_rate_hz(vz)).fract();
                    (freq, if self.beep_clock < 0.5 { 1.0 } else { 0.0 })
                } else if borgelt_is_click(vz) {
                    // Clics : brèves salves à cadence fixe.
                    self.beep_clock = (self.beep_clock + dt * BORGELT_CLICK_RATE_HZ).fract();
                    let on = BORGELT_CLICK_LEN_S * BORGELT_CLICK_RATE_HZ;
                    (freq, if self.beep_clock < on { 1.0 } else { 0.0 })
                } else {
                    self.beep_clock = 0.0;
                    (freq, 1.0)
                }
            }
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
        }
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

// ---------------------------------------------------------------------------------------------------------------
// Son de vitesse à adopter (speed-to-fly)
// ---------------------------------------------------------------------------------------------------------------

/// Demi-largeur (m/s) de la bande calme du son de vitesse à adopter : silence si |cible − vitesse| ≤ 2 m/s
/// (XCSoar, `VarioAudioValue.cpp`, **sourcé**).
pub const STF_QUIET_BAND_MS: f64 = 2.0;
/// Borne (±) du pseudo-variomètre du son de vitesse à adopter (XCSoar, **sourcé**).
pub const STF_PSEUDO_VZ_MAX: f64 = 5.0;

/// Consigne sonore de vitesse à adopter.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum StfCue {
    /// Vitesse dans la bande calme (ou donnée inutilisable) : aucun son.
    #[default]
    Silence,
    /// Il faut **accélérer** (vitesse cible > vitesse actuelle). `error_ms` = cible − actuelle (> 0) ; `pseudo_vz` est
    /// négatif : en style XCSoar, c'est un ton grave **continu**.
    Faster { error_ms: f64, pseudo_vz: f64 },
    /// Il faut **ralentir** (vitesse cible < vitesse actuelle). `error_ms` < 0 ; `pseudo_vz` est positif : en style
    /// XCSoar, c'est un ton **pulsé**.
    Slower { error_ms: f64, pseudo_vz: f64 },
}

impl StfCue {
    /// Pseudo-variomètre (m/s) de XCSoar : −signe(e) · √|e|, borné à ±5 ; 0 en silence.
    pub fn pseudo_vz(self) -> f64 {
        match self {
            Self::Silence => 0.0,
            Self::Faster { pseudo_vz, .. } | Self::Slower { pseudo_vz, .. } => pseudo_vz,
        }
    }

    /// Écart cible − actuelle (m/s) ; 0 en silence.
    pub fn error_ms(self) -> f64 {
        match self {
            Self::Silence => 0.0,
            Self::Faster { error_ms, .. } | Self::Slower { error_ms, .. } => error_ms,
        }
    }
}

/// Consigne de vitesse à adopter avec la bande calme de XCSoar (±[`STF_QUIET_BAND_MS`]).
pub fn stf_cue(speed_to_fly_ms: f64, airspeed_ms: f64) -> StfCue {
    stf_cue_with_band(speed_to_fly_ms, airspeed_ms, STF_QUIET_BAND_MS)
}

/// Consigne de vitesse à adopter avec une demi-bande calme `band_ms` réglable (m/s ; NaN ou négatif → bande par défaut).
///
/// e = cible − actuelle. Silence si |e| ≤ bande, sinon le signal est −signe(e) · √|e| borné à ±5 (XCSoar). Une
/// vitesse non finie (NaN, infini) donne le silence : il n'y a rien de sensé à dire.
pub fn stf_cue_with_band(speed_to_fly_ms: f64, airspeed_ms: f64, band_ms: f64) -> StfCue {
    if !(speed_to_fly_ms.is_finite() && airspeed_ms.is_finite()) {
        return StfCue::Silence;
    }
    let band = if band_ms.is_finite() && band_ms >= 0.0 {
        band_ms
    } else {
        STF_QUIET_BAND_MS
    };
    let e = speed_to_fly_ms - airspeed_ms;
    if !e.is_finite() || e.abs() <= band {
        return StfCue::Silence;
    }
    let pseudo_vz = (-e.signum() * e.abs().sqrt()).clamp(-STF_PSEUDO_VZ_MAX, STF_PSEUDO_VZ_MAX);
    if e > 0.0 {
        StfCue::Faster {
            error_ms: e,
            pseudo_vz,
        }
    } else {
        StfCue::Slower {
            error_ms: e,
            pseudo_vz,
        }
    }
}

/// Style sonore du son de vitesse à adopter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StfStyle {
    /// XCSoar : le pseudo-variomètre est joué avec le son du variomètre XCSoar (grave continu = accélérer, pulsé =
    /// ralentir).
    XcSoar,
    /// Borgelt B50 : alternance de deux tons, rapide = « fly faster », lente = « fly slower » (manuel B50, sourcé ;
    /// hauteurs et cadences NON VÉRIFIÉES).
    Borgelt,
}

/// Ton haut de l'alternance Borgelt (Hz). **NON VÉRIFIÉ**.
pub const BORGELT_STF_HIGH_HZ: f64 = 900.0;
/// Ton bas de l'alternance Borgelt (Hz). **NON VÉRIFIÉ**.
pub const BORGELT_STF_LOW_HZ: f64 = 600.0;
/// Cadence de l'alternance « fly faster » (cycles haut-bas par seconde). **NON VÉRIFIÉ** : « rapide » sans chiffre.
pub const BORGELT_STF_FAST_HZ: f64 = 4.0;
/// Cadence de l'alternance « fly slower » (cycles par seconde). **NON VÉRIFIÉ** : « lente » sans chiffre.
pub const BORGELT_STF_SLOW_HZ: f64 = 1.0;

/// Cadence d'alternance Borgelt (cycles par seconde) : rapide pour accélérer, lente pour ralentir, 0 en silence.
pub fn borgelt_stf_alternation_hz(cue: StfCue) -> f64 {
    match cue {
        StfCue::Silence => 0.0,
        StfCue::Faster { .. } => BORGELT_STF_FAST_HZ,
        StfCue::Slower { .. } => BORGELT_STF_SLOW_HZ,
    }
}

/// Générateur d'échantillons du son de vitesse à adopter.
#[derive(Clone, Debug)]
pub struct StfVoice {
    style: StfStyle,
    volume: f64,
    /// Voix XCSoar pour le style XCSoar.
    vario: VarioVoice,
    phase: f64,
    alt_clock: f64,
    gain: f64,
}

impl StfVoice {
    pub fn new(style: StfStyle) -> Self {
        Self {
            style,
            volume: 1.0,
            vario: VarioVoice::with_profile(VarioProfile::XcSoar),
            phase: 0.0,
            alt_clock: 0.0,
            gain: 0.0,
        }
    }

    /// Voix du son de vitesse à adopter de l'instrument `spec` ; `None` si l'instrument n'en a pas (pneumatique,
    /// profil sans style STF documenté). Reprend le volume de l'instrument.
    pub fn from_spec(spec: &VarioSpec) -> Option<Self> {
        let spec = spec.sanitized();
        spec.stf
            .filter(|_| spec.profile != VarioProfile::None)
            .map(|style| Self::new(style).with_volume(spec.volume))
    }

    /// Volume de 0 à 1 (borné ; NaN ignoré).
    pub fn with_volume(mut self, volume: f64) -> Self {
        if !volume.is_nan() {
            self.volume = volume.clamp(0.0, 1.0);
        }
        self
    }

    pub fn style(&self) -> StfStyle {
        self.style
    }

    /// Échantillon suivant (−1..1) pour la vitesse cible et la vitesse air actuelle (m/s).
    pub fn sample(&mut self, speed_to_fly_ms: f64, airspeed_ms: f64, sample_rate: f64) -> f32 {
        self.sample_cue(stf_cue(speed_to_fly_ms, airspeed_ms), sample_rate)
    }

    /// Échantillon suivant (−1..1) pour la consigne `cue`.
    pub fn sample_cue(&mut self, cue: StfCue, sample_rate: f64) -> f32 {
        if !(sample_rate.is_finite() && sample_rate > 0.0) {
            return 0.0;
        }
        let out = match self.style {
            StfStyle::XcSoar => self.vario.sample(cue.pseudo_vz(), sample_rate),
            StfStyle::Borgelt => self.borgelt_sample(cue, sample_rate),
        };
        (out as f64 * self.volume).clamp(-1.0, 1.0) as f32
    }

    fn borgelt_sample(&mut self, cue: StfCue, sample_rate: f64) -> f32 {
        let dt = 1.0 / sample_rate;
        let rate = borgelt_stf_alternation_hz(cue);
        self.alt_clock = (self.alt_clock + dt * rate).fract();
        let freq = if self.alt_clock < 0.5 {
            BORGELT_STF_HIGH_HZ
        } else {
            BORGELT_STF_LOW_HZ
        };
        let target = if cue == StfCue::Silence { 0.0 } else { 1.0 };
        let k = (dt / 0.008).min(1.0);
        self.gain += (target - self.gain) * k;
        self.phase = (self.phase + TAU * freq * dt).rem_euclid(TAU);
        (MAX_AMPLITUDE * self.gain * self.phase.sin()).clamp(-1.0, 1.0) as f32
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

    // ----- Nouveaux profils, spécification par planeur et son de vitesse à adopter -----

    fn render_spec(spec: VarioSpec, vz: f64, seconds: f64) -> Vec<f32> {
        let mut v = VarioVoice::with_spec(spec);
        (0..(seconds * SR) as usize)
            .map(|_| v.sample(vz, SR))
            .collect()
    }

    /// Plus grand saut entre deux échantillons consécutifs.
    fn max_step(x: &[f32]) -> f32 {
        x.windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max)
    }

    /// Fenêtres de 10 ms silencieuses (hors les deux premières, démarrage de l'enveloppe).
    fn quiet_windows(x: &[f32]) -> usize {
        let win = (SR * 0.010) as usize;
        x.chunks(win).skip(2).filter(|c| rms(c) < 0.05).count()
    }

    const TOUS_PROFILS: [VarioProfile; 5] = [
        VarioProfile::Generic,
        VarioProfile::XcSoar,
        VarioProfile::Lxnav,
        VarioProfile::Borgelt,
        VarioProfile::None,
    ];

    #[test]
    fn xcsoar_frequences_et_periodes_figees() {
        // Vecteurs de la recherche (VarioSynthesiser.cpp) : ne doivent jamais bouger.
        let freqs = [
            (-5.0, 200.0),
            (-2.5, 350.0),
            (0.0, 500.0),
            (1.0, 700.0),
            (2.5, 1_000.0),
            (5.0, 1_500.0),
        ];
        for (vz, hz) in freqs {
            assert!((xcsoar_tone_hz(vz) - hz).abs() < 1e-9, "{vz} m/s");
        }
        let periodes = [(0.0, 0.600), (1.0, 0.510), (2.5, 0.375), (5.0, 0.150)];
        for (vz, t) in periodes {
            assert!((xcsoar_period_s(vz) - t).abs() < 1e-9, "{vz} m/s");
        }
        // Hors de ±5 m/s : borné ; en descente la période reste 600 ms.
        assert_eq!(xcsoar_tone_hz(-50.0), 200.0);
        assert!((xcsoar_period_s(50.0) - 0.150).abs() < 1e-12);
        assert!((xcsoar_period_s(-3.0) - 0.600).abs() < 1e-12);
    }

    #[test]
    fn xcsoar_frequence_monotone_en_fonction_de_vz() {
        let mut prev = f64::MIN;
        let mut prev_t = f64::MAX;
        for i in -80..=80 {
            let vz = i as f64 * 0.1;
            let f = xcsoar_tone_hz(vz);
            assert!(f >= prev, "{vz}");
            prev = f;
            if vz >= 0.0 {
                let t = xcsoar_period_s(vz);
                assert!(t <= prev_t, "{vz}");
                prev_t = t;
            }
        }
        assert!(xcsoar_tone_hz(-4.0) < xcsoar_tone_hz(-1.0));
        assert!(xcsoar_tone_hz(1.0) < xcsoar_tone_hz(4.0));
    }

    #[test]
    fn lxnav_frequence_lineaire_et_bornee() {
        let t = LxnavTuning::default();
        let f = |vz| lxnav_tone_hz(&t, vz);
        assert!((f(0.0) - t.freq_zero_hz).abs() < 1e-9);
        assert!((f(t.full_scale_ms) - t.freq_plus_hz).abs() < 1e-9);
        assert!((f(-t.full_scale_ms) - t.freq_minus_hz).abs() < 1e-9);
        // Linéaire : le milieu est la moyenne des extrémités.
        let h = t.full_scale_ms / 2.0;
        assert!((f(h) - (t.freq_zero_hz + t.freq_plus_hz) / 2.0).abs() < 1e-9);
        assert!((f(-h) - (t.freq_zero_hz + t.freq_minus_hz) / 2.0).abs() < 1e-9);
        // Borné au-delà des ±100 %, strictement croissant dedans.
        assert_eq!(f(99.0), t.freq_plus_hz);
        assert_eq!(f(-99.0), t.freq_minus_hz);
        assert!(f(-3.0) < f(-1.0) && f(-1.0) < f(0.0) && f(0.0) < f(1.0) && f(1.0) < f(3.0));
        // Les trois fréquences sont réglables.
        let custom = LxnavTuning {
            freq_zero_hz: 400.0,
            freq_plus_hz: 1_000.0,
            freq_minus_hz: 100.0,
            full_scale_ms: 10.0,
        };
        assert!((lxnav_tone_hz(&custom, 5.0) - 700.0).abs() < 1e-9);
        assert!((lxnav_tone_hz(&custom, -5.0) - 250.0).abs() < 1e-9);
    }

    #[test]
    fn lxnav_montee_interrompue_descente_et_zero_continus() {
        let spec = VarioSpec::new(VarioProfile::Lxnav).with_filter(None);
        // Montée : des coupures (fenêtres silencieuses) ; zéro et descente : aucune.
        let montee = render_spec(spec, 3.0, 3.0);
        assert!(quiet_windows(&montee) > 0, "pas de coupure en montée");
        for vz in [0.0, -0.5, -3.0, -8.0] {
            let x = render_spec(spec, vz, 1.0);
            assert_eq!(quiet_windows(&x), 0, "trou à {vz} m/s");
            assert!(rms(&x[(SR * 0.05) as usize..]) > 0.2);
        }
    }

    #[test]
    fn lxnav_la_cadence_des_coupures_croit_avec_la_frequence() {
        let t = LxnavTuning::default();
        let mut prev = 0.0;
        for i in 1..=60 {
            let vz = i as f64 * 0.1;
            let r = lxnav_chop_rate_hz(&t, vz);
            assert!(r >= prev, "{vz}");
            prev = r;
        }
        assert!(lxnav_chop_rate_hz(&t, 4.0) > lxnav_chop_rate_hz(&t, 1.0));
        // Mesuré : plus de coupures en 4 s à +4 m/s qu'à +1 m/s.
        let spec = VarioSpec::new(VarioProfile::Lxnav).with_filter(None);
        let gaps = |vz: f64| {
            let x = render_spec(spec, vz, 4.0);
            let win = (SR * 0.005) as usize;
            let on: Vec<bool> = x.chunks(win).map(|c| rms(c) > 0.05).collect();
            on.windows(2).filter(|w| w[0] && !w[1]).count()
        };
        let (lent, vite) = (gaps(1.0), gaps(4.0));
        assert!(vite > 2 * lent, "{lent} {vite}");
        // Coupures de quelques ms : le ton reste audible l'essentiel du temps.
        let x = render_spec(spec, 4.0, 2.0);
        assert!(rms(&x) > 0.2, "{}", rms(&x));
    }

    #[test]
    fn lxnav_filtre_defaut_1_5_s_et_bornes() {
        assert_eq!(VarioSpec::new(VarioProfile::Lxnav).filter_s, Some(1.5));
        assert_eq!(VarioSpec::new(VarioProfile::XcSoar).filter_s, None);
        let s = VarioSpec::new(VarioProfile::Lxnav);
        assert_eq!(s.with_filter(Some(0.001)).filter_s, Some(0.1));
        assert_eq!(s.with_filter(Some(60.0)).filter_s, Some(5.0));
        assert_eq!(s.with_filter(Some(f64::NAN)).filter_s, Some(1.5));
        assert_eq!(s.with_filter(None).filter_s, None);
        // Réponse indicielle : après τ, 63 % de l'écart ; le premier échantillon initialise (pas de rampe).
        let mut v = VarioVoice::with_spec(s);
        v.sample(0.0, SR);
        for _ in 0..(1.5 * SR) as usize {
            v.sample(4.0, SR);
        }
        let attendu = 4.0 * (1.0 - (-1.0f64).exp());
        assert!(
            (v.filtered_vz() - attendu).abs() < 0.05,
            "{}",
            v.filtered_vz()
        );
        let mut w = VarioVoice::with_spec(s);
        w.sample(3.0, SR);
        assert!((w.filtered_vz() - 3.0).abs() < 1e-12);
    }

    #[test]
    fn borgelt_seuils_en_noeuds_et_saturation() {
        assert!((BORGELT_CLIMB_SATURATION_MS - 7.717).abs() < 0.001);
        assert!((BORGELT_CLICK_THRESHOLD_MS + 2.572).abs() < 0.001);
        // Au-delà de 15 kt, plus rien ne change en montée.
        assert_eq!(borgelt_tone_hz(8.0), borgelt_tone_hz(20.0));
        assert_eq!(borgelt_chop_rate_hz(8.0), borgelt_chop_rate_hz(20.0));
        assert!(borgelt_tone_hz(2.0) < borgelt_tone_hz(6.0));
        assert!(borgelt_chop_rate_hz(2.0) < borgelt_chop_rate_hz(6.0));
        // Descente : ton plein qui baisse jusqu'au seuil, clics ensuite.
        assert!(!borgelt_is_click(-2.5) && borgelt_is_click(-2.6));
        assert!(borgelt_tone_hz(-2.0) < borgelt_tone_hz(-0.5));
    }

    #[test]
    fn borgelt_montee_hachee_descente_pleine_puis_clics() {
        let spec = VarioSpec::new(VarioProfile::Borgelt);
        // Montée : haché (coupures franches).
        assert!(quiet_windows(&render_spec(spec, 3.0, 2.0)) > 20);
        // Descente modérée : ton plein sans trou.
        let plein = render_spec(spec, -1.5, 1.0);
        assert_eq!(quiet_windows(&plein), 0);
        // Au-delà de −5 kt : clics, donc surtout du silence entre de brèves salves.
        let clics = render_spec(spec, -4.0, 2.0);
        let win = (SR * 0.010) as usize;
        let total = clics.chunks(win).count() - 2;
        let q = quiet_windows(&clics);
        assert!(q * 10 > total * 6, "clics trop longs : {q}/{total}");
        assert!(q < total, "aucun clic");
        // Environ 8 clics par seconde.
        let n = count_beeps(&clics[(SR * 0.1) as usize..]);
        assert!((12..=19).contains(&n), "{n} clics en 1,9 s");
    }

    #[test]
    fn parse_et_noms_des_nouveaux_profils() {
        assert_eq!(VarioProfile::parse("lxnav"), Some(VarioProfile::Lxnav));
        assert_eq!(VarioProfile::parse("LXNAV"), Some(VarioProfile::Lxnav));
        assert_eq!(VarioProfile::parse("Borgelt"), Some(VarioProfile::Borgelt));
        for p in TOUS_PROFILS {
            assert!(!p.name().is_empty());
        }
        assert_ne!(VarioProfile::Lxnav.name(), VarioProfile::Borgelt.name());
        // Les anciens noms restent valides.
        assert_eq!(VarioProfile::parse("aucun"), Some(VarioProfile::None));
        assert_eq!(
            VarioProfile::parse("générique"),
            Some(VarioProfile::Generic)
        );
    }

    #[test]
    fn un_planeur_pneumatique_et_le_profil_none_sont_muets() {
        let muets = [
            VarioSpec::pneumatic(),
            VarioSpec::new(VarioProfile::None)
                .with_volume(1.0)
                .with_filter(Some(1.0)),
            VarioSpec::new(VarioProfile::None).with_deadband(Some((-9.0, 9.0))),
        ];
        for spec in muets {
            for vz in [-8.0, -1.0, 0.0, 1.0, 5.0, f64::NAN, f64::INFINITY] {
                let x = render_spec(spec, vz, 0.3);
                assert!(x.iter().all(|s| *s == 0.0), "vz {vz}");
            }
            assert!(
                StfVoice::from_spec(&spec).is_none(),
                "pas de son de vitesse"
            );
        }
    }

    #[test]
    fn la_continuite_est_sans_claquement_a_toutes_les_transitions() {
        // Pente maximale d'une sinusoïde de 1 500 Hz à 0,5 d'amplitude : 0,5 × 2π × 1 500 / 44 100 = 0,107.
        let seuil = 0.125;
        // Balayage de vz de −4 à +6 m/s en 10 s : traverse silence, bip, ton continu, clics, saturation.
        for profile in TOUS_PROFILS {
            let mut v = VarioVoice::with_profile(profile);
            let n = (10.0 * SR) as usize;
            let x: Vec<f32> = (0..n)
                .map(|i| v.sample(-4.0 + 10.0 * i as f64 / n as f64, SR))
                .collect();
            assert!(max_step(&x) < seuil, "{profile:?} : saut {}", max_step(&x));
        }
        // Bascule brutale de vz : même exigence.
        for profile in TOUS_PROFILS {
            let mut v = VarioVoice::with_profile(profile);
            let x: Vec<f32> = (0..(4.0 * SR) as usize)
                .map(|i| v.sample(if (i / 8_000) % 2 == 0 { 4.0 } else { -3.0 }, SR))
                .collect();
            assert!(
                max_step(&x) < seuil,
                "{profile:?} bascule : {}",
                max_step(&x)
            );
        }
    }

    #[test]
    fn jamais_de_nan_ni_d_infini_quelle_que_soit_l_entree() {
        let folles = [
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            1e300,
            -1e300,
            f64::MAX,
            f64::MIN,
        ];
        for profile in TOUS_PROFILS {
            let spec = VarioSpec::new(profile).with_deadband(Some((-0.3, 0.1)));
            let mut v = VarioVoice::with_spec(spec);
            for vz in folles {
                for _ in 0..2_000 {
                    let s = v.sample(vz, SR);
                    assert!(s.is_finite() && s.abs() <= 1.0, "{profile:?} {vz}");
                }
            }
            // Cadences d'échantillonnage absurdes : silence, pas de panique.
            for sr in [0.0, -1.0, f64::NAN, f64::INFINITY] {
                assert_eq!(v.sample(1.0, sr), 0.0);
            }
        }
        // Réglages absurdes (champs publics) : ramenés dans les bornes.
        let spec = VarioSpec {
            profile: VarioProfile::Lxnav,
            volume: f64::NAN,
            filter_s: Some(f64::NAN),
            deadband: Some((f64::NAN, 1.0)),
            lxnav: LxnavTuning {
                freq_zero_hz: f64::NAN,
                freq_plus_hz: f64::INFINITY,
                freq_minus_hz: -5.0,
                full_scale_ms: 0.0,
            },
            stf: None,
        };
        let mut v = VarioVoice::with_spec(spec);
        for i in 0..5_000 {
            let s = v.sample((i % 7) as f64 - 3.0, SR);
            assert!(s.is_finite() && s.abs() <= 1.0);
        }
        let s = v.spec();
        assert!(s.volume == 1.0 && s.deadband.is_none() && s.filter_s == Some(1.5));
    }

    #[test]
    fn l_energie_de_sortie_est_bornee_et_le_volume_proportionnel() {
        for profile in TOUS_PROFILS {
            for vz in [-8.0, -3.0, -1.0, 0.5, 2.0, 5.0, 12.0] {
                let x = render_spec(VarioSpec::new(profile), vz, 0.7);
                assert!(x.iter().all(|s| s.abs() <= MAX_AMPLITUDE as f32 + 1e-6));
            }
        }
        let pic = |v: f64| {
            render_spec(
                VarioSpec::new(VarioProfile::XcSoar).with_volume(v),
                -3.0,
                0.5,
            )
            .iter()
            .fold(0.0f32, |m, s| m.max(s.abs()))
        };
        assert!((pic(0.5) - 0.5 * pic(1.0)).abs() < 0.01);
        assert_eq!(pic(0.0), 0.0);
        assert!((pic(7.0) - pic(1.0)).abs() < 1e-9, "volume borné à 1");
    }

    #[test]
    fn la_bande_morte_fait_taire_le_vario() {
        let spec = VarioSpec::new(VarioProfile::XcSoar).with_deadband(Some(XCSOAR_DEADBAND));
        // −0,2 est dans −0,3…+0,1 : silence ; −1 est audible.
        assert!(rms(&render_spec(spec, -0.2, 0.5)) < 1e-6);
        assert!(rms(&render_spec(spec, 0.05, 1.0)) < 1e-6);
        assert!(rms(&render_spec(spec, -1.0, 0.5)) > 0.1);
        assert!(rms(&render_spec(spec, 0.5, 1.0)) > 0.1);
        // Bornes données à l'envers : remises dans l'ordre.
        let s = VarioSpec::new(VarioProfile::Lxnav).with_deadband(Some((1.0, -1.0)));
        assert_eq!(s.deadband, Some((-1.0, 1.0)));
        // Sans bande morte, XCSoar sonne à −0,2 m/s (comportement par défaut inchangé).
        assert!(rms(&render_profile(VarioProfile::XcSoar, -0.2, 0.5)) > 0.1);
    }

    #[test]
    fn with_profile_est_identique_a_with_spec_par_defaut() {
        for profile in [
            VarioProfile::Generic,
            VarioProfile::XcSoar,
            VarioProfile::Borgelt,
        ] {
            for vz in [-5.0, -0.1, 0.0, 0.4, 3.0] {
                assert_eq!(
                    render_profile(profile, vz, 0.4),
                    render_spec(VarioSpec::new(profile), vz, 0.4)
                );
            }
        }
        assert_eq!(VarioSpec::default(), VarioSpec::new(VarioProfile::Generic));
    }

    #[test]
    fn stf_formule_xcsoar_et_bande_calme() {
        // Dans ±2 m/s (bornes comprises) : silence.
        for (cible, actuelle) in [
            (30.0, 30.0),
            (30.0, 28.0),
            (28.0, 30.0),
            (30.0, 31.5),
            (25.0, 26.99),
        ] {
            assert_eq!(
                stf_cue(cible, actuelle),
                StfCue::Silence,
                "{cible} {actuelle}"
            );
        }
        // Au-delà : −signe(e)·√|e|.
        match stf_cue(34.0, 30.0) {
            StfCue::Faster {
                error_ms,
                pseudo_vz,
            } => {
                assert!((error_ms - 4.0).abs() < 1e-12 && (pseudo_vz + 2.0).abs() < 1e-12);
            }
            c => panic!("{c:?}"),
        }
        match stf_cue(21.0, 30.0) {
            StfCue::Slower {
                error_ms,
                pseudo_vz,
            } => {
                assert!((error_ms + 9.0).abs() < 1e-12 && (pseudo_vz - 3.0).abs() < 1e-12);
            }
            c => panic!("{c:?}"),
        }
        // Juste au-delà de la bande : sort du silence.
        assert_ne!(stf_cue(32.001, 30.0), StfCue::Silence);
        // Borné à ±5 (e ≥ 25 m/s).
        assert_eq!(stf_cue(130.0, 30.0).pseudo_vz(), -5.0);
        assert_eq!(stf_cue(0.0, 90.0).pseudo_vz(), 5.0);
        // Bande réglable.
        assert_eq!(stf_cue_with_band(34.0, 30.0, 5.0), StfCue::Silence);
        assert_ne!(stf_cue_with_band(34.0, 30.0, 1.0), StfCue::Silence);
    }

    #[test]
    fn stf_le_sens_des_signes_est_correct() {
        // Cible plus rapide que la vitesse actuelle : il faut accélérer.
        let c = stf_cue(35.0, 28.0);
        assert!(matches!(c, StfCue::Faster { .. }));
        assert!(c.pseudo_vz() < 0.0 && c.error_ms() > 0.0);
        // Cible plus lente : il faut ralentir.
        let c = stf_cue(25.0, 33.0);
        assert!(matches!(c, StfCue::Slower { .. }));
        assert!(c.pseudo_vz() > 0.0 && c.error_ms() < 0.0);
        assert_eq!(StfCue::Silence.pseudo_vz(), 0.0);
    }

    #[test]
    fn stf_entrees_non_finies_donnent_silence_et_signal_fini() {
        let folles = [
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::MAX,
            f64::MIN,
            1e300,
        ];
        for a in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(stf_cue(a, 30.0), StfCue::Silence, "{a}");
            assert_eq!(stf_cue(30.0, a), StfCue::Silence, "{a}");
            assert_eq!(stf_cue(a, a), StfCue::Silence);
        }
        // Valeurs finies mais extrêmes : pseudo-vario toujours borné.
        let c = stf_cue(f64::MAX, -f64::MAX);
        assert!(c.pseudo_vz().abs() <= 5.0 && c.pseudo_vz().is_finite());
        for style in [StfStyle::XcSoar, StfStyle::Borgelt] {
            let mut v = StfVoice::new(style);
            for a in folles {
                for b in [30.0, a, 0.0] {
                    for _ in 0..500 {
                        let s = v.sample(a, b, SR);
                        assert!(s.is_finite() && s.abs() <= 1.0, "{style:?}");
                        let s = v.sample(b, a, SR);
                        assert!(s.is_finite() && s.abs() <= 1.0, "{style:?}");
                    }
                }
            }
            assert_eq!(v.sample(40.0, 30.0, 0.0), 0.0);
            assert_eq!(v.sample(40.0, 30.0, f64::NAN), 0.0);
        }
    }

    fn render_stf(style: StfStyle, stf: f64, v: f64, seconds: f64) -> Vec<f32> {
        let mut voice = StfVoice::new(style);
        (0..(seconds * SR) as usize)
            .map(|_| voice.sample(stf, v, SR))
            .collect()
    }

    #[test]
    fn stf_dans_la_bande_calme_est_silencieux_dans_les_deux_styles() {
        for style in [StfStyle::XcSoar, StfStyle::Borgelt] {
            for (c, a) in [(30.0, 30.0), (31.9, 30.0), (28.1, 30.0)] {
                let x = render_stf(style, c, a, 0.5);
                assert!(x.iter().all(|s| s.abs() < 1e-9), "{style:?} {c} {a}");
            }
            assert!(
                rms(&render_stf(style, 40.0, 30.0, 0.5)) > 0.1,
                "{style:?} sonore"
            );
        }
    }

    #[test]
    fn stf_xcsoar_grave_continu_pour_accelerer_pulse_pour_ralentir() {
        // Accélérer : continu et plus grave que 500 Hz (pseudo-vario négatif).
        let accel = render_stf(StfStyle::XcSoar, 36.0, 30.0, 1.5);
        assert_eq!(quiet_windows(&accel), 0, "le ton « accélérer » a des trous");
        let f = zero_cross_hz(&accel);
        assert!(f < 500.0 && f > 200.0, "{f} Hz");
        // Plus l'écart est grand, plus c'est grave (e = 36 → √36 = 6 borné à 5 : 200 Hz ; e = 9 → 3 : 320 Hz).
        let petit = zero_cross_hz(&render_stf(StfStyle::XcSoar, 39.0, 30.0, 1.5));
        let grand = zero_cross_hz(&render_stf(StfStyle::XcSoar, 66.0, 30.0, 1.5));
        assert!(grand < petit, "{grand} {petit}");
        assert!((petit - 320.0).abs() < 15.0, "{petit}");
        // Ralentir : pulsé (bips), plus aigu que 500 Hz.
        let ralentir = render_stf(StfStyle::XcSoar, 24.0, 30.0, 3.0);
        assert!(quiet_windows(&ralentir) > 10, "pas de pulsation");
        assert!(count_beeps(&ralentir) >= 4);
        assert!(zero_cross_hz(&ralentir) > 500.0);
    }

    #[test]
    fn stf_borgelt_alternance_rapide_pour_accelerer_lente_pour_ralentir() {
        assert_eq!(borgelt_stf_alternation_hz(StfCue::Silence), 0.0);
        let faster = stf_cue(40.0, 30.0);
        let slower = stf_cue(20.0, 30.0);
        assert!(borgelt_stf_alternation_hz(faster) > borgelt_stf_alternation_hz(slower));
        // Mesure : changements de hauteur (fenêtres de 25 ms, passages à zéro) sur 2 s.
        let changements = |x: &[f32]| {
            let win = (SR * 0.025) as usize;
            let seuil = (BORGELT_STF_HIGH_HZ + BORGELT_STF_LOW_HZ) / 2.0 * 0.025;
            let classes: Vec<bool> = x
                .chunks_exact(win)
                .map(|c| c.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count() as f64 > seuil)
                .collect();
            classes.windows(2).filter(|w| w[0] != w[1]).count()
        };
        let rapide = changements(&render_stf(StfStyle::Borgelt, 40.0, 30.0, 2.0));
        let lente = changements(&render_stf(StfStyle::Borgelt, 20.0, 30.0, 2.0));
        assert!(rapide >= 12, "rapide : {rapide}");
        assert!((2..=6).contains(&lente), "lente : {lente}");
        assert!(rapide > 2 * lente);
        // Ton continu (pas de trou) dans les deux cas.
        assert_eq!(
            quiet_windows(&render_stf(StfStyle::Borgelt, 40.0, 30.0, 1.0)),
            0
        );
    }

    #[test]
    fn stf_continuite_sans_claquement_et_energie_bornee() {
        for style in [StfStyle::XcSoar, StfStyle::Borgelt] {
            let mut v = StfVoice::new(style);
            // Écart qui passe de −10 à +10 m/s : traverse la bande calme dans les deux sens.
            let n = (6.0 * SR) as usize;
            let x: Vec<f32> = (0..n)
                .map(|i| v.sample(30.0 + (i as f64 / n as f64 * 20.0 - 10.0), 30.0, SR))
                .collect();
            assert!(max_step(&x) < 0.125, "{style:?} : {}", max_step(&x));
            assert!(x.iter().all(|s| s.abs() <= MAX_AMPLITUDE as f32 + 1e-6));
        }
    }

    #[test]
    fn stf_volume_et_instrument_du_planeur() {
        let pic = |v: f64| {
            let mut s = StfVoice::new(StfStyle::Borgelt).with_volume(v);
            (0..(0.5 * SR) as usize)
                .map(|_| s.sample(40.0, 30.0, SR).abs())
                .fold(0.0f32, f32::max)
        };
        assert!((pic(0.5) - 0.5 * pic(1.0)).abs() < 0.01);
        // Par instrument : XCSoar et Borgelt ont un son de vitesse ; Générique et LXNAV non (sens des tons SC non documenté).
        let xc = StfVoice::from_spec(&VarioSpec::new(VarioProfile::XcSoar)).unwrap();
        assert_eq!(xc.style(), StfStyle::XcSoar);
        let bo =
            StfVoice::from_spec(&VarioSpec::new(VarioProfile::Borgelt).with_volume(0.3)).unwrap();
        assert_eq!(bo.style(), StfStyle::Borgelt);
        assert!(StfVoice::from_spec(&VarioSpec::new(VarioProfile::Lxnav)).is_none());
        assert!(StfVoice::from_spec(&VarioSpec::new(VarioProfile::Generic)).is_none());
        // Un style peut être forcé sur un autre profil.
        let force = VarioSpec::new(VarioProfile::Lxnav).with_stf(Some(StfStyle::Borgelt));
        assert!(StfVoice::from_spec(&force).is_some());
    }

    #[test]
    fn les_voix_sont_deterministes() {
        for profile in TOUS_PROFILS {
            assert_eq!(
                render_profile(profile, 2.0, 0.3),
                render_profile(profile, 2.0, 0.3)
            );
        }
        assert_eq!(
            render_stf(StfStyle::Borgelt, 40.0, 30.0, 0.3),
            render_stf(StfStyle::Borgelt, 40.0, 30.0, 0.3)
        );
    }
}
