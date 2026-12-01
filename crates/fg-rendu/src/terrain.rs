//! Terrain du rendu : quadtree à niveaux de détail (idée CDLOD de l'ADR 0003), maillages construits hors du fil
//! de rendu, jamais de trou (un morceau n'est retiré que lorsque ses remplaçants sont prêts), jupes anti-fissures.
//!
//! Première version : un maillage par morceau (65 × 65 sommets). L'ADR 0003 prévoit ensuite une grille partagée
//! déplacée par un atlas de hauteurs ; ce choix-ci est volontairement simple pour avoir quelque chose qui vole.

use std::{collections::HashMap, sync::Arc};

use crate::ground_detail::GroundMaterial;
use bevy::{
    asset::RenderAssetUsages,
    image::{ImageSampler, ImageSamplerDescriptor},
    mesh::Indices,
    prelude::*,
    render::render_resource::{Extent3d, PrimitiveTopology, TextureDimension, TextureFormat},
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
};
use fg_sim::fg_base::{Ground, hash_cell, unit};

use crate::{
    RenderOrigin,
    ortho::{Ortho, mip_levels},
    to_render,
};

/// Côté d'un morceau de niveau 0 (m) : 64 mailles de 32 m.
const BASE: f64 = 2_048.0;
/// Niveau des racines : 2048 · 2^5 = 65 km.
const MAX_LEVEL: u8 = 5;
/// Mailles par côté.
const N: usize = 64;
/// Un morceau est subdivisé tant que la caméra est plus près que `SPLIT` fois son côté.
const SPLIT: f64 = 1.7;
/// Nombre maximal de maillages en construction en même temps.
const MAX_BUILDING: usize = 24;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ChunkKey {
    pub level: u8,
    pub ix: i64,
    pub iy: i64,
}

impl ChunkKey {
    pub fn size(&self) -> f64 {
        BASE * (1u64 << self.level) as f64
    }
    pub fn min(&self) -> (f64, f64) {
        (self.ix as f64 * self.size(), self.iy as f64 * self.size())
    }
    pub fn center(&self) -> (f64, f64) {
        let (x, y) = self.min();
        (x + self.size() / 2.0, y + self.size() / 2.0)
    }
    fn overlaps(&self, o: &ChunkKey) -> bool {
        let (ax, ay) = self.min();
        let (bx, by) = o.min();
        ax < bx + o.size() && bx < ax + self.size() && ay < by + o.size() && by < ay + self.size()
    }
    fn children(&self) -> [ChunkKey; 4] {
        let l = self.level - 1;
        let (x, y) = (self.ix * 2, self.iy * 2);
        [
            ChunkKey {
                level: l,
                ix: x,
                iy: y,
            },
            ChunkKey {
                level: l,
                ix: x + 1,
                iy: y,
            },
            ChunkKey {
                level: l,
                ix: x,
                iy: y + 1,
            },
            ChunkKey {
                level: l,
                ix: x + 1,
                iy: y + 1,
            },
        ]
    }
}

/// Distance (m) de la caméra au morceau, hauteur sol comprise.
fn distance(k: &ChunkKey, cam: (f64, f64), agl: f64) -> f64 {
    let (x0, y0) = k.min();
    let s = k.size();
    let dx = (x0 - cam.0).max(0.0).max(cam.0 - (x0 + s));
    let dy = (y0 - cam.1).max(0.0).max(cam.1 - (y0 + s));
    (dx * dx + dy * dy + agl * agl).sqrt()
}

fn select(k: ChunkKey, cam: (f64, f64), agl: f64, out: &mut Vec<ChunkKey>) {
    if k.level > 0 && distance(&k, cam, agl) < SPLIT * k.size() {
        for c in k.children() {
            select(c, cam, agl, out);
        }
    } else {
        out.push(k);
    }
}

