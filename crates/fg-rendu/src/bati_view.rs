//! Bâti en 3D (BD TOPO de l'IGN) : les bâtiments proches de la caméra sont extrudés (murs et toit plat) et fusionnés
//! en un maillage par cellule de 400 m, créé à la volée et retiré quand la caméra s'éloigne.
//!
//! Version simple : toits à deux pans pour les petites maisons rectangulaires (hypothèse de forme, la BD TOPO ne donne que
//! l'emprise et la hauteur), toits plats sinon ; murs crème et toits teintés par bâtiment ; pas de textures de façade.
//! Les données viennent de `tools/telecharger-bati.ps1` (dossier `data/bati`), absentes : rien n'est affiché.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    mesh::Indices,
    prelude::*,
    render::render_resource::{Extent3d, PrimitiveTopology, TextureDimension, TextureFormat},
};
use fg_sim::fg_base::{DVec3, Ground};
use fg_sim::fg_zone::bati::{
    Building, BuildingMesh, ROLE_BRICK, ROLE_DOOR, ROLE_GLASS, centroid, extrude_at,
    extrude_detailed_at, extrude_roofed_at, grid, merge,
};

use crate::toits_tuiles::{BuildingMaterial, DEFAULT_STRENGTH as DEFAULT_TILE_STRENGTH, RoofTiles};
use crate::{CameraSim, RenderOrigin, TerrainSeed, to_render};

/// Côté d'une cellule (m) et rayon d'affichage autour de la caméra (m).
const CELL: f64 = 400.0;
pub const DEFAULT_RADIUS: f64 = 4_500.0;
/// Rayon (m) du palier de détail proche, mesuré au centre de la cellule, et marge d'hystérésis (m) contre les bascules répétées.
pub const DETAIL_RADIUS: f64 = 600.0;
const DETAIL_HYSTERESIS: f64 = 120.0;

/// Distance (m) du point `(x, y)` au **bord** de la cellule carrée de côté `cell` centrée en `centre` (0 si le point est dedans) :
/// c'est elle qui décide du palier de détail, pas la distance au centre (des objets tout proches peuvent se trouver dans une
/// cellule dont le centre est à plus d'un demi-côté).
pub fn rect_distance(x: f64, y: f64, centre: [f64; 2], cell: f64) -> f64 {
    let dx = ((x - centre[0]).abs() - cell * 0.5).max(0.0);
    let dy = ((y - centre[1]).abs() - cell * 0.5).max(0.0);
    dx.hypot(dy)
}

/// Palier de détail d'une cellule à la distance `d` : 0 proche (détaillé), 1 loin. Une cellule déjà détaillée le reste jusqu'à
/// `rayon + hystérésis`, une cellule simple ne passe en détail qu'en dessous de `rayon − hystérésis`.
pub fn pick_lod(d: f64, current: Option<u8>, detail_radius: f64) -> u8 {
    if detail_radius <= 0.0 {
        return 1;
    }
    let limit = match current {
        Some(0) => detail_radius + DETAIL_HYSTERESIS,
        _ => detail_radius - DETAIL_HYSTERESIS,
    };
    u8::from(d >= limit)
}
/// Nombre maximal de cellules fabriquées par image (le reste attend l'image suivante).
const BUILD_PER_FRAME: usize = 1;
/// Enfoncement dans le sol (m) : le relief de 25 m et le maillage du terrain ne coïncident pas exactement.
const EMBED: f64 = 3.0;

/// Bâtiments chargés et leur index spatial.
#[derive(Resource)]
pub struct BatiData {
    pub buildings: Arc<Vec<Building>>,
    pub cells: HashMap<(i64, i64), Vec<usize>>,
    /// Rayon d'affichage autour de la caméra (m) : `--rayon-bati`.
    pub radius: f64,
    /// `--toits-plats` : tous les toits plats (comparaison de coût, ou goût).
    pub flat_roofs: bool,
    /// Rayon (m) du palier de détail proche (maisons détaillées) : `--rayon-detail-bati`, 0 pour le couper.
    pub detail_radius: f64,
}

