//! Relief réel : tuiles d'altitude téléchargées sur la Géoplateforme de l'IGN (RGE ALTI®, Licence Ouverte), lues au
//! format BIL 32 bits et rangées dans une [`Mosaic`] en **repère local** (x est, y nord, origine = point de référence,
//! par exemple l'aérodrome).
//!
//! Disposition du dossier de données (produit par `tools/telecharger-mnt.ps1`) :
//! - `origine.txt` : lignes `cle=valeur` : `origine_x`, `origine_y` (Lambert-93 du repère local, m), `maille` (m),
//!   `cellules` (cellules par tuile) ;
//! - `<ix>_<iy>.bil` : tuile (ix, iy), de `cellules + 1` nœuds de côté, f32 petit-boutiste, première ligne au nord.
//!   Le nœud (i, j) de la tuile est à `(ix × étendue + i × maille, iy × étendue + j × maille)` dans le repère local.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};

use fg_base::Ground;

use crate::tile::{HeightTile, Mosaic};

/// Sol plat de repli, hors de la zone couverte.
pub struct FlatGround(pub f64);

impl Ground for FlatGround {
    fn height(&self, _x: f64, _y: f64) -> f64 {
        self.0
    }
}

/// « Pas de donnée » : renvoie `NaN` partout. Sert de repli à une couche partielle (canopée) pour que l'appelant sache
/// qu'il n'y a pas de mesure à cet endroit, au lieu de lire un zéro qui serait pris pour une mesure.
pub struct NoDataGround;

impl Ground for NoDataGround {
    fn height(&self, _x: f64, _y: f64) -> f64 {
        f64::NAN
    }
}

/// Ce que contient le dossier chargé.
#[derive(Clone, Debug, PartialEq)]
pub struct RealInfo {
    pub tiles: usize,
    pub cell: f64,
    pub tile_cells: usize,
    /// Origine du repère local en Lambert-93 (m).
    pub origin_l93: (f64, f64),
    /// Étendue couverte (x min, y min, x max, y max) dans le repère local (m).
    pub bounds: (f64, f64, f64, f64),
    /// Altitudes extrêmes des nœuds (m).
    pub min_h: f64,
    pub max_h: f64,
}

/// Valeur « sans donnée » du service d'altitude (mer, hors couverture) : tout ce qui est en dessous est ignoré.
const NODATA_BELOW: f64 = -1_000.0;

pub(crate) fn parse_kv(text: &str, key: &str) -> Result<f64, String> {
    text.lines()
        .filter_map(|l| l.split_once('='))
        .find(|(k, _)| k.trim() == key)
        .ok_or_else(|| format!("origine.txt : clé `{key}` absente"))?
        .1
        .trim()
        .parse()
        .map_err(|_| format!("origine.txt : `{key}` n'est pas un nombre"))
}

/// Décode une tuile BIL de `n × n` nœuds (première ligne au nord) en hauteurs rangées du sud au nord.
pub fn decode_bil(bytes: &[u8], n: usize) -> Result<Vec<f64>, String> {
    if bytes.len() != n * n * 4 {
        return Err(format!(
            "tuile de {} octets au lieu de {} ({n}×{n} f32)",
            bytes.len(),
            n * n * 4
        ));
    }
    let raw: Vec<f64> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| f32::from_le_bytes(*c) as f64)
        .collect();
    let valid_min = raw
        .iter()
        .copied()
        .filter(|v| v.is_finite() && *v > NODATA_BELOW)
        .fold(f64::MAX, f64::min);
    if valid_min == f64::MAX {
        return Err("tuile sans aucune donnée".into());
    }
    let mut h = vec![0.0; n * n];
    for j in 0..n {
        for i in 0..n {
            let v = raw[(n - 1 - j) * n + i];
            h[j * n + i] = if v.is_finite() && v > NODATA_BELOW {
                v
            } else {
                valid_min
            };
        }
    }
    Ok(h)
}

/// Contenu de `origine.txt`.
struct Meta {
    origin_l93: (f64, f64),
    cell: f64,
    tile_cells: usize,
}

fn read_meta(dir: &Path) -> Result<Meta, String> {
    let path = dir.join("origine.txt");
    let meta = std::fs::read_to_string(&path).map_err(|e| format!("{} : {e}", path.display()))?;
    let origin_l93 = (parse_kv(&meta, "origine_x")?, parse_kv(&meta, "origine_y")?);
    let cell = parse_kv(&meta, "maille")?;
    let cells = parse_kv(&meta, "cellules")?;
    if !(cell.is_finite() && cell > 0.0 && (1.0..=1.0e6).contains(&cells)) {
        return Err("origine.txt : maille ou nombre de cellules invalide".into());
    }
    Ok(Meta {
        origin_l93,
        cell,
        tile_cells: cells as usize,
    })
}

/// Indices (ix, iy) d'un fichier `<ix>_<iy>.<ext>`, ou `None` si le nom ou l'extension ne conviennent pas.
fn tile_index(path: &Path, ext: &str) -> Option<(i64, i64)> {
    if path.extension().and_then(|e| e.to_str()) != Some(ext) {
        return None;
    }
    let (sx, sy) = path.file_stem()?.to_str()?.split_once('_')?;
    Some((sx.parse().ok()?, sy.parse().ok()?))
}

/// Décode une tuile `.fgt` (FGT1) et vérifie qu'elle correspond à la grille de `origine.txt` : mêmes dimensions,
/// même maille, même origine que la tuile BIL (ix, iy) correspondante. Ne panique jamais sur un fichier abîmé.
fn decode_fgt(bytes: &[u8], n: usize, cell: f64, origin: (f64, f64)) -> Result<HeightTile, String> {
    let t = HeightTile::from_bytes(bytes).map_err(|e| e.to_string())?;
    if t.nx != n || t.ny != n {
        return Err(format!(
            "tuile de {}×{} nœuds au lieu de {n}×{n}",
            t.nx, t.ny
        ));
    }
    let tol = 1e-6 * cell.max(1.0);
    let same_grid = (t.cell - cell).abs() <= tol
        && (t.origin.0 - origin.0).abs() <= tol
        && (t.origin.1 - origin.1).abs() <= tol;
    if !same_grid {
        return Err(format!(
            "grille incohérente avec origine.txt (maille {}, origine {:?} au lieu de {cell}, {origin:?})",
            t.cell, t.origin
        ));
    }
    if !(t.offset.is_finite() && t.scale.is_finite() && t.scale > 0.0) {
        return Err("quantification invalide".into());
    }
    Ok(t)
}