/// Ensemble des morceaux à afficher pour une caméra en `cam` à `agl` mètres du sol.
pub fn desired_chunks(cam: (f64, f64), agl: f64) -> Vec<ChunkKey> {
    let s = BASE * (1u64 << MAX_LEVEL) as f64;
    let (rx, ry) = ((cam.0 / s).floor() as i64, (cam.1 / s).floor() as i64);
    let mut out = Vec::new();
    for iy in ry - 1..=ry + 1 {
        for ix in rx - 1..=rx + 1 {
            select(
                ChunkKey {
                    level: MAX_LEVEL,
                    ix,
                    iy,
                },
                cam,
                agl.max(0.0),
                &mut out,
            );
        }
    }
    out
}

/// Éclairage cuit dans les sommets : ambiant et part diffuse (N·L), valeurs de réglage (sol plat éclairé ≈ 1,0).
const BAKE_AMBIENT: f32 = 0.74;
const BAKE_DIFFUSE: f32 = 0.42;

/// Mailles par côté du niveau 0 (morceaux de 2 km) : 64 par défaut (32 m), réglable par `--maille n` de 16 à 256 (8 m). Le
/// relief source (RGE ALTI) est à 5 m : une maille plus fine rend les pentes de près, au prix de sommets en plus (n² par morceau).
static FINE_GRID: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(N);

/// Règle la finesse du niveau 0 (`--maille`) ; bornée à 16..=256.
pub fn set_fine_grid(n: usize) {
    FINE_GRID.store(n.clamp(16, 256), std::sync::atomic::Ordering::Relaxed);
}

/// Nombre de mailles par côté d'un morceau selon son niveau : 64 (maille de 32 m) au plus près, puis de moins en moins.
/// Valeurs de réglage, mesurées sur le coût GPU (`docs/PLAN-ULTIME.md`).
fn grid_n(level: u8) -> usize {
    let fine = FINE_GRID.load(std::sync::atomic::Ordering::Relaxed);
    match level {
        0 => fine,
        // Le niveau 1 suit le niveau 0 aux trois quarts, sans jamais être plus fin que lui.
        1 => (fine * 3 / 4).clamp(16, fine),
        // Les niveaux lointains ne sont jamais plus fins que le précédent (sinon `--maille 16` les rendrait plus fins que le proche).
        2 => 40.min(grid_n(1)),
        3 => 32.min(grid_n(2)),
        _ => 24.min(grid_n(3)),
    }
}

/// Côté (pixels) de la texture d'un morceau selon son niveau de détail.
fn texture_side(level: u8) -> usize {
    match level {
        0 => 512,
        1 => 256,
        _ => 128,
    }
}

/// Côté de la texture d'un morceau qui touche la couche de photos détaillées (0,5 m par pixel) : 2048 pixels pour les
/// 2 km du niveau 0 (1 m par texel au lieu de 4 m), 512 au niveau 1. Les autres niveaux gardent `texture_side`.
fn texture_side_detail(level: u8) -> usize {
    match level {
        0 => 2048,
        1 => 512,
        _ => texture_side(level),
    }
}

/// Données brutes d'un maillage, calculées hors du fil de rendu.
pub struct ChunkMesh {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
    /// Photo aérienne rééchantillonnée du morceau (RGBA8 sRGB, selon le niveau) et coordonnées de texture associées.
    /// (côté, pixels de toute la chaîne de mipmaps).
    texture: Option<(usize, Vec<u8>, bool)>,
    uvs: Vec<[f32; 2]>,
}

