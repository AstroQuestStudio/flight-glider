//! Instruments de vol à voile : variomètres filtrés, moyenneur de thermique, détection du spiralage,
//! vitesse à voler de MacCready et plané final.
//!
//! Tout est pur (aucune horloge, aucune fenêtre) : les instruments reçoivent des instantanés et un pas de temps.

pub mod ambiance;
pub mod audio;
pub mod cable;
pub mod fleet;
pub mod instruments;
pub mod radio_fr;
pub mod terrains;
pub mod wav;
pub mod yaw_string;

use std::collections::VecDeque;

use fg_vol::{V_MAX, V_STALL, sink_rate};

/// Taux de chute (m/s, positif vers le bas) de la polaire courante en air calme, facteur de charge 1.
pub fn polar_sink(v: f64) -> f64 {
    sink_rate(v, 1.0, 0.0)
}

/// Filtre passe-bas du premier ordre : l'aiguille d'un variomètre, pas un chiffre qui saute.
#[derive(Clone, Copy, Debug)]
pub struct LowPass {
    pub tau: f64,
    value: f64,
    primed: bool,
}

impl LowPass {
    pub fn new(tau: f64) -> Self {
        Self {
            tau,
            value: 0.0,
            primed: false,
        }
    }
    pub fn push(&mut self, x: f64, dt: f64) -> f64 {
        if !self.primed {
            self.value = x;
            self.primed = true;
        } else {
            self.value += (x - self.value) * (1.0 - libm::exp(-dt / self.tau));
        }
        self.value
    }
    pub fn value(&self) -> f64 {
        self.value
    }
}

/// Moyenne glissante sur une fenêtre de durée fixe, échantillonnée à `rate` Hz.
#[derive(Clone, Debug)]
pub struct Averager {
    buf: VecDeque<f64>,
    cap: usize,
    sum: f64,
    acc: f64,
    period: f64,
}

impl Averager {
    pub fn new(window_s: f64, rate_hz: f64) -> Self {
        let cap = (window_s * rate_hz).round().max(1.0) as usize;
        Self {
            buf: VecDeque::with_capacity(cap),
            cap,
            sum: 0.0,
            acc: 0.0,
            period: 1.0 / rate_hz,
        }
    }
    /// Alimente avec une valeur instantanée ; n'échantillonne qu'au rythme prévu.
    pub fn push(&mut self, x: f64, dt: f64) {
        self.acc += dt;
        // Tolérance : 240 additions de 1/240 donnent parfois 0,9999999… et feraient perdre un échantillon.
        while self.acc >= self.period - 1e-9 {
            self.acc -= self.period;
            if self.buf.len() == self.cap {
                self.sum -= self.buf.pop_front().unwrap_or(0.0);
            }
            self.buf.push_back(x);
            self.sum += x;
        }
    }
    pub fn value(&self) -> f64 {
        if self.buf.is_empty() {
            0.0
        } else {
            self.sum / self.buf.len() as f64
        }
    }
    pub fn is_full(&self) -> bool {
        self.buf.len() == self.cap
    }
}

