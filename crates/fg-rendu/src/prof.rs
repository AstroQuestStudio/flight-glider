//! Profilage maison : durée cumulée par section de code CPU (systèmes du client, tâches de fond), lue en fin de banc.
//!
//! Un `scope("nom")` mesure jusqu'à sa sortie de portée (RAII). Le coût d'une mesure (≈ 30 ns) est négligeable devant
//! les sections suivies (≥ 10 µs). Les durées s'additionnent entre fils : une tâche de fond qui tourne en parallèle peut
//! donc cumuler plus de temps que l'image n'en dure.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;

static TABLE: Mutex<Option<HashMap<&'static str, (f64, u64)>>> = Mutex::new(None);

pub struct Scope {
    name: &'static str,
    start: Instant,
}

pub fn scope(name: &'static str) -> Scope {
    Scope {
        name,
        start: Instant::now(),
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        let ms = self.start.elapsed().as_secs_f64() * 1e3;
        let mut t = TABLE.lock().unwrap_or_else(|e| e.into_inner());
        let e = t
            .get_or_insert_with(HashMap::new)
            .entry(self.name)
            .or_default();
        e.0 += ms;
        e.1 += 1;
    }
}

/// (nom, durée totale en ms, nombre d'appels), triés par durée totale décroissante.
pub fn report() -> Vec<(&'static str, f64, u64)> {
    let t = TABLE.lock().unwrap_or_else(|e| e.into_inner());
    let mut v: Vec<_> = t
        .as_ref()
        .map(|m| m.iter().map(|(k, (ms, n))| (*k, *ms, *n)).collect())
        .unwrap_or_default();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v
}

/// Remet les compteurs à zéro (début de la fenêtre de mesure).
pub fn reset() {
    *TABLE.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_scope_cumule_sa_duree_et_ses_appels() {
        reset();
        for _ in 0..3 {
            let _s = scope("test::dormir");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let r = report();
        let (_, ms, n) = r
            .iter()
            .find(|(k, _, _)| *k == "test::dormir")
            .copied()
            .unwrap();
        assert_eq!(n, 3);
        assert!((14.0..60.0).contains(&ms), "{ms} ms");
    }
}
