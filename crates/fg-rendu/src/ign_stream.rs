//! Streaming asynchrone des données IGN (BD ALTI 25 m + BD ORTHO) pour n'importe quel aérodrome de France,
//! avec cache disque local dans `data/cache/<ident>/`.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use crate::{donnees_joueur, telechargement};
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

fn cache_root() -> PathBuf {
    donnees_joueur::root().join("cache")
}

pub fn cache_dir(ident: &str) -> PathBuf {
    let clean: String = ident
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    cache_root().join(if clean.is_empty() {
        "inconnu".into()
    } else {
        clean
    })
}

const READY: &str = ".site-v1";
const ACCESS: &str = ".dernier-acces";
const SITE_LOCK: &str = ".en-usage.lock";
const LAYERS: [&str; 8] = [
    "mnt",
    "mnt-5m",
    "ortho",
    "ortho-detail",
    "bati",
    "vegetation",
    "eau",
    "cours_eau",
];

/// L'éviction opère par site. Le verrou partagé accompagne aussi les lecteurs paresseux en vol.
pub struct SiteLease {
    base: PathBuf,
    _lock: File,
    cancel: Arc<AtomicBool>,
}

impl Drop for SiteLease {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        touch(&self.base);
    }
}

impl SiteLease {
    pub fn cancellation(&self) -> &Arc<AtomicBool> {
        &self.cancel
    }
}

fn touch(base: &Path) {
    if let Ok(file) = telechargement::lock_file(&base.join(ACCESS)) {
        let _ = file.set_modified(std::time::SystemTime::now());
    }
}

pub fn pin_site(base: &Path) -> io::Result<SiteLease> {
    fs::create_dir_all(base)?;
    let file = telechargement::lock_file(&base.join(SITE_LOCK))?;
    file.lock_shared()?;
    touch(base);
    Ok(SiteLease {
        base: base.to_owned(),
        _lock: file,
        cancel: Arc::default(),
    })
}

fn stamp(path: &Path) -> io::Result<(u64, u128)> {
    let meta = fs::metadata(path)?;
    let modified = meta
        .modified()?
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    Ok((meta.len(), modified.as_nanos()))
}

fn ready(base: &Path) -> bool {
    let Ok(manifest) = fs::read_to_string(base.join(READY)) else {
        return false;
    };
    let mut entries = manifest.lines();
    // L'origine fait partie du manifeste, ainsi que l'ensemble des tuiles initiales.
    let mut files = std::collections::HashSet::new();
    let valid = entries.all(|entry| {
        let mut fields = entry.split('\t');
        let Some((file, len, modified)) = fields
            .next()
            .zip(fields.next())
            .zip(fields.next())
            .map(|((f, l), m)| (f, l, m))
        else {
            return false;
        };
        if !file.split_once('/').is_some_and(|(layer, name)| {
            LAYERS.contains(&layer) && !name.is_empty() && !name.contains(['/', '\\', ':'])
        }) || !files.insert(file)
        {
            return false;
        }
        stamp(&base.join(file))
            .ok()
            .is_some_and(|(l, m)| len.parse() == Ok(l) && modified.parse() == Ok(m))
    });
    // 103 fichiers pour un site IGN, `monde_stream::FICHIERS` pour un terrain hors de France.
    valid && (files.len() == 103 || files.len() == crate::monde_stream::FICHIERS)
}

pub fn is_cached(ident: &str) -> bool {
    ready(&cache_dir(ident))
}

/// Propriété qui témoigne qu'un fichier de bâtiments porte la fiche.
const FICHE_TEMOIN: &str = "altitude_maximale_toit";

struct Job {
    url: String,
    dest: PathBuf,
    min_bytes: u64,
    exact_bytes: Option<u64>,
}

fn valid_file(path: &Path, job: &Job) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if meta.len() < job.min_bytes
        || job.exact_bytes.is_some_and(|len| meta.len() != len)
        || meta.len() > 64 * 1024 * 1024
    {
        return false;
    }
    let Ok(bytes) = fs::read(path) else {
        return false;
    };
    match job.dest.extension().and_then(|s| s.to_str()) {
        Some("bil") => fg_sim::fg_zone::real::decode_bil(&bytes, CELLULES + 1).is_ok(),
        Some("jpg") => {
            bytes.ends_with(&[0xff, 0xd9])
                && image::load_from_memory_with_format(&bytes, image::ImageFormat::Jpeg).is_ok()
        }
        Some("png") => image::load_from_memory_with_format(&bytes, image::ImageFormat::Png).is_ok(),
        Some("geojson" | "page") => {
            serde_json::from_slice::<serde_json::Value>(&bytes).is_ok_and(|value| {
                value["type"] == "FeatureCollection"
                // Une réponse coupée par le service (5 000 objets au plus) n'est qu'une page : elle est à reprendre.
                && (job.url.contains("&startIndex=") || !tronquee(&value))
                && value["features"].as_array().is_some_and(|f| {
                    // Les bâtiments d'un cache d'avant la fiche (matériaux, faîtage) sont à reprendre.
                    !job.url.contains(FICHE_TEMOIN)
                        || f.first()
                            .is_none_or(|f| f["properties"].get(FICHE_TEMOIN).is_some())
                })
            })
        }
        _ => false,
    }
}

