//! Streaming asynchrone des données IGN (BD ALTI 25 m + BD ORTHO) pour n'importe quel aérodrome de France,
//! avec cache disque local dans `data/cache/<ident>/`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

const MAILLE_M: f64 = 25.0;
const CELLULES: usize = 256;
const ETENDUE_M: f64 = MAILLE_M * CELLULES as f64;
const BIL_BYTES: u64 = ((CELLULES + 1) * (CELLULES + 1) * 4) as u64;
const RADIUS_TILES: i32 = 2; // 5x5 tuiles = 32 x 32 km autour de l'aérodrome

/// Projection WGS84 (degrés) -> Lambert-93 (`EPSG:2154`, mètres) selon les paramètres officiels IGN / GRS80.
pub fn wgs84_to_lambert93(lat_deg: f64, lon_deg: f64) -> (f64, f64) {
    let _a = 6_378_137.0_f64;
    let e = 0.081_819_191_042_815_8_f64;
    let lon0 = 3.0_f64.to_radians();
    let lc = lon_deg.to_radians();
    let phi = lat_deg.to_radians();
    let phi0 = 46.5_f64.to_radians();
    let phi1 = 44.0_f64.to_radians();
    let phi2 = 49.0_f64.to_radians();
    let x0 = 700_000.0_f64;
    let y0 = 6_600_000.0_f64;

    let iso = |p: f64| -> f64 {
        let s = e * p.sin();
        (std::f64::consts::FRAC_PI_4 + p * 0.5).tan().ln()
            + (e * 0.5) * ((1.0 - s) / (1.0 + s)).ln()
    };
    let gn = |p: f64| -> f64 {
        let s = e * p.sin();
        p.cos() / (1.0 - s * s).sqrt()
    };

    let l1 = iso(phi1);
    let l2 = iso(phi2);
    let l0 = iso(phi0);
    let l = iso(phi);
    let n = (gn(phi2) / gn(phi1)).ln() / (l1 - l2);
    let c = (_a * gn(phi1) * (n * l1).exp()) / n;
    let ys = y0 + c * (-n * l0).exp();

    let r = c * (-n * l).exp();
    let gamma = n * (lc - lon0);
    let x = x0 + r * gamma.sin();
    let y = ys - r * gamma.cos();
    (x, y)
}

pub fn cache_dir(ident: &str) -> PathBuf {
    let clean: String = ident
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    PathBuf::from("data").join("cache").join(clean)
}

pub fn is_cached(ident: &str) -> bool {
    let base = cache_dir(ident);
    base.join("mnt").join("0_0.bil").is_file() && base.join("ortho").join("0_0.jpg").is_file()
}

fn download_curl(url: &str, dest: &Path, min_bytes: u64, exact_bytes: Option<u64>) -> bool {
    if let Ok(meta) = std::fs::metadata(dest) {
        let len = meta.len();
        if exact_bytes.map_or(len >= min_bytes, |eb| len == eb) {
            return true;
        }
    }
    let part = dest.with_extension("part");
    for _ in 0..3 {
        let status = Command::new("curl.exe")
            .args(["-s", "-f", "-L", "-m", "45", "-o"])
            .arg(&part)
            .arg(url)
            .status();
        if status.is_ok_and(|s| s.success())
            && let Ok(meta) = std::fs::metadata(&part)
        {
            let len = meta.len();
            if exact_bytes.map_or(len >= min_bytes, |eb| len == eb) {
                let _ = std::fs::rename(&part, dest);
                return true;
            }
        }
    }
    let _ = std::fs::remove_file(&part);
    false
}

