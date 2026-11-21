//! Turbulence atmosphérique : champ de vent aléatoire, **déterministe** et **échantillonnable en tout point et tout
//! instant** (aucun état), donc aussi sur chaque aile et à l'empennage, ce qui permet de faire rouler et tanguer le
//! planeur quand le gradient de vent le traverse.
//!
//! Méthode : représentation spectrale. Le champ est une somme de `MODES` ondes planes, de directions et de phases tirées
//! par hachage de la graine, avec des amplitudes qui suivent le spectre de **von Kármán** (la forme dont le spectre de
//! Dryden est l'approximation rationnelle). Chaque onde est transverse (vecteur d'onde ⟂ amplitude), donc le champ est
//! à divergence nulle comme l'air incompressible. L'hypothèse de Taylor (turbulence « figée » advectée par le vent
//! moyen) donne la dépendance au temps.
//!
//! État des chiffres : le spectre est celui de von Kármán ; l'échelle d'intégrale `L` et le profil d'intensité
//! σ_w²(z) = 1,8 w*² (z/zi)^(2/3) (1 − 0,8 z/zi)² (Lenschow et al., 1980, **de mémoire, NON VÉRIFIÉ à la source**)
//! sont des estimations de travail à caler sur des traces IGC et des mesures de couche limite.

use fg_base::{DVec3, hash_cell, unit};

/// Nombre d'ondes planes. Plus il y en a, plus le champ est isotrope et le spectre lisse.
const MODES: usize = 48;
/// Plus grande et plus petite longueur d'onde représentées (m).
const LAMBDA_MAX: f64 = 4_000.0;
const LAMBDA_MIN: f64 = 6.0;

#[derive(Clone, Copy, Debug)]
struct Mode {
    k: DVec3,
    amp: DVec3,
    phase: f64,
}

#[derive(Clone, Debug)]
pub struct Turbulence {
    modes: Vec<Mode>,
    /// Échelle d'intégrale (m) du spectre de von Kármán.
    pub length: f64,
}

/// Densité spectrale d'énergie de von Kármán, à une constante près : (kL)⁴ / (1 + (kL)²)^(17/6).
fn von_karman(k: f64, l: f64) -> f64 {
    let x = (k * l) * (k * l);
    x * x / libm::pow(1.0 + x, 17.0 / 6.0)
}

impl Turbulence {
    /// Champ d'écart type 1 m/s par composante, d'échelle d'intégrale `length`. L'intensité réelle est donnée à
    /// l'échantillonnage (voir [`Turbulence::sample`]).
    pub fn new(seed: u64, length: f64) -> Self {
        // Nombres d'onde espacés en progression géométrique ; poids = E(k)·Δk (Δk ∝ k pour un espacement géométrique).
        let (k_min, k_max) = (
            std::f64::consts::TAU / LAMBDA_MAX,
            std::f64::consts::TAU / LAMBDA_MIN,
        );
        let ratio = libm::pow(k_max / k_min, 1.0 / (MODES as f64 - 1.0));
        let ks: Vec<f64> = (0..MODES)
            .map(|i| k_min * libm::pow(ratio, i as f64))
            .collect();
        let weights: Vec<f64> = ks.iter().map(|&k| von_karman(k, length) * k).collect();
        let total: f64 = weights.iter().sum();

        let modes = ks
            .iter()
            .zip(&weights)
            .enumerate()
            .map(|(i, (&k, &w))| {
                let u = |n: i64| unit(hash_cell(seed ^ 0x7B_u64, i as i64, n, 0x51));
                // Direction uniforme sur la sphère.
                let cos_t = 2.0 * u(0) - 1.0;
                let sin_t = (1.0 - cos_t * cos_t).max(0.0).sqrt();
                let az = std::f64::consts::TAU * u(1);
                let khat = DVec3::new(sin_t * libm::cos(az), sin_t * libm::sin(az), cos_t);
                // Polarisation transverse : un vecteur aléatoire privé de sa composante le long de k.
                let r = DVec3::new(2.0 * u(2) - 1.0, 2.0 * u(3) - 1.0, 2.0 * u(4) - 1.0);
                let mut e = r - khat * r.dot(khat);
                if e.length_squared() < 1e-12 {
                    e = khat.any_orthogonal_vector();
                }
                let e = e.normalize();
                // Variance totale d'une somme de cosinus : Σ A²/2 = 3σ² (σ = 1 par composante) ⇒ A² = 6 w.
                let a = (6.0 * w / total).sqrt();
                Mode {
                    k: khat * k,
                    amp: e * a,
                    phase: std::f64::consts::TAU * u(5),
                }
            })
            .collect();
        Self { modes, length }
    }

