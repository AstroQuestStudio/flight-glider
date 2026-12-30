//! Repères du paysage tirés de la BD TOPO® de l'IGN (Licence Ouverte Etalab 2.0, « Source : IGN ») : haies, murs,
//! éoliennes, antennes, clochers, croix, cheminées, pylônes et lignes électriques. Ce sont les repères qu'un pilote
//! cherche des yeux, et pour les lignes, des obstacles à voir avant de se poser aux champs.

use std::path::Path;

use serde_json::Value;

use crate::bati::number;
use crate::vegetation::{Feat, SolInfo, load_layer, read_lines};

/// Une haie : son axe, sa hauteur et sa largeur (m).
#[derive(Clone, Debug, PartialEq)]
pub struct Haie {
    pub id: String,
    pub ligne: Vec<[f64; 2]>,
    pub hauteur: f64,
    pub largeur: f64,
}

/// Ouvrages en ligne que le jeu dessine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GenreMur {
    Mur,
    Soutenement,
    Ruine,
    /// Clôtures des jardins, d'après le cadastre (voir `cadastre.rs`).
    Muret,
    Grillage,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mur {
    pub genre: GenreMur,
    pub ligne: Vec<[f64; 2]>,
}

/// Constructions repérées par un point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GenrePoint {
    Eolienne,
    Antenne,
    Clocher,
    Croix,
    Cheminee,
    ChateauDEau,
    Transformateur,
    Pylone,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub genre: GenrePoint,
    pub x: f64,
    pub y: f64,
    /// Hauteur (m) donnée par l'IGN, `None` si elle manque.
    pub hauteur: Option<f64>,
}

/// Une ligne électrique : son tracé entre supports.
#[derive(Clone, Debug, PartialEq)]
pub struct LigneElectrique {
    pub ligne: Vec<[f64; 2]>,
}

/// Tous les repères d'un site.
#[derive(Clone, Debug, Default)]
pub struct Reperes {
    pub haies: Vec<Haie>,
    pub murs: Vec<Mur>,
    pub points: Vec<Point>,
    pub lignes: Vec<LigneElectrique>,
    /// Voitures garées dans les jardins (voir `cadastre.rs`).
    pub voitures: Vec<crate::cadastre::Stationnement>,
}

/// Dossiers des cinq couches, à côté de `vegetation/`, avec la couche WFS et les attributs demandés.
pub const COUCHES: [(&str, &str, &str); 5] = [
    (
        "haies",
        "BDTOPO_V3:haie",
        "cleabs,hauteur,largeur,geometrie",
    ),
    (
        "constructions_lineaires",
        "BDTOPO_V3:construction_lineaire",
        "cleabs,nature,geometrie",
    ),
    (
        "constructions_ponctuelles",
        "BDTOPO_V3:construction_ponctuelle",
        "cleabs,nature,hauteur,geometrie",
    ),
    ("pylones", "BDTOPO_V3:pylone", "cleabs,hauteur,geometrie"),
    (
        "lignes_electriques",
        "BDTOPO_V3:ligne_electrique",
        "cleabs,voltage,geometrie",
    ),
];

fn positif(f: &Feat, cle: &str) -> Option<f64> {
    number(f.props.and_then(|p| p.get(cle))).filter(|&v| v > 0.0)
}

/// Point d'une géométrie `Point` (ou premier point d'un `MultiPoint`), dans le repère local.
fn point(f: &Feat) -> Option<[f64; 2]> {
    let mut c = f.geom.get("coordinates")?.as_array()?;
    if f.geom.get("type").and_then(Value::as_str) == Some("MultiPoint") {
        c = c.first()?.as_array()?;
    }
    Some([
        number(c.first())? - f.origin.0,
        number(c.get(1))? - f.origin.1,
    ])
}

/// Genre d'une construction ponctuelle d'après sa `nature` ; `None` : rien à dessiner.
pub fn genre_point(nature: &str) -> Option<GenrePoint> {
    Some(match nature {
        "Eolienne" => GenrePoint::Eolienne,
        "Antenne" => GenrePoint::Antenne,
        "Clocher" | "Minaret" => GenrePoint::Clocher,
        "Croix" | "Calvaire" => GenrePoint::Croix,
        "Cheminée" => GenrePoint::Cheminee,
        "Château d'eau" => GenrePoint::ChateauDEau,
        "Transformateur" => GenrePoint::Transformateur,
        _ => return None,
    })
}

fn genre_mur(nature: &str) -> Option<GenreMur> {
    Some(match nature {
        "Mur" => GenreMur::Mur,
        "Mur de soutènement" => GenreMur::Soutenement,
        "Ruines" => GenreMur::Ruine,
        _ => return None,
    })
}

fn boite(l: &[[f64; 2]]) -> Option<(f64, f64, f64, f64)> {
    l.iter().fold(None, |a, p| {
        Some(a.map_or(
            (p[0], p[1], p[0], p[1]),
            |(x0, y0, x1, y1): (f64, f64, f64, f64)| {
                (x0.min(p[0]), y0.min(p[1]), x1.max(p[0]), y1.max(p[1]))
            },
        ))
    })
}

