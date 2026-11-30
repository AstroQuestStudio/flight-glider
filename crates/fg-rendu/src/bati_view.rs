//! Bâti en 3D (BD TOPO de l'IGN) : les bâtiments proches de la caméra sont extrudés (murs et toit plat) et fusionnés
//! en un maillage par cellule de 400 m, créé à la volée et retiré quand la caméra s'éloigne.
//!
//! Version simple : toits à deux pans pour les petites maisons rectangulaires (hypothèse de forme, la BD TOPO ne donne que
//! l'emprise et la hauteur), toits plats sinon ; murs crème et toits teintés par bâtiment ; pas de textures de façade.
//! Les données viennent de `tools/telecharger-bati.ps1` (dossier `data/bati`), absentes : rien n'est affiché.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use bevy::{
    asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology,
};
use fg_sim::fg_base::{DVec3, Ground};
use fg_sim::fg_zone::bati::{
    Building, BuildingMesh, centroid, extrude_at, extrude_roofed_at, grid, merge,
};

use crate::{CameraSim, RenderOrigin, TerrainSeed, to_render};

/// Côté d'une cellule (m) et rayon d'affichage autour de la caméra (m).
const CELL: f64 = 400.0;
pub const DEFAULT_RADIUS: f64 = 4_500.0;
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
}

impl BatiData {
    pub fn new(buildings: Vec<Building>, radius: f64) -> Self {
        let cells = grid(&buildings, CELL);
        Self {
            buildings: Arc::new(buildings),
            cells,
            radius,
            flat_roofs: false,
        }
    }
}

#[derive(Resource, Default)]
pub struct BatiView {
    material: Handle<StandardMaterial>,
    live: HashMap<(i64, i64), Entity>,
}

#[derive(Component)]
pub struct BatiCell(pub (i64, i64));

pub fn setup(mut commands: Commands, mut materials: ResMut<Assets<StandardMaterial>>) {
    let material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.9,
        reflectance: 0.1,
        ..default()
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

/// Couleur d'un sommet selon la pente de sa face (`ny` = composante verticale de la normale) : murs crème (légèrement teintés
/// par la couleur du bâtiment), pans de toit en tuiles (terre cuite, brun ou ardoise selon le bâtiment), toit plat inchangé.
fn face_color(base: [f32; 4], ny: f32, x: f64, y: f64) -> [f32; 4] {
    const WALL: [f32; 3] = [0.84, 0.80, 0.72];
    const TILES: [[f32; 3]; 3] = [[0.60, 0.31, 0.22], [0.46, 0.34, 0.28], [0.36, 0.38, 0.42]];
    if ny > 0.99 {
        // Toit plat (immeubles, entrepôts) : la couleur du bâtiment.
        base
    } else if ny > 0.3 {
        // Pan incliné : la tuile dépend du bâtiment (même hachage que sa couleur), jamais du sommet.
        let h =
            fg_sim::fg_base::hash_cell(29, (x * 0.5).floor() as i64, (y * 0.5).floor() as i64, 0);
        let t = TILES[(h % TILES.len() as u64) as usize];
        // Légère variation de luminosité par bâtiment (± 6 %), reprise de la couleur de base.
        let k = 0.94 + 0.12 * (base[0] + base[1] + base[2]).fract();
        [t[0] * k, t[1] * k, t[2] * k, 1.0]
    } else {
        // Mur : crème, avec un quart de la couleur du bâtiment pour varier les façades.
        let m = |i: usize| WALL[i] * 0.75 + base[i] * 0.25;
        [m(0), m(1), m(2), 1.0]
    }
}

/// Maillage fusionné de tous les bâtiments d'une cellule, centré sur le centre de la cellule, avec une couleur de
/// sommet par bâtiment.
fn build_cell(
    data: &BatiData,
    ground: &dyn Ground,
    c: (i64, i64),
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
            } else {
                extrude_roofed_at(&taller, gh, center)
            };
            let base = building_color(cx, cy);
            colors.extend(m.normals.iter().map(|n| face_color(base, n[1], cx, cy)));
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
        if let Some(e) = view.live.remove(&k) {
            commands.entity(e).despawn();
        }
    }
    // Fabriquer les plus proches d'abord.
    let mut built = 0;
    for (c, _) in &wanted {
        if built >= BUILD_PER_FRAME {
            break;
        }
        if view.live.contains_key(c) {
            continue;
        }
        built += 1;
        let Some((m, colors)) = build_cell(&data, ts.ground.as_ref(), *c) else {
            continue;
        };
        let [mx, my] = cell_center(*c);
        let e = commands
            .spawn((
                Mesh3d(meshes.add(to_bevy(m, colors))),
                MeshMaterial3d(view.material.clone()),
                Transform::from_translation(to_render(DVec3::new(mx, my, 0.0), origin.0)),
                BatiCell(*c),
            ))
            .id();
        view.live.insert(*c, e);
    }
    // Replacer (l'origine de rendu bouge quand le planeur s'éloigne de 6 km).
    for (tag, mut t) in &mut q {
        let [mx, my] = cell_center(tag.0);
        t.translation = to_render(DVec3::new(mx, my, 0.0), origin.0);
    }
}