/// Vrai si le service annonce plus d'objets que la réponse n'en porte.
fn tronquee(value: &serde_json::Value) -> bool {
    value["numberMatched"].as_u64().is_some_and(|total| {
        value["features"]
            .as_array()
            .is_some_and(|f| (f.len() as u64) < total)
    })
}

/// Une couche WFS se demande page par page, puis s'écrit d'un bloc : sans cela un gros village perd des bâtiments.
fn download(job: &Job, cancel: &AtomicBool, progress: impl Fn(u64)) -> io::Result<()> {
    if !job.url.contains("REQUEST=GetFeature") {
        return download_un(job, cancel, progress);
    }
    if valid_file(&job.dest, job) {
        return Ok(());
    }
    let mut tout: Option<serde_json::Value> = None;
    let mut debut = 0;
    loop {
        let page = Job {
            url: format!("{}&startIndex={debut}", job.url),
            dest: job.dest.with_extension(format!("{debut}.page")),
            min_bytes: job.min_bytes,
            exact_bytes: None,
        };
        let lue = download_un(&page, cancel, &progress).and_then(|()| {
            serde_json::from_slice::<serde_json::Value>(&fs::read(&page.dest)?)
                .map_err(io::Error::other)
        });
        let _ = fs::remove_file(&page.dest);
        let lue = lue?;
        let recus = lue["features"].as_array().map_or(0, Vec::len);
        let total = lue["numberMatched"].as_u64();
        debut += recus;
        ajouter_page(&mut tout, lue);
        if recus == 0 || total.is_none_or(|t| debut as u64 >= t) {
            break;
        }
    }
    let tout = tout.ok_or_else(|| io::Error::other("réponse vide"))?;
    telechargement::write_atomic(&job.dest, |f| {
        serde_json::to_writer(f, &tout).map_err(io::Error::other)
    })
}

/// Ajoute les objets d'une page aux précédentes ; les compteurs disent ensuite ce que le fichier porte vraiment.
fn ajouter_page(tout: &mut Option<serde_json::Value>, mut page: serde_json::Value) {
    let Some(tout) = tout else {
        *tout = Some(page);
        return;
    };
    if let (Some(a), Some(b)) = (
        tout["features"].as_array_mut(),
        page["features"].as_array_mut(),
    ) {
        a.append(b);
        let n = a.len();
        tout["numberReturned"] = n.into();
        tout["numberMatched"] = n.into();
    }
}

fn download_un(job: &Job, cancel: &AtomicBool, progress: impl Fn(u64)) -> io::Result<()> {
    telechargement::fetch(
        &job.url,
        &job.dest,
        cancel,
        |path| valid_file(path, job),
        progress,
    )
}

fn site_plan(base: &Path, lat: f64, lon: f64) -> (Vec<(PathBuf, String)>, Vec<Job>) {
    let mnt_dir = base.join("mnt");
    let mnt5_dir = base.join("mnt-5m");
    let ortho_dir = base.join("ortho");
    let ortho_detail_dir = base.join("ortho-detail");
    let bati_dir = base.join("bati");
    let veg_dir = base.join("vegetation");
    let eau_dir = base.join("eau");
    let cours_dir = base.join("cours_eau");
    let (ox_raw, oy_raw) = wgs84_to_lambert93(lat, lon);
    let ox = ox_raw.round();
    let oy = oy_raw.round();
    let origin_txt = format!(
        "origine_x={ox:.0}\norigine_y={oy:.0}\nmaille={MAILLE_M:.0}\ncellules={CELLULES}\n"
    );
    let origin_5m_txt = format!(
        "origine_x={ox:.0}\norigine_y={oy:.0}\nmaille={MAILLE_5M:.0}\ncellules={CELLULES}\n"
    );
    let origins = [
        (&mnt_dir, &origin_txt),
        (&ortho_dir, &origin_txt),
        (&bati_dir, &origin_txt),
        (&veg_dir, &origin_txt),
        (&eau_dir, &origin_txt),
        (&cours_dir, &origin_txt),
        (&mnt5_dir, &origin_5m_txt),
        (&ortho_detail_dir, &origin_5m_txt),
    ]
    .into_iter()
    .map(|(dir, text)| (dir.join("origine.txt"), text.clone()))
    .collect();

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
            "cleabs,hauteur,nombre_d_etages,altitude_minimale_sol,altitude_minimale_toit,altitude_maximale_toit,materiaux_des_murs,materiaux_de_la_toiture,usage_1,nature,date_d_apparition,construction_legere,geometrie",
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

    (origins, jobs)
}

#[derive(Default)]
pub struct SiteProgress {
    pub done: AtomicUsize,
    pub total: AtomicUsize,
    pub bytes: std::sync::atomic::AtomicU64,
    /// Rang (à partir de 1) du jeu de détails en cours, avant le téléchargement principal ; 0 : aucun.
    pub detail: AtomicUsize,
}

/// Jeux de détails repris avant le relief, les bâtiments et les photos : ils ne comptent pas en fichiers.
pub const DETAILS: [&str; 5] = [
    "photo proche du terrain",
    "occupation du sol",
    "sols fins",
    "haies, murs et lignes",
    "parcelles agricoles",
];

pub const ESTIMATED_SITE_MIB: u64 = 70;

