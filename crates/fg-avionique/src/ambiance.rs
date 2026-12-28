//! Ambiance sonore du vol, hors variomètre, vent et câble : moteur à pistons (remorqueur ou moto-planeur) avec distance
//! et effet Doppler, roulement, chocs (toucher des roues, largage), grincements de la cellule, buffet de décrochage et
//! oiseaux au sol. Tout est synthétisé : aucun enregistrement, donc aucun droit de tiers.
//!
//! **NON VÉRIFIÉ** : fréquences, niveaux et durées sont des choix de réglage à l'oreille, pas des mesures. Seules la
//! fréquence d'allumage d'un quatre-cylindres quatre-temps (deux par tour) et le Doppler sont de la physique.
//! Le générateur est pur : mêmes entrées, mêmes échantillons.

use std::f64::consts::TAU;

/// Célérité du son (m/s) à 15 °C.
pub const SON_M_S: f64 = 340.3;
/// Régime plein gaz supposé d'un remorqueur (tr/min).
pub const REGIME_PLEIN: f64 = 2_500.0;
/// Distance (m) à laquelle le moteur est entendu à son niveau de référence.
const DISTANCE_REF_M: f64 = 12.0;

/// Ce que le fil audio a besoin de savoir, à chaque instant.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Entrees {
    /// Régime du moteur en tours par minute (0 : aucun moteur).
    pub regime: f64,
    /// Puissance demandée, de 0 à 1.
    pub gaz: f64,
    /// Distance du moteur (m).
    pub distance: f64,
    /// Vitesse de rapprochement entre le moteur et l'auditeur (m/s, positive quand la distance diminue).
    pub rapprochement: f64,
    /// Vitesse au sol quand les roues touchent (m/s), 0 en vol.
    pub roulage: f64,
    /// Intensité du buffet de décrochage, de 0 à 1.
    pub buffet: f64,
    /// Ouverture des aérofreins multipliée par la vitesse relative, de 0 à 1.
    pub aerofreins: f64,
    /// Variation du facteur de charge (1/s), pour les grincements.
    pub a_coup: f64,
    /// Présence de l'ambiance extérieure (au sol, à l'arrêt), de 0 à 1.
    pub sol: f64,
}

/// Événement ponctuel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Choc {
    /// Les roues touchent le sol à cette vitesse verticale (m/s).
    Toucher(f64),
    /// Le crochet lâche le câble.
    Largage,
}

#[derive(Clone, Debug, Default)]
struct Passe {
    y: f64,
}

impl Passe {
    fn bas(&mut self, x: f64, fc: f64, sr: f64) -> f64 {
        self.y += (1.0 - (-TAU * fc / sr).exp()) * (x - self.y);
        self.y
    }
}

/// Une résonance amortie (tôle, verrou, longeron).
#[derive(Clone, Copy, Debug, Default)]
struct Coup {
    amp: f64,
    f: f64,
    tau: f64,
    phase: f64,
}

impl Coup {
    fn frapper(&mut self, amp: f64, f: f64, tau: f64) {
        *self = Self {
            amp,
            f,
            tau,
            phase: 0.0,
        };
    }

    fn suivant(&mut self, sr: f64) -> f64 {
        if self.amp < 1e-4 {
            return 0.0;
        }
        self.phase = (self.phase + TAU * self.f / sr) % TAU;
        let v = self.amp * self.phase.sin();
        self.amp *= (-1.0 / (self.tau * sr)).exp();
        v
    }
}

/// Facteur de hauteur Doppler d'une source qui se rapproche à `v` m/s (borné : pas de mur du son ici).
pub fn doppler(v: f64) -> f64 {
    SON_M_S / (SON_M_S - v.clamp(-100.0, 100.0))
}

