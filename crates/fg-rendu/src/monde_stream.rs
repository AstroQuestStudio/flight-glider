//! Terrains hors de France : fabrique, dans le même cache et au même format que l'IGN (`mnt/*.bil`, `ortho/*.jpg`,
//! `origine.txt`), une zone d'environ 45 × 45 km autour de n'importe quel point du globe. Le reste du simulateur
//! (physique, rendu, photos) lit ces fichiers sans savoir d'où ils viennent.
//!
//! Sources :
//! - altitude : « Terrain Tiles » (AWS Open Data, format terrarium), <https://registry.opendata.aws/terrain-tiles/> ;
//!   données d'origine : SRTM, GMTED2010, ETOPO1 et modèles nationaux (mentions à conserver) ;
//! - imagerie : Sentinel-2 cloudless **2016** d'EOX (<https://s2maps.eu>), licence CC BY 4.0, contient des données
//!   Copernicus Sentinel modifiées. Les millésimes suivants sont en CC BY-NC-SA : ne pas les substituer ;
//! - à défaut d'imagerie : habillage procédural du relief (`fg_zone::monde::couleur_repli`), ce n'est pas une photo.

use std::collections::HashMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use fg_sim::fg_zone::monde::{
    Aplanissement, PisteLocale, Repere, TUILE_PX, altitude_terrarium, bilineaire, couleur_repli,
    tuiles_couvrantes, zoom_pour,
};

use crate::ign_stream::SiteProgress;
use crate::menu_map::{CONTOUR, Ring, parse_rings};
use crate::telechargement;

const MAILLE_M: f64 = 25.0;
const CELLULES: usize = 256;
const ETENDUE_M: f64 = MAILLE_M * CELLULES as f64;
/// Tuiles de part et d'autre de l'origine : 7 × 7 de 6,4 km.
const RAYON: i32 = 3;
const ORTHO_PX: usize = 1024;
/// Fichiers décrits par le manifeste d'un terrain mondial : 2 `origine.txt`, 49 reliefs, 49 photos.
pub const FICHIERS: usize = 2 + 2 * ((2 * RAYON + 1) * (2 * RAYON + 1)) as usize;
/// Présent quand les photos sont l'habillage de repli : une nouvelle tentative d'imagerie est faite au prochain vol.
const REPLI: &str = ".imagerie-repli";

fn anneaux() -> &'static [Ring] {
    static A: OnceLock<Vec<Ring>> = OnceLock::new();
    A.get_or_init(|| parse_rings(CONTOUR))
}

fn dans_anneau(lon: f64, lat: f64, pts: &[(f64, f64)]) -> bool {
    let mut dedans = false;
    let mut j = pts.len().saturating_sub(1);
    for i in 0..pts.len() {
        let (xi, yi) = pts[i];
        let (xj, yj) = pts[j];
        if (yi > lat) != (yj > lat) && lon < (xj - xi) * (lat - yi) / (yj - yi) + xi {
            dedans = !dedans;
        }
        j = i;
    }
    dedans
}

/// Le point est couvert par les données de l'IGN (France métropolitaine et Corse) : dans le contour simplifié, ou à
/// moins de 12 km d'un aérodrome français (côtes et petites îles que le contour rogne).
pub fn couvert_par_ign(lat: f64, lon: f64) -> bool {
    // La réponse parcourt toute la base des aérodromes (1,8 ms mesurée) et un même site est redemandé à chaque point
    // converti par `local_site` : la dernière est gardée.
    static DERNIERE: Mutex<Option<((u64, u64), bool)>> = Mutex::new(None);
    let cle = (lat.to_bits(), lon.to_bits());
    let mut derniere = DERNIERE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((c, r)) = *derniere
        && c == cle
    {
        return r;
    }
    let r = chercher_couverture(lat, lon);
    *derniere = Some((cle, r));
    r
}

fn chercher_couverture(lat: f64, lon: f64) -> bool {
    if !crate::ui::monde::en_france(lat, lon) {
        return false;
    }
    // Un terrain étranger posé sur la frontière (Genève) reste mondial : l'IGN s'arrête au milieu de son paysage.
    if crate::ui::monde::base()
        .liste
        .iter()
        .any(|a| a.pays != "FR" && crate::ui::monde::distance_km(lat, lon, a.lat, a.lon) < 1.0)
    {
        return false;
    }
    if anneaux().iter().any(|a| dans_anneau(lon, lat, &a.pts)) {
        return true;
    }
    crate::ui::monde::base()
        .liste
        .iter()
        .filter(|a| a.pays == "FR")
        .any(|a| crate::ui::monde::distance_km(lat, lon, a.lat, a.lon) < 12.0)
}

