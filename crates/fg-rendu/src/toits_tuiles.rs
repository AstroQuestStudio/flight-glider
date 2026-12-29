//! Façades et toits des bâtiments : matériau étendu (`toits_tuiles.wesl`) qui habille les murs de brique, pierre, enduit ou
//! béton et les pans de tuiles ou d'ardoises, **avec des matières fabriquées par le jeu** (`fg_zone::matieres`), et
//! dessine des fenêtres en creux (embrasures, menuiserie, volets, ombres). Aussi : la fabrication commune des textures
//! répétées (mipmaps, compression BC1).
//!
//! Tailles de fenêtres, palettes et proportions des matières sont des valeurs d'habillage, **NON VÉRIFIÉES**.

use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    pbr::{ExtendedMaterial, MaterialExtension, MaterialPlugin},
    prelude::*,
    reflect::TypePath,
    render::render_resource::{
        AsBindGroup, Extent3d, TextureDataOrder, TextureDimension, TextureFormat,
        TextureViewDescriptor, TextureViewDimension,
    },
    shader::ShaderRef,
};

use crate::RenderOrigin;
use crate::ground_detail::origin_vec;

/// Force par défaut du motif (1 = nominale) et distances (m) où il s'efface.
pub const DEFAULT_STRENGTH: f32 = 1.0;
pub const FADE_START_M: f32 = 40.0;
pub const FADE_END_M: f32 = 220.0;

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct RoofTiles {
    /// x : force du relief des matières, y : début du fondu (m), z : fin du fondu (m), w : 1 si les fenêtres sont
    /// dessinées.
    #[uniform(100)]
    pub tune: Vec4,
    /// xy : origine de rendu en repère local (m) modulo 8192.
    #[uniform(100)]
    pub origin: Vec4,
    /// Couleurs des matières du bâti, une couche par matière (voir `fg_zone::matieres::BATI`), et leurs normales.
    #[texture(101, dimension = "2d_array")]
    #[sampler(102)]
    pub matieres: Handle<Image>,
    #[texture(103, dimension = "2d_array")]
    pub reliefs: Handle<Image>,
}

/// Côté (texels) des matières du bâti : 2 à 5 mm par texel.
pub const BATI_PX: usize = 512;

/// Empile des images de même format en un tableau de textures répétées.
fn empiler(images: Vec<Image>) -> Image {
    let mut tableau = images[0].clone();
    tableau.texture_descriptor.size.depth_or_array_layers = images.len() as u32;
    tableau.data = Some(
        images
            .into_iter()
            .flat_map(|i| i.data.unwrap_or_default())
            .collect(),
    );
    tableau.data_order = TextureDataOrder::LayerMajor;
    tableau.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D2Array),
        ..default()
    });
    tableau
}

/// Fabrique les matières du bâti : tableau des couleurs et tableau des reliefs.
pub fn fabriquer(images: &mut Assets<Image>) -> (Handle<Image>, Handle<Image>) {
    let matieres = fg_sim::fg_zone::matieres::du_bati(BATI_PX);
    let n = BATI_PX;
    let couleurs = matieres
        .iter()
        .map(|m| image_depuis_rgba(n, n, &m.couleur, true));
    let reliefs = matieres
        .iter()
        .map(|m| carte_depuis_rgba(n, n, &m.relief, Carte::Normales));
    (
        images.add(empiler(couleurs.collect())),
        images.add(empiler(reliefs.collect())),
    )
}

impl RoofTiles {
    pub fn new(
        relief: f32,
        fenetres: bool,
        (matieres, reliefs): (Handle<Image>, Handle<Image>),
    ) -> Self {
        Self {
            tune: Vec4::new(
                relief.clamp(0.0, 2.0),
                FADE_START_M,
                FADE_END_M,
                f32::from(u8::from(fenetres)),
            ),
            origin: Vec4::ZERO,
            matieres,
            reliefs,
        }
    }
}

