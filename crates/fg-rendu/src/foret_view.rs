//! La forêt : des centaines de milliers d'arbres pour presque rien.
//!
//! Au loin, chaque arbre est un **imposteur hémi-octaédrique** : quatre sommets, et une image choisie (mélange de trois)
//! parmi 64 vues photographiées d'avance, couleur et normales, donc éclairée par le soleil du jeu. De près, un maillage
//! à cartes de feuillage et un tronc à l'écorce en relief, instanciés par la carte graphique. Le passage de l'un à
//! l'autre se fait par tramage, sans saut.
//!
//! Arbres, feuilles, écorces et vues sont **fabriqués au démarrage** par `fg_zone::arbres` (aucun fichier à livrer),
//! avec [`VARIANTES`](fg_sim::fg_zone::arbres::VARIANTES) silhouettes par essence.
//!
//! Où pousse la forêt : dans les zones de végétation de la BD TOPO® de l'IGN quand elles sont là (France, Licence
//! Ouverte, « Source : IGN ») ; ailleurs, là où la photo aérienne est d'un vert sombre. Les hauteurs viennent du MNH
//! LiDAR HD de l'IGN quand il est présent. Essences, formes, seuils de couleur et densités sont des choix de rendu, NON
//! VÉRIFIÉS sur le terrain.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    camera::primitives::Aabb,
    image::{ImageAddressMode, ImageSampler},
    mesh::{Indices, MeshTag},
    pbr::{ExtendedMaterial, MaterialExtension, MaterialPlugin},
    prelude::*,
    reflect::TypePath,
    render::render_resource::{AsBindGroup, PrimitiveTopology},
    shader::ShaderRef,
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
};
use fg_sim::fg_base::{DVec3, Ground, hash_cell, unit};
use fg_sim::fg_zone::arbres::{self, ECORCES, Geo, VARIANTES, ecorce_de};
use fg_sim::fg_zone::reperes::Haie;
use fg_sim::fg_zone::vegetation::{Forest, forest_grid};

use crate::airfield_view::{Emprise, emprises};
use crate::foret_gpu::{self, Imposteurs, ReglagesForet, Uniformes};
use crate::foret_preuve::Empreinte;
use crate::foret_textures::{Rgba, couleurs_moyennes, image_gpu, normales_reduites};
use crate::occupation::{Couverts, Vegetation};
use crate::ortho::Ortho;
use crate::{CameraSim, Clock, RenderOrigin, TerrainSeed, to_render};

/// Côté d'une cellule (m) et espacement de la grille de plantation (m).
const CELL: f64 = 480.0;
const PAS: f64 = 8.0;
/// Rayon réglé par défaut ; la portée réelle des imposteurs est `portee(rayon)`.
pub const DEFAULT_RADIUS: f64 = 1_800.0;
const PORTEE_MAX: f64 = 8_000.0;
/// Rayon (m) des arbres en maillage, et largeur du fondu vers les imposteurs.
pub const DETAIL_RADIUS: f64 = 130.0;
const BANDE_PROCHE: f32 = 30.0;
/// Paliers de densité selon la distance : (distance maximale, part des arbres gardée).
const PALIERS: [(f64, f64); 3] = [(1_100.0, 1.0), (2_600.0, 0.45), (f64::INFINITY, 0.18)];
const HYSTERESE: f64 = 100.0;
/// Cellules en cours de fabrication en tâche de fond au plus.
const EN_VOL: usize = 4;
/// Enfoncement du pied dans le sol (m) : relief et maillage du terrain ne coïncident pas exactement.
const ENFONCE: f64 = 0.4;
/// Distance aux axes de piste (m) sans arbre.
const DEGAGEMENT_PISTE: f64 = 110.0;

/// Numéro du buisson parmi les essences de `fg_zone::arbres`.
const BUISSON: u8 = 7;

/// Forêts chargées et réglages.
#[derive(Resource)]
pub struct TreesData {
    pub forests: Arc<Vec<Forest>>,
    cells: Arc<HashMap<(i64, i64), Vec<usize>>>,
    /// Réglage « rayon des arbres » (m) ; 0 coupe la forêt.
    pub radius: f64,
    /// Rayon (m) des arbres en maillage : `--rayon-detail-arbres`, 0 pour n'avoir que des imposteurs.
    pub detail_radius: f64,
    /// Canopée mesurée (MNH LiDAR HD de l'IGN, `data/mnh-5m`) : hauteur réelle des arbres et clairières.
    pub canopy: Option<Arc<dyn Ground>>,
    haies: Arc<Haies>,
}

/// Les haies de la BD TOPO rangées par cellule de plantation : (haie, tronçon).
#[derive(Default)]
struct Haies {
    lignes: Vec<Haie>,
    cellules: HashMap<(i64, i64), Vec<(usize, usize)>>,
}

impl Haies {
    fn new(lignes: Vec<Haie>) -> Self {
        let mut cellules: HashMap<(i64, i64), Vec<(usize, usize)>> = HashMap::new();
        for (h, haie) in lignes.iter().enumerate() {
            for (k, s) in haie.ligne.windows(2).enumerate() {
                let case = |v: f64| (v / CELL).floor() as i64;
                for j in case(s[0][1].min(s[1][1]))..=case(s[0][1].max(s[1][1])) {
                    for i in case(s[0][0].min(s[1][0]))..=case(s[0][0].max(s[1][0])) {
                        cellules.entry((i, j)).or_default().push((h, k));
                    }
                }
            }
        }
        Self { lignes, cellules }
    }
}

impl TreesData {
    pub fn new(forests: Vec<Forest>, radius: f64) -> Self {
        let cells = Arc::new(forest_grid(&forests, CELL));
        Self {
            forests: Arc::new(forests),
            cells,
            radius,
            detail_radius: DETAIL_RADIUS,
            canopy: None,
            haies: Arc::default(),
        }
    }

    /// Ce qui décide de la forêt, pour l'identifiant d'entrée du banc (`foret_preuve.rs`).
    pub(crate) fn empreinte(&self, e: &mut Empreinte) {
        e.reel(self.radius);
        e.reel(self.detail_radius);
        e.entier(u64::from(self.canopy.is_some()));
        e.entier(self.forests.len() as u64);
        for f in self.forests.iter() {
            e.texte(&f.id);
            e.texte(&f.nature);
            for p in f.rings.iter().flatten() {
                e.reel(p[0]);
                e.reel(p[1]);
            }
        }
        e.entier(self.haies.lignes.len() as u64);
        for h in &self.haies.lignes {
            e.reel(h.hauteur);
            e.reel(h.largeur);
            for p in &h.ligne {
                e.reel(p[0]);
                e.reel(p[1]);
            }
        }
    }

    /// Ajoute les haies : des buissons serrés et, dans les hautes, des arbres.
    pub fn avec_haies(mut self, haies: Vec<Haie>) -> Self {
        self.haies = Arc::new(Haies::new(haies));
        self
    }
}

/// Portée des imposteurs (m) pour un rayon réglé.
pub fn portee(rayon: f64) -> f64 {
    if rayon <= 0.0 {
        0.0
    } else {
        (rayon * 2.5).clamp(1_200.0, PORTEE_MAX)
    }
}

