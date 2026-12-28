//! Textures de la forêt : chargées, réduites (mipmaps qui gardent la densité du feuillage) et compressées pour la carte
//! graphique (BC3 pour la couleur et la transparence, BC5 pour les normales : quatre fois moins de mémoire qu'en RGBA8).

use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{Extent3d, TextureDataOrder, TextureDimension, TextureFormat},
};

/// Une image RGBA8 en mémoire.
#[derive(Clone, Debug)]
pub struct Rgba {
    pub largeur: usize,
    pub hauteur: usize,
    pub px: Vec<u8>,
}

impl Rgba {
    pub fn lire(chemin: &std::path::Path) -> Result<Self, String> {
        let im = image::open(chemin)
            .map_err(|e| format!("{} : {e}", chemin.display()))?
            .to_rgba8();
        Ok(Self {
            largeur: im.width() as usize,
            hauteur: im.height() as usize,
            px: im.into_raw(),
        })
    }

    /// Demi-taille, couleurs pondérées par la transparence (les bords ne noircissent ni ne pâlissent).
    fn moitie(&self) -> Self {
        let (l, h) = (self.largeur / 2, self.hauteur / 2);
        let mut px = vec![0u8; l * h * 4];
        for y in 0..h {
            for x in 0..l {
                let (mut rgb, mut brut, mut a) = ([0u32; 3], [0u32; 3], 0u32);
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let o = ((2 * y + dy) * self.largeur + 2 * x + dx) * 4;
                    let alpha = u32::from(self.px[o + 3]);
                    for k in 0..3 {
                        rgb[k] += u32::from(self.px[o + k]) * alpha;
                        brut[k] += u32::from(self.px[o + k]);
                    }
                    a += alpha;
                }
                let o = (y * l + x) * 4;
                for k in 0..3 {
                    px[o + k] = rgb[k].checked_div(a).unwrap_or(brut[k] / 4) as u8;
                }
                px[o + 3] = (a / 4) as u8;
            }
        }
        Self {
            largeur: l,
            hauteur: h,
            px,
        }
    }

    /// Part des pixels opaques d'une case carrée de côté `cote` au coin `(x0, y0)`, l'alpha multiplié par `gain`.
    fn couverture(&self, x0: usize, y0: usize, cote: usize, gain: f32) -> f32 {
        let mut n = 0;
        for y in y0..y0 + cote {
            for x in x0..x0 + cote {
                if f32::from(self.px[(y * self.largeur + x) * 4 + 3]) * gain >= 127.5 {
                    n += 1;
                }
            }
        }
        n as f32 / (cote * cote) as f32
    }

    /// Multiplie l'alpha de chaque case pour retrouver la part opaque `voulu` : sans cela les feuillages s'évaporent au loin.
    fn garder_couverture(&mut self, cote: usize, voulu: &[f32]) {
        let colonnes = self.largeur / cote;
        for (i, &cible) in voulu.iter().enumerate() {
            let (x0, y0) = ((i % colonnes) * cote, (i / colonnes) * cote);
            if cible <= 0.0 {
                continue;
            }
            let (mut bas, mut haut) = (0.25f32, 4.0f32);
            for _ in 0..10 {
                let g = 0.5 * (bas + haut);
                if self.couverture(x0, y0, cote, g) < cible {
                    bas = g;
                } else {
                    haut = g;
                }
            }
            // Valeurs par paliers : garder la borne dont la part est la plus proche de la cible.
            let ecart = |g: f32| (self.couverture(x0, y0, cote, g) - cible).abs();
            let g = if ecart(bas) < ecart(haut) { bas } else { haut };
            for y in y0..y0 + cote {
                for x in x0..x0 + cote {
                    let a = &mut self.px[(y * self.largeur + x) * 4 + 3];
                    *a = (f32::from(*a) * g).round().min(255.0) as u8;
                }
            }
        }
    }

    /// Chaîne de mipmaps d'un atlas de cases carrées de côté `case`, arrêtée quand une case fait 4 px.
    pub fn mipmaps(&self, case: usize, couverture: bool) -> Vec<Self> {
        let colonnes = self.largeur / case;
        let lignes = self.hauteur / case;
        let voulu: Vec<f32> = if couverture {
            (0..colonnes * lignes)
                .map(|i| self.couverture((i % colonnes) * case, (i / colonnes) * case, case, 1.0))
                .collect()
        } else {
            Vec::new()
        };
        let mut niveaux = vec![self.clone()];
        let mut brut = self.clone();
        let mut cote = case / 2;
        while cote >= 4 {
            brut = brut.moitie();
            let mut n = brut.clone();
            if couverture {
                n.garder_couverture(cote, &voulu);
            }
            niveaux.push(n);
            cote /= 2;
        }
        niveaux
    }

    fn bloc(&self, bx: usize, by: usize) -> [[u8; 4]; 16] {
        std::array::from_fn(|i| {
            let x = (bx * 4 + i % 4).min(self.largeur - 1);
            let y = (by * 4 + i / 4).min(self.hauteur - 1);
            let o = (y * self.largeur + x) * 4;
            [self.px[o], self.px[o + 1], self.px[o + 2], self.px[o + 3]]
        })
    }
}