/// Télécharge (ou réutilise depuis `data/cache/<ident>/`) les tuiles BD ALTI 25 m et BD ORTHO autour de l'aérodrome.
/// Retourne le chemin vers le dossier `mnt/` prêt pour `fg_zone::real::load_mosaic`.
pub fn ensure_site(ident: &str, lat: f64, lon: f64, progress: &dyn Fn(f32, &str)) -> PathBuf {
    let base = cache_dir(ident);
    let mnt_dir = base.join("mnt");
    let ortho_dir = base.join("ortho");
    let _ = std::fs::create_dir_all(&mnt_dir);
    let _ = std::fs::create_dir_all(&ortho_dir);

    let (ox_raw, oy_raw) = wgs84_to_lambert93(lat, lon);
    let ox = ox_raw.round();
    let oy = oy_raw.round();
    let origin_txt = format!(
        "origine_x={ox:.0}\norigine_y={oy:.0}\nmaille={MAILLE_M:.0}\ncellules={CELLULES}\n"
    );
    let _ = std::fs::write(mnt_dir.join("origine.txt"), &origin_txt);
    let _ = std::fs::write(ortho_dir.join("origine.txt"), &origin_txt);

    struct Job {
        url: String,
        dest: PathBuf,
        min_bytes: u64,
        exact_bytes: Option<u64>,
    }

    let n = CELLULES + 1;
    let mut jobs = Vec::new();
    for iy in -RADIUS_TILES..=RADIUS_TILES {
        for ix in -RADIUS_TILES..=RADIUS_TILES {
            let x0 = ox + ix as f64 * ETENDUE_M;
            let y0 = oy + iy as f64 * ETENDUE_M;
            let mnt_url = format!(
                "https://data.geopf.fr/wms-r/wms?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap&LAYERS=ELEVATION.ELEVATIONGRIDCOVERAGE&STYLES=&CRS=EPSG:2154&BBOX={:.1},{:.1},{:.1},{:.1}&WIDTH={n}&HEIGHT={n}&FORMAT=image/x-bil;bits=32",
                x0 - MAILLE_M * 0.5,
                y0 - MAILLE_M * 0.5,
                x0 + ETENDUE_M + MAILLE_M * 0.5,
                y0 + ETENDUE_M + MAILLE_M * 0.5,
            );
            jobs.push(Job {
                url: mnt_url,
                dest: mnt_dir.join(format!("{ix}_{iy}.bil")),
                min_bytes: BIL_BYTES,
                exact_bytes: Some(BIL_BYTES),
            });

            let center = (-1..=0).contains(&ix) && (-1..=0).contains(&iy);
            let px = if center { 2048 } else { 1024 };
            let ortho_url = format!(
                "https://data.geopf.fr/wms-r/wms?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap&LAYERS=ORTHOIMAGERY.ORTHOPHOTOS&STYLES=&CRS=EPSG:2154&BBOX={x0:.1},{y0:.1},{:.1},{:.1}&WIDTH={px}&HEIGHT={px}&FORMAT=image/jpeg",
                x0 + ETENDUE_M,
                y0 + ETENDUE_M,
            );
            jobs.push(Job {
                url: ortho_url,
                dest: ortho_dir.join(format!("{ix}_{iy}.jpg")),
                min_bytes: 2048,
                exact_bytes: None,
            });
        }
    }

    let total = jobs.len();
    let done = Arc::new(AtomicUsize::new(0));
    let next = Arc::new(AtomicUsize::new(0));
    let jobs = Arc::new(jobs);

    progress(0.03, &format!("Streaming IGN {ident} (0/{total})…"));
    let workers = 6.min(total);
    std::thread::scope(|s| {
        for _ in 0..workers {
            let jobs = Arc::clone(&jobs);
            let next = Arc::clone(&next);
            let done = Arc::clone(&done);
            s.spawn(move || {
                loop {
                    let idx = next.fetch_add(1, Ordering::Relaxed);
                    if idx >= jobs.len() {
                        break;
                    }
                    let j = &jobs[idx];
                    let _ = download_curl(&j.url, &j.dest, j.min_bytes, j.exact_bytes);
                    done.fetch_add(1, Ordering::Relaxed);
                }
            });
        }
        loop {
            let d = done.load(Ordering::Relaxed);
            let p = 0.03 + 0.14 * (d as f32 / total.max(1) as f32);
            progress(p, &format!("Streaming IGN {ident} ({d}/{total})…"));
            if d >= total {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(120));
        }
    });

    mnt_dir
}

/// État partagé du téléchargement d'un pack régional (jusqu'à 80 Go de cache disque autorisés).
#[derive(Default)]
pub struct RegionPackProgress {
    pub active: std::sync::atomic::AtomicBool,
    pub done: AtomicUsize,
    pub total: AtomicUsize,
}

/// Calcule la taille totale occupée par le cache IGN (`data/cache/`) en octets.
pub fn total_cache_bytes() -> u64 {
    fn dir_size(p: &Path) -> u64 {
        let Ok(rd) = std::fs::read_dir(p) else {
            return 0;
        };
        let mut sum = 0u64;
        for e in rd.flatten() {
            let path = e.path();
            if path.is_dir() {
                sum += dir_size(&path);
            } else if let Ok(m) = e.metadata() {
                sum += m.len();
            }
        }
        sum
    }
    dir_size(&PathBuf::from("data").join("cache"))
}

/// Lance en arrière-plan le téléchargement d'un pack régional pour une liste de sites `(ident, lat, lon)`.
pub fn start_region_pack(
    sites: Vec<(String, f64, f64)>,
    progress: Arc<RegionPackProgress>,
) {
    if progress.active.swap(true, Ordering::SeqCst) {
        return;
    }
    progress.done.store(0, Ordering::Relaxed);
    progress.total.store(sites.len(), Ordering::Relaxed);
    std::thread::spawn(move || {
        for (ident, lat, lon) in sites {
            let _ = ensure_site(&ident, lat, lon, &|_, _| {});
            progress.done.fetch_add(1, Ordering::Relaxed);
        }
        progress.active.store(false, Ordering::SeqCst);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lambert93_corbas_proche_de_la_reference() {
        let (x, y) = wgs84_to_lambert93(45.6542, 4.9136);
        assert!((x - 849_015.0).abs() < 150.0, "x={x}");
        assert!((y - 6_507_878.0).abs() < 150.0, "y={y}");
    }

    #[test]
    fn cache_dir_nettoie_ident() {
        let p = cache_dir("LFLB/../test");
        assert!(p.ends_with("LFLBtest"));
    }
}
