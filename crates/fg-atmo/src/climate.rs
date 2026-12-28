//! Climat : une table **mois × classe de journée × heure** tirée de 30 ans de réanalyse ERA5 (fichier produit par
//! `tools/telecharger-climat.ps1`), pour fabriquer des [`Conditions`] réalistes à Lyon.
//!
//! Méthode :
//! 1. chaque jour est classé d'après la hauteur de couche limite ERA5 maximale entre 9 h et 16 h UTC et le
//!    rayonnement moyen sur cette plage : *médiocre*, *moyenne*, *bonne*, *excellente* ;
//! 2. pour chaque mois et chaque classe, on garde la médiane horaire de la hauteur de couche limite, du rayonnement, de la
//!    température et du point de rosée, et le vent moyen ;
//! 3. `zi` est la médiane de la couche limite, le niveau de condensation vaut 125 m par degré d'écart température–point de
//!    rosée, `w*` se déduit d'un flux de chaleur sensible **estimé** à 25 % du rayonnement solaire descendant.
//!
//! **NON VÉRIFIÉ** : la fraction de 25 %, les seuils de classes et la correspondance avec le déclenchement et la
//! turbulence sont des hypothèses de travail (le flux de chaleur sensible ERA5 n'est pas fourni par le service utilisé).
//! La couche limite ERA5 horaire est bruitée : seule la médiane sur plusieurs dizaines de jours est utilisée.

use crate::Conditions;

/// Heures UTC de la plage de classement des journées.
const WINDOW: std::ops::RangeInclusive<usize> = 9..=16;

/// Qualité de la journée pour le vol thermique.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum DayClass {
    Mediocre = 0,
    Moyenne = 1,
    Bonne = 2,
    Excellente = 3,
}

impl DayClass {
    pub const ALL: [DayClass; 4] = [Self::Mediocre, Self::Moyenne, Self::Bonne, Self::Excellente];

    pub fn name(self) -> &'static str {
        match self {
            Self::Mediocre => "médiocre",
            Self::Moyenne => "moyenne",
            Self::Bonne => "bonne",
            Self::Excellente => "excellente",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.to_lowercase().replace('é', "e").as_str() {
            "mediocre" => Some(Self::Mediocre),
            "moyenne" => Some(Self::Moyenne),
            "bonne" => Some(Self::Bonne),
            "excellente" => Some(Self::Excellente),
            _ => None,
        }
    }

    fn of_day(zi_max: f64, sw_mean: f64) -> Self {
        if zi_max < 700.0 || sw_mean < 150.0 {
            Self::Mediocre
        } else if zi_max < 1_300.0 {
            Self::Moyenne
        } else if zi_max < 2_000.0 {
            Self::Bonne
        } else {
            Self::Excellente
        }
    }
}

/// Une ligne horaire du fichier.
#[derive(Clone, Copy, Debug)]
struct Row {
    t: f64,
    td: f64,
    zi: f64,
    sw: f64,
    ws: f64,
    wd: f64,
}

/// Statistiques d'une heure UTC d'un mois et d'une classe.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HourStats {
    /// Médianes : hauteur de couche limite (m), rayonnement (W/m²), température et point de rosée à 2 m (°C).
    pub zi: f64,
    pub sw: f64,
    pub t: f64,
    pub td: f64,
    /// Vent moyen à 10 m (m/s), composantes vers l'est et vers le nord (le vent « vient de » la direction ERA5).
    pub wind: (f64, f64),
}

#[derive(Clone, Debug, Default)]
struct Cell {
    days: usize,
    hours: [HourStats; 24],
}

/// Table climatique d'un lieu.
#[derive(Clone, Debug)]
pub struct Climate {
    cells: Vec<Cell>, // 12 mois × 4 classes
    /// Nombre de jours utilisés et plage d'années.
    pub days: usize,
    pub years: (i32, i32),
}

fn median(v: &mut [f64]) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    }
}

fn parse_time(s: &str) -> Option<(i32, u32, u32, usize)> {
    // « 1995-01-01T13:00 »
    let y = s.get(0..4)?.parse().ok()?;
    let m = s.get(5..7)?.parse().ok()?;
    let d = s.get(8..10)?.parse().ok()?;
    let h = s.get(11..13)?.parse().ok()?;
    Some((y, m, d, h))
}