pub fn install_site(
    ident: &str,
    lat: f64,
    lon: f64,
    cancel: &AtomicBool,
    progress: &SiteProgress,
) -> io::Result<SiteLease> {
    let base = cache_dir(ident);
    let lease = pin_site(&base)?;
    let setup = telechargement::lock_file(&base.join(".installation.lock"))?;
    telechargement::lock_exclusive(&setup, cancel)?;
    if !crate::monde_stream::couvert_par_ign(lat, lon) {
        if let Some(files) =
            crate::monde_stream::installer(ident, &base, lat, lon, ready(&base), cancel, progress)?
        {
            write_manifest(&base, files.iter())?;
            evict_cache_lru_if_needed(&cache_root(), cache_quota());
        }
        return Ok(lease);
    }
    let detail = |rang| progress.detail.store(rang, Ordering::Relaxed);
    detail(1);
    photo_fine(&base, lat, lon, cancel);
    detail(2);
    occupation_du_sol(&base, lat, lon, cancel);
    detail(3);
    sols_fins(&base, lat, lon, cancel);
    detail(4);
    reperes(&base, lat, lon, cancel);
    detail(5);
    parcelles(&base, lat, lon, cancel);
    fiches_bati(&base, lat, lon, cancel);
    detail(0);
    let (origins, jobs) = site_plan(&base, lat, lon);
    if ready(&base)
        && origins
            .iter()
            .all(|(p, t)| fs::read_to_string(p).as_ref().is_ok_and(|s| s == t))
    {
        return Ok(lease);
    }
    let legacy = base
        .strip_prefix(donnees_joueur::root())
        .ok()
        .and_then(donnees_joueur::legacy)
        .filter(|old| {
            origins.iter().all(|(path, text)| {
                let from = old.join(path.strip_prefix(&base).unwrap());
                fs::read_to_string(from).as_ref().is_ok_and(|s| s == text)
            })
        });
    for (path, contents) in &origins {
        fs::create_dir_all(path.parent().unwrap())?;
        if let Ok(previous) = fs::read_to_string(path)
            && &previous != contents
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Origine différente dans le cache du terrain",
            ));
        }
        telechargement::write_atomic(path, |f| f.write_all(contents.as_bytes()))?;
    }

    progress.total.store(jobs.len(), Ordering::Relaxed);
    let next = AtomicUsize::new(0);
    let failure = std::sync::Mutex::new(None);
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                while !cancel.load(Ordering::Relaxed) && failure.lock().unwrap().is_none() {
                    let Some(job) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) else {
                        break;
                    };
                    let migrated = legacy.as_ref().is_some_and(|old| {
                        if job.dest.exists() {
                            return false;
                        }
                        let source = old.join(job.dest.strip_prefix(&base).unwrap());
                        valid_file(&source, job)
                            && telechargement::write_atomic(&job.dest, |file| {
                                io::copy(&mut File::open(source)?, file).map(|_| ())
                            })
                            .is_ok()
                    });
                    let result = if migrated {
                        Ok(())
                    } else {
                        download(job, cancel, |n| {
                            progress.bytes.fetch_add(n, Ordering::Relaxed);
                        })
                    };
                    if let Err(e) = result {
                        failure.lock().unwrap().get_or_insert((job.dest.clone(), e));
                        break;
                    }
                    progress.done.fetch_add(1, Ordering::Relaxed);
                }
            });
        }
    });
    telechargement::check_cancel(cancel)?;
    if let Some((path, err)) = failure.into_inner().unwrap() {
        let name = path.strip_prefix(&base).unwrap_or(&path);
        return Err(io::Error::new(
            err.kind(),
            format!("{} · {err}", name.display()),
        ));
    }
    write_manifest(
        &base,
        origins
            .iter()
            .map(|(p, _)| p)
            .chain(jobs.iter().map(|j| &j.dest)),
    )?;
    evict_cache_lru_if_needed(&cache_root(), cache_quota());
    Ok(lease)
}

fn write_manifest<'a>(base: &Path, files: impl Iterator<Item = &'a PathBuf>) -> io::Result<()> {
    let mut manifest = String::new();
    for path in files {
        let rel = path.strip_prefix(base).map_err(io::Error::other)?;
        let (len, modified) = stamp(path)?;
        let name = rel.to_string_lossy().replace('\\', "/");
        manifest.push_str(&format!("{name}\t{len}\t{modified}\n"));
    }
    telechargement::write_atomic(&base.join(READY), |f| f.write_all(manifest.as_bytes()))
}

/// Côté (m) et taille (pixels) de la photo fine du terrain de départ : 25 cm par pixel autour de l'aérodrome.
pub const FINE_COTE_M: f64 = 1024.0;
const FINE_PX: u32 = 4096;

/// Télécharge la photo fine centrée sur le terrain si elle manque. Facultative : sans elle, le sol garde les photos à
/// 0,5 m ; un échec est donc seulement signalé.
fn photo_fine(base: &Path, lat: f64, lon: f64, cancel: &AtomicBool) {
    let dest = base.join("ortho-fine").join("site.jpg");
    if dest.exists() || !crate::monde_stream::couvert_par_ign(lat, lon) {
        return;
    }
    let (ox, oy) = wgs84_to_lambert93(lat, lon);
    let (ox, oy, demi) = (ox.round(), oy.round(), FINE_COTE_M * 0.5);
    let job = Job {
        url: format!(
            "https://data.geopf.fr/wms-r/wms?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap&LAYERS=ORTHOIMAGERY.ORTHOPHOTOS&STYLES=&CRS=EPSG:2154&BBOX={:.1},{:.1},{:.1},{:.1}&WIDTH={FINE_PX}&HEIGHT={FINE_PX}&FORMAT=image/jpeg",
            ox - demi,
            oy - demi,
            ox + demi,
            oy + demi,
        ),
        dest,
        min_bytes: 4096,
        exact_bytes: None,
    };
    let dossier = base.join("ortho-fine");
    if let Err(e) = fs::create_dir_all(dossier).and_then(|()| download(&job, cancel, |_| {})) {
        eprintln!("photo fine indisponible : {e}");
    }
}

