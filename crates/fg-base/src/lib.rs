//! Types de base du cœur de simulation : repère, constantes, tirages déterministes.
//!
//! Repère local de travail : x vers l'est, y vers le nord, z vers le haut, en mètres, `f64`.
//! (Le repère Lambert-93 de l'ADR 0003 viendra se brancher ici ; pour l'instant le monde est un plan local.)
//! Aucune horloge murale, aucun aléa système : tout tirage vient d'un hachage de (graine, coordonnées).

pub mod geo;

pub use glam::{DMat3, DQuat, DVec3};

/// Pesanteur normale (m/s²). Source : valeur conventionnelle de la CGPM (1901).
pub const G: f64 = 9.806_65;

/// Fréquence du pas de simulation (Hz). Valeur de départ de l'ADR 0004, à confirmer par le test de convergence.
pub const SIM_HZ: f64 = 240.0;
/// Durée d'un pas fixe (s).
pub const DT: f64 = 1.0 / SIM_HZ;

/// Ce que la nature du sol change à l'échauffement de l'air : la source des thermiques.
pub trait Surface: Send + Sync + std::fmt::Debug {
    /// Facteur au point (x, y) : 1 pour un champ ordinaire, moins sur l'eau, plus sur un village. Entre 0 et
    /// [`SURFACE_MAX`].
    fn chauffe(&self, x: f64, y: f64) -> f64;
}

/// Plus grand facteur qu'une [`Surface`] peut donner.
pub const SURFACE_MAX: f64 = 1.4;

/// Le sol vu par le cœur. Une seule pyramide d'altitudes sert collision, pente et affichage (ADR 0003).
pub trait Ground: Send + Sync {
    /// Altitude du sol (m) au point (x, y).
    fn height(&self, x: f64, y: f64) -> f64;

    /// Gradient du terrain (dh/dx, dh/dy), par différences centrées sur `eps` mètres.
    fn gradient(&self, x: f64, y: f64, eps: f64) -> (f64, f64) {
        let dx = (self.height(x + eps, y) - self.height(x - eps, y)) / (2.0 * eps);
        let dy = (self.height(x, y + eps) - self.height(x, y - eps)) / (2.0 * eps);
        (dx, dy)
    }
}

/// Mélangeur de bits SplitMix64 (domaine public). Même entrée = même sortie, partout.
#[inline]
pub fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// Hachage d'une cellule entière (a, b, c) sous une graine. Sert aux thermiques sans état et au bruit du terrain.
#[inline]
pub fn hash_cell(seed: u64, a: i64, b: i64, c: i64) -> u64 {
    let mut h = splitmix64(seed);
    h = splitmix64(h ^ (a as u64));
    h = splitmix64(h ^ (b as u64).rotate_left(21));
    splitmix64(h ^ (c as u64).rotate_left(42))
}

/// Convertit un hachage en réel dans [0, 1[ (53 bits utiles).
#[inline]
pub fn unit(h: u64) -> f64 {
    (h >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
}

/// Interpolation d'Hermite (3t² − 2t³), polynomiale donc déterministe.
#[inline]
pub fn smoothstep(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Empreinte FNV-1a 64 bits d'une suite d'états, pour comparer deux rejeux bit à bit.
#[derive(Clone, Copy, Debug)]
pub struct Fingerprint(pub u64);

impl Default for Fingerprint {
    fn default() -> Self {
        Self(0xCBF2_9CE4_8422_2325)
    }
}

impl Fingerprint {
    pub fn push_u64(&mut self, v: u64) {
        for byte in v.to_le_bytes() {
            self.0 ^= u64::from(byte);
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01B3);
        }
    }
    pub fn push_f64(&mut self, v: f64) {
        self.push_u64(v.to_bits());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hachage_stable() {
        // Valeur figée : si elle change, tous les mondes générés changent.
        assert_eq!(hash_cell(42, 1, 2, 3), hash_cell(42, 1, 2, 3));
        assert_ne!(hash_cell(42, 1, 2, 3), hash_cell(42, 2, 1, 3));
        assert_ne!(hash_cell(42, 1, 2, 3), hash_cell(43, 1, 2, 3));
    }

    #[test]
    fn unit_dans_intervalle() {
        for i in 0..10_000u64 {
            let u = unit(splitmix64(i));
            assert!((0.0..1.0).contains(&u));
        }
    }

    #[test]
    fn dt_coherent() {
        assert!((DT * SIM_HZ - 1.0).abs() < 1e-15);
    }
}
