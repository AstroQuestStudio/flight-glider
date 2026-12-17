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
    asset::{RenderAssetUsages, embedded_asset},
    mesh::Indices,
    pbr::{ExtendedMaterial, MaterialExtension, MaterialPlugin},
    prelude::*,
    reflect::TypePath,
    render::render_resource::{AsBindGroup, PrimitiveTopology},
    shader::ShaderRef,
};
use fg_sim::fg_base::{DVec3, Ground, hash_cell, unit};
use fg_sim::fg_zone::vegetation::{Forest, Tree, apply_canopy, forest_grid, scatter_trees};

use crate::arbres_modeles::{TreeModels, TreeTemplate};
use crate::{CameraSim, Clock, RenderOrigin, TerrainSeed, to_render};

/// Côté d'une cellule (m), rayon d'affichage 3D (m), portée imposteurs lointains (m) et espacement moyen (m).
const CELL: f64 = 400.0;
pub const DEFAULT_RADIUS: f64 = 1_800.0;
pub const IMPOSTOR_RADIUS: f64 = 3_400.0;
/// Rayon (m) du palier de détail proche (mesuré au centre de la cellule de 400 m).
pub const DETAIL_RADIUS: f64 = 750.0;
const SPACING: f64 = 14.0;
/// Cellules fabriquées par image (le reste attend l'image suivante).
const BUILD_PER_FRAME: usize = 4;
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
    /// Rayon (m) du palier de détail proche (arbres à couronne organique et tronc) : `--rayon-detail-arbres`, 0 pour le couper.
    pub detail_radius: f64,
    /// Canopée mesurée (MNH LiDAR HD de l'IGN, `data/mnh-5m`) : hauteur réelle des arbres et clairières ; absente : hauteurs d'essai.
    pub canopy: Option<Arc<dyn Ground>>,
}

impl TreesData {
    pub fn new(forests: Vec<Forest>, radius: f64) -> Self {
        let cells = forest_grid(&forests, CELL);
        Self {
            forests: Arc::new(forests),
            cells,
            radius,
            detail_radius: DETAIL_RADIUS,
            canopy: None,
        }
    }
}

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct TreeFoliageExtension {
    #[uniform(100)]
    pub cam_fade: Vec4,
    #[uniform(100)]
    pub wind_info: Vec4,
    #[uniform(100)]
    pub flags: Vec4,
    #[texture(101)]
    #[sampler(102)]
    pub feuillus_tex: Option<Handle<Image>>,
    #[texture(103)]
    pub coniferes_tex: Option<Handle<Image>>,
}

impl MaterialExtension for TreeFoliageExtension {
    fn fragment_shader() -> ShaderRef {
        "embedded://fg_rendu/trees.wesl".into()
    }
}

pub type TreeMaterial = ExtendedMaterial<StandardMaterial, TreeFoliageExtension>;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "trees.wesl");
    app.add_plugins(MaterialPlugin::<TreeMaterial>::default());
}

#[derive(Resource, Default)]
pub struct TreesView {
    material: Handle<TreeMaterial>,
    /// Modèles d'arbres de `assets/models/arbres` ; absents : formes simples.
    models: Option<std::sync::Arc<TreeModels>>,
    /// Cellules créées : entité et palier de détail (0 = proche détaillé, 1 = simple, 2 = imposteur lointain).
    live: HashMap<(i64, i64), (Entity, u8)>,
}

#[derive(Component)]
pub struct TreeCell(pub (i64, i64));

pub fn setup(
    mut commands: Commands,
    mut materials: ResMut<Assets<TreeMaterial>>,
    asset_server: Res<AssetServer>,
) {
    let f_path = "textures/gen/foret_feuillus_canopee.jpg";
    let c_path = "textures/gen/foret_coniferes_canopee.jpg";
    let has_f = std::path::Path::new("assets").join(f_path).is_file();
    let has_c = std::path::Path::new("assets").join(c_path).is_file();
    let material = materials.add(ExtendedMaterial {
        base: StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.88,
            reflectance: 0.05,
            cull_mode: None,
            ..default()
        },
        extension: TreeFoliageExtension {
            cam_fade: Vec4::new(0.0, 0.0, 0.0, IMPOSTOR_RADIUS as f32),
            wind_info: Vec4::new(0.0, 3.0, 0.0, 750.0),
            flags: Vec4::new(
                if has_f { 1.0 } else { 0.0 },
                if has_c { 1.0 } else { 0.0 },
                0.0,
                0.0,
            ),
            feuillus_tex: has_f.then(|| asset_server.load(f_path)),
            coniferes_tex: has_c.then(|| asset_server.load(c_path)),
        },
    });
    let models =
        TreeModels::load(std::path::Path::new("assets/models/arbres")).map(std::sync::Arc::new);
    commands.insert_resource(TreesView {
        material,
        models,
        live: HashMap::new(),
    });
}