/// Requête d'une tuile d'occupation du sol, à 1 m par pixel, sur la grille des photos de détail.
fn url_occupation(x0: f64, y0: f64) -> String {
    format!(
        "https://data.geopf.fr/wms-r/wms?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap&LAYERS={}&STYLES=&CRS=EPSG:2154&BBOX={x0:.1},{y0:.1},{:.1},{:.1}&WIDTH=1280&HEIGHT=1280&FORMAT=image/png",
        crate::occupation::COUCHE,
        x0 + ETENDUE_5M,
        y0 + ETENDUE_5M,
    )
}

/// Télécharge l'occupation du sol des tuiles de détail qui ne l'ont pas : les quatre autour du terrain, et toutes celles
/// dont la photo est déjà là. Facultative : sans elle, la matière du sol se devine à la couleur de la photo.
fn occupation_du_sol(base: &Path, lat: f64, lon: f64, cancel: &AtomicBool) {
    let dir = base.join(crate::occupation::DOSSIER);
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let (ox, oy) = wgs84_to_lambert93(lat, lon);
    let (ox, oy) = (ox.round(), oy.round());
    let mut tuiles: Vec<(i32, i32)> = vec![(-1, -1), (-1, 0), (0, -1), (0, 0)];
    for entree in fs::read_dir(base.join("ortho-detail"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let chemin = entree.path();
        let nom = chemin.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        if chemin.extension().is_some_and(|e| e == "jpg")
            && let Some((x, y)) = nom.split_once('_')
            && let (Ok(x), Ok(y)) = (x.parse(), y.parse())
            && !tuiles.contains(&(x, y))
        {
            tuiles.push((x, y));
        }
    }
    for (ix, iy) in tuiles {
        let dest = dir.join(format!("{ix}_{iy}.png"));
        if dest.exists() {
            continue;
        }
        let job = Job {
            url: url_occupation(
                ox + f64::from(ix) * ETENDUE_5M,
                oy + f64::from(iy) * ETENDUE_5M,
            ),
            dest,
            min_bytes: 256,
            exact_bytes: None,
        };
        if let Err(e) = download(&job, cancel, |_| {}) {
            eprintln!("occupation du sol indisponible : {e}");
            return;
        }
    }
}

/// Routes, chemins et pistes de la BD TOPO sur l'emprise de la photo fine, pour les bords nets du sol. Facultatif comme
/// elle.
fn sols_fins(base: &Path, lat: f64, lon: f64, cancel: &AtomicBool) {
    let dir = base.join("sols");
    if !crate::monde_stream::couvert_par_ign(lat, lon) {
        return;
    }
    let (ox, oy) = wgs84_to_lambert93(lat, lon);
    let (ox, oy, demi) = (ox.round(), oy.round(), FINE_COTE_M * 0.5);
    let couches = [
        (
            "routes.geojson",
            "BDTOPO_V3:troncon_de_route",
            "cleabs,nature,largeur_de_chaussee,position_par_rapport_au_sol,geometrie",
        ),
        (
            "pistes.geojson",
            "BDTOPO_V3:piste_d_aerodrome",
            "cleabs,nature,geometrie",
        ),
    ];
    for (nom, couche, champs) in couches {
        let dest = dir.join(nom);
        if dest.exists() {
            continue;
        }
        let job = Job {
            url: format!(
                "https://data.geopf.fr/wfs/ows?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES={couche}&SRSNAME=EPSG:2154&outputFormat=application/json&count=5000&sortBy=cleabs&PROPERTYNAME={champs}&BBOX={:.0},{:.0},{:.0},{:.0},EPSG:2154",
                ox - demi,
                oy - demi,
                ox + demi,
                oy + demi,
            ),
            dest,
            min_bytes: 32,
            exact_bytes: None,
        };
        let ecrit = fs::create_dir_all(&dir)
            .and_then(|()| {
                fs::write(
                    dir.join("origine.txt"),
                    format!("origine_x={ox:.0}\norigine_y={oy:.0}\n"),
                )
            })
            .and_then(|()| download(&job, cancel, |_| {}));
        if let Err(e) = ecrit {
            eprintln!("sols revêtus indisponibles : {e}");
        }
    }
}

/// Découpage d'une tuile de 6,4 km par couche de repères : les haies sont trop nombreuses pour une seule réponse.
/// Fiche des bâtiments pour les terrains mis en cache avant elle ; sans effet si elle y est déjà. Les fichiers repris
/// sont réinscrits au manifeste : sans cela le terrain entier passerait pour absent.
fn fiches_bati(base: &Path, lat: f64, lon: f64, cancel: &AtomicBool) {
    if !crate::monde_stream::couvert_par_ign(lat, lon) || !base.join("bati").is_dir() {
        return;
    }
    let (_, jobs) = site_plan(base, lat, lon);
    let dir = base.join("bati");
    let mut repris = Vec::new();
    for job in jobs
        .iter()
        .filter(|j| j.dest.parent() == Some(&dir) && j.dest.exists())
    {
        let avant = stamp(&job.dest).ok();
        if let Err(e) = download(job, cancel, |_| {}) {
            eprintln!("Fiche des bâtiments {} : {e}", job.dest.display());
        }
        if stamp(&job.dest).ok() != avant
            && let Some(nom) = job.dest.file_name().and_then(|n| n.to_str())
        {
            repris.push(format!("bati/{nom}"));
        }
    }
    if let Err(e) = retamponner(base, &repris) {
        eprintln!("Manifeste du terrain : {e}");
    }
}

/// Met à jour, dans le manifeste, la taille et la date des fichiers nommés (`couche/fichier`).
fn retamponner(base: &Path, fichiers: &[String]) -> io::Result<()> {
    if fichiers.is_empty() {
        return Ok(());
    }
    let manifeste = base.join(READY);
    let Ok(ancien) = fs::read_to_string(&manifeste) else {
        return Ok(());
    };
    let mut neuf = String::new();
    for ligne in ancien.lines() {
        let nom = ligne.split('\t').next().unwrap_or_default();
        if fichiers.iter().any(|f| f == nom) {
            let (taille, date) = stamp(&base.join(nom))?;
            neuf.push_str(&format!("{nom}\t{taille}\t{date}\n"));
        } else {
            neuf.push_str(ligne);
            neuf.push('\n');
        }
    }
    telechargement::write_atomic(&manifeste, |f| f.write_all(neuf.as_bytes()))
}

/// Champs du registre parcellaire graphique sur 12,8 km : culture et contour de chaque parcelle, par carreaux de
/// 3,2 km (moins de 5 000 parcelles chacun). Facultatifs, hors manifeste.
fn parcelles(base: &Path, lat: f64, lon: f64, cancel: &AtomicBool) {
    if !crate::monde_stream::couvert_par_ign(lat, lon) {
        return;
    }
    let (ox, oy) = wgs84_to_lambert93(lat, lon);
    let (ox, oy) = (ox.round(), oy.round());
    let dir = base.join("parcelles");
    for j in -2..2 {
        for i in -2..2 {
            let dest = dir.join(format!("{i}_{j}.geojson"));
            if dest.exists() {
                continue;
            }
            let (x0, y0) = (ox + f64::from(i) * 3_200.0, oy + f64::from(j) * 3_200.0);
            let job = Job {
                url: format!(
                    "https://data.geopf.fr/wfs/ows?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES=RPG.LATEST:parcelles_graphiques&SRSNAME=EPSG:2154&outputFormat=application/json&count=5000&PROPERTYNAME=code_cultu,code_group,geom&BBOX={x0:.0},{y0:.0},{:.0},{:.0},EPSG:2154",
                    x0 + 3_200.0,
                    y0 + 3_200.0,
                ),
                dest,
                min_bytes: 32,
                exact_bytes: None,
            };
            let ecrit = fs::create_dir_all(&dir)
                .and_then(|()| {
                    fs::write(
                        dir.join("origine.txt"),
                        format!("origine_x={ox:.0}\norigine_y={oy:.0}\n"),
                    )
                })
                .and_then(|()| download(&job, cancel, |_| {}));
            if let Err(e) = ecrit {
                eprintln!("champs indisponibles : {e}");
                return;
            }
        }
    }
}

/// Tuiles par demi-côté : une requête ne rend pas plus de 5 000 objets.
fn parts_de_couche(couche: &str) -> i32 {
    if couche.ends_with(":haie") {
        3
    } else if couche.ends_with(":parcelle") {
        4
    } else if couche.ends_with(":troncon_de_route") {
        2
    } else {
        1
    }
}

/// Haies, murs, éoliennes, antennes, pylônes et lignes électriques de la BD TOPO autour du terrain (les quatre tuiles
/// centrales). Facultatif, hors du manifeste : un terrain déjà en cache les reçoit au lancement suivant.
fn reperes(base: &Path, lat: f64, lon: f64, cancel: &AtomicBool) {
    if !crate::monde_stream::couvert_par_ign(lat, lon) {
        return;
    }
    let (ox, oy) = wgs84_to_lambert93(lat, lon);
    let (ox, oy) = (ox.round(), oy.round());
    use fg_sim::fg_zone::cadastre;
    let jardins = (cadastre::DOSSIER, cadastre::COUCHE, cadastre::CHAMPS);
    use fg_sim::fg_zone::sols;
    let routes = (
        sols::DOSSIER_ROUTES,
        sols::COUCHE_ROUTES,
        sols::CHAMPS_ROUTES,
    );
    for (nom, couche, champs) in fg_sim::fg_zone::reperes::COUCHES
        .into_iter()
        .chain([jardins, routes])
    {
        let dir = base.join(nom);
        let parts = parts_de_couche(couche);
        let cote = ETENDUE_M / f64::from(parts);
        for j in -parts..parts {
            for i in -parts..parts {
                let dest = dir.join(format!("{i}_{j}.geojson"));
                if dest.exists() {
                    continue;
                }
                let (x0, y0) = (ox + f64::from(i) * cote, oy + f64::from(j) * cote);
                // La pagination demande un ordre : l'identifiant de l'objet.
                let tri = champs.split(',').next().unwrap_or("cleabs");
                let job = Job {
                    url: format!(
                        "https://data.geopf.fr/wfs/ows?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES={couche}&SRSNAME=EPSG:2154&outputFormat=application/json&count=5000&sortBy={tri}&PROPERTYNAME={champs}&BBOX={x0:.0},{y0:.0},{:.0},{:.0},EPSG:2154",
                        x0 + cote,
                        y0 + cote,
                    ),
                    dest,
                    min_bytes: 32,
                    exact_bytes: None,
                };
                let ecrit = fs::create_dir_all(&dir)
                    .and_then(|()| {
                        fs::write(
                            dir.join("origine.txt"),
                            format!("origine_x={ox:.0}\norigine_y={oy:.0}\n"),
                        )
                    })
                    .and_then(|()| download(&job, cancel, |_| {}));
                if let Err(e) = ecrit {
                    eprintln!("repères indisponibles ({nom}) : {e}");
                    return;
                }
            }
        }
    }
}

/// Interface historique du lancement direct. Le menu valide le terrain avant de préparer le vol.
pub fn ensure_site(ident: &str, lat: f64, lon: f64, progress: &dyn Fn(f32, &str)) -> PathBuf {
    let mnt = cache_dir(ident).join("mnt");
    if is_cached(ident) {
        let cancel = AtomicBool::new(false);
        photo_fine(&cache_dir(ident), lat, lon, &cancel);
        occupation_du_sol(&cache_dir(ident), lat, lon, &cancel);
        sols_fins(&cache_dir(ident), lat, lon, &cancel);
        reperes(&cache_dir(ident), lat, lon, &cancel);
        parcelles(&cache_dir(ident), lat, lon, &cancel);
        fiches_bati(&cache_dir(ident), lat, lon, &cancel);
    } else {
        progress(0.03, &format!("Téléchargement du terrain {ident}…"));
        if let Err(e) = install_site(
            ident,
            lat,
            lon,
            &AtomicBool::new(false),
            &SiteProgress::default(),
        ) {
            eprintln!("Téléchargement du terrain {ident} : {e}");
        }
    }
    mnt
}

/// Plafond par défaut du cache IGN, par site.
const MAX_CACHE_BYTES: u64 = 80 * 1024 * 1024 * 1024;

fn cache_quota() -> u64 {
    std::env::var("FG_CACHE_MAX_MIB")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|&v| v > 0)
        .and_then(|v| v.checked_mul(1024 * 1024))
        .unwrap_or(MAX_CACHE_BYTES)
}