/// Couleur d'un point du terrain d'essai : champs en plaine, herbe, roche, neige. Teintes d'essai.
fn terrain_color(seed: u64, x: f64, y: f64, h: f64, ny: f32, level: u8) -> [f32; 4] {
    let slope = 1.0 - ny; // 0 plat, 1 vertical
    // Parcellaire : patchs de ~300 m, teinte tirée par hachage.
    let (fx, fy) = ((x / 320.0).floor() as i64, (y / 320.0).floor() as i64);
    let hf = hash_cell(seed ^ 0xF1E1D, fx, fy, 0);
    let t = unit(hf) as f32;
    let u = unit(hash_cell(
        seed ^ 0xA11,
        (x / 45.0).floor() as i64,
        (y / 45.0).floor() as i64,
        level as i64,
    )) as f32;
    let field = if t < 0.30 {
        [0.34, 0.52, 0.20] // prairie
    } else if t < 0.55 {
        [0.62, 0.58, 0.28] // blé
    } else if t < 0.75 {
        [0.42, 0.34, 0.20] // labour
    } else if t < 0.90 {
        [0.28, 0.46, 0.18] // maïs, colza
    } else {
        [0.78, 0.72, 0.36] // chaume
    };
    let grass = [0.27, 0.40, 0.17];
    let forest = [0.13, 0.26, 0.13];
    let rock = [0.45, 0.42, 0.40];
    let snow = [0.93, 0.95, 0.98];

    let mix = |a: [f32; 3], b: [f32; 3], k: f32| {
        let k = k.clamp(0.0, 1.0);
        [
            a[0] + (b[0] - a[0]) * k,
            a[1] + (b[1] - a[1]) * k,
            a[2] + (b[2] - a[2]) * k,
        ]
    };
    let hf32 = h as f32;
    // Plaine cultivée en bas, prairie et forêt en montant, roche sur les pentes et en altitude, neige au-dessus de 2 000 m.
    let mut c = mix(field, grass, (hf32 - 450.0) / 350.0);
    c = mix(
        c,
        forest,
        ((hf32 - 700.0) / 300.0)
            .min((1500.0 - hf32) / 400.0)
            .clamp(0.0, 0.8)
            * (0.4 + t),
    );
    c = mix(c, rock, ((slope - 0.12) * 5.0).max((hf32 - 1500.0) / 500.0));
    c = mix(c, snow, (hf32 - 2000.0 + 120.0 * (u - 0.5)) / 160.0);
    let shade = 0.93 + 0.14 * u;
    [c[0] * shade, c[1] * shade, c[2] * shade, 1.0]
}