impl Climate {
    /// Construit la table depuis le texte CSV (`time_utc,t2m,td2m,zi,sw,cc_low,ws10,wd10,gust`).
    pub fn from_csv(text: &str) -> Result<Self, String> {
        // Jours incomplets ignorés : on veut 24 heures valides.
        type DayKey = (i32, u32, u32);
        let mut days: Vec<(DayKey, [Option<Row>; 24])> = Vec::new();
        for (n, line) in text.lines().enumerate().skip(1) {
            let f: Vec<&str> = line.split(',').collect();
            if f.len() < 9 {
                continue;
            }
            let Some((y, m, d, h)) = parse_time(f[0]) else {
                return Err(format!("ligne {} : date illisible `{}`", n + 1, f[0]));
            };
            let num = |i: usize| f[i].trim().parse::<f64>().ok();
            let row = match (num(1), num(2), num(3), num(4), num(6), num(7)) {
                (Some(t), Some(td), Some(zi), Some(sw), Some(ws), Some(wd)) => Some(Row {
                    t,
                    td,
                    zi,
                    sw,
                    ws,
                    wd,
                }),
                _ => None,
            };
            let key = (y, m, d);
            if days.last().map(|(k, _)| *k) != Some(key) {
                days.push((key, [None; 24]));
            }
            if let Some((_, hours)) = days.last_mut() {
                hours[h.min(23)] = row;
            }
        }
        if days.is_empty() {
            return Err("fichier de climat vide".into());
        }
        // Rangement par (mois, classe).
        type Bucket = Vec<[Option<Row>; 24]>;
        let mut buckets: Vec<Bucket> = vec![Vec::new(); 48];
        let (mut y0, mut y1, mut used) = (i32::MAX, i32::MIN, 0usize);
        for ((y, m, _), hours) in &days {
            if hours.iter().filter(|r| r.is_some()).count() < 20 {
                continue;
            }
            let win: Vec<Row> = WINDOW.filter_map(|h| hours[h]).collect();
            if win.len() < WINDOW.clone().count() {
                continue;
            }
            let zi_max = win.iter().map(|r| r.zi).fold(0.0, f64::max);
            let sw_mean = win.iter().map(|r| r.sw).sum::<f64>() / win.len() as f64;
            let class = DayClass::of_day(zi_max, sw_mean);
            buckets[(*m as usize - 1) * 4 + class as usize].push(*hours);
            y0 = y0.min(*y);
            y1 = y1.max(*y);
            used += 1;
        }
        let cells = buckets
            .iter()
            .map(|b| {
                let mut c = Cell {
                    days: b.len(),
                    ..Default::default()
                };
                for h in 0..24 {
                    let rows: Vec<Row> = b.iter().filter_map(|d| d[h]).collect();
                    if rows.is_empty() {
                        continue;
                    }
                    let med = |f: &dyn Fn(&Row) -> f64| {
                        let mut v: Vec<f64> = rows.iter().map(f).collect();
                        median(&mut v)
                    };
                    let n = rows.len() as f64;
                    // Le vent est donné comme direction d'où il vient : il souffle vers l'opposé.
                    let (u, v) = rows.iter().fold((0.0, 0.0), |(u, v), r| {
                        let a = r.wd.to_radians();
                        (u - r.ws * a.sin(), v - r.ws * a.cos())
                    });
                    c.hours[h] = HourStats {
                        zi: med(&|r| r.zi),
                        sw: med(&|r| r.sw),
                        t: med(&|r| r.t),
                        td: med(&|r| r.td),
                        wind: (u / n, v / n),
                    };
                }
                c
            })
            .collect();
        Ok(Self {
            cells,
            days: used,
            years: (y0, y1),
        })
    }

    pub fn load(path: &std::path::Path) -> Result<Self, String> {
        let text =
            std::fs::read_to_string(path).map_err(|e| format!("{} : {e}", path.display()))?;
        Self::from_csv(&text)
    }

    fn cell(&self, month: u32, class: DayClass) -> &Cell {
        &self.cells[((month.clamp(1, 12) - 1) as usize) * 4 + class as usize]
    }

