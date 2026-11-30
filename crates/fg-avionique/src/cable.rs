//! Son du câble de remorquage : ce que le pilote entend dans le poste quand le câble travaille.
//!
//! - un **grondement** grave (bruit passe-bas) qui croît avec la tension ;
//! - un **chant** du câble tendu (une note grave et ses harmoniques, légèrement vibrée), audible surtout au-delà de 20 %
//!   du faible maillon ;
//! - un **claquement** quand le câble se tend d'un coup (à-coup) : sinusoïde grave amortie plus éclat de bruit, qui retombe en
//!   ≈ 0,3 s.
//!
//! **NON VÉRIFIÉ** : toutes les lois (fréquences, niveaux, durées) sont des **choix de réglage** lisibles, pas une
//! reproduction d'un enregistrement de remorquage réel ; il n'existe pas ici de prise de son de référence. Le générateur est
//! pur : mêmes entrées, mêmes échantillons.

use std::f64::consts::TAU;

/// Tension (N) du faible maillon : celle de l'affichage du HUD (`% du faible maillon`).
pub const WEAK_LINK_N: f64 = 6_000.0;
/// Niveau maximal du son du câble (de 0 à 1) : sous celui du variomètre pour ne pas le couvrir.
pub const CABLE_MAX_AMPLITUDE: f64 = 0.3;
/// Seuil d'à--coup (de 0 à 1, niveau de sursaut de `fg-rendu::tow_feel`) qui déclenche un claquement.
pub const SNAP_THRESHOLD: f64 = 0.35;
/// Durée (s) de retombée du claquement.
pub const SNAP_DECAY_S: f64 = 0.12;

/// Voix du câble : à appeler une fois par échantillon avec la tension et le niveau d'à-coup courants.
#[derive(Clone, Debug)]
pub struct CableVoice {
    rng: u64,
    lp: f64,
    lp_snap: f64,
    phase: f64,
    vibrato: f64,
    snap_env: f64,
    snap_phase: f64,
    prev_jerk: f64,
}

impl Default for CableVoice {
    fn default() -> Self {
        Self::new()
    }
}

impl CableVoice {
    pub fn new() -> Self {
        Self {
            rng: 0xD1B5_4A32_D192_ED03,
            lp: 0.0,
            lp_snap: 0.0,
            phase: 0.0,
            vibrato: 0.0,
            snap_env: 0.0,
            snap_phase: 0.0,
            prev_jerk: 0.0,
        }
    }