/// Chaîne de mipmaps d'une image RGBA 8 bits (largeur × hauteur quelconques, pas forcément carrées) : chaque niveau est la
/// moyenne 2 × 2 du précédent, **en lumière linéaire** si `srgb` (couleurs), telle quelle sinon (normales, rugosité). Renvoie les octets de tous les niveaux, du plus grand au plus petit, et
/// le nombre de niveaux (jusqu'à 1 × 1). Alpha forcé à 255.
pub fn mip_chain(width: usize, height: usize, rgba: &[u8], srgb: bool) -> (Vec<u8>, u32) {
    assert_eq!(rgba.len(), width * height * 4);
    let g = if srgb { 2.2 } else { 1.0 };
    // Des tables au lieu d'une puissance par texel : des millions d'appels à chaque chargement, pour le même résultat.
    let lineaire: [f32; 256] = std::array::from_fn(|v| (v as f32 / 255.0).powf(g));
    // Frontières linéaires entre deux valeurs voisines de sortie.
    let seuils: [f32; 255] = std::array::from_fn(|k| ((k as f32 + 0.5) / 255.0).powf(g));
    let to_lin = |v: u8| lineaire[usize::from(v)];
    let to_srgb = |v: f32| {
        if srgb {
            seuils.partition_point(|&s| s <= v) as u8
        } else {
            (v.clamp(0.0, 1.0) * 255.0).round() as u8
        }
    };
    let mut data = rgba.to_vec();
    let (mut cur, mut w, mut h) = (rgba.to_vec(), width, height);
    let mut levels = 1;
    while w > 1 || h > 1 {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let mut next = vec![255u8; nw * nh * 4];
        for y in 0..nh {
            for x in 0..nw {
                // Les couleurs gardent leur alpha plein ; les cartes linéaires peuvent y ranger une hauteur.
                for ch in 0..if srgb { 3 } else { 4 } {
                    let mut sum = 0.0;
                    let mut n = 0.0;
                    for dy in 0..2 {
                        for dx in 0..2 {
                            let (sx, sy) = ((2 * x + dx).min(w - 1), (2 * y + dy).min(h - 1));
                            sum += to_lin(cur[(sy * w + sx) * 4 + ch]);
                            n += 1.0;
                        }
                    }
                    next[(y * nw + x) * 4 + ch] = to_srgb(sum / n);
                }
            }
        }
        data.extend_from_slice(&next);
        cur = next;
        (w, h) = (nw, nh);
        levels += 1;
    }
    (data, levels)
}

/// Vrai quand `--sans-bc` demande de ne pas compresser (posé par `session::prepare`).
pub static NO_BC: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Charge une image JPG ou PNG de `path` (relatif au dossier de travail) comme texture répétée avec mipmaps et anisotropie ;
/// `None` si le fichier est absent ou illisible (le détail correspondant est alors simplement omis).
pub fn load_tiling_image(path: &str, srgb: bool) -> Option<Image> {
    let rgba = image::open(path).ok()?.to_rgba8();
    let (w, h) = (rgba.width() as usize, rgba.height() as usize);
    Some(image_depuis_rgba(w, h, rgba.as_raw(), srgb))
}

/// Texture répétée à partir de pixels RGBA 8 bits : mipmaps, anisotropie, et BC1 pour les couleurs carrées en puissance de deux.
pub fn image_depuis_rgba(w: usize, h: usize, rgba: &[u8], srgb: bool) -> Image {
    let (data, levels) = mip_chain(w, h, rgba, srgb);
    // Cartes de couleur carrées en puissance de deux : compressées en BC1 (4 bits par texel au lieu de 32, soit 8 fois moins de
    // mémoire de carte graphique : 22,4 Mo → 2,8 Mo pour une carte de 2 048 px avec ses mipmaps). Les cartes de normales et de
    // rugosité (linéaires) restent en RGBA8 : BC1 les abîmerait.
    let compress = srgb
        && w == h
        && w.is_power_of_two()
        && w >= 4
        && !NO_BC.load(std::sync::atomic::Ordering::Relaxed);
    let mut image = if compress {
        let mut im = Image::default();
        im.texture_descriptor.size = Extent3d {
            width: w as u32,
            height: h as u32,
            depth_or_array_layers: 1,
        };
        im.texture_descriptor.format = TextureFormat::Bc1RgbaUnormSrgb;
        im.asset_usage = RenderAssetUsages::RENDER_WORLD;
        im
    } else {
        Image::new(
            Extent3d {
                width: w as u32,
                height: h as u32,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            data[..w * h * 4].to_vec(),
            if srgb {
                TextureFormat::Rgba8UnormSrgb
            } else {
                TextureFormat::Rgba8Unorm
            },
            RenderAssetUsages::RENDER_WORLD,
        )
    };
    image.texture_descriptor.mip_level_count = levels;
    image.data = Some(if compress {
        crate::ortho::bc1_chain(&data, w)
    } else {
        data
    });
    image.sampler = repetee();
    image
}

fn repetee() -> ImageSampler {
    ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        anisotropy_clamp: 8,
        ..ImageSamplerDescriptor::linear()
    })
}

/// Compression d'une carte linéaire : ce que le matériau y lit, et rien d'autre.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Carte {
    /// Normales : x et y seuls (BC5), 8 bits par texel ; z est recalculé à la lecture.
    Normales,
    /// Trois canaux peu contrastés, comme occlusion, rugosité et métal (BC1), 4 bits par texel.
    Orm,
    /// Un seul canal, le premier (BC4), 4 bits par texel.
    Gris,
}

