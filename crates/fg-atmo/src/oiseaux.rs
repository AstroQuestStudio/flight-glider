//! Buses qui spiralent dans les ascendances : l'indice que tout vélivole guette. Les positions se calculent à partir des
//! thermiques et de l'heure, sans état : le rendu, l'instructeur et deux joueurs du même vol voient les mêmes oiseaux.
//!
//! La part des thermiques habités, la taille des groupes, les rayons et les vitesses sont réglés à l'œil (NON VÉRIFIÉ).

use std::f64::consts::{PI, TAU};

use crate::Atmosphere;

/// Montée de référence (m/s) sous laquelle un thermique n'attire pas d'oiseaux.
const FORCE_MIN: f64 = 1.0;
/// Vitesse d'une buse en spirale (m/s).
const VITESSE: f64 = 10.0;

/// Une buse en vol : position, attitude et battement des ailes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Buse {
    /// Position dans le plan (m : est, nord) et hauteur sur le sol (m).
    pub x: f64,
    pub y: f64,
    pub agl: f64,
    /// Cap (rad, 0 = est, sens trigonométrique) et inclinaison (rad, positive = aile droite basse).
    pub cap: f64,
    pub roulis: f64,
    /// Angle des ailes au-dessus de l'horizontale (rad).
    pub aile: f64,
    /// Thermique qui porte le groupe.
    pub groupe: u64,
}

/// Tirage stable propre à un thermique (et à un rang dans le groupe).
fn tirage(id: u64, rang: u64) -> f64 {
    let mut h = id ^ rang.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((h ^ (h >> 31)) >> 40) as f64 / (1u64 << 24) as f64
}

impl Atmosphere {
    /// Les buses dont le thermique est centré dans le rectangle `(xmin, ymin, xmax, ymax)` à l'instant `t`.
    pub fn buses_in(&self, rect: (f64, f64, f64, f64), t: f64) -> Vec<Buse> {
        let mut buses = Vec::new();
        let plafond = 0.75 * self.cond.zi;
        if plafond < 100.0 {
            return buses;
        }
        self.for_each_thermal(rect, t, |th| {
            let dedans = th.x >= rect.0 && th.x <= rect.2 && th.y >= rect.1 && th.y <= rect.3;
            // Un thermique assez fort sur trois porte des oiseaux, et seulement pendant qu'il donne.
            if !dedans || th.strength < FORCE_MIN || th.envelope < 0.35 || tirage(th.id, 1) > 0.35 {
                return;
            }
            let nombre = 1 + (tirage(th.id, 2) * 3.0) as u64;
            let sens = if tirage(th.id, 3) < 0.5 { 1.0 } else { -1.0 };
            for k in 0..nombre {
                let u = |n: u64| tirage(th.id, 10 + 8 * k + n);
                let rayon = 18.0 + 20.0 * u(0);
                let phase = TAU * u(1) + sens * VITESSE / rayon * t;
                // Ils montent avec l'âge du thermique, chacun à son étage.
                let agl = (70.0 + 60.0 * k as f64 + 80.0 * u(2) + 0.9 * th.age)
                    .min(plafond - 20.0 * u(3));
                // Vol plané, avec de temps en temps quelques coups d'ailes.
                let cycle = (t / 14.0 + u(4)).fract();
                let aile = if cycle < 0.1 {
                    0.45 * (TAU * 3.0 * t).sin()
                } else {
                    // Ailes relevées en V léger.
                    0.12
                };
                // Elles spiralent autour de l'axe, penché par le vent à leur hauteur.
                let (ax, ay) = self.axe_thermique(th.strength, agl);
                buses.push(Buse {
                    x: th.x + ax + rayon * phase.cos(),
                    y: th.y + ay + rayon * phase.sin(),
                    agl,
                    cap: phase + sens * PI / 2.0,
                    roulis: -sens * (VITESSE * VITESSE / (rayon * 9.81)).atan(),
                    aile,
                    groupe: th.id,
                });
            }
        });
        buses
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Conditions;

    const RECT: (f64, f64, f64, f64) = (-8_000.0, -8_000.0, 8_000.0, 8_000.0);

    #[test]
    fn des_buses_tournent_dans_une_belle_journee_et_pas_dans_l_air_calme() {
        let jour = Atmosphere::new(7, Conditions::belle_journee());
        let buses = jour.buses_in(RECT, 1_800.0);
        assert!(!buses.is_empty());
        assert!(buses.iter().all(|b| b.agl > 30.0 && b.agl < jour.cond.zi));
        let calme = Atmosphere::new(7, Conditions::air_calme());
        assert!(calme.buses_in(RECT, 1_800.0).is_empty());
    }

    #[test]
    fn une_buse_avance_dans_le_sens_de_son_cap_et_penche_vers_le_centre() {
        let atm = Atmosphere::new(7, Conditions::belle_journee());
        let (t, dt) = (1_800.0, 0.05);
        let avant = atm.buses_in(RECT, t);
        let apres = atm.buses_in(RECT, t + dt);
        let a = avant[0];
        let b = apres.iter().find(|b| b.groupe == a.groupe).unwrap();
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        // Le thermique dérive aussi : la part de l'orbite domine.
        assert!(dx * a.cap.cos() + dy * a.cap.sin() > 0.5 * VITESSE * dt);
        // Virage à gauche (cap croissant) : aile gauche basse, roulis négatif.
        let tourne = (b.cap - a.cap + PI).rem_euclid(TAU) - PI;
        assert!(tourne * a.roulis < 0.0);
    }
}
