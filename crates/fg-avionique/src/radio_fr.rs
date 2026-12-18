//! Radio VHF 8,33 kHz française hors ligne (NG-18) : phraséologie vélivole FR,
//! auto-information aérodrome et synthèse de squelch VHF sans allocation audio.

/// Événements aéronautiques déclenchant un message radio français.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RadioEvent {
    HookupReady,
    TakeoffRoll,
    AirborneClimb,
    TowRelease(i32),
    FrequencySwap(u32),
    PttCircuitReport { agl_m: i32 },
    CableBreak,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RadioCallsign {
    pub registration: String,
    pub glider_type: String,
    pub tug_callsign: String,
    pub airfield_name: String,
}

impl Default for RadioCallsign {
    fn default() -> Self {
        Self {
            registration: "F-CEFG".to_string(),
            glider_type: "ASK 21".to_string(),
            tug_callsign: "F-GTOW".to_string(),
            airfield_name: "Corbas".to_string(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RadioMessage {
    pub freq_mhz: String,
    pub sender: String,
    pub text: String,
    pub trigger_squelch: bool,
}

impl RadioCallsign {
    /// Produit le message VHF en français authentique, ou `None` si l'avionique est éteinte.
    pub fn format_transmission(
        &self,
        event: RadioEvent,
        powered: bool,
        active_khz: u32,
    ) -> Option<RadioMessage> {
        if !powered {
            return None;
        }
        let freq_mhz = format!("{:.3}", active_khz as f64 / 1000.0);
        let station = crate::terrains::station(&self.airfield_name, active_khz).map_or_else(
            || std::borrow::Cow::Borrowed(self.airfield_name.as_str()),
            |(terrain, canal)| {
                std::borrow::Cow::Owned(format!("{} ({})", terrain.nom, canal.service.label()))
            },
        );
        let (sender, text) = match event {
            RadioEvent::HookupReady => (
                self.registration.clone(),
                format!(
                    "{station}, {}, câble tendu en bout de piste, prêt au décollage",
                    self.registration
                ),
            ),
            RadioEvent::TakeoffRoll => (
                self.tug_callsign.clone(),
                format!(
                    "{station}, {}, roule au décollage en remorqué avec {}",
                    self.tug_callsign, self.registration
                ),
            ),
            RadioEvent::AirborneClimb => (
                self.tug_callsign.clone(),
                format!("{}, passage 150 m en montée initiale", self.tug_callsign),
            ),
            RadioEvent::TowRelease(alt_m) => (
                self.tug_callsign.clone(),
                format!(
                    "{}, largage confirmé à {alt_m} m, bon vol !",
                    self.tug_callsign
                ),
            ),
            RadioEvent::FrequencySwap(new_khz) => (
                "VHF 8.33".to_string(),
                format!(
                    "Fréquence active : {:.3} MHz ({station})",
                    new_khz as f64 / 1000.0
                ),
            ),
            // Seule la hauteur est observée : la branche du circuit (vent arrière, finale) n'est pas connue du message, donc pas annoncée.
            RadioEvent::PttCircuitReport { agl_m } => (
                self.registration.clone(),
                format!(
                    "{station}, {} ({}), hauteur {agl_m} m",
                    self.registration, self.glider_type
                ),
            ),
            RadioEvent::CableBreak => (
                self.registration.clone(),
                format!(
                    "{station}, {}, rupture câble basse hauteur, interruption !",
                    self.registration
                ),
            ),
        };
        Some(RadioMessage {
            freq_mhz,
            sender,
            text,
            trigger_squelch: true,
        })
    }
}

/// Générateur pur sans allocation pour le clic VHF / queue de squelch (~140 ms).
#[derive(Clone, Copy, Debug)]
pub struct SquelchVoice {
    remaining: usize,
    total: usize,
    noise_state: u32,
    bp_z1: f32,
    bp_z2: f32,
}

impl Default for SquelchVoice {
    fn default() -> Self {
        Self::new()
    }
}

impl SquelchVoice {
    pub fn new() -> Self {
        Self {
            remaining: 0,
            total: 1,
            noise_state: 0x9E37_79B9,
            bp_z1: 0.0,
            bp_z2: 0.0,
        }
    }

    pub fn trigger(&mut self, sample_rate: f64) {
        let len = (sample_rate * 0.14).round().max(1.0) as usize;
        self.remaining = len;
        self.total = len;
    }

    pub fn is_active(&self) -> bool {
        self.remaining > 0
    }

    pub fn next_sample(&mut self) -> f32 {
        if self.remaining == 0 {
            return 0.0;
        }
        self.remaining -= 1;
        // PRNG LCG rapide sans allocation
        self.noise_state = self
            .noise_state
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        let raw = ((self.noise_state >> 16) as i16 as f32) / 32768.0;
        // Passe-bande VHF simplifié (~1.2–2.6 kHz)
        let hp = raw - self.bp_z1;
        self.bp_z1 += 0.28 * hp;
        self.bp_z2 += 0.42 * (hp - self.bp_z2);
        let u = 1.0 - (self.remaining as f32 / self.total.max(1) as f32);
        let env = (u * 8.0).min(1.0) * (1.0 - u).sqrt();
        (self.bp_z2 * env * 0.12).clamp(-0.25, 0.25)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ng18_phraseologie_fr_et_silence_hors_tension() {
        let call = RadioCallsign::default();
        assert!(
            call.format_transmission(RadioEvent::HookupReady, false, 123_500)
                .is_none()
        );
        let msg = call
            .format_transmission(RadioEvent::TowRelease(520), true, 119_055)
            .expect("message radio attendu");
        assert_eq!(msg.freq_mhz, "119.055");
        assert!(msg.text.contains("520 m"));
        assert!(msg.trigger_squelch);

        let saint_auban = RadioCallsign {
            airfield_name: "LFMX".to_owned(),
            ..call
        };
        let ptt = saint_auban
            .format_transmission(RadioEvent::PttCircuitReport { agl_m: 260 }, true, 122_305)
            .unwrap();
        assert!(
            ptt.text.contains("Saint-Auban (auto-information)")
                && ptt.text.contains("hauteur 260 m")
        );
    }

    #[test]
    fn la_radio_n_annonce_que_ce_qui_est_observe() {
        // Aucune branche de circuit devinée de la hauteur, aucun « secteur dégagé » sans observation de ce secteur.
        let call = RadioCallsign::default();
        for agl in [0, 90, 200, 260, 500, 1200] {
            let t = call
                .format_transmission(RadioEvent::PttCircuitReport { agl_m: agl }, true, 119_055)
                .unwrap()
                .text;
            for interdit in ["vent arrière", "finale", "vol local", "dégagé"] {
                assert!(!t.contains(interdit), "« {interdit} » dans « {t} »");
            }
            assert!(t.contains(&format!("hauteur {agl} m")), "{t}");
        }
        let montee = call
            .format_transmission(RadioEvent::AirborneClimb, true, 119_055)
            .unwrap()
            .text;
        assert!(!montee.contains("dégagé"), "{montee}");
        assert!(montee.contains("150 m"), "{montee}");
    }

    #[test]
    fn ng18_squelch_vhf_borne_sans_allocation() {
        let mut v = SquelchVoice::new();
        assert!(!v.is_active());
        v.trigger(44_100.0);
        assert!(v.is_active());
        let mut peak = 0.0f32;
        for _ in 0..8_000 {
            let s = v.next_sample();
            assert!(s.is_finite() && s.abs() <= 0.26);
            peak = peak.max(s.abs());
        }
        assert!(peak > 0.01);
        assert!(!v.is_active());
    }
}