/// Construit le maillage d'un morceau. Sommets relatifs au centre du morceau (x est, y altitude absolue, z = −nord).
pub fn build_chunk(
    ground: &dyn Ground,
    key: ChunkKey,
    seed: u64,
    ortho: Option<&Ortho>,
    sun: [f32; 3],
    casters: Option<&crate::casters::Casters>,
) -> ChunkMesh {
    let _prof = crate::prof::scope("terrain::build_chunk (tâches de fond)");
    // Finesse du maillage selon le niveau : les morceaux lointains couvrent peu de pixels par maille, inutile de les
    // mailler aussi finement (le GPU intégré est limité par le nombre de triangles).
    let gn = grid_n(key.level);
    let s = key.size();
    let cell = s / gn as f64;
    let (x0, y0) = key.min();
    let (cx, cy) = key.center();
    // Grille de hauteurs étendue d'une maille de chaque côté pour calculer les normales sans réévaluer le terrain.
    let w = gn + 3;
    let mut hs = vec![0.0f64; w * w];
    for j in 0..w {
        for i in 0..w {
            hs[j * w + i] =
                ground.height(x0 + (i as f64 - 1.0) * cell, y0 + (j as f64 - 1.0) * cell);
        }
    }
    let hat = |i: usize, j: usize| hs[(j + 1) * w + (i + 1)];

    // Photo aérienne : si le morceau touche la zone couverte, on fabrique sa texture ; les sommets sont alors blancs
    // (la couleur vient de la texture) et portent des coordonnées de texture.
    // Résolution selon le niveau : 512 px pour 2 km (4 m par pixel), puis 256 et 128 (les morceaux lointains sont
    // vus de loin : plus de pixels seraient perdus).
    let side = if ortho.is_some_and(|o| o.detail_covers(x0, y0, s)) {
        texture_side_detail(key.level)
    } else {
        texture_side(key.level)
    };
    let texture = ortho.filter(|o| o.covers(x0, y0, s)).map(|o| {
        // Ombres cuites des bâtiments et des arbres (niveau 0 seulement : plus loin, un texel dépasse la taille des objets).
        let shade = casters
            .filter(|_| key.level == 0)
            .and_then(|c| c.mask(x0, y0, s, side, sun));
        let data = o.chunk_texture_shaded(
            x0,
            y0,
            s,
            side,
            &|x, y| {
                let h = ground.height(x, y);
                let (gx, gy) = ground.gradient(x, y, cell.max(1.0));
                let ny = (1.0 / (1.0 + gx * gx + gy * gy).sqrt()) as f32;
                let c = terrain_color(seed, x, y, h, ny, key.level);
                [c[0], c[1], c[2]]
            },
            shade.as_deref(),
        );
        // Compression BC1 optionnelle (`--sans-bc` la coupe) : même chaîne de mipmaps, 8 fois moins de mémoire.
        if o.compress {
            (side, crate::ortho::bc1_chain(&data, side), true)
        } else {
            (side, data, false)
        }
    });
    let mut uvs: Vec<[f32; 2]> = Vec::new();

    let nv = (gn + 1) * (gn + 1);
    let mut positions = Vec::with_capacity(nv + 4 * (gn + 1));
    let mut normals = Vec::with_capacity(nv + 4 * (gn + 1));
    let mut colors = Vec::with_capacity(nv + 4 * (gn + 1));

    for j in 0..=gn {
        for i in 0..=gn {
            let h = hat(i, j);
            let dhdx = (hs[(j + 1) * w + (i + 2)] - hs[(j + 1) * w + i]) / (2.0 * cell);
            let dhdn = (hs[(j + 2) * w + (i + 1)] - hs[j * w + (i + 1)]) / (2.0 * cell);
            let (nx, ny, nz) = (-dhdx as f32, 1.0f32, dhdn as f32);
            let l = (nx * nx + ny * ny + nz * nz).sqrt();
            let n = [nx / l, ny / l, nz / l];
            let (wx, wy) = (x0 + i as f64 * cell, y0 + j as f64 * cell);
            positions.push([(wx - cx) as f32, h as f32, -(wy - cy) as f32]);
            normals.push(n);
            // Éclairage CUIT dans la couleur du sommet (le soleil est fixe) : le terrain est ensuite affiché sans
            // éclairage par pixel (`unlit`), ce qui coûte beaucoup moins cher sur une carte intégrée. Modéré, car la
            // photo aérienne contient déjà ses propres ombres.
            let ndotl = (n[0] * sun[0] + n[1] * sun[1] + n[2] * sun[2]).max(0.0);
            let shade = BAKE_AMBIENT + BAKE_DIFFUSE * ndotl;
            if texture.is_some() {
                colors.push([shade, shade, shade, 1.0]);
                // Texels calés sur les bords : le sommet de bord tombe au centre du premier (ou dernier) texel.
                let ts = side as f32;
                let (u, v) = (i as f32 / gn as f32, j as f32 / gn as f32);
                uvs.push([
                    (0.5 + u * (ts - 1.0)) / ts,
                    1.0 - (0.5 + v * (ts - 1.0)) / ts,
                ]);
            } else {
                let c = terrain_color(seed, wx, wy, h, n[1], key.level);
                colors.push([c[0] * shade, c[1] * shade, c[2] * shade, c[3]]);
            }
        }
    }

    let mut indices = Vec::with_capacity(gn * gn * 6 + 4 * gn * 6);
    let v = |i: usize, j: usize| (j * (gn + 1) + i) as u32;
    for j in 0..gn {
        for i in 0..gn {
            let (a, b, c, d) = (v(i, j), v(i + 1, j), v(i, j + 1), v(i + 1, j + 1));
            indices.extend_from_slice(&[a, b, c, b, d, c]);
        }
    }

    // Jupes : on duplique les sommets du bord, abaissés, pour masquer les fissures entre niveaux différents.
    let skirt = (cell * 2.5 + 8.0) as f32;
    let mut skirt_edge = |ids: Vec<u32>,
                          positions: &mut Vec<[f32; 3]>,
                          normals: &mut Vec<[f32; 3]>,
                          colors: &mut Vec<[f32; 4]>,
                          uvs: &mut Vec<[f32; 2]>| {
        let base = positions.len() as u32;
        for &id in &ids {
            let mut p = positions[id as usize];
            p[1] -= skirt;
            positions.push(p);
            normals.push(normals[id as usize]);
            colors.push(colors[id as usize]);
            if !uvs.is_empty() {
                uvs.push(uvs[id as usize]);
            }
        }
        for k in 0..ids.len() - 1 {
            let (a, b) = (ids[k], ids[k + 1]);
            let (c, d) = (base + k as u32, base + k as u32 + 1);
            indices.extend_from_slice(&[a, b, c, b, d, c]);
        }
    };
    skirt_edge(
        (0..=gn).map(|i| v(i, 0)).collect(),
        &mut positions,
        &mut normals,
        &mut colors,
        &mut uvs,
    );
    skirt_edge(
        (0..=gn).map(|i| v(i, gn)).collect(),
        &mut positions,
        &mut normals,
        &mut colors,
        &mut uvs,
    );
    skirt_edge(
        (0..=gn).map(|j| v(0, j)).collect(),
        &mut positions,
        &mut normals,
        &mut colors,
        &mut uvs,
    );
    skirt_edge(
        (0..=gn).map(|j| v(gn, j)).collect(),
        &mut positions,
        &mut normals,
        &mut colors,
        &mut uvs,
    );

    ChunkMesh {
        positions,
        normals,
        colors,
        indices,
        texture,
        uvs,
    }
}

