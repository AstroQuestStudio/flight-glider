//! Photos aériennes (BD ORTHO de l'IGN) : décodées en mémoire, rangées par tuile de 6,4 km, puis rééchantillonnées en
//! une texture par morceau de terrain (bilinéaire). Hors couverture, le pixel prend la couleur procédurale de repli.
//!
//! Disposition du dossier (produit par `tools/telecharger-ortho.ps1`) : `origine.txt` (même format que le relief) et
//! `<ix>_<iy>.jpg`, première ligne au nord, tuile (ix, iy) = carré de côté `cellules × maille` d'origine
//! `(ix, iy) × étendue` dans le repère local (x est, y nord).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};

/// Nombre de niveaux de mipmaps d'une texture carrée de côté `side` (puissance de deux) : de `side` à 1 pixel.
pub fn mip_levels(side: usize) -> u32 {
    side.max(1).ilog2() + 1
}

/// Mémoire maximale (octets) des photos décodées gardées en cache : au-delà, les tuiles les moins récemment utilisées
/// sont retirées (elles se rechargent depuis le disque à la demande). Réglage : 160 Mo.
const CACHE_BYTES: usize = 160 * 1024 * 1024;

/// Largeur (m) du fondu entre la couche de détail et la couche large, le long du bord de la couche de détail : sans lui, la
/// netteté passe d'un coup de 0,5 m à 3 m par pixel.
const FEATHER_M: f64 = 60.0;

struct Tile {
    /// Pixels RGB, première ligne au nord.
    rgb: Vec<u8>,
    n: usize,
}

/// Cache LRU des tuiles décodées.
#[derive(Default)]
struct Cache {
    /// Clé : (tuile, niveau de réduction) ; niveau 0 = pleine résolution, niveau k = réduit d'un facteur 2^k.
    map: HashMap<((i64, i64), u8), (Arc<Tile>, u64)>,
    bytes: usize,
    clock: u64,
    /// Nombre de décodages depuis le disque (pour les mesures et les tests).
    decoded: usize,
}

/// Chemin et côté (pixels) de chaque photo, par tuile.
type Fichiers = HashMap<(i64, i64), (PathBuf, usize)>;

/// Relève les photos `ix_iy.jpg` du dossier qui ne sont pas encore dans `files`. Seul l'en-tête JPEG est lu.
fn indexer(dir: &Path, files: &mut Fichiers) -> Result<usize, String> {
    let avant = files.len();
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{} : {e}", dir.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("jpg") {
            continue;
        }
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let Some((sx, sy)) = stem.split_once('_') else {
            continue;
        };
        let (Ok(ix), Ok(iy)) = (sx.parse::<i64>(), sy.parse::<i64>()) else {
            continue;
        };
        if files.contains_key(&(ix, iy)) {
            continue;
        }
        let (w, h) =
            image::image_dimensions(&path).map_err(|e| format!("{} : {e}", path.display()))?;
        if w != h {
            return Err(format!("{} : image non carrée", path.display()));
        }
        files.insert((ix, iy), (path, w as usize));
    }
    Ok(files.len() - avant)
}

/// Les ombres cuites dans la photo aérienne sont relevées : le jeu pose ses propres ombres, à l'heure qu'il est, et les
/// deux ensemble faisaient des taches violettes au pied des arbres et des maisons. Deux cas : le noir (sous
/// [`SEUIL_OMBRE`]) est éclairci et perd son voile bleu ; l'ombre portée, plus claire mais **bleutée** (lumière du seul
/// ciel), est ramenée vers un vert d'herbe à l'ombre. Le reste ne change pas. Réglage jugé à l'œil.
fn adoucir_ombres(rgb: &mut [u8]) {
    for p in rgb.as_chunks_mut::<3>().0 {
        let [r, g, b] = p.map(u32::from);
        let lum = (77 * r + 150 * g + 29 * b) >> 8;
        if lum >= SEUIL_PENOMBRE {
            continue;
        }
        // Parts en deux cent-cinquante-sixièmes.
        let noir = SEUIL_OMBRE.saturating_sub(lum) * 256 / SEUIL_OMBRE;
        let penombre = ((SEUIL_PENOMBRE - lum) * 256 / (SEUIL_PENOMBRE - 48)).min(256);
        // Le bleu égale ou dépasse le vert : ni feuillage ni herbe.
        let voile = (b + 8).saturating_sub(g).min(12) * 256 / 12;
        let portee = penombre * voile / 256;
        let sans_voile = b - b.saturating_sub(g) * noir / 256;
        let releve = [r, g, sans_voile].map(|c| (c * (256 + noir * 4 / 5) / 256).min(255));
        let clarte = lum * 13 / 8;
        let herbe = [232, 268, 205].map(|k| clarte * k / 256);
        for k in 0..3 {
            p[k] = ((releve[k] * (256 - portee) + herbe[k] * portee) / 256).min(255) as u8;
        }
    }
}

/// Clarté (0 à 255) sous laquelle une photo est tenue pour noire.
const SEUIL_OMBRE: u32 = 64;
/// Clarté sous laquelle un point bleuté est tenu pour à l'ombre.
const SEUIL_PENOMBRE: u32 = 72;

/// Photos aériennes **à la demande** : seuls les noms de fichiers sont gardés en mémoire ; une tuile est lue et décodée
/// quand un morceau de terrain en a besoin, puis conservée dans un cache plafonné.
pub struct Ortho {
    /// Chemin et côté (pixels) de chaque photo.
    files: RwLock<Fichiers>,
    /// Dossier indexé (`None` pour des photos en mémoire) : relu pour voir les photos arrivées en vol.
    dir: Option<PathBuf>,
    cache: Mutex<Cache>,
    /// Un verrou par tuile en cours de décodage : la première tâche décode, les autres attendent le résultat au lieu de
    /// décoder la même photo en même temps (plusieurs dizaines de Mo de mémoire temporaire chacune).
    decoding: Mutex<HashMap<(i64, i64), Arc<Mutex<()>>>>,
    cap: usize,
    span: f64,
    /// Compresser les textures de morceaux en BC1 (4 bits par pixel, 8 fois moins de mémoire graphique que le RGBA8).
    pub compress: bool,
    /// Couche de photos plus fines (tuiles plus petites, pixel plus fin) consultée **en priorité** là où elle existe ;
    /// la couche large sert partout ailleurs. `None` si le dossier `ortho-detail` est absent.
    detail: Option<Box<Ortho>>,
}

fn kv(text: &str, key: &str) -> Option<f64> {
    text.lines()
        .filter_map(|l| l.split_once('='))
        .find(|(k, _)| k.trim() == key)?
        .1
        .trim()
        .parse()
        .ok()
}

/// Couleur (RGB 0..255) au point local `(x, y)` dans la tuile `(ix, iy)` de côté `span`, interpolation bilinéaire.
/// Réduit une tuile d'un facteur 2^lod (moyenne de blocs, lod ≥ 1).
fn reduce(t: &Tile, lod: u8) -> Tile {
    let f = 1usize << lod;
    let n = (t.n / f).max(1);
    let mut rgb = Vec::with_capacity(n * n * 3);
    for j in 0..n {
        for i in 0..n {
            let mut acc = [0u32; 3];
            let mut count = 0u32;
            for dj in 0..f {
                for di in 0..f {
                    let (x, y) = ((i * f + di).min(t.n - 1), (j * f + dj).min(t.n - 1));
                    let o = (y * t.n + x) * 3;
                    for (a, v) in acc.iter_mut().zip(&t.rgb[o..o + 3]) {
                        *a += u32::from(*v);
                    }
                    count += 1;
                }
            }
            for a in acc {
                rgb.push(((a + count / 2) / count) as u8);
            }
        }
    }
    Tile { rgb, n }
}

/// Un bloc de colonnes d'une même tuile : de quelle colonne à quelle colonne, et pour chacune les deux colonnes de la
/// photo (en octets) et la part de la seconde. Mêmes formules que [`sample_tile`].
struct Bloc {
    debut: usize,
    tuile: Arc<Tile>,
    colonnes: Vec<(usize, usize, f32)>,
}