/// Matériau des arbres proches : voir `foret_proche.wesl`.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct Proche {
    #[uniform(100)]
    pub vent: Vec4,
    #[uniform(100)]
    pub portee: Vec4,
    #[uniform(100)]
    pub ombre: Vec4,
    /// xyz : origine du rendu : la phase du vent se calcule sur la place du pied dans le monde.
    #[uniform(100)]
    pub origine: Vec4,
    #[texture(112)]
    #[sampler(113)]
    pub carte_ombres: Handle<Image>,
}

impl MaterialExtension for Proche {
    fn vertex_shader() -> ShaderRef {
        "embedded://fg_rendu/foret_proche.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://fg_rendu/foret_proche.wesl".into()
    }

    fn enable_prepass() -> bool {
        false
    }
}

pub type ProcheMaterial = ExtendedMaterial<StandardMaterial, Proche>;

pub fn plugin(app: &mut App) {
    bevy::shader::load_shader_library!(app, "eclairage_mat.wesl");
    embedded_asset!(app, "foret_imposteur.wesl");
    embedded_asset!(app, "foret_proche.wesl");
    app.add_plugins((
        foret_gpu::plugin,
        MaterialPlugin::<ProcheMaterial>::default(),
    ));
}

/// Un arbre planté.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arbre {
    /// Case de la grille de plantation : identifiant stable.
    pub case: (i64, i64),
    /// Position locale (est, nord, altitude du pied).
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub hauteur: f32,
    /// Élargissement du houppier.
    pub largeur: f32,
    pub cap: f32,
    pub essence: u8,
    /// Silhouette parmi les variantes de l'essence.
    pub variante: u8,
    /// Teinte multiplicative RVB (128 ≈ 1) ; le quatrième octet est la [`graine`] de rendu.
    pub teinte: [u8; 4],
}

/// Ce que montre la photo aérienne en un point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Couvert {
    Foret,
    Broussaille,
    Rien,
}

/// Vert sombre : forêt ; vert moyen : broussailles possibles ; le reste (champs, roche, neige, eau, toits) : rien.
pub fn lire_photo(rgb: [f32; 3]) -> Couvert {
    let [r, g, b] = rgb;
    let lum = 0.299 * r + 0.587 * g + 0.114 * b;
    let vert = g >= r && g > b * 0.97;
    match (vert, lum) {
        (true, l) if l < 78.0 => Couvert::Foret,
        (true, l) if l < 96.0 => Couvert::Broussaille,
        _ => Couvert::Rien,
    }
}

/// Tout ce qu'il faut pour planter une cellule, partageable avec une tâche de fond.
#[derive(Clone)]
struct Sources {
    forests: Arc<Vec<Forest>>,
    cells: Arc<HashMap<(i64, i64), Vec<usize>>>,
    ortho: Option<Arc<Ortho>>,
    ground: Arc<dyn Ground>,
    canopy: Option<Arc<dyn Ground>>,
    /// Occupation du sol au mètre (CoSIA) : où sont les arbres hors des bois de la BD TOPO.
    couverts: Option<Arc<Couverts>>,
    pistes: Arc<Vec<Emprise>>,
    moyennes: [Vec3; 8],
    haies: Arc<Haies>,
    /// La photo aérienne (prise l'été) ne teinte les arbres qu'à la belle saison.
    teinte_photo: bool,
}

/// Mois pendant lesquels les arbres ont la couleur que montre la photo aérienne.
/// Un bit par essence sans feuilles : ses imposteurs gardent des branches nettes (voir `foret_imposteur.wesl`).
fn essences_nues(mois: u32) -> f32 {
    (0..arbres::ESSENCES)
        .filter(|&e| arbres::est_nue(e, mois))
        .map(|e| (1u32 << e) as f32)
        .sum()
}

fn belle_saison(mois: Option<u32>) -> bool {
    (5..=9).contains(&mois.unwrap_or(7))
}

fn tirage(sel: u64, i: i64, j: i64) -> f64 {
    unit(hash_cell(sel, i, j, 0))
}

/// Sel réservé à la graine de rendu.
const SEL_GRAINE: u64 = 71;

/// Octet stable propre à l'arbre, tiré de sa case. Les deux programmes de la forêt en font le point de bascule entre
/// maillage et imposteur : il voyage dans le quatrième octet de la teinte (instance au loin, `MeshTag` de près), sans
/// octet de plus. La place du pied dans le repère de rendu, employée auparavant, changeait à chaque recentrage.
pub fn graine(case: (i64, i64)) -> u8 {
    (tirage(SEL_GRAINE, case.0, case.1) * 256.0) as u8
}

/// Bruit lisse en [0, 1] (pour les bosquets quand il n'y a ni données ni photo, et les peuplements d'une même essence).
fn bruit(sel: u64, x: f64, y: f64, maille: f64) -> f64 {
    let (u, v) = (x / maille, y / maille);
    let (i, j) = (u.floor() as i64, v.floor() as i64);
    let lisse = |t: f64| t * t * (3.0 - 2.0 * t);
    let (fu, fv) = (lisse(u - i as f64), lisse(v - j as f64));
    let a = tirage(sel, i, j) * (1.0 - fu) + tirage(sel, i + 1, j) * fu;
    let b = tirage(sel, i, j + 1) * (1.0 - fu) + tirage(sel, i + 1, j + 1) * fu;
    a * (1.0 - fv) + b * fv
}

/// Les arbres ne sont pas tous du même vert : par bosquets de quelques dizaines de mètres, plus sombres ou plus clairs,
/// plus olive ou plus bleutés. Multiplie la teinte ; amplitudes jugées à l'œil.
fn bosquet(x: f64, y: f64) -> Vec3 {
    let clarte = 0.70 + 0.60 * bruit(53, x, y, 55.0) as f32;
    let ton = bruit(54, x, y, 90.0) as f32 - 0.5;
    Vec3::new(1.0 + 0.30 * ton, 1.0, 1.0 - 0.40 * ton) * clarte
}

fn lineaire(c: f32) -> f32 {
    (c / 255.0).clamp(0.0, 1.0).powf(2.2)
}

/// Essence d'après la part de conifères `p`, par peuplements de quelques dizaines de mètres avec des intrus.
fn essence(p: f64, gi: i64, gj: i64, x: f64, y: f64) -> u8 {
    let conifere = bruit(61, x, y, 90.0) * 0.6 + tirage(62, gi, gj) * 0.4 < p;
    let choix = if tirage(63, gi, gj) < 0.2 {
        tirage(64, gi, gj)
    } else {
        bruit(65, x, y, 130.0)
    };
    if conifere {
        // Épicéa, pin sylvestre, sapin.
        4 + if choix < 0.45 {
            0
        } else if choix < 0.65 {
            1
        } else {
            2
        }
    } else if tirage(66, gi, gj) < 0.04 {
        2 // peuplier, rare
    } else if choix < 0.42 {
        0
    } else if choix < 0.72 {
        1
    } else {
        3
    }
}

/// Décalages (m) des points essayés, autour du plant tiré, pour ne pas manquer une petite couronne.
const AUTOUR: [(f64, f64); 4] = [(0.0, 0.0), (2.7, 2.1), (-2.4, -2.6), (-2.2, 2.8)];

