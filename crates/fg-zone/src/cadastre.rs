//! Jardins autour des maisons, d'après le cadastre (PARCELLAIRE EXPRESS de l'IGN, Licence Ouverte Etalab 2.0,
//! « Source : IGN »). Les limites des parcelles bâties sont réelles ; ce qui les clôt (haie, muret, grillage, rien), les
//! portillons et les arbustes sont tirés au sort de façon reproductible : des formes d'habillage, pas des relevés.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use fg_base::splitmix64;

use crate::bati::{centroid, signed_area};
use crate::vegetation::{load_layer, read_polygons};

/// Dossier de la couche, à côté de `vegetation/`, nom WFS et attributs demandés.
pub const DOSSIER: &str = "cadastre";
pub const COUCHE: &str = "CADASTRALPARCELS.PARCELLAIRE_EXPRESS:parcelle";
pub const CHAMPS: &str = "idu,geom";

/// Surfaces (m²) d'une parcelle tenue pour un jardin autour d'une maison.
const SURFACE: std::ops::RangeInclusive<f64> = 60.0..=4_000.0;
/// Ouverture (m) laissée pour le portail.
const PORTAIL: f64 = 3.5;
/// Pas (m) des essais contre les murs des bâtiments.
const PAS: f64 = 1.0;
/// Côté (m) des cases qui rangent les bâtiments.
const CASE: f64 = 100.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GenreCloture {
    Haie,
    Muret,
    Grillage,
}

/// Un tronçon droit de clôture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cloture {
    pub genre: GenreCloture,
    pub a: [f64; 2],
    pub b: [f64; 2],
}

/// Un arbuste ou petit fruitier d'un jardin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arbuste {
    pub x: f64,
    pub y: f64,
    pub hauteur: f64,
}

/// Une voiture garée : sa place et son cap (radians depuis l'est, sens trigonométrique).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stationnement {
    pub x: f64,
    pub y: f64,
    pub cap: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Jardins {
    pub clotures: Vec<Cloture>,
    pub arbustes: Vec<Arbuste>,
    pub voitures: Vec<Stationnement>,
}

/// Contours extérieurs des parcelles du dossier ; vide s'il est absent ou illisible.
pub fn charger(dir: &Path) -> Vec<Vec<[f64; 2]>> {
    if !dir.is_dir() {
        return Vec::new();
    }
    let mut vues = HashSet::new();
    let lu = load_layer(
        dir,
        |f, out, info| {
            // Une parcelle à cheval sur deux tuiles arrive deux fois.
            if let Some(idu) = f.text("idu")
                && !vues.insert(idu.to_string())
            {
                return;
            }
            out.extend(
                read_polygons(f, info)
                    .into_iter()
                    .filter_map(|p| p.into_iter().next()),
            );
        },
        |_: &Vec<[f64; 2]>| None,
    );
    match lu {
        Ok((v, _)) => v,
        Err(e) => {
            eprintln!("cadastre illisible : {e}");
            Vec::new()
        }
    }
}

fn dans(anneau: &[[f64; 2]], p: [f64; 2]) -> bool {
    let mut dedans = false;
    for i in 0..anneau.len() {
        let (a, b) = (anneau[i], anneau[(i + 1) % anneau.len()]);
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
        {
            dedans = !dedans;
        }
    }
    dedans
}

/// Les bâtiments rangés par case : chacun dans toutes les cases que son emprise, élargie de 3 m, touche.
struct Bati<'a> {
    cases: HashMap<(i64, i64), Vec<&'a [[f64; 2]]>>,
}

fn case(v: f64) -> i64 {
    (v / CASE).floor() as i64
}

