//! Végétation et eau réelles : forêts (`BDTOPO_V3:zone_de_vegetation`), surfaces d'eau
//! (`BDTOPO_V3:surface_hydrographique`) et tronçons de cours d'eau (`BDTOPO_V3:troncon_hydrographique`) de la BD TOPO®
//! de l'IGN (Licence Ouverte Etalab 2.0, mention « Source : IGN »), téléchargés par `tools/telecharger-sols.ps1` et
//! convertis en **repère local** (x est, y nord, origine = point de référence de `origine.txt`, comme le relief de
//! [`crate::real`] et les bâtiments de [`crate::bati`]).
//!
//! Disposition des dossiers de données (même que le bâti : `origine.txt` copié du relief, une tuile de 6,4 km par
//! fichier `<ix>_<iy>.geojson`, en Lambert-93 EPSG:2154) :
//! - `vegetation/` : `Polygon` / `MultiPolygon`, propriétés `cleabs`, `nature` ;
//! - `eau/` : `Polygon` / `MultiPolygon`, propriétés `cleabs`, `nature`, `persistance`, `position_par_rapport_au_sol` ;
//! - `cours_eau/` : `LineString` / `MultiLineString` (avec altitude Z, ignorée), propriétés `cleabs`, `nature`,
//!   `persistance`, `position_par_rapport_au_sol`, `classe_de_largeur`.
//!
//! Choix de modélisation :
//! - un objet à cheval sur deux tuiles figure dans les deux fichiers : dédoublonné par `cleabs` ;
//! - un `MultiPolygon` donne un objet par polygone (identifiant `cleabs`, puis `cleabs#1`, `cleabs#2`…) ; un objet
//!   sans `cleabs` reçoit l'identifiant `sans-cleabs#<n>` ;
//! - un polygone garde son anneau extérieur **et ses trous** (`rings[0]` = extérieur, le reste = trous) ; tous les
//!   anneaux sont orientés dans le sens trigonométrique, et l'appartenance se décide par la règle pair-impair
//!   ([`point_in_rings`]), qui ne dépend pas du sens ;
//! - la BD TOPO ne fournit **pas** de largeur numérique pour les tronçons, seulement `classe_de_largeur` (texte) :
//!   [`width_of_class`] la convertit en une largeur approchée (NON VÉRIFIÉ) ; une propriété numérique `largeur`
//!   l'emporterait si elle existait ;
//! - les tronçons dont `position_par_rapport_au_sol` est négatif (valeur `-1` observée, interprétée comme
//!   souterrain : INTERPRÉTATION non vérifiée dans la documentation IGN) sont écartés, car invisibles du ciel.
//!
//! Le code de lecture partagé (lecture de `origine.txt`, liste des fichiers, anneaux GeoJSON) vient de
//! [`crate::bati`].

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use fg_base::{hash_cell, unit};
use serde_json::Value;

use crate::bati::{MERGE_DIST, cell_of, number, open_dir, read_ring};

/// Largeur (m) d'un cours d'eau sans classe de largeur exploitable (`Sans objet`, `En attente de mise à jour`,
/// absente) : milieu de la plus petite classe (0 à 5 m), qui contient 527 des 575 tronçons des 4 tuiles autour de
/// Lyon-Corbas. NON VÉRIFIÉ : choix à l'estime.
pub const DEFAULT_RIVER_WIDTH: f64 = 2.5;

/// Plafond de sites de grille examinés par appel à [`scatter_trees`] (2^24) : au-delà (maille minuscule sur une très
/// grande cellule), l'appel est jugé pathologique et renvoie une liste vide plutôt que de bloquer.
pub const MAX_SITES: u64 = 1 << 24;

/// Un polygone de végétation (forêt, bois, haie, verger…), en repère local.
#[derive(Clone, Debug, PartialEq)]
pub struct Forest {
    /// `cleabs` de la BD TOPO (suffixé `#k` pour le k-ième polygone d'un `MultiPolygon`).
    pub id: String,
    /// Valeur brute de l'attribut `nature` (par exemple `Forêt fermée de feuillus`, `Bois`, `Haie`) ; vide si absent.
    pub nature: String,
    /// `rings[0]` : anneau extérieur ; les suivants : trous. Sans point répété (le dernier n'égale pas le premier).
    pub rings: Vec<Vec<[f64; 2]>>,
}

/// Une surface d'eau (plan d'eau, retenue, bassin, écoulement large…), en repère local. Même forme que [`Forest`].
#[derive(Clone, Debug, PartialEq)]
pub struct WaterBody {
    pub id: String,
    /// Valeur brute de `nature` (par exemple `Réservoir-bassin`, `Retenue`, `Mare`) ; vide si absent.
    pub nature: String,
    /// `rings[0]` : anneau extérieur ; les suivants : trous (îles).
    pub rings: Vec<Vec<[f64; 2]>>,
}

/// Un tronçon de cours d'eau, en repère local.
#[derive(Clone, Debug, PartialEq)]
pub struct River {
    pub id: String,
    /// Largeur approchée (m) : `largeur` si présente, sinon [`width_of_class`] de `classe_de_largeur`.
    pub width_m: f64,
    /// Polyligne (au moins 2 points distincts), dans le sens de saisie de la BD TOPO.
    pub line: Vec<[f64; 2]>,
}

/// Un arbre : position locale, hauteur et type.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tree {
    pub x: f64,
    pub y: f64,
    /// Hauteur (m).
    pub height_m: f64,
    /// 0 = feuillu, 1 = conifère.
    pub kind: u8,
}

/// Ce que contient un dossier chargé.
#[derive(Clone, Debug, PartialEq)]
pub struct SolInfo {
    /// Fichiers `.geojson` lus.
    pub files: usize,
    /// Objets gardés (polygones ou tronçons).
    pub items: usize,
    /// Objets ignorés car déjà vus dans une tuile voisine (même `cleabs`).
    pub duplicates: usize,
    /// Géométries ignorées (absentes, de mauvais type, anneau extérieur ou ligne dégénérés…).
    pub invalid: usize,
    /// Trous ignorés car dégénérés (surface nulle, moins de 3 points…).
    pub holes_dropped: usize,
    /// Tronçons souterrains écartés (cours d'eau seulement).
    pub underground: usize,
    /// Tronçons dont la largeur vient de [`DEFAULT_RIVER_WIDTH`] (cours d'eau seulement ; NON VÉRIFIÉ).
    pub width_default: usize,
    /// Nombre d'objets gardés par valeur de `nature` (valeur brute ; chaîne vide si absente).
    pub natures: BTreeMap<String, usize>,
    /// Origine du repère local en Lambert-93 (m).
    pub origin_l93: (f64, f64),
    /// Étendue des objets (x min, y min, x max, y max) dans le repère local (m) ; nulle si aucun objet.
    pub bounds: (f64, f64, f64, f64),
}

// ---------------------------------------------------------------------------------------------------------------
// Géométrie
// ---------------------------------------------------------------------------------------------------------------

/// Point dans un polygone à trous par la règle pair-impair : `rings[0]` est l'extérieur, les autres anneaux sont des
/// trous (la règle fonctionne quel que soit leur sens). Un point exactement sur un bord peut être classé des deux
/// côtés : sans importance pour de l'ensemencement d'arbres.
pub fn point_in_rings(rings: &[Vec<[f64; 2]>], x: f64, y: f64) -> bool {
    let mut inside = false;
    for ring in rings {
        let n = ring.len();
        let mut j = n.wrapping_sub(1);
        for i in 0..n {
            let (a, b) = (ring[i], ring[j]);
            if (a[1] > y) != (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0] {
                inside = !inside;
            }
            j = i;
        }
    }
    inside
}