/// Un arbre (ou un buisson) que la carte voit hors des bois : sa place, sa nature, et s'il est isolé.
fn hors_bois(carte: &Couverts, x: f64, y: f64) -> Option<(f64, f64, Vegetation, bool)> {
    use Vegetation::{Aucune, Broussaille, Conifere, Feuillu};
    let boise = |x: f64, y: f64| matches!(carte.lire(x, y), Some(Conifere | Feuillu));
    let voisins = |x: f64, y: f64, d: f64| {
        [(d, 0.0), (-d, 0.0), (0.0, d), (0.0, -d)]
            .iter()
            .filter(|(dx, dy)| boise(x + dx, y + dy))
            .count()
    };
    for (dx, dy) in AUTOUR {
        let (px, py) = (x + dx, y + dy);
        match carte.lire(px, py)? {
            Aucune => {}
            Broussaille => return Some((px, py, Broussaille, false)),
            // Le tronc près du cœur de la couronne, pas sous sa frange qui surplombe une rue ou un toit.
            v if voisins(px, py, 2.0) >= 3 => {
                return Some((px, py, v, voisins(px, py, 7.0) <= 1));
            }
            _ => {}
        }
    }
    None
}

/// Plante la cellule `c` au palier `niveau`. Déterministe ; un palier lointain garde un sous-ensemble du palier proche.
fn semer(c: (i64, i64), niveau: u8, s: &Sources) -> Vec<Arbre> {
    let cotes = (CELL / PAS) as i64;
    let garde = PALIERS[niveau as usize].1;
    let compense = (1.0 / garde.sqrt()).min(1.9) as f32;
    let zones = s.cells.get(&c);
    let mut arbres = Vec::new();
    for j in 0..cotes {
        for i in 0..cotes {
            let (gi, gj) = (c.0 * cotes + i, c.1 * cotes + j);
            if tirage(41, gi, gj) >= garde {
                continue;
            }
            let mut x = (gi as f64 + 0.5 + 0.85 * (tirage(42, gi, gj) - 0.5)) * PAS;
            let mut y = (gj as f64 + 0.5 + 0.85 * (tirage(43, gi, gj) - 0.5)) * PAS;
            let mut nature = "";
            let mut isole = false;
            let bois = zones.and_then(|ids| ids.iter().find(|&&k| s.forests[k].contains(x, y)));
            // Hors des bois, la carte au mètre tranche, quand elle couvre le lieu.
            let carte = bois
                .is_none()
                .then(|| s.couverts.as_deref().filter(|c| c.lire(x, y).is_some()))
                .flatten();
            let vu = carte.and_then(|c| hors_bois(c, x, y));
            if let Some((px, py, _, seul)) = vu {
                (x, y, isole) = (px, py, seul);
            }
            let couleur = s.ortho.as_ref().and_then(|o| o.sample(x, y));
            let couvert = if let Some(&k) = bois {
                nature = &s.forests[k].nature;
                Couvert::Foret
            } else if carte.is_some() {
                match vu {
                    Some((_, _, Vegetation::Broussaille, _)) => Couvert::Broussaille,
                    Some((_, _, v, _)) => {
                        nature = if v == Vegetation::Conifere {
                            "Conifères"
                        } else {
                            "Feuillus"
                        };
                        Couvert::Foret
                    }
                    None => Couvert::Rien,
                }
            } else if zones.is_some() {
                Couvert::Rien
            } else if let Some(rgb) = couleur {
                lire_photo(rgb)
            } else if bruit(51, x, y, 260.0) * 0.7 + bruit(52, x, y, 70.0) * 0.3 > 0.66 {
                Couvert::Foret
            } else {
                Couvert::Rien
            };
            // La carte situe la broussaille au mètre ; la photo ne fait que la supposer.
            let dense = if carte.is_some() { 0.5 } else { 0.09 };
            let buisson = match couvert {
                Couvert::Foret => !isole && tirage(44, gi, gj) < 0.06,
                Couvert::Broussaille if tirage(44, gi, gj) < dense => true,
                _ => continue,
            };
            if s.pistes.iter().any(|e| e.proche(x, y, DEGAGEMENT_PISTE)) {
                continue;
            }
            let z = s.ground.height(x, y);
            let (dx, dy) = s.ground.gradient(x, y, 4.0);
            if dx.hypot(dy) > 1.3 {
                continue; // falaise
            }
            let p_conifere = if nature.contains("onif") {
                0.95
            } else if nature.contains("euillu") || nature.contains("Peupleraie") {
                0.03
            } else {
                let sombre = couleur.is_some_and(|c| c[0] + c[1] + c[2] < 150.0);
                (0.15 + ((z - 700.0) / 800.0).clamp(0.0, 0.7) + if sombre { 0.25 } else { 0.0 })
                    .min(0.93)
            };
            let essence = if buisson {
                BUISSON
            } else {
                essence(p_conifere, gi, gj, x, y)
            };
            let u = tirage(45, gi, gj) as f32;
            let mut hauteur = match essence {
                BUISSON => 1.6 + 2.2 * u,
                // Jardins, vergers, bords de chemin : plus petits qu'en forêt, sinon ils avalent les maisons (tailles
                // choisies à l'écran, faute de hauteurs mesurées).
                _ if isole => 4.0 + 4.0 * u,
                _ if vu.is_some() => 6.0 + 7.0 * u,
                2 => 17.0 + 11.0 * u,
                4..=6 => 11.0 + 15.0 * u,
                _ => 9.0 + 12.0 * u,
            };
            if let Some(mnh) = &s.canopy {
                let h = mnh.height(x, y) as f32;
                if h.is_finite() {
                    if h < 2.5 {
                        continue; // clairière mesurée
                    }
                    if essence != BUISSON {
                        hauteur = h.clamp(3.0, 45.0);
                    }
                }
            }
            // La photo donne la teinte d'ensemble ; chaque arbre garde ses nuances.
            let mut t = Vec3::ONE;
            if let Some(rgb) = couleur.filter(|_| s.teinte_photo) {
                let photo = Vec3::new(lineaire(rgb[0]), lineaire(rgb[1]), lineaire(rgb[2]));
                let rapport = (photo / s.moyennes[essence as usize].max(Vec3::splat(0.01)))
                    .clamp(Vec3::splat(0.45), Vec3::splat(1.8));
                t = Vec3::ONE.lerp(rapport, if niveau == 0 { 0.4 } else { 0.6 });
            }
            let k = 0.86 + 0.28 * tirage(46, gi, gj) as f32;
            let chaud = (tirage(47, gi, gj) as f32 - 0.5) * 0.14;
            t *= k * Vec3::new(1.0 + chaud, 1.0, 1.0 - chaud) * bosquet(x, y);
            let code = |v: f32| (v * 127.5).clamp(0.0, 255.0) as u8;
            arbres.push(Arbre {
                case: (gi, gj),
                x,
                y,
                z: z - ENFONCE,
                hauteur,
                largeur: (0.85 + 0.3 * tirage(48, gi, gj) as f32) * compense,
                cap: (tirage(49, gi, gj) * std::f64::consts::TAU) as f32,
                essence,
                variante: (tirage(50, gi, gj) * VARIANTES as f64) as u8 % VARIANTES as u8,
                teinte: [code(t.x), code(t.y), code(t.z), graine((gi, gj))],
            });
        }
    }
    semer_haies(c, garde, compense, s, &mut arbres);
    semer_solitaires(c, garde, compense, s, &mut arbres);
    arbres
}