/// Carte linéaire compressée avec ses mipmaps, pour les images carrées en puissance de deux ; sinon telle quelle.
pub fn carte_depuis_rgba(w: usize, h: usize, rgba: &[u8], carte: Carte) -> Image {
    if w != h || !w.is_power_of_two() || w < 4 || NO_BC.load(std::sync::atomic::Ordering::Relaxed) {
        return image_depuis_rgba(w, h, rgba, false);
    }
    let (chaine, niveaux) = mip_chain(w, h, rgba, false);
    let data = if carte == Carte::Orm {
        crate::ortho::bc1_chain(&chaine, w)
    } else {
        let canaux: &[usize] = if carte == Carte::Normales {
            &[0, 1]
        } else {
            &[0]
        };
        bc4_chaine(&chaine, w, canaux)
    };
    let mut image = Image::default();
    image.texture_descriptor.size = Extent3d {
        width: w as u32,
        height: h as u32,
        depth_or_array_layers: 1,
    };
    image.texture_descriptor.format = match carte {
        Carte::Normales => TextureFormat::Bc5RgUnorm,
        Carte::Orm => TextureFormat::Bc1RgbaUnorm,
        Carte::Gris => TextureFormat::Bc4RUnorm,
    };
    image.texture_descriptor.mip_level_count = niveaux;
    image.asset_usage = RenderAssetUsages::RENDER_WORLD;
    image.data = Some(data);
    image.sampler = repetee();
    image
}

/// Chaîne de mipmaps RGBA8 carrée → blocs BC4 des canaux demandés, entrelacés (un canal : BC4 ; deux : BC5).
fn bc4_chaine(chaine: &[u8], side: usize, canaux: &[usize]) -> Vec<u8> {
    let mut data = Vec::new();
    let (mut debut, mut cote) = (0, side);
    loop {
        let px = &chaine[debut..debut + cote * cote * 4];
        for by in 0..cote.div_ceil(4) {
            for bx in 0..cote.div_ceil(4) {
                for &c in canaux {
                    // Les niveaux plus petits qu'un bloc répètent leur dernier texel.
                    let bloc = std::array::from_fn(|i| {
                        let x = (bx * 4 + i % 4).min(cote - 1);
                        let y = (by * 4 + i / 4).min(cote - 1);
                        px[(y * cote + x) * 4 + c]
                    });
                    data.extend_from_slice(&crate::foret_textures::bc4_bloc(bloc));
                }
            }
        }
        if cote == 1 {
            return data;
        }
        debut += cote * cote * 4;
        cote /= 2;
    }
}

impl MaterialExtension for RoofTiles {
    fn fragment_shader() -> ShaderRef {
        "embedded://fg_rendu/toits_tuiles.wesl".into()
    }
}

/// Matériau des bâtiments : `StandardMaterial` (couleur de sommet, texture de façade) plus les tuiles.
pub type BuildingMaterial = ExtendedMaterial<StandardMaterial, RoofTiles>;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "toits_tuiles.wesl");
    app.add_plugins(MaterialPlugin::<BuildingMaterial>::default());
}

/// Suit l'origine de rendu (le motif est calculé en repère local : il ne saute pas quand l'origine est recentrée).
pub fn update_origin(origin: Res<RenderOrigin>, mut materials: ResMut<Assets<BuildingMaterial>>) {
    if !origin.is_changed() {
        return;
    }
    let v = origin_vec(origin.0);
    let ids: Vec<_> = materials.ids().collect();
    for id in ids {
        if let Some(mut m) = materials.get_mut(id) {
            m.extension.origin.x = v.x;
            m.extension.origin.y = v.y;
        }
    }
}

