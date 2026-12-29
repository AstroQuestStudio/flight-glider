//! Tuiles des toits en pente : matériau étendu qui ajoute, par shader (`toits_tuiles.wesl`), des rangées de tuiles qui se
//! recouvrent, des joints décalés et une variation de ton, sans texture. Le pan est reconnu à sa pente (cosinus de
//! l'inclinaison entre 0,5 et 0,96) : ni les murs ni les toits plats ne sont touchés. Le motif s'efface avec la distance et
//! quand une tuile approche la taille d'un pixel. `--sans-tuiles` le coupe.
//!
//! Tailles (rangée de 0,34 m le long du pan, tuile de 0,26 m), contrastes et variation de ton sont des valeurs d'essai
//! **NON VÉRIFIÉES** (aucune mesure de tuile réelle), non comparées à des photos de toits.

use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    pbr::{ExtendedMaterial, MaterialExtension, MaterialPlugin},
    prelude::*,
    reflect::TypePath,
    render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat},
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
    /// x : force (0 = coupé), y : début du fondu (m), z : fin du fondu (m), w : force du détail des textures libres
    /// (0 = coupé).
    #[uniform(100)]
    pub tune: Vec4,
    /// xy : origine de rendu en repère local (m) modulo 8192, z : 1 si la texture de mur est présente, w : 1 si celle de toit
    /// l'est (une texture absente est remplacée par du blanc par Bevy : le shader doit l'ignorer).
    #[uniform(100)]
    pub origin: Vec4,
    /// Moyennes mesurées au chargement : x luminosité linéaire de la couleur du mur, y du toit, z rugosité moyenne du mur,
    /// w du toit. Elles normalisent le détail (le shader ne code plus de constante par texture).
    #[uniform(100)]
    pub means: Vec4,
    /// x gain du détail de luminosité du mur, y du toit, zw réservés (voir [`detail_gain`]).
    #[uniform(100)]
    pub gains: Vec4,
    /// Enduit (CC0, ambientCG « Painted Plaster 017 ») projeté sur les murs ; `None` : pas de détail de mur. Couleur (sRGB),
    /// puis normale et rugosité (linéaires) : ces trois textures partagent le sampler de la couleur.
    #[texture(101)]
    #[sampler(102)]
    pub wall: Option<Handle<Image>>,
    #[texture(105)]
    pub wall_normal: Option<Handle<Image>>,
    #[texture(106)]
    pub wall_rough: Option<Handle<Image>>,
    /// Ardoise (CC0, ambientCG « Roofing Tiles 013 A ») projetée sur les pans de toit ; `None` : pas de détail de toit.
    #[texture(103)]
    #[sampler(104)]
    pub roof: Option<Handle<Image>>,
    #[texture(107)]
    pub roof_normal: Option<Handle<Image>>,
    #[texture(108)]
    pub roof_rough: Option<Handle<Image>>,
}

/// Jeu de textures d'une matière : couleur (sRGB), normale (OpenGL, linéaire) et rugosité (linéaire).
#[derive(Clone, Debug)]
pub struct TextureSet {
    pub color: Handle<Image>,
    pub normal: Handle<Image>,
    pub rough: Handle<Image>,
    /// Luminosité linéaire moyenne de la couleur et écart-type relatif (mesurés au chargement), rugosité moyenne.
    pub color_mean: f32,
    pub color_rel_std: f32,
    pub rough_mean: f32,
}

/// Gain du détail de luminosité qui ramène l'écart-type relatif effectif à `target` (borné de 0,5 à 3) : une texture très
/// contrastée n'a pas besoin de gain, une texture presque unie (enduit : 4 %) en demande beaucoup.
pub fn detail_gain(rel_std: f32, target: f32) -> f32 {
    if rel_std.is_finite() && rel_std > 1e-4 {
        (target / rel_std).clamp(0.5, 3.0)
    } else {
        1.0
    }
}