#[derive(Clone, Debug)]
struct StreamJob {
    priority: u64,
    cancel: Arc<AtomicBool>,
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
                        if !j.cancel.load(Ordering::Relaxed)
                            && let Some(base) = j.dest.parent().and_then(Path::parent)
                            && let Ok(_lease) = pin_site(base)
                        {
                            let file = Job {
                                url: j.url,
                                dest: j.dest.clone(),
                                min_bytes: j.min_bytes,
                                exact_bytes: j.exact_bytes,
                            };
                            if let Err(e) = download(&file, &j.cancel, |_| {}) {
                                eprintln!("Streaming IGN {} : {e}", j.dest.display());
                            } else if est_fine(&j.dest) {
                                TUILES_FINES.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                        if let Ok(mut set) = s.in_flight.lock() {
                            set.remove(&j.dest);
                        }
                        done_since_gc += 1;
                        if check_quota && done_since_gc >= 32 {
                            done_since_gc = 0;
                            let _ = evict_cache_lru_if_needed(&cache_root(), cache_quota());
                        }
                    }
                }
            });
        }
        sched
    })
}

/// Monte à chaque photo fine ou carte d'occupation arrivée en vol : la fenêtre nette sous la caméra se recompose.
pub static TUILES_FINES: AtomicUsize = AtomicUsize::new(0);

