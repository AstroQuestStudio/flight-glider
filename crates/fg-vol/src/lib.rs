//! Modèle de vol **provisoire** : point-masse énergétique (le « repli » de l'ADR 0004 §2.8).
//!
//! Il sert à rendre le simulateur jouable pendant qu'on construit le reste (rendu, terrain, atmosphère, instruments).
//! Le vrai M0 (corps rigide 6 ddl, multi-corps, câble de remorquage) le remplacera derrière la même interface.
//!
//! Polaire : w(V) = a·n²/V + b·V³ (traînée induite qui croît avec le facteur de charge n², traînée de profil en V³).
//! Les deux coefficients sont calés sur deux chiffres seulement : chute mini 0,47 m/s et finesse max 56
//! (ASH 31 Mi 21 m à 540 kg, `docs/recherche/04`, `BIBLE` §4). **NON VÉRIFIÉ** : la forme de la polaire entre ces
//! deux points est un modèle, pas une mesure.

use fg_base::{DT, DVec3, Fingerprint, G, Ground};

pub mod cable;
pub mod powerplant;
pub mod rigid;
pub mod sdk;
pub mod tug;

/// Vitesse de chute mini visée (m/s) et finesse max visée.
pub const MIN_SINK: f64 = 0.47;
pub const BEST_GLIDE: f64 = 56.0;

/// Vitesse (m/s) de chute mini qui donne à la fois 0,47 m/s et finesse 56 avec ce modèle : V1 = finesse · 0,407 ·…
/// Voir `polar_coeffs` : la finesse max vaut V1 / (2·√3 · MIN_SINK/4) ≈ V1 / 0,407.
const V_MIN_SINK: f64 = 22.8;
/// Décrochage de substitution (m/s) : `docs/recherche/04` donne 69–77 km/h (≈ 19–21 m/s) selon la masse (estimation).
pub const V_STALL: f64 = 20.0;
/// Vitesse maximale de substitution (m/s), soit 252 km/h. NON VÉRIFIÉ (Vne exacte à relever).
pub const V_MAX: f64 = 70.0;

/// Coefficients (a, b) de w = a·n²/V + b·V³.
pub fn polar_coeffs() -> (f64, f64) {
    let b = MIN_SINK / (4.0 * V_MIN_SINK.powi(3));
    let a = 3.0 * b * V_MIN_SINK.powi(4);
    (a, b)
}

/// Taux de chute (m/s, positif vers le bas) en air calme à la vitesse `v`, facteur de charge `n`, aérofreins `brake` (0..1).
pub fn sink_rate(v: f64, n: f64, brake: f64) -> f64 {
    let (a, b) = polar_coeffs();
    // Aérofreins : surcroît de traînée, hypothèse (+0,07·V m/s à fond, soit ≈ 2 m/s à 100 km/h).
    a * n * n / v + b * v * v * v + brake * 0.07 * v
}