fn cell_center(c: (i64, i64)) -> [f64; 2] {
    [(c.0 as f64 + 0.5) * CELL, (c.1 as f64 + 0.5) * CELL]
}

/// Maillage fusionné (positions, normales, UVs, couleurs) en construction.
#[derive(Default)]
struct Soup {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Soup {
    /// Triangle à normales et couleurs par sommet (couronnes arrondies, dégradé de pied à sommet).
    fn smooth_tri(&mut self, v: [([f32; 3], [f32; 3], [f32; 4]); 3]) {
        self.smooth_tri_uv(v, [[0.5, 0.5]; 3]);
    }

    fn smooth_tri_uv(&mut self, v: [([f32; 3], [f32; 3], [f32; 4]); 3], uv: [[f32; 2]; 3]) {
        let base = self.positions.len() as u32;
        for ((p, n, c), t) in v.into_iter().zip(uv) {
            self.positions.push(p);
            self.normals.push(n);
            self.uvs.push(t);
            self.colors.push(c);
        }
        self.indices.extend_from_slice(&[base, base + 1, base + 2]);
    }

    fn tri(&mut self, a: [f32; 3], b: [f32; 3], c: [f32; 3], color: [f32; 4]) {
        self.tri_uv(a, b, c, [[0.5, 0.5]; 3], color);
    }

    fn tri_uv(
        &mut self,
        a: [f32; 3],
        b: [f32; 3],
        c: [f32; 3],
        uv: [[f32; 2]; 3],
        color: [f32; 4],
    ) {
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
        for (p, t) in [a, b, c].into_iter().zip(uv) {
            self.positions.push(p);
            self.normals.push(n);
            self.uvs.push(t);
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
        let (c, s) = (phase.cos(), phase.sin());
        let p: Vec<([f32; 3], [f32; 3], [f32; 4])> = verts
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
                let (x, z) = (v[0] * c - v[2] * s, v[0] * s + v[2] * c);
                let pos = [
                    centre[0] + 0.36 * h * j * x,
                    centre[1] + 0.42 * h * j * v[1],
                    centre[2] + 0.36 * h * j * z,
                ];
                let n = [x, v[1], z];
                let shade = 0.74 + 0.36 * ((v[1] + 1.0) * 0.5).clamp(0.0, 1.0);
                let col = [color[0] * shade, color[1] * shade, color[2] * shade, 1.0];
                (pos, n, col)
            })
            .collect();
        for f in ICO_FACES {
            soup.smooth_tri([p[f[0]], p[f[1]], p[f[2]]]);
        }
    }
}

/// Ajoute un arbre d'après un modèle : mis à l'échelle de la hauteur réelle, tourné d'un angle propre à l'arbre, couleurs
/// du modèle modulées de ± 12 % (comme `tree_color`). `foot` : pied de l'arbre dans le repère de rendu local de la cellule.
fn add_tree_model(soup: &mut Soup, tpl: &TreeTemplate, t: &Tree, foot: [f32; 3]) {
    let h = t.height_m as f32;
    let yaw = unit(hash_cell(29, (t.x * 0.7) as i64, (t.y * 0.7) as i64, 1)) as f32
        * std::f32::consts::TAU;
    let (cs, sn) = (yaw.cos(), yaw.sin());
    let k = 0.88
        + 0.24
            * unit(hash_cell(
                23,
                (t.x * 0.5).floor() as i64,
                (t.y * 0.5).floor() as i64,
                0,
            )) as f32;
    let base = soup.positions.len() as u32;
    let u_off = if t.kind == 1 { 2.0 } else { 0.0 };
    for ((p, n), c) in tpl.positions.iter().zip(&tpl.normals).zip(&tpl.colors) {
        soup.positions.push([
            foot[0] + h * (p[0] * cs - p[2] * sn),
            foot[1] + h * p[1],
            foot[2] + h * (p[0] * sn + p[2] * cs),
        ]);
        soup.normals
            .push([n[0] * cs - n[2] * sn, n[1], n[0] * sn + n[2] * cs]);
        soup.uvs.push([
            u_off + (0.5 + 0.42 * p[0]).clamp(0.02, 0.98),
            (0.5 + 0.42 * p[2]).clamp(0.02, 0.98),
        ]);
        soup.colors.push([c[0] * k, c[1] * k, c[2] * k, 1.0]);
    }
    soup.indices.extend(tpl.indices.iter().map(|i| base + i));
}