/// Plante les arbres seuls que la carte dessine (vergers, jardins, prés), à leur place et à leur taille.
fn semer_solitaires(
    c: (i64, i64),
    garde: f64,
    compense: f32,
    s: &Sources,
    arbres: &mut Vec<Arbre>,
) {
    let Some(carte) = s.couverts.as_deref() else {
        return;
    };
    for a in carte.solitaires(c.0 as f64 * CELL, c.1 as f64 * CELL, CELL) {
        // Deux cases par mètre : un nom propre à chaque arbre, hors des cases de la grille et des haies.
        let (gi, gj) = ((2.0 * a.x).floor() as i64, (2.0 * a.y).floor() as i64);
        let case = (i64::MIN / 2 + gi, gj);
        if tirage(70, gi, gj) >= garde
            || s.pistes.iter().any(|e| e.proche(a.x, a.y, DEGAGEMENT_HAIE))
        {
            continue;
        }
        // Dans un bois de la BD TOPO, la grille a déjà planté.
        if s.cells
            .get(&c)
            .is_some_and(|ids| ids.iter().any(|&k| s.forests[k].contains(a.x, a.y)))
        {
            continue;
        }
        let essence = essence(if a.conifere { 0.95 } else { 0.03 }, gi, gj, a.x, a.y);
        let u = tirage(71, gi, gj) as f32;
        // Un arbre seul est à peu près aussi large que haut.
        let hauteur = (a.diametre as f32 * (1.0 + 0.35 * u)).clamp(3.0, 9.0);
        let couleur = s.ortho.as_ref().and_then(|o| o.sample(a.x, a.y));
        let mut t = Vec3::ONE;
        if let Some(rgb) = couleur.filter(|_| s.teinte_photo) {
            let photo = Vec3::new(lineaire(rgb[0]), lineaire(rgb[1]), lineaire(rgb[2]));
            let rapport = (photo / s.moyennes[essence as usize].max(Vec3::splat(0.01)))
                .clamp(Vec3::splat(0.6), Vec3::splat(1.5));
            t = Vec3::ONE.lerp(rapport, 0.4);
        }
        t *= (0.86 + 0.28 * tirage(72, gi, gj) as f32) * bosquet(a.x, a.y);
        let code = |v: f32| (v * 127.5).clamp(0.0, 255.0) as u8;
        arbres.push(Arbre {
            case,
            x: a.x,
            y: a.y,
            z: s.ground.height(a.x, a.y) - ENFONCE,
            hauteur,
            largeur: (0.9 + 0.2 * tirage(73, gi, gj) as f32) * compense.min(1.4),
            cap: (tirage(74, gi, gj) * std::f64::consts::TAU) as f32,
            essence,
            variante: (tirage(75, gi, gj) * VARIANTES as f64) as u8 % VARIANTES as u8,
            teinte: [code(t.x), code(t.y), code(t.z), graine(case)],
        });
    }
}

/// Pas (m) entre deux plants d'une haie.
const PAS_HAIE: f64 = 2.2;
/// Les haies gardent leur place près des pistes, sauf à moins de cette distance (m).
const DEGAGEMENT_HAIE: f64 = 30.0;

/// Plante les haies de la cellule `c` : mêmes plants à chaque fois (l'abscisse le long de la haie les identifie).
fn semer_haies(c: (i64, i64), garde: f64, compense: f32, s: &Sources, arbres: &mut Vec<Arbre>) {
    let Some(troncons) = s.haies.cellules.get(&c) else {
        return;
    };
    for &(h, k) in troncons {
        let haie = &s.haies.lignes[h];
        let debut: f64 = haie.ligne[..=k]
            .windows(2)
            .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
            .sum();
        let (a, b) = (haie.ligne[k], haie.ligne[k + 1]);
        let long = (b[0] - a[0]).hypot(b[1] - a[1]);
        // Une haie taillée (jardin) est plus serrée qu'une haie de champ.
        let pas = if haie.hauteur < 2.0 { 1.0 } else { PAS_HAIE };
        let premier = (debut / pas).ceil() as i64;
        let dernier = ((debut + long) / pas).floor() as i64;
        for n in premier..=dernier {
            let (hi, ni) = (h as i64, n);
            if tirage(60, hi, ni) >= garde {
                continue;
            }
            let t = (n as f64 * pas - debut) / long.max(1e-6);
            let travers = (tirage(61, hi, ni) - 0.5) * haie.largeur * 0.5;
            let x = a[0] + (b[0] - a[0]) * t - (b[1] - a[1]) / long.max(1e-6) * travers;
            let y = a[1] + (b[1] - a[1]) * t + (b[0] - a[0]) / long.max(1e-6) * travers;
            if ((x / CELL).floor() as i64, (y / CELL).floor() as i64) != c {
                continue;
            }
            if s.pistes.iter().any(|e| e.proche(x, y, DEGAGEMENT_HAIE)) {
                continue;
            }
            // Dans les hautes haies, un arbre de loin en loin parmi les buissons.
            let arbre = haie.hauteur >= 5.0 && tirage(62, hi, ni) < 0.22;
            let u = tirage(63, hi, ni) as f32;
            let h_haie = haie.hauteur as f32;
            let (essence, hauteur, largeur) = if arbre {
                let essence = [0u8, 0, 1, 3][(tirage(64, hi, ni) * 4.0) as usize % 4];
                (essence, h_haie * (1.0 + 0.5 * u), 0.9 + 0.3 * u)
            } else {
                let haut = h_haie.min(4.0) * (0.75 + 0.45 * u);
                let large = (haie.largeur as f32 / (0.8 * haut)).clamp(0.6, 1.8);
                (BUISSON, haut, large)
            };
            let k_teinte = 0.82 + 0.3 * tirage(65, hi, ni) as f32;
            let mut t = Vec3::ONE;
            if let Some(rgb) = s
                .ortho
                .as_ref()
                .filter(|_| s.teinte_photo)
                .and_then(|o| o.sample(x, y))
            {
                let photo = Vec3::new(lineaire(rgb[0]), lineaire(rgb[1]), lineaire(rgb[2]));
                let rapport = (photo / s.moyennes[essence as usize].max(Vec3::splat(0.01)))
                    .clamp(Vec3::splat(0.6), Vec3::splat(1.5));
                t = Vec3::ONE.lerp(rapport, 0.4);
            }
            t *= k_teinte * bosquet(x, y);
            let code = |v: f32| (v * 127.5).clamp(0.0, 255.0) as u8;
            let case = (i64::MIN / 4 + hi, ni);
            arbres.push(Arbre {
                case,
                x,
                y,
                z: s.ground.height(x, y) - ENFONCE,
                hauteur,
                largeur: largeur * compense.min(1.4),
                cap: (tirage(66, hi, ni) * std::f64::consts::TAU) as f32,
                essence,
                variante: (tirage(67, hi, ni) * VARIANTES as f64) as u8 % VARIANTES as u8,
                teinte: [code(t.x), code(t.y), code(t.z), graine(case)],
            });
        }
    }
}

fn centre(c: (i64, i64)) -> [f64; 2] {
    [(c.0 as f64 + 0.5) * CELL, (c.1 as f64 + 0.5) * CELL]
}

/// Case d'un arbre dans l'atlas des vues et dans la liste des maillages proches.
fn cas(a: &Arbre) -> u8 {
    a.essence + arbres::ESSENCES as u8 * a.variante
}