impl RoofTiles {
    pub fn new(strength: f32) -> Self {
        Self {
            tune: Vec4::new(strength.clamp(0.0, 2.0), FADE_START_M, FADE_END_M, 0.0),
            origin: Vec4::ZERO,
            means: Vec4::new(0.525, 0.0269, 0.515, 0.5),
            gains: Vec4::new(3.0, 1.0, 0.0, 0.0),
            wall: None,
            wall_normal: None,
            wall_rough: None,
            roof: None,
            roof_normal: None,
            roof_rough: None,
        }
    }

    /// Ajoute les textures libres de mur et de toit avec la force `strength` du détail (0 à 2).
    pub fn with_textures(
        mut self,
        wall: Option<TextureSet>,
        roof: Option<TextureSet>,
        strength: f32,
    ) -> Self {
        self.origin.z = f32::from(u8::from(wall.is_some()));
        self.origin.w = f32::from(u8::from(roof.is_some()));
        if let Some(w) = wall {
            self.means.x = w.color_mean;
            self.means.z = w.rough_mean;
            // Cible : 12 % de variation de luminosité sur les murs.
            self.gains.x = detail_gain(w.color_rel_std, 0.12);
            (self.wall, self.wall_normal, self.wall_rough) =
                (Some(w.color), Some(w.normal), Some(w.rough));
        }
        if let Some(r) = roof {
            self.means.y = r.color_mean;
            self.means.w = r.rough_mean;
            // Cible : 20 % sur les toits.
            self.gains.y = detail_gain(r.color_rel_std, 0.20);
            (self.roof, self.roof_normal, self.roof_rough) =
                (Some(r.color), Some(r.normal), Some(r.rough));
        }
        self.tune.w = strength.clamp(0.0, 2.0);
        self
    }
}

/// Chaîne de mipmaps d'une image RGBA 8 bits (largeur × hauteur quelconques, pas forcément carrées) : chaque niveau est la
/// moyenne 2 × 2 du précédent, **en lumière linéaire** si `srgb` (couleurs), telle quelle sinon (normales, rugosité). Renvoie les octets de tous les niveaux, du plus grand au plus petit, et
/// le nombre de niveaux (jusqu'à 1 × 1). Alpha forcé à 255.
pub fn mip_chain(width: usize, height: usize, rgba: &[u8], srgb: bool) -> (Vec<u8>, u32) {
    assert_eq!(rgba.len(), width * height * 4);
    let g = if srgb { 2.2 } else { 1.0 };
    let to_lin = |v: u8| (f32::from(v) / 255.0).powf(g);
    let to_srgb = |v: f32| (v.clamp(0.0, 1.0).powf(1.0 / g) * 255.0).round() as u8;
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
    load_tiling_image_stats(path, srgb).map(|(i, _, _)| i)
}