/// Charge toutes les tuiles du dossier, au format BIL (`<ix>_<iy>.bil`) ou FGT1 (`<ix>_<iy>.fgt`, produit par
/// `fgpack`). Si une tuile existe dans les deux formats, le BIL est préféré. Hors couverture, le sol est plat à
/// l'altitude de repli `fallback_h`.
pub fn load_mosaic(dir: &Path, fallback_h: f64) -> Result<(Mosaic, RealInfo), String> {
    load_mosaic_over(dir, Arc::new(FlatGround(fallback_h)))
}

/// Comme [`load_mosaic`], mais hors couverture c'est `fallback` qui répond (par exemple une mosaïque plus grossière).
pub fn load_mosaic_over(
    dir: &Path,
    fallback: Arc<dyn Ground>,
) -> Result<(Mosaic, RealInfo), String> {
    let Meta {
        origin_l93,
        cell,
        tile_cells,
    } = read_meta(dir)?;
    let n = tile_cells + 1;
    let span = tile_cells as f64 * cell;
    let mut mosaic = Mosaic::new(tile_cells, cell, fallback);
    let (mut count, mut min_h, mut max_h) = (0usize, f64::MAX, f64::MIN);
    let (mut lo, mut hi) = ((i64::MAX, i64::MAX), (i64::MIN, i64::MIN));
    // (chemin, est un BIL) par tuile ; trié, donc chargement déterministe ; le BIL l'emporte sur le FGT1.
    let mut files: BTreeMap<(i64, i64), (std::path::PathBuf, bool)> = BTreeMap::new();
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{} : {e}", dir.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if let Some(k) = tile_index(&path, "bil") {
            files.insert(k, (path, true));
        } else if let Some(k) = tile_index(&path, "fgt") {
            files.entry(k).or_insert((path, false));
        }
    }
    for ((ix, iy), (path, is_bil)) in files {
        let bytes = std::fs::read(&path).map_err(|e| format!("{} : {e}", path.display()))?;
        let origin = (ix as f64 * span, iy as f64 * span);
        let tile = if is_bil {
            let h = decode_bil(&bytes, n).map_err(|e| format!("{} : {e}", path.display()))?;
            for v in &h {
                min_h = min_h.min(*v);
                max_h = max_h.max(*v);
            }
            HeightTile::from_heights(&h, origin, cell, n, n, 0.1)
        } else {
            let t = decode_fgt(&bytes, n, cell, origin)
                .map_err(|e| format!("{} : {e}", path.display()))?;
            for j in 0..n {
                for i in 0..n {
                    let v = t.node(i, j);
                    min_h = min_h.min(v);
                    max_h = max_h.max(v);
                }
            }
            t
        };
        mosaic.insert(ix, iy, tile);
        lo = (lo.0.min(ix), lo.1.min(iy));
        hi = (hi.0.max(ix), hi.1.max(iy));
        count += 1;
    }
    if count == 0 {
        return Err(format!("aucune tuile .bil ou .fgt dans {}", dir.display()));
    }
    let info = RealInfo {
        tiles: count,
        cell,
        tile_cells,
        origin_l93,
        bounds: (
            lo.0 as f64 * span,
            lo.1 as f64 * span,
            (hi.0 + 1) as f64 * span,
            (hi.1 + 1) as f64 * span,
        ),
        min_h,
        max_h,
    };
    Ok((mosaic, info))
}

/// Entrée du cache de [`LazyMosaic`] : la tuile (ou `None` si le fichier est illisible, pour ne pas le relire sans fin) et
/// l'époque du dernier accès, qui sert à évincer les plus anciennes.
struct CacheEntry {
    tile: Option<Arc<HeightTile>>,
    last: AtomicU64,
}

/// Mosaïque **à la demande** : l'index des fichiers est lu au démarrage, mais chaque tuile n'est lue et décodée qu'au premier
/// accès, puis gardée dans un cache borné (les plus anciennes sont évincées). Mêmes valeurs que [`Mosaic`] pour une même tuile ;
/// hors des fichiers présents, c'est `fallback` qui répond. Permet un relief fin sur une grande zone sans tout charger : une
/// tuile de 257 × 257 nœuds pèse 132 Ko en mémoire, quelle que soit la taille du dossier.
pub struct LazyMosaic {
    tile_cells: usize,
    cell: f64,
    files: HashMap<(i64, i64), (PathBuf, bool)>,
    fallback: Arc<dyn Ground>,
    cache: RwLock<HashMap<(i64, i64), CacheEntry>>,
    /// Compte les lectures de fichier (donc les échecs de cache) ; sert d'horloge pour l'éviction.
    epoch: AtomicU64,
    capacity: usize,
}

impl LazyMosaic {
    /// Tuiles actuellement en mémoire.
    pub fn cached_tiles(&self) -> usize {
        self.cache.read().map_or(0, |c| c.len())
    }

    /// Nombre de lectures de fichier faites depuis la création.
    pub fn loads(&self) -> u64 {
        self.epoch.load(Ordering::Relaxed)
    }

    fn span(&self) -> f64 {
        self.tile_cells as f64 * self.cell
    }

    fn read_tile(&self, key: (i64, i64)) -> Option<Arc<HeightTile>> {
        let (path, is_bil) = self.files.get(&key)?;
        let n = self.tile_cells + 1;
        let origin = (key.0 as f64 * self.span(), key.1 as f64 * self.span());
        let result = std::fs::read(path)
            .map_err(|e| e.to_string())
            .and_then(|bytes| {
                if *is_bil {
                    decode_bil(&bytes, n)
                        .map(|h| HeightTile::from_heights(&h, origin, self.cell, n, n, 0.1))
                } else {
                    decode_fgt(&bytes, n, self.cell, origin)
                }
            });
        match result {
            Ok(t) => Some(Arc::new(t)),
            Err(e) => {
                eprintln!(
                    "tuile de relief illisible, repli : {} : {e}",
                    path.display()
                );
                None
            }
        }
    }

