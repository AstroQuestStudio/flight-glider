//! Revenir en arrière : des copies du cœur prises à intervalle régulier. Le cœur est déterministe : reprendre une copie et
//! rejouer les mêmes commandes redonne exactement le même vol.

use std::collections::VecDeque;

use crate::Sim;

/// Intervalle entre deux copies, recul d'un appui et profondeur gardée, en pas de 240 Hz (2 s, 10 s, 2 min).
const PAS: u64 = 2 * 240;
const RECUL: u64 = 10 * 240;
const COPIES: usize = 60;

#[derive(Default)]
pub struct Retour {
    copies: VecDeque<Sim>,
}

impl Retour {
    /// À appeler à chaque image : garde une copie tous les deux secondes de vol.
    pub fn noter(&mut self, sim: &Sim) {
        if self.copies.back().is_some_and(|d| sim.tick < d.tick) {
            // Vol recommencé : l'ancien passé n'a plus cours.
            self.copies.clear();
        }
        if self.copies.back().is_none_or(|d| sim.tick >= d.tick + PAS) {
            self.copies.push_back(sim.clone());
            if self.copies.len() > COPIES {
                self.copies.pop_front();
            }
        }
    }

    /// Le cœur d'au moins dix secondes avant `sim` (ou le plus ancien gardé) ; `None` s'il n'y a rien avant.
    pub fn revenir(&mut self, sim: &Sim) -> Option<Sim> {
        let avant = sim.tick.saturating_sub(RECUL);
        while self.copies.len() > 1 && self.copies.back().is_some_and(|d| d.tick > avant) {
            self.copies.pop_back();
        }
        self.copies.back().filter(|d| d.tick < sim.tick).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Controls, Scenario};

    fn commandes(sim: &Sim) -> Controls {
        let t = sim.tick as f64 / 240.0;
        Controls {
            roll: 0.3 * (t * 0.7).sin(),
            pitch: 0.1 * (t * 0.3).sin(),
            ..Default::default()
        }
    }

    fn avancer(sim: &mut Sim) {
        sim.set_controls(commandes(sim));
        sim.step();
    }

    fn voler(sim: &mut Sim, retour: &mut Retour, secondes: u64) {
        for _ in 0..secondes * 240 {
            avancer(sim);
            retour.noter(sim);
        }
    }

    #[test]
    fn revenir_puis_rejouer_redonne_le_meme_vol() {
        let mut sim = Sim::new(Scenario::demo());
        let mut retour = Retour::default();
        voler(&mut sim, &mut retour, 30);
        let fin = sim.snapshot();
        let mut repris = retour.revenir(&sim).expect("trente secondes gardées");
        assert!(repris.tick + RECUL <= sim.tick && repris.tick + RECUL + PAS > sim.tick);
        while repris.tick < sim.tick {
            avancer(&mut repris);
        }
        let rejoue = repris.snapshot();
        assert_eq!(
            (rejoue.tick, rejoue.pos, rejoue.vel),
            (fin.tick, fin.pos, fin.vel)
        );
    }

    #[test]
    fn des_appuis_repetes_remontent_et_un_nouveau_vol_efface() {
        let mut sim = Sim::new(Scenario::demo());
        let mut retour = Retour::default();
        assert!(retour.revenir(&sim).is_none());
        voler(&mut sim, &mut retour, 40);
        let a = retour.revenir(&sim).unwrap();
        let b = retour.revenir(&a).unwrap();
        assert!(b.tick + RECUL <= a.tick);
        let neuf = Sim::new(Scenario::demo());
        retour.noter(&neuf);
        assert!(retour.revenir(&neuf).is_none());
    }
}