/// Comme [`load_tiling_image`], et renvoie la **moyenne** et l'**écart-type relatif** de la luminosité linéaire (couleurs, `srgb`)
/// ou du canal rouge (cartes linéaires : rugosité), mesurés sur l'image décodée.
pub fn load_tiling_image_stats(path: &str, srgb: bool) -> Option<(Image, f32, f32)> {
    let rgba = image::open(path).ok()?.to_rgba8();
    let (mean, rel_std) = luminance_stats(rgba.as_raw(), srgb);
    let (w, h) = (rgba.width() as usize, rgba.height() as usize);
    let image = image_depuis_rgba(w, h, rgba.as_raw(), srgb);
    Some((image, mean, rel_std))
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
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        anisotropy_clamp: 8,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

/// Moyenne et écart-type relatif de la luminosité linéaire d'une image RGBA 8 bits sRGB (`srgb`), ou du canal rouge tel quel
/// pour une carte linéaire. Image vide : (0, 0).
pub fn luminance_stats(rgba: &[u8], srgb: bool) -> (f32, f32) {
    let g = if srgb { 2.2 } else { 1.0 };
    let (mut sum, mut sum2, mut n) = (0.0f64, 0.0f64, 0u64);
    for px in rgba.as_chunks::<4>().0 {
        let v = if srgb {
            let lin = |c: u8| (f64::from(c) / 255.0).powf(g);
            0.2126 * lin(px[0]) + 0.7152 * lin(px[1]) + 0.0722 * lin(px[2])
        } else {
            f64::from(px[0]) / 255.0
        };
        sum += v;
        sum2 += v * v;
        n += 1;
    }
    if n == 0 {
        return (0.0, 0.0);
    }
    let mean = sum / n as f64;
    let var = (sum2 / n as f64 - mean * mean).max(0.0);
    (
        mean as f32,
        if mean > 1e-9 {
            (var.sqrt() / mean) as f32
        } else {
            0.0
        },
    )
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
            // Seuls x et y suivent l'origine : z et w sont les drapeaux de présence des textures.
            m.extension.origin.x = v.x;
            m.extension.origin.y = v.y;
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

    /// Constantes du shader.
    const ROW_H: f32 = 0.34;
    const TILE_W: f32 = 0.26;

    /// Miroir Rust des coordonnées de tuile du shader : `p` position locale (est, nord), `n` normale (x est, y haut, z = −nord
    /// en repère de rendu, donc `(n.x, -n.z)` en local). Renvoie (u, v) : v compte les rangées le long du pan, u les tuiles
    /// (décalées d'une demi-tuile à chaque rangée).
    fn tile_coords(p: Vec2, n: Vec3) -> (f32, f32) {
        let down = (Vec2::new(n.x, -n.z) + Vec2::new(1.0e-6, 0.0)).normalize();
        let side = Vec2::new(-down.y, down.x);
        let v = p.dot(down) / n.y.max(0.3) / ROW_H;
        let u = p.dot(side) / TILE_W + 0.5 * v.floor();
        (u, v)
    }

    fn pente(deg: f32, vers: Vec2) -> Vec3 {
        // Normale d'un pan incliné de `deg` degrés dont la descente part vers `vers` (local, est/nord) : composante horizontale
        // sin(deg) vers `vers`, verticale cos(deg) ; en repère de rendu z = −nord.
        let a = deg.to_radians();
        let h = vers.normalize() * a.sin();
        Vec3::new(h.x, a.cos(), -h.y)
    }

    #[test]
    fn une_rangee_de_tuiles_fait_la_longueur_visible_mesuree_le_long_du_pan() {
        for deg in [20.0f32, 30.0, 40.0] {
            let n = pente(deg, Vec2::new(0.3, -1.0));
            let down = Vec2::new(n.x, -n.z).normalize();
            // Distance horizontale correspondant à une rangée de 0,34 m MESURÉE LE LONG DU PAN : 0,34 × cos(inclinaison).
            let h = ROW_H * deg.to_radians().cos();
            let (_, v0) = tile_coords(Vec2::new(10.0, 20.0), n);
            let (_, v1) = tile_coords(Vec2::new(10.0, 20.0) + down * h, n);
            assert!((v1 - v0 - 1.0).abs() < 1e-3, "{deg}° : {}", v1 - v0);
        }
    }

    #[test]
    fn les_tuiles_ont_la_largeur_voulue_et_les_joints_sont_decales_d_une_demi_tuile() {
        let n = pente(30.0, Vec2::new(0.0, -1.0)); // descente vers le sud
        let down = Vec2::new(n.x, -n.z).normalize();
        let side = Vec2::new(-down.y, down.x);
        let p0 = Vec2::new(5.0, 7.0);
        // Même rangée : une tuile plus loin sur le côté = u + 1.
        let (u0, v0) = tile_coords(p0, n);
        let (u1, v1) = tile_coords(p0 + side * TILE_W, n);
        assert!((u1 - u0 - 1.0).abs() < 1e-3 && (v1 - v0).abs() < 1e-3);
        // Rangée suivante (une rangée plus bas dans la pente), même abscisse latérale : le joint est décalé d'une demi-tuile.
        let h = ROW_H * 30f32.to_radians().cos();
        let (ua, va) = tile_coords(p0, n);
        let (ub, vb) = tile_coords(p0 + down * h, n);
        assert!((vb - va - 1.0).abs() < 1e-3);
        assert!((ub - ua - 0.5).abs() < 1e-3, "décalage {}", ub - ua);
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
    fn un_fichier_absent_ne_donne_pas_de_texture_et_les_textures_se_branchent() {
        assert!(load_tiling_image("assets/textures/facades/inexistant.jpg", true).is_none());
        let t = RoofTiles::new(1.0).with_textures(None, None, 9.0);
        assert_eq!(t.tune.w, 2.0);
        assert!(
            t.wall.is_none()
                && t.roof.is_none()
                && t.wall_normal.is_none()
                && t.roof_rough.is_none()
        );
        // Les drapeaux disent quelles textures existent (une texture absente est du blanc pour Bevy : à ne pas utiliser).
        assert_eq!((t.origin.z, t.origin.w), (0.0, 0.0));
        let set = || TextureSet {
            color: Handle::default(),
            normal: Handle::default(),
            rough: Handle::default(),
            color_mean: 0.3,
            color_rel_std: 0.1,
            rough_mean: 0.6,
        };
        let only_wall = RoofTiles::new(1.0).with_textures(Some(set()), None, 1.0);
        assert_eq!((only_wall.origin.z, only_wall.origin.w), (1.0, 0.0));
        let both = RoofTiles::new(1.0).with_textures(Some(set()), Some(set()), 1.0);
        assert!(
            both.wall_normal.is_some()
                && both.roof_rough.is_some()
                && only_wall.roof_normal.is_none()
        );
        assert_eq!((both.origin.z, both.origin.w), (1.0, 1.0));
    }

    #[test]
    fn les_statistiques_de_luminosite_et_le_gain_sont_corrects() {
        // Image unie : écart nul ; moyenne linéaire d'un gris sRGB 128 = (128/255)^2,2 ≈ 0,2195.
        let unie: Vec<u8> = (0..64).flat_map(|_| [128u8, 128, 128, 255]).collect();
        let (m, s) = luminance_stats(&unie, true);
        assert!((m - 0.2195).abs() < 2e-3 && s < 1e-4, "{m} {s}");
        // Noir et blanc en alternance (linéaire) : moyenne 0,5, écart-type relatif 1.
        let nb: Vec<u8> = (0..64)
            .flat_map(|i| {
                if i % 2 == 0 {
                    [0u8, 0, 0, 255]
                } else {
                    [255, 255, 255, 255]
                }
            })
            .collect();
        let (m, s) = luminance_stats(&nb, false);
        assert!((m - 0.5).abs() < 1e-3 && (s - 1.0).abs() < 1e-2, "{m} {s}");
        assert_eq!(luminance_stats(&[], true), (0.0, 0.0));
        // Gain : texture presque unie → gain fort mais borné à 3 ; très contrastée → gain borné à 0,5 ; valeurs folles → 1.
        assert_eq!(detail_gain(0.038, 0.12), 3.0);
        assert!((detail_gain(0.138, 0.20) - 1.449).abs() < 1e-2);
        assert_eq!(detail_gain(0.9, 0.12), 0.5);
        assert_eq!(detail_gain(f32::NAN, 0.12), 1.0);
        assert_eq!(detail_gain(0.0, 0.12), 1.0);
    }

    #[test]
    fn les_reglages_sont_bornes() {
        let t = RoofTiles::new(9.0);
        assert_eq!(t.tune.x, 2.0);
        assert_eq!(RoofTiles::new(-1.0).tune.x, 0.0);
        const { assert!(FADE_START_M < FADE_END_M) };
        assert_eq!(RoofTiles::new(DEFAULT_STRENGTH).tune.x, 1.0);
    }
}
