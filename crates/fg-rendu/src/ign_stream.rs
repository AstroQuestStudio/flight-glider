//! Streaming asynchrone des données IGN (BD ALTI 25 m + BD ORTHO) pour n'importe quel aérodrome de France,
//! avec cache disque local dans `data/cache/<ident>/`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

const MAILLE_M: f64 = 25.0;
const CELLULES: usize = 256;
const ETENDUE_M: f64 = MAILLE_M * CELLULES as f64;
const BIL_BYTES: u64 = ((CELLULES + 1) * (CELLULES + 1) * 4) as u64;
const RADIUS_TILES: i32 = 2; // 5x5 tuiles = 32 x 32 km autour de l'aérodrome

const MAILLE_5M: f64 = 5.0;
const ETENDUE_5M: f64 = MAILLE_5M * CELLULES as f64; // 1280 m
const RADIUS_5M: i32 = 2; // 5x5 tuiles = 6,4 x 6,4 km en RGE ALTI 5 m autour du terrain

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

/// Télécharge (ou réutilise depuis `data/cache/<ident>/`) les tuiles BD ALTI 25 m, RGE ALTI 5 m,
/// BD ORTHO et BD TOPO (bâtiments, forêts, eau) autour de l'aérodrome.
/// Retourne le chemin vers le dossier `mnt/` prêt pour `fg_zone::real::load_mosaic`.
pub fn ensure_site(ident: &str, lat: f64, lon: f64, progress: &dyn Fn(f32, &str)) -> PathBuf {
    let base = cache_dir(ident);
    let mnt_dir = base.join("mnt");
    let mnt5_dir = base.join("mnt-5m");
    let ortho_dir = base.join("ortho");
    let ortho_detail_dir = base.join("ortho-detail");
    let bati_dir = base.join("bati");
    let veg_dir = base.join("vegetation");
    let eau_dir = base.join("eau");
    let cours_dir = base.join("cours_eau");
    for d in [
        &mnt_dir,
        &mnt5_dir,
        &ortho_dir,
        &ortho_detail_dir,
        &bati_dir,
        &veg_dir,
        &eau_dir,
        &cours_dir,
    ] {
        let _ = std::fs::create_dir_all(d);
    }

    let (ox_raw, oy_raw) = wgs84_to_lambert93(lat, lon);
    let ox = ox_raw.round();
    let oy = oy_raw.round();
    let origin_txt = format!(
        "origine_x={ox:.0}\norigine_y={oy:.0}\nmaille={MAILLE_M:.0}\ncellules={CELLULES}\n"
    );
    let origin_5m_txt = format!(
        "origine_x={ox:.0}\norigine_y={oy:.0}\nmaille={MAILLE_5M:.0}\ncellules={CELLULES}\n"
    );
    for d in [
        &mnt_dir, &ortho_dir, &bati_dir, &veg_dir, &eau_dir, &cours_dir,
    ] {
        let _ = std::fs::write(d.join("origine.txt"), &origin_txt);
    }
    for d in [&mnt5_dir, &ortho_detail_dir] {
        let _ = std::fs::write(d.join("origine.txt"), &origin_5m_txt);
    }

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

    // RGE ALTI 5 m autour de l'aérodrome.
    for iy in -RADIUS_5M..=RADIUS_5M {
        for ix in -RADIUS_5M..=RADIUS_5M {
            let x0 = ox + ix as f64 * ETENDUE_5M;
            let y0 = oy + iy as f64 * ETENDUE_5M;
            let mnt5_url = format!(
                "https://data.geopf.fr/wms-r/wms?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap&LAYERS=ELEVATION.ELEVATIONGRIDCOVERAGE.HIGHRES&STYLES=&CRS=EPSG:2154&BBOX={:.1},{:.1},{:.1},{:.1}&WIDTH={n}&HEIGHT={n}&FORMAT=image/x-bil;bits=32",
                x0 - MAILLE_5M * 0.5,
                y0 - MAILLE_5M * 0.5,
                x0 + ETENDUE_5M + MAILLE_5M * 0.5,
                y0 + ETENDUE_5M + MAILLE_5M * 0.5,
            );
            jobs.push(Job {
                url: mnt5_url,
                dest: mnt5_dir.join(format!("{ix}_{iy}.bil")),
                min_bytes: BIL_BYTES,
                exact_bytes: Some(BIL_BYTES),
            });
            if (-1..=0).contains(&ix) && (-1..=0).contains(&iy) {
                let detail_url = format!(
                    "https://data.geopf.fr/wms-r/wms?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap&LAYERS=ORTHOIMAGERY.ORTHOPHOTOS&STYLES=&CRS=EPSG:2154&BBOX={x0:.1},{y0:.1},{:.1},{:.1}&WIDTH=2560&HEIGHT=2560&FORMAT=image/jpeg",
                    x0 + ETENDUE_5M,
                    y0 + ETENDUE_5M,
                );
                jobs.push(Job {
                    url: detail_url,
                    dest: ortho_detail_dir.join(format!("{ix}_{iy}.jpg")),
                    min_bytes: 4096,
                    exact_bytes: None,
                });
            }
        }
    }

    // BD TOPO WFS (bâtiments, forêts, plans d'eau, cours d'eau) sur les 4 tuiles centrales (12,8 × 12,8 km).
    let wfs_layers = [
        (
            &bati_dir,
            "BDTOPO_V3:batiment",
            "cleabs,hauteur,nombre_d_etages,altitude_minimale_sol,geometrie",
        ),
        (
            &veg_dir,
            "BDTOPO_V3:zone_de_vegetation",
            "cleabs,nature,geometrie",
        ),
        (
            &eau_dir,
            "BDTOPO_V3:surface_hydrographique",
            "cleabs,nature,persistance,position_par_rapport_au_sol,geometrie",
        ),
        (
            &cours_dir,
            "BDTOPO_V3:troncon_hydrographique",
            "cleabs,nature,persistance,position_par_rapport_au_sol,classe_de_largeur,geometrie",
        ),
    ];
    for iy in -1..=0 {
        for ix in -1..=0 {
            let x0 = ox + ix as f64 * ETENDUE_M;
            let y0 = oy + iy as f64 * ETENDUE_M;
            let bbox = format!(
                "{x0:.0},{y0:.0},{:.0},{:.0},EPSG:2154",
                x0 + ETENDUE_M,
                y0 + ETENDUE_M
            );
            for (dir, layer, props) in wfs_layers {
                let url = format!(
                    "https://data.geopf.fr/wfs/ows?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES={layer}&SRSNAME=EPSG:2154&outputFormat=application/json&count=5000&sortBy=cleabs&PROPERTYNAME={props}&BBOX={bbox}"
                );
                jobs.push(Job {
                    url,
                    dest: dir.join(format!("{ix}_{iy}.geojson")),
                    min_bytes: 32,
                    exact_bytes: None,
                });
            }
        }
    }

    let total = jobs.len();
    let done = Arc::new(AtomicUsize::new(0));
    let next = Arc::new(AtomicUsize::new(0));
    let jobs = Arc::new(jobs);

    progress(0.03, &format!("Streaming IGN HD {ident} (0/{total})…"));
    let workers = 8.min(total);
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
            progress(p, &format!("Streaming IGN HD {ident} ({d}/{total})…"));
            if d >= total {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(120));
        }
    });

    mnt_dir
}