    /// Bruit blanc uniforme (xorshift64), de −1 à 1.
    fn white(&mut self) -> f64 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    }

    /// Échantillon suivant (−1..1) pour la tension `tension_n` (N, 0 si pas de câble tendu), le niveau d'à-coup `jerk` (0 à
    /// 1) et la fréquence d'échantillonnage `sample_rate` (Hz). Les valeurs non finies donnent du silence.
    pub fn sample(&mut self, tension_n: f64, jerk: f64, sample_rate: f64) -> f32 {
        if !(tension_n.is_finite() && jerk.is_finite() && sample_rate > 1_000.0) {
            return 0.0;
        }
        let load = (tension_n / WEAK_LINK_N).clamp(0.0, 1.2);
        let jerk = jerk.clamp(0.0, 1.0);
        let white = self.white();

        // Grondement : bruit passe-bas dont la coupure monte de 90 à 260 Hz avec la tension, niveau en racine de la charge.
        let cutoff = 90.0 + 170.0 * load;
        let a = 1.0 - (-TAU * cutoff / sample_rate).exp();
        self.lp += a * (white - self.lp);
        let rumble = 3.0 * self.lp * load.sqrt() * 0.35;

        // Chant : 165 Hz et ses harmoniques 2 et 3, vibrato lent de ±1,5 %, niveau en charge² (audible surtout fort tendu).
        self.vibrato = (self.vibrato + TAU * 5.5 / sample_rate) % TAU;
        let f = 165.0 * (1.0 + 0.015 * self.vibrato.sin());
        self.phase = (self.phase + TAU * f / sample_rate) % TAU;
        let song =
            (self.phase.sin() + 0.45 * (2.0 * self.phase).sin() + 0.2 * (3.0 * self.phase).sin())
                * 0.16
                * load
                * load;

        // Claquement : déclenché au franchissement montant du seuil d'à-coup ; sinusoïde grave amortie et éclat de bruit.
        if jerk >= SNAP_THRESHOLD && self.prev_jerk < SNAP_THRESHOLD {
            self.snap_env = jerk;
            self.snap_phase = 0.0;
        }
        self.prev_jerk = jerk;
        self.snap_env *= (-1.0 / (SNAP_DECAY_S * sample_rate)).exp();
        self.snap_phase = (self.snap_phase + TAU * 95.0 / sample_rate) % TAU;
        let a_snap = 1.0 - (-TAU * 1_200.0 / sample_rate).exp();
        self.lp_snap += a_snap * (white - self.lp_snap);
        let snap = self.snap_env * (0.7 * self.snap_phase.sin() + 0.5 * self.lp_snap);

        ((rumble + song + snap) * CABLE_MAX_AMPLITUDE / 0.6).clamp(-1.0, 1.0) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f64 = 44_100.0;

    fn rms(v: &[f32]) -> f64 {
        (v.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() / v.len().max(1) as f64).sqrt()
    }

    fn render(tension: f64, jerk: f64, seconds: f64) -> Vec<f32> {
        let mut v = CableVoice::new();
        (0..(seconds * SR) as usize)
            .map(|_| v.sample(tension, jerk, SR))
            .collect()
    }

    #[test]
    fn sans_cable_tendu_le_poste_est_silencieux() {
        assert!(render(0.0, 0.0, 0.5).iter().all(|x| *x == 0.0));
    }

    #[test]
    fn le_niveau_croit_avec_la_tension_et_reste_borne() {
        let level = |t: f64| rms(&render(t, 0.0, 1.0)[4_410..]);
        let (l1, l2, l3, l4) = (level(600.0), level(2_000.0), level(4_000.0), level(6_000.0));
        assert!(l1 < l2 && l2 < l3 && l3 < l4, "{l1} {l2} {l3} {l4}");
        assert!(l1 > 0.0 && l4 < CABLE_MAX_AMPLITUDE, "{l1} {l4}");
        // Bornes strictes même au-delà du faible maillon.
        assert!(render(60_000.0, 1.0, 0.3).iter().all(|x| x.abs() <= 1.0));
    }

    #[test]
    fn un_a_coup_claque_puis_retombe() {
        // Tension stable faible, puis un à-coup à 0,1 s : le claquement domine juste après, puis retombe.
        let mut v = CableVoice::new();
        let mut out = Vec::new();
        for i in 0..(0.8 * SR) as usize {
            let jerk = if i as f64 / SR > 0.1 { 1.0 } else { 0.0 };
            out.push(v.sample(1_500.0, jerk, SR));
        }
        let at = |t0: f64, t1: f64| rms(&out[(t0 * SR) as usize..(t1 * SR) as usize]);
        let before = at(0.0, 0.09);
        let snap = at(0.10, 0.16);
        let late = at(0.60, 0.80);
        assert!(snap > 2.5 * before, "{snap} contre {before}");
        assert!(late < 0.5 * snap, "{late} contre {snap}");
        // Un à-coup maintenu ne redéclenche pas : pas de nouveau claquement tant que le niveau reste au-dessus du seuil.
        assert!(late < 1.5 * before + 0.02, "{late} {before}");
    }

    #[test]
    fn deterministe_et_robuste_aux_valeurs_folles() {
        assert_eq!(render(3_000.0, 0.4, 0.2), render(3_000.0, 0.4, 0.2));
        let mut v = CableVoice::new();
        for (t, j, sr) in [
            (f64::NAN, 0.0, SR),
            (1.0, f64::INFINITY, SR),
            (1.0e12, 5.0, SR),
            (-100.0, -1.0, SR),
            (3_000.0, 0.0, 0.0),
        ] {
            let s = v.sample(t, j, sr);
            assert!(s.is_finite() && s.abs() <= 1.0, "{t} {j} {sr} → {s}");
        }
    }

    #[test]
    fn le_chant_est_grave_et_domine_a_forte_tension() {
        // À 6 000 N sans à-coup, l'énergie se concentre sous 600 Hz : le son reste un grondement, pas un sifflement.
        let s = render(6_000.0, 0.0, 1.0);
        // Rapport d'énergie des différences (passe-haut grossier) à l'énergie totale : faible pour un son grave.
        let diff: Vec<f32> = s.windows(2).map(|w| w[1] - w[0]).collect();
        let hf = rms(&diff) / rms(&s);
        // Un sinus pur à 165 Hz donne 2π·165/44100 ≈ 0,024 ; du bruit blanc donnerait ≈ 1,4.
        assert!(hf < 0.2, "rapport haute fréquence {hf}");
    }
}