/// Lit une couche ligne par ligne ; les blocs ne sont refaits que quand la ligne change de rangée de tuiles.
struct Lecteur<'a> {
    span: f64,
    tuiles: &'a HashMap<(i64, i64), Arc<Tile>>,
    xs: &'a [f64],
    rangee: Option<i64>,
    blocs: Vec<Bloc>,
}

impl<'a> Lecteur<'a> {
    fn new(span: f64, tuiles: &'a HashMap<(i64, i64), Arc<Tile>>, xs: &'a [f64]) -> Self {
        Self {
            span,
            tuiles,
            xs,
            rangee: None,
            blocs: Vec::new(),
        }
    }

    fn preparer(&mut self, iy: i64) {
        self.blocs.clear();
        let span = self.span;
        let mut debut = 0;
        while debut < self.xs.len() {
            let ix = (self.xs[debut] / span).floor() as i64;
            let fin = debut
                + self.xs[debut..]
                    .iter()
                    .take_while(|&&x| (x / span).floor() as i64 == ix)
                    .count();
            if let Some(t) = self.tuiles.get(&(ix, iy)) {
                let dernier = t.n as f64 - 1.0;
                let colonnes = self.xs[debut..fin]
                    .iter()
                    .map(|&x| {
                        let u = (x - ix as f64 * span) / span * t.n as f64 - 0.5;
                        let u0 = u.floor();
                        (
                            u0.clamp(0.0, dernier) as usize * 3,
                            (u0 + 1.0).clamp(0.0, dernier) as usize * 3,
                            (u - u0) as f32,
                        )
                    })
                    .collect();
                self.blocs.push(Bloc {
                    debut,
                    tuile: t.clone(),
                    colonnes,
                });
            }
            debut = fin;
        }
    }

    /// Remplit `out` avec la ligne d'ordonnée `y` (`None` hors couverture) ; vrai si au moins un texel est couvert.
    fn ligne(&mut self, y: f64, out: &mut [Option<[f32; 3]>]) -> bool {
        let iy = (y / self.span).floor() as i64;
        if self.rangee != Some(iy) {
            self.preparer(iy);
            self.rangee = Some(iy);
        }
        out.fill(None);
        for b in &self.blocs {
            let n = b.tuile.n;
            let v = (1.0 - (y - iy as f64 * self.span) / self.span) * n as f64 - 0.5;
            let v0 = v.floor();
            let fv = (v - v0) as f32;
            let dernier = n as f64 - 1.0;
            let haut = &b.tuile.rgb[v0.clamp(0.0, dernier) as usize * n * 3..][..n * 3];
            let bas = &b.tuile.rgb[(v0 + 1.0).clamp(0.0, dernier) as usize * n * 3..][..n * 3];
            for (o, &(i0, i1, fu)) in out[b.debut..].iter_mut().zip(&b.colonnes) {
                *o = Some(std::array::from_fn(|k| {
                    let (a, b) = (f32::from(haut[i0 + k]), f32::from(haut[i1 + k]));
                    let (c, d) = (f32::from(bas[i0 + k]), f32::from(bas[i1 + k]));
                    let top = a + (b - a) * fu;
                    let bot = c + (d - c) * fu;
                    top + (bot - top) * fv
                }));
            }
        }
        !self.blocs.is_empty()
    }
}

/// Positions des texels CALÉS SUR LES BORDS : le premier et le dernier sont exactement sur l'arête du carré. Deux
/// morceaux voisins du même niveau lisent alors la même couleur le long de leur arête commune (plus de couture due au
/// demi-texel de décalage) ; les coordonnées de texture des sommets en tiennent compte (`terrain.rs`). Ligne 0 au nord.
fn grille_calee(x0: f64, y0: f64, size: f64, n: usize) -> (Vec<f64>, Vec<f64>) {
    let xs = (0..n)
        .map(|c| x0 + size * c as f64 / (n - 1) as f64)
        .collect();
    let ys = (0..n)
        .map(|r| y0 + size * (1.0 - r as f64 / (n - 1) as f64))
        .collect();
    (xs, ys)
}

/// Couleur (RGB 0..255) au point local dans la tuile.
fn sample_tile(t: &Tile, span: f64, ix: i64, iy: i64, x: f64, y: f64) -> [f32; 3] {
    // Position en pixels dans la tuile (centres de pixels), ligne 0 au nord.
    let u = (x - ix as f64 * span) / span * t.n as f64 - 0.5;
    let v = (1.0 - (y - iy as f64 * span) / span) * t.n as f64 - 0.5;
    let (u0, v0) = (u.floor(), v.floor());
    let (fu, fv) = ((u - u0) as f32, (v - v0) as f32);
    let px = |i: f64, j: f64| {
        let (i, j) = (
            i.clamp(0.0, t.n as f64 - 1.0) as usize,
            j.clamp(0.0, t.n as f64 - 1.0) as usize,
        );
        let o = (j * t.n + i) * 3;
        [t.rgb[o] as f32, t.rgb[o + 1] as f32, t.rgb[o + 2] as f32]
    };
    let (a, b, c, d) = (
        px(u0, v0),
        px(u0 + 1.0, v0),
        px(u0, v0 + 1.0),
        px(u0 + 1.0, v0 + 1.0),
    );
    let mut out = [0.0; 3];
    for k in 0..3 {
        let top = a[k] + (b[k] - a[k]) * fu;
        let bot = c[k] + (d[k] - c[k]) * fu;
        out[k] = top + (bot - top) * fv;
    }
    out
}

impl Ortho {
    /// Indexe les photos du dossier (sans les décoder : seules les dimensions de l'en-tête JPEG sont lues). Erreur si le
    /// dossier est absent ou vide, ou si une photo n'est pas carrée.
    pub fn load(dir: &Path) -> Result<Self, String> {
        let meta = std::fs::read_to_string(dir.join("origine.txt"))
            .map_err(|e| format!("{} : {e}", dir.join("origine.txt").display()))?;
        let span = kv(&meta, "cellules").ok_or("origine.txt : `cellules` absent")?
            * kv(&meta, "maille").ok_or("origine.txt : `maille` absent")?;
        let mut files = HashMap::new();
        indexer(dir, &mut files)?;
        if files.is_empty() {
            return Err(format!("aucune photo .jpg dans {}", dir.display()));
        }
        Ok(Self {
            files: RwLock::new(files),
            dir: Some(dir.to_path_buf()),
            cache: Mutex::new(Cache::default()),
            decoding: Mutex::new(HashMap::new()),
            cap: CACHE_BYTES,
            span,
            compress: true,
            detail: None,
        })
    }

    /// Photos déjà en mémoire (tests) : aucun fichier n'est lu.
    #[cfg(test)]
    fn from_memory(tiles: HashMap<(i64, i64), Tile>, span: f64) -> Self {
        let mut cache = Cache::default();
        let mut files = HashMap::new();
        for (k, t) in tiles {
            cache.bytes += t.rgb.len();
            let n = t.n;
            cache.map.insert((k, 0), (Arc::new(t), 0));
            files.insert(k, (PathBuf::from("memoire"), n));
        }
        Self {
            files: RwLock::new(files),
            dir: None,
            cache: Mutex::new(cache),
            decoding: Mutex::new(HashMap::new()),
            cap: usize::MAX,
            span,
            compress: false,
            detail: None,
        }
    }

    /// Ajoute la couche de détail (voir `detail`). Elle garde son propre cache plafonné.
    pub fn with_detail(mut self, detail: Ortho) -> Self {
        self.detail = Some(Box::new(detail));
        self
    }