fn to_mesh(c: &mut ChunkMesh) -> Mesh {
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, std::mem::take(&mut c.positions))
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, std::mem::take(&mut c.normals))
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, std::mem::take(&mut c.colors))
    .with_inserted_indices(Indices::U32(std::mem::take(&mut c.indices)));
    if !c.uvs.is_empty() {
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, std::mem::take(&mut c.uvs));
    }
    mesh
}

enum Chunk {
    /// En construction pour la position du soleil `bucket`.
    Building(Task<ChunkMesh>, i32),
    /// Prêt, cuit pour le soleil `bucket`.
    Ready(Entity, i32),
    /// Prêt mais en cours de recuisson pour un nouveau soleil : l'ancien maillage reste affiché jusqu'à la fin.
    Rebaking(Entity, i32, Task<ChunkMesh>),
}

/// Recuissons simultanées au plus (le soleil bouge lentement : on recuit petit à petit, les plus proches d'abord).
const MAX_REBAKE: usize = 2;

#[derive(Resource)]
pub struct Terrain {
    pub ground: Arc<dyn Ground>,
    pub seed: u64,
    chunks: HashMap<ChunkKey, Chunk>,
    material: Handle<GroundMaterial>,
    ortho: Option<Arc<Ortho>>,
    casters: Option<Arc<crate::casters::Casters>>,
}

impl Terrain {
    pub fn new(ground: Arc<dyn Ground>, seed: u64, material: Handle<GroundMaterial>) -> Self {
        Self {
            ground,
            seed,
            chunks: HashMap::new(),
            material,
            ortho: None,
            casters: None,
        }
    }

    /// Branche les occulteurs (bâtiments, arbres) dont les ombres sont cuites dans la texture du sol.
    pub fn with_casters(mut self, casters: Option<Arc<crate::casters::Casters>>) -> Self {
        self.casters = casters;
        self
    }

    /// Branche les photos aériennes : les morceaux qui touchent la zone couverte sont texturés.
    pub fn with_ortho(mut self, ortho: Option<Arc<Ortho>>) -> Self {
        self.ortho = ortho;
        self
    }

    /// Nombre de morceaux encore en construction (sert à attendre avant une capture d'écran).
    pub fn pending(&self) -> usize {
        self.chunks
            .values()
            .filter(|c| matches!(c, Chunk::Building(..)))
            .count()
    }