/// Instances des arbres lointains d'une cellule et boîte englobante autour de son centre.
fn instances_lointaines(c: (i64, i64), arbres: &[Arbre]) -> Option<(Arc<[u8]>, Aabb)> {
    if arbres.is_empty() {
        return None;
    }
    let [cx, cy] = centre(c);
    let mut tampon = Vec::with_capacity(foret_gpu::OCTETS_PAR_ARBRE * arbres.len());
    let (mut bas, mut haut) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for a in arbres {
        // Repère de rendu : x est, y haut, z = −nord.
        let pied = Vec3::new((a.x - cx) as f32, a.z as f32, -(a.y - cy) as f32);
        let marge = a.hauteur * a.largeur.max(1.0);
        bas = bas.min(pied - Vec3::new(marge, 2.0, marge));
        haut = haut.max(pied + Vec3::new(marge, a.hauteur * 1.3, marge));
        foret_gpu::pousser(
            &mut tampon,
            to_render(DVec3::new(a.x, a.y, a.z), DVec3::ZERO),
            a.hauteur,
            a.largeur,
            a.cap,
            cas(a),
            a.teinte,
        );
    }
    Some((tampon.into(), Aabb::from_min_max(bas, haut)))
}

/// Une cellule fabriquée.
struct Fabrique {
    arbres: Vec<Arbre>,
    lointain: Option<(Arc<[u8]>, Aabb)>,
}

#[derive(Default)]
struct Cellule {
    entite: Option<Entity>,
    niveau: Option<u8>,
    arbres: Arc<Vec<Arbre>>,
    en_cours: Option<(u8, Task<Fabrique>)>,
}

/// Une partie d'un arbre proche : maillage et matériau.
type Partie = (Handle<Mesh>, Handle<ProcheMaterial>);
/// Feuillage, puis bois (les buissons n'en ont pas).
type Parties = Vec<Partie>;

#[derive(Resource)]
pub struct TreesView {
    /// Par case (voir [`cas`]) : essence et variante.
    proches: Vec<Parties>,
    /// Le feuillage, puis une écorce par genre.
    materiaux_proches: Vec<Handle<ProcheMaterial>>,
    teinte_photo: bool,
    moyennes: [Vec3; 8],
    pistes: Arc<Vec<Emprise>>,
    /// Ouverte à la première plantation, quand le dossier des photos de détail est connu.
    couverts: Option<Arc<Couverts>>,
    cellules: HashMap<(i64, i64), Cellule>,
    instances: HashMap<(i64, i64), Vec<Entity>>,
    /// Où la liste des arbres proches a été établie, et s'il faut la refaire.
    etabli: DVec3,
    a_refaire: bool,
    origine: DVec3,
    /// Le bilan des arbres plantés a été écrit (une fois, quand tout l'horizon est prêt).
    bilan_dit: bool,
    /// Toutes les cellules voulues sont plantées à leur palier : la population ne changera plus sans mouvement.
    pub(crate) stable: bool,
}

#[derive(Component)]
pub struct TreeCell(pub (i64, i64));

/// Arbre en maillage : sa place dans le repère local (est, nord, altitude).
#[derive(Component)]
pub struct ArbreProche(DVec3);

/// Maillage de rendu d'une partie d'arbre.
fn maillage(g: &Geo) -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, g.positions.clone())
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, g.normales.clone())
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, g.uv.clone())
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, g.couleurs.clone())
    .with_inserted_indices(Indices::U32(g.indices.clone()))
}

/// Une écorce en textures répétées : couleur et normale.
fn textures_ecorce(genre: usize, bc: bool) -> (Image, Image) {
    let (couleur, mut normale) = arbres::ecorce(genre);
    // La compression des normales garde R et B (convention des imposteurs) : y passe dans B.
    for p in normale.px.as_chunks_mut::<4>().0 {
        p[2] = p[1];
    }
    let repetee = |im: arbres::Image, normales: bool| {
        let cote = im.largeur;
        let mut im = image_gpu(&Rgba::from(im).mipmaps(cote, false), normales, bc);
        if let ImageSampler::Descriptor(d) = &mut im.sampler {
            d.address_mode_u = ImageAddressMode::Repeat;
            d.address_mode_v = ImageAddressMode::Repeat;
        }
        im
    };
    (repetee(couleur, false), repetee(normale, true))
}

/// Tout ce que la forêt fabrique : textures prêtes pour la carte graphique et maillages des arbres proches.
struct Plants {
    feuillage: Image,
    couleur: Image,
    normales: Image,
    ecorces: Vec<(Image, Image)>,
    moyennes: [Vec3; 8],
    /// Par case (essence et variante) : feuillage et bois, chacun s'il y en a (rameau nu : pas de feuillage).
    maillages: Vec<(Option<Mesh>, Option<Mesh>)>,
    cadres: Arc<[u8]>,
    duree: f32,
}

fn fabriquer(bc: bool, mois: u32, normales_pleines: bool) -> Plants {
    let debut = std::time::Instant::now();
    let atlas = arbres::atlas_feuillage_du_mois(mois);
    let (vues, vues_normales) = arbres::atlas_vues(&atlas);
    let atlas = Rgba::from(atlas);
    let maillages = (0..arbres::ESSENCES * VARIANTES)
        .map(|k| {
            let plante = arbres::plante_du_mois(k % arbres::ESSENCES, k / arbres::ESSENCES, mois);
            let bois = (!plante.bois.indices.is_empty()).then(|| {
                let mut bois = maillage(&plante.bois);
                if let Err(e) = bois.generate_tangents() {
                    eprintln!("relief de l'écorce indisponible : {e}");
                }
                bois
            });
            let feuillage =
                (!plante.feuillage.indices.is_empty()).then(|| maillage(&plante.feuillage));
            (feuillage, bois)
        })
        .collect();
    let vues = Rgba::from(vues);
    let cadres = foret_gpu::cadres(&vues.px, vues.largeur);
    let vues_normales = Rgba::from(vues_normales);
    let normales = if normales_pleines {
        vues_normales.mipmaps(arbres::VUE_PX, false)
    } else {
        normales_reduites(&vues, &vues_normales, arbres::VUE_PX)
    };
    drop(vues_normales);
    Plants {
        moyennes: couleurs_moyennes(&atlas),
        couleur: image_gpu(&vues.mipmaps(arbres::VUE_PX, true), false, bc),
        normales: image_gpu(&normales, true, bc),
        feuillage: image_gpu(&atlas.mipmaps(arbres::CASE, true), false, bc),
        ecorces: (0..ECORCES).map(|g| textures_ecorce(g, bc)).collect(),
        maillages,
        cadres,
        duree: debut.elapsed().as_secs_f32(),
    }
}

/// La forêt en cours de fabrication (tâche de fond) : le jeu démarre sans l'attendre.
#[derive(Resource)]
pub struct ForetEnFabrication(Task<Plants>);

pub fn setup(mut commands: Commands, args: Res<crate::Args>) {
    if args.no_trees {
        return;
    }
    let bc = !args.no_bc;
    let pleines = args.full_tree_normals;
    let mois = args.lancement.month.unwrap_or(7).clamp(1, 12);
    commands.insert_resource(ForetEnFabrication(
        AsyncComputeTaskPool::get().spawn(async move { fabriquer(bc, mois, pleines) }),
    ));
}