impl<'a> Bati<'a> {
    fn new(batis: &[&'a [[f64; 2]]]) -> Self {
        let mut cases: HashMap<(i64, i64), Vec<&'a [[f64; 2]]>> = HashMap::new();
        for &b in batis {
            let (bas, haut) = b.iter().fold(([f64::MAX; 2], [f64::MIN; 2]), |(l, h), p| {
                (
                    [l[0].min(p[0]), l[1].min(p[1])],
                    [h[0].max(p[0]), h[1].max(p[1])],
                )
            });
            if b.len() < 3 {
                continue;
            }
            for j in case(bas[1] - 3.0)..=case(haut[1] + 3.0) {
                for i in case(bas[0] - 3.0)..=case(haut[0] + 3.0) {
                    cases.entry((i, j)).or_default().push(b);
                }
            }
        }
        Self { cases }
    }

    fn autour(&self, p: [f64; 2]) -> &[&'a [[f64; 2]]] {
        self.cases
            .get(&(case(p[0]), case(p[1])))
            .map_or(&[], Vec::as_slice)
    }

    /// Le point est-il dans un bâtiment, ou à moins de `marge` m vers l'est, l'ouest, le nord ou le sud ?
    fn occupe(&self, p: [f64; 2], marge: f64) -> bool {
        let essais = [[0.0, 0.0], [1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]];
        self.autour(p).iter().any(|b| {
            essais
                .iter()
                .any(|e| dans(b, [p[0] + e[0] * marge, p[1] + e[1] * marge]))
        })
    }
}

/// Tirage reproductible dans `[0, 1)`.
fn tirage(graine: u64, rang: u64) -> f64 {
    (splitmix64(graine ^ splitmix64(rang)) >> 11) as f64 / (1u64 << 53) as f64
}

/// Les jardins des parcelles qui portent un bâtiment (emprises `batis`, même repère local que les parcelles).
pub fn jardins(parcelles: &[Vec<[f64; 2]>], batis: &[&[[f64; 2]]]) -> Jardins {
    let bati = Bati::new(batis);
    // Les centres des bâtiments, par case : une parcelle bâtie en contient au moins un.
    let mut centres: HashMap<(i64, i64), Vec<[f64; 2]>> = HashMap::new();
    for b in batis {
        let c = centroid(b);
        centres.entry((case(c[0]), case(c[1]))).or_default().push(c);
    }
    let mut vus = HashSet::new();
    let mut out = Jardins::default();
    for anneau in parcelles {
        let surface = signed_area(anneau).abs();
        if anneau.len() < 3 || !SURFACE.contains(&surface) {
            continue;
        }
        let (bas, haut) = anneau
            .iter()
            .fold(([f64::MAX; 2], [f64::MIN; 2]), |(l, h), p| {
                (
                    [l[0].min(p[0]), l[1].min(p[1])],
                    [h[0].max(p[0]), h[1].max(p[1])],
                )
            });
        let batie = (case(bas[1])..=case(haut[1])).any(|j| {
            (case(bas[0])..=case(haut[0])).any(|i| {
                centres
                    .get(&(i, j))
                    .is_some_and(|c| c.iter().any(|&c| dans(anneau, c)))
            })
        });
        if !batie {
            continue;
        }
        // La graine vient du lieu : le même jardin quel que soit l'ordre de chargement.
        let c = centroid(anneau);
        let graine = splitmix64(
            ((c[0] * 4.0).round() as i64 as u64) ^ ((c[1] * 4.0).round() as i64 as u64) << 32,
        );
        let t = tirage(graine, 0);
        let genre = if t < 0.38 {
            Some(GenreCloture::Haie)
        } else if t < 0.62 {
            Some(GenreCloture::Muret)
        } else if t < 0.85 {
            Some(GenreCloture::Grillage)
        } else {
            None
        };
        let longueur = |k: usize| {
            let (a, b) = (anneau[k], anneau[(k + 1) % anneau.len()]);
            (b[0] - a[0]).hypot(b[1] - a[1])
        };
        // Le portail au milieu du plus long côté.
        let portail = (0..anneau.len())
            .max_by(|&a, &b| longueur(a).total_cmp(&longueur(b)))
            .unwrap_or(0);
        // Une fois sur deux, une voiture dans l'allée, juste derrière le portail.
        if tirage(graine, 40) < 0.55 && longueur(portail) > PORTAIL {
            let (a, b) = (anneau[portail], anneau[(portail + 1) % anneau.len()]);
            let l = longueur(portail);
            let n = [-(b[1] - a[1]) / l, (b[0] - a[0]) / l];
            let milieu = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
            // La normale qui entre dans la parcelle.
            for sens in [1.0, -1.0] {
                let p = [milieu[0] + sens * 3.6 * n[0], milieu[1] + sens * 3.6 * n[1]];
                if dans(anneau, p) && !bati.occupe(p, 2.3) {
                    let avant = if tirage(graine, 41) < 0.7 { 1.0 } else { -1.0 };
                    out.voitures.push(Stationnement {
                        x: p[0],
                        y: p[1],
                        cap: (avant * sens * n[1]).atan2(avant * sens * n[0]),
                    });
                    break;
                }
            }
        }
        if let Some(genre) = genre {
            for k in 0..anneau.len() {
                let (a, b) = (anneau[k], anneau[(k + 1) % anneau.len()]);
                // Une limite commune à deux parcelles n'est close qu'une fois.
                let cle = |p: [f64; 2]| ((p[0] * 2.0).round() as i64, (p[1] * 2.0).round() as i64);
                let (u, v) = (cle(a), cle(b));
                if !vus.insert((u.min(v), u.max(v))) {
                    continue;
                }
                let long = longueur(k);
                if k == portail && long > PORTAIL + 2.0 {
                    let part = (long - PORTAIL) * 0.5 / long;
                    let vers = |t: f64| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                    tronçons(&mut out.clotures, genre, a, vers(part), &bati);
                    tronçons(&mut out.clotures, genre, vers(1.0 - part), b, &bati);
                } else {
                    tronçons(&mut out.clotures, genre, a, b, &bati);
                }
            }
        }
        // Un à quatre arbustes selon la taille, à l'écart des murs.
        let voulus = 1 + ((surface / 350.0) as u64).min(3);
        let mut poses = 0;
        for essai in 0..12 {
            if poses >= voulus {
                break;
            }
            let p = [
                bas[0] + (haut[0] - bas[0]) * tirage(graine, 3 * essai + 1),
                bas[1] + (haut[1] - bas[1]) * tirage(graine, 3 * essai + 2),
            ];
            if dans(anneau, p) && !bati.occupe(p, 2.0) {
                out.arbustes.push(Arbuste {
                    x: p[0],
                    y: p[1],
                    hauteur: 1.2 + 2.6 * tirage(graine, 3 * essai + 3),
                });
                poses += 1;
            }
        }
    }
    out
}

/// Ajoute les parties de `[a, b]` qui ne traversent aucun bâtiment (morceaux d'au moins 1,5 m).
fn tronçons(out: &mut Vec<Cloture>, genre: GenreCloture, a: [f64; 2], b: [f64; 2], bati: &Bati) {
    let long = (b[0] - a[0]).hypot(b[1] - a[1]);
    let n = (long / PAS).ceil().max(1.0) as usize;
    let point = |k: usize| {
        let t = k as f64 / n as f64;
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
    };
    let mut debut = None;
    for k in 0..=n {
        let libre = !bati.occupe(point(k), 0.3);
        if libre && debut.is_none() {
            debut = Some(k);
        }
        if (!libre || k == n)
            && let Some(d) = debut.take()
        {
            let fin = if libre { k } else { k - 1 };
            if (fin - d) as f64 * long / n as f64 >= 1.5 {
                out.push(Cloture {
                    genre,
                    a: point(d),
                    b: point(fin),
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn carre(x: f64, y: f64, c: f64) -> Vec<[f64; 2]> {
        vec![[x, y], [x + c, y], [x + c, y + c], [x, y + c]]
    }

    #[test]
    fn seules_les_parcelles_baties_de_taille_de_jardin_sont_closes() {
        let maison = carre(10.0, 10.0, 8.0);
        let parcelles = vec![
            carre(0.0, 0.0, 30.0),
            // Un champ avec un bâtiment et un jardin sans maison : rien.
            carre(500.0, 0.0, 200.0),
            carre(100.0, 0.0, 30.0),
        ];
        let grange = carre(590.0, 90.0, 10.0);
        let batis: Vec<&[[f64; 2]]> = vec![&maison, &grange];
        let j = jardins(&parcelles, &batis);
        assert!(!j.arbustes.is_empty() && j.arbustes.len() <= 4);
        for a in &j.arbustes {
            assert!(dans(&parcelles[0], [a.x, a.y]) && !dans(&maison, [a.x, a.y]));
        }
        assert!(j.clotures.iter().all(|c| c.a[0] <= 30.0 && c.b[0] <= 30.0));
        for v in &j.voitures {
            assert!(dans(&parcelles[0], [v.x, v.y]) && !dans(&maison, [v.x, v.y]));
        }
        // Reproductible.
        assert_eq!(jardins(&parcelles, &batis).clotures, j.clotures);
    }

    #[test]
    fn une_cloture_s_arrete_au_mur_d_une_maison() {
        let maison = carre(8.0, -4.0, 8.0);
        let batis: Vec<&[[f64; 2]]> = vec![&maison];
        let mut out = Vec::new();
        tronçons(
            &mut out,
            GenreCloture::Muret,
            [0.0, 0.0],
            [30.0, 0.0],
            &Bati::new(&batis),
        );
        assert_eq!(out.len(), 2);
        assert!(out[0].b[0] < 8.0 && out[1].a[0] > 16.0, "{out:?}");
    }
}