impl BatiData {
    pub fn new(buildings: Vec<Building>, radius: f64) -> Self {
        let cells = grid(&buildings, CELL);
        Self {
            buildings: Arc::new(buildings),
            cells,
            radius,
            flat_roofs: false,
            detail_radius: DETAIL_RADIUS,
        }
    }
}

#[derive(Resource, Default)]
pub struct BatiView {
    material: Handle<BuildingMaterial>,
    /// Cellules créées : entité et palier de détail (0 = proche détaillé, 1 = simple).
    live: HashMap<(i64, i64), (Entity, u8)>,
}

#[derive(Component)]
pub struct BatiCell(pub (i64, i64));

/// Côté (px) de la texture de façade : une travée en largeur, un étage en hauteur.
const FACADE_SIDE: usize = 64;

/// Couleur d'un texel de la tuile de façade (sRGB 0..255) : mur blanc (la couleur du bâtiment vient des sommets), une
/// fenêtre de verre bleuté avec un reflet de ciel en haut, un cadre clair et une ligne d'ombre sous l'appui. `x` et `y`
/// en fractions de la tuile (`y` vers le bas). Le point [`fg_sim::fg_zone::bati::PLAIN_UV`] tombe sur du mur blanc.
fn facade_texel(x: f32, y: f32) -> [u8; 3] {
    let inside = |x0: f32, x1: f32, y0: f32, y1: f32| x >= x0 && x <= x1 && y >= y0 && y <= y1;
    if inside(0.30, 0.70, 0.32, 0.76) {
        // Verre : plus clair en haut (reflet du ciel), plus sombre en bas (intérieur).
        let k = (y - 0.32) / 0.44;
        let c = |top: f32, bottom: f32| (top + (bottom - top) * k) as u8;
        [c(112.0, 52.0), c(138.0, 64.0), c(168.0, 82.0)]
    } else if inside(0.26, 0.74, 0.28, 0.80) {
        // Cadre.
        [236, 234, 228]
    } else if inside(0.19, 0.26, 0.30, 0.78) || inside(0.74, 0.81, 0.30, 0.78) {
        // Volets de part et d'autre de la fenêtre (vert-gris : teinte d'essai, pas relevée sur des façades réelles).
        [96, 118, 104]
    } else if inside(0.24, 0.76, 0.80, 0.86) {
        // Ombre portée sous l'appui de fenêtre.
        [196, 192, 184]
    } else {
        [255, 255, 255]
    }
}