/// Générateur d'ambiance : un échantillon à la fois.
#[derive(Clone, Debug)]
pub struct Ambiance {
    graine: u64,
    phase_moteur: f64,
    /// Régime, gaz et distance lissés : un saut d'entrée ne doit pas claquer.
    regime: f64,
    gaz: f64,
    distance: f64,
    doppler: f64,
    air_moteur: Passe,
    grave_moteur: Passe,
    sol_a: Passe,
    sol_b: Passe,
    bosses: Coup,
    buffet_bruit: Passe,
    buffet_phase: f64,
    frein_haut: Passe,
    frein_bas: Passe,
    craquement: Coup,
    repos_craquement: f64,
    choc: Coup,
    choc_bruit: f64,
    choc_passe: Passe,
    oiseau_t: f64,
    oiseau_attente: f64,
    oiseau_f: f64,
    oiseau_phase: f64,
}

impl Default for Ambiance {
    fn default() -> Self {
        Self::new()
    }
}

impl Ambiance {
    pub fn new() -> Self {
        Self {
            graine: 0x2545_F491_4F6C_DD1D,
            phase_moteur: 0.0,
            regime: 0.0,
            gaz: 0.0,
            distance: 50.0,
            doppler: 1.0,
            air_moteur: Passe::default(),
            grave_moteur: Passe::default(),
            sol_a: Passe::default(),
            sol_b: Passe::default(),
            bosses: Coup::default(),
            buffet_bruit: Passe::default(),
            buffet_phase: 0.0,
            frein_haut: Passe::default(),
            frein_bas: Passe::default(),
            craquement: Coup::default(),
            repos_craquement: 0.0,
            choc: Coup::default(),
            choc_bruit: 0.0,
            choc_passe: Passe::default(),
            oiseau_t: 0.0,
            oiseau_attente: 1.0,
            oiseau_f: 0.0,
            oiseau_phase: 0.0,
        }
    }