/// Variante de modèle d'un arbre (hachage de la position : la même partout, jamais de hasard).
fn model_pick(t: &Tree) -> u64 {
    hash_cell(53, (t.x * 0.3) as i64, (t.y * 0.3) as i64, t.kind as i64) as u64
}

/// Icosaèdre subdivisé une fois (42 sommets, 80 faces) de rayon 1, calculé une seule fois.
fn icosphere1() -> &'static (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    static CELL_: std::sync::OnceLock<(Vec<[f32; 3]>, Vec<[usize; 3]>)> =
        std::sync::OnceLock::new();
    CELL_.get_or_init(|| {
        let mut verts: Vec<[f32; 3]> = ico_vertices().to_vec();
        let mut mids: HashMap<(usize, usize), usize> = HashMap::new();
        let mut faces = Vec::with_capacity(80);
        let mut mid = |verts: &mut Vec<[f32; 3]>, a: usize, b: usize| -> usize {
            let key = (a.min(b), a.max(b));
            *mids.entry(key).or_insert_with(|| {
                let (p, q) = (verts[a], verts[b]);
                let m = [p[0] + q[0], p[1] + q[1], p[2] + q[2]];
                let l = (m[0] * m[0] + m[1] * m[1] + m[2] * m[2]).sqrt();
                verts.push([m[0] / l, m[1] / l, m[2] / l]);
                verts.len() - 1
            })
        };
        for f in ICO_FACES {
            let (ab, bc, ca) = (
                mid(&mut verts, f[0], f[1]),
                mid(&mut verts, f[1], f[2]),
                mid(&mut verts, f[2], f[0]),
            );
            faces.push([f[0], ab, ca]);
            faces.push([f[1], bc, ab]);
            faces.push([f[2], ca, bc]);
            faces.push([ab, bc, ca]);
        }
        (verts, faces)
    })
}

/// Tronc : prisme à `SIDES` faces, brun, de `foot` à `foot + height`, de rayon `r0` au pied à `r1` au sommet.
fn add_trunk(soup: &mut Soup, foot: [f32; 3], height: f32, r0: f32, r1: f32) {
    let color = [0.26, 0.17, 0.10, 1.0];
    let ring = |r: f32, y: f32| -> [[f32; 3]; SIDES] {
        std::array::from_fn(|i| {
            let a = i as f32 / SIDES as f32 * std::f32::consts::TAU;
            [foot[0] + r * a.cos(), foot[1] + y, foot[2] + r * a.sin()]
        })
    };
    let (lo, hi) = (ring(r0, 0.0), ring(r1, height));
    for i in 0..SIDES {
        let j = (i + 1) % SIDES;
        let bark_uv = [[-1.0, 0.0]; 3];
        soup.tri_uv(lo[i], lo[j], hi[j], bark_uv, color);
        soup.tri_uv(lo[i], hi[j], hi[i], bark_uv, color);
    }
}