/// Plafond de cache disque (80 Go autorisés).
pub const MAX_CACHE_BYTES: u64 = 80 * 1024 * 1024 * 1024;

#[derive(Clone, Debug)]
struct StreamJob {
    priority: u64,
    url: String,
    dest: PathBuf,
    min_bytes: u64,
    exact_bytes: Option<u64>,
}

struct StreamScheduler {
    queue: std::sync::Mutex<Vec<StreamJob>>,
    in_flight: std::sync::Mutex<std::collections::HashSet<PathBuf>>,
    cond: std::sync::Condvar,
}

fn scheduler() -> &'static StreamScheduler {
    static SCHED: std::sync::OnceLock<StreamScheduler> = std::sync::OnceLock::new();
    SCHED.get_or_init(|| {
        let sched = StreamScheduler {
            queue: std::sync::Mutex::new(Vec::new()),
            in_flight: std::sync::Mutex::new(std::collections::HashSet::new()),
            cond: std::sync::Condvar::new(),
        };
        for worker_idx in 0..4 {
            let check_quota = worker_idx == 0;
            std::thread::spawn(move || {
                let s = scheduler();
                let mut done_since_gc = 0u32;
                loop {
                    let job = {
                        let mut q = s.queue.lock().unwrap();
                        while q.is_empty() {
                            q = s.cond.wait(q).unwrap();
                        }
                        q.pop()
                    };
                    if let Some(j) = job {
                        let _ = download_curl(&j.url, &j.dest, j.min_bytes, j.exact_bytes);
                        if let Ok(mut set) = s.in_flight.lock() {
                            set.remove(&j.dest);
                        }
                        done_since_gc += 1;
                        if check_quota && done_since_gc >= 32 {
                            done_since_gc = 0;
                            let _ = evict_cache_lru_if_needed(
                                &PathBuf::from("data").join("cache"),
                                MAX_CACHE_BYTES,
                            );
                        }
                    }
                }
            });
        }
        sched
    })
}

