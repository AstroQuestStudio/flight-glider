//! Tourbillons de poussière : au ras d'un sol nu et surchauffé, ils trahissent le départ d'une ascendance. Comme les buses,
//! leurs positions se calculent à partir des thermiques et de l'heure, sans état.
//!
//! Tailles d'après Balme et Greeley 2006, « Dust devils on Earth and Mars », Reviews of Geophysics 44, RG3003
//! (doi:10.1029/2005RG000188) : diamètre moyen 7 m, petits en majorité ; 12 % de moins de 3 m de haut, 50 % de 3 à 50 m,
//! 33 % de 50 à 300 m, 8 % au-delà ; la plupart ne durent que quelques minutes, sans sens de rotation préféré. La fréquence,
//! les seuils météo et la place au sol sont réglés à l'œil (NON VÉRIFIÉ).

use std::f64::consts::PI;

use crate::Atmosphere;

/// Montée de référence (m/s) sous laquelle un thermique ne soulève rien.
const FORCE_MIN: f64 = 1.8;
/// Créneau d'un tourbillon (s) : il y vit une fois sur trois, pas tout le créneau.
const CRENEAU: f64 = 240.0;

/// Un tourbillon de poussière posé au sol.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Poussiere {
    /// Position du pied (m : est, nord).
    pub x: f64,
    pub y: f64,
    /// Diamètre de la colonne et hauteur visible (m).
    pub diametre: f64,
    pub hauteur: f64,
    /// Densité 0 → 1 → 0 sur sa vie.
    pub force: f64,
    /// Sens de rotation : +1 direct (vu d'en haut), −1 rétrograde.
    pub sens: f64,
    pub id: u64,
}

fn tirage(id: u64, rang: u64) -> f64 {
    let mut h = id ^ rang.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((h ^ (h >> 31)) >> 40) as f64 / (1u64 << 24) as f64
}

/// La hauteur tirée selon la répartition observée (`u` uniforme dans 0..1).
fn hauteur(u: f64) -> f64 {
    let entre = |a: f64, b: f64, part: f64| a + (b - a) * part;
    if u < 0.12 {
        entre(1.5, 3.0, u / 0.12)
    } else if u < 0.62 {
        entre(3.0, 50.0, (u - 0.12) / 0.5)
    } else if u < 0.92 {
        entre(50.0, 300.0, (u - 0.62) / 0.3)
    } else {
        entre(300.0, 600.0, (u - 0.92) / 0.08)
    }
}

impl Atmosphere {
    /// Les tourbillons visibles dans le rectangle `(xmin, ymin, xmax, ymax)` à l'instant `t`.
    pub fn poussieres_in(&self, rect: (f64, f64, f64, f64), t: f64) -> Vec<Poussiere> {
        let mut out = Vec::new();
        // Il faut un sol sec et chaud.
        if self.cond.ciel.t_sol < 20.0 || self.cond.ciel.humidite > 0.5 {
            return out;
        }
        let (wx, wy) = self.cond.wind;
        self.for_each_thermal(rect, t, |th| {
            if th.strength < FORCE_MIN || th.envelope < 0.2 {
                return;
            }
            let decalage = tirage(th.id, 30) * CRENEAU;
            let creneau = ((t + decalage) / CRENEAU).floor();
            let k = creneau as i64 as u64;
            let u = |n: u64| tirage(th.id ^ k.wrapping_mul(0xD6E8_FEB8_6659_FD93), 31 + n);
            if u(0) > 0.33 {
                return;
            }
            let duree = 60.0 + 180.0 * u(1);
            let age = t + decalage - creneau * CRENEAU;
            if age >= duree {
                return;
            }
            // Parti près du cœur du thermique, il file avec le vent au sol.
            let glisse = age - 0.5 * duree;
            // La source est au pied de l'axe, au vent du centre quand il penche.
            let (ax, ay) = self.axe_thermique(th.strength, 0.0);
            let x = th.x + ax + 120.0 * (u(2) - 0.5) + wx * glisse;
            let y = th.y + ay + 120.0 * (u(3) - 0.5) + wy * glisse;
            // Terrain découvert seulement : la forêt, le village et l'eau s'écartent du facteur 1.
            if let Some(sol) = &self.surface
                && !(0.98..=1.03).contains(&sol.chauffe(x, y))
            {
                return;
            }
            let petit = u(4);
            out.push(Poussiere {
                x,
                y,
                diametre: 2.0 + 20.0 * petit * petit * petit,
                hauteur: hauteur(u(5)),
                force: (PI * age / duree).sin().sqrt(),
                sens: if u(6) < 0.5 { 1.0 } else { -1.0 },
                id: th.id ^ k,
            });
        });
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Conditions;

    const RECT: (f64, f64, f64, f64) = (-10_000.0, -10_000.0, 10_000.0, 10_000.0);

    fn compte(atmo: &Atmosphere) -> usize {
        (0..20)
            .map(|i| {
                atmo.poussieres_in(RECT, 3_600.0 + 97.0 * f64::from(i))
                    .len()
            })
            .sum()
    }

    #[test]
    fn les_tourbillons_demandent_un_jour_sec_et_chaud() {
        let mut jour = Conditions::belle_journee();
        jour.wstar = 2.5;
        assert!(compte(&Atmosphere::new(7, jour)) > 20);
        let mut humide = jour;
        humide.ciel.humidite = 0.8;
        assert_eq!(compte(&Atmosphere::new(7, humide)), 0);
        let mut frais = jour;
        frais.ciel.t_sol = 12.0;
        assert_eq!(compte(&Atmosphere::new(7, frais)), 0);
    }

    #[test]
    fn ils_restent_petits_et_reproductibles() {
        let mut jour = Conditions::belle_journee();
        jour.wstar = 2.5;
        let atmo = Atmosphere::new(7, jour);
        let a = atmo.poussieres_in(RECT, 4_000.0);
        assert_eq!(a, atmo.poussieres_in(RECT, 4_000.0));
        for p in &a {
            assert!((2.0..=22.0).contains(&p.diametre) && (1.5..=600.0).contains(&p.hauteur));
            assert!((0.0..=1.0).contains(&p.force) && p.sens.abs() == 1.0);
        }
        for (u, attendu) in [(0.0, 1.5), (0.62, 50.0), (1.0, 600.0)] {
            assert!((hauteur(u) - attendu).abs() < 1e-9, "{u} {}", hauteur(u));
        }
    }
}