/// Met la forêt en service dès qu'elle est prête.
pub fn installer(
    mut commands: Commands,
    tache: Option<ResMut<ForetEnFabrication>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut reglages: ResMut<ReglagesForet>,
    mut proches: ResMut<Assets<ProcheMaterial>>,
    args: Res<crate::Args>,
) {
    let Some(mut tache) = tache else { return };
    let Some(plants) = check_ready(&mut tache.0) else {
        return;
    };
    commands.remove_resource::<ForetEnFabrication>();
    let mio = |im: &Image| im.data.as_ref().map_or(0, Vec::len) as f64 / (1024.0 * 1024.0);
    println!(
        "forêt fabriquée en {:.1} s (atlas des vues : couleur {:.1} Mio, normales {:.1} Mio)",
        plants.duree,
        mio(&plants.couleur),
        mio(&plants.normales)
    );
    let base = StandardMaterial {
        perceptual_roughness: 0.92,
        reflectance: 0.04,
        cull_mode: None,
        ..default()
    };
    reglages.couleur = images.add(plants.couleur);
    reglages.normales = images.add(plants.normales);
    reglages.cadres = plants.cadres;
    let ext = Proche {
        vent: Vec4::ZERO,
        portee: Vec4::ZERO,
        ombre: Vec4::ZERO,
        origine: Vec4::ZERO,
        carte_ombres: crate::ombres::CARTE,
    };
    let mut materiaux = vec![proches.add(ProcheMaterial {
        base: StandardMaterial {
            base_color_texture: Some(images.add(plants.feuillage)),
            alpha_mode: AlphaMode::Mask(0.45),
            // Les normales sont bombées autour du houppier : ne pas les retourner au dos des cartes.
            double_sided: false,
            ..base.clone()
        },
        extension: ext.clone(),
    })];
    for (couleur, normale) in plants.ecorces {
        materiaux.push(proches.add(ProcheMaterial {
            base: StandardMaterial {
                base_color_texture: Some(images.add(couleur)),
                normal_map_texture: Some(images.add(normale)),
                cull_mode: Some(bevy::render::render_resource::Face::Back),
                ..base.clone()
            },
            extension: ext.clone(),
        }));
    }
    let parties = plants
        .maillages
        .into_iter()
        .enumerate()
        .map(|(k, (feuillage, bois))| {
            let essence = k % arbres::ESSENCES;
            let mut p = Vec::new();
            p.extend(feuillage.map(|f| (meshes.add(f), materiaux[0].clone())));
            p.extend(bois.map(|b| (meshes.add(b), materiaux[1 + ecorce_de(essence)].clone())));
            p
        })
        .collect();
    let (ident, lat, lon) = args
        .lancement
        .stream_site
        .as_ref()
        .map_or(("LFHJ", 45.654, 4.909), |(id, la, lo)| {
            (id.as_str(), *la, *lo)
        });
    commands.insert_resource(TreesView {
        proches: parties,
        materiaux_proches: materiaux,
        moyennes: plants.moyennes,
        teinte_photo: belle_saison(args.lancement.month),
        pistes: Arc::new(emprises(ident, (lat, lon))),
        couverts: None,
        cellules: HashMap::new(),
        instances: HashMap::new(),
        etabli: DVec3::ZERO,
        a_refaire: true,
        origine: DVec3::ZERO,
        bilan_dit: false,
        stable: false,
    });
}

/// Distance horizontale (m) d'un point au carré d'une cellule.
fn distance_cellule(x: f64, y: f64, c: (i64, i64)) -> f64 {
    crate::bati_view::rect_distance(x, y, centre(c), CELL)
}

/// Palier voulu à la distance `d`, avec hystérèse autour du palier actuel.
fn palier(d: f64, actuel: Option<u8>) -> u8 {
    let n = PALIERS.iter().position(|p| d < p.0).unwrap_or(2) as u8;
    match actuel {
        Some(a) if a != n => {
            let seuil = PALIERS[usize::from(a.min(n))].0;
            if (d - seuil).abs() < HYSTERESE { a } else { n }
        }
        _ => n,
    }
}

