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

/// Rayon (m) autour de l'origine (le terrain de départ) où le niveau 0 est maillé deux fois plus fin (16 m) : au sol, les
/// roues, les brins d'herbe et les hangars se posent sur le relief exact, et un maillage de 32 m s'en écarte.
const PRES_DU_TERRAIN_M: f64 = 1_000.0;

/// Mailles par côté du morceau `key`.
fn grid_de(key: ChunkKey) -> usize {
    let (x0, y0) = key.min();
    let s = key.size();
    let dx = 0f64.clamp(x0, x0 + s);
    let dy = 0f64.clamp(y0, y0 + s);
    if key.level == 0 && dx.hypot(dy) < PRES_DU_TERRAIN_M {
        (grid_n(0) * 2).min(256)
    } else {
        grid_n(key.level)
    }
}

/// Altitude de la surface **affichée** (triangles du niveau 0) en `(x, y)` : ce qui doit toucher le sol à l'écran se pose
/// dessus, et non sur le relief exact.
pub fn hauteur_maillage(ground: &dyn Ground, x: f64, y: f64) -> f64 {
    let key = ChunkKey {
        level: 0,
        ix: (x / BASE).floor() as i64,
        iy: (y / BASE).floor() as i64,
    };
    let cell = key.size() / grid_de(key) as f64;
    let (x0, y0) = key.min();
    let (u, v) = ((x - x0) / cell, (y - y0) / cell);
    let (i, j) = (u.floor(), v.floor());
    let (tx, ty) = (u - i, v - j);
    let h = |di: f64, dj: f64| ground.height(x0 + (i + di) * cell, y0 + (j + dj) * cell);
    let (b, c) = (h(1.0, 0.0), h(0.0, 1.0));
    // Même découpe que `build_chunk` : la diagonale va du sommet est au sommet nord.
    if tx + ty <= 1.0 {
        let a = h(0.0, 0.0);
        a + (b - a) * tx + (c - a) * ty
    } else {
        let d = h(1.0, 1.0);
        d + (c - d) * (1.0 - tx) + (b - d) * (1.0 - ty)
    }
}

/// Côté (pixels) de la texture d'un morceau selon son niveau de détail.
fn texture_side(level: u8) -> usize {
    match level {
        // Jusqu'à 27 km, 4 à 16 m par pixel : vus d'un planeur, les lointains restent nets. En BC1, un morceau de 512
        // pixels pèse 170 ko.
        0..=2 => 512,
        3 => 256,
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
    /// Couche du tableau de photos, posée par `make_material` quand la photo y est rangée (seconde coordonnée de texture).
    layer: Option<usize>,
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

/// Interpole la hauteur et le cosinus de pente ny sur la grille `hs` déjà échantillonnée pour le morceau (NG-24).
#[inline]
fn sample_hs_ny(
    hs: &[f64],
    w: usize,
    gn: usize,
    x0: f64,
    y0: f64,
    cell: f64,
    x: f64,
    y: f64,
) -> (f64, f32) {
    let fx = ((x - x0) / cell).clamp(0.0, gn as f64);
    let fy = ((y - y0) / cell).clamp(0.0, gn as f64);
    let i = (fx.floor() as usize).min(gn - 1);
    let j = (fy.floor() as usize).min(gn - 1);
    let tx = fx - i as f64;
    let ty = fy - j as f64;
    let at = |ii: usize, jj: usize| hs[(jj + 1) * w + (ii + 1)];
    let h00 = at(i, j);
    let h10 = at(i + 1, j);
    let h01 = at(i, j + 1);
    let h11 = at(i + 1, j + 1);
    let h = h00 * (1.0 - tx) * (1.0 - ty)
        + h10 * tx * (1.0 - ty)
        + h01 * (1.0 - tx) * ty
        + h11 * tx * ty;
    let gx = (hs[(j + 1) * w + (i + 2)] - hs[(j + 1) * w + i]) / (2.0 * cell);
    let gy = (hs[(j + 2) * w + (i + 1)] - hs[j * w + (i + 1)]) / (2.0 * cell);
    let ny = (1.0 / (1.0 + gx * gx + gy * gy).sqrt()) as f32;
    (h, ny)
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
    let gn = grid_de(key);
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
                let (h, ny) = sample_hs_ny(&hs, w, gn, x0, y0, cell, x, y);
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
        layer: None,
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
        if let Some(layer) = c.layer {
            let n = c.uvs.len();
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, vec![[layer as f32, 0.0]; n]);
        }
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, std::mem::take(&mut c.uvs));
    }
    mesh
}