    fn fichiers(&self) -> std::sync::RwLockReadGuard<'_, Fichiers> {
        self.files.read().unwrap_or_else(|e| e.into_inner())
    }

    /// Dossier des photos, `None` pour des photos en mémoire.
    pub fn dossier(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    /// Côté (m) d'une tuile.
    pub fn envergure(&self) -> f64 {
        self.span
    }

    /// La couche de détail, si elle existe.
    pub fn detail(&self) -> Option<&Ortho> {
        self.detail.as_deref()
    }

    /// Ajoute les photos apparues dans le dossier depuis l'indexation (chargées en vol). Rend leur nombre.
    pub fn relire(&self) -> usize {
        let Some(dir) = &self.dir else { return 0 };
        // Le dossier est lu à part, sans bloquer les lecteurs.
        let mut nouveaux = self.fichiers().clone();
        let Ok(n @ 1..) = indexer(dir, &mut nouveaux) else {
            return 0;
        };
        *self.files.write().unwrap_or_else(|e| e.into_inner()) = nouveaux;
        n
    }

    /// Couleur (sRGB) de la photo de détail en chaque point, `None` hors d'elle : la médiane de cinq relevés à 1,5 m, qui
    /// écarte une cheminée, une ombre ou un bout de jardin. Chaque tuile n'est décodée qu'une fois.
    pub fn couleurs_detail(&self, points: &[[f64; 2]]) -> Vec<Option<[u8; 3]>> {
        let mut out = vec![None; points.len()];
        let Some(d) = self.detail.as_deref() else {
            return out;
        };
        let tuile = |p: [f64; 2]| {
            (
                (p[0] / d.span).floor() as i64,
                (p[1] / d.span).floor() as i64,
            )
        };
        let mut ordre: Vec<usize> = (0..points.len()).collect();
        ordre.sort_by_key(|&i| tuile(points[i]));
        let mut courante: Option<((i64, i64), Option<Arc<Tile>>)> = None;
        for i in ordre {
            let [x, y] = points[i];
            let cle = tuile(points[i]);
            if courante.as_ref().is_none_or(|c| c.0 != cle) {
                courante = Some((cle, d.tile(cle, 0)));
            }
            let Some((_, Some(t))) = &courante else {
                continue;
            };
            let mut releves = [(0.0, 0.0), (1.5, 0.0), (-1.5, 0.0), (0.0, 1.5), (0.0, -1.5)]
                .map(|(dx, dy)| sample_tile(t, d.span, cle.0, cle.1, x + dx, y + dy));
            releves.sort_by(|a, b| (a[0] + a[1] + a[2]).total_cmp(&(b[0] + b[1] + b[2])));
            out[i] = Some(releves[2].map(|v| v.round() as u8));
        }
        out
    }

    /// Poids (0 à 1) de la couche de détail au point `(x, y)`, pour les essais : voir [`Ortho::poids_du_detail`].
    #[cfg(test)]
    fn detail_weight(&self, x: f64, y: f64) -> f32 {
        self.poids_du_detail(x, y, &mut HashMap::new())
    }

    /// Toutes les tuiles touchées par le carré existent-elles ?
    fn covers_all(&self, x0: f64, y0: f64, size: f64) -> bool {
        let (i0, i1) = (
            (x0 / self.span).floor() as i64,
            ((x0 + size) / self.span).floor() as i64,
        );
        let (j0, j1) = (
            (y0 / self.span).floor() as i64,
            ((y0 + size) / self.span).floor() as i64,
        );
        (j0..=j1).all(|j| (i0..=i1).all(|i| self.fichiers().contains_key(&(i, j))))
    }

    /// Quelles photos existent parmi celles dont dépend un carré (lui et ses abords, sur la largeur du fondu) : un bit
    /// par tuile, rangée par rangée. Change quand une photo arrive autour de lui.
    pub fn presence_autour(&self, x0: f64, y0: f64, size: f64) -> u64 {
        let indices = |v: f64| {
            ((v - FEATHER_M) / self.span).floor() as i64
                ..=((v + size + FEATHER_M) / self.span).floor() as i64
        };
        let fichiers = self.fichiers();
        indices(y0)
            .flat_map(|j| indices(x0).map(move |i| (i, j)))
            .enumerate()
            .filter(|(_, k)| fichiers.contains_key(k))
            .fold(0, |m, (rang, _)| m | 1 << (rang % 32))
    }

    /// Le carré de côté `size` (coin sud-ouest `(x0, y0)`) touche-t-il la couche de détail ?
    pub fn detail_covers(&self, x0: f64, y0: f64, size: f64) -> bool {
        self.detail.as_ref().is_some_and(|d| d.covers(x0, y0, size))
    }

    /// Nombre de photos de la couche de détail (0 si absente).
    pub fn detail_len(&self) -> usize {
        self.detail.as_ref().map_or(0, |d| d.len())
    }

    /// Nombre de photos disponibles.
    pub fn len(&self) -> usize {
        self.fichiers().len()
    }

    pub fn is_empty(&self) -> bool {
        self.fichiers().is_empty()
    }

    /// Le carré de côté size et de coin sud-ouest (x0, y0) touche-t-il au moins une photo ?
    pub fn covers(&self, x0: f64, y0: f64, size: f64) -> bool {
        let (i0, i1) = (
            (x0 / self.span).floor() as i64,
            ((x0 + size) / self.span).floor() as i64,
        );
        let (j0, j1) = (
            (y0 / self.span).floor() as i64,
            ((y0 + size) / self.span).floor() as i64,
        );
        (j0..=j1).any(|j| (i0..=i1).any(|i| self.fichiers().contains_key(&(i, j))))
    }

    /// Mémoire occupée par les photos décodées en cache (octets) et nombre de décodages depuis le disque.
    pub fn cache_stats(&self) -> (usize, usize) {
        let c = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        (c.bytes, c.decoded)
    }

    fn cached(&self, key: (i64, i64), lod: u8) -> Option<Arc<Tile>> {
        let mut c = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        c.clock += 1;
        let now = c.clock;
        let (t, stamp) = c.map.get_mut(&(key, lod))?;
        *stamp = now;
        Some(t.clone())
    }

    /// Tuile décodée au niveau de réduction `lod` (0 = pleine résolution), depuis le cache ou le disque. Les morceaux
    /// de terrain lointains n'ont besoin que de versions réduites : de petites images, jamais évincées en pratique.
    /// `None` si la photo n'existe pas ou ne se décode pas.
    fn tile(&self, key: (i64, i64), lod: u8) -> Option<Arc<Tile>> {
        if let Some(t) = self.cached(key, lod) {
            return Some(t);
        }
        let path = self.fichiers().get(&key)?.0.clone();
        // Un seul décodage à la fois par tuile : les autres tâches attendent ici, puis trouvent la tuile en cache.
        let gate = {
            let mut d = self.decoding.lock().unwrap_or_else(|e| e.into_inner());
            d.entry(key).or_default().clone()
        };
        let _guard = gate.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(t) = self.cached(key, lod) {
            return Some(t);
        }
        let img = image::open(&path).ok()?.to_rgb8();
        let n = img.width() as usize;
        let mut rgb = img.into_raw();
        adoucir_ombres(&mut rgb);
        let full = Tile { rgb, n };
        let tile = Arc::new(if lod == 0 { full } else { reduce(&full, lod) });
        let mut c = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        c.decoded += 1;
        c.clock += 1;
        let now = c.clock;
        if let Some((old, _)) = c.map.insert((key, lod), (tile.clone(), now)) {
            c.bytes -= old.rgb.len();
        }
        c.bytes += tile.rgb.len();
        // Éviction : on retire les tuiles les moins récemment utilisées (sauf celle qu'on vient de charger).
        while c.bytes > self.cap && c.map.len() > 1 {
            let Some(oldest) = c
                .map
                .iter()
                .filter(|(k, _)| **k != (key, lod))
                .min_by_key(|(_, (_, stamp))| *stamp)
                .map(|(k, _)| *k)
            else {
                break;
            };
            if let Some((t, _)) = c.map.remove(&oldest) {
                c.bytes -= t.rgb.len();
            }
        }
        Some(tile)
    }

    /// Niveau de réduction adapté à un texel de `texel_m` mètres : on lit des photos dont le pixel est au plus aussi
    /// fin que le texel (sinon on décoderait des millions de pixels pour en garder quelques-uns).
    fn lod_for(&self, key: (i64, i64), texel_m: f64) -> u8 {
        let fichiers = self.fichiers();
        let Some((_, n)) = fichiers.get(&key) else {
            return 0;
        };
        let tile_px = self.span / *n as f64;
        let max_lod = (*n).max(1).ilog2().saturating_sub(4) as f64; // jamais sous 16 × 16 pixels
        (texel_m / tile_px)
            .max(1.0)
            .log2()
            .floor()
            .clamp(0.0, max_lod) as u8
    }
    /// Couleur (RGB 0..255) au point local `(x, y)` par interpolation bilinéaire, `None` hors couverture.
    pub fn sample(&self, x: f64, y: f64) -> Option<[f32; 3]> {
        if let Some(c) = self.detail.as_ref().and_then(|d| d.sample(x, y)) {
            return Some(c);
        }
        let (ix, iy) = (
            (x / self.span).floor() as i64,
            (y / self.span).floor() as i64,
        );
        let t = self.tile((ix, iy), 0)?;
        Some(sample_tile(&t, self.span, ix, iy, x, y))
    }
    /// Tuiles de cette couche touchées par le carré de côté `size` (coin sud-ouest `(x0, y0)`), lues au niveau de réduction
    /// qui convient à des texels de `texel_m` mètres.
    fn local_tiles(
        &self,
        x0: f64,
        y0: f64,
        size: f64,
        texel_m: f64,
    ) -> HashMap<(i64, i64), Arc<Tile>> {
        let (i0, i1) = (
            (x0 / self.span).floor() as i64,
            ((x0 + size) / self.span).floor() as i64,
        );
        let (j0, j1) = (
            (y0 / self.span).floor() as i64,
            ((y0 + size) / self.span).floor() as i64,
        );
        let mut local = HashMap::new();
        for j in j0..=j1 {
            for i in i0..=i1 {
                if let Some(t) = self.tile((i, j), self.lod_for((i, j), texel_m)) {
                    local.insert((i, j), t);
                }
            }
        }
        local
    }

    /// Niveau 0 **seul** de [`Ortho::chunk_texture`] (mêmes octets) : la composition d'une fenêtre entière, qui sert de
    /// référence aux pages.
    #[cfg(test)]
    pub fn chunk_niveau0(
        &self,
        x0: f64,
        y0: f64,
        size: f64,
        side: usize,
        fallback: &dyn Fn(f64, f64) -> [f32; 3],
    ) -> Vec<u8> {
        let (xs, ys) = grille_calee(x0, y0, size, side);
        self.texels(&xs, &ys, (x0, y0, size), size / side as f64, fallback)
    }

    /// Niveau 0 (RGBA8 sRGB) d'une grille de texels : colonne `c` en `xs[c]`, ligne `r` en `ys[r]` (nord d'abord), tous
    /// dans le carré `(x0, y0, côté)`. `texel_m` choisit la réduction des photos lues.
    pub fn texels(
        &self,
        xs: &[f64],
        ys: &[f64],
        carre: (f64, f64, f64),
        texel_m: f64,
        fallback: &dyn Fn(f64, f64) -> [f32; 3],
    ) -> Vec<u8> {
        let mut out = Vec::with_capacity(xs.len() * ys.len() * 4);
        self.remplir(&mut out, carre, (xs, ys), texel_m, fallback, None);
        out
    }

    /// Ajoute à `out` les texels de la grille `xs × ys` ; `shade` a un octet par texel. `xs` croît et `ys` décroît : la
    /// tuile et les colonnes ne se calculent qu'une fois par bloc, pas à chaque texel.
    fn remplir(
        &self,
        out: &mut Vec<u8>,
        (x0, y0, size): (f64, f64, f64),
        (xs, ys): (&[f64], &[f64]),
        texel_m: f64,
        fallback: &dyn Fn(f64, f64) -> [f32; 3],
        shade: Option<&[u8]>,
    ) {
        // Les tuiles touchées par le carré, chargées une seule fois par couche (pas de verrou par pixel).
        let local = self.local_tiles(x0, y0, size, texel_m);
        let local_detail = self
            .detail
            .as_ref()
            .map(|d| d.local_tiles(x0, y0, size, texel_m));
        // Fondu au bord de la couche de détail : seulement pour les morceaux qui touchent ce bord (ailleurs, poids 1).
        let feather = self
            .detail
            .as_ref()
            .is_some_and(|d| !d.covers_all(x0 - FEATHER_M, y0 - FEATHER_M, size + 2.0 * FEATHER_M));
        let mut large = Lecteur::new(self.span, &local, xs);
        let mut fine = self
            .detail
            .as_ref()
            .zip(local_detail.as_ref())
            .map(|(d, l)| (d, Lecteur::new(d.span, l, xs)));
        let vide = vec![None; xs.len()];
        let mut ligne = vide.clone();
        let mut detail = vide;
        // Tuiles de détail manquantes autour de chaque tuile, relevées une fois : le fondu ne prend aucun verrou.
        let mut manques: HashMap<(i64, i64), Vec<(f64, f64)>> = HashMap::new();
        for (r, &y) in ys.iter().enumerate() {
            let fine_la = match &mut fine {
                Some((_, l)) => l.ligne(y, &mut detail),
                None => false,
            };
            // La couche large ne sert que là où le détail manque ou s'efface.
            let large_utile = !fine_la || feather || detail.iter().any(Option::is_none);
            if large_utile {
                large.ligne(y, &mut ligne);
            }
            let ombres = shade.map(|m| &m[r * xs.len()..(r + 1) * xs.len()]);
            for (c, &x) in xs.iter().enumerate() {
                let base = || match ligne[c] {
                    Some(c) => c,
                    None => {
                        let f = fallback(x, y);
                        [f[0] * 255.0, f[1] * 255.0, f[2] * 255.0]
                    }
                };
                let rgb = match (detail[c], &fine) {
                    (Some(v), Some((d, _))) if feather => {
                        let w = d.poids_du_detail(x, y, &mut manques);
                        if w >= 1.0 {
                            v
                        } else {
                            let b = base();
                            [
                                b[0] + (v[0] - b[0]) * w,
                                b[1] + (v[1] - b[1]) * w,
                                b[2] + (v[2] - b[2]) * w,
                            ]
                        }
                    }
                    (Some(v), _) => v,
                    (None, _) => base(),
                };
                let k = ombres.map_or(1.0, |m| f32::from(m[c]) / 255.0);
                // Arrondi au plus proche ; la conversion borne à 0..255.
                out.extend_from_slice(&[
                    (rgb[0] * k + 0.5) as u8,
                    (rgb[1] * k + 0.5) as u8,
                    (rgb[2] * k + 0.5) as u8,
                    255,
                ]);
            }
        }
    }

    /// Poids (0 à 1) de la couche de détail au point `(x, y)` : 1 loin du bord de sa couverture, 0 au bord, avec un
    /// lissage sur [`FEATHER_M`] mètres. La distance au bord est celle à la plus proche tuile **absente** parmi les huit
    /// voisines ; `manques` les garde d'un texel à l'autre.
    fn poids_du_detail(
        &self,
        x: f64,
        y: f64,
        manques: &mut HashMap<(i64, i64), Vec<(f64, f64)>>,
    ) -> f32 {
        let (ix, iy) = (
            (x / self.span).floor() as i64,
            (y / self.span).floor() as i64,
        );
        let autour = manques.entry((ix, iy)).or_insert_with(|| {
            let fichiers = self.fichiers();
            (-1..=1)
                .flat_map(|dj| (-1..=1).map(move |di| (di, dj)))
                .filter(|&(di, dj)| {
                    (di, dj) != (0, 0) && !fichiers.contains_key(&(ix + di, iy + dj))
                })
                .map(|(di, dj)| ((ix + di) as f64 * self.span, (iy + dj) as f64 * self.span))
                .collect()
        });
        let mut d = f64::MAX;
        for &(x0, y0) in autour.iter() {
            let dx = (x0 - x).max(0.0).max(x - (x0 + self.span));
            let dy = (y0 - y).max(0.0).max(y - (y0 + self.span));
            // Plus loin que le fondu, la distance exacte ne change rien au poids.
            if dx < FEATHER_M && dy < FEATHER_M {
                d = d.min(dx.hypot(dy));
            }
        }
        let t = (d / FEATHER_M).clamp(0.0, 1.0) as f32;
        t * t * (3.0 - 2.0 * t)
    }

    /// Texture RGBA8 (sRGB) de `side`² pixels (puissance de deux) d'un carré de côté `size` dont le coin sud-ouest est
    /// `(x0, y0)`, **avec toute sa chaîne de mipmaps** (niveau 0, puis 1, … jusqu'à 1 pixel, mis bout à bout).
    /// Ligne 0 au nord. `fallback(x, y)` donne la couleur (RGB 0..1) hors couverture.
    pub fn chunk_texture(
        &self,
        x0: f64,
        y0: f64,
        size: f64,
        side: usize,
        fallback: &dyn Fn(f64, f64) -> [f32; 3],
    ) -> Vec<u8> {
        self.chunk_texture_shaded(x0, y0, size, side, fallback, None)
    }

    /// Comme [`Ortho::chunk_texture`], avec un masque d'ombre facultatif (`side × side` octets, 255 = soleil) appliqué au
    /// niveau 0 **avant** le calcul des mipmaps : les niveaux réduits portent donc aussi les ombres.
    pub fn chunk_texture_shaded(
        &self,
        x0: f64,
        y0: f64,
        size: f64,
        side: usize,
        fallback: &dyn Fn(f64, f64) -> [f32; 3],
        shade: Option<&[u8]>,
    ) -> Vec<u8> {
        let n = side;
        let shade = shade.filter(|m| m.len() == n * n);
        let (xs, ys) = grille_calee(x0, y0, size, n);
        let mut out = Vec::with_capacity(n * n * 4 * 4 / 3 + 8);
        self.remplir(
            &mut out,
            (x0, y0, size),
            (&xs, &ys),
            size / n as f64,
            fallback,
            shade,
        );
        // Mipmaps : moyenne 2 × 2 directement à la suite du tampon sans réallocations par niveau.
        let (mut start, mut s) = (0usize, n);
        while s > 1 {
            let h = s / 2;
            let dst_base = out.len();
            out.resize(dst_base + h * h * 4, 255);
            let (faits, neuf) = out.split_at_mut(dst_base);
            for (r, ligne) in neuf.chunks_exact_mut(h * 4).enumerate() {
                let haut = &faits[start + 2 * r * s * 4..][..s * 4];
                let bas = &faits[start + (2 * r + 1) * s * 4..][..s * 4];
                for ((d, a), b) in ligne
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .zip(haut.as_chunks::<8>().0)
                    .zip(bas.as_chunks::<8>().0)
                {
                    for k in 0..4 {
                        let somme = u16::from(a[k])
                            + u16::from(a[k + 4])
                            + u16::from(b[k])
                            + u16::from(b[k + 4])
                            + 2;
                        d[k] = (somme / 4) as u8;
                    }
                }
            }
            start = dst_base;
            s = h;
        }
        out
    }
}