/// Détecte le spiralage à partir de la vitesse de rotation du cap et compte les tours.
#[derive(Clone, Copy, Debug, Default)]
pub struct TurnTracker {
    last_heading: Option<f64>,
    rate: f64,
    circling: bool,
    timer: f64,
    angle: f64,
    start_alt: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FlightMode {
    Cruise,
    Circling,
}

impl TurnTracker {
    /// Seuils : entrée au-delà de 6 °/s pendant 8 s, sortie sous 3 °/s pendant 5 s.
    pub fn push(&mut self, heading: f64, alt: f64, dt: f64) -> FlightMode {
        if let Some(prev) = self.last_heading {
            let d = (heading - prev + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)
                - std::f64::consts::PI;
            let inst = d / dt;
            self.rate += (inst - self.rate) * (1.0 - libm::exp(-dt / 1.5));
            if self.circling {
                self.angle += d;
            }
        }
        self.last_heading = Some(heading);
        let fast = self.rate.abs().to_degrees() > 6.0;
        let slow = self.rate.abs().to_degrees() < 3.0;
        if !self.circling {
            self.timer = if fast { self.timer + dt } else { 0.0 };
            if self.timer >= 8.0 {
                self.circling = true;
                self.timer = 0.0;
                self.angle = 0.0;
                self.start_alt = alt;
            }
        } else {
            self.timer = if slow { self.timer + dt } else { 0.0 };
            if self.timer >= 5.0 {
                self.circling = false;
                self.timer = 0.0;
            }
        }
        self.mode()
    }
    pub fn mode(&self) -> FlightMode {
        if self.circling {
            FlightMode::Circling
        } else {
            FlightMode::Cruise
        }
    }
    /// Tours complets depuis le début du spiralage.
    pub fn turns(&self) -> u32 {
        if self.circling {
            (self.angle.abs() / std::f64::consts::TAU) as u32
        } else {
            0
        }
    }
    /// Gain d'altitude depuis le début du spiralage (m).
    pub fn gain(&self, alt: f64) -> f64 {
        if self.circling {
            alt - self.start_alt
        } else {
            0.0
        }
    }
}

/// Recherche par section dorée du minimum d'une fonction unimodale sur [lo, hi]. Déterministe.
fn golden_min(mut lo: f64, mut hi: f64, f: impl Fn(f64) -> f64) -> f64 {
    let phi = (5f64.sqrt() - 1.0) / 2.0;
    let (mut x1, mut x2) = (hi - phi * (hi - lo), lo + phi * (hi - lo));
    let (mut f1, mut f2) = (f(x1), f(x2));
    for _ in 0..60 {
        if f1 < f2 {
            hi = x2;
            x2 = x1;
            f2 = f1;
            x1 = hi - phi * (hi - lo);
            f1 = f(x1);
        } else {
            lo = x1;
            x1 = x2;
            f1 = f2;
            x2 = lo + phi * (hi - lo);
            f2 = f(x2);
        }
    }
    0.5 * (lo + hi)
}

/// Vitesse à voler (m/s, vitesse air) selon MacCready.
///
/// * `mc` : taux de montée moyen attendu au prochain thermique (m/s, ≥ 0).
/// * `air_w` : mouvement vertical de la masse d'air (m/s, positif en ascendance).
/// * `headwind` : vent de face (m/s, négatif = vent arrière).
///
/// On minimise (chute + mc − air_w) / (V − vent de face), c'est-à-dire la pente de la tangente à la polaire.
pub fn speed_to_fly(mc: f64, air_w: f64, headwind: f64) -> f64 {
    let lo = V_STALL * 1.1;
    golden_min(lo, V_MAX, |v| {
        let ground = v - headwind;
        if ground <= 0.5 {
            f64::MAX
        } else {
            (polar_sink(v) - air_w + mc) / ground
        }
    })
}

/// Résultat d'un calcul de plané final.
#[derive(Clone, Copy, Debug)]
pub struct GlideSolution {
    pub speed: f64,
    /// Finesse sol (distance / hauteur perdue), infinie si l'air monte plus vite que le planeur ne descend.
    pub ground_ratio: f64,
    /// Hauteur d'arrivée au-dessus du point visé (m), négative si on n'y arrive pas.
    pub arrival_height: f64,
    pub reachable: bool,
}

/// Plané final jusqu'à un point à `distance` mètres, `height` mètres au-dessus de lui.
/// `mc` règle la vitesse (0 = finesse maximale). `along_wind` : composante du vent sur la route, positive = vent arrière.
pub fn final_glide(
    distance: f64,
    height: f64,
    along_wind: f64,
    air_w: f64,
    mc: f64,
) -> GlideSolution {
    let headwind = -along_wind;
    let v = speed_to_fly(mc, air_w, headwind);
    let ground = v - headwind;
    let sink = polar_sink(v) - air_w;
    if ground <= 0.5 {
        return GlideSolution {
            speed: v,
            ground_ratio: 0.0,
            arrival_height: height - 1.0e9,
            reachable: false,
        };
    }
    let ground_ratio = if sink <= 0.0 {
        f64::INFINITY
    } else {
        ground / sink
    };
    let lost = if sink <= 0.0 {
        0.0
    } else {
        distance * sink / ground
    };
    let arrival = height - lost;
    GlideSolution {
        speed: v,
        ground_ratio,
        arrival_height: arrival,
        reachable: arrival >= 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fg_vol::BEST_GLIDE;

    #[test]
    fn filtre_converge() {
        let mut f = LowPass::new(2.0);
        let mut y = 0.0;
        for _ in 0..2400 {
            y = f.push(3.0, 1.0 / 240.0);
        }
        assert!((y - 3.0).abs() < 0.05, "y={y}"); // 10 s = 5 τ
        assert_eq!(
            LowPass::new(1.0).push(5.0, 0.1),
            5.0,
            "la première valeur amorce le filtre"
        );
    }

    #[test]
    fn moyenne_glissante() {
        let mut a = Averager::new(30.0, 1.0);
        for _ in 0..30 * 240 {
            a.push(1.0, 1.0 / 240.0);
        }
        assert!(a.is_full() && (a.value() - 1.0).abs() < 1e-9);
        for _ in 0..30 * 240 {
            a.push(3.0, 1.0 / 240.0);
        }
        assert!(
            (a.value() - 3.0).abs() < 1e-9,
            "la fenêtre a bien tout remplacé"
        );
    }

    #[test]
    fn air_calme_mc_zero_vitesse_de_finesse_max() {
        let v = speed_to_fly(0.0, 0.0, 0.0);
        let finesse = v / polar_sink(v);
        assert!(
            (finesse - BEST_GLIDE).abs() < 1.0,
            "finesse à la vitesse conseillée : {finesse}"
        );
        assert!((26.0..32.0).contains(&v), "v={v}");
    }

    #[test]
    fn mcready_accelere_avec_mc_la_descendance_et_le_vent_de_face() {
        let base = speed_to_fly(0.0, 0.0, 0.0);
        assert!(speed_to_fly(2.0, 0.0, 0.0) > base + 3.0);
        assert!(
            speed_to_fly(0.0, -1.5, 0.0) > base + 3.0,
            "en descendance on accélère"
        );
        assert!(
            speed_to_fly(0.0, 1.5, 0.0) < base,
            "en ascendance on ralentit"
        );
        assert!(
            speed_to_fly(0.0, 0.0, 10.0) > base + 1.0,
            "face au vent on accélère"
        );
        assert!(
            speed_to_fly(0.0, 0.0, -10.0) < base,
            "vent arrière : on ralentit"
        );
    }

    #[test]
    fn plane_final_air_calme() {
        // 2 000 m au-dessus du but, 80 km : perte ≈ 80 000 / 56 ≈ 1 430 m, arrivée ≈ 570 m.
        let g = final_glide(80_000.0, 2_000.0, 0.0, 0.0, 0.0);
        assert!(g.reachable);
        assert!(
            (g.arrival_height - 570.0).abs() < 60.0,
            "arrivée {}",
            g.arrival_height
        );
        // 130 km : hors de portée.
        assert!(!final_glide(130_000.0, 2_000.0, 0.0, 0.0, 0.0).reachable);
    }

    #[test]
    fn le_vent_arriere_allonge_la_portee_et_le_vent_de_face_la_raccourcit() {
        let calme = final_glide(80_000.0, 2_000.0, 0.0, 0.0, 0.0).arrival_height;
        assert!(final_glide(80_000.0, 2_000.0, 10.0, 0.0, 0.0).arrival_height > calme + 100.0);
        assert!(final_glide(80_000.0, 2_000.0, -10.0, 0.0, 0.0).arrival_height < calme - 100.0);
        // Vent de face plus fort que le planeur : pas d'arrivée possible.
        assert!(!final_glide(1_000.0, 5_000.0, -80.0, 0.0, 0.0).reachable);
    }

    #[test]
    fn detection_du_spiralage_et_comptage_des_tours() {
        let mut t = TurnTracker::default();
        let dt = 1.0 / 10.0;
        // 30 s en ligne droite : croisière.
        let mut heading = 0.0;
        for _ in 0..300 {
            assert_eq!(t.push(heading, 1000.0, dt), FlightMode::Cruise);
        }
        // Spirale à 15 °/s (un tour en 24 s) pendant 100 s : on bascule, puis on compte ~4 tours.
        let mut alt = 1000.0;
        for _ in 0..1000 {
            heading += 15f64.to_radians() * dt;
            alt += 2.0 * dt;
            t.push(heading, alt, dt);
        }
        assert_eq!(t.mode(), FlightMode::Circling);
        assert!((3..=4).contains(&t.turns()), "tours = {}", t.turns());
        assert!(t.gain(alt) > 140.0, "gain {}", t.gain(alt));
        // Retour en ligne droite : sortie du thermique après 5 s.
        for _ in 0..80 {
            t.push(heading, alt, dt);
        }
        assert_eq!(t.mode(), FlightMode::Cruise);
    }
}