fn est_fine(dest: &Path) -> bool {
    dest.parent()
        .and_then(Path::file_name)
        .is_some_and(|d| d == "ortho-detail" || d == crate::occupation::DOSSIER)
}

/// Carrés de 1 280 m dont il faut la photo fine et l'occupation du sol : les neuf autour du planeur (il peut spiraler sur
/// place) et celui qu'il vise.
fn cellules_fines(pos: (f64, f64), vise: (f64, f64)) -> Vec<(i32, i32)> {
    let case = |v: f64| (v / ETENDUE_5M).floor() as i32;
    let (cx, cy) = (case(pos.0), case(pos.1));
    let mut out: Vec<(i32, i32)> = (-1..=1)
        .flat_map(|j| (-1..=1).map(move |i| (cx + i, cy + j)))
        .collect();
    let devant = (case(vise.0), case(vise.1));
    if !out.contains(&devant) {
        out.push(devant);
    }
    out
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
    lease: Option<&SiteLease>,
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
    let cancel = lease
        .map(|lease| Arc::clone(lease.cancellation()))
        .unwrap_or_default();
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
                    cancel: Arc::clone(&cancel),
                    url,
                    dest,
                    min_bytes: BIL_BYTES,
                    exact_bytes: Some(BIL_BYTES),
                });
            }
        }
    }
    let cosia = base.join(crate::occupation::DOSSIER);
    for (ix, iy) in cellules_fines((dx_m, dy_m), (look_x, look_y)) {
        let x0 = ox + ix as f64 * ETENDUE_5M;
        let y0 = oy + iy as f64 * ETENDUE_5M;
        let tx_m = (ix as f64 + 0.5) * ETENDUE_5M;
        let ty_m = (iy as f64 + 0.5) * ETENDUE_5M;
        let priorite = tile_priority(dx_m, dy_m, vx, vy, tx_m, ty_m);
        let sol = cosia.join(format!("{ix}_{iy}.png"));
        if cosia.is_dir() && !sol.is_file() {
            new_jobs.push(StreamJob {
                priority: priorite + 200,
                cancel: Arc::clone(&cancel),
                url: url_occupation(x0, y0),
                dest: sol,
                min_bytes: 256,
                exact_bytes: None,
            });
        }
        let det = ortho_detail_dir.join(format!("{ix}_{iy}.jpg"));
        if ortho_detail_dir.is_dir() && !det.is_file() {
            let url = format!(
                "https://data.geopf.fr/wms-r/wms?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap&LAYERS=ORTHOIMAGERY.ORTHOPHOTOS&STYLES=&CRS=EPSG:2154&BBOX={x0:.1},{y0:.1},{:.1},{:.1}&WIDTH=2560&HEIGHT=2560&FORMAT=image/jpeg",
                x0 + ETENDUE_5M,
                y0 + ETENDUE_5M,
            );
            new_jobs.push(StreamJob {
                priority: priorite + 250,
                cancel: Arc::clone(&cancel),
                url,
                dest: det,
                min_bytes: 4096,
                exact_bytes: None,
            });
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
            cancel: Arc::clone(&cancel),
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
                for job in q.drain(0..drop) {
                    set.remove(&job.dest);
                }
            }
        }
    }
    if added {
        s.cond.notify_all();
    }
}