/// Encode un bloc de 4 × 4 pixels RGBA8 (64 octets, ligne par ligne) en un bloc BC1 de 8 octets, **mode 4 couleurs**
/// (couleurs de référence 565 avec c0 > c1, deux couleurs intermédiaires), par la méthode de la boîte englobante : les
/// extrêmes de chaque canal sont les deux couleurs de référence, rétrécies de 1/16 pour limiter l'effet des valeurs
/// isolées. Qualité suffisante pour des photos aériennes ; pas un encodeur de référence.
pub(crate) fn bc1_block(px: &[[u8; 4]; 16]) -> [u8; 8] {
    let (mut lo, mut hi) = ([255i32; 3], [0i32; 3]);
    for p in px {
        for k in 0..3 {
            lo[k] = lo[k].min(i32::from(p[k]));
            hi[k] = hi[k].max(i32::from(p[k]));
        }
    }
    let inset = |k: usize| ((hi[k] - lo[k]) >> 4, (hi[k] - lo[k]) >> 4);
    let to565 = |c: [i32; 3]| -> u16 {
        let r = ((c[0].clamp(0, 255) * 31 + 127) / 255) as u16;
        let g = ((c[1].clamp(0, 255) * 63 + 127) / 255) as u16;
        let b = ((c[2].clamp(0, 255) * 31 + 127) / 255) as u16;
        (r << 11) | (g << 5) | b
    };
    let from565 = |v: u16| -> [i32; 3] {
        let (r, g, b) = (
            i32::from(v >> 11),
            i32::from((v >> 5) & 63),
            i32::from(v & 31),
        );
        [
            (r * 255 + 15) / 31,
            (g * 255 + 31) / 63,
            (b * 255 + 15) / 31,
        ]
    };
    let max_c = [hi[0] - inset(0).0, hi[1] - inset(1).0, hi[2] - inset(2).0];
    let min_c = [lo[0] + inset(0).1, lo[1] + inset(1).1, lo[2] + inset(2).1];
    let (mut c0, mut c1) = (to565(max_c), to565(min_c));
    if c0 < c1 {
        std::mem::swap(&mut c0, &mut c1);
    }
    let mut out = [0u8; 8];
    out[0..2].copy_from_slice(&c0.to_le_bytes());
    out[2..4].copy_from_slice(&c1.to_le_bytes());
    if c0 == c1 {
        // Bloc uni : tous les indices à 0. (c0 == c1 avec c0 > c1 impossible : le mode 4 couleurs exige c0 > c1, mais
        // un bloc uni se décode correctement dans l'un ou l'autre mode puisque l'indice 0 renvoie c0.)
        return out;
    }
    let (p0, p1) = (from565(c0), from565(c1));
    // Les quatre couleurs de la palette sont alignées : la plus proche se lit sur la projection le long de p0 → p1
    // (un produit scalaire par pixel au lieu de quatre distances).
    let le_long =
        |c: [i32; 3]| c[0] * (p1[0] - p0[0]) + c[1] * (p1[1] - p0[1]) + c[2] * (p1[2] - p0[2]);
    let tiers = |a: [i32; 3], b: [i32; 3]| std::array::from_fn(|k| (2 * a[k] + b[k]) / 3);
    let (s0, s1) = (le_long(p0), le_long(p1));
    let (s2, s3) = (le_long(tiers(p0, p1)), le_long(tiers(p1, p0)));
    let mut bits = 0u32;
    for (i, p) in px.iter().enumerate() {
        let t = 2 * le_long([i32::from(p[0]), i32::from(p[1]), i32::from(p[2])]);
        // Rang le long de la droite (0 à 3), puis l'indice BC1 correspondant : 0, 2, 3, 1.
        let rang = u32::from(t > s0 + s2) + u32::from(t > s2 + s3) + u32::from(t > s3 + s1);
        bits |= ((0b01_11_10_00u32 >> (2 * rang)) & 3) << (2 * i);
    }
    out[4..8].copy_from_slice(&bits.to_le_bytes());
    out
}