/// Texture de façade avec chaîne de mipmaps complète (filtrage dans l'espace linéaire : à distance, les fenêtres se
/// fondent en un gris moyen au lieu de scintiller).
fn facade_image() -> Image {
    let side = FACADE_SIDE;
    let levels = side.ilog2() as usize + 1;
    let to_lin = |v: u8| (f32::from(v) / 255.0).powf(2.2);
    let to_srgb = |v: f32| (v.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8;
    // Niveau 0 : échantillonnage au centre du texel.
    let mut cur: Vec<[u8; 3]> = (0..side * side)
        .map(|i| {
            facade_texel(
                ((i % side) as f32 + 0.5) / side as f32,
                ((i / side) as f32 + 0.5) / side as f32,
            )
        })
        .collect();
    let mut data: Vec<u8> = Vec::new();
    let mut s = side;
    for level in 0..levels {
        data.extend(cur.iter().flat_map(|c| [c[0], c[1], c[2], 255]));
        if level + 1 == levels {
            break;
        }
        let n = s / 2;
        cur = (0..n * n)
            .map(|i| {
                let (x, y) = ((i % n) * 2, (i / n) * 2);
                let mut out = [0u8; 3];
                for (ch, o) in out.iter_mut().enumerate() {
                    let sum: f32 = [(0, 0), (1, 0), (0, 1), (1, 1)]
                        .iter()
                        .map(|(dx, dy)| to_lin(cur[(y + dy) * s + x + dx][ch]))
                        .sum();
                    *o = to_srgb(sum / 4.0);
                }
                out
            })
            .collect();
        s = n;
    }
    let mut image = Image::new(
        Extent3d {
            width: side as u32,
            height: side as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data[..side * side * 4].to_vec(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.mip_level_count = levels as u32;
    image.data = Some(data);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        anisotropy_clamp: 8,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

pub fn setup(
    mut commands: Commands,
    mut materials: ResMut<Assets<BuildingMaterial>>,
    mut images: ResMut<Assets<Image>>,
    args: Res<crate::Args>,
) {
    let base = StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: (!args.no_facades).then(|| images.add(facade_image())),
        perceptual_roughness: 0.9,
        reflectance: 0.1,
        ..default()
    };
    // Textures libres (CC0, ambientCG) de mur et de toit : absentes ou `--sans-textures-libres`, le détail est simplement omis.
    // Un jeu est complet (couleur, normale, rugosité) ou absent : un jeu incomplet est ignoré.
    // Le catalogue 2K (`tools/telecharger-textures.ps1`, hors git) est préféré quand il est présent ; sinon les fichiers 1K versionnés.
    let load_set = |dir: &str, name: &str, images: &mut Assets<Image>| {
        use crate::toits_tuiles::{TextureSet, load_tiling_image_stats};
        let (color, color_mean, color_rel_std) =
            load_tiling_image_stats(&format!("{dir}/{name}_color.jpg"), true)?;
        let (normal, _, _) = load_tiling_image_stats(&format!("{dir}/{name}_normal.jpg"), false)?;
        let (rough, rough_mean, _) =
            load_tiling_image_stats(&format!("{dir}/{name}_rugosite.jpg"), false)?;
        Some(TextureSet {
            color: images.add(color),
            normal: images.add(normal),
            rough: images.add(rough),
            color_mean,
            color_rel_std,
            rough_mean,
        })
    };
    let pick = |catalogue_id: &str, small: &str, images: &mut Assets<Image>| {
        if args.no_free_textures {
            return None;
        }
        let cat = format!("assets/textures/catalogue/{catalogue_id}");
        load_set(&cat, catalogue_id, images)
            .or_else(|| load_set("assets/textures/facades", small, images))
    };
    let wall = pick("PaintedPlaster017", "enduit", &mut images);
    let roof = pick("RoofingTiles014A", "tuiles", &mut images);
    let material = materials.add(BuildingMaterial {
        base,
        extension: RoofTiles::new(if args.no_tiles {
            0.0
        } else {
            DEFAULT_TILE_STRENGTH
        })
        .with_textures(wall, roof, 1.0),
    });
    commands.insert_resource(BatiView {
        material,
        live: HashMap::new(),
    });
}

fn cell_center(c: (i64, i64)) -> [f64; 2] {
    [(c.0 as f64 + 0.5) * CELL, (c.1 as f64 + 0.5) * CELL]
}

/// Palette de teintes (RGB 0..1) : gris, ardoise, crème, tuile, béton clair. Teintes d'essai, choisies par hachage de la
/// position du bâtiment (jamais de hasard : mêmes bâtiments, mêmes couleurs).
const PALETTE: [[f32; 3]; 6] = [
    [0.74, 0.73, 0.70],
    [0.42, 0.44, 0.48],
    [0.86, 0.82, 0.72],
    [0.66, 0.38, 0.30],
    [0.80, 0.80, 0.78],
    [0.58, 0.55, 0.50],
];

fn building_color(x: f64, y: f64) -> [f32; 4] {
    let h = fg_sim::fg_base::hash_cell(17, (x * 0.5).floor() as i64, (y * 0.5).floor() as i64, 0);
    let c = PALETTE[(h % PALETTE.len() as u64) as usize];
    // Légère variation de luminosité (± 6 %).
    let k = 0.94 + 0.12 * fg_sim::fg_base::unit(h >> 8) as f32;
    [c[0] * k, c[1] * k, c[2] * k, 1.0]
}

/// Murs (enduits courants de la région, teintes d'essai NON VÉRIFIÉES) : crème, blanc cassé, ocre, rose pâle, gris clair,
/// jaune pâle, beige. Un enduit par bâtiment, choisi par hachage de sa position (jamais de hasard).
const WALLS: [[f32; 3]; 7] = [
    [0.84, 0.80, 0.72],
    [0.88, 0.87, 0.83],
    [0.80, 0.70, 0.52],
    [0.82, 0.70, 0.64],
    [0.74, 0.74, 0.72],
    [0.86, 0.80, 0.60],
    [0.78, 0.76, 0.66],
];

/// Toits plats (gravillons, membranes, bitume, zinc) : surtout des gris clairs, rarement un bitume sombre (teintes d'essai).
const FLAT_ROOFS: [[f32; 3]; 8] = [
    [0.62, 0.62, 0.60],
    [0.56, 0.55, 0.52],
    [0.66, 0.63, 0.57],
    [0.50, 0.51, 0.52],
    [0.70, 0.70, 0.68],
    [0.60, 0.58, 0.54],
    [0.46, 0.47, 0.49],
    [0.48, 0.49, 0.52],
];

/// Couleur d'un sommet selon la pente de sa face (`ny` = composante verticale de la normale) : murs enduits (une teinte par
/// bâtiment), pans de toit en tuiles (terre cuite, brun ou ardoise selon le bâtiment), toit plat gris.
fn face_color(_base: [f32; 4], ny: f32, x: f64, y: f64) -> [f32; 4] {
    const TILES: [[f32; 3]; 3] = [[0.60, 0.31, 0.22], [0.46, 0.34, 0.28], [0.36, 0.38, 0.42]];
    let cell = ((x * 0.5).floor() as i64, (y * 0.5).floor() as i64);
    // ± 6 % de luminosité par bâtiment.
    let bright = |h: u64| 0.94 + 0.12 * fg_sim::fg_base::unit(h >> 8) as f32;
    if ny > 0.99 {
        // Toit plat (immeubles, entrepôts, maisons modernes).
        let h = fg_sim::fg_base::hash_cell(37, cell.0, cell.1, 0);
        let c = FLAT_ROOFS[(h % FLAT_ROOFS.len() as u64) as usize];
        let k = bright(h);
        [c[0] * k, c[1] * k, c[2] * k, 1.0]
    } else if ny > 0.3 {
        // Pan incliné : la tuile dépend du bâtiment (même hachage que sa couleur), jamais du sommet.
        let h = fg_sim::fg_base::hash_cell(29, cell.0, cell.1, 0);
        let t = TILES[(h % TILES.len() as u64) as usize];
        let k = bright(h);
        [t[0] * k, t[1] * k, t[2] * k, 1.0]
    } else {
        // Mur : l'enduit du bâtiment.
        let h = fg_sim::fg_base::hash_cell(31, cell.0, cell.1, 0);
        let c = WALLS[(h % WALLS.len() as u64) as usize];
        let k = bright(h);
        [c[0] * k, c[1] * k, c[2] * k, 1.0]
    }
}

/// Maillage fusionné de tous les bâtiments d'une cellule, centré sur le centre de la cellule, avec une couleur de
/// sommet par bâtiment.
fn build_cell(
    data: &BatiData,
    ground: &dyn Ground,
    c: (i64, i64),
    lod: u8,
) -> Option<(BuildingMesh, Vec<[f32; 4]>)> {
    let ids = data.cells.get(&c)?;
    let center = cell_center(c);
    let mut colors: Vec<[f32; 4]> = Vec::new();
    let meshes: Vec<BuildingMesh> = ids
        .iter()
        .map(|&i| {
            let b = &data.buildings[i];
            let [cx, cy] = centroid(&b.footprint);
            let gh = ground.height(cx, cy) - EMBED;
            // Le bâtiment est enfoncé de EMBED : on rallonge d'autant pour garder sa hauteur réelle.
            let taller = Building {
                footprint: b.footprint.clone(),
                height: b.height + EMBED,
                ground: b.ground,
            };
            let m = if data.flat_roofs {
                extrude_at(&taller, gh, center)
            } else if lod == 0 {
                // Proche : débord de toit, cheminée, porte (le sol visible est à `gh + EMBED`).
                extrude_detailed_at(&taller, gh, center, gh + EMBED)
            } else {
                extrude_roofed_at(&taller, gh, center)
            };
            let base = building_color(cx, cy);
            let ground_vis = (gh + EMBED) as f32;
            colors.extend(m.normals.iter().enumerate().map(|(k, n)| {
                let mut c = match m.roles.get(k).copied().unwrap_or(0) {
                    ROLE_BRICK => [0.55, 0.26, 0.19, 1.0],
                    ROLE_DOOR => [0.28, 0.19, 0.12, 1.0],
                    ROLE_GLASS => [0.14, 0.19, 0.27, 1.0],
                    _ => face_color(base, n[1], cx, cy),
                };
                // Occlusion ambiante de contact au pied des murs (0 GPU cost, ancre le bâti au sol).
                if n[1].abs() < 0.5 {
                    let h_above = (m.positions[k][1] - ground_vis).max(0.0);
                    let ao = 0.78 + 0.22 * (h_above / 3.5).min(1.0);
                    c[0] *= ao;
                    c[1] *= ao;
                    c[2] *= ao;
                }
                c
            }));
            m
        })
        .collect();
    let m = merge(&meshes);
    (!m.indices.is_empty() && colors.len() == m.positions.len()).then_some((m, colors))
}

fn to_bevy(m: BuildingMesh, colors: Vec<[f32; 4]>) -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, m.positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, m.normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, m.uvs)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(m.indices))
}

/// Crée les cellules proches, retire les lointaines, place chacune par rapport à l'origine de rendu.
pub fn update(
    mut commands: Commands,
    data: Res<BatiData>,
    mut view: ResMut<BatiView>,
    mut meshes: ResMut<Assets<Mesh>>,
    ts: Res<TerrainSeed>,
    cam: Res<CameraSim>,
    origin: Res<RenderOrigin>,
    mut q: Query<(&BatiCell, &mut Transform)>,
) {
    let _prof = crate::prof::scope("bati_view::update");
    if data.cells.is_empty() {
        return;
    }
    let (cx, cy) = (cam.pos.x, cam.pos.y);
    let radius = data.radius;
    let reach = (radius / CELL).ceil() as i64 + 1;
    let (c0x, c0y) = ((cx / CELL).floor() as i64, (cy / CELL).floor() as i64);
    let mut wanted: Vec<((i64, i64), f64)> = Vec::new();
    for j in c0y - reach..=c0y + reach {
        for i in c0x - reach..=c0x + reach {
            let [mx, my] = cell_center((i, j));
            let d = ((mx - cx).powi(2) + (my - cy).powi(2)).sqrt();
            if d < radius + CELL && data.cells.contains_key(&(i, j)) {
                wanted.push(((i, j), d));
            }
        }
    }
    wanted.sort_by(|a, b| a.1.total_cmp(&b.1));
    let wanted_set: HashSet<(i64, i64)> = wanted.iter().map(|w| w.0).collect();

    // Retirer ce qui est trop loin.
    let far: Vec<(i64, i64)> = view
        .live
        .keys()
        .filter(|k| !wanted_set.contains(k))
        .copied()
        .collect();
    for k in far {
        if let Some((e, _)) = view.live.remove(&k) {
            commands.entity(e).despawn();
        }
    }
    // Fabriquer les plus proches d'abord.
    let mut built = 0;
    for (c, _) in &wanted {
        if built >= BUILD_PER_FRAME {
            break;
        }
        let current = view.live.get(c).map(|x| x.1);
        let d = rect_distance(cx, cy, cell_center(*c), CELL);
        let lod = pick_lod(d, current, data.detail_radius);
        if current == Some(lod) {
            continue;
        }
        built += 1;
        // Changement de palier : l'ancien maillage disparaît quand le nouveau est prêt (jamais de trou).
        let Some((m, colors)) = build_cell(&data, ts.ground.as_ref(), *c, lod) else {
            continue;
        };
        if let Some((old, _)) = view.live.remove(c) {
            commands.entity(old).despawn();
        }
        let [mx, my] = cell_center(*c);
        let mut ec = commands.spawn((
            Mesh3d(meshes.add(to_bevy(m, colors))),
            MeshMaterial3d(view.material.clone()),
            Transform::from_translation(to_render(DVec3::new(mx, my, 0.0), origin.0)),
            BatiCell(*c),
        ));
        if d > 1_200.0 {
            ec.insert(bevy::light::NotShadowCaster);
        }
        let e = ec.id();
        view.live.insert(*c, (e, lod));
    }
    // Replacer (l'origine de rendu bouge quand le planeur s'éloigne de 6 km).
    for (tag, mut t) in &mut q {
        let [mx, my] = cell_center(tag.0);
        t.translation = to_render(DVec3::new(mx, my, 0.0), origin.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_texture_de_facade_a_ses_mipmaps_une_fenetre_et_un_point_uni() {
        let im = facade_image();
        let side = FACADE_SIDE;
        let levels = side.ilog2() as usize + 1;
        assert_eq!(im.texture_descriptor.mip_level_count as usize, levels);
        // Toutes les mipmaps : 64² + 32² + ... + 1.
        let want: usize = (0..levels).map(|k| (side >> k) * (side >> k) * 4).sum();
        assert_eq!(im.data.as_ref().unwrap().len(), want);
        let px = |x: usize, y: usize| {
            let d = im.data.as_ref().unwrap();
            let i = (y * side + x) * 4;
            [d[i], d[i + 1], d[i + 2]]
        };
        // Le point sans fenêtre est du mur blanc ; le centre de la fenêtre est du verre sombre et bleuté.
        let [u, v] = fg_sim::fg_zone::bati::PLAIN_UV;
        assert_eq!(
            px((u * side as f32) as usize, (v * side as f32) as usize),
            [255, 255, 255]
        );
        let glass = px(side / 2, (0.55 * side as f32) as usize);
        assert!(glass[2] > glass[0] && glass[0] < 140, "{glass:?}");
        // Dernier niveau (1 texel) : gris moyen, plus sombre que le mur mais pas noir.
        let d = im.data.as_ref().unwrap();
        let last = &d[d.len() - 4..d.len() - 1];
        assert!(last.iter().all(|c| (200..255).contains(c)), "{last:?}");
    }

    #[test]
    fn la_distance_au_bord_de_la_cellule_est_nulle_dedans_et_exacte_dehors() {
        let c = [200.0, 200.0]; // cellule de 400 m : de 0 à 400
        assert_eq!(rect_distance(10.0, 390.0, c, 400.0), 0.0);
        assert_eq!(rect_distance(0.0, 0.0, c, 400.0), 0.0);
        // À l'est : 100 m au-delà du bord (x = 500) ; au coin : racine de 3² + 4².
        assert!((rect_distance(500.0, 200.0, c, 400.0) - 100.0).abs() < 1e-9);
        assert!((rect_distance(403.0, 404.0, c, 400.0) - 5.0).abs() < 1e-9);
        // Un point à 150 m du centre mais dans la cellule est à 0 du bord (le centre aurait dit 150 m).
        assert_eq!(rect_distance(350.0, 200.0, c, 400.0), 0.0);
    }

    #[test]
    fn le_palier_de_detail_a_une_hysteresis_et_se_coupe() {
        let r = 600.0;
        // Cellule neuve : détaillée sous 480 m, simple au-delà.
        assert_eq!(pick_lod(300.0, None, r), 0);
        assert_eq!(pick_lod(500.0, None, r), 1);
        // Cellule détaillée : le reste jusqu'à 720 m.
        assert_eq!(pick_lod(700.0, Some(0), r), 0);
        assert_eq!(pick_lod(730.0, Some(0), r), 1);
        // Cellule simple : ne revient en détail qu'en dessous de 480 m (pas de bascule entre 480 et 720).
        assert_eq!(pick_lod(600.0, Some(1), r), 1);
        assert_eq!(pick_lod(470.0, Some(1), r), 0);
        // Rayon nul : jamais de détail.
        assert_eq!(pick_lod(0.0, None, 0.0), 1);
        assert_eq!(pick_lod(0.0, Some(0), -5.0), 1);
    }
}