/// Score de priorité (plus grand = téléchargé en premier) : favorise la trajectoire avant du planeur.
pub fn tile_priority(dx_m: f64, dy_m: f64, vx: f64, vy: f64, tx_m: f64, ty_m: f64) -> u64 {
    let sp = vx.hypot(vy).max(1.0);
    let (ax, ay) = (dx_m + vx / sp * 2800.0, dy_m + vy / sp * 2800.0);
    let d_cur = (tx_m - dx_m).hypot(ty_m - dy_m);
    let d_ahead = (tx_m - ax).hypot(ty_m - ay);
    let best = d_cur.min(d_ahead);
    (1_000_000.0 / (best + 100.0)) as u64
}

/// Précharge en tâche de fond (architecture FS2024 : pool persistant de 4 workers + file priorisée vers l'avant du vol)
/// les tuiles RGE ALTI 5 m, BD ORTHO et ortho-detail 0,5 m/px autour du planeur.
pub fn prefetch_ahead(
    base_mnt_dir: &Path,
    dx_m: f64,
    dy_m: f64,
    vx: f64,
    vy: f64,
    origin_l93: (f64, f64),
) {
    let Some(base) = base_mnt_dir.parent() else {
        return;
    };
    let mnt5_dir = base.join("mnt-5m");
    let ortho_dir = base.join("ortho");
    let ortho_detail_dir = base.join("ortho-detail");
    if !mnt5_dir.is_dir() || !ortho_dir.is_dir() {
        return;
    }
    let (ox, oy) = origin_l93;
    let sp = vx.hypot(vy).max(1.0);
    let look_x = dx_m + vx / sp * 2500.0;
    let look_y = dy_m + vy / sp * 2500.0;
    let cx5 = (look_x / ETENDUE_5M).floor() as i32;
    let cy5 = (look_y / ETENDUE_5M).floor() as i32;
    let cx25 = (look_x / ETENDUE_M).floor() as i32;
    let cy25 = (look_y / ETENDUE_M).floor() as i32;
    let n = CELLULES + 1;

    let mut new_jobs: Vec<StreamJob> = Vec::new();
    for iy in (cy5 - 1)..=(cy5 + 1) {
        for ix in (cx5 - 1)..=(cx5 + 1) {
            let dest = mnt5_dir.join(format!("{ix}_{iy}.bil"));
            if !dest.is_file() {
                let x0 = ox + ix as f64 * ETENDUE_5M;
                let y0 = oy + iy as f64 * ETENDUE_5M;
                let tx_m = (ix as f64 + 0.5) * ETENDUE_5M;
                let ty_m = (iy as f64 + 0.5) * ETENDUE_5M;
                let url = format!(
                    "https://data.geopf.fr/wms-r/wms?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap&LAYERS=ELEVATION.ELEVATIONGRIDCOVERAGE.HIGHRES&STYLES=&CRS=EPSG:2154&BBOX={:.1},{:.1},{:.1},{:.1}&WIDTH={n}&HEIGHT={n}&FORMAT=image/x-bil;bits=32",
                    x0 - MAILLE_5M * 0.5,
                    y0 - MAILLE_5M * 0.5,
                    x0 + ETENDUE_5M + MAILLE_5M * 0.5,
                    y0 + ETENDUE_5M + MAILLE_5M * 0.5,
                );
                new_jobs.push(StreamJob {
                    priority: tile_priority(dx_m, dy_m, vx, vy, tx_m, ty_m) + 500,
                    url,
                    dest,
                    min_bytes: BIL_BYTES,
                    exact_bytes: Some(BIL_BYTES),
                });
            }
            if ortho_detail_dir.is_dir() && ix == cx5 && iy == cy5 {
                let det = ortho_detail_dir.join(format!("{ix}_{iy}.jpg"));
                if !det.is_file() {
                    let x0 = ox + ix as f64 * ETENDUE_5M;
                    let y0 = oy + iy as f64 * ETENDUE_5M;
                    let tx_m = (ix as f64 + 0.5) * ETENDUE_5M;
                    let ty_m = (iy as f64 + 0.5) * ETENDUE_5M;
                    let url = format!(
                        "https://data.geopf.fr/wms-r/wms?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap&LAYERS=ORTHOIMAGERY.ORTHOPHOTOS&STYLES=&CRS=EPSG:2154&BBOX={x0:.1},{y0:.1},{:.1},{:.1}&WIDTH=2560&HEIGHT=2560&FORMAT=image/jpeg",
                        x0 + ETENDUE_5M,
                        y0 + ETENDUE_5M,
                    );
                    new_jobs.push(StreamJob {
                        priority: tile_priority(dx_m, dy_m, vx, vy, tx_m, ty_m) + 250,
                        url,
                        dest: det,
                        min_bytes: 4096,
                        exact_bytes: None,
                    });
                }
            }
        }
    }
    let dest = ortho_dir.join(format!("{cx25}_{cy25}.jpg"));
    if !dest.is_file() {
        let x0 = ox + cx25 as f64 * ETENDUE_M;
        let y0 = oy + cy25 as f64 * ETENDUE_M;
        let tx_m = (cx25 as f64 + 0.5) * ETENDUE_M;
        let ty_m = (cy25 as f64 + 0.5) * ETENDUE_M;
        let url = format!(
            "https://data.geopf.fr/wms-r/wms?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap&LAYERS=ORTHOIMAGERY.ORTHOPHOTOS&STYLES=&CRS=EPSG:2154&BBOX={x0:.1},{y0:.1},{:.1},{:.1}&WIDTH=1024&HEIGHT=1024&FORMAT=image/jpeg",
            x0 + ETENDUE_M,
            y0 + ETENDUE_M,
        );
        new_jobs.push(StreamJob {
            priority: tile_priority(dx_m, dy_m, vx, vy, tx_m, ty_m),
            url,
            dest,
            min_bytes: 2048,
            exact_bytes: None,
        });
    }
    if new_jobs.is_empty() {
        return;
    }
    let s = scheduler();
    let mut added = false;
    if let (Ok(mut set), Ok(mut q)) = (s.in_flight.lock(), s.queue.lock()) {
        for j in new_jobs {
            if set.insert(j.dest.clone()) {
                q.push(j);
                added = true;
            }
        }
        if added {
            q.sort_by_key(|j| j.priority);
            if q.len() > 48 {
                let drop = q.len() - 48;
                q.drain(0..drop);
            }
        }
    }
    if added {
        s.cond.notify_all();
    }
}