/// Compresse une image RGBA8 `w` × `h` en BC1 (blocs de 8 octets, ligne de blocs par ligne de blocs). Les dimensions
/// non multiples de 4 sont complétées en répétant le bord.
pub fn bc1_encode(rgba: &[u8], w: usize, h: usize) -> Vec<u8> {
    let (bw, bh) = (w.div_ceil(4), h.div_ceil(4));
    let mut out = Vec::with_capacity(bw * bh * 8);
    let mut px = [[0u8; 4]; 16];
    for by in 0..bh {
        for bx in 0..bw {
            if bx * 4 + 4 <= w && by * 4 + 4 <= h {
                for (r, ligne) in px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    let o = ((by * 4 + r) * w + bx * 4) * 4;
                    ligne.as_flattened_mut().copy_from_slice(&rgba[o..o + 16]);
                }
            } else {
                for (i, slot) in px.iter_mut().enumerate() {
                    let (x, y) = ((bx * 4 + i % 4).min(w - 1), (by * 4 + i / 4).min(h - 1));
                    slot.copy_from_slice(&rgba[(y * w + x) * 4..][..4]);
                }
            }
            out.extend_from_slice(&bc1_block(&px));
        }
    }
    out
}

/// Chaîne de mipmaps BC1 à partir de la chaîne RGBA8 produite par [`Ortho::chunk_texture`] : même ordre, chaque niveau
/// compressé séparément.
pub fn bc1_chain(rgba_chain: &[u8], side: usize) -> Vec<u8> {
    let (mut start, mut s) = (0usize, side);
    let mut out = Vec::new();
    loop {
        out.extend_from_slice(&bc1_encode(&rgba_chain[start..start + s * s * 4], s, s));
        start += s * s * 4;
        if s == 1 {
            break;
        }
        s /= 2;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Décodeur BC1 de test (mode 4 couleurs, comme l'encodeur).
    fn bc1_decode(blocks: &[u8], w: usize, h: usize) -> Vec<u8> {
        let (bw, _) = (w.div_ceil(4), h.div_ceil(4));
        let from565 = |v: u16| -> [i32; 3] {
            let (r, g, b) = (
                i32::from(v >> 11),
                i32::from((v >> 5) & 63),
                i32::from(v & 31),
            );
            [
                (r * 255 + 15) / 31,
                (g * 255 + 31) / 63,
                (b * 255 + 15) / 31,
            ]
        };
        let mut out = vec![0u8; w * h * 4];
        for (n, blk) in blocks.as_chunks::<8>().0.iter().enumerate() {
            let (c0, c1) = (
                u16::from_le_bytes([blk[0], blk[1]]),
                u16::from_le_bytes([blk[2], blk[3]]),
            );
            let (p0, p1) = (from565(c0), from565(c1));
            let pal = [
                p0,
                p1,
                [
                    (2 * p0[0] + p1[0]) / 3,
                    (2 * p0[1] + p1[1]) / 3,
                    (2 * p0[2] + p1[2]) / 3,
                ],
                [
                    (p0[0] + 2 * p1[0]) / 3,
                    (p0[1] + 2 * p1[1]) / 3,
                    (p0[2] + 2 * p1[2]) / 3,
                ],
            ];
            let bits = u32::from_le_bytes([blk[4], blk[5], blk[6], blk[7]]);
            for i in 0..16 {
                let (x, y) = ((n % bw) * 4 + i % 4, (n / bw) * 4 + i / 4);
                if x < w && y < h {
                    let c = pal[((bits >> (2 * i)) & 3) as usize];
                    let o = (y * w + x) * 4;
                    out[o..o + 3].copy_from_slice(&[c[0] as u8, c[1] as u8, c[2] as u8]);
                    out[o + 3] = 255;
                }
            }
        }
        out
    }

    #[test]
    fn les_ombres_noires_sont_relevees_et_le_reste_ne_change_pas() {
        let mut px = [200u8, 190, 180, 20, 24, 44, 70, 70, 60];
        adoucir_ombres(&mut px);
        assert_eq!(px[..3], [200, 190, 180]);
        assert_eq!(px[6..], [70, 70, 60]);
        // L'ombre est plus claire et moins bleue.
        assert!(px[3] > 24 && px[4] > 30, "{px:?}");
        // Sans retrait du voile, l'écart entre bleu et vert serait de 29.
        assert!(px[5] < px[4], "{px:?}");
    }

    #[test]
    fn l_ombre_portee_bleutee_redevient_verte_et_le_feuillage_reste() {
        // Ombre mesurée sur la BD ORTHO de Falaise, puis un feuillage sombre.
        let mut px = [49u8, 52, 60, 40, 56, 40];
        adoucir_ombres(&mut px);
        assert!(px[1] > 70 && px[1] > px[2] + 10 && px[1] > px[0], "{px:?}");
        // Le feuillage ne reçoit que l'éclaircissement du noir.
        assert_eq!(px[3..], [47, 66, 47]);
    }

    #[test]
    fn les_photos_arrivees_apres_coup_sont_relevees() {
        let d = std::env::temp_dir().join(format!("fg-ortho-relire-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("origine.txt"), "cellules=256\nmaille=5\n").unwrap();
        image::RgbImage::new(8, 8).save(d.join("0_0.jpg")).unwrap();
        let o = Ortho::load(&d).unwrap();
        assert_eq!(o.relire(), 0);
        image::RgbImage::new(8, 8).save(d.join("-1_0.jpg")).unwrap();
        assert_eq!(o.relire(), 1);
        assert!(o.covers(-1000.0, 100.0, 10.0));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn bc1_a_la_bonne_taille_et_restitue_un_degrade_avec_une_erreur_faible() {
        // Dégradé diagonal 32 × 32 avec une légère texture.
        let (w, h) = (32usize, 32usize);
        let mut rgba = Vec::new();
        for y in 0..h {
            for x in 0..w {
                let v = (x * 4 + y * 3) as i32;
                rgba.extend_from_slice(&[
                    (v % 256) as u8,
                    (255 - v % 256) as u8,
                    ((x * 7 + y * 5) % 200) as u8,
                    255,
                ]);
            }
        }
        let bc = bc1_encode(&rgba, w, h);
        assert_eq!(bc.len(), (w / 4) * (h / 4) * 8, "4 bits par pixel");
        let back = bc1_decode(&bc, w, h);
        let mse: f64 = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .zip(back.as_chunks::<4>().0.iter())
            .map(|(a, b)| {
                (0..3)
                    .map(|k| (f64::from(a[k]) - f64::from(b[k])).powi(2))
                    .sum::<f64>()
                    / 3.0
            })
            .sum::<f64>()
            / (w * h) as f64;
        let psnr = 10.0 * (255.0f64 * 255.0 / mse.max(1e-9)).log10();
        assert!(psnr > 28.0, "PSNR {psnr:.1} dB");
        // Un bloc uni est restitué à la quantification 565 près.
        let uni: Vec<u8> = (0..16).flat_map(|_| [120u8, 200, 60, 255]).collect();
        let d = bc1_decode(&bc1_encode(&uni, 4, 4), 4, 4);
        assert!(
            (i32::from(d[0]) - 120).abs() <= 4
                && (i32::from(d[1]) - 200).abs() <= 3
                && (i32::from(d[2]) - 60).abs() <= 4
        );
    }

    /// Le choix par projection vaut la recherche de la couleur la plus proche, à l'arrondi de la palette près.
    #[test]
    fn bc1_par_projection_vaut_la_couleur_la_plus_proche() {
        let mut x = 0x2545_F491u32;
        let mut alea = move || {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x
        };
        let (mut choisi, mut meilleur) = (0i64, 0i64);
        for _ in 0..2_000 {
            let fond = alea();
            let px: [[u8; 4]; 16] = std::array::from_fn(|_| {
                let g = alea();
                std::array::from_fn(|k| {
                    ((fond >> (8 * k)) & 127) as u8 + ((g >> (8 * k)) & 63) as u8
                })
            });
            let bloc = bc1_block(&px);
            let rendu = bc1_decode(&bloc, 4, 4);
            // Les quatre couleurs du bloc, lues par des index imposés.
            let mut temoin = bloc;
            temoin[4..].copy_from_slice(&[0b1110_0100; 4]);
            let palette = bc1_decode(&temoin, 4, 4);
            for (i, p) in px.iter().enumerate() {
                let ecart = |q: &[u8]| {
                    (0..3)
                        .map(|k| (i64::from(p[k]) - i64::from(q[k])).pow(2))
                        .sum::<i64>()
                };
                choisi += ecart(&rendu[i * 4..i * 4 + 4]);
                meilleur += (0..4)
                    .map(|j| ecart(&palette[j * 4..j * 4 + 4]))
                    .min()
                    .unwrap_or(0);
            }
        }
        assert!(
            choisi * 1000 <= meilleur * 1002,
            "erreur {choisi} contre {meilleur}"
        );
    }

    #[test]
    fn la_chaine_de_mipmaps_bc1_a_la_taille_attendue() {
        let side = 64usize;
        // Chaîne RGBA bidon de la bonne longueur.
        let total: usize = (0..mip_levels(side))
            .map(|l| (side >> l) * (side >> l))
            .sum();
        let rgba: Vec<u8> = (0..total * 4).map(|i| (i % 251) as u8).collect();
        let bc = bc1_chain(&rgba, side);
        // Niveaux 64 .. 4 : (s/4)² blocs ; niveaux 2 et 1 : un bloc chacun.
        let blocks: usize = [64usize, 32, 16, 8, 4]
            .iter()
            .map(|s| (s / 4) * (s / 4))
            .sum::<usize>()
            + 2;
        assert_eq!(bc.len(), blocks * 8);
    }

    fn uniform(rgb: [u8; 3], n: usize) -> Tile {
        Tile {
            rgb: (0..n * n).flat_map(|_| rgb).collect(),
            n,
        }
    }

    /// Photo 4 × 4 : rouge au nord, bleu au sud (première ligne = nord).
    fn nord_rouge_sud_bleu() -> Ortho {
        let mut rgb = Vec::new();
        for row in 0..4 {
            for _ in 0..4 {
                rgb.extend_from_slice(if row < 2 { &[255, 0, 0] } else { &[0, 0, 255] });
            }
        }
        let mut tiles = HashMap::new();
        tiles.insert((0, 0), Tile { rgb, n: 4 });
        tiles.insert((1, 0), uniform([0, 255, 0], 2));
        Ortho::from_memory(tiles, 100.0)
    }

    #[test]
    fn le_nord_est_en_haut_de_la_photo() {
        let o = nord_rouge_sud_bleu();
        let nord = o.sample(50.0, 90.0).unwrap();
        let sud = o.sample(50.0, 10.0).unwrap();
        assert!(nord[0] > 250.0 && nord[2] < 5.0, "{nord:?}");
        assert!(sud[2] > 250.0 && sud[0] < 5.0, "{sud:?}");
        // À mi-hauteur : mélange à parts égales.
        let milieu = o.sample(50.0, 50.0).unwrap();
        assert!(
            (milieu[0] - 127.5).abs() < 1.0 && (milieu[2] - 127.5).abs() < 1.0,
            "{milieu:?}"
        );
    }

    #[test]
    fn la_couche_de_detail_passe_avant_la_couche_large() {
        // Couche large : une tuile rouge de 1000 m. Détail : une tuile verte de 250 m à l'origine.
        let mut base = HashMap::new();
        base.insert((0, 0), uniform([200, 0, 0], 8));
        let mut det = HashMap::new();
        det.insert((0, 0), uniform([0, 200, 0], 8));
        let o = Ortho::from_memory(base, 1000.0).with_detail(Ortho::from_memory(det, 250.0));
        assert_eq!(o.detail_len(), 1);
        let dedans = o.sample(100.0, 100.0).unwrap();
        assert!(dedans[1] > 150.0 && dedans[0] < 50.0, "{dedans:?}");
        let dehors = o.sample(600.0, 600.0).unwrap();
        assert!(dehors[0] > 150.0 && dehors[1] < 50.0, "{dehors:?}");
        // Un carré à cheval : son coin sud-ouest vient du détail (vert), son coin nord-est de la couche large (rouge).
        let n = 16;
        // Carré de 400 m dont le coin sud-ouest (100, 100) est à plus de FEATHER_M du bord de la couverture : détail pur.
        let t = o.chunk_texture(100.0, 100.0, 400.0, n, &|_, _| [0.0, 0.0, 1.0]);
        let sud_ouest = &t[((n - 1) * n) * 4..((n - 1) * n) * 4 + 3];
        let nord_est = &t[(n - 1) * 4..(n - 1) * 4 + 3];
        assert!(sud_ouest[1] > 150 && sud_ouest[0] < 50, "{sud_ouest:?}");
        assert!(nord_est[0] > 150 && nord_est[1] < 50, "{nord_est:?}");
    }

    #[test]
    fn le_detail_se_fond_dans_la_couche_large_au_bord_de_sa_couverture() {
        let mut det = HashMap::new();
        det.insert((0, 0), uniform([0, 200, 0], 8));
        let d = Ortho::from_memory(det, 1000.0);
        // Loin du bord (tuiles voisines absentes à plus de FEATHER_M) : poids 1 ; au bord : 0 ; entre les deux : continu.
        assert!((d.detail_weight(500.0, 500.0) - 1.0).abs() < 1e-6);
        assert!(d.detail_weight(0.0, 500.0) < 1e-6);
        let (a, b) = (d.detail_weight(20.0, 500.0), d.detail_weight(40.0, 500.0));
        assert!(0.0 < a && a < b && b < 1.0, "{a} {b}");
        // Pleine couverture : aucune tuile absente à proximité, donc aucun fondu.
        let mut tout = HashMap::new();
        for j in -1..=1 {
            for i in -1..=1 {
                tout.insert((i, j), uniform([0, 200, 0], 8));
            }
        }
        let t = Ortho::from_memory(tout, 1000.0);
        assert!((t.detail_weight(5.0, 5.0) - 1.0).abs() < 1e-6);
        assert!(t.covers_all(-900.0, -900.0, 1800.0));
        assert!(!t.covers_all(-1100.0, 0.0, 100.0));
    }

    #[test]
    fn un_carre_au_bord_du_detail_a_un_degrade_de_couleur() {
        // Base rouge de 1000 m ; détail vert sur la seule tuile de 250 m à l'origine.
        let mut base = HashMap::new();
        base.insert((0, 0), uniform([200, 0, 0], 8));
        let mut det = HashMap::new();
        det.insert((0, 0), uniform([0, 200, 0], 8));
        let o = Ortho::from_memory(base, 1000.0).with_detail(Ortho::from_memory(det, 250.0));
        // Ligne de texels le long de y = 125, de x = 150 à x = 250 : vert pur puis de plus en plus rouge vers le bord.
        let n = 16;
        let t = o.chunk_texture(150.0, 100.0, 100.0, n, &|_, _| [0.0, 0.0, 1.0]);
        let row = n / 2;
        let px = |c: usize| {
            let o = (row * n + c) * 4;
            (t[o] as i32, t[o + 1] as i32)
        };
        let (r_gauche, g_gauche) = px(0);
        let (r_droite, g_droite) = px(n - 1);
        assert!(
            g_gauche > r_gauche,
            "loin du bord : vert ({r_gauche},{g_gauche})"
        );
        assert!(
            r_droite > g_droite,
            "au bord : rouge ({r_droite},{g_droite})"
        );
        // Monotone : le rouge ne baisse jamais en approchant du bord.
        let rouges: Vec<i32> = (0..n).map(|c| px(c).0).collect();
        assert!(rouges.windows(2).all(|w| w[1] >= w[0] - 1), "{rouges:?}");
    }

    #[test]
    fn sans_detail_le_comportement_est_inchange() {
        let mut base = HashMap::new();
        base.insert((0, 0), uniform([200, 0, 0], 8));
        let o = Ortho::from_memory(base, 1000.0);
        assert_eq!(o.detail_len(), 0);
        let c = o.sample(100.0, 100.0).unwrap();
        assert!(c[0] > 150.0 && c[1] < 50.0);
    }

    /// Photo de bruit reproductible : toute erreur de position ou d'ordre se voit dans les octets.
    fn bruit(graine: u32, n: usize) -> Tile {
        let mut x = graine.wrapping_mul(2_654_435_761) | 1;
        let rgb = (0..n * n * 3)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                (x >> 24) as u8
            })
            .collect();
        Tile { rgb, n }
    }

    /// Le niveau 0 seul donne, texture finale comprise (mipmaps et BC1 refaits par `image_depuis_rgba`), les mêmes
    /// octets que l'ancien chemin qui calculait la chaîne de la photo puis la jetait. Avec et sans données fines, au
    /// bord de la couverture de détail (fondu) comme hors de toute couverture.
    #[test]
    fn le_niveau_zero_seul_donne_les_memes_textures_que_l_ancien_chemin() {
        let large = || {
            let mut t = HashMap::new();
            t.insert((0, 0), bruit(1, 64));
            Ortho::from_memory(t, 1000.0)
        };
        let fines = || {
            let mut t = HashMap::new();
            t.insert((0, 0), bruit(2, 128));
            t.insert((1, 0), bruit(3, 128));
            Ortho::from_memory(t, 250.0)
        };
        let repli = |_: f64, _: f64| [0.35, 0.37, 0.3];
        let n = 128;
        for o in [large(), large().with_detail(fines())] {
            // Cœur du détail, bord du détail (fondu), à cheval sur le vide.
            for (x0, y0) in [(60.0, 60.0), (440.0, 180.0), (-100.0, -50.0)] {
                let chaine = o.chunk_texture(x0, y0, 127.5, n, &repli);
                let niveau0 = o.chunk_niveau0(x0, y0, 127.5, n, &repli);
                assert_eq!(niveau0.len(), n * n * 4);
                assert_eq!(niveau0[..], chaine[..n * n * 4]);
                let ancien =
                    crate::toits_tuiles::image_depuis_rgba(n, n, &chaine[..n * n * 4], true);
                let neuf = crate::toits_tuiles::image_depuis_rgba(n, n, &niveau0, true);
                assert!(ancien.data.is_some() && ancien.data == neuf.data);
                assert_eq!(ancien.texture_descriptor, neuf.texture_descriptor);
            }
        }
    }

    #[test]
    fn hors_couverture_on_prend_la_couleur_de_repli() {
        let o = nord_rouge_sud_bleu();
        assert!(o.sample(-5.0, 50.0).is_none() && o.sample(50.0, 150.0).is_none());
        // Un carré à cheval sur la tuile (0,0) et le vide à l'ouest : moitié photo, moitié repli blanc.
        let side = 64;
        let tex = o.chunk_texture(-100.0, 0.0, 200.0, side, &|_, _| [1.0, 1.0, 1.0]);
        // Chaîne complète de mipmaps : 64² + 32² + … + 1 pixels, 4 octets chacun.
        let pixels: usize = (0..mip_levels(side))
            .map(|l| (side >> l) * (side >> l))
            .sum();
        assert_eq!(tex.len(), pixels * 4);
        // Le dernier mip (1 pixel) est la moyenne : ni noir ni vide.
        assert!(tex[tex.len() - 4] > 100 && tex[tex.len() - 1] == 255);
        let px = |c: usize, r: usize| &tex[(r * side + c) * 4..(r * side + c) * 4 + 4];
        assert_eq!(px(10, 10), &[255, 255, 255, 255], "ouest : repli");
        let (c, r) = (side * 3 / 4, side / 4); // x = 50, y = 150 → hors couverture au nord
        assert_eq!(px(c, r), &[255, 255, 255, 255]);
        let (c, r) = (side * 3 / 4, side * 3 / 4); // x = 50, y = 50 : milieu de la tuile (0,0)
        assert!(px(c, r)[3] == 255);
        // Tuile voisine (1,0) verte, à l'est.
        let est = o.sample(150.0, 50.0).unwrap();
        assert!(est[1] > 250.0, "{est:?}");
    }

    #[test]
    fn le_cache_decode_a_la_demande_et_evince_les_moins_recentes() {
        // Trois photos JPEG de 64 × 64 (12 288 octets décodés chacune) ; le cache n'en garde que deux.
        let d = std::env::temp_dir().join(format!("fg-ortho-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("origine.txt"), "maille=10\ncellules=10\n").unwrap();
        for (k, rgb) in [(0, [200u8, 30, 30]), (1, [30, 200, 30]), (2, [30, 30, 200])] {
            let img = image::RgbImage::from_pixel(64, 64, image::Rgb(rgb));
            img.save(d.join(format!("{k}_0.jpg"))).unwrap();
        }
        let mut o = Ortho::load(&d).unwrap();
        o.cap = 2 * 64 * 64 * 3 + 100;
        assert_eq!(o.len(), 3);
        // Rien n'est décodé à l'ouverture.
        assert_eq!(o.cache_stats(), (0, 0));
        let c0 = o.sample(50.0, 50.0).unwrap();
        assert!(c0[0] > 150.0 && c0[1] < 80.0, "{c0:?}");
        assert_eq!(o.cache_stats().1, 1);
        // Une deuxième lecture dans la même tuile ne redécode pas.
        o.sample(60.0, 40.0).unwrap();
        assert_eq!(o.cache_stats().1, 1);
        o.sample(150.0, 50.0).unwrap();
        o.sample(250.0, 50.0).unwrap();
        // Trois tuiles lues, deux gardées : la plus ancienne (0) a été évincée, elle se redécode à la demande.
        let (bytes, decoded) = o.cache_stats();
        assert_eq!(decoded, 3);
        assert!(bytes <= 2 * 64 * 64 * 3 + 100, "{bytes}");
        o.sample(50.0, 50.0).unwrap();
        assert_eq!(o.cache_stats().1, 4, "la tuile évincée est rechargée");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn la_reduction_moyenne_les_blocs_et_les_carres_lointains_lisent_des_photos_reduites() {
        // Damier 4 × 4 : noir/blanc ; réduit d'un facteur 2, chaque pixel est le gris moyen.
        let mut rgb = Vec::new();
        for j in 0..4 {
            for i in 0..4 {
                let v = if (i + j) % 2 == 0 { 0u8 } else { 200 };
                rgb.extend_from_slice(&[v, v, v]);
            }
        }
        let t = Tile { rgb, n: 4 };
        let r = reduce(&t, 1);
        assert_eq!(r.n, 2);
        assert!(r.rgb.iter().all(|&v| v == 100), "{:?}", r.rgb);
        let r2 = reduce(&t, 2);
        assert_eq!((r2.n, r2.rgb[0]), (1, 100));
        // Niveau choisi : un texel de 2 pixels de photo de large demande le niveau 1, de 4 pixels le niveau 2 ; jamais sous
        // 16 × 16 pixels (ici 64 / 16 = 4 = 2^2).
        let mut tiles = HashMap::new();
        tiles.insert(
            (0, 0),
            Tile {
                rgb: vec![0; 64 * 64 * 3],
                n: 64,
            },
        );
        let o = Ortho::from_memory(tiles, 640.0); // photo de 64 px sur 640 m : 10 m par pixel
        assert_eq!(o.lod_for((0, 0), 10.0), 0);
        assert_eq!(o.lod_for((0, 0), 20.0), 1);
        assert_eq!(o.lod_for((0, 0), 40.0), 2);
        assert_eq!(
            o.lod_for((0, 0), 80.0),
            2,
            "plafonné par la taille minimale"
        );
        assert_eq!(
            o.lod_for((0, 0), 1.0e6),
            2,
            "jamais sous 16 × 16 pixels : 64 / 16 = 4 = 2^2"
        );
    }

    #[test]
    fn un_dossier_vide_donne_une_erreur_claire() {
        let d = std::env::temp_dir().join(format!("fg-ortho-vide-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        assert!(Ortho::load(&d).err().unwrap().contains("origine.txt"));
        std::fs::write(d.join("origine.txt"), "maille=25\ncellules=256\n").unwrap();
        assert!(Ortho::load(&d).err().unwrap().contains("aucune photo"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