    /// Vent de turbulence (m/s) en `pos` à l'instant `t`, pour une intensité `sigma` (écart type par composante, m/s).
    /// `advect` est la vitesse d'advection du champ (vent moyen) : le champ dérive avec lui.
    pub fn sample(&self, pos: DVec3, t: f64, advect: DVec3, sigma: f64) -> DVec3 {
        if sigma <= 0.0 {
            return DVec3::ZERO;
        }
        let r = pos - advect * t;
        let mut v = DVec3::ZERO;
        for m in &self.modes {
            v += m.amp * libm::cos(m.k.dot(r) + m.phase);
        }
        v * sigma
    }
}

/// Écart type de la vitesse verticale (m/s) dans la couche convective à la hauteur `z` au-dessus du sol, pour une
/// vitesse convective `wstar` et une hauteur de couche `zi` : Lenschow et al. (1980), de mémoire, NON VÉRIFIÉ.
pub fn sigma_w(wstar: f64, z: f64, zi: f64) -> f64 {
    if wstar <= 0.0 || zi <= 0.0 || z <= 0.0 {
        return 0.0;
    }
    let s = (z / zi).clamp(0.0, 1.2);
    let f = 1.8 * libm::pow(s, 2.0 / 3.0) * (1.0 - 0.8 * s.min(1.0)).powi(2);
    wstar * f.sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moyenne_et_variance(t: &Turbulence, n: usize, pas: f64) -> (DVec3, DVec3) {
        let mut somme = DVec3::ZERO;
        let mut carres = DVec3::ZERO;
        for i in 0..n {
            // Échantillons répartis sur une grande boîte, bien au-delà de l'échelle d'intégrale.
            let p = DVec3::new(
                (i % 40) as f64 * pas,
                ((i / 40) % 40) as f64 * pas,
                (i / 1600) as f64 * pas,
            );
            let v = t.sample(p, 0.0, DVec3::ZERO, 1.0);
            somme += v;
            carres += v * v;
        }
        let m = somme / n as f64;
        (m, carres / n as f64 - m * m)
    }

    #[test]
    fn deterministe_et_sans_etat() {
        let a = Turbulence::new(3, 500.0);
        let b = Turbulence::new(3, 500.0);
        let p = DVec3::new(123.4, -56.7, 890.1);
        assert_eq!(
            a.sample(p, 12.5, DVec3::new(3.0, 1.0, 0.0), 1.0)
                .to_array()
                .map(f64::to_bits),
            b.sample(p, 12.5, DVec3::new(3.0, 1.0, 0.0), 1.0)
                .to_array()
                .map(f64::to_bits)
        );
        assert_ne!(
            a.sample(p, 0.0, DVec3::ZERO, 1.0),
            Turbulence::new(4, 500.0).sample(p, 0.0, DVec3::ZERO, 1.0)
        );
        assert_eq!(
            a.sample(p, 0.0, DVec3::ZERO, 0.0),
            DVec3::ZERO,
            "intensité nulle = air calme"
        );
    }

    #[test]
    fn variance_unitaire_par_composante_et_moyenne_nulle() {
        // Moyenne sur plusieurs graines : l'écart type par composante vaut ≈ 1 (à 20 % près avec 48 ondes).
        let mut var = DVec3::ZERO;
        let mut moy = DVec3::ZERO;
        let graines = 12u64;
        for s in 0..graines {
            let (m, v) = moyenne_et_variance(&Turbulence::new(s, 500.0), 4_000, 337.0);
            var += v / graines as f64;
            moy += m / graines as f64;
        }
        for (nom, v) in [("x", var.x), ("y", var.y), ("z", var.z)] {
            assert!((0.7..1.35).contains(&v), "variance {nom} = {v}");
        }
        assert!(moy.length() < 0.25, "moyenne {moy:?}");
    }

    #[test]
    fn le_champ_est_a_divergence_nulle() {
        // Chaque onde est transverse : la divergence mesurée par différences finies est ≈ 0 devant la norme du gradient.
        let t = Turbulence::new(7, 500.0);
        let h = 0.05;
        let mut max_div: f64 = 0.0;
        let mut max_grad: f64 = 0.0;
        for i in 0..200 {
            let p = DVec3::new(i as f64 * 41.0, i as f64 * 17.0 % 900.0, 300.0 + i as f64);
            let d = |axe: DVec3| {
                (t.sample(p + axe * h, 0.0, DVec3::ZERO, 1.0)
                    - t.sample(p - axe * h, 0.0, DVec3::ZERO, 1.0))
                    / (2.0 * h)
            };
            let (dx, dy, dz) = (d(DVec3::X), d(DVec3::Y), d(DVec3::Z));
            max_div = max_div.max((dx.x + dy.y + dz.z).abs());
            max_grad = max_grad.max(dx.length());
        }
        assert!(
            max_div < 1e-3 * max_grad.max(1e-9) + 1e-6,
            "divergence {max_div}, gradient {max_grad}"
        );
    }

    #[test]
    fn correlation_spatiale_forte_de_pres_faible_de_loin() {
        let t = Turbulence::new(11, 500.0);
        let (mut proche, mut loin, mut var) = (0.0, 0.0, 0.0);
        let n = 3_000;
        for i in 0..n {
            let p = DVec3::new(i as f64 * 53.0, (i as f64 * 29.0) % 2_000.0, 500.0);
            let a = t.sample(p, 0.0, DVec3::ZERO, 1.0).z;
            proche += a * t.sample(p + DVec3::X * 2.0, 0.0, DVec3::ZERO, 1.0).z;
            loin += a * t.sample(p + DVec3::X * 20_000.0, 0.0, DVec3::ZERO, 1.0).z;
            var += a * a;
        }
        assert!(proche / var > 0.95, "corrélation à 2 m : {}", proche / var);
        assert!(
            (loin / var).abs() < 0.35,
            "corrélation à 20 km : {}",
            loin / var
        );
    }

    #[test]
    fn la_fonction_de_structure_suit_la_loi_des_deux_tiers() {
        // Dans la zone inertielle, D(r) = <(u(x+r) − u(x))²> ∝ r^(2/3) (Kolmogorov) : D(80)/D(10) ≈ 8^(2/3) = 4.
        let (mut d10, mut d80) = (0.0, 0.0);
        let mut n = 0.0;
        for s in 0..10u64 {
            let t = Turbulence::new(100 + s, 3_000.0);
            for i in 0..1_500 {
                let p = DVec3::new(i as f64 * 61.0, (i as f64 * 37.0) % 3_000.0, 400.0);
                let u = t.sample(p, 0.0, DVec3::ZERO, 1.0).z;
                d10 += (t.sample(p + DVec3::X * 10.0, 0.0, DVec3::ZERO, 1.0).z - u).powi(2);
                d80 += (t.sample(p + DVec3::X * 80.0, 0.0, DVec3::ZERO, 1.0).z - u).powi(2);
                n += 1.0;
            }
        }
        let rapport = (d80 / n) / (d10 / n);
        assert!(
            (2.5..6.5).contains(&rapport),
            "D(80)/D(10) = {rapport}, attendu ≈ 4"
        );
    }

    #[test]
    fn le_champ_derive_avec_le_vent() {
        let t = Turbulence::new(5, 500.0);
        let vent = DVec3::new(6.0, 2.0, 0.0);
        let p0 = DVec3::new(100.0, 50.0, 700.0);
        // Ce qui est en p0 à t = 0 est en p0 + vent·dt à t = dt.
        let dt = 40.0;
        let a = t.sample(p0, 0.0, vent, 1.0);
        let b = t.sample(p0 + vent * dt, dt, vent, 1.0);
        assert!((a - b).length() < 1e-9, "{a:?} {b:?}");
    }

    #[test]
    fn profil_d_intensite_de_lenschow() {
        // σ_w maximal à mi-couche (≈ 0,6 w*), nul au sol et en haut de la couche.
        let (w, zi) = (2.0, 1_800.0);
        assert_eq!(sigma_w(w, 0.0, zi), 0.0);
        let milieu = sigma_w(w, 0.4 * zi, zi);
        assert!(
            (milieu / w - 0.6).abs() < 0.1,
            "σ_w/w* à 0,4 zi = {}",
            milieu / w
        );
        assert!(
            sigma_w(w, 0.98 * zi, zi) < sigma_w(w, 0.5 * zi, zi),
            "décroît vers le sommet"
        );
        assert_eq!(sigma_w(0.0, 500.0, zi), 0.0, "air calme sans turbulence");
    }
}