#[allow(dead_code)] // remplacée par prefetch_ahead ; gardée pour les outils
pub fn prefetch_around(base_mnt_dir: &Path, dx_m: f64, dy_m: f64, origin_l93: (f64, f64)) {
    prefetch_ahead(base_mnt_dir, dx_m, dy_m, 1.0, 0.0, origin_l93, None);
}

/// Télécharge (ou réutilise depuis `data/cache/globe_france_ortho.jpg`) une vue satellite IGN
/// couvrant la France entière pour texturer le Globe 3D.
pub fn ensure_france_globe_ortho() -> Option<PathBuf> {
    let dest = cache_root().join("globe_france_ortho.jpg");
    if let Some(parent) = dest.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let url = "https://data.geopf.fr/wms-r/wms?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap&LAYERS=ORTHOIMAGERY.ORTHOPHOTOS&STYLES=&CRS=EPSG:4326&BBOX=41.2,-5.5,51.3,9.8&WIDTH=2048&HEIGHT=1536&FORMAT=image/jpeg";
    let job = Job {
        url: url.into(),
        dest: dest.clone(),
        min_bytes: 20_000,
        exact_bytes: None,
    };
    if download(&job, &AtomicBool::new(false), |_| {}).is_ok() {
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
        if e.file_type().is_ok_and(|ty| ty.is_dir()) {
            sum += dir_size_bytes(&path);
        } else if let Ok(m) = e.metadata() {
            sum += m.len();
        }
    }
    sum
}

/// Calcule la taille totale occupée par le cache IGN (`data/cache/`) en octets.
pub fn total_cache_bytes() -> u64 {
    dir_size_bytes(&cache_root())
}