/// Bloc BC4 (un canal, 16 valeurs sur 8 octets) : deux bornes et un indice de 3 bits par texel.
pub fn bc4_bloc(v: [u8; 16]) -> [u8; 8] {
    let haut = v.iter().copied().max().unwrap_or(0);
    let bas = v.iter().copied().min().unwrap_or(0);
    let mut out = [haut, bas, 0, 0, 0, 0, 0, 0];
    if haut == bas {
        return out;
    }
    let etendue = u32::from(haut - bas);
    let mut bits = 0u64;
    for (i, &x) in v.iter().enumerate() {
        let pas = (u32::from(haut - x) * 7 + etendue / 2) / etendue;
        let code: u64 = match pas {
            0 => 0,
            7 => 1,
            p => u64::from(p) + 1,
        };
        bits |= code << (3 * i);
    }
    out[2..8].copy_from_slice(&bits.to_le_bytes()[..6]);
    out
}

fn blocs(n: &Rgba, f: impl Fn(&[[u8; 4]; 16]) -> [u8; 16], out: &mut Vec<u8>) {
    for by in 0..n.hauteur.div_ceil(4) {
        for bx in 0..n.largeur.div_ceil(4) {
            out.extend_from_slice(&f(&n.bloc(bx, by)));
        }
    }
}

fn seize(a: [u8; 8], b: [u8; 8]) -> [u8; 16] {
    std::array::from_fn(|i| if i < 8 { a[i] } else { b[i - 8] })
}

/// Atlas prêt pour la carte graphique. `normales` : on garde R et B (BC5), la composante verticale est recalculée par le
/// shader. `compresse` faux (`--sans-bc`) : RGBA8.
pub fn image_gpu(niveaux: &[Rgba], normales: bool, compresse: bool) -> Image {
    let mut data = Vec::new();
    for n in niveaux {
        match (compresse, normales) {
            (true, false) => blocs(
                n,
                |p| seize(bc4_bloc(p.map(|c| c[3])), crate::ortho::bc1_block(p)),
                &mut data,
            ),
            (true, true) => blocs(
                n,
                |p| seize(bc4_bloc(p.map(|c| c[0])), bc4_bloc(p.map(|c| c[2]))),
                &mut data,
            ),
            (false, false) => data.extend_from_slice(&n.px),
            (false, true) => data.extend(n.px.as_chunks::<4>().0.iter().flat_map(|c| [c[0], c[2]])),
        }
    }
    let format = match (compresse, normales) {
        (true, false) => TextureFormat::Bc3RgbaUnormSrgb,
        (true, true) => TextureFormat::Bc5RgUnorm,
        (false, false) => TextureFormat::Rgba8UnormSrgb,
        (false, true) => TextureFormat::Rg8Unorm,
    };
    let mut im = Image::default();
    im.texture_descriptor.size = Extent3d {
        width: niveaux[0].largeur as u32,
        height: niveaux[0].hauteur as u32,
        depth_or_array_layers: 1,
    };
    im.texture_descriptor.dimension = TextureDimension::D2;
    im.texture_descriptor.format = format;
    im.texture_descriptor.mip_level_count = niveaux.len() as u32;
    im.data = Some(data);
    im.data_order = TextureDataOrder::LayerMajor;
    im.asset_usage = RenderAssetUsages::RENDER_WORLD;
    im.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    im
}