/// Commandes normalisées.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Controls {
    /// Gauche (−1) … droite (+1) : consigne d'inclinaison.
    pub roll: f64,
    /// Piqué (−1, plus vite) … cabré (+1, plus lent) : consigne de vitesse.
    pub pitch: f64,
    /// Aérofreins 0..1.
    pub airbrake: f64,
    /// Palonnier : gauche (−1) … droite (+1). Ignoré par le point-masse provisoire, utilisé par le corps rigide.
    pub rudder: f64,
    /// Poignée de largage : > 0,5 = tirée. Largue le câble de remorquage.
    pub release: f64,
    /// Interrupteur du mât du groupe motopropulseur : > 0,5 = sortir, sinon rentrer.
    pub mast: f64,
    /// Contact moteur : > 0,5 = marche, sinon arrêt.
    pub ignition: f64,
    /// Manette des gaz, 0 (ralenti) à 1 (plein gaz).
    pub throttle: f64,
    /// Volets, −1 (cran négatif, vol rapide) … 0 (neutre) … +1 (atterrissage). Corps rigide seulement.
    pub flap: f64,
    /// Train d'atterrissage : 0 = rentré, 1 = sorti. Sorti par défaut. Corps rigide seulement.
    pub gear: f64,
    /// Vidange du ballast d'eau : > 0,5 = robinet ouvert. Corps rigide seulement.
    pub dump_water: f64,
    /// Virage du **remorqueur** quand c'est le joueur qui le pilote : gauche (−1) … droite (+1). Ignoré en vol libre.
    pub tug_turn: f64,
    /// Manette des gaz du **remorqueur** quand c'est le joueur qui le pilote : 0 (ralenti) … 1 (pleine puissance, défaut,
    /// comme l'IA). Module la puissance du bilan de `TugModel` (proportionnalité : NON VÉRIFIÉ). Ignoré en vol libre.
    pub tug_throttle: f64,
    /// Tangage du **remorqueur** : −1 (piqué) … 0 (la montée du bilan de puissance, défaut) … +1 (cabré). Change la pente
    /// de montée visée de ±4° autour de celle du bilan (course : NON VÉRIFIÉ), bornée par la puissance disponible.
    /// Ignoré en vol libre.
    pub tug_pitch: f64,
    /// Cycle d'attelage au sol (NG-08) : > 0,5 = confirmer l'attache ou donner le signal « prêt au départ ».
    pub tow_ready: f64,
    /// Cycle d'attelage au sol (NG-08) : > 0,5 = interrompre la mise en œuvre / le décollage et freiner.
    pub tow_abort: f64,
}

