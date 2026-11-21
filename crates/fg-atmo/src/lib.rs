//! Atmosphère : `air(position, temps) → vent 3D`.
//!
//! Les thermiques sont tirés **sans état** depuis (graine, cellule, créneau) : on peut interroger n'importe quel
//! point à n'importe quel instant, dans n'importe quel ordre, et on retrouve la même réponse (ADR 0004 §2.5).
//!
//! État des chiffres : le profil vertical vient d'Allen (2006) tel que cité dans `docs/recherche/08` §4.1 (non relu à la
//! source ici). La forme horizontale (gaussienne + anneau de compensation), l'amplitude de cœur (1,3 w*) et
//! l'espacement des cellules (1,5 zi) sont des **hypothèses** de ce premier jet, à caler sur des traces IGC (Q4).

use fg_base::{DVec3, Ground, hash_cell, unit};

/// Durée d'un créneau de naissance (s) et durée de vie maximale d'un thermique (s).
const SLOT: f64 = 600.0;
const MAX_LIFE: f64 = 1_500.0;

/// Conditions du jour. Valeurs d'essai ; la table de climat par zone (ERA5) les remplacera.
#[derive(Clone, Copy, Debug)]
pub struct Conditions {
    /// Hauteur de la couche convective (m au-dessus du sol).
    pub zi: f64,
    /// Vitesse convective w* (m/s).
    pub wstar: f64,
    /// Vent moyen à 10 m (m/s), composantes est, nord.
    pub wind: (f64, f64),
    /// Part des cellules qui produisent un thermique (0..1), liée au potentiel de déclenchement.
    pub trigger: f64,
}

impl Conditions {
    /// Belle journée d'été de plaine, thermiques à 2 m/s environ.
    pub fn belle_journee() -> Self {
        Self {
            zi: 1_800.0,
            wstar: 2.0,
            wind: (3.0, 1.0),
            trigger: 0.75,
        }
    }
    /// Air calme, sans thermique ni vent : sert aux tests de polaire.
    pub fn air_calme() -> Self {
        Self {
            zi: 1_000.0,
            wstar: 0.0,
            wind: (0.0, 0.0),
            trigger: 0.0,
        }
    }
}

/// Air en un point.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Air {
    /// Vent total (m/s) : horizontal + vertical (z > 0 = ascendance).
    pub wind: DVec3,
    /// Part thermique de l'ascendance (m/s), pour l'affichage et la mise au point.
    pub thermal_w: f64,
    /// Part de pente (m/s).
    pub slope_w: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Atmosphere {
    pub seed: u64,
    pub cond: Conditions,
}

/// Profil vertical d'Allen (2006) normalisé à 1 au maximum : (s)^(1/3) · (1 − 1,1 s) / 0,4576, s = z/zi.
fn allen_profile(s: f64) -> f64 {
    if s <= 0.0 || s >= 1.1 {
        return 0.0;
    }
    libm::cbrt(s) * (1.0 - 1.1 * s) / 0.4576
}

/// Rayon du thermique à la hauteur relative s (Allen 2006, cité en `08` §4.1).
fn allen_radius(s: f64, zi: f64) -> f64 {
    let s = s.clamp(0.02, 1.0);
    (0.102 * libm::cbrt(s) * (1.0 - 0.25 * s) * zi).max(10.0)
}

impl Atmosphere {
    pub fn new(seed: u64, cond: Conditions) -> Self {
        Self { seed, cond }
    }

    /// Vent horizontal moyen à la hauteur `agl` : cisaillement linéaire simple (+50 % à 3 000 m).
    pub fn mean_wind(&self, agl: f64) -> (f64, f64) {
        let f = 1.0 + 0.5 * (agl / 3_000.0).clamp(0.0, 1.5);
        (self.cond.wind.0 * f, self.cond.wind.1 * f)
    }

    /// Air au point `pos` (z = altitude absolue) à l'instant `t` (s depuis le début du scénario).
    pub fn air(&self, pos: DVec3, t: f64, ground: &dyn Ground) -> Air {
        let gh = ground.height(pos.x, pos.y);
        let agl = pos.z - gh;
        let (wx, wy) = self.mean_wind(agl.max(0.0));

        let thermal_w = self.thermal_w(pos.x, pos.y, agl, t);

        // Portance de pente : composante du vent normale au relief, qui décroît avec la hauteur sol.
        let (gx, gy) = ground.gradient(pos.x, pos.y, 25.0);
        let slope_w = if agl > 0.0 {
            (wx * gx + wy * gy) * libm::exp(-agl / 250.0)
        } else {
            0.0
        };

        Air {
            wind: DVec3::new(wx, wy, thermal_w + slope_w),
            thermal_w,
            slope_w,
        }
    }

