//! Occupation du sol vue par les thermiques : une grille tirée de la BD TOPO (forêts, eau, bâti) qui dit où l'air
//! s'échauffe. Sens des écarts : les villes, usines et parkings donnent de bons thermiques (FAA AC 00-6A ch. 16 ;
//! Glider Flying Handbook ch. 10), les vallées de lacs sont à éviter (idem ch. 10), la forêt chauffe d'abord plus
//! que la prairie en canicule (Teuling et al. 2010, Nature Geoscience 3, doi:10.1038/ngeo950). Les **valeurs** des
//! facteurs sont des réglages de jeu, NON VÉRIFIÉES par une mesure.

use fg_base::{SURFACE_MAX, Surface};

use crate::bati::{Building, centroid, signed_area};
use crate::parcelles::{CarteParcelles, ecart_thermique};
use crate::vegetation::{Forest, River, WaterBody, forest_grid, water_grid};

/// Côté d'une case (m).
const PAS: f64 = 100.0;
/// Points sondés par côté de case.
const SONDES: usize = 4;

/// Facteur de chaque case d'un carré centré sur le terrain.
#[derive(Debug)]
pub struct Occupation {
    demi: f64,
    n: usize,
    facteurs: Vec<f32>,
}

/// Facteur d'une case d'après ses parts de forêt, d'eau et de toiture.
fn facteur(foret: f64, eau: f64, toits: f64) -> f64 {
    // Un village se reconnaît à un sixième de toitures : les rues et les cours chauffent avec.
    let village = (toits * 6.0).min(1.0);
    (1.0 + 0.1 * foret + 0.35 * village - 0.9 * eau).clamp(0.1, SURFACE_MAX)
}

impl Occupation {
    /// Carré de côté `2 × demi` (m) autour de l'origine.
    pub fn new(
        demi: f64,
        forets: &[Forest],
        eaux: &[WaterBody],
        rivieres: &[River],
        batiments: &[Building],
    ) -> Self {
        let n = (2.0 * demi / PAS).ceil() as usize;
        let case = |v: f64| ((v + demi) / PAS).floor();
        let dedans = |v: f64| (0.0..n as f64).contains(&v);
        let (mut eau, mut toits) = (vec![0.0f64; n * n], vec![0.0f64; n * n]);
        // Toitures : l'aire de chaque bâtiment va à la case de son centre.
        for b in batiments {
            let [x, y] = centroid(&b.footprint);
            let (i, j) = (case(x), case(y));
            if dedans(i) && dedans(j) {
                toits[j as usize * n + i as usize] += signed_area(&b.footprint).abs() / (PAS * PAS);
            }
        }
        // Rivières : largeur × longueur de chaque bout de tronçon.
        for r in rivieres {
            for s in r.line.windows(2) {
                let long = (s[1][0] - s[0][0]).hypot(s[1][1] - s[0][1]);
                let bouts = (long / 20.0).ceil().max(1.0) as usize;
                for k in 0..bouts {
                    let t = (k as f64 + 0.5) / bouts as f64;
                    let i = case(s[0][0] + (s[1][0] - s[0][0]) * t);
                    let j = case(s[0][1] + (s[1][1] - s[0][1]) * t);
                    if dedans(i) && dedans(j) {
                        eau[j as usize * n + i as usize] +=
                            r.width_m * long / bouts as f64 / (PAS * PAS);
                    }
                }
            }
        }
        let cellules_forets = forest_grid(forets, PAS);
        let cellules_eaux = water_grid(eaux, PAS);
        let origine = (demi / PAS).round() as i64;
        let mut facteurs = Vec::with_capacity(n * n);
        for j in 0..n {
            for i in 0..n {
                let (ci, cj) = (i as i64 - origine, j as i64 - origine);
                let (bois, mares) = (cellules_forets.get(&(ci, cj)), cellules_eaux.get(&(ci, cj)));
                let (mut f, mut e) = (0usize, 0usize);
                if bois.is_some() || mares.is_some() {
                    for a in 0..SONDES {
                        for b in 0..SONDES {
                            let x = (ci as f64 + (a as f64 + 0.5) / SONDES as f64) * PAS;
                            let y = (cj as f64 + (b as f64 + 0.5) / SONDES as f64) * PAS;
                            if mares.is_some_and(|l| l.iter().any(|&k| eaux[k].contains(x, y))) {
                                e += 1;
                            } else if bois
                                .is_some_and(|l| l.iter().any(|&k| forets[k].contains(x, y)))
                            {
                                f += 1;
                            }
                        }
                    }
                }
                let total = (SONDES * SONDES) as f64;
                let c = j * n + i;
                facteurs.push(facteur(
                    f as f64 / total,
                    (e as f64 / total + eau[c]).min(1.0),
                    toits[c],
                ) as f32);
            }
        }
        Self {
            demi: origine as f64 * PAS,
            n,
            facteurs,
        }
    }
}