/// Une couche d'un tableau de photos.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Slot {
    /// Rang du tableau dans `Arrays`.
    array: usize,
    layer: usize,
}

/// Tailles de photo rangées en tableau (côté en pixels) : lointaines (32 couches) et proches (16 ou 8 couches pour
/// borner la mémoire et la recréation GPU tout en supprimant les matériaux séparés).
const ARRAY_SIDES: [usize; 6] = [64, 128, 256, 512, 1024, 2048];
/// Couches par défaut pour les petites tailles (utilisé dans les bornes de test).
#[allow(dead_code)] // capacité des tableaux de textures (réservée)
const ARRAY_LAYERS: usize = 32;
/// Nombre maximal de tableaux (au-delà, les morceaux gardent leur propre matériau).
const MAX_ARRAYS: usize = 64;

fn layers_for_side(side: usize) -> usize {
    match side {
        64 | 128 | 256 | 512 => 32,
        1024 => 16,
        2048 => 8,
        _ => 0,
    }
}

/// Octets d'une couche : chaîne BC1 complète, du côté jusqu'à un texel (même ordre que `ortho::bc1_chain`).
fn layer_bytes(side: usize) -> usize {
    let (mut s, mut total) = (side, 0);
    loop {
        total += s.div_ceil(4).pow(2) * 8;
        if s == 1 {
            return total;
        }
        s /= 2;
    }
}

/// Un tableau de photos de même taille et le matériau unique des morceaux qui y sont rangés.
struct PhotoArray {
    image: Handle<Image>,
    material: Handle<GroundMaterial>,
    layer_bytes: usize,
    free: Vec<usize>,
}

/// Image de tableau (`capacity` couches de `side` px en BC1, chaîne de mipmaps complète par couche, couche par couche).
/// La texture naît vide (la carte graphique la met à zéro) ; les couches y sont écrites une à une par `couches`.
fn array_image(side: usize, capacity: usize) -> Image {
    let mut im = Image::default();
    im.texture_descriptor.size = Extent3d {
        width: side as u32,
        height: side as u32,
        depth_or_array_layers: capacity as u32,
    };
    im.texture_descriptor.format = TextureFormat::Bc1RgbaUnormSrgb;
    im.texture_descriptor.mip_level_count = mip_levels(side);
    im.texture_view_descriptor = Some(bevy::render::render_resource::TextureViewDescriptor {
        dimension: Some(bevy::render::render_resource::TextureViewDimension::D2Array),
        ..default()
    });
    im.asset_usage = RenderAssetUsages::RENDER_WORLD;
    im.data = None;
    im.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        anisotropy_clamp: 8,
        ..ImageSamplerDescriptor::linear()
    });
    im
}

/// Un tableau de photos de 32 couches pour une taille donnée.
struct ArrayEntry {
    side: usize,
    array: PhotoArray,
}

#[derive(Default)]
struct Arrays {
    entries: Vec<ArrayEntry>,
    /// Couches à écrire dans les textures, relevées par `couches` à chaque image.
    envois: Vec<crate::couches::Envoi>,
}