pub fn prefetch_around(base_mnt_dir: &Path, dx_m: f64, dy_m: f64, origin_l93: (f64, f64)) {
    prefetch_ahead(base_mnt_dir, dx_m, dy_m, 1.0, 0.0, origin_l93);
}

/// Télécharge (ou réutilise depuis `data/cache/globe_france_ortho.jpg`) une vue satellite IGN
/// couvrant la France entière pour texturer le Globe 3D.
pub fn ensure_france_globe_ortho() -> Option<PathBuf> {
    let dest = PathBuf::from("data/cache/globe_france_ortho.jpg");
    if let Some(parent) = dest.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let url = "https://data.geopf.fr/wms-r/wms?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap&LAYERS=ORTHOIMAGERY.ORTHOPHOTOS&STYLES=&CRS=EPSG:4326&BBOX=41.2,-5.5,51.3,9.8&WIDTH=2048&HEIGHT=1536&FORMAT=image/jpeg";
    if download_curl(url, &dest, 20_000, None) {
        Some(dest)
    } else {
        None
    }
}

/// État partagé du téléchargement d'un pack régional (jusqu'à 80 Go de cache disque autorisés).
#[derive(Default)]
pub struct RegionPackProgress {
    pub active: std::sync::atomic::AtomicBool,
    pub done: AtomicUsize,
    pub total: AtomicUsize,
}

