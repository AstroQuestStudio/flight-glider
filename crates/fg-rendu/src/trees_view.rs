//! Arbres en 3D (forêts de la BD TOPO de l'IGN) : dans un rayon de 1,2 km autour de la caméra, des arbres simples (feuillus en
//! bipyramide, conifères en cône) sont éparpillés de façon déterministe dans les zones de végétation (`fg_zone::vegetation`)
//! et fusionnés en un maillage par cellule de 400 m, créé à la volée comme le bâti.
//!
//! Version volontairement simple : formes à facettes, une couleur par arbre, pas de tronc, pas de balancement. Au-delà du
//! rayon, la forêt reste visible sur la photo aérienne. Les données viennent de `tools/telecharger-sols.ps1` (dossier
//! `data/vegetation`) ; absentes : rien n'est affiché. Les hauteurs et formes sont des valeurs d'essai, NON VÉRIFIÉES.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use bevy::{
    asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology,
};
use fg_sim::fg_base::{DVec3, Ground, hash_cell, unit};
use fg_sim::fg_zone::vegetation::{Forest, Tree, forest_grid, scatter_trees};

use crate::{CameraSim, RenderOrigin, TerrainSeed, to_render};

/// Côté d'une cellule (m), rayon d'affichage par défaut (m) et espacement moyen des arbres (m).
const CELL: f64 = 400.0;
pub const DEFAULT_RADIUS: f64 = 1_200.0;
const SPACING: f64 = 14.0;
/// Cellules fabriquées par image (le reste attend l'image suivante).
const BUILD_PER_FRAME: usize = 1;
/// Enfoncement du pied de l'arbre dans le sol (m) : le relief de 25 m et le maillage du terrain ne coïncident pas.
const EMBED: f64 = 1.5;
const SIDES: usize = 6;

/// Faces d'un icosaèdre (indices dans `ICO`) : couronne des feuillus.
const ICO_FACES: [[usize; 3]; 20] = [
    [0, 11, 5],
    [0, 5, 1],
    [0, 1, 7],
    [0, 7, 10],
    [0, 10, 11],
    [1, 5, 9],
    [5, 11, 4],
    [11, 10, 2],
    [10, 7, 6],
    [7, 1, 8],
    [3, 9, 4],
    [3, 4, 2],
    [3, 2, 6],
    [3, 6, 8],
    [3, 8, 9],
    [4, 9, 5],
    [2, 4, 11],
    [6, 2, 10],
    [8, 6, 7],
    [9, 8, 1],
];

/// Sommets d'un icosaèdre de rayon 1 (les trois rectangles d'or, normalisés).
fn ico_vertices() -> [[f32; 3]; 12] {
    let t = (1.0 + 5f32.sqrt()) / 2.0;
    let n = (1.0 + t * t).sqrt();
    let (a, b) = (1.0 / n, t / n);
    [
        [-a, b, 0.0],
        [a, b, 0.0],
        [-a, -b, 0.0],
        [a, -b, 0.0],
        [0.0, -a, b],
        [0.0, a, b],
        [0.0, -a, -b],
        [0.0, a, -b],
        [b, 0.0, -a],
        [b, 0.0, a],
        [-b, 0.0, -a],
        [-b, 0.0, a],
    ]
}

/// Forêts chargées et leur index spatial.
#[derive(Resource)]
pub struct TreesData {
    pub forests: Arc<Vec<Forest>>,
    pub cells: HashMap<(i64, i64), Vec<usize>>,
    pub radius: f64,
}

impl TreesData {
    pub fn new(forests: Vec<Forest>, radius: f64) -> Self {
        let cells = forest_grid(&forests, CELL);
        Self {
            forests: Arc::new(forests),
            cells,
            radius,
        }
    }
}

#[derive(Resource, Default)]
pub struct TreesView {
    material: Handle<StandardMaterial>,
    live: HashMap<(i64, i64), Entity>,
}

#[derive(Component)]
pub struct TreeCell(pub (i64, i64));

pub fn setup(mut commands: Commands, mut materials: ResMut<Assets<StandardMaterial>>) {
    let material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 1.0,
        reflectance: 0.05,
        ..default()
    });
    commands.insert_resource(TreesView {
        material,
        live: HashMap::new(),
    });
}

fn cell_center(c: (i64, i64)) -> [f64; 2] {
    [(c.0 as f64 + 0.5) * CELL, (c.1 as f64 + 0.5) * CELL]
}