/// Boule de feuillage : icosphère subdivisée de rayons `(rx, ry, rz)` autour de `centre`, sommets tirés par un hachage de la
/// position (silhouette irrégulière), normales radiales (rendu arrondi), plus claire au sommet qu'à la base.
fn add_blob(
    soup: &mut Soup,
    centre: [f32; 3],
    radii: [f32; 3],
    seed: (i64, i64, i64),
    color: [f32; 4],
    u_base: f32,
) {
    let (verts, faces) = icosphere1();
    let pos: Vec<([f32; 3], [f32; 3], [f32; 4], [f32; 2])> = verts
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let j =
                0.82 + 0.36 * unit(hash_cell(41, seed.0, seed.1, seed.2 * 64 + i as i64)) as f32;
            let p = [
                centre[0] + radii[0] * j * v[0],
                centre[1] + radii[1] * j * v[1],
                centre[2] + radii[2] * j * v[2],
            ];
            // Dégradé : 0,72 à la base, 1,12 au sommet.
            let shade = 0.72 + 0.20 * (v[1] + 1.0);
            let c = [color[0] * shade, color[1] * shade, color[2] * shade, 1.0];
            let uv = [u_base + 0.5 + 0.45 * v[0], 0.5 + 0.45 * v[1]];
            (p, *v, c, uv)
        })
        .collect();
    for f in faces {
        soup.smooth_tri_uv(
            [
                (pos[f[0]].0, pos[f[0]].1, pos[f[0]].2),
                (pos[f[1]].0, pos[f[1]].1, pos[f[1]].2),
                (pos[f[2]].0, pos[f[2]].1, pos[f[2]].2),
            ],
            [pos[f[0]].3, pos[f[1]].3, pos[f[2]].3],
        );
    }
}

/// Ajoute 2 cartes 2D croisées de feuillage texturé (technique pro multi-plans) pour donner du volume sans exploser les triangles.
fn add_crossed_cards(
    soup: &mut Soup,
    foot: [f32; 3],
    h: f32,
    radius: f32,
    y0: f32,
    y1: f32,
    phase: f32,
    color: [f32; 4],
    is_conif: bool,
    planes: usize,
) {
    let u_base = if is_conif { 6.0 } else { 4.0 };
    for k in 0..planes {
        let a = phase + k as f32 * std::f32::consts::PI / planes as f32;
        let (dx, dz) = (radius * a.cos(), radius * a.sin());
        let p0 = [foot[0] - dx, foot[1] + y0 * h, foot[2] - dz];
        let p1 = [foot[0] + dx, foot[1] + y0 * h, foot[2] + dz];
        let p2 = [foot[0] + dx, foot[1] + y1 * h, foot[2] + dz];
        let p3 = [foot[0] - dx, foot[1] + y1 * h, foot[2] - dz];
        soup.tri_uv(
            p0,
            p1,
            p2,
            [[u_base, 0.05], [u_base + 1.0, 0.05], [u_base + 1.0, 0.98]],
            color,
        );
        soup.tri_uv(
            p0,
            p2,
            p3,
            [[u_base, 0.05], [u_base + 1.0, 0.98], [u_base, 0.98]],
            color,
        );
    }
}

/// Imposteur lointain (4 triangles en croix) pour étirer les forêts jusqu'à l'horizon à coût quasi nul.
fn add_tree_impostor(soup: &mut Soup, t: &Tree, foot: [f32; 3]) {
    let h = t.height_m as f32;
    let color = tree_color(t);
    let phase = unit(hash_cell(29, (t.x * 0.7) as i64, (t.y * 0.7) as i64, 1)) as f32
        * std::f32::consts::TAU;
    let r = if t.kind == 1 { 0.28 * h } else { 0.42 * h };
    add_crossed_cards(soup, foot, h, r, 0.08, 1.0, phase, color, t.kind == 1, 2);
}