fn lineaire(c: u8) -> f32 {
    let x = f32::from(c) / 255.0;
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}

/// Couleur moyenne (linéaire) des pixels opaques de chaque essence d'un atlas 4 × 2.
pub fn couleurs_moyennes(atlas: &Rgba) -> [Vec3; 8] {
    let (l, h) = (atlas.largeur / 4, atlas.hauteur / 2);
    std::array::from_fn(|i| {
        let (mut somme, mut n) = (Vec3::ZERO, 0u32);
        // Un pixel sur quatre suffit largement pour une moyenne.
        for y in ((i / 4) * h..(i / 4 + 1) * h).step_by(2) {
            for x in ((i % 4) * l..(i % 4 + 1) * l).step_by(2) {
                let o = (y * atlas.largeur + x) * 4;
                if atlas.px[o + 3] > 127 {
                    somme += Vec3::new(
                        lineaire(atlas.px[o]),
                        lineaire(atlas.px[o + 1]),
                        lineaire(atlas.px[o + 2]),
                    );
                    n += 1;
                }
            }
        }
        if n == 0 {
            Vec3::new(0.05, 0.10, 0.03)
        } else {
            somme / n as f32
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bc4_decode(b: [u8; 8]) -> [u8; 16] {
        let (a0, a1) = (u32::from(b[0]), u32::from(b[1]));
        let mut bits = [0u8; 8];
        bits[..6].copy_from_slice(&b[2..8]);
        let bits = u64::from_le_bytes(bits);
        std::array::from_fn(|i| {
            let code = ((bits >> (3 * i)) & 7) as u32;
            let v = match code {
                0 => a0,
                1 => a1,
                c if a0 > a1 => ((8 - c) * a0 + (c - 1) * a1) / 7,
                _ => a0,
            };
            v as u8
        })
    }

    #[test]
    fn bc4_reste_proche_de_l_original() {
        let v: [u8; 16] = std::array::from_fn(|i| 10 + (i as u8) * 15);
        let d = bc4_decode(bc4_bloc(v));
        for (a, b) in v.iter().zip(d) {
            assert!(a.abs_diff(b) <= 17, "{a} → {b}");
        }
        assert_eq!(bc4_decode(bc4_bloc([77; 16])), [77; 16]);
    }

    #[test]
    fn les_mipmaps_gardent_la_part_de_feuillage() {
        // Feuilles de 1 px éparpillées, 40 % de la case : sans correction, presque tout passe sous le seuil au loin.
        let cote = 64;
        let mut graine = 12_345u32;
        let px = (0..cote * cote)
            .flat_map(|_| {
                graine = graine.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                let a = if (graine >> 16) % 10 < 4 { 255 } else { 0 };
                [40u8, 90, 30, a]
            })
            .collect();
        let im = Rgba {
            largeur: cote,
            hauteur: cote,
            px,
        };
        let niveaux = im.mipmaps(cote, true);
        assert_eq!(niveaux.len(), 5);
        for n in &niveaux[1..4] {
            let part = n.couverture(0, 0, n.largeur, 1.0);
            assert!((0.2..=0.65).contains(&part), "{} px : {part}", n.largeur);
        }
    }

    #[test]
    fn l_image_compressee_a_la_bonne_taille() {
        let im = Rgba {
            largeur: 32,
            hauteur: 16,
            px: vec![128; 32 * 16 * 4],
        };
        let niveaux = im.mipmaps(16, false);
        assert_eq!(niveaux.len(), 3);
        let gpu = image_gpu(&niveaux, false, true);
        // 32×16 → 8×4 blocs, 16×8 → 4×2, 8×4 → 2×1, seize octets par bloc.
        assert_eq!(gpu.data.as_ref().map(Vec::len), Some((32 + 8 + 2) * 16));
    }
}