    /// Morceaux en cours de recuisson pour un nouveau soleil.
    pub fn rebaking(&self) -> usize {
        self.chunks
            .values()
            .filter(|c| matches!(c, Chunk::Rebaking(..)))
            .count()
    }

    pub fn ready(&self) -> usize {
        self.chunks.len() - self.pending()
    }
}

#[derive(Component)]
pub struct ChunkTag(pub ChunkKey);

/// Choisit les morceaux, lance les constructions, intègre les maillages prêts, retire ceux devenus inutiles.
pub fn stream_terrain(
    mut commands: Commands,
    mut terrain: ResMut<Terrain>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<GroundMaterial>>,
    cam: Res<crate::CameraSim>,
    sun: Res<crate::sky::SunState>,
) {
    let _prof = crate::prof::scope("terrain::stream_terrain");
    let agl = (cam.pos.z - terrain.ground.height(cam.pos.x, cam.pos.y)).max(0.0);
    let desired = desired_chunks((cam.pos.x, cam.pos.y), agl);

    // 1. Lancer les constructions manquantes, les plus proches d'abord.
    let mut missing: Vec<ChunkKey> = desired
        .iter()
        .copied()
        .filter(|k| !terrain.chunks.contains_key(k))
        .collect();
    missing.sort_by(|a, b| {
        distance(a, (cam.pos.x, cam.pos.y), agl).total_cmp(&distance(
            b,
            (cam.pos.x, cam.pos.y),
            agl,
        ))
    });
    let pool = AsyncComputeTaskPool::get();
    for (building, key) in (terrain.pending()..).zip(missing) {
        if building >= MAX_BUILDING {
            break;
        }
        let (ground, seed, ortho) = (terrain.ground.clone(), terrain.seed, terrain.ortho.clone());
        let casters = terrain.casters.clone();
        let sun_dir = sun.dir.to_array();
        let task = pool.spawn(async move {
            build_chunk(
                ground.as_ref(),
                key,
                seed,
                ortho.as_deref(),
                sun_dir,
                casters.as_deref(),
            )
        });
        terrain
            .chunks
            .insert(key, Chunk::Building(task, sun.bucket));
    }

    // 2. Intégrer les maillages terminés (nouveaux morceaux et recuissons).
    let material = terrain.material.clone();
    let keys: Vec<ChunkKey> = terrain.chunks.keys().copied().collect();
    for key in keys {
        match terrain.chunks.get_mut(&key) {
            Some(Chunk::Building(task, bucket)) => {
                let bucket = *bucket;
                if let Some(mut mesh) = check_ready(task) {
                    let chunk_material =
                        make_material(&mut mesh, &mut images, &mut materials, &material);
                    let e = commands
                        .spawn((
                            Mesh3d(meshes.add(to_mesh(&mut mesh))),
                            MeshMaterial3d(chunk_material),
                            Transform::default(),
                            ChunkTag(key),
                        ))
                        .id();
                    terrain.chunks.insert(key, Chunk::Ready(e, bucket));
                }
            }
            Some(Chunk::Rebaking(e, bucket, task)) => {
                let (e, bucket) = (*e, *bucket);
                if let Some(mut mesh) = check_ready(task) {
                    let chunk_material =
                        make_material(&mut mesh, &mut images, &mut materials, &material);
                    // Même entité, nouveau maillage et nouvelle texture : l'ancien est libéré avec ses poignées.
                    commands.entity(e).insert((
                        Mesh3d(meshes.add(to_mesh(&mut mesh))),
                        MeshMaterial3d(chunk_material),
                    ));
                    terrain.chunks.insert(key, Chunk::Ready(e, bucket));
                }
            }
            _ => {}
        }
    }

    // 3. Retirer un morceau devenu inutile seulement quand tout ce qui le remplace est prêt.
    let desired_set: std::collections::HashSet<ChunkKey> = desired.iter().copied().collect();
    let is_ready = |c: Option<&Chunk>| matches!(c, Some(Chunk::Ready(..) | Chunk::Rebaking(..)));
    let mut to_remove = Vec::new();
    for (key, chunk) in &terrain.chunks {
        if desired_set.contains(key) {
            continue;
        }
        match chunk {
            // Une construction qui ne sert plus est abandonnée.
            Chunk::Building(..) => to_remove.push(*key),
            Chunk::Ready(..) | Chunk::Rebaking(..) => {
                let covered = desired
                    .iter()
                    .filter(|d| d.overlaps(key))
                    .all(|d| is_ready(terrain.chunks.get(d)));
                if covered {
                    to_remove.push(*key);
                }
            }
        }
    }
    for key in to_remove {
        if let Some(Chunk::Ready(e, _) | Chunk::Rebaking(e, _, _)) = terrain.chunks.remove(&key) {
            commands.entity(e).despawn();
        }
    }

    // 4. Recuire, petit à petit et en tâche de fond, les morceaux cuits pour un autre soleil (les plus proches d'abord) :
    // le soleil bouge lentement, ni gel de l'image ni rafale de tâches.
    let free = MAX_REBAKE.saturating_sub(terrain.rebaking());
    if free > 0 {
        let mut stale: Vec<(ChunkKey, f64)> = terrain
            .chunks
            .iter()
            .filter_map(|(k, c)| match c {
                Chunk::Ready(_, b) if *b != sun.bucket => {
                    Some((*k, distance(k, (cam.pos.x, cam.pos.y), agl)))
                }
                _ => None,
            })
            .collect();
        stale.sort_by(|a, b| a.1.total_cmp(&b.1));
        for (key, _) in stale.into_iter().take(free) {
            let Some(Chunk::Ready(e, _)) = terrain.chunks.remove(&key) else {
                continue;
            };
            let (ground, seed, ortho) =
                (terrain.ground.clone(), terrain.seed, terrain.ortho.clone());
            let casters = terrain.casters.clone();
            let sun_dir = sun.dir.to_array();
            let task = pool.spawn(async move {
                build_chunk(
                    ground.as_ref(),
                    key,
                    seed,
                    ortho.as_deref(),
                    sun_dir,
                    casters.as_deref(),
                )
            });
            terrain
                .chunks
                .insert(key, Chunk::Rebaking(e, sun.bucket, task));
        }
    }
}

