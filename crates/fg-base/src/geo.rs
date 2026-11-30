//! Géodésie : Lambert-93 (EPSG:2154) et atmosphère standard (ADR 0003 §2.1, §2.2).
//!
//! Lambert-93 = projection conique conforme à deux parallèles sécants, ellipsoïde GRS80 (RGF93).
//! Paramètres officiels : parallèles 44° et 49°, origine 46,5° N / 3° E, X0 = 700 000 m, Y0 = 6 600 000 m
//! (source : définition EPSG:2154, formules de la note technique IGN NTG_71). Les formules sont celles de la
//! projection conique conforme de Lambert, cas à deux parallèles, avec fonctions de `libm` (déterminisme).

use libm::{atan, atan2, cos, log, pow, sin, sqrt, tan};
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};

const A: f64 = 6_378_137.0;
const INV_F: f64 = 298.257_222_101;
const LAT1: f64 = 44.0;
const LAT2: f64 = 49.0;
const LAT0: f64 = 46.5;
const LON0: f64 = 3.0;
const X0: f64 = 700_000.0;
const Y0: f64 = 6_600_000.0;

/// Constantes dérivées de la projection.
#[derive(Clone, Copy, Debug)]
pub struct Lambert93 {
    e: f64,
    n: f64,
    af: f64,
    rho0: f64,
}

fn t_of(phi: f64, e: f64) -> f64 {
    let es = e * sin(phi);
    tan(FRAC_PI_4 - phi / 2.0) / pow((1.0 - es) / (1.0 + es), e / 2.0)
}

fn m_of(phi: f64, e: f64) -> f64 {
    let s = sin(phi);
    cos(phi) / sqrt(1.0 - e * e * s * s)
}

impl Default for Lambert93 {
    fn default() -> Self {
        Self::new()
    }
}

impl Lambert93 {
    pub fn new() -> Self {
        let f = 1.0 / INV_F;
        let e = sqrt(2.0 * f - f * f);
        let (p1, p2, p0) = (LAT1.to_radians(), LAT2.to_radians(), LAT0.to_radians());
        let (m1, m2) = (m_of(p1, e), m_of(p2, e));
        let (t1, t2, t0) = (t_of(p1, e), t_of(p2, e), t_of(p0, e));
        let n = (log(m1) - log(m2)) / (log(t1) - log(t2));
        let big_f = m1 / (n * pow(t1, n));
        let af = A * big_f;
        let rho0 = af * pow(t0, n);
        Self { e, n, af, rho0 }
    }

    /// (longitude°, latitude°) WGS84/RGF93 → (X, Y) Lambert-93 en mètres.
    pub fn forward(&self, lon_deg: f64, lat_deg: f64) -> (f64, f64) {
        let phi = lat_deg.to_radians();
        let rho = self.af * pow(t_of(phi, self.e), self.n);
        let theta = self.n * (lon_deg - LON0).to_radians();
        (X0 + rho * sin(theta), Y0 + self.rho0 - rho * cos(theta))
    }

    /// (X, Y) Lambert-93 → (longitude°, latitude°).
    pub fn inverse(&self, x: f64, y: f64) -> (f64, f64) {
        let dx = x - X0;
        let dy = self.rho0 - (y - Y0);
        let rho = sqrt(dx * dx + dy * dy) * self.n.signum();
        let theta = atan2(dx * self.n.signum(), dy * self.n.signum());
        let t = pow(rho / self.af, 1.0 / self.n);
        let mut phi = FRAC_PI_2 - 2.0 * atan(t);
        for _ in 0..12 {
            let es = self.e * sin(phi);
            let next = FRAC_PI_2 - 2.0 * atan(t * pow((1.0 - es) / (1.0 + es), self.e / 2.0));
            if (next - phi).abs() < 1e-15 {
                phi = next;
                break;
            }
            phi = next;
        }
        (LON0 + (theta / self.n).to_degrees(), phi.to_degrees())
    }

    /// Facteur d'échelle linéaire de la projection à la latitude donnée (sans dimension).
    pub fn scale_factor(&self, lat_deg: f64) -> f64 {
        let phi = lat_deg.to_radians();
        let rho = self.af * pow(t_of(phi, self.e), self.n);
        self.n * rho / (A * m_of(phi, self.e))
    }
}