/// Plante les cellules autour de la caméra (en tâche de fond), tient à jour les arbres proches et les matériaux.
#[allow(clippy::too_many_arguments)]
pub fn update(
    mut commands: Commands,
    data: Res<TreesData>,
    view: Option<ResMut<TreesView>>,
    mut reglages: ResMut<ReglagesForet>,
    mut proches: ResMut<Assets<ProcheMaterial>>,
    args: Res<crate::Args>,
    ts: Res<TerrainSeed>,
    cam: Res<CameraSim>,
    origin: Res<RenderOrigin>,
    time: Res<Time>,
    clock: Res<Clock>,
    ombres: Res<crate::ombres::Ombres>,
    mut q: Query<(&TreeCell, &mut Transform), Without<ArbreProche>>,
    mut q_proches: Query<(&ArbreProche, &mut Transform), Without<TreeCell>>,
) {
    let _prof = crate::prof::scope("foret_view::update");
    let Some(mut view) = view else { return };
    let loin = portee(data.radius);
    let (cx, cy) = (cam.pos.x, cam.pos.y);
    let agl = cam.pos.z - ts.ground.height(cx, cy);
    // Au-dessus du rayon détaillé, plus aucun arbre n'est assez près pour mériter son maillage.
    let pres = if agl > data.detail_radius {
        0.0
    } else {
        data.detail_radius.min(loin)
    };

    let w = clock.sim.atmo.cond.wind;
    let vent = Vec4::new(w.0 as f32, -(w.1 as f32), time.elapsed_secs_wrapped(), 0.0);
    let limites = Vec4::new(pres as f32, BANDE_PROCHE, loin as f32, (loin * 0.12) as f32);
    let ombre = ombres.uniforme(origin.0, clock.sim.atmo.cond.wind, clock.cur.time);
    // Petit réglage : une seule vue au lieu de trois.
    let vues = if data.radius <= 1_000.0 { 1.0 } else { 3.0 };
    let o = to_render(DVec3::new(origin.0.x, origin.0.y, 0.0), DVec3::ZERO);
    reglages.uniformes = Uniformes {
        vent: vent.with_w(vues),
        portee: limites,
        ombre,
        origine: o.extend(0.0),
        nues: Vec4::new(
            essences_nues(args.lancement.month.unwrap_or(7)),
            0.0,
            0.0,
            0.0,
        ),
    };
    for h in &view.materiaux_proches {
        if let Some(mut m) = proches.get_mut(h) {
            m.extension.vent = vent;
            m.extension.portee = limites;
            m.extension.ombre = ombre;
            m.extension.origine = o.extend(0.0);
        }
    }

    // Cellules voulues, les plus proches d'abord.
    let mut voulues: Vec<((i64, i64), f64)> = Vec::new();
    if loin > 0.0 {
        let n = (loin / CELL).ceil() as i64 + 1;
        let (i0, j0) = ((cx / CELL).floor() as i64, (cy / CELL).floor() as i64);
        for j in j0 - n..=j0 + n {
            for i in i0 - n..=i0 + n {
                let d = distance_cellule(cx, cy, (i, j));
                if d < loin {
                    voulues.push(((i, j), d));
                }
            }
        }
        voulues.sort_by(|a, b| a.1.total_cmp(&b.1));
    }
    let ensemble: HashSet<(i64, i64)> = voulues.iter().map(|v| v.0).collect();
    view.cellules.retain(|k, c| {
        let garde = ensemble.contains(k);
        if !garde && let Some(e) = c.entite {
            commands.entity(e).despawn();
        }
        garde
    });

    // Intégrer les cellules terminées.
    let mut change = false;
    for (&c, cellule) in &mut view.cellules {
        let Some((niveau, tache)) = cellule.en_cours.as_mut() else {
            continue;
        };
        let niveau = *niveau;
        let Some(f) = check_ready(tache) else {
            continue;
        };
        cellule.en_cours = None;
        if let Some(e) = cellule.entite.take() {
            commands.entity(e).despawn();
        }
        if let Some((donnees, aabb)) = f.lointain {
            let [mx, my] = centre(c);
            let e = commands
                .spawn((
                    Imposteurs(donnees),
                    Transform::from_translation(to_render(DVec3::new(mx, my, 0.0), origin.0)),
                    aabb,
                    TreeCell(c),
                ))
                .id();
            cellule.entite = Some(e);
        }
        cellule.niveau = Some(niveau);
        cellule.arbres = Arc::new(f.arbres);
        change = true;
    }
    view.a_refaire |= change;

    // Lancer les fabrications qui manquent.
    let mut en_vol = view
        .cellules
        .values()
        .filter(|c| c.en_cours.is_some())
        .count();
    if en_vol < EN_VOL && !voulues.is_empty() {
        if view.couverts.is_none() {
            view.couverts = ts.ortho.as_ref().and_then(|o| o.detail()).and_then(|d| {
                let dir = d.dossier()?.with_file_name(crate::occupation::DOSSIER);
                Some(Arc::new(Couverts::new(dir, d.envergure())))
            });
        }
        let sources = Sources {
            forests: data.forests.clone(),
            cells: data.cells.clone(),
            ortho: ts.ortho.clone(),
            ground: ts.ground.clone(),
            canopy: data.canopy.clone(),
            couverts: view.couverts.clone(),
            pistes: view.pistes.clone(),
            moyennes: view.moyennes,
            teinte_photo: view.teinte_photo,
            haies: data.haies.clone(),
        };
        let pool = AsyncComputeTaskPool::get();
        for &(c, d) in &voulues {
            if en_vol >= EN_VOL {
                break;
            }
            let cellule = view.cellules.entry(c).or_default();
            let niveau = palier(d, cellule.niveau);
            if cellule.niveau == Some(niveau) || cellule.en_cours.is_some() {
                continue;
            }
            let s = sources.clone();
            let tache = pool.spawn(async move {
                let arbres = semer(c, niveau, &s);
                let lointain = instances_lointaines(c, &arbres);
                Fabrique { arbres, lointain }
            });
            cellule.en_cours = Some((niveau, tache));
            en_vol += 1;
        }
    }
    view.stable = en_vol == 0
        && voulues.iter().all(|&(c, d)| {
            view.cellules
                .get(&c)
                .is_some_and(|x| x.niveau == Some(palier(d, x.niveau)))
        });
    if en_vol == 0 && !view.bilan_dit && !view.cellules.is_empty() {
        view.bilan_dit = true;
        let arbres: usize = view.cellules.values().map(|c| c.arbres.len()).sum();
        eprintln!(
            "forêt : {arbres} arbres plantés, {:.1} Mo de géométrie au loin",
            (arbres * foret_gpu::OCTETS_PAR_ARBRE) as f64 / 1e6
        );
    }

    for (tag, mut t) in &mut q {
        let [mx, my] = centre(tag.0);
        t.translation = to_render(DVec3::new(mx, my, 0.0), origin.0);
    }

    // Arbres proches : la liste n'est refaite que quand on a bougé.
    if view.origine != origin.0 {
        view.origine = origin.0;
        for (a, mut t) in &mut q_proches {
            t.translation = to_render(a.0, origin.0);
        }
    }
    let ici = DVec3::new(cx, cy, cam.pos.z);
    if !view.a_refaire && view.etabli.distance(ici) < 6.0 && pres > 0.0 {
        return;
    }
    view.etabli = ici;
    view.a_refaire = false;
    let rayon = if pres > 0.0 { pres + 10.0 } else { 0.0 };
    let mut voulus: HashMap<(i64, i64), Arbre> = HashMap::new();
    if rayon > 0.0 {
        for (&c, cellule) in &view.cellules {
            if cellule.niveau != Some(0) || distance_cellule(cx, cy, c) > rayon {
                continue;
            }
            for a in cellule.arbres.iter() {
                if (a.x - cx).hypot(a.y - cy) < rayon {
                    voulus.insert(a.case, *a);
                }
            }
        }
    }
    view.instances.retain(|k, es| {
        let garde = voulus.contains_key(k);
        if !garde {
            for e in es {
                commands.entity(*e).despawn();
            }
        }
        garde
    });
    for (case, a) in voulus {
        if view.instances.contains_key(&case) {
            continue;
        }
        let place = DVec3::new(a.x, a.y, a.z);
        let tf = Transform {
            translation: to_render(place, origin.0),
            rotation: Quat::from_rotation_y(a.cap),
            scale: Vec3::new(a.hauteur * a.largeur, a.hauteur, a.hauteur * a.largeur),
        };
        let tag = MeshTag::new(u32::from_le_bytes(a.teinte));
        let parties = &view.proches[usize::from(cas(&a))];
        let es = parties
            .iter()
            .map(|(mesh, materiau)| {
                commands
                    .spawn((
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(materiau.clone()),
                        tf,
                        tag.clone(),
                        ArbreProche(place),
                    ))
                    .id()
            })
            .collect();
        view.instances.insert(case, es);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Plat;
    impl Ground for Plat {
        fn height(&self, _: f64, _: f64) -> f64 {
            100.0
        }
    }

    fn sources(forests: Vec<Forest>) -> Sources {
        let cells = Arc::new(forest_grid(&forests, CELL));
        Sources {
            forests: Arc::new(forests),
            cells,
            ortho: None,
            ground: Arc::new(Plat),
            canopy: None,
            couverts: None,
            pistes: Arc::new(Vec::new()),
            moyennes: [Vec3::splat(0.1); 8],
            haies: Arc::default(),
            teinte_photo: true,
        }
    }

    fn carre_de_conifères() -> Forest {
        Forest {
            id: "t".into(),
            nature: "Forêt fermée de conifères".into(),
            rings: vec![vec![[0.0, 0.0], [240.0, 0.0], [240.0, 240.0], [0.0, 240.0]]],
        }
    }

    #[test]
    fn la_foret_reste_dans_sa_zone_et_le_lointain_en_est_un_sous_ensemble() {
        let s = sources(vec![carre_de_conifères()]);
        let pres = semer((0, 0), 0, &s);
        assert!(pres.len() > 700, "{}", pres.len());
        assert!(
            pres.iter()
                .all(|a| (-4.0..244.0).contains(&a.x) && (-4.0..244.0).contains(&a.y))
        );
        let conifères = pres.iter().filter(|a| (4..=6).contains(&a.essence)).count();
        assert!(
            conifères * 10 > pres.len() * 8,
            "{conifères}/{}",
            pres.len()
        );
        let loin = semer((0, 0), 2, &s);
        assert!(loin.len() * 3 < pres.len());
        let cases: HashSet<_> = pres.iter().map(|a| a.case).collect();
        assert!(loin.iter().all(|a| cases.contains(&a.case)));
        // Déterminisme.
        assert_eq!(pres, semer((0, 0), 0, &s));
    }

    #[test]
    fn les_haies_poussent_le_long_de_leur_ligne_et_nulle_part_ailleurs() {
        let mut s = sources(Vec::new());
        s.ortho = None;
        s.haies = Arc::new(Haies::new(vec![Haie {
            id: "h".into(),
            ligne: vec![[10.0, 100.0], [300.0, 100.0], [300.0, 400.0]],
            hauteur: 8.0,
            largeur: 4.0,
        }]));
        let mut arbres = Vec::new();
        semer_haies((0, 0), 1.0, 1.0, &s, &mut arbres);
        assert!(arbres.len() > 200, "{}", arbres.len());
        let pres = |a: &Arbre| (a.y - 100.0).abs() < 1.1 || (a.x - 300.0).abs() < 1.1;
        assert!(arbres.iter().all(pres));
        assert!(arbres.iter().any(|a| a.essence == BUISSON));
        assert!(
            arbres
                .iter()
                .any(|a| a.essence != BUISSON && a.hauteur >= 8.0)
        );
        let cases: HashSet<_> = arbres.iter().map(|a| a.case).collect();
        assert_eq!(cases.len(), arbres.len());
    }

    #[test]
    fn une_piste_reste_degagee() {
        let mut s = sources(vec![carre_de_conifères()]);
        s.pistes = Arc::new(emprises("ZZZZ", (0.0, 0.0)));
        let p = s.pistes.clone();
        assert!(
            semer((0, 0), 0, &s)
                .iter()
                .all(|a| !p.iter().any(|e| e.proche(a.x, a.y, DEGAGEMENT_PISTE)))
        );
    }

    #[test]
    fn la_photo_distingue_forêt_champ_eau_et_neige() {
        assert_eq!(lire_photo([40.0, 60.0, 36.0]), Couvert::Foret);
        assert_eq!(lire_photo([70.0, 92.0, 55.0]), Couvert::Broussaille);
        assert_eq!(lire_photo([150.0, 160.0, 100.0]), Couvert::Rien); // prairie claire
        assert_eq!(lire_photo([30.0, 50.0, 80.0]), Couvert::Rien); // eau
        assert_eq!(lire_photo([230.0, 235.0, 240.0]), Couvert::Rien); // neige
        assert_eq!(lire_photo([90.0, 80.0, 70.0]), Couvert::Rien); // roche, labour
    }

    #[test]
    fn chaque_arbre_a_une_instance_et_la_boite_les_contient() {
        let s = sources(vec![carre_de_conifères()]);
        let arbres = semer((0, 0), 0, &s);
        let (donnees, aabb) = instances_lointaines((0, 0), &arbres).unwrap();
        assert_eq!(donnees.len(), foret_gpu::OCTETS_PAR_ARBRE * arbres.len());
        assert!(aabb.max().y > 100.0 && aabb.min().y < 100.0);
        assert!(instances_lointaines((0, 0), &[]).is_none());
    }

    #[test]
    fn la_graine_d_un_arbre_suit_sa_case_jusqu_aux_deux_programmes() {
        let mut s = sources(vec![carre_de_conifères()]);
        s.haies = Arc::new(Haies::new(vec![Haie {
            id: "h".into(),
            ligne: vec![[10.0, 300.0], [400.0, 300.0]],
            hauteur: 8.0,
            largeur: 4.0,
        }]));
        let arbres = semer((0, 0), 0, &s);
        let (donnees, _) = instances_lointaines((0, 0), &arbres).unwrap();
        for (a, i) in arbres
            .iter()
            .zip(donnees.as_chunks::<{ foret_gpu::OCTETS_PAR_ARBRE }>().0)
        {
            let g = graine(a.case);
            // Au loin : quatrième octet de la teinte. De près : bits 24 à 31 du `MeshTag`.
            assert_eq!(i[foret_gpu::OCTETS_PAR_ARBRE - 1], g);
            assert_eq!(u32::from_le_bytes(a.teinte) >> 24, u32::from(g));
        }
        // La graine est la même à tous les paliers et se répartit sur tout l'octet.
        let loin = semer((0, 0), 2, &s);
        assert!(loin.iter().all(|a| a.teinte[3] == graine(a.case)));
        let valeurs: HashSet<u8> = arbres.iter().map(|a| a.teinte[3]).collect();
        assert!(valeurs.len() > 200, "{}", valeurs.len());
        let moyenne =
            arbres.iter().map(|a| f64::from(a.teinte[3])).sum::<f64>() / arbres.len() as f64;
        assert!((110.0..145.0).contains(&moyenne), "{moyenne}");
    }

    #[test]
    fn maillage_et_imposteur_partagent_la_meme_bascule() {
        let proche = include_str!("foret_proche.wesl");
        let loin = include_str!("foret_imposteur.wesl");
        // Le corps d'une fonction, de sa déclaration à l'accolade fermante en début de ligne.
        let fonction = |source: &str, nom: &str| {
            let debut = source.find(&format!("fn {nom}(")).expect(nom);
            let fin = source[debut..].find("\n}").expect(nom);
            source[debut..debut + fin].to_string()
        };
        for nom in ["a_l_imposteur", "trame", "alea_arbre"] {
            assert_eq!(fonction(proche, nom), fonction(loin, nom), "{nom}");
        }
        assert!(
            proche.contains("const FONDU: f32 = 6.0;") && loin.contains("const FONDU: f32 = 6.0;")
        );
        // Aucun tirage sur la place recentrée.
        for source in [proche, loin] {
            assert!(!source.contains("43758"));
        }
    }

    #[test]
    fn les_paliers_ont_une_hystérèse() {
        assert_eq!(palier(500.0, None), 0);
        assert_eq!(palier(1_150.0, Some(0)), 0);
        assert_eq!(palier(1_250.0, Some(0)), 1);
        assert_eq!(palier(1_050.0, Some(1)), 1);
        assert_eq!(palier(9_000.0, Some(1)), 2);
        assert!(portee(0.0) == 0.0 && portee(600.0) == 1_500.0 && portee(5_000.0) == PORTEE_MAX);
    }

    #[test]
    fn la_case_d_un_arbre_tient_compte_de_sa_variante() {
        let s = sources(vec![carre_de_conifères()]);
        let arbres = semer((0, 0), 0, &s);
        assert!((0..VARIANTES as u8).all(|v| arbres.iter().any(|a| a.variante == v)));
        assert!(
            arbres
                .iter()
                .all(|a| usize::from(cas(a)) < arbres::ESSENCES * VARIANTES)
        );
    }
    #[test]
    fn hors_des_bois_la_carte_au_metre_plante_les_arbres() {
        let dir = std::env::temp_dir().join(format!("fg-semis-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // Une tuile de 480 m (une cellule) : bois de feuillus à l'ouest, pré à l'est.
        image::RgbaImage::from_fn(480, 480, |x, _| {
            image::Rgba(if x < 240 {
                [76, 145, 41, 255]
            } else {
                [140, 215, 106, 255]
            })
        })
        .save(dir.join("0_0.png"))
        .unwrap();
        let mut s = sources(Vec::new());
        s.couverts = Some(Arc::new(Couverts::new(dir.clone(), CELL)));
        let arbres = semer((0, 0), 0, &s);
        assert!(arbres.len() > 1_000, "{}", arbres.len());
        assert!(arbres.iter().all(|a| a.x < 243.0));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