/// Arbre du **palier de détail proche** : feuillu = tronc et quatre boules de feuillage irrégulières aux normales radiales ;
/// conifère = tronc et trois étages de cônes à huit faces. Formes et proportions **supposées** (la BD TOPO ne donne que le
/// type et la zone), déterministes.
fn add_tree_detailed(soup: &mut Soup, t: &Tree, foot: [f32; 3]) {
    let h = t.height_m as f32;
    let color = tree_color(t);
    let phase = unit(hash_cell(29, (t.x * 0.7) as i64, (t.y * 0.7) as i64, 1)) as f32
        * std::f32::consts::TAU;
    let seed = ((t.x * 0.9) as i64, (t.y * 0.9) as i64, t.kind as i64);
    if t.kind == 1 {
        add_trunk(soup, foot, 0.30 * h, 0.030 * h, 0.018 * h);
        add_crossed_cards(soup, foot, h, 0.27 * h, 0.14, 0.96, phase, color, true, 3);
        for tier in 0..3 {
            let k = tier as f32;
            let (r, y0) = ((0.26 - 0.07 * k) * h, (0.10 + 0.24 * k) * h);
            let apex_y = (0.10 + 0.24 * k + 0.44 - 0.04 * k).min(1.0) * h;
            let sides = 8usize;
            let ring: Vec<[f32; 3]> = (0..sides)
                .map(|i| {
                    let a = phase + k + i as f32 / sides as f32 * std::f32::consts::TAU;
                    [foot[0] + r * a.cos(), foot[1] + y0, foot[2] + r * a.sin()]
                })
                .collect();
            let apex = [foot[0], foot[1] + apex_y, foot[2]];
            let shade = 0.80 + 0.14 * k;
            let c = [color[0] * shade, color[1] * shade, color[2] * shade, 1.0];
            for i in 0..sides {
                let uv = [
                    [2.0 + i as f32 / sides as f32, 0.15 + 0.2 * k],
                    [2.0 + (i + 1) as f32 / sides as f32, 0.15 + 0.2 * k],
                    [2.5, 0.95],
                ];
                soup.tri_uv(ring[i], ring[(i + 1) % sides], apex, uv, c);
            }
        }
    } else {
        add_trunk(soup, foot, 0.50 * h, 0.036 * h, 0.022 * h);
        add_crossed_cards(soup, foot, h, 0.40 * h, 0.32, 0.96, phase, color, false, 3);
        let main = [foot[0], foot[1] + 0.64 * h, foot[2]];
        add_blob(soup, main, [0.30 * h, 0.30 * h, 0.30 * h], seed, color, 0.0);
        for k in 0..3 {
            let a = phase + k as f32 * std::f32::consts::TAU / 3.0;
            let dy = (0.50 + 0.12 * unit(hash_cell(43, seed.0, seed.1, k)) as f32) * h;
            let c = [
                foot[0] + 0.19 * h * a.cos(),
                foot[1] + dy,
                foot[2] + 0.19 * h * a.sin(),
            ];
            add_blob(
                soup,
                c,
                [0.21 * h, 0.20 * h, 0.21 * h],
                (seed.0, seed.1, seed.2 + 1 + k),
                color,
                0.0,
            );
        }
    }
}