/// Position locale (x est, y nord, m) du point (lat, lon) dans le repère d'un site : Lambert-93 en France, projection
/// azimutale équidistante ailleurs.
pub fn local_site(site: (f64, f64), lat: f64, lon: f64) -> (f64, f64) {
    if couvert_par_ign(site.0, site.1) {
        let (ox, oy) = crate::ign_stream::wgs84_to_lambert93(site.0, site.1);
        let (x, y) = crate::ign_stream::wgs84_to_lambert93(lat, lon);
        (x - ox.round(), y - oy.round())
    } else {
        Repere::new(site.0, site.1).vers_local(lat, lon)
    }
}

fn pistes_locales(ident: &str, repere: &Repere) -> Vec<PisteLocale> {
    let pistes: Vec<PisteLocale> = crate::airfield_view::parse_runways(ident)
        .iter()
        .map(|r| PisteLocale {
            a: repere.vers_local(r.le_lat, r.le_lon),
            b: repere.vers_local(r.he_lat, r.he_lon),
            largeur: r.width_m.clamp(18.0, 60.0),
        })
        .collect();
    if pistes.is_empty() {
        // La piste par défaut du simulateur : 18/36 de 900 m centrée sur l'origine.
        vec![PisteLocale {
            a: (0.0, -450.0),
            b: (0.0, 450.0),
            largeur: 30.0,
        }]
    } else {
        pistes
    }
}

fn url_altitude(z: u8, x: u32, y: u32) -> String {
    format!("https://s3.amazonaws.com/elevation-tiles-prod/terrarium/{z}/{x}/{y}.png")
}

fn url_image(z: u8, x: u32, y: u32) -> String {
    format!("https://tiles.maps.eox.at/wmts/1.0.0/s2cloudless_3857/default/g/{z}/{y}/{x}.jpg")
}

fn chemin_source(dossier: &Path, genre: &str, z: u8, x: u32, y: u32, ext: &str) -> PathBuf {
    dossier.join(format!("{genre}_{z}_{x}_{y}.{ext}"))
}

fn image_valide(chemin: &Path) -> bool {
    fs::read(chemin)
        .ok()
        .and_then(|b| image::load_from_memory(&b).ok())
        .is_some_and(|i| i.width() == TUILE_PX as u32 && i.height() == TUILE_PX as u32)
}