/// Altitudes à ne jamais mélanger (ADR 0003 §2.2) : un type par grandeur.
macro_rules! meters {
    ($(#[$m:meta])* $name:ident) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
        pub struct $name(pub f64);
    };
}
meters!(
    /// Hauteur au-dessus de l'ellipsoïde (celle que donne un GNSS).
    HeightEllipsoidal
);
meters!(
    /// Altitude orthométrique IGN69 (celle des cartes et des MNT IGN).
    AltitudeIgn69
);
meters!(
    /// Altitude pression, calée sur 1013,25 hPa.
    AltitudePressure
);
meters!(
    /// Hauteur au-dessus du sol local.
    HeightAgl
);

/// Atmosphère standard internationale (OACI), troposphère seulement (jusqu'à 11 000 m).
pub mod isa {
    pub const T0: f64 = 288.15;
    pub const P0: f64 = 101_325.0;
    pub const RHO0: f64 = 1.225;
    const LAPSE: f64 = 0.0065;
    const R: f64 = 287.052_87;
    const EXP: f64 = 5.255_88;

    /// Température (K) à l'altitude pression `h` (m).
    pub fn temperature(h: f64) -> f64 {
        T0 - LAPSE * h
    }
    /// Pression (Pa) à l'altitude pression `h` (m).
    pub fn pressure(h: f64) -> f64 {
        P0 * libm::pow(temperature(h) / T0, EXP)
    }
    /// Masse volumique (kg/m³).
    pub fn density(h: f64) -> f64 {
        pressure(h) / (R * temperature(h))
    }
    /// Altitude pression (m) pour une pression statique `p` (Pa).
    pub fn altitude_of_pressure(p: f64) -> f64 {
        T0 / LAPSE * (1.0 - libm::pow(p / P0, 1.0 / EXP))
    }
    /// Vitesse vraie (m/s) d'après la vitesse indiquée (supposée équivalente, sans erreur de compressibilité).
    pub fn tas_from_ias(ias: f64, h: f64) -> f64 {
        ias * libm::sqrt(RHO0 / density(h))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origine_exacte() {
        let l = Lambert93::new();
        let (x, y) = l.forward(3.0, 46.5);
        assert!((x - 700_000.0).abs() < 1e-6, "x={x}");
        assert!((y - 6_600_000.0).abs() < 1e-6, "y={y}");
    }

    #[test]
    fn aller_retour_au_micrometre_pres() {
        let l = Lambert93::new();
        for (lon, lat) in [
            (2.3522, 48.8566),
            (4.8357, 45.7640),
            (-1.55, 47.22),
            (7.75, 48.58),
            (9.45, 42.15),
            (5.37, 43.30),
        ] {
            let (x, y) = l.forward(lon, lat);
            let (lo, la) = l.inverse(x, y);
            assert!(
                (lo - lon).abs() < 1e-10 && (la - lat).abs() < 1e-10,
                "({lon},{lat}) -> ({lo},{la})"
            );
        }
    }

    #[test]
    fn ordres_de_grandeur_connus() {
        // Valeurs de mémoire, non officielles : Paris ≈ (652 500 ; 6 862 000), Lyon ≈ (842 000 ; 6 520 000).
        // Elles ne servent qu'à repérer une erreur grossière ; la preuve est l'origine exacte et l'aller-retour.
        let l = Lambert93::new();
        let (x, y) = l.forward(2.3522, 48.8566);
        assert!(
            (x - 652_500.0).abs() < 1_000.0 && (y - 6_862_000.0).abs() < 1_000.0,
            "Paris ({x},{y})"
        );
        let (x, y) = l.forward(4.8357, 45.7640);
        assert!(
            (x - 842_000.0).abs() < 2_000.0 && (y - 6_520_000.0).abs() < 2_000.0,
            "Lyon ({x},{y})"
        );
    }

    #[test]
    fn echelle_proche_de_un_et_inferieure_entre_les_paralleles() {
        let l = Lambert93::new();
        // Facteur d'échelle de 1 sur les parallèles sécants, un peu moins entre eux (0,9990 à 46,5° : valeur de la définition).
        assert!((l.scale_factor(44.0) - 1.0).abs() < 1e-6);
        assert!((l.scale_factor(49.0) - 1.0).abs() < 1e-6);
        let k = l.scale_factor(46.5);
        assert!((0.9989..0.9992).contains(&k), "k={k}");
    }

    #[test]
    fn atmosphere_standard() {
        use isa::*;
        assert!((temperature(0.0) - 288.15).abs() < 1e-9);
        assert!((pressure(0.0) - 101_325.0).abs() < 1e-6);
        assert!((density(0.0) - 1.225).abs() < 1e-3);
        // 11 000 m : 216,65 K, 22 632 Pa, 0,3639 kg/m³ (tables OACI).
        assert!((temperature(11_000.0) - 216.65).abs() < 1e-9);
        assert!(
            (pressure(11_000.0) - 22_632.0).abs() < 15.0,
            "{}",
            pressure(11_000.0)
        );
        assert!((density(11_000.0) - 0.3639).abs() < 2e-3);
        // Aller-retour pression / altitude.
        for h in [0.0, 500.0, 1_500.0, 3_000.0, 8_000.0] {
            assert!((altitude_of_pressure(pressure(h)) - h).abs() < 1e-6);
        }
        // À 3 000 m, la vitesse vraie dépasse l'indiquée d'environ 15 %.
        let k = tas_from_ias(100.0, 3_000.0) / 100.0;
        assert!((1.14..1.17).contains(&k), "k={k}");
    }
}