/// Maillage fusionné (positions, normales à facettes, couleurs) en construction.
#[derive(Default)]
struct Soup {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Soup {
    fn tri(&mut self, a: [f32; 3], b: [f32; 3], c: [f32; 3], color: [f32; 4]) {
        let (u, v) = (
            [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
            [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
        );
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-12);
        let n = [n[0] / len, n[1] / len, n[2] / len];
        let base = self.positions.len() as u32;
        for p in [a, b, c] {
            self.positions.push(p);
            self.normals.push(n);
            self.colors.push(color);
        }
        self.indices.extend_from_slice(&[base, base + 1, base + 2]);
    }
}

/// Couleur d'un arbre : vert propre à chaque espèce, variation de ± 12 % par hachage de la position (jamais de hasard).
fn tree_color(t: &Tree) -> [f32; 4] {
    let h = hash_cell(
        23,
        (t.x * 0.5).floor() as i64,
        (t.y * 0.5).floor() as i64,
        0,
    );
    let k = 0.88 + 0.24 * unit(h) as f32;
    let base = if t.kind == 1 {
        [0.10, 0.22, 0.13]
    } else {
        [0.20, 0.34, 0.12]
    };
    [base[0] * k, base[1] * k, base[2] * k, 1.0]
}

/// Ajoute un arbre : conifère = cône, feuillu = bipyramide (couronne plus large à mi-hauteur). `foot` est le pied de
/// l'arbre dans le repère de rendu local de la cellule (y haut).
fn add_tree(soup: &mut Soup, t: &Tree, foot: [f32; 3]) {
    let h = t.height_m as f32;
    let color = tree_color(t);
    let ring = |r: f32, y: f32, phase: f32| -> [[f32; 3]; SIDES] {
        std::array::from_fn(|i| {
            let a = phase + i as f32 / SIDES as f32 * std::f32::consts::TAU;
            [foot[0] + r * a.cos(), foot[1] + y, foot[2] + r * a.sin()]
        })
    };
    let phase = unit(hash_cell(29, (t.x * 0.7) as i64, (t.y * 0.7) as i64, 1)) as f32
        * std::f32::consts::TAU;
    if t.kind == 1 {
        let base = ring(0.22 * h, 0.12 * h, phase);
        let apex = [foot[0], foot[1] + h, foot[2]];
        for i in 0..SIDES {
            soup.tri(base[i], base[(i + 1) % SIDES], apex, color);
        }
    } else {
        // Feuillu : icosaèdre aplati (rayon horizontal 0,36 h, vertical 0,42 h), chaque sommet légèrement tiré par un
        // hachage de la position pour que deux arbres ne se ressemblent pas.
        let centre = [foot[0], foot[1] + 0.62 * h, foot[2]];
        let verts = ico_vertices();
        let p: Vec<[f32; 3]> = verts
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let j = 0.85
                    + 0.30
                        * unit(hash_cell(
                            31,
                            (t.x * 0.9) as i64,
                            (t.y * 0.9) as i64,
                            i as i64,
                        )) as f32;
                let (c, s) = (phase.cos(), phase.sin());
                let (x, z) = (v[0] * c - v[2] * s, v[0] * s + v[2] * c);
                [
                    centre[0] + 0.36 * h * j * x,
                    centre[1] + 0.42 * h * j * v[1],
                    centre[2] + 0.36 * h * j * z,
                ]
            })
            .collect();
        for f in ICO_FACES {
            soup.tri(p[f[0]], p[f[1]], p[f[2]], color);
        }
    }
}

/// Arbres d'une cellule, dans le repère local de la cellule (centrée sur son centre).
fn build_cell(data: &TreesData, ground: &dyn Ground, c: (i64, i64)) -> Option<Mesh> {
    let ids = data.cells.get(&c)?;
    let center = cell_center(c);
    let rect = (
        c.0 as f64 * CELL,
        c.1 as f64 * CELL,
        (c.0 + 1) as f64 * CELL,
        (c.1 + 1) as f64 * CELL,
    );
    let mut soup = Soup::default();
    for &i in ids {
        for t in scatter_trees(&data.forests[i], rect, SPACING, 1_234) {
            let gh = ground.height(t.x, t.y) - EMBED;
            // Repère de rendu : x est, y haut, z = −nord (voir `to_render`).
            let foot = [
                (t.x - center[0]) as f32,
                gh as f32,
                -((t.y - center[1]) as f32),
            ];
            let t = Tree {
                height_m: t.height_m + EMBED,
                ..t
            };
            add_tree(&mut soup, &t, foot);
        }
    }
    (!soup.indices.is_empty()).then(|| {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, soup.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, soup.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, soup.colors)
        .with_inserted_indices(Indices::U32(soup.indices))
    })
}