    fn alea(&mut self) -> f64 {
        self.graine ^= self.graine << 13;
        self.graine ^= self.graine >> 7;
        self.graine ^= self.graine << 17;
        (self.graine >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Déclenche un son ponctuel.
    pub fn choc(&mut self, c: Choc) {
        match c {
            Choc::Toucher(vz) => {
                let force = (vz.abs() / 3.0).clamp(0.12, 1.0);
                self.choc.frapper(0.6 * force, 68.0, 0.09);
                self.choc_bruit = 0.5 * force;
            }
            Choc::Largage => {
                self.choc.frapper(0.35, 410.0, 0.05);
                self.choc_bruit = 0.25;
            }
        }
    }

    fn moteur(&mut self, e: &Entrees, sr: f64) -> f64 {
        let k = 1.0 - (-1.0 / (0.25 * sr)).exp();
        let cible = e.regime.max(0.0);
        self.regime += k * (cible - self.regime);
        self.gaz += k * (e.gaz.clamp(0.0, 1.0) - self.gaz);
        self.distance += k * (e.distance.max(1.0) - self.distance);
        self.doppler += k * (doppler(e.rapprochement) - self.doppler);
        if self.regime < 100.0 {
            return 0.0;
        }
        // Allumages d'un quatre-cylindres quatre-temps : deux par tour. La pale d'une bipale passe à la même fréquence.
        let f = self.regime / 30.0 * self.doppler;
        self.phase_moteur = (self.phase_moteur + f / sr) % 2.0;
        let p = self.phase_moteur * TAU;
        let harmoniques = p.sin()
            + 0.55 * (2.0 * p + 0.7).sin()
            + 0.35 * (3.0 * p + 1.9).sin()
            + 0.18 * (5.0 * p).sin()
            + 0.30 * (0.5 * p).sin();
        // Souffle d'hélice : bruit rythmé par le passage des pales.
        let bruit = self.alea() * 2.0 - 1.0;
        let souffle = self.air_moteur.bas(bruit, 900.0 * self.doppler, sr) * (0.6 + 0.4 * p.cos());
        let brut = harmoniques * (0.30 + 0.45 * self.gaz) + souffle * (0.5 + 1.2 * self.gaz);
        // L'air absorbe les aigus avec la distance.
        let coupure = (7_000.0 / (1.0 + self.distance / 90.0)).max(220.0);
        let filtre = self.grave_moteur.bas(brut, coupure, sr);
        let niveau = DISTANCE_REF_M / (DISTANCE_REF_M + self.distance.max(0.0));
        filtre * 0.42 * niveau.powf(0.75) * (self.regime / REGIME_PLEIN).clamp(0.2, 1.1)
    }

    fn roulage(&mut self, v: f64, sr: f64) -> f64 {
        let k = (v / 28.0).clamp(0.0, 1.0);
        let bruit = self.alea() * 2.0 - 1.0;
        let gronde = self.sol_b.bas(self.sol_a.bas(bruit, 180.0, sr), 180.0, sr);
        // Bosses de l'herbe : d'autant plus fréquentes qu'on roule vite.
        if k > 0.0 && self.alea() < 14.0 * k / sr {
            let amp = 0.10 + 0.18 * self.alea();
            let f = 45.0 + 60.0 * self.alea();
            self.bosses.frapper(amp * k.sqrt(), f, 0.035);
        }
        gronde * 1.6 * k.sqrt() + self.bosses.suivant(sr)
    }

    fn oiseaux(&mut self, presence: f64, sr: f64) -> f64 {
        if presence <= 0.01 {
            return 0.0;
        }
        let dt = 1.0 / sr;
        if self.oiseau_attente > 0.0 {
            self.oiseau_attente -= dt;
            if self.oiseau_attente <= 0.0 {
                self.oiseau_t = 0.0;
                self.oiseau_f = 2_600.0 + 2_200.0 * self.alea();
            }
            return 0.0;
        }
        self.oiseau_t += dt;
        // Un chant : trois notes glissées de 70 ms.
        const NOTE: f64 = 0.11;
        let n = (self.oiseau_t / NOTE) as u32;
        if n >= 3 {
            self.oiseau_attente = 0.6 + 4.0 * self.alea();
            return 0.0;
        }
        let u = (self.oiseau_t - f64::from(n) * NOTE) / 0.07;
        if u >= 1.0 {
            return 0.0;
        }
        let f = self.oiseau_f * (1.0 + 0.25 * u - 0.12 * f64::from(n));
        self.oiseau_phase = (self.oiseau_phase + TAU * f * dt) % TAU;
        0.035 * presence * (std::f64::consts::PI * u).sin() * self.oiseau_phase.sin()
    }

    /// Échantillon suivant (−1..1). Des entrées non finies donnent du silence.
    pub fn echantillon(&mut self, e: &Entrees, sr: f64) -> f32 {
        let finies = [
            e.regime,
            e.gaz,
            e.distance,
            e.rapprochement,
            e.roulage,
            e.buffet,
            e.aerofreins,
            e.a_coup,
            e.sol,
        ]
        .iter()
        .all(|v| v.is_finite());
        if !finies || sr < 8_000.0 {
            return 0.0;
        }
        let mut s = self.moteur(e, sr);
        s += self.roulage(e.roulage, sr);

        // Buffet : bruit grave haché à une dizaine de hertz, au rythme irrégulier.
        let b = e.buffet.clamp(0.0, 1.0);
        let bruit = self.alea() * 2.0 - 1.0;
        let grave = self.buffet_bruit.bas(bruit, 140.0, sr);
        self.buffet_phase =
            (self.buffet_phase + TAU * (9.0 + 4.0 * b + 2.0 * grave) / sr).rem_euclid(TAU);
        s += grave * 2.4 * b * self.buffet_phase.sin().max(0.0);

        // Aérofreins : souffle en bande étroite (différence de deux passe-bas).
        let a = e.aerofreins.clamp(0.0, 1.0);
        let bruit = self.alea() * 2.0 - 1.0;
        let bande = self.frein_haut.bas(bruit, 1_400.0, sr) - self.frein_bas.bas(bruit, 350.0, sr);
        s += bande * 0.45 * a;

        // Grincements : quand la charge change vite.
        self.repos_craquement -= 1.0 / sr;
        let force = (e.a_coup.abs() - 0.45).max(0.0);
        if force > 0.0 && self.repos_craquement <= 0.0 {
            let f = 190.0 + 500.0 * self.alea();
            self.craquement
                .frapper((0.05 + 0.08 * force).min(0.16), f, 0.018);
            self.repos_craquement = 0.08 + 0.5 * self.alea();
        }
        s += self.craquement.suivant(sr);

        // Chocs : résonance grave plus éclat de bruit.
        let bruit = self.alea() * 2.0 - 1.0;
        s += self.choc.suivant(sr) + self.choc_passe.bas(bruit, 1_800.0, sr) * self.choc_bruit;
        self.choc_bruit *= (-1.0 / (0.04 * sr)).exp();

        s += self.oiseaux(e.sol.clamp(0.0, 1.0), sr);
        s.clamp(-1.0, 1.0) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f64 = 22_050.0;

    fn rendu(e: Entrees, secondes: f64) -> Vec<f32> {
        let mut a = Ambiance::new();
        (0..(secondes * SR) as usize)
            .map(|_| a.echantillon(&e, SR))
            .collect()
    }

    fn rms(v: &[f32]) -> f64 {
        (v.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() / v.len() as f64).sqrt()
    }

    fn moteur(distance: f64, rapprochement: f64) -> Entrees {
        Entrees {
            regime: REGIME_PLEIN,
            gaz: 1.0,
            distance,
            rapprochement,
            ..Entrees::default()
        }
    }

    #[test]
    fn silence_quand_rien_ne_se_passe() {
        assert!(rms(&rendu(Entrees::default(), 1.0)) < 1e-9);
    }

    #[test]
    fn le_moteur_faiblit_avec_la_distance() {
        let (pres, loin) = (
            rms(&rendu(moteur(12.0, 0.0), 2.0)),
            rms(&rendu(moteur(400.0, 0.0), 2.0)),
        );
        assert!(pres > 0.05, "{pres}");
        assert!(loin < pres * 0.2, "{loin} {pres}");
    }

    #[test]
    fn doppler_monte_en_approche_et_descend_en_eloignement() {
        assert!((doppler(0.0) - 1.0).abs() < 1e-12);
        assert!(doppler(40.0) > 1.1 && doppler(-40.0) < 0.9);
        // Passages à zéro montants du fondamental : plus nombreux en approche.
        let n = |v: f64| {
            let x = rendu(moteur(300.0, v), 3.0);
            x[x.len() / 2..]
                .windows(2)
                .filter(|w| w[0] <= 0.0 && w[1] > 0.0)
                .count()
        };
        assert!(n(60.0) > n(-60.0), "{} {}", n(60.0), n(-60.0));
    }

    #[test]
    fn chaque_cause_s_entend_et_reste_bornee() {
        for e in [
            Entrees {
                roulage: 20.0,
                ..Entrees::default()
            },
            Entrees {
                buffet: 1.0,
                ..Entrees::default()
            },
            Entrees {
                aerofreins: 1.0,
                ..Entrees::default()
            },
            Entrees {
                a_coup: 2.0,
                ..Entrees::default()
            },
            Entrees {
                sol: 1.0,
                ..Entrees::default()
            },
        ] {
            let x = rendu(e, 4.0);
            assert!(rms(&x) > 1e-4, "{e:?} muet");
            assert!(x.iter().all(|s| s.abs() <= 1.0 && s.is_finite()), "{e:?}");
            assert_eq!(x, rendu(e, 4.0), "déterministe");
        }
        let nan = Entrees {
            regime: f64::NAN,
            ..Entrees::default()
        };
        assert_eq!(rms(&rendu(nan, 0.2)), 0.0);
    }

    #[test]
    fn un_choc_sonne_puis_s_eteint() {
        let mut a = Ambiance::new();
        a.choc(Choc::Toucher(2.0));
        let e = Entrees::default();
        let debut: Vec<f32> = (0..2_000).map(|_| a.echantillon(&e, SR)).collect();
        for _ in 0..22_050 {
            a.echantillon(&e, SR);
        }
        let fin: Vec<f32> = (0..2_000).map(|_| a.echantillon(&e, SR)).collect();
        assert!(rms(&debut) > 0.05, "{}", rms(&debut));
        assert!(rms(&fin) < 1e-3, "{}", rms(&fin));
    }

    /// Écoute : `FG_WAV=/chemin/demo.wav cargo test -p fg-avionique demo_wav -- --ignored`.
    #[test]
    #[ignore = "écrit un fichier à écouter"]
    fn demo_wav() {
        use crate::audio::{VarioProfile, VarioVoice, WindVoice};
        use crate::cable::CableVoice;
        let chemin = std::env::var("FG_WAV").expect("FG_WAV");
        const R: f64 = 44_100.0;
        let mut a = Ambiance::new();
        let mut vent = WindVoice::new();
        let mut vario = VarioVoice::with_profile(VarioProfile::Generic);
        let mut cable = CableVoice::new();
        let mut pcm = Vec::new();
        let (mut touche, mut largue) = (false, false);
        // 0–6 s au sol moteur au ralenti, 6–14 s roulage et décollage, 14–22 s montée, largage à 22 s,
        // 22–34 s vol libre et spirale, 34–40 s aérofreins et toucher.
        for i in 0..(42.0 * R) as usize {
            let t = i as f64 / R;
            let rampe = |a: f64, b: f64| ((t - a) / (b - a)).clamp(0.0, 1.0);
            let attele = t < 22.0;
            let air = if t < 6.0 {
                0.0
            } else if t < 34.0 {
                (8.0 + 28.0 * rampe(6.0, 14.0)) - 10.0 * rampe(22.0, 25.0)
            } else {
                26.0 * (1.0 - rampe(36.0, 41.0))
            };
            if !attele && !largue {
                largue = true;
                a.choc(Choc::Largage);
            }
            if t >= 36.0 && !touche {
                touche = true;
                a.choc(Choc::Toucher(1.8));
            }
            let e = Entrees {
                regime: if t < 6.0 {
                    900.0
                } else if t < 34.0 {
                    REGIME_PLEIN
                } else {
                    0.0
                },
                gaz: if t < 6.0 { 0.1 } else { 1.0 },
                distance: if attele {
                    55.0
                } else {
                    55.0 + 45.0 * (t - 22.0)
                },
                rapprochement: if attele { 0.0 } else { -35.0 },
                roulage: if (6.0..14.0).contains(&t) || t >= 36.0 {
                    air
                } else {
                    0.0
                },
                buffet: if (30.0..32.0).contains(&t) { 0.8 } else { 0.0 },
                aerofreins: if (34.0..40.0).contains(&t) { 1.0 } else { 0.0 },
                a_coup: if (24.0..30.0).contains(&t) {
                    1.2 * (t * 2.3).sin().abs()
                } else {
                    0.0
                },
                sol: if t < 6.0 || t > 39.0 { 1.0 } else { 0.0 },
            };
            let vz = if (24.0..34.0).contains(&t) {
                2.2 + 1.6 * (t * 1.1).sin()
            } else {
                0.0
            };
            let tension = if (6.0..22.0).contains(&t) {
                900.0 + 1_400.0 * rampe(6.0, 9.0) + 300.0 * (t * 2.0).sin()
            } else {
                0.0
            };
            let s = a.echantillon(&e, R)
                + vent.sample(air, R)
                + vario.sample(vz, R)
                + cable.sample(tension, if (8.0..8.1).contains(&t) { 0.9 } else { 0.0 }, R);
            pcm.extend_from_slice(&((s.clamp(-1.0, 1.0) * 30_000.0) as i16).to_le_bytes());
        }
        let n = pcm.len() as u32;
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + n).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        for v in [16u32, 0x0001_0001, 44_100, 88_200, 0x0010_0002] {
            wav.extend_from_slice(&v.to_le_bytes());
        }
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&n.to_le_bytes());
        wav.extend_from_slice(&pcm);
        std::fs::write(chemin, wav).expect("écriture");
    }
}