/// Calcule la taille totale occupée par un dossier en octets.
pub fn dir_size_bytes(p: &Path) -> u64 {
    let Ok(rd) = std::fs::read_dir(p) else {
        return 0;
    };
    let mut sum = 0u64;
    for e in rd.flatten() {
        let path = e.path();
        if path.is_dir() {
            sum += dir_size_bytes(&path);
        } else if let Ok(m) = e.metadata() {
            sum += m.len();
        }
    }
    sum
}

/// Calcule la taille totale occupée par le cache IGN (`data/cache/`) en octets.
pub fn total_cache_bytes() -> u64 {
    dir_size_bytes(&PathBuf::from("data").join("cache"))
}

/// Évince en arrière-plan les tuiles les plus anciennes (LRU par mtime) si le dossier dépasse `max_bytes`
/// jusqu'à descendre sous 85 % du quota, sans jamais bloquer la boucle de rendu.
pub fn evict_cache_lru_if_needed(dir: &Path, max_bytes: u64) -> usize {
    fn collect(p: &Path, out: &mut Vec<(std::time::SystemTime, u64, PathBuf)>, total: &mut u64) {
        let Ok(rd) = std::fs::read_dir(p) else { return };
        for e in rd.flatten() {
            let path = e.path();
            if path.is_dir() {
                collect(&path, out, total);
            } else if let Ok(m) = e.metadata() {
                let len = m.len();
                *total += len;
                let t = m.modified().unwrap_or(std::time::UNIX_EPOCH);
                out.push((t, len, path));
            }
        }
    }
    let mut entries = Vec::new();
    let mut total = 0u64;
    collect(dir, &mut entries, &mut total);
    if total <= max_bytes {
        return 0;
    }
    entries.sort_by_key(|e| e.0);
    let target = (max_bytes as f64 * 0.85) as u64;
    let mut evicted = 0usize;
    for (_, len, path) in entries {
        if total <= target {
            break;
        }
        if std::fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(len);
            evicted += 1;
        }
    }
    evicted
}

/// Lance en arrière-plan le téléchargement d'un pack régional pour une liste de sites `(ident, lat, lon)`.
pub fn start_region_pack(sites: Vec<(String, f64, f64)>, progress: Arc<RegionPackProgress>) {
    if progress.active.swap(true, Ordering::SeqCst) {
        return;
    }
    progress.done.store(0, Ordering::Relaxed);
    progress.total.store(sites.len(), Ordering::Relaxed);
    std::thread::spawn(move || {
        for (ident, lat, lon) in sites {
            let _ =
                evict_cache_lru_if_needed(&PathBuf::from("data").join("cache"), MAX_CACHE_BYTES);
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

    #[test]
    fn ng25_lru_evince_fichiers_anciens_sous_quota_et_priorite_avant() {
        assert!(
            tile_priority(0.0, 0.0, 0.0, 30.0, 0.0, 2600.0)
                > tile_priority(0.0, 0.0, 0.0, 30.0, 0.0, -2600.0)
        );
        let dir = std::env::temp_dir().join("fg_ng25_lru_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for i in 0..4 {
            std::fs::write(dir.join(format!("t{i}.bil")), vec![0u8; 256]).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        let evicted = evict_cache_lru_if_needed(&dir, 600);
        assert!(
            evicted >= 2,
            "doit évincer >=2 tuiles au-delà de 600 o: {evicted}"
        );
        assert!(dir_size_bytes(&dir) <= 600);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