    /// Insère la tuile lue ; si le cache dépasse sa capacité, évince les plus anciennes jusqu'aux trois quarts.
    fn insert(&self, key: (i64, i64), tile: Option<Arc<HeightTile>>) {
        let Ok(mut cache) = self.cache.write() else {
            return;
        };
        let now = self.epoch.load(Ordering::Relaxed);
        cache.insert(
            key,
            CacheEntry {
                tile,
                last: AtomicU64::new(now),
            },
        );
        if cache.len() > self.capacity {
            let keep = (self.capacity * 3 / 4).max(1);
            let mut ages: Vec<(u64, (i64, i64))> = cache
                .iter()
                .map(|(k, e)| (e.last.load(Ordering::Relaxed), *k))
                .collect();
            ages.sort_unstable();
            for (_, k) in ages.into_iter().take(cache.len() - keep) {
                cache.remove(&k);
            }
        }
    }
}

impl Ground for LazyMosaic {
    fn height(&self, x: f64, y: f64) -> f64 {
        let key = (
            (x / self.span()).floor() as i64,
            (y / self.span()).floor() as i64,
        );
        if !self.files.contains_key(&key) {
            return self.fallback.height(x, y);
        }
        // Chemin chaud : lecture sous verrou partagé, échantillonnage dans le verrou (court, sans allocation).
        if let Ok(cache) = self.cache.read()
            && let Some(e) = cache.get(&key)
        {
            e.last
                .store(self.epoch.load(Ordering::Relaxed), Ordering::Relaxed);
            return match &e.tile {
                Some(t) => t.sample(x, y),
                None => self.fallback.height(x, y),
            };
        }
        // Échec de cache : lecture hors de tout verrou (deux fils peuvent lire la même tuile, sans conséquence).
        let tile = self.read_tile(key);
        self.epoch.fetch_add(1, Ordering::Relaxed);
        let h = match &tile {
            Some(t) => t.sample(x, y),
            None => self.fallback.height(x, y),
        };
        self.insert(key, tile);
        h
    }
}

/// Comme [`load_mosaic_over`], mais **à la demande** : seul l'index des fichiers est lu ici, les tuiles le sont au premier accès
/// (cache de `capacity` tuiles au plus). `min_h` et `max_h` de [`RealInfo`] valent NaN (non calculés).
pub fn load_mosaic_lazy(
    dir: &Path,
    fallback: Arc<dyn Ground>,
    capacity: usize,
) -> Result<(LazyMosaic, RealInfo), String> {
    let Meta {
        origin_l93,
        cell,
        tile_cells,
    } = read_meta(dir)?;
    let span = tile_cells as f64 * cell;
    let mut files: HashMap<(i64, i64), (PathBuf, bool)> = HashMap::new();
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{} : {e}", dir.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if let Some(k) = tile_index(&path, "bil") {
            files.insert(k, (path, true));
        } else if let Some(k) = tile_index(&path, "fgt") {
            files.entry(k).or_insert((path, false));
        }
    }
    if files.is_empty() {
        return Err(format!("aucune tuile .bil ou .fgt dans {}", dir.display()));
    }
    let (mut lo, mut hi) = ((i64::MAX, i64::MAX), (i64::MIN, i64::MIN));
    for &(ix, iy) in files.keys() {
        lo = (lo.0.min(ix), lo.1.min(iy));
        hi = (hi.0.max(ix), hi.1.max(iy));
    }
    let info = RealInfo {
        tiles: files.len(),
        cell,
        tile_cells,
        origin_l93,
        bounds: (
            lo.0 as f64 * span,
            lo.1 as f64 * span,
            (hi.0 + 1) as f64 * span,
            (hi.1 + 1) as f64 * span,
        ),
        min_h: f64::NAN,
        max_h: f64::NAN,
    };
    Ok((
        LazyMosaic {
            tile_cells,
            cell,
            files,
            fallback,
            cache: RwLock::new(HashMap::new()),
            epoch: AtomicU64::new(0),
            capacity: capacity.max(1),
        },
        info,
    ))
}

/// Mode de compression de [`pack_dir`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PackMode {
    /// Codec 3 (perte bornée) : erreur maximale demandée (m) contre les hauteurs du BIL.
    Lossy(f64),
    /// Codec 2 : sans perte sur les hauteurs quantifiées au pas de 0,1 m (erreur au plus 0,05 m).
    Lossless,
}

/// Résultat de la conversion d'une tuile.
#[derive(Clone, Debug, PartialEq)]
pub struct PackedTile {
    pub name: String,
    pub bil_bytes: usize,
    pub fgt_bytes: usize,
    /// Plus grand écart **mesuré** (m) entre les nœuds du `.fgt` relu et les hauteurs du BIL.
    pub max_err: f64,
}