impl Arrays {
    /// Tableau de côté `side` qui a une couche libre (le premier, sinon un nouveau) ; `None` si cette taille n'est pas rangée
    /// en tableau ou s'il y en a déjà trop.
    fn array_for(
        &mut self,
        side: usize,
        base: &Handle<GroundMaterial>,
        images: &mut Assets<Image>,
        materials: &mut Assets<GroundMaterial>,
    ) -> Option<(usize, &mut PhotoArray)> {
        if !ARRAY_SIDES.contains(&side) {
            return None;
        }
        let rank = match self
            .entries
            .iter()
            .position(|e| e.side == side && !e.array.free.is_empty())
        {
            Some(r) => r,
            None => {
                if self.entries.len() >= MAX_ARRAYS {
                    return None;
                }
                let layers = layers_for_side(side);
                let bytes = layer_bytes(side);
                let image = images.add(array_image(side, layers));
                let mut m = materials.get(base).cloned().unwrap_or_default();
                m.base.base_color = Color::WHITE;
                m.base.base_color_texture = None;
                m.extension.photo = Vec4::new(1.0, 0.0, 0.0, 0.0);
                m.extension.photos = Some(image.clone());
                let material = materials.add(m);
                self.entries.push(ArrayEntry {
                    side,
                    array: PhotoArray {
                        image,
                        material,
                        layer_bytes: bytes,
                        free: (0..layers).rev().collect(),
                    },
                });
                self.entries.len() - 1
            }
        };
        Some((rank, &mut self.entries[rank].array))
    }

    fn release(&mut self, slot: Slot) {
        if let Some(e) = self.entries.get_mut(slot.array) {
            e.array.free.push(slot.layer);
        }
    }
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
    /// Tableaux de photos des morceaux lointains et couche occupée par chaque entité de morceau.
    arrays: Arrays,
    slots: HashMap<Entity, Slot>,
}

impl Terrain {
    /// Les photos aériennes du terrain en service.
    pub(crate) fn photos(&self) -> Option<&Arc<Ortho>> {
        self.ortho.as_ref()
    }

    pub(crate) fn envois(&self) -> &[crate::couches::Envoi] {
        &self.arrays.envois
    }

    pub(crate) fn envois_mut(&mut self) -> &mut Vec<crate::couches::Envoi> {
        &mut self.arrays.envois
    }