/// Télécharge les tuiles sources (quatre à la fois) ; les fichiers déjà valides sont gardés.
fn telecharger(
    travaux: &[(String, PathBuf)],
    cancel: &AtomicBool,
    progress: &SiteProgress,
) -> io::Result<()> {
    let suivant = AtomicUsize::new(0);
    let echec = std::sync::Mutex::new(None);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                while !cancel.load(Ordering::Relaxed) && echec.lock().unwrap().is_none() {
                    let Some((url, dest)) = travaux.get(suivant.fetch_add(1, Ordering::Relaxed))
                    else {
                        break;
                    };
                    match telechargement::fetch(url, dest, cancel, image_valide, |n| {
                        progress.bytes.fetch_add(n, Ordering::Relaxed);
                    }) {
                        Ok(()) => {
                            progress.done.fetch_add(1, Ordering::Relaxed);
                        }
                        Err(e) => {
                            echec.lock().unwrap().get_or_insert(e);
                        }
                    }
                }
            });
        }
    });
    telechargement::check_cancel(cancel)?;
    match echec.into_inner().unwrap() {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

type Mosaique<T> = HashMap<(u32, u32), Vec<T>>;

fn lire_altitudes(chemins: &[((u32, u32), PathBuf)]) -> io::Result<Mosaique<f32>> {
    chemins
        .iter()
        .map(|(cle, p)| {
            let img = image::load_from_memory(&fs::read(p)?)
                .map_err(io::Error::other)?
                .to_rgb8();
            Ok((
                *cle,
                img.pixels()
                    .map(|px| altitude_terrarium(px[0], px[1], px[2]))
                    .collect(),
            ))
        })
        .collect()
}

fn lire_images(chemins: &[((u32, u32), PathBuf)]) -> io::Result<Mosaique<[u8; 3]>> {
    chemins
        .iter()
        .map(|(cle, p)| {
            let img = image::load_from_memory(&fs::read(p)?)
                .map_err(io::Error::other)?
                .to_rgb8();
            Ok((*cle, img.pixels().map(|px| px.0).collect()))
        })
        .collect()
}

/// Valeurs d'une grille `(n+1)²` interpolées bilinéairement ; `u`, `v` dans [0, 1], `v` vers le nord.
fn interp<const N: usize>(grille: &[[f64; N]], n: usize, u: f64, v: f64) -> [f64; N] {
    let (x, y) = (u * n as f64, v * n as f64);
    let (i, j) = ((x as usize).min(n - 1), (y as usize).min(n - 1));
    let (fx, fy) = (x - i as f64, y - j as f64);
    let g = |i: usize, j: usize| grille[j * (n + 1) + i];
    let (a, b, c, d) = (g(i, j), g(i + 1, j), g(i, j + 1), g(i + 1, j + 1));
    std::array::from_fn(|k| {
        let bas = a[k] + (b[k] - a[k]) * fx;
        bas + (c[k] + (d[k] - c[k]) * fx - bas) * fy
    })
}

fn photo(
    repere: &Repere,
    ix: i32,
    iy: i32,
    relief: &[f32],
    images: Option<(u8, &Mosaique<[u8; 3]>)>,
) -> Vec<u8> {
    const G: usize = 32;
    let (x0, y0) = (f64::from(ix) * ETENDUE_M, f64::from(iy) * ETENDUE_M);
    // La projection est évaluée sur une grille de 200 m puis interpolée : l'écart reste très inférieur au pixel.
    let geo: Vec<[f64; 2]> = (0..=G)
        .flat_map(|j| (0..=G).map(move |i| (i, j)))
        .map(|(i, j)| {
            let (la, lo) = repere.vers_geo(
                x0 + ETENDUE_M * i as f64 / G as f64,
                y0 + ETENDUE_M * j as f64 / G as f64,
            );
            // Longitude relative au site : continue à l'antiméridien.
            [la, (lo - repere.lon0 + 540.0).rem_euclid(360.0) - 180.0]
        })
        .collect();
    let n = CELLULES + 1;
    let alt = |i: usize, j: usize| f64::from(relief[j * n + i]);
    let mut rgb = vec![0u8; ORTHO_PX * ORTHO_PX * 3];
    for row in 0..ORTHO_PX {
        let v = 1.0 - (row as f64 + 0.5) / ORTHO_PX as f64;
        for col in 0..ORTHO_PX {
            let u = (col as f64 + 0.5) / ORTHO_PX as f64;
            let couleur = match images {
                Some((z, m)) => {
                    let [lat, dlon] = interp(&geo, G, u, v);
                    bilineaire(lat, repere.lon0 + dlon, z, |tx, ty, i, j| {
                        m.get(&(tx, ty)).map(|t| t[j * TUILE_PX + i].map(f32::from))
                    })
                    .map(|c| c.map(|v| v.round() as u8))
                }
                None => None,
            };
            let couleur = couleur.unwrap_or_else(|| {
                let (fx, fy) = (u * CELLULES as f64, v * CELLULES as f64);
                let (i, j) = (
                    (fx as usize).min(CELLULES - 1),
                    (fy as usize).min(CELLULES - 1),
                );
                let (tx, ty) = (fx - i as f64, fy - j as f64);
                let bas = alt(i, j) + (alt(i + 1, j) - alt(i, j)) * tx;
                let haut = alt(i, j + 1) + (alt(i + 1, j + 1) - alt(i, j + 1)) * tx;
                let h = bas + (haut - bas) * ty;
                let gx = (alt(i + 1, j) - alt(i, j)) / MAILLE_M;
                let gy = (alt(i, j + 1) - alt(i, j)) / MAILLE_M;
                couleur_repli(
                    h,
                    gx.hypot(gy),
                    repere.lat0,
                    x0 + u * ETENDUE_M,
                    y0 + v * ETENDUE_M,
                )
            });
            rgb[(row * ORTHO_PX + col) * 3..][..3].copy_from_slice(&couleur);
        }
    }
    rgb
}

fn origine_txt(repere: &Repere) -> String {
    format!(
        "origine_x=0\norigine_y=0\nmaille={MAILLE_M:.0}\ncellules={CELLULES}\nprojection=aeqd\nlat0={:.6}\nlon0={:.6}\n",
        repere.lat0, repere.lon0
    )
}

/// Installe (ou complète) le terrain mondial dans `base`. `pret` indique que le manifeste est déjà valide.
/// Rend la liste des fichiers du manifeste, ou `None` si rien n'est à refaire.
pub fn installer(
    ident: &str,
    base: &Path,
    lat: f64,
    lon: f64,
    pret: bool,
    cancel: &AtomicBool,
    progress: &SiteProgress,
) -> io::Result<Option<Vec<PathBuf>>> {
    let repli_precedent = base.join(REPLI).is_file();
    let repere = Repere::new(lat, lon);
    if pret && !repli_precedent {
        return Ok(None);
    }
    let cote = (f64::from(RAYON) + 1.0) * ETENDUE_M;
    let (bas, haut) = (-f64::from(RAYON) * ETENDUE_M, cote);
    let sources = base.join("sources");
    let z_alt = zoom_pour(lat, 30.0, 7, 13);
    let z_img = zoom_pour(lat, 16.0, 8, 14);
    let tuiles_img = tuiles_couvrantes(&repere, bas, bas, haut, haut, z_img);

    // Une première tuile d'image sert d'essai : si la source est injoignable, on habille le relief sans attendre 150 échecs.
    let imagerie = tuiles_img.first().is_some_and(|&(x, y)| {
        telechargement::fetch(
            &url_image(z_img, x, y),
            &chemin_source(&sources, "s", z_img, x, y, "jpg"),
            cancel,
            image_valide,
            |_| {},
        )
        .is_ok()
    });
    telechargement::check_cancel(cancel)?;
    if pret && !imagerie {
        return Ok(None);
    }

    let alt_fichiers: Vec<((u32, u32), PathBuf)> =
        tuiles_couvrantes(&repere, bas, bas, haut, haut, z_alt)
            .into_iter()
            .map(|(x, y)| ((x, y), chemin_source(&sources, "a", z_alt, x, y, "png")))
            .collect();
    let img_fichiers: Vec<((u32, u32), PathBuf)> = if imagerie {
        tuiles_img
            .iter()
            .map(|&(x, y)| ((x, y), chemin_source(&sources, "s", z_img, x, y, "jpg")))
            .collect()
    } else {
        Vec::new()
    };
    let travaux: Vec<(String, PathBuf)> = alt_fichiers
        .iter()
        .map(|((x, y), p)| (url_altitude(z_alt, *x, *y), p.clone()))
        .chain(
            img_fichiers
                .iter()
                .map(|((x, y), p)| (url_image(z_img, *x, *y), p.clone())),
        )
        .collect();
    let cases: Vec<(i32, i32)> = (-RAYON..=RAYON)
        .flat_map(|iy| (-RAYON..=RAYON).map(move |ix| (ix, iy)))
        .collect();
    progress
        .total
        .store(travaux.len() + cases.len(), Ordering::Relaxed);
    telecharger(&travaux, cancel, progress)?;

    let altitudes = lire_altitudes(&alt_fichiers)?;
    let naturel = |x: f64, y: f64| -> f64 {
        let (la, lo) = repere.vers_geo(x, y);
        bilineaire(la, lo, z_alt, |tx, ty, i, j| {
            altitudes.get(&(tx, ty)).map(|t| [t[j * TUILE_PX + i]])
        })
        .map_or(0.0, |v| f64::from(v[0]))
    };
    let aplani = Aplanissement::new(&pistes_locales(ident, &repere), naturel);
    let images = if imagerie {
        Some(lire_images(&img_fichiers)?)
    } else {
        None
    };

    let origine = origine_txt(&repere);
    let mut fichiers = Vec::with_capacity(FICHIERS);
    for couche in ["mnt", "ortho"] {
        fs::create_dir_all(base.join(couche))?;
        let p = base.join(couche).join("origine.txt");
        telechargement::write_atomic(&p, |f| f.write_all(origine.as_bytes()))?;
        fichiers.push(p);
    }

    let suivant = AtomicUsize::new(0);
    let produits = std::sync::Mutex::new(Vec::new());
    let echec = std::sync::Mutex::new(None);
    let fils = std::thread::available_parallelism().map_or(2, |n| n.get().clamp(1, 8));
    std::thread::scope(|s| {
        for _ in 0..fils {
            s.spawn(|| {
                while !cancel.load(Ordering::Relaxed) && echec.lock().unwrap().is_none() {
                    let Some(&(ix, iy)) = cases.get(suivant.fetch_add(1, Ordering::Relaxed)) else {
                        break;
                    };
                    let resultat = (|| -> io::Result<[PathBuf; 2]> {
                        let n = CELLULES + 1;
                        let mut relief = vec![0.0f32; n * n];
                        for j in 0..n {
                            for i in 0..n {
                                let x = f64::from(ix) * ETENDUE_M + i as f64 * MAILLE_M;
                                let y = f64::from(iy) * ETENDUE_M + j as f64 * MAILLE_M;
                                // La mer reste à la cote zéro : la bathymétrie n'est pas un sol sur lequel voler.
                                relief[j * n + i] =
                                    aplani.appliquer(x, y, naturel(x, y).max(0.0)) as f32;
                            }
                        }
                        // BIL : première ligne au nord.
                        let mut octets = Vec::with_capacity(n * n * 4);
                        for j in (0..n).rev() {
                            for v in &relief[j * n..(j + 1) * n] {
                                octets.extend_from_slice(&v.to_le_bytes());
                            }
                        }
                        let bil = base.join("mnt").join(format!("{ix}_{iy}.bil"));
                        telechargement::write_atomic(&bil, |f| f.write_all(&octets))?;
                        let rgb = photo(
                            &repere,
                            ix,
                            iy,
                            &relief,
                            images.as_ref().map(|m| (z_img, m)),
                        );
                        let mut jpg = Vec::new();
                        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 88)
                            .encode(
                                &rgb,
                                ORTHO_PX as u32,
                                ORTHO_PX as u32,
                                image::ExtendedColorType::Rgb8,
                            )
                            .map_err(io::Error::other)?;
                        let photo = base.join("ortho").join(format!("{ix}_{iy}.jpg"));
                        telechargement::write_atomic(&photo, |f| f.write_all(&jpg))?;
                        Ok([bil, photo])
                    })();
                    match resultat {
                        Ok(p) => {
                            produits.lock().unwrap().extend(p);
                            progress.done.fetch_add(1, Ordering::Relaxed);
                        }
                        Err(e) => {
                            echec.lock().unwrap().get_or_insert(e);
                        }
                    }
                }
            });
        }
    });
    telechargement::check_cancel(cancel)?;
    if let Some(e) = echec.into_inner().unwrap() {
        return Err(e);
    }
    fichiers.extend(produits.into_inner().unwrap());
    if imagerie {
        let _ = fs::remove_file(base.join(REPLI));
    } else {
        eprintln!(
            "terrain {ident} : imagerie injoignable, relief habillé par défaut (nouvel essai au prochain vol)"
        );
        fs::write(base.join(REPLI), b"")?;
    }
    let _ = fs::remove_dir_all(sources);
    Ok(Some(fichiers))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_france_reste_a_l_ign_et_le_reste_du_monde_non() {
        for (lat, lon) in [(45.654, 4.909), (44.06, 6.0), (41.92, 8.80), (43.55, 6.95)] {
            assert!(couvert_par_ign(lat, lon), "{lat} {lon}");
        }
        // Genève, Turin, Douvres, Namibie.
        for (lat, lon) in [
            (46.238, 6.109),
            (45.2, 7.65),
            (51.13, 1.31),
            (-22.48, 17.47),
        ] {
            assert!(!couvert_par_ign(lat, lon), "{lat} {lon}");
        }
    }

    #[test]
    fn les_pistes_du_monde_sont_connues() {
        let r = Repere::new(46.2381, 6.1090);
        let p = pistes_locales("LSGG", &r);
        assert!(!p.is_empty());
        let l = (p[0].b.0 - p[0].a.0).hypot(p[0].b.1 - p[0].a.1);
        assert!((3_500.0..4_300.0).contains(&l), "{l}");
        assert_eq!(pistes_locales("ZZZZ-inconnu", &r).len(), 1);
    }

    /// Essai de bout en bout : les tuiles d'altitude doivent déjà être dans `$FG_ESSAI_MONDE/sources`
    /// (`cargo test -p fg-rendu -- --ignored`), aucune connexion n'est alors nécessaire pour le relief.
    #[test]
    #[ignore = "demande des tuiles ou le réseau"]
    fn installation_reelle() {
        let base = PathBuf::from(std::env::var("FG_ESSAI_MONDE").expect("FG_ESSAI_MONDE"));
        let lat: f64 = std::env::var("FG_ESSAI_LAT").unwrap().parse().unwrap();
        let lon: f64 = std::env::var("FG_ESSAI_LON").unwrap().parse().unwrap();
        let ident = std::env::var("FG_ESSAI_IDENT").unwrap();
        let t = std::time::Instant::now();
        let f = installer(
            &ident,
            &base,
            lat,
            lon,
            false,
            &AtomicBool::new(false),
            &SiteProgress::default(),
        )
        .unwrap()
        .unwrap();
        eprintln!("{} fichiers en {:?}", f.len(), t.elapsed());
        assert_eq!(f.len(), FICHIERS);
        let (m, info) =
            fg_sim::fg_zone::real::load_mosaic(&base.join("mnt"), 200.0).expect("relief lisible");
        use fg_sim::fg_base::Ground;
        eprintln!(
            "altitudes {:.0} à {:.0} m, au terrain {:.0} m",
            info.min_h,
            info.max_h,
            m.height(0.0, 0.0)
        );
    }
}