    /// Nombre de jours de ce mois et de cette classe dans l'échantillon.
    pub fn days_in(&self, month: u32, class: DayClass) -> usize {
        self.cell(month, class).days
    }

    /// Part des jours de ce mois qui sont de cette classe (0..1).
    pub fn probability(&self, month: u32, class: DayClass) -> f64 {
        let total: usize = DayClass::ALL.iter().map(|c| self.days_in(month, *c)).sum();
        if total == 0 {
            0.0
        } else {
            self.days_in(month, class) as f64 / total as f64
        }
    }

    /// Statistiques interpolées à l'heure UTC `hour_utc` (0..24).
    pub fn stats(&self, month: u32, class: DayClass, hour_utc: f64) -> HourStats {
        let c = self.cell(month, class);
        let h = hour_utc.rem_euclid(24.0);
        let (i0, f) = (h.floor() as usize % 24, h - h.floor());
        let (a, b) = (c.hours[i0], c.hours[(i0 + 1) % 24]);
        let l = |x: f64, y: f64| x + (y - x) * f;
        HourStats {
            zi: l(a.zi, b.zi),
            sw: l(a.sw, b.sw),
            t: l(a.t, b.t),
            td: l(a.td, b.td),
            wind: (l(a.wind.0, b.wind.0), l(a.wind.1, b.wind.1)),
        }
    }

    /// Décalage entre l'heure légale française et l'heure UTC (heures) : été (avril à octobre) 2 h, hiver 1 h.
    /// Approximation : les semaines de changement d'heure de fin mars et de fin octobre sont à ± 1 h.
    pub fn utc_offset_hours(month: u32) -> f64 {
        if (4..=10).contains(&month) { 2.0 } else { 1.0 }
    }

