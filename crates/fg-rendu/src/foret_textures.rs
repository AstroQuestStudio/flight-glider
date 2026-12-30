//! Textures de la forêt : réduites (mipmaps qui gardent la densité du feuillage) et compressées pour la carte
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

impl From<fg_sim::fg_zone::arbres::Image> for Rgba {
    fn from(im: fg_sim::fg_zone::arbres::Image) -> Self {
        Self {
            largeur: im.largeur,
            hauteur: im.hauteur,
            px: im.px,
        }
    }
}

impl Rgba {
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

/// Passages de dilatation des normales vers les texels sans feuillage : deux couvrent le filtrage bilinéaire et les
/// blocs de bord.
const DILATATION: usize = 2;

/// Normale de l'atlas (R = x, B = z, la verticale se déduit), en vecteur unitaire.
fn decoder_normale(r: u8, b: u8) -> [f32; 3] {
    let (x, z) = (
        f32::from(r) / 255.0 * 2.0 - 1.0,
        f32::from(b) / 255.0 * 2.0 - 1.0,
    );
    [x, (1.0 - x * x - z * z).max(0.0).sqrt(), z]
}

/// Écrit une vue de côté `cote` au coin `(x0, y0)` de `niveau` : chaque somme pondérée est renormalisée, puis les
/// voisines débordent sur les texels vides. La carte graphique filtre les normales sans regarder la couverture : un texel
/// vide laissé « vers le haut » redresserait le bord des silhouettes.
fn ecrire_vue(niveau: &mut Rgba, x0: usize, y0: usize, cote: usize, sommes: &[[f32; 4]]) {
    let mut vue: Vec<Option<[f32; 2]>> = sommes
        .iter()
        .map(|s| {
            let long = (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt();
            (s[3] > 0.0 && long > 0.0).then(|| [s[0] / long, s[2] / long])
        })
        .collect();
    for _ in 0..DILATATION {
        if vue.iter().all(Option::is_some) || vue.iter().all(Option::is_none) {
            break;
        }
        let avant = vue.clone();
        for (k, texel) in vue.iter_mut().enumerate() {
            if texel.is_some() {
                continue;
            }
            let (x, y) = (k % cote, k / cote);
            let (mut somme, mut n) = ([0.0f32; 2], 0u32);
            for j in y.saturating_sub(1)..(y + 2).min(cote) {
                for i in x.saturating_sub(1)..(x + 2).min(cote) {
                    if let Some(v) = avant[j * cote + i] {
                        somme = [somme[0] + v[0], somme[1] + v[1]];
                        n += 1;
                    }
                }
            }
            if n > 0 {
                *texel = Some([somme[0] / n as f32, somme[1] / n as f32]);
            }
        }
    }
    let code = |v: f32| ((v * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
    for (k, texel) in vue.iter().enumerate() {
        let [x, z] = texel.unwrap_or([0.0, 0.0]);
        let o = ((y0 + k / cote) * niveau.largeur + x0 + k % cote) * 4;
        niveau.px[o..o + 4].copy_from_slice(&[code(x), 128, code(z), 255]);
    }
}

/// Chaîne de mipmaps des normales des imposteurs à la **moitié** de la définition de la couleur (la silhouette reste à
/// pleine définition). `vue` : côté d'une vue dans les deux images reçues. Chaque texel est la moyenne des normales
/// pondérée par la couverture de la couleur, renormalisée ; chaque vue est traitée seule, aucune ne déborde sur sa voisine.
/// Les niveaux ont les dimensions des niveaux 1 et suivants de [`Rgba::mipmaps`] : de loin, la carte graphique lit à la
/// même définition qu'avec l'atlas entier.
pub fn normales_reduites(couleur: &Rgba, normales: &Rgba, vue: usize) -> Vec<Rgba> {
    let (colonnes, lignes) = (couleur.largeur / vue, couleur.hauteur / vue);
    let cotes: Vec<usize> = std::iter::successors(Some(vue / 2), |c| Some(c / 2))
        .take_while(|&c| c >= 4)
        .collect();
    let mut niveaux: Vec<Rgba> = cotes
        .iter()
        .map(|&c| Rgba {
            largeur: colonnes * c,
            hauteur: lignes * c,
            px: vec![0; colonnes * c * lignes * c * 4],
        })
        .collect();
    for (cx, cy) in (0..lignes).flat_map(|y| (0..colonnes).map(move |x| (x, y))) {
        // Sommes (x, y, z pondérés, poids) du premier niveau, lues dans la pleine définition.
        let petite = vue / 2;
        let mut sommes = vec![[0.0f32; 4]; petite * petite];
        for (k, s) in sommes.iter_mut().enumerate() {
            let (x, y) = (cx * vue + 2 * (k % petite), cy * vue + 2 * (k / petite));
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let o = ((y + dy) * couleur.largeur + x + dx) * 4;
                let poids = f32::from(couleur.px[o + 3]);
                if poids == 0.0 {
                    continue;
                }
                let n = decoder_normale(normales.px[o], normales.px[o + 2]);
                for a in 0..3 {
                    s[a] += n[a] * poids;
                }
                s[3] += poids;
            }
        }
        let mut cote = petite;
        for niveau in &mut niveaux {
            if cote * colonnes != niveau.largeur {
                // Les sommes s'ajoutent quatre à quatre : pas d'arrondi d'un niveau à l'autre.
                let demi = cote / 2;
                sommes = (0..demi * demi)
                    .map(|k| {
                        let (x, y) = (2 * (k % demi), 2 * (k / demi));
                        let mut s = [0.0f32; 4];
                        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                            let v = sommes[(y + dy) * cote + x + dx];
                            for a in 0..4 {
                                s[a] += v[a];
                            }
                        }
                        s
                    })
                    .collect();
                cote = demi;
            }
            ecrire_vue(niveau, cx * cote, cy * cote, cote, &sommes);
        }
    }
    niveaux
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

/// Les 16 valeurs qu'un bloc de [`bc4_bloc`] rendra à la lecture.
pub fn bc4_valeurs(b: [u8; 8]) -> [u8; 16] {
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

    #[test]
    fn bc4_reste_proche_de_l_original() {
        let v: [u8; 16] = std::array::from_fn(|i| 10 + (i as u8) * 15);
        let d = bc4_valeurs(bc4_bloc(v));
        for (a, b) in v.iter().zip(d) {
            assert!(a.abs_diff(b) <= 17, "{a} → {b}");
        }
        assert_eq!(bc4_valeurs(bc4_bloc([77; 16])), [77; 16]);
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

    /// Deux vues de 16 px côte à côte ; `f(vue, x, y)` rend la couverture et la normale (x, z) du texel.
    fn deux_vues(f: impl Fn(usize, usize, usize) -> (u8, f32, f32)) -> (Rgba, Rgba) {
        let image = |px| Rgba {
            largeur: 32,
            hauteur: 16,
            px,
        };
        let code = |v: f32| ((v * 0.5 + 0.5) * 255.0).round() as u8;
        let (mut couleur, mut normales) = (Vec::new(), Vec::new());
        for y in 0..16 {
            for x in 0..32 {
                let (a, nx, nz) = f(x / 16, x % 16, y);
                couleur.extend_from_slice(&[40, 90, 30, a]);
                normales.extend_from_slice(&[code(nx), 128, code(nz), 255]);
            }
        }
        (image(couleur), image(normales))
    }

    fn normale(n: &Rgba, x: usize, y: usize) -> [f32; 3] {
        let o = (y * n.largeur + x) * 4;
        decoder_normale(n.px[o], n.px[o + 2])
    }

    fn proche(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn les_normales_reduites_ont_la_moitie_de_la_definition_de_la_couleur() {
        let (c, n) = deux_vues(|_, _, _| (255, 0.0, 0.0));
        let entieres = n.mipmaps(16, false);
        let reduites = normales_reduites(&c, &n, 16);
        let tailles = |v: &[Rgba]| v.iter().map(|n| (n.largeur, n.hauteur)).collect::<Vec<_>>();
        // La chaîne entière moins son premier niveau : l'économie est exactement ce niveau.
        assert_eq!(tailles(&reduites), tailles(&entieres[1..]));
    }

    #[test]
    fn les_normales_sont_ponderees_par_la_couverture_puis_renormalisees() {
        // Vue 0 : une colonne sur deux couverte, penchée ; l'autre vide et « vers le haut ». Vue 1 : couverture pleine,
        // deux normales penchées l'une vers x, l'autre vers z.
        let (c, n) = deux_vues(|vue, x, _| match (vue, x % 2) {
            (0, 0) => (255, 0.6, 0.0),
            (0, _) => (0, 0.0, 0.0),
            (_, 0) => (255, 0.8, 0.0),
            _ => (255, 0.0, 0.8),
        });
        for niveau in normales_reduites(&c, &n, 16) {
            let cote = niveau.largeur / 2;
            for y in 0..cote {
                for x in 0..cote {
                    // Le vide ne redresse pas la normale.
                    assert!(proche(normale(&niveau, x, y)[0], 0.6));
                    // (0,4 ; 0,6 ; 0,4) remis à la longueur 1.
                    let m = normale(&niveau, cote + x, y);
                    assert!(proche(m[0], 0.485) && proche(m[2], 0.485), "{m:?}");
                }
            }
        }
    }

    #[test]
    fn les_bords_sont_dilates_sans_melanger_les_vues() {
        // Vue 0 : un carré central penché vers +x ; vue 1 : entièrement penchée vers −x, elle touche la vue 0.
        let (c, n) = deux_vues(|vue, x, y| match vue {
            0 if (6..10).contains(&x) && (6..10).contains(&y) => (255, 0.6, 0.0),
            0 => (0, 0.0, 0.0),
            _ => (255, -0.6, 0.0),
        });
        let niveaux = normales_reduites(&c, &n, 16);
        // 8 px par vue : le carré occupe les texels 3 et 4, les deux passes de dilatation vont de 1 à 6.
        let premier = &niveaux[0];
        for y in 1..7 {
            for x in 1..7 {
                assert!(proche(normale(premier, x, y)[0], 0.6), "{x} {y}");
                assert!(proche(normale(premier, 8 + x, y)[0], -0.6));
            }
        }
        // Au-delà, le texel reste « vers le haut ».
        assert!(proche(normale(premier, 0, 0)[0], 0.0));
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