/// Convertit toutes les tuiles BIL de `src` en `.fgt` dans `dst` (créé au besoin) et y copie `origine.txt`, de sorte
/// que `dst` est lisible par [`load_mosaic`]. Chaque `.fgt` est relu et comparé au BIL pour mesurer l'erreur réelle.
pub fn pack_dir(src: &Path, dst: &Path, mode: PackMode) -> Result<Vec<PackedTile>, String> {
    if let PackMode::Lossy(eps) = mode
        && !(eps.is_finite() && eps > 0.0)
    {
        return Err(format!("erreur maximale invalide : {eps}"));
    }
    let Meta {
        cell, tile_cells, ..
    } = read_meta(src)?;
    let n = tile_cells + 1;
    let span = tile_cells as f64 * cell;
    let mut files: BTreeMap<(i64, i64), std::path::PathBuf> = BTreeMap::new();
    let entries = std::fs::read_dir(src).map_err(|e| format!("{} : {e}", src.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if let Some(k) = tile_index(&path, "bil") {
            files.insert(k, path);
        }
    }
    if files.is_empty() {
        return Err(format!("aucune tuile .bil dans {}", src.display()));
    }
    std::fs::create_dir_all(dst).map_err(|e| format!("{} : {e}", dst.display()))?;
    std::fs::copy(src.join("origine.txt"), dst.join("origine.txt"))
        .map_err(|e| format!("origine.txt : {e}"))?;
    let mut out = Vec::with_capacity(files.len());
    for ((ix, iy), path) in files {
        let bytes = std::fs::read(&path).map_err(|e| format!("{} : {e}", path.display()))?;
        let h = decode_bil(&bytes, n).map_err(|e| format!("{} : {e}", path.display()))?;
        let origin = (ix as f64 * span, iy as f64 * span);
        let tile = HeightTile::from_heights(&h, origin, cell, n, n, 0.1);
        let fgt = match mode {
            PackMode::Lossy(eps) => tile.to_bytes_lossy_from(&h, eps),
            PackMode::Lossless => tile.to_bytes_packed(),
        };
        let back = HeightTile::from_bytes(&fgt)
            .map_err(|e| format!("{} : relecture du .fgt : {e}", path.display()))?;
        let max_err = (0..n * n)
            .map(|k| (back.node(k % n, k / n) - h[k]).abs())
            .fold(0.0, f64::max);
        let name = format!("{ix}_{iy}");
        let target = dst.join(format!("{name}.fgt"));
        std::fs::write(&target, &fgt).map_err(|e| format!("{} : {e}", target.display()))?;
        out.push(PackedTile {
            name,
            bil_bytes: bytes.len(),
            fgt_bytes: fgt.len(),
            max_err,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Écrit une tuile BIL synthétique : h(i, j) = 100 + 2 i + 3 j (i vers l'est, j vers le nord), première ligne au nord.
    fn write_tile(dir: &Path, ix: i64, iy: i64, n: usize) {
        let mut b = Vec::with_capacity(n * n * 4);
        for row in 0..n {
            let j = n - 1 - row;
            for i in 0..n {
                let v = 100.0 + 2.0 * i as f32 + 3.0 * j as f32 + 1000.0 * (ix + iy) as f32;
                b.extend_from_slice(&v.to_le_bytes());
            }
        }
        std::fs::write(dir.join(format!("{ix}_{iy}.bil")), b).unwrap();
    }

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("fg-zone-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn les_tuiles_bil_sont_lues_avec_le_nord_en_haut_et_les_bords_partages() {
        let d = temp_dir("bil");
        std::fs::write(
            d.join("origine.txt"),
            "origine_x=849015\norigine_y=6507878\nmaille=10\ncellules=4\n",
        )
        .unwrap();
        write_tile(&d, 0, 0, 5);
        write_tile(&d, -1, 0, 5);
        let (m, info) = load_mosaic(&d, 0.0).unwrap();
        assert_eq!(info.tiles, 2);
        assert_eq!(info.origin_l93, (849_015.0, 6_507_878.0));
        assert_eq!(info.bounds, (-40.0, 0.0, 40.0, 40.0));
        // Tuile (0,0) : nœud (i=1, j=2) à (10, 20) : 100 + 2 + 6 = 108.
        assert!(
            (m.height(10.0, 20.0) - 108.0).abs() < 0.06,
            "{}",
            m.height(10.0, 20.0)
        );
        // Pente vers le nord : +3 m par maille de 10 m.
        assert!((m.height(10.0, 30.0) - m.height(10.0, 20.0) - 3.0).abs() < 0.1);
        // Tuile (−1, 0) : le nœud (i=4, j=0) est à (−40+40, 0) = (0, 0) du repère local, valeur 100 + 8 − 1000.
        assert!((m.height(-1.0, 0.0) - (100.0 + 2.0 * 3.9 - 1000.0)).abs() < 0.5);
        // Hors couverture : repli plat.
        assert_eq!(m.height(5_000.0, 5_000.0), 0.0);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn une_tuile_de_mauvaise_taille_ou_vide_est_refusee() {
        assert!(decode_bil(&[0u8; 12], 5).is_err());
        let nodata: Vec<u8> = (0..25).flat_map(|_| (-99_999.0f32).to_le_bytes()).collect();
        assert!(decode_bil(&nodata, 5).is_err());
        // Un trou isolé est comblé par la plus basse valeur valide.
        let mut v: Vec<u8> = (0..25).flat_map(|_| 200.0f32.to_le_bytes()).collect();
        v[0..4].copy_from_slice(&(-99_999.0f32).to_le_bytes());
        let h = decode_bil(&v, 5).unwrap();
        assert!(h.iter().all(|x| (*x - 200.0).abs() < 1e-9));
    }

    const CELLS: usize = 32;
    const MAILLE: f64 = 25.0;

    /// Relief synthétique continu en coordonnées globales de nœud (donc cohérent sur les bords partagés).
    fn relief(gi: i64, gj: i64, decalage: f32) -> f32 {
        let (x, y) = (gi as f64, gj as f64);
        (300.0 + 40.0 * (0.3 * x).sin() + 30.0 * (0.21 * y).cos() + 5.0 * (0.9 * (x + y)).sin())
            as f32
            + decalage
    }

    /// Dossier BIL de 4 tuiles (2 × 2) de 33 × 33 nœuds, maille de 25 m.
    fn write_bil_dir(dir: &Path, decalage: f32) {
        std::fs::write(
            dir.join("origine.txt"),
            format!("origine_x=849015\norigine_y=6507878\nmaille={MAILLE}\ncellules={CELLS}\n"),
        )
        .unwrap();
        let n = CELLS + 1;
        for (ix, iy) in [(0i64, 0i64), (1, 0), (0, -1), (1, -1)] {
            let mut b = Vec::with_capacity(n * n * 4);
            for row in 0..n {
                let j = (n - 1 - row) as i64;
                for i in 0..n as i64 {
                    let v = relief(ix * CELLS as i64 + i, iy * CELLS as i64 + j, decalage);
                    b.extend_from_slice(&v.to_le_bytes());
                }
            }
            std::fs::write(dir.join(format!("{ix}_{iy}.bil")), b).unwrap();
        }
    }

    /// Plus grand écart entre la mosaïque et le relief synthétique, aux nœuds de toutes les tuiles (hors bord est et nord,
    /// qui appartient à la tuile voisine, absente ici).
    fn ecart_max(m: &Mosaic, decalage: f32) -> f64 {
        let mut pire = 0.0f64;
        for (ix, iy) in [(0i64, 0i64), (1, 0), (0, -1), (1, -1)] {
            for j in 0..CELLS as i64 {
                for i in 0..CELLS as i64 {
                    let (gi, gj) = (ix * CELLS as i64 + i, iy * CELLS as i64 + j);
                    let vrai = f64::from(relief(gi, gj, decalage));
                    pire =
                        pire.max((m.height(gi as f64 * MAILLE, gj as f64 * MAILLE) - vrai).abs());
                }
            }
        }
        pire
    }

    #[test]
    fn la_mosaique_a_la_demande_donne_les_memes_hauteurs_et_borne_son_cache() {
        let src = temp_dir("lazy-src");
        write_bil_dir(&src, 0.0);
        let (eager, _) = load_mosaic_over(&src, Arc::new(FlatGround(777.0))).unwrap();
        let (lazy, info) = load_mosaic_lazy(&src, Arc::new(FlatGround(777.0)), 2).unwrap();
        assert_eq!(info.tiles, 4);
        assert!(info.min_h.is_nan());
        assert_eq!(
            lazy.cached_tiles(),
            0,
            "rien n'est lu avant le premier accès"
        );
        // Les quatre tuiles, dans un ordre qui oblige à évincer (capacité 2) ; mêmes valeurs que la version complète.
        let span = CELLS as f64 * MAILLE;
        for round in 0..3 {
            for (ix, iy) in [(0i64, 0i64), (1, 0), (0, -1), (1, -1)] {
                let (x, y) = ((ix as f64 + 0.37) * span, (iy as f64 + 0.61) * span);
                assert_eq!(
                    lazy.height(x, y),
                    eager.height(x, y),
                    "tour {round} tuile {ix},{iy}"
                );
                assert!(
                    lazy.cached_tiles() <= 2,
                    "cache non borné : {}",
                    lazy.cached_tiles()
                );
            }
        }
        // Un accès répété à la même tuile ne relit pas le fichier.
        let l0 = lazy.loads();
        for _ in 0..50 {
            lazy.height(0.4 * span, -0.4 * span);
        }
        assert!(
            lazy.loads() <= l0 + 1,
            "{} lectures pour 50 accès",
            lazy.loads() - l0
        );
        // Hors des fichiers : le repli.
        assert_eq!(lazy.height(1.0e6, 1.0e6), 777.0);
    }

    #[test]
    fn la_mosaique_a_la_demande_tient_sous_plusieurs_fils_sans_blocage_ni_valeur_fausse() {
        let src = temp_dir("lazy-fils");
        write_bil_dir(&src, 0.0);
        let (eager, _) = load_mosaic_over(&src, Arc::new(FlatGround(0.0))).unwrap();
        let (lazy, _) = load_mosaic_lazy(&src, Arc::new(FlatGround(0.0)), 2).unwrap();
        let (lazy, eager) = (Arc::new(lazy), Arc::new(eager));
        let span = CELLS as f64 * MAILLE;
        let fils: Vec<_> = (0..8)
            .map(|t| {
                let (lazy, eager) = (lazy.clone(), eager.clone());
                std::thread::spawn(move || {
                    for k in 0..400 {
                        let (ix, iy) = [(0i64, 0i64), (1, 0), (0, -1), (1, -1)][(k + t) % 4];
                        let (x, y) = ((ix as f64 + 0.21) * span, (iy as f64 + 0.73) * span);
                        assert_eq!(lazy.height(x, y), eager.height(x, y));
                    }
                })
            })
            .collect();
        for f in fils {
            f.join().expect("un fil a échoué");
        }
        assert!(lazy.cached_tiles() <= 2);
    }

    #[test]
    fn une_tuile_illisible_donne_le_repli_sans_panique_et_sans_relecture() {
        let src = temp_dir("lazy-corrompu");
        write_bil_dir(&src, 0.0);
        std::fs::write(src.join("0_0.bil"), b"trop court").unwrap();
        let (lazy, _) = load_mosaic_lazy(&src, Arc::new(FlatGround(555.0)), 8).unwrap();
        let span = CELLS as f64 * MAILLE;
        let (x, y) = (0.5 * span, 0.5 * span);
        assert_eq!(lazy.height(x, y), 555.0);
        let l = lazy.loads();
        for _ in 0..20 {
            assert_eq!(lazy.height(x, y), 555.0);
        }
        assert_eq!(
            lazy.loads(),
            l,
            "la tuile illisible est relue à chaque accès"
        );
        // Les autres tuiles restent lisibles.
        assert!((lazy.height(1.5 * span, 0.5 * span) - 555.0).abs() > 1.0);
    }

    #[test]
    fn load_mosaic_over_repond_avec_le_repli_hors_couverture() {
        let src = temp_dir("over-src");
        write_bil_dir(&src, 0.0);
        let (m, info) = load_mosaic_over(&src, Arc::new(FlatGround(777.0))).unwrap();
        // Dans une tuile : le relief ; loin au-delà de la couverture : le repli, pas le plat par défaut.
        let (x, y) = (3.0 * MAILLE, 2.0 * MAILLE);
        // (les hauteurs des tuiles sont quantifiées au pas de 0,1 m)
        assert!((m.height(x, y) - f64::from(relief(3, 2, 0.0))).abs() < 0.1);
        assert_eq!(m.height(1.0e6, 1.0e6), 777.0);
        assert_eq!(info.tiles, 4);
        // `load_mosaic` garde son comportement : repli plat à l'altitude donnée.
        let (m2, _) = load_mosaic(&src, 5.0).unwrap();
        assert_eq!(m2.height(1.0e6, 1.0e6), 5.0);
    }

    #[test]
    fn aller_retour_bil_fgt_load_mosaic_avec_perte_bornee() {
        let (src, dst) = (temp_dir("pack-src"), temp_dir("pack-dst"));
        write_bil_dir(&src, 0.0);
        let (m_bil, info_bil) = load_mosaic(&src, 0.0).unwrap();
        for eps in [0.5, 1.0, 2.0] {
            let rapport = pack_dir(&src, &dst, PackMode::Lossy(eps)).unwrap();
            assert_eq!(rapport.len(), 4);
            for t in &rapport {
                assert!(
                    t.max_err <= eps + 1e-9,
                    "{} : {} > {eps}",
                    t.name,
                    t.max_err
                );
                assert!(t.fgt_bytes < t.bil_bytes, "{} ne compresse pas", t.name);
            }
            // Dossier ne contenant que des .fgt (+ origine.txt copié).
            assert!(dst.join("0_0.fgt").exists() && !dst.join("0_0.bil").exists());
            let (m_fgt, info_fgt) = load_mosaic(&dst, 0.0).unwrap();
            assert_eq!(info_fgt.tiles, info_bil.tiles);
            assert_eq!(info_fgt.cell, info_bil.cell);
            assert_eq!(info_fgt.tile_cells, info_bil.tile_cells);
            assert_eq!(info_fgt.origin_l93, info_bil.origin_l93);
            assert_eq!(info_fgt.bounds, info_bil.bounds);
            assert!((info_fgt.min_h - info_bil.min_h).abs() <= eps + 1e-9);
            assert!((info_fgt.max_h - info_bil.max_h).abs() <= eps + 1e-9);
            // Hauteurs rechargées à au plus eps de celles du BIL d'origine (f32).
            let e = ecart_max(&m_fgt, 0.0);
            assert!(e <= eps + 1e-6, "écart {e} > {eps}");
            // Même couverture et même repli hors zone que via le BIL.
            assert_eq!(m_fgt.len(), m_bil.len());
            assert_eq!(m_fgt.height(50_000.0, 50_000.0), 0.0);
        }
        let _ = std::fs::remove_dir_all(&src);
        let _ = std::fs::remove_dir_all(&dst);
    }

    #[test]
    fn aller_retour_sans_perte_a_la_quantification_pres() {
        let (src, dst) = (temp_dir("lossless-src"), temp_dir("lossless-dst"));
        write_bil_dir(&src, 0.0);
        let rapport = pack_dir(&src, &dst, PackMode::Lossless).unwrap();
        assert!(rapport.iter().all(|t| t.max_err <= 0.05 + 1e-6));
        let (m, _) = load_mosaic(&dst, 0.0).unwrap();
        assert!(ecart_max(&m, 0.0) <= 0.05 + 1e-6);
        let _ = std::fs::remove_dir_all(&src);
        let _ = std::fs::remove_dir_all(&dst);
    }

    #[test]
    fn le_bil_est_prefere_au_fgt_pour_une_meme_tuile() {
        let (src, dst) = (temp_dir("pref-src"), temp_dir("pref-dst"));
        // Les .fgt décrivent un relief décalé de +500 m ; le BIL d'une seule tuile (0, 0) est à l'altitude d'origine.
        write_bil_dir(&src, 500.0);
        pack_dir(&src, &dst, PackMode::Lossy(1.0)).unwrap();
        let autre = temp_dir("pref-bil");
        write_bil_dir(&autre, 0.0);
        std::fs::copy(autre.join("0_0.bil"), dst.join("0_0.bil")).unwrap();
        let (m, info) = load_mosaic(&dst, 0.0).unwrap();
        assert_eq!(info.tiles, 4);
        let (x, y) = (5.0 * MAILLE, 7.0 * MAILLE);
        let attendu = f64::from(relief(5, 7, 0.0));
        assert!(
            (m.height(x, y) - attendu).abs() < 0.06,
            "tuile (0,0) : BIL attendu"
        );
        // Les trois autres tuiles viennent du .fgt (+500 m).
        let (x, y) = ((CELLS as f64 + 5.0) * MAILLE, 7.0 * MAILLE);
        let attendu = f64::from(relief(CELLS as i64 + 5, 7, 500.0));
        assert!(
            (m.height(x, y) - attendu).abs() <= 1.0 + 1e-6,
            "tuile (1,0) : FGT1 attendu"
        );
        for d in [&src, &dst, &autre] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    #[test]
    fn des_fgt_tronques_ou_corrompus_sont_refuses_sans_panique() {
        let (src, dst) = (temp_dir("abime-src"), temp_dir("abime-dst"));
        write_bil_dir(&src, 0.0);
        pack_dir(&src, &dst, PackMode::Lossy(1.0)).unwrap();
        let cible = dst.join("1_0.fgt");
        let sain = std::fs::read(&cible).unwrap();
        assert!(load_mosaic(&dst, 0.0).is_ok());
        let essaie = |octets: &[u8]| {
            std::fs::write(&cible, octets).unwrap();
            load_mosaic(&dst, 0.0)
        };
        // Toute troncature, du fichier vide à un octet manquant, est refusée avec le nom du fichier.
        let mut coupes: Vec<usize> = (0..=80).collect();
        coupes.extend([sain.len() / 2, sain.len() - 1]);
        for k in coupes {
            let e = essaie(&sain[..k])
                .err()
                .unwrap_or_else(|| panic!("coupe à {k} octets acceptée"));
            assert!(e.contains("1_0.fgt"), "{e}");
        }
        // Un seul bit inversé dans la charge : somme de contrôle fausse.
        for pos in [72, 100, sain.len() / 2, sain.len() - 1] {
            let mut b = sain.clone();
            b[pos] ^= 0x10;
            assert!(essaie(&b).is_err(), "bit inversé à {pos} accepté");
        }
        // Mauvais magic, schéma, codec : refusés.
        for (pos, val) in [(0usize, b'X'), (4, 9), (6, 7), (7, 42)] {
            let mut b = sain.clone();
            b[pos] = val;
            assert!(essaie(&b).is_err(), "en-tête abîmé à {pos} accepté");
        }
        // Inversion de chaque octet de l'en-tête, puis du début de la charge : jamais de panique (le résultat importe peu).
        for pos in 0..96 {
            let mut b = sain.clone();
            b[pos] ^= 0xFF;
            let _ = essaie(&b);
        }
        // Un .fgt d'une autre grille (mauvaise taille) est refusé.
        let autre = temp_dir("abime-autre");
        std::fs::write(
            autre.join("origine.txt"),
            "origine_x=0\norigine_y=0\nmaille=25\ncellules=8\n",
        )
        .unwrap();
        write_tile(&autre, 0, 0, 9);
        let petit_dst = temp_dir("abime-petit");
        pack_dir(&autre, &petit_dst, PackMode::Lossy(1.0)).unwrap();
        std::fs::copy(petit_dst.join("0_0.fgt"), &cible).unwrap();
        let e = load_mosaic(&dst, 0.0).err().unwrap();
        assert!(e.contains("1_0.fgt") && e.contains("nœuds"), "{e}");
        for d in [&src, &dst, &autre, &petit_dst] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    #[test]
    fn pack_dir_refuse_les_arguments_invalides() {
        let (src, dst) = (temp_dir("args-src"), temp_dir("args-dst"));
        write_bil_dir(&src, 0.0);
        for eps in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert!(pack_dir(&src, &dst, PackMode::Lossy(eps)).is_err());
        }
        let vide = temp_dir("args-vide");
        assert!(pack_dir(&vide, &dst, PackMode::Lossless).is_err());
        std::fs::write(
            vide.join("origine.txt"),
            "origine_x=0\norigine_y=0\nmaille=25\ncellules=8\n",
        )
        .unwrap();
        let e = pack_dir(&vide, &dst, PackMode::Lossless).err().unwrap();
        assert!(e.contains("aucune tuile"), "{e}");
        for d in [&src, &dst, &vide] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    /// Chaîne complète sur le vrai relief (ignorée si `data/mnt` est absent) : `pack_dir` puis `load_mosaic`.
    /// `cargo test -p fg-zone -- --ignored chaine_reelle` (variable `FG_MNT` pour un autre dossier).
    #[test]
    #[ignore = "demande data/mnt"]
    fn chaine_reelle_bil_fgt_load_mosaic() {
        // `FG_MNT` désigne un autre dossier (par exemple dans un worktree, où `data/` est absent).
        let src = std::env::var_os("FG_MNT").map_or_else(
            || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/mnt"),
            std::path::PathBuf::from,
        );
        if !src.join("origine.txt").exists() {
            eprintln!("relief absent : test ignoré");
            return;
        }
        let (m_bil, info_bil) = load_mosaic(&src, 0.0).unwrap();
        for eps in [1.0, 2.0] {
            let dst = temp_dir("reel");
            let rapport = pack_dir(&src, &dst, PackMode::Lossy(eps)).unwrap();
            assert!(rapport.iter().all(|t| t.max_err <= eps + 1e-9));
            let (m_fgt, info_fgt) = load_mosaic(&dst, 0.0).unwrap();
            assert_eq!(info_fgt.tiles, info_bil.tiles);
            assert_eq!(info_fgt.bounds, info_bil.bounds);
            let (x0, y0, x1, y1) = info_bil.bounds;
            let mut pire = 0.0f64;
            let mut y = y0;
            while y < y1 {
                let mut x = x0;
                while x < x1 {
                    pire = pire.max((m_fgt.height(x, y) - m_bil.height(x, y)).abs());
                    x += 25.0;
                }
                y += 25.0;
            }
            println!("eps {eps} m : écart maximal mosaïque FGT1 contre BIL aux nœuds {pire:.4} m");
            assert!(pire <= eps + 0.06, "écart {pire} > {eps}");
            let _ = std::fs::remove_dir_all(&dst);
        }
    }

    #[test]
    fn un_dossier_sans_donnees_donne_une_erreur_claire() {
        let d = temp_dir("vide");
        let e = load_mosaic(&d, 0.0).err().unwrap();
        assert!(e.contains("origine.txt"), "{e}");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Mesure sur le vrai relief (ignorée si `data/mnt` est absent) : taille d'une tuile en BIL f32, en FGT1 brut
    /// et en FGT1 compressé, pour plusieurs pas de quantification.
    #[test]
    fn compression_mesuree_sur_le_vrai_relief() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/mnt");
        let Ok(rd) = std::fs::read_dir(&dir) else {
            eprintln!("relief absent : test ignoré");
            return;
        };
        let files: Vec<_> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("bil"))
            .collect();
        if files.is_empty() {
            return;
        }
        let (mut bil, mut raw, mut packed) = (0usize, 0usize, [0usize; 3]);
        let steps = [0.1, 0.25, 0.5];
        for p in files.iter().take(40) {
            let bytes = std::fs::read(p).unwrap();
            let h = decode_bil(&bytes, 257).unwrap();
            bil += bytes.len();
            for (s, step) in steps.iter().enumerate() {
                let t = HeightTile::from_heights(&h, (0.0, 0.0), 25.0, 257, 257, *step);
                if s == 0 {
                    raw += t.to_bytes().len();
                }
                let pk = t.to_bytes_packed_v1();
                assert_eq!(HeightTile::from_bytes(&pk).unwrap(), t);
                packed[s] += pk.len();
            }
        }
        println!(
            "relief réel, 40 tuiles : BIL {} Ko, FGT1 brut {} Ko",
            bil / 1000,
            raw / 1000
        );
        for (s, step) in steps.iter().enumerate() {
            println!(
                "  pas {step} m (erreur max {:.2} m) : {} Ko, soit {:.1} fois plus petit que le BIL",
                step / 2.0,
                packed[s] / 1000,
                bil as f64 / packed[s] as f64
            );
        }
        assert!(
            packed[0] < raw,
            "la compression doit gagner même au pas de 0,1 m"
        );
    }

    /// Mesure du codec 3 (perte bornée) sur le vrai relief : taille contre le BIL f32 d'origine (264 196 octets par
    /// tuile) et contre le codec 2, erreur maximale **mesurée** contre les hauteurs f64 du BIL, temps de décodage.
    /// Première partie : les 40 premières tuiles (triées par nom) ; seconde partie : toutes (ignorée si `data/mnt`
    /// est absent).
    #[test]
    fn codec_3_mesure_sur_le_vrai_relief() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/mnt");
        let Ok(rd) = std::fs::read_dir(&dir) else {
            eprintln!("relief absent : test ignoré");
            return;
        };
        let mut files: Vec<_> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("bil"))
            .collect();
        if files.is_empty() {
            return;
        }
        files.sort();
        let sources: Vec<(usize, Vec<f64>)> = files
            .iter()
            .map(|p| {
                let bytes = std::fs::read(p).unwrap();
                (bytes.len(), decode_bil(&bytes, 257).unwrap())
            })
            .collect();
        let ecart = |t: &HeightTile, h: &[f64]| {
            (0..257 * 257)
                .map(|k| (t.node(k % 257, k / 257) - h[k]).abs())
                .fold(0.0, f64::max)
        };
        let premieres = sources.len().min(40);
        let bil: usize = sources[..premieres].iter().map(|(n, _)| n).sum();
        let sans_perte: usize = sources[..premieres]
            .iter()
            .map(|(_, h)| {
                HeightTile::from_heights(h, (0.0, 0.0), 25.0, 257, 257, 0.1)
                    .to_bytes_packed()
                    .len()
            })
            .sum();
        println!(
            "codec 3 sur {premieres} tuiles réelles : BIL {bil} octets, codec 2 sans perte (pas 0,1 m) {sans_perte} octets, soit ×{:.1}",
            bil as f64 / sans_perte as f64
        );
        let mut facteur_a_0_5 = 0.0;
        for eps in [0.25, 0.5, 1.0] {
            let (mut c2, mut c3, mut c3_u16) = (0usize, 0usize, 0usize);
            let (mut pire, mut pire_u16, mut max_err) = (0.0f64, 0.0f64, 0.0f64);
            let (mut decodage, mut le_plus_lent) =
                (std::time::Duration::ZERO, std::time::Duration::ZERO);
            for (_, h) in &sources[..premieres] {
                let t = HeightTile::from_heights(h, (0.0, 0.0), 25.0, 257, 257, 0.1);
                // Codec 2 sans perte à un pas de 2 ε : même erreur garantie, sans codec de plus.
                let gros = HeightTile::from_heights(h, (0.0, 0.0), 25.0, 257, 257, 2.0 * eps);
                c2 += gros.to_bytes_packed().len();
                let b = t.to_bytes_lossy_from(h, eps);
                c3 += b.len();
                let mut meilleur = std::time::Duration::MAX;
                for _ in 0..3 {
                    let t0 = std::time::Instant::now();
                    let back = HeightTile::from_bytes(&b).unwrap();
                    meilleur = meilleur.min(t0.elapsed());
                    max_err = max_err.max(back.max_err);
                    pire = pire.max(ecart(&back, h));
                }
                decodage += meilleur;
                le_plus_lent = le_plus_lent.max(meilleur);
                let b = t.to_bytes_lossy(eps);
                c3_u16 += b.len();
                pire_u16 = pire_u16.max(ecart(&HeightTile::from_bytes(&b).unwrap(), h));
            }
            let facteur = bil as f64 / c3 as f64;
            if eps == 0.5 {
                facteur_a_0_5 = facteur;
            }
            println!(
                "  ε = {eps} m : codec 2 au pas {} m {c2} octets (×{:.1}) ; codec 3 {c3} octets (×{facteur:.1}), \
                 écart mesuré {pire:.6} m, max_err écrit {max_err:.6} m ; codec 3 depuis les u16 {c3_u16} octets (×{:.1}), \
                 écart {pire_u16:.6} m ; décodage {:.2} ms par tuile, au plus {:.2} ms",
                2.0 * eps,
                bil as f64 / c2 as f64,
                bil as f64 / c3_u16 as f64,
                decodage.as_secs_f64() * 1000.0 / premieres as f64,
                le_plus_lent.as_secs_f64() * 1000.0
            );
            assert!(pire <= eps + 1e-9, "écart {pire} m > ε = {eps} m");
            assert!(
                pire_u16 <= eps + 1e-9,
                "écart {pire_u16} m > ε = {eps} m (u16)"
            );
            assert!(max_err <= eps + 1e-9 && pire <= max_err + 1e-9);
        }
        assert!(
            facteur_a_0_5 >= 20.0,
            "objectif ×20 à ε = 0,5 m manqué : ×{facteur_a_0_5:.2}"
        );
        // Toutes les tuiles : erreur garantie à chaque ε.
        for eps in [0.25, 0.5, 1.0] {
            let (mut total, mut pire, mut bil_total) = (0usize, 0.0f64, 0usize);
            for (n, h) in &sources {
                let t = HeightTile::from_heights(h, (0.0, 0.0), 25.0, 257, 257, 0.1);
                let b = t.to_bytes_lossy_from(h, eps);
                let back = HeightTile::from_bytes(&b).unwrap();
                assert!(back.max_err <= eps + 1e-9);
                let e = ecart(&back, h);
                assert!(
                    e <= back.max_err + 1e-9,
                    "écart {e} > max_err {}",
                    back.max_err
                );
                pire = pire.max(e);
                total += b.len();
                bil_total += n;
            }
            println!(
                "  toutes les {} tuiles, ε = {eps} m : {total} octets pour {bil_total} (×{:.1}), écart maximal mesuré {pire:.6} m",
                sources.len(),
                bil_total as f64 / total as f64
            );
        }
    }

    /// Mesure du codec 2 contre le codec 1 sur les 40 mêmes tuiles réelles, aux trois pas de quantification,
    /// avec le temps de décodage (ignorée si `data/mnt` est absent).
    #[test]
    fn codec_2_mesure_contre_codec_1_sur_le_vrai_relief() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/mnt");
        let Ok(rd) = std::fs::read_dir(&dir) else {
            eprintln!("relief absent : test ignoré");
            return;
        };
        let files: Vec<_> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("bil"))
            .collect();
        if files.is_empty() {
            return;
        }
        let steps = [0.1, 0.25, 0.5];
        let (mut v1, mut v2) = ([0usize; 3], [0usize; 3]);
        // Temps de décodage (CRC compris) : première lecture (à froid) et meilleure de trois (à chaud), cumulés.
        let mut cold = [std::time::Duration::ZERO; 3];
        let mut warm = [std::time::Duration::ZERO; 3];
        let mut worst = std::time::Duration::ZERO;
        let mut tiles = 0usize;
        for p in files.iter().take(40) {
            let h = decode_bil(&std::fs::read(p).unwrap(), 257).unwrap();
            tiles += 1;
            for (s, step) in steps.iter().enumerate() {
                let t = HeightTile::from_heights(&h, (0.0, 0.0), 25.0, 257, 257, *step);
                v1[s] += t.to_bytes_packed_v1().len();
                let pk = t.to_bytes_packed();
                v2[s] += pk.len();
                let mut best = std::time::Duration::MAX;
                for essai in 0..3 {
                    let t0 = std::time::Instant::now();
                    let back = HeightTile::from_bytes(&pk).unwrap();
                    let dt = t0.elapsed();
                    if essai == 0 {
                        cold[s] += dt;
                        worst = worst.max(dt);
                    }
                    best = best.min(dt);
                    assert_eq!(back, t, "aller-retour exact du codec 2");
                }
                warm[s] += best;
            }
        }
        println!("codec 2 contre codec 1, {tiles} tuiles réelles de 257×257 :");
        for (s, step) in steps.iter().enumerate() {
            println!(
                "  pas {step} m : codec 1 {} octets, codec 2 {} octets, gain {:.1} %, décodage {:.2} ms par tuile à froid, {:.2} ms à chaud",
                v1[s],
                v2[s],
                100.0 * (1.0 - v2[s] as f64 / v1[s] as f64),
                cold[s].as_secs_f64() * 1000.0 / tiles as f64,
                warm[s].as_secs_f64() * 1000.0 / tiles as f64
            );
        }
        println!(
            "  décodage le plus lent : {:.2} ms",
            worst.as_secs_f64() * 1000.0
        );
        for (s, step) in steps.iter().enumerate() {
            assert!(
                (v2[s] as f64) < 0.8 * v1[s] as f64,
                "le codec 2 doit être au moins 20 % plus petit que le codec 1 au pas {step} m"
            );
            // Garde-fou large (la cible est < 5 ms sur machine au repos) : détecte une régression de vitesse grossière.
            assert!(
                warm[s].as_secs_f64() * 1000.0 / (tiles as f64) < 30.0,
                "décodage trop lent au pas {step} m"
            );
        }
    }
}
