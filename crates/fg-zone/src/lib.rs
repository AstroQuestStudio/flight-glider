//! Terrain. Pour l'instant : un terrain d'essai procédural, déterministe, qui sert de banc au rendu et à la physique.
//!
//! Ce n'est PAS la région de Lyon : les vraies tuiles (RGE ALTI, ADR 0003) se brancheront derrière le même trait `Ground`.
//! Le relief d'essai imite l'allure d'une plaine à l'ouest et d'un massif à l'est, avec un aérodrome plat à l'origine.

use fg_base::{Ground, hash_cell, smoothstep, unit};

pub mod arbres;
pub mod bati;
pub mod cadastre;
mod ctxcodec;
pub mod eau;
pub mod fiche;
pub mod herbe;
pub mod matieres;
pub mod monde;
pub mod occupation;
pub mod parcelles;
pub mod real;
pub mod reperes;
pub mod shadow;
pub mod sols;
pub mod tile;
pub mod vegetation;

/// Altitude de l'aérodrome d'essai (m). Valeur d'essai, sans source réelle.
pub const AIRFIELD_ALT: f64 = 250.0;
/// Rayon de la zone plane de l'aérodrome (m), raccord doux jusqu'à `AIRFIELD_BLEND`.
const AIRFIELD_FLAT: f64 = 1_200.0;
const AIRFIELD_BLEND: f64 = 3_500.0;

#[derive(Clone, Copy, Debug)]
pub struct ProcTerrain {
    pub seed: u64,
}

impl ProcTerrain {
    pub fn new(seed: u64) -> Self {
        Self { seed }
    }

    /// Bruit de valeur lissé, dans [0, 1].
    fn value_noise(&self, octave: i64, x: f64, y: f64) -> f64 {
        let xi = x.floor();
        let yi = y.floor();
        let (fx, fy) = (smoothstep(x - xi), smoothstep(y - yi));
        let (ix, iy) = (xi as i64, yi as i64);
        let s = self.seed;
        let v00 = unit(hash_cell(s, ix, iy, octave));
        let v10 = unit(hash_cell(s, ix + 1, iy, octave));
        let v01 = unit(hash_cell(s, ix, iy + 1, octave));
        let v11 = unit(hash_cell(s, ix + 1, iy + 1, octave));
        let a = v00 + (v10 - v00) * fx;
        let b = v01 + (v11 - v01) * fx;
        a + (b - a) * fy
    }

    /// Mouvement brownien fractionnaire, dans [0, 1] environ.
    fn fbm(&self, x: f64, y: f64, octaves: i64) -> f64 {
        let (mut sum, mut amp, mut norm, mut freq) = (0.0, 1.0, 0.0, 1.0);
        for o in 0..octaves {
            sum += amp * self.value_noise(o, x * freq, y * freq);
            norm += amp;
            amp *= 0.5;
            freq *= 2.0;
        }
        sum / norm
    }

    /// Crêtes (1 − |2n − 1|), pour des arêtes de montagne.
    fn ridged(&self, x: f64, y: f64, octaves: i64) -> f64 {
        let (mut sum, mut amp, mut norm, mut freq) = (0.0, 1.0, 0.0, 1.0);
        for o in 0..octaves {
            let n = self.value_noise(100 + o, x * freq, y * freq);
            let r = 1.0 - (2.0 * n - 1.0).abs();
            sum += amp * r * r;
            norm += amp;
            amp *= 0.5;
            freq *= 2.0;
        }
        sum / norm
    }
}

impl Ground for ProcTerrain {
    fn height(&self, x: f64, y: f64) -> f64 {
        // Collines douces partout.
        let hills = 140.0 * self.fbm(x / 7_000.0, y / 7_000.0, 5);
        // Massif à l'est (et un peu au sud), qui monte progressivement.
        let mask = smoothstep((x + 0.35 * (-y) - 9_000.0) / 38_000.0);
        let massif = mask * 2_100.0 * self.ridged(x / 11_000.0, y / 11_000.0, 6);
        let natural = 180.0 + hills + massif;
        // Aérodrome plat avec raccord doux.
        let d = (x * x + y * y).sqrt();
        let k = smoothstep((d - AIRFIELD_FLAT) / (AIRFIELD_BLEND - AIRFIELD_FLAT));
        AIRFIELD_ALT + (natural - AIRFIELD_ALT) * k
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministe() {
        let t = ProcTerrain::new(7);
        assert_eq!(
            t.height(1234.5, -678.9).to_bits(),
            t.height(1234.5, -678.9).to_bits()
        );
        assert_ne!(
            t.height(5_000.0, 0.0).to_bits(),
            ProcTerrain::new(8).height(5_000.0, 0.0).to_bits()
        );
    }

    #[test]
    fn aerodrome_plat() {
        let t = ProcTerrain::new(1);
        for (x, y) in [(0.0, 0.0), (800.0, 300.0), (-900.0, -500.0)] {
            assert!((t.height(x, y) - AIRFIELD_ALT).abs() < 1e-9);
        }
    }

    #[test]
    fn relief_borne_et_massif_a_l_est() {
        let t = ProcTerrain::new(1);
        let mut max_est: f64 = 0.0;
        let mut max_ouest: f64 = 0.0;
        for i in 0..200 {
            for j in 0..200 {
                let (u, v) = (i as f64 * 500.0, (j as f64 - 100.0) * 500.0);
                let h = t.height(u, v);
                assert!((0.0..3_500.0).contains(&h), "h={h} en ({u},{v})");
                max_est = max_est.max(h);
                max_ouest = max_ouest.max(t.height(-u, v));
            }
        }
        assert!(
            max_est > max_ouest + 500.0,
            "est={max_est} ouest={max_ouest}"
        );
    }

    #[test]
    fn continuite() {
        // Pas de saut : 1 m de déplacement ne change pas l'altitude de plus de 3 m.
        let t = ProcTerrain::new(3);
        for i in 0..2_000 {
            let x = 20_000.0 + i as f64 * 37.3;
            let (a, b) = (t.height(x, 4_000.0), t.height(x + 1.0, 4_000.0));
            assert!((a - b).abs() < 3.0, "saut {} à x={x}", (a - b).abs());
        }
    }
}