    pub fn new(ground: Arc<dyn Ground>, seed: u64, material: Handle<GroundMaterial>) -> Self {
        Self {
            ground,
            seed,
            chunks: HashMap::new(),
            material,
            ortho: None,
            casters: None,
            arrays: Arrays::default(),
            slots: HashMap::new(),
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
    let mut arrays = std::mem::take(&mut terrain.arrays);
    let mut new_slots: Vec<(Entity, Option<Slot>)> = Vec::new();
    let keys: Vec<ChunkKey> = terrain.chunks.keys().copied().collect();
    for key in keys {
        match terrain.chunks.get_mut(&key) {
            Some(Chunk::Building(task, bucket)) => {
                let bucket = *bucket;
                if let Some(mut mesh) = check_ready(task) {
                    let (chunk_material, slot) = make_material(
                        &mut mesh,
                        &mut images,
                        &mut materials,
                        &material,
                        &mut arrays,
                    );
                    let mut ec = commands.spawn((
                        Mesh3d(meshes.add(to_mesh(&mut mesh))),
                        MeshMaterial3d(chunk_material),
                        Transform::default(),
                        ChunkTag(key),
                    ));
                    if key.level >= 1 {
                        ec.insert(bevy::light::NotShadowCaster);
                    }
                    let e = ec.id();
                    new_slots.push((e, slot));
                    terrain.chunks.insert(key, Chunk::Ready(e, bucket));
                }
            }
            Some(Chunk::Rebaking(e, bucket, task)) => {
                let (e, bucket) = (*e, *bucket);
                if let Some(mut mesh) = check_ready(task) {
                    let (chunk_material, slot) = make_material(
                        &mut mesh,
                        &mut images,
                        &mut materials,
                        &material,
                        &mut arrays,
                    );
                    new_slots.push((e, slot));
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

    // Couches : la nouvelle remplace l'ancienne (libérée), une entité sans tableau n'en garde pas.
    for (e, slot) in new_slots {
        if let Some(old) = terrain.slots.remove(&e) {
            arrays.release(old);
        }
        if let Some(s) = slot {
            terrain.slots.insert(e, s);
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
            if let Some(old) = terrain.slots.remove(&e) {
                arrays.release(old);
            }
        }
    }
    terrain.arrays = arrays;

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
    arrays: &mut Arrays,
) -> (Handle<GroundMaterial>, Option<Slot>) {
    // Photo compressée de taille courante : rangée dans une couche libre du tableau de sa taille (matériau commun).
    if let Some((side, data, true)) = &mesh.texture
        && !array_disabled()
        && array_allowed(*side)
        && let Some((rank, a)) = arrays.array_for(*side, material, images, materials)
        && data.len() == a.layer_bytes
        && let Some(layer) = a.free.pop()
    {
        let envoi = crate::couches::Envoi::new(a.image.id(), *side, layer, data.clone());
        let material = a.material.clone();
        arrays.envois.push(envoi);
        mesh.layer = Some(layer);
        mesh.texture = None;
        return (material, Some(Slot { array: rank, layer }));
    }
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
            (materials.add(m), None)
        }
        None => (material.clone(), None),
    }
}

/// `FG_SANS_TABLEAU=1` : un matériau par morceau, comme avant (comparaison de coût).
fn array_disabled() -> bool {
    std::env::var_os("FG_SANS_TABLEAU").is_some()
}

/// Essai : `FG_TABLEAU_TAILLES=128,256` limite les tailles rangées en tableau.
fn array_allowed(side: usize) -> bool {
    std::env::var("FG_TABLEAU_TAILLES")
        .map_or(true, |v| v.split(',').any(|t| t.trim().parse() == Ok(side)))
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
    fn la_taille_d_une_couche_est_celle_de_la_chaine_bc1() {
        for side in [8usize, 16, 128, 512] {
            let rgba = vec![200u8; side * side * 4];
            let (chain, _) = crate::toits_tuiles::mip_chain(side, side, &rgba, true);
            assert_eq!(
                super::layer_bytes(side),
                crate::ortho::bc1_chain(&chain, side).len(),
                "{side}"
            );
        }
    }

    #[test]
    fn les_couches_se_rendent_et_ne_se_perdent_pas() {
        let mut a = super::Arrays::default();
        // Un tableau sans entrée : libérer une couche inexistante ne plante pas.
        a.release(super::Slot { array: 3, layer: 5 });
        assert!(super::ARRAY_SIDES.contains(&128) && super::ARRAY_SIDES.contains(&2048));
        assert_eq!(super::layers_for_side(2048), 8);
        const { assert!(super::ARRAY_LAYERS * super::MAX_ARRAYS >= 1_000) };
    }

    #[test]
    fn la_surface_affichee_suit_les_triangles_du_maillage() {
        struct Bosse;
        impl Ground for Bosse {
            fn height(&self, x: f64, y: f64) -> f64 {
                x * y / 1000.0
            }
        }
        // Loin du terrain : maille de 32 m, sommets exacts, et plan entre eux.
        let (x, y) = (10_240.0, 20_480.0);
        assert!((super::hauteur_maillage(&Bosse, x, y) - x * y / 1000.0).abs() < 1e-6);
        let milieu = super::hauteur_maillage(&Bosse, x + 16.0, y + 16.0);
        let diagonale = 0.5 * (Bosse.height(x + 32.0, y) + Bosse.height(x, y + 32.0));
        assert!((milieu - diagonale).abs() < 1e-6);
        // Près du terrain, la maille est de 16 m.
        assert_eq!(
            super::grid_de(ChunkKey {
                level: 0,
                ix: -1,
                iy: 0
            }),
            128
        );
        assert_eq!(
            super::grid_de(ChunkKey {
                level: 0,
                ix: 3,
                iy: 0
            }),
            64
        );
        assert_eq!(
            super::grid_de(ChunkKey {
                level: 2,
                ix: 0,
                iy: 0
            }),
            40
        );
    }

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