/// Charge une couche ; un dossier absent ou illisible donne une liste vide (les repères sont facultatifs).
fn couche<T>(
    base: &Path,
    nom: &str,
    convertir: impl FnMut(&Feat, &mut Vec<T>, &mut SolInfo),
    bornes: impl Fn(&T) -> Option<(f64, f64, f64, f64)>,
) -> Vec<T> {
    let dir = base.join(nom);
    if !dir.is_dir() {
        return Vec::new();
    }
    match load_layer(&dir, convertir, bornes) {
        Ok((v, _)) => v,
        Err(e) => {
            eprintln!("repères « {nom} » illisibles : {e}");
            Vec::new()
        }
    }
}

/// Charge les repères rangés dans les dossiers de [`COUCHES`] sous `base`.
pub fn charger(base: &Path) -> Reperes {
    let haies = couche(
        base,
        "haies",
        |f, out, info| {
            let hauteur = positif(f, "hauteur").unwrap_or(3.0).clamp(1.0, 20.0);
            let largeur = positif(f, "largeur").unwrap_or(3.0).clamp(1.0, 15.0);
            for (k, ligne) in read_lines(f, info).into_iter().enumerate() {
                out.push(Haie {
                    id: f.part_id(k),
                    ligne,
                    hauteur,
                    largeur,
                });
            }
        },
        |h: &Haie| boite(&h.ligne),
    );
    let murs = couche(
        base,
        "constructions_lineaires",
        |f, out, info| {
            let Some(genre) = genre_mur(&f.nature()) else {
                return;
            };
            out.extend(
                read_lines(f, info)
                    .into_iter()
                    .map(|ligne| Mur { genre, ligne }),
            );
        },
        |m: &Mur| boite(&m.ligne),
    );
    let bornes_point = |p: &Point| Some((p.x, p.y, p.x, p.y));
    let mut points = couche(
        base,
        "constructions_ponctuelles",
        |f, out, info| {
            let Some(genre) = genre_point(&f.nature()) else {
                return;
            };
            match point(f) {
                Some([x, y]) => out.push(Point {
                    genre,
                    x,
                    y,
                    hauteur: positif(f, "hauteur"),
                }),
                None => info.invalid += 1,
            }
        },
        bornes_point,
    );
    points.extend(couche(
        base,
        "pylones",
        |f, out, info| match point(f) {
            Some([x, y]) => out.push(Point {
                genre: GenrePoint::Pylone,
                x,
                y,
                hauteur: positif(f, "hauteur"),
            }),
            None => info.invalid += 1,
        },
        bornes_point,
    ));
    let lignes = couche(
        base,
        "lignes_electriques",
        |f, out, info| {
            out.extend(
                read_lines(f, info)
                    .into_iter()
                    .map(|ligne| LigneElectrique { ligne }),
            );
        },
        |l: &LigneElectrique| boite(&l.ligne),
    );
    Reperes {
        voitures: Vec::new(),
        haies,
        murs,
        points,
        lignes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ecrire(base: &Path, couche: &str, features: &str) {
        let d = base.join(couche);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("origine.txt"), "origine_x=1000\norigine_y=2000\n").unwrap();
        std::fs::write(
            d.join("0_0.geojson"),
            format!(r#"{{"type":"FeatureCollection","features":[{features}]}}"#),
        )
        .unwrap();
    }

    #[test]
    fn les_couches_se_lisent_en_repere_local() {
        let base = std::env::temp_dir().join(format!("fg-reperes-{}", std::process::id()));
        ecrire(
            &base,
            "haies",
            r#"{"properties":{"cleabs":"h1","hauteur":6},"geometry":{"type":"LineString","coordinates":[[1000,2000],[1010,2000]]}}"#,
        );
        ecrire(
            &base,
            "constructions_ponctuelles",
            r#"{"properties":{"cleabs":"p1","nature":"Eolienne","hauteur":90},"geometry":{"type":"Point","coordinates":[1500,2500,0]}},
               {"properties":{"cleabs":"p2","nature":"Autre chose"},"geometry":{"type":"Point","coordinates":[1500,2500]}}"#,
        );
        ecrire(
            &base,
            "constructions_lineaires",
            r#"{"properties":{"cleabs":"m1","nature":"Pont"},"geometry":{"type":"LineString","coordinates":[[1000,2000],[1010,2000]]}},
               {"properties":{"cleabs":"m2","nature":"Mur"},"geometry":{"type":"LineString","coordinates":[[1000,2000],[1000,2010]]}}"#,
        );
        let r = charger(&base);
        std::fs::remove_dir_all(&base).ok();
        assert_eq!(r.haies.len(), 1);
        assert_eq!(r.haies[0].ligne, vec![[0.0, 0.0], [10.0, 0.0]]);
        assert_eq!((r.haies[0].hauteur, r.haies[0].largeur), (6.0, 3.0));
        assert_eq!(
            r.points,
            vec![Point {
                genre: GenrePoint::Eolienne,
                x: 500.0,
                y: 500.0,
                hauteur: Some(90.0)
            }]
        );
        assert_eq!(r.murs.len(), 1);
        assert_eq!(r.murs[0].genre, GenreMur::Mur);
        assert!(r.lignes.is_empty());
    }
}