/// Boîte englobante (x min, y min, x max, y max) d'un ensemble de points ; `None` s'il est vide.
fn bounds_of<'a>(points: impl Iterator<Item = &'a [f64; 2]>) -> Option<(f64, f64, f64, f64)> {
    points.fold(None, |acc, p| {
        Some(match acc {
            None => (p[0], p[1], p[0], p[1]),
            Some((x0, y0, x1, y1)) => (x0.min(p[0]), y0.min(p[1]), x1.max(p[0]), y1.max(p[1])),
        })
    })
}

impl Forest {
    /// Boîte englobante (x min, y min, x max, y max) de l'anneau extérieur ; `None` si `rings` est vide.
    pub fn bounds(&self) -> Option<(f64, f64, f64, f64)> {
        bounds_of(self.rings.first()?.iter())
    }

    /// Le point (x, y) est-il dans la forêt (trous exclus) ?
    pub fn contains(&self, x: f64, y: f64) -> bool {
        point_in_rings(&self.rings, x, y)
    }
}

impl WaterBody {
    /// Boîte englobante (x min, y min, x max, y max) de l'anneau extérieur ; `None` si `rings` est vide.
    pub fn bounds(&self) -> Option<(f64, f64, f64, f64)> {
        bounds_of(self.rings.first()?.iter())
    }

    /// Le point (x, y) est-il dans l'eau (îles exclues) ?
    pub fn contains(&self, x: f64, y: f64) -> bool {
        point_in_rings(&self.rings, x, y)
    }
}

impl River {
    /// Boîte englobante (x min, y min, x max, y max) de la polyligne ; `None` si elle est vide.
    pub fn bounds(&self) -> Option<(f64, f64, f64, f64)> {
        bounds_of(self.line.iter())
    }
}

/// Index spatial par cellules de `cell` mètres : chaque objet est rangé dans **toutes** les cellules que touche sa
/// boîte englobante (contrairement à [`crate::bati::grid`], qui range un bâtiment dans la seule cellule de son
/// centroïde : une forêt ou un cours d'eau s'étend sur plusieurs cellules). Les indices de chaque cellule sont
/// croissants. Table vide si `cell` n'est pas un nombre strictement positif.
fn grid_by_bounds(
    bounds: impl Iterator<Item = Option<(f64, f64, f64, f64)>>,
    cell: f64,
) -> HashMap<(i64, i64), Vec<usize>> {
    let mut map: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    if !(cell.is_finite() && cell > 0.0) {
        return map;
    }
    for (k, b) in bounds.enumerate() {
        let Some((x0, y0, x1, y1)) = b else { continue };
        let (c0, c1) = (cell_of(x0, y0, cell), cell_of(x1, y1, cell));
        for cx in c0.0..=c1.0 {
            for cy in c0.1..=c1.1 {
                map.entry((cx, cy)).or_default().push(k);
            }
        }
    }
    map
}

/// Index spatial des forêts (voir [`grid_by_bounds`]) ; la cellule est repérée par [`cell_of`].
pub fn forest_grid(forests: &[Forest], cell: f64) -> HashMap<(i64, i64), Vec<usize>> {
    grid_by_bounds(forests.iter().map(Forest::bounds), cell)
}

/// Index spatial des surfaces d'eau (voir [`forest_grid`]).
pub fn water_grid(water: &[WaterBody], cell: f64) -> HashMap<(i64, i64), Vec<usize>> {
    grid_by_bounds(water.iter().map(WaterBody::bounds), cell)
}

/// Index spatial des tronçons de cours d'eau (voir [`forest_grid`]).
pub fn river_grid(rivers: &[River], cell: f64) -> HashMap<(i64, i64), Vec<usize>> {
    grid_by_bounds(rivers.iter().map(River::bounds), cell)
}

// ---------------------------------------------------------------------------------------------------------------
// Nature → arbres
// ---------------------------------------------------------------------------------------------------------------

/// Ce qu'on plante pour une valeur de `nature` : type et fourchette de hauteurs.
///
/// **Toutes les valeurs ci-dessous sont NON VÉRIFIÉES** : ce sont des ordres de grandeur choisis à l'estime (la BD
/// TOPO ne donne aucune hauteur de végétation), à remplacer par des mesures (par exemple le MNH LiDAR HD de l'IGN)
/// avant de présenter quoi que ce soit comme réaliste.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TreeProfile {
    /// `Some(0)` feuillu, `Some(1)` conifère ; `None` : mélange (une chance sur deux par arbre).
    pub kind: Option<u8>,
    /// Hauteur minimale (m).
    pub min_height_m: f64,
    /// Hauteur maximale (m).
    pub max_height_m: f64,
}