/// Arbres d'une cellule, dans le repère local de la cellule (centrée sur son centre).
fn build_cell(
    data: &TreesData,
    ground: &dyn Ground,
    c: (i64, i64),
    lod: u8,
    models: Option<&TreeModels>,
) -> Option<Mesh> {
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
        let mut cell_trees = scatter_trees(&data.forests[i], rect, SPACING, 1_234);
        if let Some(c) = &data.canopy {
            cell_trees = apply_canopy(cell_trees, c.as_ref());
        }
        for t in cell_trees {
            let gh = ground.height(t.x, t.y) - EMBED;
            // Repère de rendu : x est, y haut, z = −nord (voir `to_render`).
            let foot = [
                (t.x - center[0]) as f32,
                gh as f32,
                -((t.y - center[1]) as f32),
            ];
            // Transition d'essence selon l'altitude (> 900 m : les conifères prennent progressivement le dessus).
            let kind = if t.kind == 0 && gh > 900.0 {
                let p_conif = ((gh - 900.0) / 700.0).clamp(0.0, 0.85);
                if unit(hash_cell(71, t.x.floor() as i64, t.y.floor() as i64, 0)) < p_conif {
                    1
                } else {
                    0
                }
            } else {
                t.kind
            };
            let t = Tree {
                height_m: t.height_m + EMBED,
                kind,
                ..t
            };
            if lod >= 2 {
                add_tree_impostor(&mut soup, &t, foot);
            } else {
                match models {
                    // Palier proche : modèle de 260 triangles environ ; palier lointain : silhouette de 30 à 36 triangles.
                    Some(m) => {
                        let tpl = m.get(t.kind == 1, model_pick(&t), if lod == 0 { 1 } else { 2 });
                        add_tree_model(&mut soup, tpl, &t, foot);
                    }
                    None if lod == 0 => add_tree_detailed(&mut soup, &t, foot),
                    None => add_tree(&mut soup, &t, foot),
                }
            }
        }
    }
    (!soup.indices.is_empty()).then(|| {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, soup.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, soup.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, soup.uvs)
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
    mut materials: ResMut<Assets<TreeMaterial>>,
    ts: Res<TerrainSeed>,
    cam: Res<CameraSim>,
    origin: Res<RenderOrigin>,
    time: Res<Time>,
    clock: Res<Clock>,
    mut q: Query<(&TreeCell, &mut Transform)>,
) {
    let _prof = crate::prof::scope("trees_view::update");
    let max_radius = data.radius.max(IMPOSTOR_RADIUS);
    if let Some(mut mat) = materials.get_mut(&view.material) {
        let cam_render = to_render(cam.pos, origin.0);
        mat.extension.cam_fade =
            Vec4::new(cam_render.x, cam_render.y, cam_render.z, max_radius as f32);
        let w = clock.sim.atmo.cond.wind;
        mat.extension.wind_info = Vec4::new(time.elapsed_secs(), w.0 as f32, -(w.1 as f32), 750.0);
    }
    if data.cells.is_empty() {
        return;
    }
    let (cx, cy) = (cam.pos.x, cam.pos.y);
    let reach = (max_radius / CELL).ceil() as i64 + 1;
    let (c0x, c0y) = ((cx / CELL).floor() as i64, (cy / CELL).floor() as i64);
    let mut wanted: Vec<((i64, i64), f64)> = Vec::new();
    for j in c0y - reach..=c0y + reach {
        for i in c0x - reach..=c0x + reach {
            let [mx, my] = cell_center((i, j));
            let d = ((mx - cx).powi(2) + (my - cy).powi(2)).sqrt();
            if d < max_radius + CELL && data.cells.contains_key(&(i, j)) {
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
        if let Some((e, _)) = view.live.remove(&k) {
            commands.entity(e).despawn();
        }
    }
    let mut built = 0;
    for (c, _) in &wanted {
        if built >= BUILD_PER_FRAME {
            break;
        }
        let current = view.live.get(c).map(|x| x.1);
        // Palier selon la distance au **bord** de la cellule (400 m) et non à son centre : des arbres tout proches peuvent se
        // trouver dans une cellule dont le centre est à 280 m.
        let d = crate::bati_view::rect_distance(cx, cy, cell_center(*c), CELL);
        let lod = if d > data.radius {
            2
        } else {
            crate::bati_view::pick_lod(d, current.filter(|&l| l < 2), data.detail_radius)
        };
        if current == Some(lod) {
            continue;
        }
        built += 1;
        // Changement de palier : l'ancien maillage disparaît quand le nouveau est prêt (jamais de trou).
        let Some(mesh) = build_cell(&data, ts.ground.as_ref(), *c, lod, view.models.as_deref())
        else {
            continue;
        };
        if let Some((old, _)) = view.live.remove(c) {
            commands.entity(old).despawn();
        }
        let [mx, my] = cell_center(*c);
        let mut ec = commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(view.material.clone()),
            Transform::from_translation(to_render(DVec3::new(mx, my, 0.0), origin.0)),
            TreeCell(*c),
        ));
        if lod >= 1 {
            ec.insert(bevy::light::NotShadowCaster);
        }
        let e = ec.id();
        view.live.insert(*c, (e, lod));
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

    fn modele_de_test() -> TreeTemplate {
        // Un tétraèdre de hauteur 1, pied en y = 0, décentré en x pour voir la rotation.
        TreeTemplate {
            positions: vec![
                [0.2, 0.0, 0.0],
                [-0.1, 0.0, 0.1],
                [-0.1, 0.0, -0.1],
                [0.0, 1.0, 0.0],
            ],
            normals: vec![[0.0, 1.0, 0.0]; 4],
            colors: vec![[0.5, 0.5, 0.5, 1.0]; 4],
            indices: vec![0, 1, 3, 1, 2, 3, 2, 0, 3, 0, 2, 1],
        }
    }

    #[test]
    fn un_arbre_de_modele_a_la_hauteur_demandee_et_le_pied_au_bon_endroit() {
        let mut s = Soup::default();
        add_tree_model(&mut s, &modele_de_test(), &arbre(0), [5.0, 7.0, -3.0]);
        assert_eq!(s.indices.len(), 12);
        let ymax = s.positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        let ymin = s.positions.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        assert!((ymax - (7.0 + 15.0)).abs() < 1e-4 && (ymin - 7.0).abs() < 1e-4);
        // L'axe du tronc (sommet) reste au-dessus du pied : la rotation est autour de Y.
        let top = s.positions[3];
        assert!((top[0] - 5.0).abs() < 1e-4 && (top[2] + 3.0).abs() < 1e-4);
        // Les normales restent unitaires, les couleurs modulées de 12 % au plus.
        for n in &s.normals {
            let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            assert!((l - 1.0).abs() < 1e-4);
        }
        assert!(
            s.colors
                .iter()
                .all(|c| (0.43..=0.57).contains(&c[0]) && c[3] == 1.0)
        );
    }

    #[test]
    fn deux_modeles_ajoutes_gardent_des_indices_valides() {
        let mut s = Soup::default();
        let m = modele_de_test();
        add_tree_model(&mut s, &m, &arbre(0), [0.0; 3]);
        add_tree_model(&mut s, &m, &arbre(1), [20.0, 0.0, 0.0]);
        assert_eq!(s.positions.len(), 8);
        assert!(s.indices.iter().all(|i| (*i as usize) < s.positions.len()));
        assert!(s.indices[12..].iter().all(|i| *i >= 4));
    }

    #[test]
    fn la_variante_depend_de_la_position_pas_du_hasard() {
        let a = arbre(0);
        assert_eq!(model_pick(&a), model_pick(&a));
        let b = Tree {
            x: 400.0,
            y: -200.0,
            ..arbre(0)
        };
        assert_ne!(model_pick(&a), model_pick(&b));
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

    #[test]
    fn l_arbre_detaille_a_plus_de_detail_un_tronc_et_des_normales_valides() {
        for kind in [0u8, 1] {
            let t = arbre(kind);
            let (mut simple, mut det) = (Soup::default(), Soup::default());
            add_tree(&mut simple, &t, [0.0, 5.0, 0.0]);
            add_tree_detailed(&mut det, &t, [0.0, 5.0, 0.0]);
            assert!(
                det.indices.len() > 3 * simple.indices.len(),
                "{kind} : {} contre {}",
                det.indices.len(),
                simple.indices.len()
            );
            assert!(
                det.positions
                    .iter()
                    .all(|p| p.iter().all(|v| v.is_finite()))
            );
            assert!(
                det.colors
                    .iter()
                    .all(|c| c.iter().all(|v| v.is_finite() && *v >= 0.0 && *v <= 1.4))
            );
            for n in &det.normals {
                let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                assert!((l - 1.0).abs() < 1e-3, "normale {n:?}");
            }
            // Le pied est au sol (tronc) ; rien ne descend dessous ; le sommet est à hauteur d'arbre (couronne irrégulière : ± 25 %).
            let low = det.positions.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
            let top = det.positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
            assert!((low - 5.0).abs() < 1e-4, "pied à {low}");
            assert!(
                (5.0 + 0.75 * 15.0..=5.0 + 1.3 * 15.0).contains(&top),
                "sommet à {top}"
            );
            // Tronc brun présent.
            assert!(
                det.colors
                    .iter()
                    .any(|c| (c[0] - 0.26).abs() < 1e-5 && (c[1] - 0.17).abs() < 1e-5)
            );
            // Déterminisme.
            let mut again = Soup::default();
            add_tree_detailed(&mut again, &t, [0.0, 5.0, 0.0]);
            assert_eq!(
                (det.positions, det.indices),
                (again.positions, again.indices)
            );
        }
    }

    #[test]
    fn l_icosphere_subdivisee_a_80_faces_sur_la_sphere_unite() {
        let (v, f) = icosphere1();
        assert_eq!((v.len(), f.len()), (42, 80));
        for p in v {
            assert!(((p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt() - 1.0).abs() < 1e-5);
        }
        assert!(f.iter().all(|t| t.iter().all(|&i| i < v.len())));
    }
}