/// Évince les sites les moins récemment utilisés. Les fichiers d'origine et les verrous restent en place.
pub fn evict_cache_lru_if_needed(dir: &Path, max_bytes: u64) -> usize {
    let mut total = dir_size_bytes(dir);
    if total <= max_bytes {
        return 0;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    let mut sites: Vec<_> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|ty| ty.is_dir()))
        .map(|entry| {
            let last = entry
                .path()
                .join(ACCESS)
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(std::time::UNIX_EPOCH);
            (last, entry.path())
        })
        .collect();
    sites.sort();
    let target = max_bytes.saturating_mul(85) / 100;
    let mut removed = 0;
    for (last, base) in sites {
        if total <= target {
            break;
        }
        let Ok(lock) = telechargement::lock_file(&base.join(SITE_LOCK)) else {
            continue;
        };
        if lock.try_lock().is_err()
            || base
                .join(ACCESS)
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(std::time::UNIX_EPOCH)
                != last
        {
            continue;
        }
        for layer in LAYERS {
            if let Ok(files) = fs::read_dir(base.join(layer)) {
                for file in files.flatten() {
                    let path = file.path();
                    let tile = path.extension().and_then(|s| s.to_str());
                    let is_tile = matches!(tile, Some("bil" | "jpg" | "geojson" | "part" | "etag"));
                    if is_tile
                        && let Ok(meta) = file.metadata()
                        && meta.is_file()
                        && fs::remove_file(path).is_ok()
                    {
                        total = total.saturating_sub(meta.len());
                        removed += 1;
                    }
                }
            }
        }
        let _ = fs::remove_file(base.join(READY));
    }
    removed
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
            let _ = evict_cache_lru_if_needed(&cache_root(), cache_quota());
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
    fn les_pages_d_une_couche_se_recollent_et_une_page_seule_est_dite_tronquee() {
        let page = |n: usize| {
            serde_json::json!({ "type": "FeatureCollection", "numberMatched": 5, "numberReturned": n,
                "features": vec![serde_json::json!({}); n] })
        };
        assert!(tronquee(&page(3)) && !tronquee(&page(5)));
        let mut tout = None;
        ajouter_page(&mut tout, page(3));
        ajouter_page(&mut tout, page(2));
        let tout = tout.unwrap();
        assert_eq!(tout["features"].as_array().map(Vec::len), Some(5));
        assert!(!tronquee(&tout));
    }

    #[test]
    fn la_photo_fine_entoure_le_planeur_et_le_point_vise() {
        let c = cellules_fines((-4_565.0, -3_570.0), (-4_565.0, -1_070.0));
        assert_eq!(c.len(), 10);
        assert!(c.contains(&(-4, -3)) && c.contains(&(-5, -4)) && c.contains(&(-4, -1)));
        assert_eq!(cellules_fines((10.0, 10.0), (10.0, 10.0)).len(), 9);
        assert!(est_fine(Path::new("/x/ortho-detail/1_2.jpg")));
        assert!(!est_fine(Path::new("/x/ortho/1_2.jpg")));
    }

    #[test]
    fn un_fichier_repris_est_reinscrit_au_manifeste() {
        let base = std::env::temp_dir().join(format!("fg-manifeste-{}", std::process::id()));
        fs::create_dir_all(base.join("bati")).unwrap();
        fs::write(base.join("bati/0_0.geojson"), "neuf et plus long").unwrap();
        fs::write(
            base.join(READY),
            "mnt/0_0.bil\t12\t34\nbati/0_0.geojson\t1\t2\n",
        )
        .unwrap();
        retamponner(&base, &["bati/0_0.geojson".to_string()]).unwrap();
        let (taille, date) = stamp(&base.join("bati/0_0.geojson")).unwrap();
        assert_eq!(
            fs::read_to_string(base.join(READY)).unwrap(),
            format!("mnt/0_0.bil\t12\t34\nbati/0_0.geojson\t{taille}\t{date}\n")
        );
        fs::remove_dir_all(&base).unwrap();
    }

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
    fn le_cache_partiel_ou_altere_ne_passe_pas_pour_un_terrain_pret() {
        let dir = crate::telechargement::test_dir("cache-incomplet");
        let (origins, jobs) = site_plan(&dir, 45.65420, 4.91361);
        assert_eq!(origins.len() + jobs.len(), 103);
        for layer in ["mnt", "ortho"] {
            fs::create_dir_all(dir.join(layer)).unwrap();
        }
        fs::write(dir.join("mnt/0_0.bil"), b"faux").unwrap();
        fs::write(dir.join("ortho/0_0.jpg"), b"faux").unwrap();
        assert!(!ready(&dir));
        let corrupt = jobs
            .iter()
            .find(|job| job.dest.ends_with("mnt/0_0.bil"))
            .unwrap();
        assert!(!valid_file(&corrupt.dest, corrupt));
        fs::write(&corrupt.dest, vec![0xff; BIL_BYTES as usize]).unwrap();
        assert!(!valid_file(&corrupt.dest, corrupt));

        let mut manifest = String::new();
        for path in origins
            .iter()
            .map(|(p, _)| p)
            .chain(jobs.iter().map(|job| &job.dest))
        {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"contenu deja valide").unwrap();
            let (len, modified) = stamp(path).unwrap();
            let name = path
                .strip_prefix(&dir)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            manifest.push_str(&format!("{name}\t{len}\t{modified}\n"));
        }
        fs::write(dir.join(READY), manifest).unwrap();
        assert!(ready(&dir));
        fs::write(&corrupt.dest, b"tronque").unwrap();
        assert!(!ready(&dir));
    }

    #[test]
    fn eviction_preserve_un_site_actif_et_suit_les_acces() {
        let dir = crate::telechargement::test_dir("cache-lru");
        assert!(
            tile_priority(0.0, 0.0, 0.0, 30.0, 0.0, 2600.0)
                > tile_priority(0.0, 0.0, 0.0, 30.0, 0.0, -2600.0)
        );
        for (site, age) in [("ancien", 10), ("actif", 5), ("recent", 20)] {
            let base = dir.join(site);
            fs::create_dir_all(base.join("mnt")).unwrap();
            fs::write(base.join("mnt/0_0.bil"), vec![0; 256]).unwrap();
            fs::write(base.join("mnt/origine.txt"), b"origine").unwrap();
            telechargement::lock_file(&base.join(ACCESS))
                .unwrap()
                .set_modified(
                    std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(age),
                )
                .unwrap();
        }
        let _lease = pin_site(&dir.join("actif")).unwrap();
        assert_eq!(evict_cache_lru_if_needed(&dir, 660), 1);
        assert!(!dir.join("ancien/mnt/0_0.bil").is_file());
        assert!(dir.join("recent/mnt/0_0.bil").is_file());
        assert_eq!(evict_cache_lru_if_needed(&dir, 260), 1);
        assert!(dir.join("actif/mnt/0_0.bil").is_file());
        assert!(dir.join("recent/mnt/origine.txt").is_file());
    }
}