/// Minuscules sans accents, pour comparer les valeurs de `nature` sans dépendre de la casse ni de l'accentuation.
fn fold(s: &str) -> String {
    s.trim()
        .chars()
        .flat_map(|c| c.to_lowercase())
        .map(|c| match c {
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'à' | 'â' | 'ä' => 'a',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

/// Profil d'arbres d'une valeur de `nature` de `zone_de_vegetation`, ou `None` quand il n'y a pas d'arbres de haute
/// tige à planter (`Haie`, `Vigne`, `Verger`, `Lande ligneuse` : végétation basse). Valeurs NON VÉRIFIÉES (voir
/// [`TreeProfile`]) :
///
/// | `nature`                    | type      | hauteur (m) |
/// |-----------------------------|-----------|-------------|
/// | `Forêt fermée de feuillus`  | feuillu   | 12 à 25     |
/// | `Forêt fermée de conifères` | conifère  | 12 à 25     |
/// | `Forêt fermée mixte`        | mélange   | 12 à 25     |
/// | `Forêt ouverte`             | mélange   | 8 à 15      |
/// | `Bois`                      | mélange   | 8 à 20      |
/// | `Peupleraie`                | feuillu   | 18 à 25     |
/// | autre valeur `Forêt…`       | mélange   | 8 à 20      |
///
/// Toute autre valeur (y compris absente) donne `None` : on ne plante pas d'arbres sur une nature inconnue.
pub fn tree_profile(nature: &str) -> Option<TreeProfile> {
    let p = |kind, min_height_m, max_height_m| {
        Some(TreeProfile {
            kind,
            min_height_m,
            max_height_m,
        })
    };
    match fold(nature).as_str() {
        "foret fermee de feuillus" => p(Some(0), 12.0, 25.0),
        "foret fermee de coniferes" => p(Some(1), 12.0, 25.0),
        "foret fermee mixte" => p(None, 12.0, 25.0),
        "foret ouverte" => p(None, 8.0, 15.0),
        "bois" => p(None, 8.0, 20.0),
        "peupleraie" => p(Some(0), 18.0, 25.0),
        n if n.starts_with("foret") => p(None, 8.0, 20.0),
        _ => None,
    }
}

/// Répartit des arbres dans la partie de `forest` qui tombe dans `cell` = (x min, y min, x max, y max) en repère
/// local (cellule **semi-ouverte** : `x min <= x < x max`, `y min <= y < y max`).
///
/// Méthode : grille de pas `spacing_m` ancrée à l'origine du repère local, **un arbre candidat par case**, placé dans
/// la case à une position tirée par `fg_base::hash_cell(seed, i, j, sel)` (jitter de 10 % à 90 % de la case, pour
/// éviter deux arbres collés), gardé s'il est dans le polygone (trous exclus) et dans `cell`. La position, la
/// hauteur et le type d'un arbre ne dépendent que de `(seed, i, j)`, du polygone et de `nature` : jamais de `cell`.
/// Deux cellules voisines (partageant une arête, intervalles semi-ouverts) ne dupliquent donc aucun arbre et n'en
/// perdent aucun, et le résultat est identique d'un appel à l'autre (pas de générateur aléatoire). La densité est
/// d'environ un arbre par `spacing_m²` de forêt.
///
/// Type et hauteur : voir [`tree_profile`] (valeurs NON VÉRIFIÉES) ; une `nature` sans profil, un `spacing_m` ou une
/// `cell` invalide (non fini, ≤ 0, vide), ou plus de [`MAX_SITES`] cases à examiner donnent une liste vide.
/// Coût : O(cases × sommets) ; appeler avec des cellules de quelques centaines de mètres (et [`forest_grid`] pour
/// n'examiner que les forêts qui touchent la cellule).
pub fn scatter_trees(
    forest: &Forest,
    cell: (f64, f64, f64, f64),
    spacing_m: f64,
    seed: u64,
) -> Vec<Tree> {
    let (cx0, cy0, cx1, cy1) = cell;
    let valid = [cx0, cy0, cx1, cy1, spacing_m]
        .iter()
        .all(|v| v.is_finite())
        && spacing_m > 0.0
        && cx1 > cx0
        && cy1 > cy0;
    let (Some(profile), Some((fx0, fy0, fx1, fy1)), true) =
        (tree_profile(&forest.nature), forest.bounds(), valid)
    else {
        return Vec::new();
    };
    // Partie de la cellule qui touche la boîte de la forêt.
    let (x0, y0, x1, y1) = (cx0.max(fx0), cy0.max(fy0), cx1.min(fx1), cy1.min(fy1));
    if x0 > x1 || y0 > y1 {
        return Vec::new();
    }
    let site = |v: f64| (v / spacing_m).floor() as i64;
    let (i0, i1, j0, j1) = (site(x0), site(x1), site(y0), site(y1));
    let count = (i1 - i0 + 1) as u64 * (j1 - j0 + 1) as u64;
    if count > MAX_SITES {
        return Vec::new();
    }
    let mut trees = Vec::new();
    for i in i0..=i1 {
        for j in j0..=j1 {
            let jitter = |sel: i64| 0.1 + 0.8 * unit(hash_cell(seed, i, j, sel));
            let x = (i as f64 + jitter(0)) * spacing_m;
            let y = (j as f64 + jitter(1)) * spacing_m;
            if x < cx0 || x >= cx1 || y < cy0 || y >= cy1 || !forest.contains(x, y) {
                continue;
            }
            let height_m = profile.min_height_m
                + (profile.max_height_m - profile.min_height_m) * unit(hash_cell(seed, i, j, 2));
            let kind = profile
                .kind
                .unwrap_or(u8::from(unit(hash_cell(seed, i, j, 3)) < 0.5));
            trees.push(Tree {
                x,
                y,
                height_m,
                kind,
            });
        }
    }
    trees
}

/// Canopée mesurée (m) au-dessous de laquelle un emplacement d'arbre est une clairière : pas d'arbre.
pub const CANOPY_MIN_M: f64 = 2.0;
/// Hauteur maximale (m) retenue pour un arbre, et minimale pour un arbre gardé.
pub const CANOPY_MAX_M: f64 = 45.0;
pub const CANOPY_FLOOR_M: f64 = 3.0;

/// Ajuste des arbres répartis par [`scatter_trees`] d'après une **canopée mesurée** (modèle numérique de hauteur de
/// végétation, MNH LiDAR HD de l'IGN) : un emplacement où la canopée est au-dessous de [`CANOPY_MIN_M`] est une clairière
/// (l'arbre disparaît), sinon la hauteur de l'arbre devient celle de la canopée (bornée à
/// [[`CANOPY_FLOOR_M`], [`CANOPY_MAX_M`]]). Une valeur non finie (pas de donnée à cet endroit) laisse l'arbre inchangé.
/// Déterministe : même entrée, même sortie.
pub fn apply_canopy(trees: Vec<Tree>, canopy: &dyn fg_base::Ground) -> Vec<Tree> {
    trees
        .into_iter()
        .filter_map(|mut t| {
            let h = canopy.height(t.x, t.y);
            if !h.is_finite() {
                return Some(t);
            }
            if h < CANOPY_MIN_M {
                return None;
            }
            t.height_m = h.clamp(CANOPY_FLOOR_M, CANOPY_MAX_M);
            Some(t)
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------------------------
// Cours d'eau : largeur
// ---------------------------------------------------------------------------------------------------------------

/// Largeur approchée (m) d'une `classe_de_largeur` de la BD TOPO : milieu de la classe. NON VÉRIFIÉ : choix à
/// l'estime ; les classes vues sur les 4 tuiles de Lyon-Corbas sont `Entre 0 et 5 m` (2,5), `Entre 5 et 15 m` (10),
/// `Plus de 50 m` (60, arbitraire : la classe est ouverte), `Sans objet` et `En attente de mise à jour` (défaut). La
/// classe `Entre 15 et 50 m` (30) n'a pas été rencontrée : sa valeur est supposée d'après la progression des classes.
pub fn width_of_class(class: &str) -> f64 {
    class_width(class).unwrap_or(DEFAULT_RIVER_WIDTH)
}

/// Largeur d'une classe reconnue, `None` pour toute autre valeur.
fn class_width(class: &str) -> Option<f64> {
    let c = fold(class);
    if c.contains("plus de 50") {
        Some(60.0)
    } else if c.contains("entre 15 et 50") {
        Some(30.0)
    } else if c.contains("entre 5 et 15") {
        Some(10.0)
    } else if c.contains("entre 0 et 5") {
        Some(2.5)
    } else {
        None
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Lecture
// ---------------------------------------------------------------------------------------------------------------

/// Un objet GeoJSON à convertir : identifiant déjà attribué, propriétés, géométrie non nulle.
pub(crate) struct Feat<'a> {
    pub(crate) id: String,
    pub(crate) props: Option<&'a Value>,
    pub(crate) geom: &'a Value,
    pub(crate) origin: (f64, f64),
}

impl Feat<'_> {
    pub(crate) fn text(&self, key: &str) -> Option<&str> {
        self.props?.get(key)?.as_str()
    }

    pub(crate) fn nature(&self) -> String {
        self.text("nature").unwrap_or_default().to_string()
    }

    /// Identifiant du k-ième morceau d'un objet multiple.
    pub(crate) fn part_id(&self, k: usize) -> String {
        if k == 0 {
            self.id.clone()
        } else {
            format!("{}#{k}", self.id)
        }
    }
}

/// Polygones d'une géométrie `Polygon` ou `MultiPolygon` : liste d'anneaux par polygone (extérieur d'abord). Les
/// polygones dont l'extérieur est invalide comptent dans `info.invalid`, les trous invalides dans
/// `info.holes_dropped`.
pub(crate) fn read_polygons(f: &Feat, info: &mut SolInfo) -> Vec<Vec<Vec<[f64; 2]>>> {
    let coords = f.geom.get("coordinates");
    let polygons: Vec<&Value> = match f.geom.get("type").and_then(Value::as_str) {
        Some("Polygon") => coords.into_iter().collect(),
        Some("MultiPolygon") => coords
            .and_then(Value::as_array)
            .map(|a| a.iter().collect())
            .unwrap_or_default(),
        _ => {
            info.invalid += 1;
            return Vec::new();
        }
    };
    if polygons.is_empty() {
        info.invalid += 1;
    }
    let mut out = Vec::new();
    for poly in polygons {
        let mut rings = poly.as_array().map(|r| r.iter()).into_iter().flatten();
        match rings.next().and_then(|outer| read_ring(outer, f.origin)) {
            Some(outer) => {
                let mut all = vec![outer];
                for hole in rings {
                    match read_ring(hole, f.origin) {
                        Some(h) => all.push(h),
                        None => info.holes_dropped += 1,
                    }
                }
                out.push(all);
            }
            None => info.invalid += 1,
        }
    }
    out
}

/// Ligne GeoJSON (Lambert-93, 2 ou 3 coordonnées par point) → polyligne locale sans points consécutifs confondus ;
/// `None` si elle a moins de deux points distincts ou si une coordonnée n'est pas un nombre.
fn read_line(v: &Value, origin: (f64, f64)) -> Option<Vec<[f64; 2]>> {
    let mut line: Vec<[f64; 2]> = Vec::new();
    for pt in v.as_array()? {
        let c = pt.as_array()?;
        let p = [number(c.first())? - origin.0, number(c.get(1))? - origin.1];
        if line
            .last()
            .is_none_or(|q| (q[0] - p[0]).hypot(q[1] - p[1]) >= MERGE_DIST)
        {
            line.push(p);
        }
    }
    (line.len() >= 2).then_some(line)
}

/// Lignes d'une géométrie `LineString` ou `MultiLineString` (invalides comptées dans `info.invalid`).
pub(crate) fn read_lines(f: &Feat, info: &mut SolInfo) -> Vec<Vec<[f64; 2]>> {
    let coords = f.geom.get("coordinates");
    let lines: Vec<&Value> = match f.geom.get("type").and_then(Value::as_str) {
        Some("LineString") => coords.into_iter().collect(),
        Some("MultiLineString") => coords
            .and_then(Value::as_array)
            .map(|a| a.iter().collect())
            .unwrap_or_default(),
        _ => {
            info.invalid += 1;
            return Vec::new();
        }
    };
    if lines.is_empty() {
        info.invalid += 1;
    }
    let mut out = Vec::new();
    for l in lines {
        match read_line(l, f.origin) {
            Some(line) => out.push(line),
            None => info.invalid += 1,
        }
    }
    out
}

/// Charge un dossier : lit chaque fichier, dédoublonne par `cleabs`, confie chaque objet non dédoublonné à `convert`
/// (qui ajoute ses objets à la sortie et met `info` à jour), puis calcule l'étendue avec `bounds`.
pub(crate) fn load_layer<T>(
    dir: &Path,
    mut convert: impl FnMut(&Feat, &mut Vec<T>, &mut SolInfo),
    bounds: impl Fn(&T) -> Option<(f64, f64, f64, f64)>,
) -> Result<(Vec<T>, SolInfo), String> {
    let (origin, files) = open_dir(dir)?;
    let mut info = SolInfo {
        files: files.len(),
        items: 0,
        duplicates: 0,
        invalid: 0,
        holes_dropped: 0,
        underground: 0,
        width_default: 0,
        natures: BTreeMap::new(),
        origin_l93: origin,
        bounds: (0.0, 0.0, 0.0, 0.0),
    };
    let mut out: Vec<T> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut anonymous = 0usize;
    for path in &files {
        let bytes = std::fs::read(path).map_err(|e| format!("{} : {e}", path.display()))?;
        let root: Value = serde_json::from_slice(&bytes)
            .map_err(|e| format!("{} : JSON invalide : {e}", path.display()))?;
        let features = root
            .get("features")
            .and_then(Value::as_array)
            .ok_or_else(|| format!("{} : pas de tableau `features`", path.display()))?;
        for feature in features {
            let props = feature.get("properties");
            let id = match props.and_then(|p| p.get("cleabs")).and_then(Value::as_str) {
                Some(id) => {
                    if !seen.insert(id.to_string()) {
                        info.duplicates += 1;
                        continue;
                    }
                    id.to_string()
                }
                None => {
                    anonymous += 1;
                    format!("sans-cleabs#{anonymous}")
                }
            };
            let Some(geom) = feature.get("geometry").filter(|g| !g.is_null()) else {
                info.invalid += 1;
                continue;
            };
            let feat = Feat {
                id,
                props,
                geom,
                origin,
            };
            convert(&feat, &mut out, &mut info);
        }
    }
    info.items = out.len();
    let mut all: Option<(f64, f64, f64, f64)> = None;
    for (x0, y0, x1, y1) in out.iter().filter_map(&bounds) {
        all = Some(match all {
            None => (x0, y0, x1, y1),
            Some((a, b, c, d)) => (a.min(x0), b.min(y0), c.max(x1), d.max(y1)),
        });
    }
    info.bounds = all.unwrap_or((0.0, 0.0, 0.0, 0.0));
    Ok((out, info))
}

/// Charge les zones de végétation d'un dossier `vegetation/` (voir l'en-tête du module). Les géométries invalides
/// sont comptées dans [`SolInfo::invalid`] et ignorées ; un fichier illisible ou qui n'est pas du GeoJSON est une
/// erreur (jamais une panique).
pub fn load_forests(dir: &Path) -> Result<(Vec<Forest>, SolInfo), String> {
    load_layer(
        dir,
        |f, out, info| {
            let nature = f.nature();
            for (k, rings) in read_polygons(f, info).into_iter().enumerate() {
                *info.natures.entry(nature.clone()).or_default() += 1;
                out.push(Forest {
                    id: f.part_id(k),
                    nature: nature.clone(),
                    rings,
                });
            }
        },
        Forest::bounds,
    )
}

/// Charge les surfaces d'eau d'un dossier `eau/` (voir [`load_forests`]).
pub fn load_water(dir: &Path) -> Result<(Vec<WaterBody>, SolInfo), String> {
    load_layer(
        dir,
        |f, out, info| {
            let nature = f.nature();
            for (k, rings) in read_polygons(f, info).into_iter().enumerate() {
                *info.natures.entry(nature.clone()).or_default() += 1;
                out.push(WaterBody {
                    id: f.part_id(k),
                    nature: nature.clone(),
                    rings,
                });
            }
        },
        WaterBody::bounds,
    )
}

/// Charge les tronçons de cours d'eau d'un dossier `cours_eau/` (voir [`load_forests`]). Les tronçons souterrains
/// (`position_par_rapport_au_sol` négatif) sont écartés et comptés dans [`SolInfo::underground`].
pub fn load_rivers(dir: &Path) -> Result<(Vec<River>, SolInfo), String> {
    load_layer(
        dir,
        |f, out, info| {
            // `position_par_rapport_au_sol` est un texte (`"0"`, `"-1"`) dans la réponse de la Géoplateforme.
            let position = f
                .props
                .and_then(|p| p.get("position_par_rapport_au_sol"))
                .and_then(|v| {
                    v.as_f64()
                        .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
                });
            if position.is_some_and(|v| v < 0.0) {
                info.underground += 1;
                return;
            }
            let nature = f.nature();
            let (width_m, defaulted) = match number(f.props.and_then(|p| p.get("largeur"))) {
                Some(w) if w > 0.0 => (w, false),
                _ => match f.text("classe_de_largeur").and_then(class_width) {
                    Some(w) => (w, false),
                    None => (DEFAULT_RIVER_WIDTH, true),
                },
            };
            for (k, line) in read_lines(f, info).into_iter().enumerate() {
                *info.natures.entry(nature.clone()).or_default() += 1;
                info.width_default += usize::from(defaulted);
                out.push(River {
                    id: f.part_id(k),
                    width_m,
                    line,
                });
            }
        },
        River::bounds,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// Canopée d'essai : une fonction de la position.
    struct Canopy<F: Fn(f64, f64) -> f64 + Send + Sync>(F);
    impl<F: Fn(f64, f64) -> f64 + Send + Sync> fg_base::Ground for Canopy<F> {
        fn height(&self, x: f64, y: f64) -> f64 {
            (self.0)(x, y)
        }
    }

    fn arbre(x: f64, y: f64, h: f64) -> Tree {
        Tree {
            x,
            y,
            height_m: h,
            kind: 0,
        }
    }

    #[test]
    fn la_canopee_mesuree_pose_la_hauteur_et_vide_les_clairieres() {
        // Clairière à x < 0 (0,5 m), arbres de 12 m ailleurs, un géant de 80 m (artefact) à y > 100.
        let c = Canopy(|x, y| {
            if x < 0.0 {
                0.5
            } else if y > 100.0 {
                80.0
            } else {
                12.0
            }
        });
        let trees = vec![
            arbre(-5.0, 0.0, 20.0),
            arbre(5.0, 0.0, 20.0),
            arbre(5.0, 200.0, 20.0),
        ];
        let out = apply_canopy(trees, &c);
        assert_eq!(out.len(), 2, "la clairière retire un arbre");
        assert_eq!(
            out[0].height_m, 12.0,
            "la hauteur mesurée remplace la hauteur d'essai"
        );
        assert_eq!(out[1].height_m, CANOPY_MAX_M, "bornée à 45 m");
    }

    #[test]
    fn une_canopee_basse_mais_non_nulle_donne_au_moins_trois_metres() {
        let c = Canopy(|_, _| 2.2);
        let out = apply_canopy(vec![arbre(0.0, 0.0, 20.0)], &c);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].height_m, CANOPY_FLOOR_M);
    }

    #[test]
    fn sans_donnee_les_arbres_restent_inchanges() {
        let c = Canopy(|_, _| f64::NAN);
        let trees = vec![arbre(1.0, 2.0, 14.0), arbre(3.0, 4.0, 9.0)];
        assert_eq!(apply_canopy(trees.clone(), &c), trees);
        // Infini : pas une mesure non plus.
        let c = Canopy(|_, _| f64::INFINITY);
        assert_eq!(apply_canopy(trees.clone(), &c), trees);
        // Liste vide.
        assert!(apply_canopy(Vec::new(), &c).is_empty());
    }

    #[test]
    fn la_canopee_est_deterministe() {
        let c = Canopy(|x, y| 5.0 + (x * 0.1).sin() * 3.0 + (y * 0.07).cos() * 2.0);
        let trees: Vec<Tree> = (0..50)
            .map(|i| arbre(i as f64 * 7.0, i as f64 * 3.0, 15.0))
            .collect();
        assert_eq!(apply_canopy(trees.clone(), &c), apply_canopy(trees, &c));
    }

    fn temp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fg-zone-veg-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(
            d.join("origine.txt"),
            "origine_x=1000\norigine_y=2000\nmaille=25\ncellules=256\n",
        )
        .unwrap();
        d
    }

    /// Dossier contenant les tuiles données (nom de fichier, contenu).
    fn dir_with(name: &str, tiles: &[(&str, &str)]) -> PathBuf {
        let d = temp_dir(name);
        for (file, content) in tiles {
            std::fs::write(d.join(file), content).unwrap();
        }
        d
    }

    fn square(x: f64, y: f64, w: f64) -> Vec<[f64; 2]> {
        vec![[x, y], [x + w, y], [x + w, y + w], [x, y + w]]
    }

    /// Forêt carrée de 100 m de côté en (0, 0) avec un trou carré de 40 m en (30, 30).
    fn holed(nature: &str) -> Forest {
        Forest {
            id: "T".into(),
            nature: nature.into(),
            rings: vec![square(0.0, 0.0, 100.0), square(30.0, 30.0, 40.0)],
        }
    }

    // Tuile A : Polygon avec trou (coordonnées 3D), MultiPolygon de deux polygones, plus des géométries invalides.
    const TUILE_A: &str = r#"{"type":"FeatureCollection","features":[
      {"type":"Feature","geometry":{"type":"MultiPolygon","coordinates":[[
          [[1000,2000],[1100,2000],[1100,2100],[1000,2100],[1000,2000]],
          [[1030,2030],[1070,2030],[1070,2070],[1030,2070],[1030,2030]]]]},
       "properties":{"cleabs":"A","nature":"Forêt fermée de feuillus"}},
      {"type":"Feature","geometry":{"type":"MultiPolygon","coordinates":[
          [[[1200,2000],[1250,2000],[1250,2050],[1200,2050],[1200,2000]]],
          [[[1300,2000],[1300,2050],[1350,2050],[1350,2000],[1300,2000]]]]},
       "properties":{"cleabs":"B","nature":"Bois"}},
      {"type":"Feature","geometry":{"type":"Polygon","coordinates":[
          [[1400,2000],[1450,2000],[1450,2050],[1400,2050],[1400,2000]],
          [[1410,2010],[1410,2010],[1410,2010],[1410,2010]]]},
       "properties":{"cleabs":"C","nature":"Haie"}},
      {"type":"Feature","geometry":{"type":"Polygon","coordinates":[[[0,0],[1,1],[0,0]]]},"properties":{"cleabs":"D"}},
      {"type":"Feature","geometry":{"type":"Point","coordinates":[1,2]},"properties":{"cleabs":"E"}},
      {"type":"Feature","geometry":null,"properties":{"cleabs":"F"}},
      {"type":"Feature","geometry":{"type":"Polygon","coordinates":[[[1,"x"],[2,3]]]},"properties":{"cleabs":"G"}},
      {"type":"Feature","geometry":{"type":"MultiPolygon","coordinates":[]},"properties":{"cleabs":"H"}},
      {"type":"Feature","geometry":{"type":"Polygon","coordinates":[[[1500,2000],[1550,2000],[1550,2050],[1500,2050]]]},
       "properties":{}},
      42
    ]}"#;

    // Tuile B : la forêt A à nouveau (à cheval sur la limite) et une peupleraie.
    const TUILE_B: &str = r#"{"type":"FeatureCollection","features":[
      {"type":"Feature","geometry":{"type":"Polygon","coordinates":[
          [[1000,2000],[1100,2000],[1100,2100],[1000,2100],[1000,2000]]]},
       "properties":{"cleabs":"A","nature":"Forêt fermée de feuillus"}},
      {"type":"Feature","geometry":{"type":"Polygon","coordinates":[
          [[1600,2000],[1650,2000],[1650,2050],[1600,2050],[1600,2000]]]},
       "properties":{"cleabs":"P","nature":"Peupleraie"}}
    ]}"#;

    #[test]
    fn le_chargement_des_forets_garde_les_trous_et_decoupe_les_multipolygones() {
        let d = dir_with(
            "forets",
            &[("0_0.geojson", TUILE_A), ("1_0.geojson", TUILE_B)],
        );
        let (fs, info) = load_forests(&d).unwrap();
        let _ = std::fs::remove_dir_all(&d);
        let ids: Vec<&str> = fs.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(ids, ["A", "B", "B#1", "C", "sans-cleabs#1", "P"], "{fs:?}");
        assert_eq!(info.files, 2);
        assert_eq!(info.items, 6);
        assert_eq!(info.origin_l93, (1000.0, 2000.0));
        // A de la tuile B : doublon. D (surface nulle), E (Point), F (null), G (coordonnée texte), H (vide), 42 (pas un
        // objet) : invalides.
        assert_eq!(info.duplicates, 1);
        assert_eq!(info.invalid, 6);
        // Le trou dégénéré de C est ignoré, celui de A est gardé.
        assert_eq!(info.holes_dropped, 1);
        assert_eq!(fs[0].rings.len(), 2);
        assert_eq!(fs[3].rings.len(), 1);
        // Conversion Lambert-93 → local (x − 1000, y − 2000), anneaux sans point répété, tous trigonométriques.
        assert_eq!(fs[0].rings[0], square(0.0, 0.0, 100.0));
        assert_eq!(fs[0].rings[1], square(30.0, 30.0, 40.0));
        assert_eq!(fs[1].rings[0][0], [200.0, 0.0]);
        // B#1 est donné dans le sens horaire : remis à l'endroit (le premier point change, la boîte non).
        assert_eq!(fs[2].bounds(), Some((300.0, 0.0, 350.0, 50.0)));
        for ring in fs.iter().flat_map(|f| &f.rings) {
            assert!(crate::bati::signed_area(ring) > 0.0, "{ring:?}");
        }
        assert_eq!(fs[0].nature, "Forêt fermée de feuillus");
        assert_eq!(info.natures["Bois"], 2);
        assert_eq!(info.natures["Haie"], 1);
        assert_eq!(info.natures[""], 1);
        assert_eq!(info.bounds, (0.0, 0.0, 650.0, 100.0));
    }

    #[test]
    fn le_chargement_de_l_eau_est_le_meme() {
        let d = dir_with("eau", &[("0_0.geojson", TUILE_A), ("1_0.geojson", TUILE_B)]);
        let (ws, info) = load_water(&d).unwrap();
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(ws.len(), 6);
        assert_eq!(info.duplicates, 1);
        assert_eq!(ws[0].rings.len(), 2);
        assert!(!ws[0].contains(50.0, 50.0), "l'île est exclue");
        assert!(ws[0].contains(10.0, 10.0));
    }

    #[test]
    fn point_dans_un_polygone_avec_trou() {
        let f = holed("Bois");
        assert!(f.contains(10.0, 10.0));
        assert!(f.contains(95.0, 50.0));
        assert!(f.contains(50.0, 25.0), "sous le trou");
        assert!(!f.contains(50.0, 50.0), "dans le trou");
        assert!(!f.contains(-1.0, 50.0));
        assert!(!f.contains(50.0, 101.0));
        assert!(!f.contains(f64::NAN, 5.0));
        assert!(!point_in_rings(&[], 0.0, 0.0));
        // Même résultat si le trou est orienté dans l'autre sens.
        let mut g = f.clone();
        g.rings[1].reverse();
        for (x, y) in [(10.0, 10.0), (50.0, 50.0), (50.0, 25.0), (150.0, 5.0)] {
            assert_eq!(f.contains(x, y), g.contains(x, y));
        }
        // Concave : un L.
        let l = Forest {
            id: "L".into(),
            nature: "Bois".into(),
            rings: vec![vec![
                [0.0, 0.0],
                [20.0, 0.0],
                [20.0, 10.0],
                [10.0, 10.0],
                [10.0, 20.0],
                [0.0, 20.0],
            ]],
        };
        assert!(l.contains(5.0, 15.0) && l.contains(15.0, 5.0));
        assert!(!l.contains(15.0, 15.0));
    }

    fn trees_key(t: &Tree) -> (u64, u64) {
        (t.x.to_bits(), t.y.to_bits())
    }

    #[test]
    fn l_ensemencement_est_deterministe() {
        let f = holed("Forêt fermée mixte");
        let cell = (0.0, 0.0, 100.0, 100.0);
        let a = scatter_trees(&f, cell, 4.0, 7);
        let b = scatter_trees(&f, cell, 4.0, 7);
        assert!(!a.is_empty());
        assert_eq!(a, b);
        // Un autre germe change la répartition.
        assert_ne!(a, scatter_trees(&f, cell, 4.0, 8));
        // Le contenu ne dépend pas de la cellule demandée : une cellule plus large donne les mêmes arbres dedans.
        let wide = scatter_trees(&f, (-500.0, -500.0, 500.0, 500.0), 4.0, 7);
        assert_eq!(a, wide);
    }

    #[test]
    fn les_arbres_sont_dans_le_polygone_hors_du_trou_et_dans_la_cellule() {
        let f = holed("Forêt fermée mixte");
        let cell = (10.0, 20.0, 90.0, 80.0);
        let trees = scatter_trees(&f, cell, 3.0, 1);
        assert!(trees.len() > 100, "{}", trees.len());
        for t in &trees {
            assert!(f.contains(t.x, t.y), "{t:?}");
            assert!(!(30.0..70.0).contains(&t.x) || !(30.0..70.0).contains(&t.y));
            assert!(t.x >= cell.0 && t.x < cell.2 && t.y >= cell.1 && t.y < cell.3);
            assert!((12.0..25.0).contains(&t.height_m), "{t:?}");
            assert!(t.kind <= 1);
        }
        // Densité : environ 1 arbre par 9 m² (surface : 80 × 60 moins le trou 40 × 40 = 3 200 m²).
        let expected = 3200.0 / 9.0;
        assert!(
            (trees.len() as f64 - expected).abs() < 0.2 * expected,
            "{} arbres au lieu de ~{expected}",
            trees.len()
        );
        // Mélange : les deux types sont présents.
        assert!(trees.iter().any(|t| t.kind == 0) && trees.iter().any(|t| t.kind == 1));
    }

    /// Deux cellules voisines (ou une partition en plusieurs cellules aux bords quelconques) redonnent exactement les
    /// arbres de la cellule réunie : pas de doublon, pas de trou.
    #[test]
    fn des_cellules_voisines_ne_dupliquent_ni_ne_perdent_d_arbre() {
        let f = holed("Bois");
        let whole = scatter_trees(&f, (0.0, 0.0, 100.0, 100.0), 4.0, 42);
        assert!(whole.len() > 100);
        // Deux moitiés.
        let left = scatter_trees(&f, (0.0, 0.0, 50.0, 100.0), 4.0, 42);
        let right = scatter_trees(&f, (50.0, 0.0, 100.0, 100.0), 4.0, 42);
        assert_eq!(left.len() + right.len(), whole.len());
        // Une partition en 3 × 3 cellules dont les bords ne tombent pas sur la grille d'arbres.
        let partition = |cuts: [f64; 4]| -> Vec<Tree> {
            let mut all = Vec::new();
            for x in cuts.windows(2) {
                for y in cuts.windows(2) {
                    all.extend(scatter_trees(&f, (x[0], y[0], x[1], y[1]), 4.0, 42));
                }
            }
            all
        };
        let parts = partition([0.0, 100.0 / 3.0, 200.0 / 3.0, 100.0]);
        // Bords exactement sur des nœuds de la grille d'arbres (multiples de 4) : cas limite des intervalles
        // semi-ouverts.
        let parts_on_grid = partition([0.0, 36.0, 64.0, 100.0]);
        let mut want: Vec<Tree> = whole.clone();
        want.sort_by_key(trees_key);
        for mut got in [parts, parts_on_grid, [left, right].concat()] {
            got.sort_by_key(trees_key);
            assert_eq!(got.len(), want.len());
            assert_eq!(got, want);
        }
        // Aucun doublon dans l'ensemble.
        let keys: HashSet<(u64, u64)> = whole.iter().map(trees_key).collect();
        assert_eq!(keys.len(), whole.len());
    }

    #[test]
    fn le_type_et_la_hauteur_suivent_la_nature() {
        let cell = (0.0, 0.0, 100.0, 100.0);
        let conif = scatter_trees(&holed("Forêt fermée de conifères"), cell, 5.0, 3);
        assert!(!conif.is_empty() && conif.iter().all(|t| t.kind == 1));
        assert!(conif.iter().all(|t| (12.0..25.0).contains(&t.height_m)));
        let feuillus = scatter_trees(&holed("Forêt fermée de feuillus"), cell, 5.0, 3);
        assert!(!feuillus.is_empty() && feuillus.iter().all(|t| t.kind == 0));
        // La casse et les accents ne comptent pas.
        let sans_accent = scatter_trees(&holed("FORET FERMEE DE CONIFERES"), cell, 5.0, 3);
        assert_eq!(sans_accent, conif);
        let bois = scatter_trees(&holed("Bois"), cell, 5.0, 3);
        assert!(bois.iter().all(|t| (8.0..20.0).contains(&t.height_m)));
        let pop = scatter_trees(&holed("Peupleraie"), cell, 5.0, 3);
        assert!(pop.iter().all(|t| t.kind == 0 && t.height_m >= 18.0));
        // Hauteur : toutes les valeurs ne sont pas identiques.
        let hs: HashSet<u64> = bois.iter().map(|t| t.height_m.to_bits()).collect();
        assert!(hs.len() > 10);
        // Végétation basse ou nature inconnue : pas d'arbres.
        for n in ["Haie", "Vigne", "Verger", "Lande ligneuse", "", "Inconnu"] {
            assert!(tree_profile(n).is_none(), "{n}");
            assert!(scatter_trees(&holed(n), cell, 5.0, 3).is_empty(), "{n}");
        }
        // Toute autre « Forêt … » reçoit le profil de repli.
        assert!(tree_profile("Forêt de demain").is_some());
    }

    #[test]
    fn les_parametres_invalides_donnent_une_liste_vide() {
        let f = holed("Bois");
        let cell = (0.0, 0.0, 100.0, 100.0);
        for sp in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert!(scatter_trees(&f, cell, sp, 1).is_empty());
        }
        assert!(scatter_trees(&f, (0.0, 0.0, 0.0, 100.0), 4.0, 1).is_empty());
        assert!(scatter_trees(&f, (10.0, 0.0, 0.0, 100.0), 4.0, 1).is_empty());
        assert!(scatter_trees(&f, (0.0, 0.0, f64::NAN, 100.0), 4.0, 1).is_empty());
        // Cellule loin de la forêt.
        assert!(scatter_trees(&f, (500.0, 500.0, 600.0, 600.0), 4.0, 1).is_empty());
        // Forêt sans anneau.
        let vide = Forest {
            rings: Vec::new(),
            ..f.clone()
        };
        assert!(scatter_trees(&vide, cell, 4.0, 1).is_empty());
        // Maille minuscule sur une grande cellule : plafond, pas de blocage.
        assert!(scatter_trees(&f, (-1e9, -1e9, 1e9, 1e9), 0.001, 1).is_empty());
    }

    #[test]
    fn l_index_spatial_range_un_objet_dans_toutes_ses_cellules() {
        let fs = vec![holed("Bois"), {
            let mut g = holed("Bois");
            g.rings = vec![square(250.0, 250.0, 10.0)];
            g
        }];
        let g = forest_grid(&fs, 50.0);
        // La première couvre les cellules (0..=2) × (0..=2) ; la seconde, (5, 5) seule.
        assert_eq!(g.len(), 9 + 1);
        assert_eq!(g[&(0, 0)], vec![0]);
        assert_eq!(g[&(2, 2)], vec![0]);
        assert_eq!(g[&(5, 5)], vec![1]);
        assert!(forest_grid(&fs, 0.0).is_empty());
        assert!(forest_grid(&fs, f64::NAN).is_empty());
        assert!(water_grid(&[], 10.0).is_empty());
        let r = River {
            id: "r".into(),
            width_m: 2.0,
            line: vec![[0.0, 0.0], [120.0, 0.0]],
        };
        assert_eq!(river_grid(&[r], 50.0).len(), 3);
    }

    const COURS_EAU: &str = r#"{"type":"FeatureCollection","features":[
      {"type":"Feature","geometry":{"type":"LineString","coordinates":[[1000,2000,163],[1100,2000,163],[1100,2100,162.5]]},
       "properties":{"cleabs":"R1","nature":"Ecoulement naturel","position_par_rapport_au_sol":"0","classe_de_largeur":"Entre 5 et 15 m"}},
      {"type":"Feature","geometry":{"type":"MultiLineString","coordinates":[
          [[1200,2000],[1200,2050]],[[1300,2000],[1300,2000]],[[1400,2000],[1450,2000]]]},
       "properties":{"cleabs":"R2","nature":"Canal","classe_de_largeur":"Plus de 50 m"}},
      {"type":"Feature","geometry":{"type":"LineString","coordinates":[[1000,2000],[1010,2000]]},
       "properties":{"cleabs":"R3","nature":"Conduit buse","position_par_rapport_au_sol":"-1","classe_de_largeur":"Entre 0 et 5 m"}},
      {"type":"Feature","geometry":{"type":"LineString","coordinates":[[1000,2000],[1010,2000]]},
       "properties":{"cleabs":"R4","nature":"Ecoulement naturel","classe_de_largeur":"Sans objet"}},
      {"type":"Feature","geometry":{"type":"LineString","coordinates":[[1000,2000],[1010,2000]]},
       "properties":{"cleabs":"R5","largeur":7.5,"classe_de_largeur":"Entre 0 et 5 m"}},
      {"type":"Feature","geometry":{"type":"LineString","coordinates":[[1000,2000]]},"properties":{"cleabs":"R6"}},
      {"type":"Feature","geometry":{"type":"Polygon","coordinates":[]},"properties":{"cleabs":"R7"}},
      {"type":"Feature","geometry":{"type":"LineString","coordinates":[[1000,2000],[1010,2000]]},
       "properties":{"cleabs":"R1"}}
    ]}"#;

    #[test]
    fn le_chargement_des_cours_d_eau() {
        let d = dir_with("cours", &[("0_0.geojson", COURS_EAU)]);
        let (rs, info) = load_rivers(&d).unwrap();
        let _ = std::fs::remove_dir_all(&d);
        let ids: Vec<&str> = rs.iter().map(|r| r.id.as_str()).collect();
        // R2 : deux lignes valides (la ligne réduite à un point est invalide) ; R3 souterrain écarté.
        assert_eq!(ids, ["R1", "R2", "R2#1", "R4", "R5"]);
        assert_eq!(info.items, 5);
        assert_eq!(info.underground, 1);
        assert_eq!(info.duplicates, 1);
        assert_eq!(info.invalid, 3, "point isolé, point répété, Polygon");
        assert_eq!(
            rs[0].line,
            vec![[0.0, 0.0], [100.0, 0.0], [100.0, 100.0]],
            "l'altitude Z est ignorée"
        );
        assert_eq!(rs[0].width_m, 10.0);
        assert_eq!(rs[1].width_m, 60.0);
        assert_eq!(rs[3].width_m, DEFAULT_RIVER_WIDTH, "Sans objet");
        assert_eq!(rs[4].width_m, 7.5, "`largeur` l'emporte sur la classe");
        // Largeur par défaut : R4 (Sans objet) seule ; R5 a une largeur explicite.
        assert_eq!(info.width_default, 1);
        assert_eq!(info.bounds, (0.0, 0.0, 450.0, 100.0));
        assert_eq!(info.natures["Canal"], 2);
    }

    #[test]
    fn les_classes_de_largeur() {
        assert_eq!(width_of_class("Entre 0 et 5 m"), 2.5);
        assert_eq!(width_of_class("Entre 5 et 15 m"), 10.0);
        assert_eq!(width_of_class("Entre 15 et 50 m"), 30.0);
        assert_eq!(width_of_class("Plus de 50 m"), 60.0);
        assert_eq!(
            width_of_class("En attente de mise à jour"),
            DEFAULT_RIVER_WIDTH
        );
        assert_eq!(width_of_class(""), DEFAULT_RIVER_WIDTH);
    }

    #[test]
    fn un_json_invalide_ou_un_dossier_vide_donnent_une_erreur_sans_panique() {
        // Dossier sans origine.txt, puis sans tuile.
        let vide = std::env::temp_dir().join(format!("fg-zone-veg-vide-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&vide);
        std::fs::create_dir_all(&vide).unwrap();
        for e in [
            load_forests(&vide).err().unwrap(),
            load_water(&vide).err().unwrap(),
            load_rivers(&vide).err().unwrap(),
        ] {
            assert!(e.contains("origine.txt"), "{e}");
        }
        let _ = std::fs::remove_dir_all(&vide);
        let d = temp_dir("erreurs");
        let e = load_forests(&d).err().unwrap();
        assert!(e.contains("aucun fichier .geojson"), "{e}");
        for texte in [
            "{pas du json",
            "",
            "{\"type\":\"FeatureCollection\",\"features\":[{\"type\":",
            "\u{0}\u{1}",
        ] {
            std::fs::write(d.join("0_0.geojson"), texte).unwrap();
            for e in [
                load_forests(&d).err().unwrap(),
                load_water(&d).err().unwrap(),
                load_rivers(&d).err().unwrap(),
            ] {
                assert!(
                    e.contains("0_0.geojson") && e.contains("JSON invalide"),
                    "{e}"
                );
            }
        }
        // JSON valide mais pas une collection : erreur claire aussi.
        for texte in [
            r#"{"type":"FeatureCollection"}"#,
            r#"{"features":{"a":1}}"#,
            "[]",
            "null",
            "3",
        ] {
            std::fs::write(d.join("0_0.geojson"), texte).unwrap();
            assert!(load_forests(&d).err().unwrap().contains("features"));
            assert!(load_rivers(&d).err().unwrap().contains("features"));
        }
        // Propriétés et géométries aberrantes : comptées invalides, jamais de panique.
        std::fs::write(
            d.join("0_0.geojson"),
            r#"{"features":[{"properties":3,"geometry":{"type":"Polygon","coordinates":7}},
               {"properties":{"cleabs":5,"nature":9},"geometry":{"type":"MultiPolygon","coordinates":[1,[2],[[3]]]}},
               {"properties":null,"geometry":{"type":"LineString","coordinates":[[1,2,3],[null,2]]}},
               {"geometry":{"coordinates":[[0,0],[1,1]]}}]}"#,
        )
        .unwrap();
        let (fs, info) = load_forests(&d).unwrap();
        assert!(fs.is_empty());
        assert_eq!(info.invalid, 6);
        let (rs, info) = load_rivers(&d).unwrap();
        assert!(rs.is_empty());
        assert_eq!(info.invalid, 4);
        // Collection vide : zéro objet, sans erreur.
        std::fs::write(
            d.join("0_0.geojson"),
            r#"{"type":"FeatureCollection","features":[]}"#,
        )
        .unwrap();
        let (fs, info) = load_forests(&d).unwrap();
        assert!(fs.is_empty());
        assert_eq!(info.bounds, (0.0, 0.0, 0.0, 0.0));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Dossier des données réelles : `FG_DATA` (le dossier `data` du dépôt principal, utile depuis un worktree), sinon
    /// `data/` du dépôt courant.
    fn real_data() -> PathBuf {
        std::env::var_os("FG_DATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data"))
    }

    /// Mesure sur les vraies données (`cargo test -p fg-zone -- --ignored --nocapture`). Ignorée par défaut : demande
    /// `vegetation/`, `eau/` et `cours_eau/` téléchargés par `tools/telecharger-sols.ps1`.
    #[test]
    #[ignore = "demande les données réelles (data/vegetation, data/eau, data/cours_eau ; FG_DATA pour les situer)"]
    fn mesure_sur_les_vraies_donnees() {
        let root = real_data();
        let t0 = std::time::Instant::now();
        let (forests, fi) = load_forests(&root.join("vegetation")).unwrap();
        let (water, wi) = load_water(&root.join("eau")).unwrap();
        let (rivers, ri) = load_rivers(&root.join("cours_eau")).unwrap();
        println!(
            "chargé en {:.0} ms : {} forêts ({} fichiers, {} doublons, {} invalides, {} trous ignorés), \
             {} surfaces d'eau ({} doublons), {} tronçons ({} doublons, {} souterrains, {} largeurs par défaut)",
            t0.elapsed().as_secs_f64() * 1000.0,
            forests.len(),
            fi.files,
            fi.duplicates,
            fi.invalid,
            fi.holes_dropped,
            water.len(),
            wi.duplicates,
            rivers.len(),
            ri.duplicates,
            ri.underground,
            ri.width_default
        );
        println!("natures de végétation : {:?}", fi.natures);
        println!("natures d'eau : {:?}", wi.natures);
        println!("natures de tronçons : {:?}", ri.natures);
        println!("étendue de la végétation : {:?}", fi.bounds);
        assert!(!forests.is_empty() && !water.is_empty() && !rivers.is_empty());
        // Les identifiants sont uniques et les anneaux orientés.
        let ids: HashSet<&str> = forests.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(ids.len(), forests.len());
        assert!(forests.iter().all(|f| f.rings.iter().all(|r| r.len() >= 3)));
        // Ensemencement d'une cellule de 200 m autour de la plus grande forêt réelle d'arbres hauts.
        let big = forests
            .iter()
            .filter(|f| tree_profile(&f.nature).is_some())
            .max_by(|a, b| {
                let area = |f: &Forest| crate::bati::signed_area(&f.rings[0]);
                area(a).total_cmp(&area(b))
            })
            .unwrap();
        let (x0, y0, ..) = big.bounds().unwrap();
        let cell = (x0, y0, x0 + 200.0, y0 + 200.0);
        let t1 = std::time::Instant::now();
        let trees = scatter_trees(big, cell, 8.0, 1);
        let again = scatter_trees(big, cell, 8.0, 1);
        println!(
            "forêt {} ({}) : {} arbres dans la cellule de 200 m, {:.1} ms",
            big.id,
            big.nature,
            trees.len(),
            t1.elapsed().as_secs_f64() * 1000.0 / 2.0
        );
        assert_eq!(trees, again);
        // Tous les arbres sont dans le polygone.
        assert!(trees.iter().all(|t| big.contains(t.x, t.y)));
    }
}