    /// Conditions pour le mois `month` (1..12), l'heure **légale** `local_hour` et la classe de journée.
    /// `None` si l'échantillon ne contient aucune journée de ce type ce mois-là.
    pub fn conditions(&self, month: u32, local_hour: f64, class: DayClass) -> Option<Conditions> {
        if self.days_in(month, class) == 0 {
            return None;
        }
        let s = self.stats(month, class, local_hour - Self::utc_offset_hours(month));
        let zi = s.zi.max(100.0);
        // Flux de chaleur sensible estimé (NON VÉRIFIÉ) ; w* = (g/θ · H/(ρ c_p) · zi)^(1/3).
        let heat = 0.25 * s.sw.max(0.0);
        let theta = s.t + 273.15;
        let wstar = if heat < 5.0 {
            0.0
        } else {
            (9.81 / theta * heat / (1.2 * 1_005.0) * zi).cbrt()
        };
        let lcl = (125.0 * (s.t - s.td)).max(50.0);
        Some(Conditions {
            zi,
            wstar,
            wind: s.wind,
            trigger: (0.35 + 0.2 * wstar).clamp(0.2, 0.9),
            lcl,
            turbulence: (0.2 + wstar / 2.0).clamp(0.2, 2.0),
            // La température du jour est mesurée ; l'air d'altitude reste celui par défaut (non fourni par la table).
            ciel: crate::ciel::Ciel {
                t_sol: s.t,
                ..crate::ciel::Ciel::default()
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fabrique un CSV de `n` jours de juillet, tous identiques : couche limite `zi_peak` à 14 h UTC.
    fn synthetic(n: u32, zi_peak: f64, sw_peak: f64) -> String {
        let mut s = String::from("time_utc,t2m,td2m,zi,sw,cc_low,ws10,wd10,gust\n");
        for d in 1..=n {
            for h in 0..24 {
                let sun = (1.0 - ((h as f64 - 12.0) / 6.0).powi(2)).max(0.0);
                s += &format!(
                    "2020-07-{d:02}T{h:02}:00,{:.1},{:.1},{:.0},{:.0},10,4.0,270,8.0\n",
                    15.0 + 15.0 * sun,
                    10.0,
                    100.0 + (zi_peak - 100.0) * sun,
                    sw_peak * sun
                );
            }
        }
        s
    }

    #[test]
    fn les_journees_sont_rangees_par_classe() {
        let bonne = Climate::from_csv(&synthetic(10, 1_600.0, 800.0)).unwrap();
        assert_eq!(bonne.days, 10);
        assert_eq!(bonne.years, (2020, 2020));
        assert_eq!(bonne.days_in(7, DayClass::Bonne), 10);
        assert!((bonne.probability(7, DayClass::Bonne) - 1.0).abs() < 1e-12);
        assert!(bonne.conditions(7, 14.0, DayClass::Excellente).is_none());
        let excellente = Climate::from_csv(&synthetic(5, 2_400.0, 900.0)).unwrap();
        assert_eq!(excellente.days_in(7, DayClass::Excellente), 5);
        let mediocre = Climate::from_csv(&synthetic(5, 500.0, 120.0)).unwrap();
        assert_eq!(mediocre.days_in(7, DayClass::Mediocre), 5);
    }

    #[test]
    fn les_conditions_suivent_la_couche_limite_le_flux_et_le_vent() {
        let c = Climate::from_csv(&synthetic(8, 1_600.0, 800.0)).unwrap();
        // 14 h légale en juillet = 12 h UTC : pic de la journée synthétique.
        let cond = c.conditions(7, 14.0, DayClass::Bonne).unwrap();
        assert!((cond.zi - 1_600.0).abs() < 1.0, "zi {}", cond.zi);
        // H = 0,25 × 800 = 200 W/m² ; T = 30 °C : w* = (9,81/303,15 × 200/1206 × 1600)^(1/3) ≈ 2,06 m/s.
        assert!((cond.wstar - 2.06).abs() < 0.05, "w* {}", cond.wstar);
        // LCL = 125 × (30 − 10) = 2 500 m ; vent d'ouest (270°) de 4 m/s : il souffle vers l'est.
        assert!((cond.lcl - 2_500.0).abs() < 1.0, "lcl {}", cond.lcl);
        assert!(
            (cond.wind.0 - 4.0).abs() < 1e-9 && cond.wind.1.abs() < 1e-9,
            "{:?}",
            cond.wind
        );
        // La nuit : pas de thermiques.
        let nuit = c.conditions(7, 3.0, DayClass::Bonne).unwrap();
        assert_eq!(nuit.wstar, 0.0);
        assert!(nuit.zi >= 100.0 && nuit.turbulence <= 0.25);
    }

    #[test]
    fn les_fichiers_invalides_sont_refuses() {
        assert!(Climate::from_csv("time_utc,t2m\n").is_err());
        assert!(Climate::from_csv("a,b\nnimporte quoi,1,2,3,4,5,6,7,8\n").is_err());
        assert_eq!(DayClass::parse("Médiocre"), Some(DayClass::Mediocre));
        assert_eq!(DayClass::parse("excellente"), Some(DayClass::Excellente));
        assert_eq!(DayClass::parse("x"), None);
    }

    /// Mesure sur les vraies données si elles sont présentes (`data/climat/era5-lyon.csv`).
    #[test]
    fn sur_les_vraies_donnees_juillet_est_meilleur_que_janvier() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../data/climat/era5-lyon.csv");
        let Ok(c) = Climate::load(&path) else {
            eprintln!("données ERA5 absentes : test ignoré");
            return;
        };
        println!("ERA5 : {} jours, {} à {}", c.days, c.years.0, c.years.1);
        for m in [1, 4, 7, 10] {
            for k in DayClass::ALL {
                print!(
                    "mois {m:2} {:>10} {:5.1} % | ",
                    k.name(),
                    100.0 * c.probability(m, k)
                );
            }
            println!();
            if let Some(cd) = c.conditions(m, 14.0, DayClass::Bonne) {
                println!(
                    "   14 h bonne : zi {:.0} m, w* {:.2} m/s, LCL {:.0} m, vent {:.1},{:.1}",
                    cd.zi, cd.wstar, cd.lcl, cd.wind.0, cd.wind.1
                );
            }
        }
        let bonnes_juillet =
            c.probability(7, DayClass::Bonne) + c.probability(7, DayClass::Excellente);
        let bonnes_janvier =
            c.probability(1, DayClass::Bonne) + c.probability(1, DayClass::Excellente);
        assert!(bonnes_juillet > 0.3, "juillet {bonnes_juillet}");
        assert!(bonnes_janvier < 0.05, "janvier {bonnes_janvier}");
    }
}