/// Matériau d'un morceau : texturé (copie du matériau du sol avec la photo en couleur de base) s'il a une texture, sinon
/// le matériau commun.
fn make_material(
    mesh: &mut ChunkMesh,
    images: &mut Assets<Image>,
    materials: &mut Assets<GroundMaterial>,
    material: &Handle<GroundMaterial>,
) -> Handle<GroundMaterial> {
    match mesh.texture.take() {
        Some((side, data, bc1)) => {
            let size = Extent3d {
                width: side as u32,
                height: side as u32,
                depth_or_array_layers: 1,
            };
            let mut image = if bc1 {
                // Texture compressée : on part de l'image par défaut et on remplace format, taille et données.
                let mut im = Image::default();
                im.texture_descriptor.size = size;
                im.texture_descriptor.format = TextureFormat::Bc1RgbaUnormSrgb;
                im.asset_usage = RenderAssetUsages::RENDER_WORLD;
                im
            } else {
                let first = side * side * 4;
                Image::new(
                    size,
                    TextureDimension::D2,
                    data[..first].to_vec(),
                    TextureFormat::Rgba8UnormSrgb,
                    RenderAssetUsages::RENDER_WORLD,
                )
            };
            // Chaîne de mipmaps complète fournie par le CPU, filtrage trilinéaire et anisotrope (rasant).
            image.texture_descriptor.mip_level_count = mip_levels(side);
            image.data = Some(data);
            image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                anisotropy_clamp: 8,
                ..ImageSamplerDescriptor::linear()
            });
            let mut m = materials.get(material).cloned().unwrap_or_default();
            m.base.base_color = Color::WHITE;
            m.base.base_color_texture = Some(images.add(image));
            materials.add(m)
        }
        None => material.clone(),
    }
}