impl Default for Controls {
    /// Manche et palonnier au neutre, volets neutres, **train sorti** (comme avant l'ajout de cette commande),
    /// rien de tiré ni d'enclenché.
    fn default() -> Self {
        Self {
            roll: 0.0,
            pitch: 0.0,
            airbrake: 0.0,
            rudder: 0.0,
            release: 0.0,
            mast: 0.0,
            ignition: 0.0,
            throttle: 0.0,
            flap: 0.0,
            gear: 1.0,
            dump_water: 0.0,
            tug_turn: 0.0,
            tug_throttle: 1.0,
            tug_pitch: 0.0,
            tow_ready: 0.0,
            tow_abort: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Flying,
    Landed,
    Crashed,
}

#[derive(Clone, Copy, Debug)]
pub struct Glider {
    /// Position (m) : x est, y nord, z altitude absolue.
    pub pos: DVec3,
    /// Vitesse sol (m/s).
    pub vel: DVec3,
    /// Route suivie, radians, 0 = est, sens trigonométrique.
    pub heading: f64,
    /// Inclinaison (rad), positive à droite.
    pub bank: f64,
    /// Vitesse air (m/s).
    pub airspeed: f64,
    /// Taux de variation de la vitesse air au dernier pas (m/s²).
    pub airspeed_rate: f64,
    pub status: Status,
    /// Dernière vitesse verticale de l'air sous le planeur (m/s), pour l'affichage.
    pub air_w: f64,
}

impl Glider {
    /// Planeur en vol stabilisé à `speed` (m/s), cap `heading`.
    pub fn airborne(pos: DVec3, heading: f64, speed: f64) -> Self {
        Self {
            pos,
            vel: DVec3::new(speed * libm::cos(heading), speed * libm::sin(heading), 0.0),
            heading,
            bank: 0.0,
            airspeed: speed,
            airspeed_rate: 0.0,
            status: Status::Flying,
            air_w: 0.0,
        }
    }

    /// Vitesse verticale par rapport au sol (m/s), l'« variomètre brut ».
    pub fn climb_rate(&self) -> f64 {
        self.vel.z
    }

    /// Variomètre à énergie totale : retire l'échange vitesse-altitude dû au manche (m/s).
    pub fn te_vario(&self) -> f64 {
        self.vel.z + self.airspeed * self.airspeed_rate / G
    }

    pub fn fingerprint(&self, fp: &mut Fingerprint) {
        for v in [
            self.pos.x,
            self.pos.y,
            self.pos.z,
            self.vel.x,
            self.vel.y,
            self.vel.z,
            self.heading,
            self.bank,
            self.airspeed,
        ] {
            fp.push_f64(v);
        }
        fp.push_u64(self.status as u64);
    }

    /// Avance d'un pas fixe `DT`. `air` est le vent local (vertical compris) évalué à la position courante.
    pub fn step(&mut self, c: &Controls, air: DVec3, ground: &dyn Ground) {
        if self.status != Status::Flying {
            self.roll_out();
            return;
        }
        let roll = c.roll.clamp(-1.0, 1.0);
        let pitch = c.pitch.clamp(-1.0, 1.0);
        let brake = c.airbrake.clamp(0.0, 1.0);

        // Inclinaison : suit la consigne (± 60°) avec une constante de temps de 0,6 s.
        let bank_cmd = roll * 60f64.to_radians();
        self.bank += (bank_cmd - self.bank) * (DT / 0.6).min(1.0);

        // Vitesse : consigne de V_STALL·1,15 (cabré) à 62 m/s (piqué), constante de temps 2 s.
        let v_slow = V_STALL * 1.15;
        let v_fast = 62.0;
        let v_cmd = if pitch >= 0.0 {
            // Neutre = vitesse de finesse max (≈ 29 m/s).
            let v_trim = 29.0;
            v_trim + (v_slow - v_trim) * pitch
        } else {
            let v_trim = 29.0;
            v_trim + (v_fast - v_trim) * (-pitch)
        };
        let v_new =
            (self.airspeed + (v_cmd - self.airspeed) * (DT / 2.0).min(1.0)).clamp(V_STALL, V_MAX);
        self.airspeed_rate = (v_new - self.airspeed) / DT;
        self.airspeed = v_new;

        // Virage coordonné : ψ' = −g·tanφ / V (inclinaison à droite → on tourne à droite → ψ diminue).
        let n = 1.0 / libm::cos(self.bank).max(0.2);
        self.heading -= G * libm::tan(self.bank) / self.airspeed * DT;

        // Vitesse verticale relative à l'air : chute polaire + échange énergie cinétique/potentielle.
        let sink = sink_rate(self.airspeed, n, brake);
        let vz_rel = -sink - self.airspeed * self.airspeed_rate / G;
        let (ch, sh) = (libm::cos(self.heading), libm::sin(self.heading));
        self.vel = DVec3::new(
            self.airspeed * ch + air.x,
            self.airspeed * sh + air.y,
            vz_rel + air.z,
        );
        self.air_w = air.z;
        self.pos += self.vel * DT;

        // Sol.
        let gh = ground.height(self.pos.x, self.pos.y);
        if self.pos.z <= gh {
            self.pos.z = gh;
            let sink_speed = -self.vel.z;
            self.status = if sink_speed > 5.0 || self.airspeed > 45.0 {
                Status::Crashed
            } else {
                Status::Landed
            };
            if self.status == Status::Crashed {
                self.vel = DVec3::ZERO;
            } else {
                self.vel.z = 0.0;
            }
        }
    }

    /// Roulage après l'atterrissage : décélération de 2 m/s², cap et position suivent le sol.
    fn roll_out(&mut self) {
        if self.status == Status::Landed {
            let v = self.vel.truncate().length();
            let v_new = (v - 2.0 * DT).max(0.0);
            if v > 1e-9 {
                let k = v_new / v;
                self.vel.x *= k;
                self.vel.y *= k;
            }
            self.pos.x += self.vel.x * DT;
            self.pos.y += self.vel.y * DT;
            self.airspeed = v_new;
            self.airspeed_rate = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Plat;
    impl Ground for Plat {
        fn height(&self, _x: f64, _y: f64) -> f64 {
            0.0
        }
    }

    fn courbe() -> impl Iterator<Item = f64> {
        (200..800).map(|i| i as f64 / 10.0) // 20,0 … 79,9 m/s
    }

    #[test]
    fn chute_mini_conforme() {
        let min = courbe()
            .map(|v| sink_rate(v, 1.0, 0.0))
            .fold(f64::MAX, f64::min);
        assert!((min - MIN_SINK).abs() < 0.03, "chute mini = {min}");
    }

    #[test]
    fn finesse_max_conforme() {
        let f = courbe()
            .map(|v| v / sink_rate(v, 1.0, 0.0))
            .fold(0.0, f64::max);
        assert!((f - BEST_GLIDE).abs() < 1.5, "finesse max = {f}");
    }

    #[test]
    fn la_chute_croit_avec_le_facteur_de_charge_et_les_aerofreins() {
        assert!(sink_rate(30.0, 1.5, 0.0) > sink_rate(30.0, 1.0, 0.0));
        assert!(sink_rate(30.0, 1.0, 1.0) > sink_rate(30.0, 1.0, 0.0) + 1.5);
    }

    #[test]
    fn virage_a_45_degres() {
        // Théorie : ψ' = g·tan(45°)/V ; à 30 m/s, un tour en 2π·V/g = 19,2 s.
        let mut g = Glider::airborne(DVec3::new(0.0, 0.0, 3_000.0), 0.0, 30.0);
        let c = Controls {
            roll: 45.0 / 60.0,
            pitch: 0.0,
            ..Default::default()
        };
        // Laisse l'inclinaison s'établir, puis mesure sur 10 s.
        for _ in 0..(4.0 / DT) as usize {
            g.step(&c, DVec3::ZERO, &Plat);
        }
        let (h0, v) = (g.heading, g.airspeed);
        for _ in 0..(10.0 / DT) as usize {
            g.step(&c, DVec3::ZERO, &Plat);
        }
        let mesure = (h0 - g.heading) / 10.0;
        let attendu = G * (45f64.to_radians()).tan() / v;
        assert!(
            (mesure - attendu).abs() / attendu < 0.03,
            "mesure {mesure} attendu {attendu}"
        );
    }

    #[test]
    fn plane_en_air_calme_la_finesse_est_celle_de_la_polaire() {
        let mut g = Glider::airborne(DVec3::new(0.0, 0.0, 1_000.0), 0.0, 29.0);
        // Laisse la vitesse se stabiliser, puis mesure sur 1 000 m de dénivelé.
        for _ in 0..(20.0 / DT) as usize {
            g.step(&Controls::default(), DVec3::ZERO, &Plat);
        }
        let (x0, z0) = (g.pos.x, g.pos.z);
        while g.pos.z > z0 - 500.0 && g.status == Status::Flying {
            g.step(&Controls::default(), DVec3::ZERO, &Plat);
        }
        let finesse = (g.pos.x - x0) / (z0 - g.pos.z);
        assert!(
            (finesse - BEST_GLIDE).abs() < 2.0,
            "finesse mesurée {finesse}"
        );
    }

    #[test]
    fn atterrissage_doux_puis_arret() {
        let mut g = Glider::airborne(DVec3::new(0.0, 0.0, 30.0), 0.0, 25.0);
        for _ in 0..(300.0 / DT) as usize {
            g.step(&Controls::default(), DVec3::ZERO, &Plat);
        }
        assert_eq!(g.status, Status::Landed);
        assert!(g.vel.length() < 1e-9);
    }

    #[test]
    fn crash_si_trop_vite_vers_le_sol() {
        let mut g = Glider::airborne(DVec3::new(0.0, 0.0, 20.0), 0.0, 60.0);
        let c = Controls {
            pitch: -1.0,
            ..Default::default()
        };
        let mut tours = 0;
        while g.status == Status::Flying && tours < 100_000 {
            g.step(&c, DVec3::ZERO, &Plat);
            tours += 1;
        }
        assert_eq!(g.status, Status::Crashed);
    }
}