/// Crée les cellules proches, retire les lointaines, place chacune par rapport à l'origine de rendu.
pub fn update(
    mut commands: Commands,
    data: Res<TreesData>,
    mut view: ResMut<TreesView>,
    mut meshes: ResMut<Assets<Mesh>>,
    ts: Res<TerrainSeed>,
    cam: Res<CameraSim>,
    origin: Res<RenderOrigin>,
    mut q: Query<(&TreeCell, &mut Transform)>,
) {
    let _prof = crate::prof::scope("trees_view::update");
    if data.cells.is_empty() {
        return;
    }
    let (cx, cy) = (cam.pos.x, cam.pos.y);
    let reach = (data.radius / CELL).ceil() as i64 + 1;
    let (c0x, c0y) = ((cx / CELL).floor() as i64, (cy / CELL).floor() as i64);
    let mut wanted: Vec<((i64, i64), f64)> = Vec::new();
    for j in c0y - reach..=c0y + reach {
        for i in c0x - reach..=c0x + reach {
            let [mx, my] = cell_center((i, j));
            let d = ((mx - cx).powi(2) + (my - cy).powi(2)).sqrt();
            if d < data.radius + CELL && data.cells.contains_key(&(i, j)) {
                wanted.push(((i, j), d));
            }
        }
    }
    wanted.sort_by(|a, b| a.1.total_cmp(&b.1));
    let wanted_set: HashSet<(i64, i64)> = wanted.iter().map(|w| w.0).collect();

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
    let mut built = 0;
    for (c, _) in &wanted {
        if built >= BUILD_PER_FRAME {
            break;
        }
        if view.live.contains_key(c) {
            continue;
        }
        built += 1;
        let Some(mesh) = build_cell(&data, ts.ground.as_ref(), *c) else {
            continue;
        };
        let [mx, my] = cell_center(*c);
        let e = commands
            .spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(view.material.clone()),
                Transform::from_translation(to_render(DVec3::new(mx, my, 0.0), origin.0)),
                TreeCell(*c),
            ))
            .id();
        view.live.insert(*c, e);
    }
    for (tag, mut t) in &mut q {
        let [mx, my] = cell_center(tag.0);
        t.translation = to_render(DVec3::new(mx, my, 0.0), origin.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arbre(kind: u8) -> Tree {
        Tree {
            x: 10.0,
            y: 20.0,
            height_m: 15.0,
            kind,
        }
    }

    #[test]
    fn un_feuillu_fait_vingt_triangles_et_un_conifere_six() {
        let mut s = Soup::default();
        add_tree(&mut s, &arbre(0), [0.0, 0.0, 0.0]);
        assert_eq!(s.indices.len(), 20 * 3);
        let mut c = Soup::default();
        add_tree(&mut c, &arbre(1), [0.0, 0.0, 0.0]);
        assert_eq!(c.indices.len(), SIDES * 3);
    }

    #[test]
    fn les_normales_sont_unitaires_et_les_hauteurs_respectees() {
        for kind in [0, 1] {
            let mut s = Soup::default();
            add_tree(&mut s, &arbre(kind), [0.0, 5.0, 0.0]);
            for n in &s.normals {
                let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                assert!((l - 1.0).abs() < 1e-4, "normale {n:?}");
            }
            let top = s.positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
            // Conifère : sommet exact (5 + 15). Feuillu : couronne irrégulière, sommet entre 0,95 h et 1,15 h.
            if kind == 1 {
                assert!((top - 20.0).abs() < 1e-4, "sommet à {top}");
            } else {
                assert!(
                    (5.0 + 0.95 * 15.0..=5.0 + 1.15 * 15.0).contains(&top),
                    "sommet à {top}"
                );
            }
            assert!(s.positions.iter().all(|p| p[1] >= 5.0));
        }
    }

    #[test]
    fn la_couleur_est_deterministe_et_verte() {
        let a = tree_color(&arbre(0));
        assert_eq!(a, tree_color(&arbre(0)));
        assert!(a[1] > a[0] && a[1] > a[2]);
        let c = tree_color(&arbre(1));
        assert!(c[1] > c[0] && c[1] > c[2]);
    }
}
