//! Photos aériennes (BD ORTHO de l'IGN) : décodées en mémoire, rangées par tuile de 6,4 km, puis rééchantillonnées en
//! une texture par morceau de terrain (bilinéaire). Hors couverture, le pixel prend la couleur procédurale de repli.
//!
//! Disposition du dossier (produit par `tools/telecharger-ortho.ps1`) : `origine.txt` (même format que le relief) et
//! `<ix>_<iy>.jpg`, première ligne au nord, tuile (ix, iy) = carré de côté `cellules × maille` d'origine
//! `(ix, iy) × étendue` dans le repère local (x est, y nord).

use std::collections::HashMap;
use std::path::Path;

/// Nombre de niveaux de mipmaps d'une texture carrée de côté `side` (puissance de deux) : de `side` à 1 pixel.
pub fn mip_levels(side: usize) -> u32 {
    side.max(1).ilog2() + 1
}

struct Tile {
    /// Pixels RGB, première ligne au nord.
    rgb: Vec<u8>,
    n: usize,
}

pub struct Ortho {
    tiles: HashMap<(i64, i64), Tile>,
    span: f64,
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

impl Ortho {
    /// Charge toutes les photos du dossier. Erreur si le dossier est absent ou vide.
    pub fn load(dir: &Path) -> Result<Self, String> {
        let meta = std::fs::read_to_string(dir.join("origine.txt"))
            .map_err(|e| format!("{} : {e}", dir.join("origine.txt").display()))?;
        let span = kv(&meta, "cellules").ok_or("origine.txt : `cellules` absent")?
            * kv(&meta, "maille").ok_or("origine.txt : `maille` absent")?;
        let mut tiles = HashMap::new();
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
            let bytes = std::fs::read(&path).map_err(|e| format!("{} : {e}", path.display()))?;
            let img = image::load_from_memory_with_format(&bytes, image::ImageFormat::Jpeg)
                .map_err(|e| format!("{} : {e}", path.display()))?
                .to_rgb8();
            if img.width() != img.height() {
                return Err(format!("{} : image non carrée", path.display()));
            }
            let n = img.width() as usize;
            tiles.insert(
                (ix, iy),
                Tile {
                    rgb: img.into_raw(),
                    n,
                },
            );
        }
        if tiles.is_empty() {
            return Err(format!("aucune photo .jpg dans {}", dir.display()));
        }
        Ok(Self { tiles, span })
    }

    pub fn len(&self) -> usize {
        self.tiles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty()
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
        (j0..=j1).any(|j| (i0..=i1).any(|i| self.tiles.contains_key(&(i, j))))
    }

    /// Mémoire occupée par les pixels décodés (octets).
    pub fn bytes(&self) -> usize {
        self.tiles.values().map(|t| t.rgb.len()).sum()
    }

    /// Couleur (RGB 0..255) au point local `(x, y)` par interpolation bilinéaire, `None` hors couverture.
    pub fn sample(&self, x: f64, y: f64) -> Option<[f32; 3]> {
        let (ix, iy) = (
            (x / self.span).floor() as i64,
            (y / self.span).floor() as i64,
        );
        let t = self.tiles.get(&(ix, iy))?;
        // Position en pixels dans la tuile (centres de pixels), ligne 0 au nord.
        let u = (x - ix as f64 * self.span) / self.span * t.n as f64 - 0.5;
        let v = (1.0 - (y - iy as f64 * self.span) / self.span) * t.n as f64 - 0.5;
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
        Some(out)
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
        let n = side;
        let mut out = Vec::with_capacity(n * n * 4 * 4 / 3 + 8);
        for r in 0..n {
            let y = y0 + size * (1.0 - (r as f64 + 0.5) / n as f64);
            for c in 0..n {
                let x = x0 + size * (c as f64 + 0.5) / n as f64;
                let rgb = match self.sample(x, y) {
                    Some(p) => [p[0], p[1], p[2]],
                    None => {
                        let f = fallback(x, y);
                        [f[0] * 255.0, f[1] * 255.0, f[2] * 255.0]
                    }
                };
                out.extend_from_slice(&[
                    rgb[0].round().clamp(0.0, 255.0) as u8,
                    rgb[1].round().clamp(0.0, 255.0) as u8,
                    rgb[2].round().clamp(0.0, 255.0) as u8,
                    255,
                ]);
            }
        }
        // Mipmaps : moyenne de 2 × 2 pixels, jusqu'à 1 × 1.
        let (mut start, mut s) = (0usize, n);
        while s > 1 {
            let h = s / 2;
            let mut next = Vec::with_capacity(h * h * 4);
            for r in 0..h {
                for c in 0..h {
                    for k in 0..4 {
                        let at = |dr: usize, dc: usize| {
                            u32::from(out[start + ((2 * r + dr) * s + 2 * c + dc) * 4 + k])
                        };
                        next.push(((at(0, 0) + at(0, 1) + at(1, 0) + at(1, 1) + 2) / 4) as u8);
                    }
                }
            }
            start += s * s * 4;
            s = h;
            out.extend_from_slice(&next);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        Ortho { tiles, span: 100.0 }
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
