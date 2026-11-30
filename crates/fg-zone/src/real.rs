//! Relief réel : tuiles d'altitude téléchargées sur la Géoplateforme de l'IGN (RGE ALTI®, Licence Ouverte), lues au
//! format BIL 32 bits et rangées dans une [`Mosaic`] en **repère local** (x est, y nord, origine = point de référence,
//! par exemple l'aérodrome).
//!
//! Disposition du dossier de données (produit par `tools/telecharger-mnt.ps1`) :
//! - `origine.txt` : lignes `cle=valeur` : `origine_x`, `origine_y` (Lambert-93 du repère local, m), `maille` (m),
//!   `cellules` (cellules par tuile) ;
//! - `<ix>_<iy>.bil` : tuile (ix, iy), de `cellules + 1` nœuds de côté, f32 petit-boutiste, première ligne au nord.
//!   Le nœud (i, j) de la tuile est à `(ix × étendue + i × maille, iy × étendue + j × maille)` dans le repère local.

use std::path::Path;
use std::sync::Arc;

use fg_base::Ground;

use crate::tile::{HeightTile, Mosaic};

/// Sol plat de repli, hors de la zone couverte.
pub struct FlatGround(pub f64);

impl Ground for FlatGround {
    fn height(&self, _x: f64, _y: f64) -> f64 {
        self.0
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

/// Charge toutes les tuiles du dossier. Hors couverture, le sol est plat à l'altitude de repli `fallback_h`.
pub fn load_mosaic(dir: &Path, fallback_h: f64) -> Result<(Mosaic, RealInfo), String> {
    let meta = std::fs::read_to_string(dir.join("origine.txt"))
        .map_err(|e| format!("{} : {e}", dir.join("origine.txt").display()))?;
    let origin_l93 = (parse_kv(&meta, "origine_x")?, parse_kv(&meta, "origine_y")?);
    let cell = parse_kv(&meta, "maille")?;
    let tile_cells = parse_kv(&meta, "cellules")? as usize;
    if cell <= 0.0 || tile_cells == 0 {
        return Err("origine.txt : maille ou nombre de cellules invalide".into());
    }
    let n = tile_cells + 1;
    let span = tile_cells as f64 * cell;
    let mut mosaic = Mosaic::new(tile_cells, cell, Arc::new(FlatGround(fallback_h)));
    let (mut count, mut min_h, mut max_h) = (0usize, f64::MAX, f64::MIN);
    let (mut lo, mut hi) = ((i64::MAX, i64::MAX), (i64::MIN, i64::MIN));
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{} : {e}", dir.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("bil") {
            continue;
        }
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let Some((sx, sy)) = stem.split_once('_') else {
            continue;
        };
        let (Ok(ix), Ok(iy)) = (sx.parse::<i64>(), sy.parse::<i64>()) else {
            continue;
        };
        let bytes = std::fs::read(&path).map_err(|e| format!("{} : {e}", path.display()))?;
        let h = decode_bil(&bytes, n).map_err(|e| format!("{} : {e}", path.display()))?;
        for v in &h {
            min_h = min_h.min(*v);
            max_h = max_h.max(*v);
        }
        let origin = (ix as f64 * span, iy as f64 * span);
        mosaic.insert(
            ix,
            iy,
            HeightTile::from_heights(&h, origin, cell, n, n, 0.1),
        );
        lo = (lo.0.min(ix), lo.1.min(iy));
        hi = (hi.0.max(ix), hi.1.max(iy));
        count += 1;
    }
    if count == 0 {
        return Err(format!("aucune tuile .bil dans {}", dir.display()));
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