/// Place chaque morceau par rapport à l'origine de rendu (jamais de coordonnée monde en f32, ADR 0003).
pub fn place_chunks(origin: Res<RenderOrigin>, mut q: Query<(&ChunkTag, &mut Transform)>) {
    let _prof = crate::prof::scope("terrain::place_chunks");
    for (tag, mut t) in &mut q {
        let (cx, cy) = tag.0.center();
        t.translation = to_render(fg_sim::fg_base::DVec3::new(cx, cy, 0.0), origin.0);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn la_finesse_du_terrain_est_bornee_et_ne_croit_jamais_avec_l_eloignement() {
        for n in [1usize, 16, 64, 128, 256, 10_000] {
            set_fine_grid(n);
            let g: Vec<usize> = (0..=MAX_LEVEL).map(grid_n).collect();
            assert!((16..=256).contains(&g[0]), "{n} : {g:?}");
            assert!(g.windows(2).all(|w| w[1] <= w[0]), "{n} : {g:?}");
            assert!(g.iter().all(|&v| v >= 16));
        }
        set_fine_grid(N);
        assert_eq!(grid_n(0), 64);
    }

    use super::*;
    use fg_sim::fg_base::DVec3;

    #[test]
    fn la_selection_couvre_tout_sans_recouvrement() {
        for cam in [(0.0, 0.0), (12_345.0, -6_789.0), (-70_000.0, 40_000.0)] {
            for agl in [0.0, 500.0, 3_000.0] {
                let ch = desired_chunks(cam, agl);
                // Aire totale = 3 × 3 racines, chacune couverte exactement une fois.
                let s = BASE * (1u64 << MAX_LEVEL) as f64;
                let aire: f64 = ch.iter().map(|k| k.size() * k.size()).sum();
                assert!((aire - 9.0 * s * s).abs() < 1.0, "aire {aire}");
                for (i, a) in ch.iter().enumerate() {
                    for b in &ch[i + 1..] {
                        assert!(!a.overlaps(b), "{a:?} recouvre {b:?}");
                    }
                }
                // Le terrain mesuré en rendu en compte 228 : on garde de la marge, mais pas une explosion.
                assert!(ch.len() < 300, "{} morceaux", ch.len());
            }
        }
    }

    #[test]
    fn le_niveau_fin_est_sous_la_camera() {
        let ch = desired_chunks((100.0, 100.0), 100.0);
        assert!(ch.iter().any(|k| k.level == 0));
        let (x, y) = (100.0, 100.0);
        let sous = ch.iter().find(|k| {
            let (a, b) = k.min();
            x >= a && x < a + k.size() && y >= b && y < b + k.size()
        });
        assert_eq!(sous.unwrap().level, 0);
    }

    struct Pente;
    impl Ground for Pente {
        fn height(&self, x: f64, y: f64) -> f64 {
            0.1 * x + 0.05 * y + 100.0
        }
    }

    #[test]
    fn maillage_coherent() {
        let m = build_chunk(
            &Pente,
            ChunkKey {
                level: 0,
                ix: 0,
                iy: 0,
            },
            1,
            None,
            crate::sky::sun_direction().to_array(),
            None,
        );
        assert_eq!(m.positions.len(), m.normals.len());
        assert_eq!(m.positions.len(), m.colors.len());
        assert!(m.indices.iter().all(|&i| (i as usize) < m.positions.len()));
        assert_eq!(m.indices.len() % 3, 0);
        // Normale d'un plan incliné : (−0,1 ; 1 ; +0,05) normalisée (z = −nord).
        let n = m.normals[0];
        let l = (0.01f32 + 1.0 + 0.0025).sqrt();
        assert!(
            (n[0] + 0.1 / l).abs() < 1e-4
                && (n[1] - 1.0 / l).abs() < 1e-4
                && (n[2] - 0.05 / l).abs() < 1e-4,
            "{n:?}"
        );
        // Les sommets sont bien relatifs au centre.
        let _ = DVec3::ZERO;
        assert!((m.positions[0][0] + 1_024.0).abs() < 1e-3);
    }
}