impl Occupation {
    /// Ajoute l'effet des champs au mois `mois` : chaumes et labours chauffent, cultures vertes et prés moins.
    pub fn avec_cultures(mut self, carte: &CarteParcelles, mois: u32) -> Self {
        for j in 0..self.n {
            for i in 0..self.n {
                let mut somme = 0.0;
                for a in 0..SONDES {
                    for b in 0..SONDES {
                        let x = -self.demi + (i as f64 + (a as f64 + 0.5) / SONDES as f64) * PAS;
                        let y = -self.demi + (j as f64 + (b as f64 + 0.5) / SONDES as f64) * PAS;
                        somme += ecart_thermique(carte.culture_en(x, y), mois);
                    }
                }
                let c = &mut self.facteurs[j * self.n + i];
                let avec = f64::from(*c) + somme / (SONDES * SONDES) as f64;
                *c = avec.clamp(0.1, SURFACE_MAX) as f32;
            }
        }
        self
    }
}

impl Surface for Occupation {
    /// Moyenne des neuf cases autour du point : un thermique se nourrit d'environ 300 m de sol. Hors de la grille,
    /// 1.
    fn chauffe(&self, x: f64, y: f64) -> f64 {
        let i = ((x + self.demi) / PAS).floor() as i64;
        let j = ((y + self.demi) / PAS).floor() as i64;
        let n = self.n as i64;
        let mut somme = 0.0;
        for dj in -1..=1 {
            for di in -1..=1 {
                let (a, b) = (i + di, j + dj);
                somme += if (0..n).contains(&a) && (0..n).contains(&b) {
                    f64::from(self.facteurs[(b * n + a) as usize])
                } else {
                    1.0
                };
            }
        }
        somme / 9.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn l_etang_refroidit_le_village_chauffe_et_le_reste_vaut_un() {
        let carre = |x: f64, y: f64, c: f64| vec![[x, y], [x + c, y], [x + c, y + c], [x, y + c]];
        let etang = WaterBody {
            id: "e".into(),
            nature: String::new(),
            rings: vec![carre(1000.0, 1000.0, 400.0)],
        };
        let maisons: Vec<Building> = (0..100)
            .map(|k| Building {
                footprint: carre(
                    -1200.0 + 30.0 * (k % 10) as f64,
                    -1200.0 + 30.0 * (k / 10) as f64,
                    12.0,
                ),
                height: 6.0,
                ground: 0.0,
                fiche: Default::default(),
            })
            .collect();
        let o = Occupation::new(3_000.0, &[], &[etang], &[], &maisons);
        assert!(o.chauffe(1200.0, 1200.0) < 0.2);
        assert!(o.chauffe(-1050.0, -1050.0) > 1.2);
        assert!((o.chauffe(0.0, 0.0) - 1.0).abs() < 1e-6);
        assert!((o.chauffe(50_000.0, 0.0) - 1.0).abs() < 1e-6);
    }
}