    fn thermal_w(&self, x: f64, y: f64, agl: f64, t: f64) -> f64 {
        let c = &self.cond;
        if c.wstar <= 0.0 || c.trigger <= 0.0 || agl <= 0.0 || agl >= 1.1 * c.zi {
            return 0.0;
        }
        let s = agl / c.zi;
        let prof = allen_profile(s);
        if prof <= 0.0 {
            return 0.0;
        }
        let r = allen_radius(s, c.zi);
        let cell = 1.5 * c.zi;
        let (cx0, cy0) = ((x / cell).floor() as i64, (y / cell).floor() as i64);
        let slot_now = (t / SLOT).floor() as i64;
        let slots_back = (MAX_LIFE / SLOT).ceil() as i64;
        let (wx, wy) = self.mean_wind(0.5 * c.zi);
        let mut w = 0.0;

        for cy in cy0 - 1..=cy0 + 1 {
            for cx in cx0 - 1..=cx0 + 1 {
                for slot in slot_now - slots_back..=slot_now {
                    let h = hash_cell(self.seed, cx, cy, slot);
                    if unit(h) > c.trigger {
                        continue;
                    }
                    let h2 = fg_base::splitmix64(h);
                    let birth = (slot as f64 + unit(h2)) * SLOT;
                    let h3 = fg_base::splitmix64(h2);
                    let life = 600.0 + (MAX_LIFE - 600.0) * unit(h3);
                    let age = t - birth;
                    if !(0.0..life).contains(&age) {
                        continue;
                    }
                    let h4 = fg_base::splitmix64(h3);
                    let h5 = fg_base::splitmix64(h4);
                    let ox = (cx as f64 + unit(h4)) * cell;
                    let oy = (cy as f64 + unit(h5)) * cell;
                    // Le thermique dérive avec le vent moyen de la couche, à 80 % de sa vitesse.
                    let (px, py) = (ox + 0.8 * wx * age, oy + 0.8 * wy * age);
                    let a = age / life;
                    let envelope = 4.0 * a * (1.0 - a); // 0 → 1 → 0
                    let strength = c.wstar * (0.7 + 0.8 * unit(fg_base::splitmix64(h5)));
                    let d2 = (x - px) * (x - px) + (y - py) * (y - py);
                    let q = d2 / (r * r);
                    // Cœur gaussien moins anneau de compensation (intégrale nulle : coefficient 1/k² pour k = 2).
                    let shape = libm::exp(-q) - 0.25 * libm::exp(-q / 4.0);
                    w += strength * 1.3 * envelope * prof * shape;
                }
            }
        }
        w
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

    #[test]
    fn profil_vertical_normalise() {
        let max = (1..1000)
            .map(|i| allen_profile(i as f64 / 1000.0))
            .fold(0.0, f64::max);
        assert!((max - 1.0).abs() < 0.01, "max={max}");
        assert_eq!(allen_profile(0.0), 0.0);
        assert_eq!(allen_profile(1.2), 0.0);
    }

    #[test]
    fn sans_etat_meme_reponse_dans_tout_ordre() {
        let atm = Atmosphere::new(5, Conditions::belle_journee());
        let pts: Vec<(DVec3, f64)> = (0..200)
            .map(|i| {
                (
                    DVec3::new(
                        i as f64 * 311.0 % 20_000.0,
                        i as f64 * 197.0 % 20_000.0,
                        600.0 + i as f64,
                    ),
                    900.0 + i as f64 * 13.0,
                )
            })
            .collect();
        let a: Vec<Air> = pts.iter().map(|&(p, t)| atm.air(p, t, &Plat)).collect();
        let b: Vec<Air> = pts
            .iter()
            .rev()
            .map(|&(p, t)| atm.air(p, t, &Plat))
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        assert_eq!(a, b);
    }

    #[test]
    fn air_calme_sans_ascendance() {
        let atm = Atmosphere::new(5, Conditions::air_calme());
        let air = atm.air(DVec3::new(100.0, 100.0, 800.0), 1000.0, &Plat);
        assert_eq!(air.wind, DVec3::ZERO);
    }

    #[test]
    fn il_existe_des_ascendances_et_des_descendances_plausibles() {
        let atm = Atmosphere::new(11, Conditions::belle_journee());
        let (mut wmax, mut wmin, mut montants) = (f64::MIN, f64::MAX, 0usize);
        let n = 60_000;
        for i in 0..n {
            let p = DVec3::new((i % 300) as f64 * 100.0, (i / 300) as f64 * 100.0, 700.0);
            let w = atm.air(p, 3_600.0, &Plat).thermal_w;
            wmax = wmax.max(w);
            wmin = wmin.min(w);
            if w > 0.5 {
                montants += 1;
            }
        }
        // Hypothèses de ce premier jet : cœur de 1 à 4 m/s, descendances faibles, ascendances rares (< 20 % de la surface).
        assert!((1.0..5.0).contains(&wmax), "wmax={wmax}");
        assert!(wmin > -1.5, "wmin={wmin}");
        let part = montants as f64 / n as f64;
        assert!((0.005..0.20).contains(&part), "part montante={part}");
    }

    #[test]
    fn ascendance_nulle_hors_couche_et_a_t_zero_sans_naissance_ancienne() {
        let atm = Atmosphere::new(11, Conditions::belle_journee());
        assert_eq!(atm.thermal_w(0.0, 0.0, 2_500.0, 3_600.0), 0.0);
        assert_eq!(atm.thermal_w(0.0, 0.0, -5.0, 3_600.0), 0.0);
    }

    #[test]
    fn pente_au_vent_monte_sous_le_vent_descend() {
        struct Crete;
        impl Ground for Crete {
            // Pente de 20 % montant vers l'est.
            fn height(&self, x: f64, _y: f64) -> f64 {
                0.2 * x
            }
        }
        let atm = Atmosphere::new(
            1,
            Conditions {
                wstar: 0.0,
                trigger: 0.0,
                wind: (8.0, 0.0),
                ..Conditions::air_calme()
            },
        );
        let p = DVec3::new(1_000.0, 0.0, 0.2 * 1_000.0 + 80.0);
        let au_vent = atm.air(p, 0.0, &Crete);
        assert!(au_vent.slope_w > 0.5, "{}", au_vent.slope_w);
        struct Dos;
        impl Ground for Dos {
            fn height(&self, x: f64, _y: f64) -> f64 {
                -0.2 * x
            }
        }
        let sous_le_vent = atm.air(DVec3::new(1_000.0, 0.0, -200.0 + 80.0), 0.0, &Dos);
        assert!(sous_le_vent.slope_w < -0.5);
    }
}