#[cfg(test)]
mod tests_mips {
    #[test]
    fn les_tables_des_mipmaps_rendent_les_memes_valeurs_que_la_puissance() {
        // Toutes les paires de niveaux d'entrée : la moyenne tombe partout entre deux valeurs de sortie.
        for a in 0..=255u8 {
            for b in (0..=255u8).step_by(7) {
                let px = [a, a, a, 255, b, b, b, 255];
                let (data, _) = super::mip_chain(2, 1, &px, true);
                let lin = |v: u8| (f32::from(v) / 255.0).powf(2.2);
                let moyenne = (lin(a) + lin(b) + lin(a) + lin(b)) / 4.0;
                let attendu = (moyenne.powf(1.0 / 2.2) * 255.0).round() as u8;
                assert!(
                    data[8].abs_diff(attendu) == 0,
                    "{a} {b} : {} {attendu}",
                    data[8]
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn la_chaine_bc1_d_une_carte_carree_a_la_taille_attendue() {
        // 8 × 8 : niveaux 8, 4, 2, 1 → 4 + 1 + 1 + 1 blocs de 8 octets.
        let rgba: Vec<u8> = (0..8 * 8 * 4).map(|i| (i % 251) as u8).collect();
        let (chain, levels) = mip_chain(8, 8, &rgba, true);
        assert_eq!(levels, 4);
        assert_eq!(crate::ortho::bc1_chain(&chain, 8).len(), 7 * 8);
        // 2 048 px : 8 fois moins que le RGBA8 (4 bits contre 32 par texel), mipmaps comprises à quelques octets près.
        let bc = (2048usize / 4).pow(2) * 8;
        let raw = 2048usize * 2048 * 4;
        assert_eq!(raw / bc, 8);
    }

    use super::*;

    #[test]
    fn les_couches_s_empilent_avec_leurs_mipmaps() {
        let (a, b) = (vec![10u8; 8 * 8 * 4], vec![200u8; 8 * 8 * 4]);
        let t = empiler(vec![
            image_depuis_rgba(8, 8, &a, false),
            image_depuis_rgba(8, 8, &b, false),
        ]);
        assert_eq!(t.texture_descriptor.size.depth_or_array_layers, 2);
        // 8, 4, 2 et 1 texels de côté, pour chacune des deux couches.
        assert_eq!(t.data.map(|d| d.len()), Some(2 * (64 + 16 + 4 + 1) * 4));
    }

    #[test]
    fn les_cartes_compressees_ont_la_taille_de_leur_format() {
        let px = vec![128u8; 8 * 8 * 4];
        // Blocs par niveau (8, 4, 2 et 1 texels) : 4, 1, 1 et 1.
        for (carte, octets) in [(Carte::Normales, 16), (Carte::Orm, 8), (Carte::Gris, 8)] {
            let t = carte_depuis_rgba(8, 8, &px, carte);
            assert_eq!(t.texture_descriptor.mip_level_count, 4);
            assert_eq!(t.data.map(|d| d.len()), Some(7 * octets));
        }
        // Un côté qui n'est pas une puissance de deux reste en RGBA8.
        let t = carte_depuis_rgba(6, 6, &vec![0u8; 6 * 6 * 4], Carte::Normales);
        assert_eq!(t.texture_descriptor.format, TextureFormat::Rgba8Unorm);
    }

    #[test]
    fn la_chaine_de_mipmaps_a_la_bonne_taille_et_conserve_la_lumiere_moyenne() {
        // 4 × 2, damier noir/blanc : 3 niveaux (4×2, 2×1, 1×1), 8 + 2 + 1 texels.
        let mut rgba = Vec::new();
        for i in 0..8 {
            let v = if (i % 4 + i / 4) % 2 == 0 { 0u8 } else { 255 };
            rgba.extend_from_slice(&[v, v, v, 7]);
        }
        let (data, levels) = mip_chain(4, 2, &rgba, true);
        assert_eq!(levels, 3);
        assert_eq!(data.len(), (8 + 2 + 1) * 4);
        // Premier niveau recopié tel quel ; alpha des niveaux suivants forcé à 255.
        assert_eq!(&data[..32], &rgba[..]);
        assert!(data[32..].chunks(4).all(|t| t[3] == 255));
        // Moyenne en lumière linéaire de noir et blanc : 0,5 linéaire = 186 en sRGB (0,5^(1/2,2) × 255).
        let last = &data[data.len() - 4..];
        assert!((i32::from(last[0]) - 186).abs() <= 1, "{last:?}");
        // Sans gamma (normales, rugosité) : la moyenne de noir et blanc est le gris médian 127 ou 128.
        let (lin, _) = mip_chain(4, 2, &rgba, false);
        let last_lin = &lin[lin.len() - 4..];
        assert!((i32::from(last_lin[0]) - 128).abs() <= 1, "{last_lin:?}");
        // Une image unie reste unie à tous les niveaux.
        let flat: Vec<u8> = (0..16 * 16).flat_map(|_| [120, 80, 40, 255]).collect();
        let (d, l) = mip_chain(16, 16, &flat, true);
        assert_eq!(l, 5);
        assert!(
            d.chunks(4)
                .all(|t| (t[0], t[1], t[2]) == (120, 80, 40) || (i32::from(t[0]) - 120).abs() <= 1)
        );
    }

    #[test]
    fn un_fichier_absent_ne_donne_pas_de_texture() {
        assert!(load_tiling_image("assets/textures/inexistant.jpg", true).is_none());
    }

    #[test]
    fn le_relief_est_borne_et_les_fenetres_se_coupent() {
        const { assert!(FADE_START_M < FADE_END_M) };
        let h = || (Handle::default(), Handle::default());
        let t = RoofTiles::new(5.0, false, h());
        assert_eq!((t.tune.x, t.tune.w), (2.0, 0.0));
        assert_eq!(RoofTiles::new(DEFAULT_STRENGTH, true, h()).tune.w, 1.0);
    }
}
