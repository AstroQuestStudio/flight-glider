//! Les nuages en volume pour tout le ciel.
//!
//! Aucun nuage n'est une carte ou un objet : la météo de `fg-atmo` (tranches de la montée de l'air, pluie, enclume) est
//! écrite dans une carte vue de dessus, puis un calcul sur la carte graphique lance des rayons dans cette carte et un bruit
//! 3D, et remplit un panorama de tout le ciel **une bande par image**. La composition replace chaque pixel à sa distance :
//! les nuages proches comme lointains ont du volume et de la parallaxe, pour le prix d'une bande par image.
//!
//! Trois panoramas tournent : l'un s'efface, l'autre apparaît, le troisième se calcule. Chacun porte la couleur (huit
//! octets par texel) et la distance de ce qui est vu, sur deux octets en segments (voir `ciel_distance.rs`) : deux texels
//! par mot de 32 bits, le seul format d'entiers en écriture que toute carte garantisse (`r16uint` en stockage ne l'est
//! pas). `FG_CIEL_R32F=1` revient à la distance exacte sur quatre octets.

use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU32, Ordering},
};

use bevy::{
    asset::{RenderAssetUsages, embedded_asset, load_embedded_asset},
    camera::visibility::NoFrustumCulling,
    core_pipeline::schedule::camera_driver,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    light::NotShadowCaster,
    mesh::MeshVertexBufferLayoutRef,
    pbr::{Material, MaterialPipeline, MaterialPipelineKey, MaterialPlugin},
    prelude::*,
    reflect::TypePath,
    render::{
        Render, RenderApp, RenderStartup, RenderSystems,
        extract_resource::{ExtractResource, ExtractResourcePlugin},
        render_asset::RenderAssets,
        render_resource::{
            binding_types::{sampler, texture_2d, texture_3d, texture_storage_2d, uniform_buffer},
            *,
        },
        renderer::{RenderContext, RenderDevice, RenderGraph, RenderQueue},
        texture::GpuImage,
    },
    shader::ShaderRef,
    tasks::{AsyncComputeTaskPool, Task, block_on, futures_lite::future::poll_once},
};
use fg_sim::{fg_atmo::Cloud, fg_base::DVec3};

use crate::{Clock, RenderOrigin, scene::MainCamera, to_render};

#[cfg(test)]
#[path = "ciel_distance.rs"]
mod distance;
#[cfg(test)]
#[path = "ciel_marche.rs"]
mod marche;

/// Côté de la carte météo (texels) et du carré qu'elle couvre (m). La carte se répète au-delà : l'horizon reste nuageux.
const CARTE: usize = 1024;
const COTE_M: f64 = 60_000.0;
/// Côté (cases) de la grille d'occupation : le rayon traverse d'un coup les cases sans nuage, sans risquer d'en enjamber.
const GRILLE: usize = 128;
/// Distance au-delà de laquelle on ne lance plus de rayon (m).
const PORTEE_M: f32 = 80_000.0;
/// Échelles d'altitude des canaux de la carte (m), comme dans le shader.
const ALT_BASE_MAX: f64 = 8_000.0;
const ALT_SOMMET_MAX: f64 = 16_000.0;
/// Nombre de bandes verticales : une par image.
const BANDES: u32 = 64;
/// Côté du bruit 3D et nombre de niveaux.
const BRUIT: usize = 64;
const NIVEAUX: u32 = 4;
/// Période commune des échantillons du bruit (m) : multiple de 1 500, 390 et 310.
const PERIODE_M: f64 = 1_209_000.0;

#[derive(Clone, Copy, Debug, Default, ShaderType)]
struct Params {
    cam: Vec4,
    soleil: Vec4,
    carte: Vec4,
    derive: Vec4,
    tuile: UVec4,
    reglage: UVec4,
}

/// Une bande à calculer.
#[derive(Clone)]
struct Tache {
    numero: u32,
    couleur: Handle<Image>,
    distance: Handle<Image>,
    params: Params,
}

/// Ce que le monde principal demande à la carte graphique.
#[derive(Resource, Clone, ExtractResource, Default)]
#[extract_app(RenderApp)]
pub struct Travail {
    tache: Option<Tache>,
    carte_a: Handle<Image>,
    carte_b: Handle<Image>,
    grille: Handle<Image>,
    bruit: Handle<Image>,
}

/// Ce que la carte graphique répond : son programme est-il prêt, et quelle est la dernière tâche exécutée.
#[derive(Resource, Clone, Default)]
pub struct Fait {
    pret: Arc<AtomicBool>,
    numero: Arc<AtomicU32>,
}

#[derive(Clone, Copy, ShaderType, Debug, Default)]
pub struct Vue {
    ancien: Vec4,
    nouveau: Vec4,
    eclair: Vec4,
    ancre: Vec4,
    soleil: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct Composition {
    #[uniform(0)]
    vue: Vue,
    #[texture(1)]
    #[sampler(2)]
    couleur_ancienne: Handle<Image>,
    #[texture(3)]
    couleur_nouvelle: Handle<Image>,
    #[texture(4, sample_type = "u_int")]
    distance_ancienne: Handle<Image>,
    #[texture(5, sample_type = "u_int")]
    distance_nouvelle: Handle<Image>,
    #[texture(6, dimension = "3d")]
    #[sampler(7)]
    bruit: Handle<Image>,
}

impl Material for Composition {
    fn fragment_shader() -> ShaderRef {
        "embedded://fg_rendu/ciel_compose.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    // Dessiné avant les autres matières transparentes (verrière, disques d'hélice), qui passent donc devant.
    fn depth_bias(&self) -> f32 {
        -1.0e9
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

#[derive(Component)]
pub struct Dome;

/// État du cycle de calcul.
#[derive(Resource)]
pub struct CielVol {
    couleurs: [Handle<Image>; 3],
    distances: [Handle<Image>; 3],
    matiere: Handle<Composition>,
    taille: UVec2,
    pas: UVec2,
    /// Rôles des trois panoramas : celui qui s'efface, celui qui apparaît, celui qu'on calcule.
    ancien: usize,
    affiche: usize,
    calcul: usize,
    /// Point de vue (repère local du cœur : est, nord, altitude) de chaque panorama.
    points: [DVec3; 3],
    /// Bande suivante ; `None` tant que le premier panorama complet n'est pas fait.
    bande: Option<u32>,
    numero: u32,
    attendu: u32,
    /// Images écoulées depuis la demande du premier panorama.
    attente: u32,
    params: Params,
    /// Météo du prochain panorama, en préparation sur une tâche de fond.
    prochaine: Option<Task<(Carte, Instant)>>,
}

/// Bruit en valeur dans `[0, 1]` pour un nœud d'une grille périodique.
fn alea(x: i32, y: i32, z: i32, periode: i32, graine: u32) -> f32 {
    let f = |v: i32| v.rem_euclid(periode) as u32;
    let mut h = f(x)
        .wrapping_mul(0x8da6_b343)
        .wrapping_add(f(y).wrapping_mul(0xd816_3841))
        .wrapping_add(f(z).wrapping_mul(0xcb1a_b31f))
        .wrapping_add(graine.wrapping_mul(0x9e37_79b9));
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    (h >> 8) as f32 / (1u32 << 24) as f32
}

/// Bruit de valeur lissé, périodique, à la fréquence `f` (cellules sur le côté du cube).
fn lisse(p: Vec3, f: i32, graine: u32) -> f32 {
    let q = p * f as f32;
    let i = q.floor().as_ivec3();
    let t = q - q.floor();
    let t = t * t * (Vec3::splat(3.0) - 2.0 * t);
    let n = |dx, dy, dz| alea(i.x + dx, i.y + dy, i.z + dz, f, graine);
    let x0 = n(0, 0, 0).lerp(n(1, 0, 0), t.x);
    let x1 = n(0, 1, 0).lerp(n(1, 1, 0), t.x);
    let x2 = n(0, 0, 1).lerp(n(1, 0, 1), t.x);
    let x3 = n(0, 1, 1).lerp(n(1, 1, 1), t.x);
    x0.lerp(x1, t.y).lerp(x2.lerp(x3, t.y), t.z)
}

/// Bruit cellulaire inversé (1 au cœur d'une bulle), périodique.
fn bulles(p: Vec3, f: i32, graine: u32) -> f32 {
    let q = p * f as f32;
    let i = q.floor().as_ivec3();
    let mut d = 9.0f32;
    for dz in -1..=1 {
        for dy in -1..=1 {
            for dx in -1..=1 {
                let c = i + IVec3::new(dx, dy, dz);
                let germe = c.as_vec3()
                    + Vec3::new(
                        alea(c.x, c.y, c.z, f, graine),
                        alea(c.x, c.y, c.z, f, graine + 1),
                        alea(c.x, c.y, c.z, f, graine + 2),
                    );
                d = d.min(q.distance_squared(germe));
            }
        }
    }
    (1.0 - d.sqrt()).clamp(0.0, 1.0)
}

/// Le bruit 3D : r la masse (bruit lisse gonflé de bulles), g, b, a des bulles de plus en plus petites.
fn cuire_bruit() -> Vec<u8> {
    let n = BRUIT;
    let mut v = vec![0u8; n * n * n * 4];
    std::thread::scope(|s| {
        for (z, tranche) in v.chunks_mut(n * n * 4).enumerate() {
            s.spawn(move || {
                for y in 0..n {
                    for x in 0..n {
                        let p = Vec3::new(x as f32, y as f32, z as f32) / n as f32;
                        let doux =
                            0.6 * lisse(p, 4, 11) + 0.3 * lisse(p, 8, 12) + 0.1 * lisse(p, 16, 13);
                        let w = [bulles(p, 4, 21), bulles(p, 8, 31), bulles(p, 16, 41)];
                        let amas = 0.65 * w[0] + 0.25 * w[1] + 0.1 * w[2];
                        // « Perlin-Worley » : le bruit lisse, poussé vers le haut là où il y a des bulles.
                        let masse = (amas + (doux - 0.35).max(0.0) * 0.9).clamp(0.0, 1.0);
                        let o = (y * n + x) * 4;
                        for (k, val) in [masse, w[0], w[1], w[2]].into_iter().enumerate() {
                            tranche[o + k] = (val * 255.0).round() as u8;
                        }
                    }
                }
            });
        }
    });
    // Niveaux réduits : moyenne de 2×2×2.
    let mut debut = 0;
    let mut cote = n;
    for _ in 1..NIVEAUX {
        let c = cote / 2;
        let suivant = v.len();
        v.resize(suivant + c * c * c * 4, 0);
        for z in 0..c {
            for y in 0..c {
                for x in 0..c {
                    for k in 0..4 {
                        let mut s = 0u32;
                        for i in 0..8 {
                            let (sx, sy, sz) =
                                (2 * x + (i & 1), 2 * y + (i >> 1 & 1), 2 * z + (i >> 2));
                            s += u32::from(v[debut + ((sz * cote + sy) * cote + sx) * 4 + k]);
                        }
                        v[suivant + ((z * c + y) * c + x) * 4 + k] = ((s + 4) / 8) as u8;
                    }
                }
            }
        }
        debut = suivant;
        cote = c;
    }
    v
}

/// La carte vue de dessus et les bornes d'altitude des nuages qu'elle porte.
struct Carte {
    a: Vec<u8>,
    b: Vec<u8>,
    /// Quatre octets par case, pour le rayon : voir [`grille_des_rayons`].
    grille: Vec<u8>,
    bas: f64,
    haut: f64,
}

fn octet(v: f64) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Parcourt les texels d'un disque, en repliant sur les bords (la carte se répète). `f(indice, distance au centre)`.
fn disque(centre: (f64, f64), rayon: f64, mut f: impl FnMut(usize, f64, f64)) {
    let texel = COTE_M / CARTE as f64;
    let vers = |m: f64| m / texel + CARTE as f64 / 2.0;
    // x vers l'est, y de la texture vers le sud.
    let (cx, cy) = (vers(centre.0), vers(-centre.1));
    let r = (rayon / texel).min(CARTE as f64 / 2.0 - 1.0);
    for j in (cy - r).floor() as i64..=(cy + r).ceil() as i64 {
        for i in (cx - r).floor() as i64..=(cx + r).ceil() as i64 {
            let dx = (i as f64 + 0.5 - cx) * texel;
            let dy = (j as f64 + 0.5 - cy) * texel;
            if dx * dx + dy * dy <= rayon * rayon {
                let n = CARTE as i64;
                f((j.rem_euclid(n) * n + i.rem_euclid(n)) as usize, dx, -dy);
            }
        }
    }
}

/// Écrit les nuages dans la carte, centrée sur `centre` (est, nord). `cisaillement` : décalage vers l'est et le nord par
/// mètre de hauteur, que le shader remet. `sol` donne l'altitude du terrain.
fn dessiner(
    clouds: &[Cloud],
    centre: (f64, f64),
    cisaillement: (f64, f64),
    sol: impl Fn(f64, f64) -> f64,
) -> Carte {
    let mut a = vec![0u8; CARTE * CARTE * 4];
    let mut b = vec![0u8; CARTE * CARTE * 4];
    let (mut bas, mut haut) = (f64::MAX, f64::MIN);
    for c in clouds {
        // Au plus près du centre de la carte : le carré se répète.
        let repli = |d: f64| (d + COTE_M / 2.0).rem_euclid(COTE_M) - COTE_M / 2.0;
        let (x, y) = (repli(c.x - centre.0), repli(c.y - centre.1));
        let terrain = sol(c.x, c.y);
        let base = terrain + c.base_agl;
        let sommet = base + c.thickness.max(60.0);
        bas = bas.min(if c.pluie > 0.05 { terrain } else { base });
        haut = haut.max(sommet);
        let large = c.tranches.iter().fold(c.radius, |m, t| {
            m.max(t.rayon + (t.dx - cisaillement.0 * t.h).hypot(t.dy - cisaillement.1 * t.h))
        });
        disque((x, y), large * 1.45 + 120.0, |i, dx, dy| {
            let mut couverture = 0.0f64;
            let mut hauteur = 0.0f64;
            for t in &c.tranches {
                let ex = dx - (t.dx - cisaillement.0 * t.h);
                let ey = dy - (t.dy - cisaillement.1 * t.h);
                let r = (t.rayon * 1.5).max(120.0);
                let v = ((r - ex.hypot(ey)) / (0.65 * r)).clamp(0.0, 1.0);
                couverture = couverture.max(v);
                hauteur = hauteur.max(t.h * (v * 2.5).min(1.0));
            }
            let o = i * 4;
            let avant = a[o];
            let ici = octet(couverture);
            let cime = octet((base + hauteur.max(c.thickness * 0.3)) / ALT_SOMMET_MAX);
            // Le nuage le plus couvrant impose sa base ; autour de chacun, la base est écrite un peu plus loin que la
            // couverture, pour que le mélange des texels voisins ne la tire pas vers zéro.
            if ici >= avant {
                a[o] = ici;
                a[o + 1] = octet(base / ALT_BASE_MAX);
                a[o + 3] = octet(c.vie);
            }
            if couverture > 0.05 || a[o + 2] == 0 {
                a[o + 2] = a[o + 2].max(cime);
            }
        });
        let (sx, sy) = c.sens;
        if c.pluie > 0.05 {
            let pied = (x + sx * c.radius * 0.8, y + sy * c.radius * 0.8);
            let r = (c.radius * 0.8).max(150.0);
            disque(pied, r, |i, dx, dy| {
                let v = c.pluie * ((r - dx.hypot(dy)) / (0.6 * r)).clamp(0.0, 1.0);
                b[i * 4] = b[i * 4].max(octet(v));
            });
        }
        if c.enclume > 0.0 {
            let l = c.enclume;
            let milieu = (x + sx * l * 0.45, y + sy * l * 0.45);
            let cime = octet((sommet - 500.0) / ALT_SOMMET_MAX);
            disque(milieu, l, |i, dx, dy| {
                // Étalée sous le vent, pincée en travers.
                let long = dx * sx + dy * sy;
                let travers = -dx * sy + dy * sx;
                let d = (long / l).hypot(travers / (0.55 * l));
                let v = ((1.0 - d) / 0.35).clamp(0.0, 1.0);
                if v > 0.0 {
                    let o = i * 4;
                    b[o + 1] = b[o + 1].max(octet(v));
                    b[o + 2] = b[o + 2].max(cime);
                }
            });
        }
    }
    if bas > haut {
        (bas, haut) = (0.0, 0.0);
    }
    // Le cisaillement fait lire la carte un peu plus loin en hauteur : la grille est élargie d'autant.
    let portee = cisaillement.0.hypot(cisaillement.1) * (haut - bas);
    let grille = grille_des_rayons(&a, &b, portee, cisaillement.0.hypot(cisaillement.1) * haut);
    Carte {
        a,
        b,
        grille,
        bas,
        haut: haut + 100.0,
    }
}

/// Élargit une grille répétée de `bord` cases de chaque côté, en gardant `garde` des valeurs voisines.
fn etendre(src: &[u8], bord: usize, garde: impl Fn(u8, u8) -> u8 + Copy) -> Vec<u8> {
    let bord = bord.min(GRILLE / 2);
    let passe = |src: &[u8], en_ligne: bool| {
        (0..GRILLE * GRILLE)
            .map(|k| {
                let (ligne, col) = (k / GRILLE, k % GRILLE);
                (0..=2 * bord)
                    .map(|d| {
                        let d = (d + GRILLE - bord) % GRILLE;
                        if en_ligne {
                            src[ligne * GRILLE + (col + d) % GRILLE]
                        } else {
                            src[(ligne + d) % GRILLE * GRILLE + col]
                        }
                    })
                    .reduce(garde)
                    .unwrap_or(0)
            })
            .collect::<Vec<u8>>()
    };
    passe(&passe(src, true), false)
}

/// Case de la grille du texel d'indice `i` de la carte.
fn case_du_texel(i: usize) -> usize {
    let pas = CARTE / GRILLE;
    (i / CARTE / pas) * GRILLE + (i % CARTE) / pas
}

/// Grille d'occupation de la carte, élargie de `portee` mètres (une case au moins).
fn occupation(a: &[u8], b: &[u8], portee: f64) -> Vec<u8> {
    let case_m = COTE_M / GRILLE as f64;
    let bord = ((portee / case_m).ceil() as usize).clamp(1, 8);
    let mut brute = vec![0u8; GRILLE * GRILLE];
    for (i, (ta, tb)) in a
        .as_chunks::<4>()
        .0
        .iter()
        .zip(b.as_chunks::<4>().0)
        .enumerate()
    {
        if ta[0] | tb[0] | tb[1] != 0 {
            brute[case_du_texel(i)] = 255;
        }
    }
    // Élargissement séparable, en repliant sur les bords comme la carte.
    etendre(&brute, bord, u8::max)
}

/// La grille que lit le rayon, quatre octets par case :
/// r : occupation (la case se traverse d'un coup si elle est vide) ;
/// g, b : plancher et plafond de la matière des cumulus, en 255ᵉˢ de [`ALT_SOMMET_MAX`] : hors de là la densité est
/// nulle, le rayon avance sans lire la carte ;
/// a : pluie ou enclume présentes.
/// `glissement` : plus grand décalage horizontal (m) que le cisaillement met entre un point et le texel qu'il lit.
fn grille_des_rayons(a: &[u8], b: &[u8], portee: f64, glissement: f64) -> Vec<u8> {
    let mut plancher = vec![255u8; GRILLE * GRILLE];
    let mut plafond = vec![0u8; GRILLE * GRILLE];
    let mut voiles = vec![0u8; GRILLE * GRILLE];
    let n = CARTE as isize;
    for (i, (ta, tb)) in a
        .as_chunks::<4>()
        .0
        .iter()
        .zip(b.as_chunks::<4>().0)
        .enumerate()
    {
        // La plupart des texels sont vides : un seul test les écarte.
        if ta[0] | tb[0] | tb[1] == 0 {
            continue;
        }
        if tb[0] | tb[1] != 0 {
            voiles[case_du_texel(i)] = 255;
        }
        if ta[0] == 0 {
            continue;
        }
        // La carte est lue entre quatre texels : la base et la cime vues autour d'un texel couvert mêlent ses voisins.
        let (x, y) = ((i % CARTE) as isize, (i / CARTE) as isize);
        let (mut bas, mut haut) = (255u8, 0u8);
        for dy in -1..=1 {
            let ligne = ((y + dy).rem_euclid(n) * n) as usize;
            for dx in -1..=1 {
                let o = (ligne + (x + dx).rem_euclid(n) as usize) * 4;
                bas = bas.min(a[o + 1]);
                haut = haut.max(a[o + 2]);
            }
        }
        let c = case_du_texel(i);
        plancher[c] = plancher[c].min(bas);
        plafond[c] = plafond[c].max(haut);
    }
    // Une case de plus que le glissement, pour les lectures à cheval sur deux cases.
    let bord = (glissement / (COTE_M / GRILLE as f64)).ceil() as usize + 1;
    let plancher = etendre(&plancher, bord, u8::min);
    let plafond = etendre(&plafond, bord, u8::max);
    let voiles = etendre(&voiles, 1, u8::max);
    occupation(a, b, portee)
        .into_iter()
        .enumerate()
        .flat_map(|(c, occupee)| {
            let (bas, haut) = if plafond[c] == 0 {
                (255, 0)
            } else {
                // La base est écrite en 255ᵉˢ de 8 000 m, la moitié de l'unité de la grille. Un cran de marge de chaque
                // côté pour les arrondis du filtrage.
                (
                    (plancher[c] / 2).saturating_sub(1),
                    plafond[c].saturating_add(1),
                )
            };
            [occupee, bas, haut, voiles[c]]
        })
        .collect()
}

fn image_2d(cote: UVec2, format: TextureFormat, octets: Vec<u8>) -> Image {
    Image::new(
        Extent3d {
            width: cote.x,
            height: cote.y,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        octets,
        format,
        RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD,
    )
}

fn repetee() -> ImageSampler {
    ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        address_mode_w: ImageAddressMode::Repeat,
        mipmap_filter: ImageFilterMode::Linear,
        ..ImageSamplerDescriptor::linear()
    })
}

/// Taille de la texture des distances d'un panorama : compacte, un mot porte deux texels voisins.
fn taille_distances(taille: UVec2, compacte: bool) -> UVec2 {
    if compacte {
        UVec2::new(taille.x / 2, taille.y)
    } else {
        taille
    }
}

/// Panorama : répété en azimut, borné en élévation.
fn panorama(taille: UVec2, format: TextureFormat) -> Image {
    let par_texel = if format == TextureFormat::R32Uint {
        4
    } else {
        8
    };
    let octets = vec![0; (taille.x * taille.y * par_texel) as usize];
    let mut im = image_2d(taille, format, octets);
    im.asset_usage = RenderAssetUsages::RENDER_WORLD;
    im.texture_descriptor.usage =
        TextureUsages::COPY_DST | TextureUsages::STORAGE_BINDING | TextureUsages::TEXTURE_BINDING;
    im.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
    im
}

/// Résolution du panorama et pas de calcul selon la qualité graphique.
fn reglage(q: Option<crate::gfx::Quality>) -> (UVec2, UVec2) {
    use crate::gfx::Quality;
    match q {
        Some(Quality::Light) => (UVec2::new(1024, 512), UVec2::new(64, 4)),
        Some(Quality::Medium) => (UVec2::new(1536, 768), UVec2::new(96, 5)),
        Some(Quality::Ultra) => (UVec2::new(2048, 1024), UVec2::new(192, 6)),
        _ => (UVec2::new(2048, 1024), UVec2::new(128, 6)),
    }
}

pub fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut matieres: ResMut<Assets<Composition>>,
    reglages: Option<Res<crate::gfx::GfxSettings>>,
) {
    let (taille, pas) = reglage(reglages.map(|g| g.nuages));
    let couleurs: [Handle<Image>; 3] =
        std::array::from_fn(|_| images.add(panorama(taille, TextureFormat::Rgba16Float)));
    let exacte = std::env::var("FG_CIEL_R32F").is_ok();
    let distances: [Handle<Image>; 3] = std::array::from_fn(|_| {
        images.add(panorama(
            taille_distances(taille, !exacte),
            TextureFormat::R32Uint,
        ))
    });
    let mut carte = image_2d(
        UVec2::splat(CARTE as u32),
        TextureFormat::Rgba8Unorm,
        vec![0; CARTE * CARTE * 4],
    );
    carte.sampler = repetee();
    let carte_a = images.add(carte.clone());
    let carte_b = images.add(carte);
    let grille = images.add(image_2d(
        UVec2::splat(GRILLE as u32),
        TextureFormat::Rgba8Unorm,
        vec![0; GRILLE * GRILLE * 4],
    ));

    let donnees = cuire_bruit();
    let mut bruit = Image::default();
    bruit.texture_descriptor.size = Extent3d {
        width: BRUIT as u32,
        height: BRUIT as u32,
        depth_or_array_layers: BRUIT as u32,
    };
    bruit.texture_descriptor.dimension = TextureDimension::D3;
    bruit.texture_descriptor.format = TextureFormat::Rgba8Unorm;
    bruit.texture_descriptor.mip_level_count = NIVEAUX;
    bruit.data = Some(donnees);
    bruit.asset_usage = RenderAssetUsages::RENDER_WORLD;
    bruit.sampler = repetee();
    let bruit = images.add(bruit);

    let matiere = matieres.add(Composition {
        vue: Vue::default(),
        couleur_ancienne: couleurs[0].clone(),
        couleur_nouvelle: couleurs[1].clone(),
        distance_ancienne: distances[0].clone(),
        distance_nouvelle: distances[1].clone(),
        bruit: bruit.clone(),
    });
    commands.spawn((
        Mesh3d(
            meshes.add(
                Sphere::new(1_000.0)
                    .mesh()
                    .ico(2)
                    .expect("sphère de détail 2"),
            ),
        ),
        MeshMaterial3d(matiere.clone()),
        Transform::default(),
        // Rien à voir tant que le premier panorama n'est pas calculé.
        Visibility::Hidden,
        NotShadowCaster,
        NoFrustumCulling,
        Dome,
    ));
    commands.insert_resource(Travail {
        tache: None,
        carte_a,
        carte_b,
        grille,
        bruit,
    });
    commands.insert_resource(CielVol {
        couleurs,
        distances,
        matiere,
        taille,
        pas,
        ancien: 0,
        affiche: 1,
        calcul: 2,
        points: [DVec3::ZERO; 3],
        bande: None,
        numero: 0,
        attendu: 0,
        attente: 0,
        prochaine: None,
        params: Params::default(),
    });
}

/// Cisaillement moyen du jour, d'après la cime des nuages : décalage vers l'est et le nord par mètre de hauteur.
fn cisaillement(clouds: &[Cloud]) -> (f64, f64) {
    let (mut sx, mut sy, mut sh) = (0.0, 0.0, 0.0);
    for c in clouds {
        let haut = c.tranches[c.tranches.len() - 1];
        sx += haut.dx;
        sy += haut.dy;
        sh += haut.h;
    }
    let k = if sh > 0.0 { 1.0 / sh } else { 0.0 };
    (sx * k, sy * k)
}

/// Ce qu'il faut relever de la météo, pour un point de vue et un instant, avant de dessiner la carte.
struct Instant {
    point: DVec3,
    centre: (f64, f64),
    soleil: Vec3,
    t: f64,
    vent: (f64, f64),
    cis: (f64, f64),
}

fn relever(clock: &Clock, soleil: Vec3, point: DVec3) -> (Vec<Cloud>, Instant) {
    let texel = COTE_M / CARTE as f64;
    let centre = (
        (point.x / texel).round() * texel,
        (point.y / texel).round() * texel,
    );
    let demi = COTE_M / 2.0;
    let rect = (
        centre.0 - demi,
        centre.1 - demi,
        centre.0 + demi,
        centre.1 + demi,
    );
    let t = clock.sim.time();
    let clouds = clock.sim.atmo.cumulus_in(rect, t);
    let instant = Instant {
        point,
        centre,
        soleil,
        t,
        vent: clock.sim.atmo.mean_wind(1_000.0),
        cis: cisaillement(&clouds),
    };
    (clouds, instant)
}

/// Pose la carte dessinée : textures à envoyer et paramètres communs aux bandes d'un même panorama.
fn poser(
    ciel: &mut CielVol,
    travail: &Travail,
    images: &mut Assets<Image>,
    carte: Carte,
    instant: &Instant,
) {
    for (h, octets) in [
        (&travail.carte_a, carte.a),
        (&travail.carte_b, carte.b),
        (&travail.grille, carte.grille),
    ] {
        if let Some(mut im) = images.get_mut(h) {
            im.data = Some(octets);
        }
    }
    let &Instant {
        point,
        centre,
        soleil,
        t,
        vent,
        cis,
    } = instant;
    let repli = |v: f64| v.rem_euclid(PERIODE_M) as f32;
    ciel.params = Params {
        // Repère du shader : x est, y altitude, z sud, relatif au centre de la carte.
        cam: Vec4::new(
            (point.x - centre.0) as f32,
            point.z as f32,
            -(point.y - centre.1) as f32,
            repli(t * 0.6) / 0.6,
        ),
        soleil: soleil.extend(0.0),
        carte: Vec4::new(
            (1.0 / COTE_M) as f32,
            carte.bas as f32,
            carte.haut as f32,
            PORTEE_M,
        ),
        derive: Vec4::new(
            repli(vent.0 * t - centre.0),
            repli(centre.1 - vent.1 * t),
            cis.0 as f32,
            -cis.1 as f32,
        ),
        tuile: UVec4::ZERO,
        reglage: UVec4::new(ciel.pas.x, ciel.pas.y, ciel.taille.x, ciel.taille.y),
    };
}

/// Prépare tout de suite la météo vue de `point` (premier affichage, saut de vue).
fn preparer(
    ciel: &mut CielVol,
    travail: &Travail,
    images: &mut Assets<Image>,
    clock: &Clock,
    soleil: Vec3,
    point: DVec3,
) {
    let (clouds, instant) = relever(clock, soleil, point);
    let carte = dessiner(&clouds, instant.centre, instant.cis, |x, y| {
        clock.sim.ground.height(x, y)
    });
    poser(ciel, travail, images, carte, &instant);
}

/// Lueur d'éclair : brève, au hasard, dans les nuages d'orage proches.
fn eclair(clouds: &[Cloud], t: f64, sol: impl Fn(f64, f64) -> f64) -> Option<(DVec3, f32)> {
    let instant = (t * 9.0).floor() as i32;
    clouds
        .iter()
        .filter(|c| c.thickness > 6_000.0)
        .find_map(|c| {
            let graine = (c.id as u32) ^ (c.id >> 32) as u32;
            (alea(instant, 0, 0, i32::MAX, graine) > 0.985).then(|| {
                let h = sol(c.x, c.y) + c.base_agl + c.thickness * 0.35;
                (
                    DVec3::new(c.x, c.y, h),
                    0.3 + 0.7 * alea(instant, 1, 0, i32::MAX, graine),
                )
            })
        })
}

/// Déplacement de la caméra (m) qu'aucun vol ne fait entre deux panoramas : au-delà, c'est un saut.
const SAUT_M: f64 = 250.0;

#[allow(clippy::too_many_arguments)]
pub fn update(
    ciel: Option<ResMut<CielVol>>,
    travail: Option<ResMut<Travail>>,
    fait: Res<Fait>,
    clock: Res<Clock>,
    origin: Res<RenderOrigin>,
    soleil: Res<crate::sky::SunState>,
    mut images: ResMut<Assets<Image>>,
    mut matieres: ResMut<Assets<Composition>>,
    cam: Query<&Transform, (With<MainCamera>, Without<Dome>)>,
    mut dome: Query<(&mut Transform, &mut Visibility), With<Dome>>,
    mut orages: Local<(Vec<Cloud>, f64)>,
    reglages: Option<Res<crate::gfx::GfxSettings>>,
) {
    let _prof = crate::prof::scope("ciel_vol::update (nuages)");
    let (Some(mut ciel), Some(mut travail), Ok(cam)) = (ciel, travail, cam.single()) else {
        return;
    };
    let Ok((mut dome, mut visible)) = dome.single_mut() else {
        return;
    };
    dome.translation = cam.translation;
    // Le nombre de pas suit les réglages en vol ; la taille du panorama est fixée à l'entrée en vol.
    if let Some(g) = reglages.filter(|g| g.is_changed()) {
        ciel.pas = reglage(Some(g.nuages)).1;
    }
    if std::env::var("FG_SANS_NUAGES").is_ok() {
        return;
    }
    let ici = DVec3::new(
        origin.0.x + f64::from(cam.translation.x),
        origin.0.y - f64::from(cam.translation.z),
        f64::from(cam.translation.y),
    );
    let termine = fait.numero.load(Ordering::Relaxed);
    // Un saut (changement de vue lointaine, repositionnement) : on repart d'un panorama complet.
    if ciel.bande.is_some() && ciel.points[ciel.affiche].distance(ici) > SAUT_M {
        ciel.bande = None;
        ciel.attendu = 0;
        // L'ancien panorama date d'ailleurs : le mélanger dessinerait des nuages fantômes.
        let ancien = ciel.ancien;
        ciel.points[ancien] = DVec3::ZERO;
        ciel.prochaine = None;
    }
    travail.tache = None;
    let mut part = 1.0;
    match ciel.bande {
        None => {
            if ciel.attendu != 0 && termine >= ciel.attendu {
                // Premier panorama fait : on le montre et on commence le suivant.
                ciel.bande = Some(0);
                let calcul = ciel.calcul;
                ciel.points[calcul] = ici;
                preparer(&mut ciel, &travail, &mut images, &clock, soleil.dir, ici);
                *visible = Visibility::Visible;
            } else if fait.pret.load(Ordering::Relaxed) {
                // Le premier panorama est demandé d'un coup, une seule fois ; redemandé seulement s'il s'est perdu.
                ciel.attente += 1;
                if ciel.attendu == 0 || ciel.attente > 120 {
                    let affiche = ciel.affiche;
                    ciel.points[affiche] = ici;
                    preparer(&mut ciel, &travail, &mut images, &clock, soleil.dir, ici);
                    ciel.numero += 1;
                    ciel.attendu = ciel.numero;
                    ciel.attente = 0;
                    let mut params = ciel.params;
                    params.tuile = UVec4::new(0, 0, ciel.taille.x, ciel.taille.y);
                    travail.tache = Some(Tache {
                        numero: ciel.numero,
                        couleur: ciel.couleurs[affiche].clone(),
                        distance: ciel.distances[affiche].clone(),
                        params,
                    });
                }
            }
        }
        Some(mut bande) => {
            if bande == BANDES {
                // La météo du panorama suivant se dessine à côté (quelques dizaines de millisecondes) : en attendant,
                // le panorama fini reste en fondu complet.
                let tache = ciel.prochaine.get_or_insert_with(|| {
                    let (clouds, instant) = relever(&clock, soleil.dir, ici);
                    let sol = clock.sim.ground.clone();
                    AsyncComputeTaskPool::get().spawn(async move {
                        let carte = dessiner(&clouds, instant.centre, instant.cis, |x, y| {
                            sol.height(x, y)
                        });
                        (carte, instant)
                    })
                });
                if let Some((carte, instant)) = block_on(poll_once(tache)) {
                    ciel.prochaine = None;
                    // Le panorama calculé entre en scène, le plus vieux est recalculé.
                    (ciel.ancien, ciel.affiche, ciel.calcul) =
                        (ciel.affiche, ciel.calcul, ciel.ancien);
                    let calcul = ciel.calcul;
                    ciel.points[calcul] = instant.point;
                    poser(&mut ciel, &travail, &mut images, carte, &instant);
                    bande = 0;
                }
            }
            if bande < BANDES {
                let largeur = ciel.taille.x / BANDES;
                let mut params = ciel.params;
                params.tuile = UVec4::new(bande * largeur, 0, largeur, ciel.taille.y);
                ciel.numero += 1;
                travail.tache = Some(Tache {
                    numero: ciel.numero,
                    couleur: ciel.couleurs[ciel.calcul].clone(),
                    distance: ciel.distances[ciel.calcul].clone(),
                    params,
                });
                bande += 1;
            }
            ciel.bande = Some(bande);
            part = bande as f32 / BANDES as f32;
        }
    }

    // Les orages sont relus une fois par seconde pour les éclairs.
    let t = clock.sim.time();
    if (t - orages.1).abs() > 1.0 {
        let r = 30_000.0;
        orages.0 = clock
            .sim
            .atmo
            .cumulus_in((ici.x - r, ici.y - r, ici.x + r, ici.y + r), t);
        orages.0.retain(|c| c.thickness > 6_000.0);
        orages.1 = t;
    }
    let lueur = eclair(&orages.0, t, |x, y| clock.sim.ground.height(x, y))
        .map_or(Vec4::ZERO, |(p, i)| to_render(p, origin.0).extend(i));

    let Some(mut m) = matieres.get_mut(&ciel.matiere) else {
        return;
    };
    // Avant le premier relais, seul `affiche` contient quelque chose.
    let ancien = if ciel.points[ciel.ancien] == DVec3::ZERO {
        ciel.affiche
    } else {
        ciel.ancien
    };
    let vent = clock.sim.atmo.mean_wind(1_000.0);
    let repli = |v: f64| v.rem_euclid(PERIODE_M) as f32;
    m.vue = Vue {
        ancien: to_render(ciel.points[ancien], origin.0).extend(part),
        nouveau: to_render(ciel.points[ciel.affiche], origin.0).extend(0.0),
        eclair: lueur,
        soleil: crate::sky::teinte_soleil(soleil.elevation_deg).extend(0.0),
        ancre: Vec4::new(
            repli(origin.0.x - vent.0 * t),
            0.0,
            repli(vent.1 * t - origin.0.y),
            0.0,
        ),
    };
    m.couleur_ancienne = ciel.couleurs[ancien].clone();
    m.distance_ancienne = ciel.distances[ancien].clone();
    m.couleur_nouvelle = ciel.couleurs[ciel.affiche].clone();
    m.distance_nouvelle = ciel.distances[ciel.affiche].clone();
}

#[derive(Resource)]
struct Calcul {
    disposition: BindGroupLayoutDescriptor,
    pipeline: CachedComputePipelineId,
    carte: Sampler,
    params: UniformBuffer<Params>,
}

#[derive(Resource, Default)]
struct Liens(Option<(u32, BindGroup)>);

fn init(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    device: Res<RenderDevice>,
    cache: Res<PipelineCache>,
) {
    let disposition = BindGroupLayoutDescriptor::new(
        "ciel_nuages",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (
                texture_storage_2d(TextureFormat::Rgba16Float, StorageTextureAccess::WriteOnly),
                uniform_buffer::<Params>(false),
                texture_2d(TextureSampleType::Float { filterable: true }),
                texture_2d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
                texture_3d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
                texture_storage_2d(TextureFormat::R32Uint, StorageTextureAccess::WriteOnly),
                texture_2d(TextureSampleType::Float { filterable: true }),
            ),
        ),
    );
    let pipeline = cache.queue_compute_pipeline(ComputePipelineDescriptor {
        label: Some("ciel_nuages".into()),
        layout: vec![disposition.clone()],
        shader: load_embedded_asset!(asset_server.as_ref(), "ciel_nuages.wesl"),
        entry_point: Some("calculer".into()),
        ..default()
    });
    let carte = device.create_sampler(&SamplerDescriptor {
        address_mode_u: AddressMode::Repeat,
        address_mode_v: AddressMode::Repeat,
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        ..default()
    });
    commands.insert_resource(Calcul {
        disposition,
        pipeline,
        carte,
        params: UniformBuffer::default(),
    });
}

#[allow(clippy::too_many_arguments)]
fn lier(
    travail: Option<Res<Travail>>,
    calcul: Option<ResMut<Calcul>>,
    mut liens: ResMut<Liens>,
    images: Res<RenderAssets<GpuImage>>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    cache: Res<PipelineCache>,
    fait: Res<Fait>,
) {
    liens.0 = None;
    let (Some(travail), Some(mut calcul)) = (travail, calcul) else {
        return;
    };
    if cache.get_compute_pipeline(calcul.pipeline).is_none()
        || images.get(&travail.carte_a).is_none()
        || images.get(&travail.bruit).is_none()
    {
        return;
    }
    fait.pret.store(true, Ordering::Relaxed);
    let Some(tache) = &travail.tache else {
        return;
    };
    let (Some(couleur), Some(distance), Some(a), Some(b), Some(grille), Some(bruit)) = (
        images.get(&tache.couleur),
        images.get(&tache.distance),
        images.get(&travail.carte_a),
        images.get(&travail.carte_b),
        images.get(&travail.grille),
        images.get(&travail.bruit),
    ) else {
        return;
    };
    calcul.params.set(tache.params);
    calcul.params.write_buffer(&device, &queue);
    let groupe = device.create_bind_group(
        "ciel_nuages",
        &cache.get_bind_group_layout(&calcul.disposition),
        &BindGroupEntries::sequential((
            &couleur.texture_view,
            &calcul.params,
            &a.texture_view,
            &b.texture_view,
            &calcul.carte,
            &bruit.texture_view,
            &bruit.sampler,
            &distance.texture_view,
            &grille.texture_view,
        )),
    );
    liens.0 = Some((tache.numero, groupe));
}

fn calculer(
    mut contexte: RenderContext,
    travail: Option<Res<Travail>>,
    calcul: Option<Res<Calcul>>,
    liens: Res<Liens>,
    cache: Res<PipelineCache>,
    fait: Res<Fait>,
) {
    let (Some(travail), Some(calcul), Some((numero, groupe))) = (travail, calcul, &liens.0) else {
        return;
    };
    let (Some(tache), Some(pipeline)) =
        (&travail.tache, cache.get_compute_pipeline(calcul.pipeline))
    else {
        return;
    };
    let mut passe = contexte
        .command_encoder()
        .begin_compute_pass(&ComputePassDescriptor {
            label: Some("ciel_nuages"),
            ..default()
        });
    passe.set_pipeline(pipeline);
    passe.set_bind_group(0, groupe, &[]);
    passe.dispatch_workgroups(
        tache.params.tuile.z.div_ceil(8),
        tache.params.tuile.w.div_ceil(8),
        1,
    );
    fait.numero.store(*numero, Ordering::Relaxed);
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "ciel_nuages.wesl");
    embedded_asset!(app, "ciel_compose.wesl");
    let fait = Fait::default();
    app.add_plugins((
        MaterialPlugin::<Composition>::default(),
        ExtractResourcePlugin::<Travail>::default(),
    ))
    .insert_resource(fait.clone());
    let Some(rendu) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    rendu
        .insert_resource(fait)
        .init_resource::<Liens>()
        .add_systems(RenderStartup, init)
        .add_systems(Render, lier.in_set(RenderSystems::PrepareBindGroups))
        .add_systems(RenderGraph, calculer.before(camera_driver));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaque_bande_est_paire_et_deux_texels_tiennent_dans_un_mot() {
        use crate::gfx::Quality;
        for q in [
            Some(Quality::Light),
            Some(Quality::Medium),
            Some(Quality::Ultra),
            None,
        ] {
            let (taille, _) = reglage(q);
            let bande = taille.x / BANDES;
            // Sans cela, deux bandes écriraient chacune la moitié d'un même mot.
            assert_eq!((taille.x % BANDES, bande % 2), (0, 0), "{taille}");
            let compacte = taille_distances(taille, true);
            assert_eq!(compacte, UVec2::new(taille.x / 2, taille.y));
            assert_eq!(taille_distances(taille, false), taille);
        }
    }

    #[test]
    fn la_grille_couvre_chaque_nuage_et_ses_abords() {
        let mut a = vec![0u8; CARTE * CARTE * 4];
        let b = a.clone();
        assert!(occupation(&a, &b, 0.0).iter().all(|&v| v == 0));
        // Un texel nuageux dans le coin : sa case et ses voisines, repli compris.
        a[0] = 1;
        let g = occupation(&a, &b, 0.0);
        assert_eq!(g.iter().filter(|&&v| v != 0).count(), 9);
        assert!(g[0] != 0 && g[GRILLE * GRILLE - 1] != 0 && g[2] == 0);
        // Un fort cisaillement élargit d'autant.
        let large = occupation(&a, &b, 1_000.0);
        assert_eq!(large.iter().filter(|&&v| v != 0).count(), 49);
    }
    use fg_sim::fg_atmo::{TRANCHES, Tranche, ciel::Genre};

    fn nuage(x: f64, y: f64) -> Cloud {
        Cloud {
            id: 1,
            x,
            y,
            base_agl: 1_200.0,
            thickness: 700.0,
            radius: 300.0,
            genre: Genre::de(700.0, 0.0),
            tranches: std::array::from_fn(|i| {
                let s = i as f64 / (TRANCHES - 1) as f64;
                Tranche {
                    h: 700.0 * s,
                    rayon: 300.0 * (1.0 - 0.7 * s),
                    dx: 100.0 * s,
                    dy: 0.0,
                }
            }),
            pluie: 0.0,
            vie: 1.0,
            enclume: 0.0,
            sens: (1.0, 0.0),
            tornade: None,
        }
    }

    fn texel(est: f64, nord: f64) -> usize {
        let t = COTE_M / CARTE as f64;
        let i = (est / t + CARTE as f64 / 2.0).floor() as usize;
        let j = (-nord / t + CARTE as f64 / 2.0).floor() as usize;
        (j * CARTE + i) * 4
    }

    #[test]
    fn la_carte_place_le_nuage_sa_base_et_sa_cime() {
        let c = dessiner(
            &[nuage(5_000.0, -3_000.0)],
            (0.0, 0.0),
            // Le cisaillement du nuage d'essai : toutes ses tranches se superposent dans la carte.
            (100.0 / 700.0, 0.0),
            |_, _| 100.0,
        );
        let o = texel(5_000.0, -3_000.0);
        assert!(c.a[o] > 240, "couverture au centre : {}", c.a[o]);
        let base = f64::from(c.a[o + 1]) / 255.0 * ALT_BASE_MAX;
        assert!((base - 1_300.0).abs() < 40.0, "base {base}");
        let cime = f64::from(c.a[o + 2]) / 255.0 * ALT_SOMMET_MAX;
        assert!((cime - 2_000.0).abs() < 70.0, "cime {cime}");
        // Rien au loin, et la cime est plus basse au bord qu'au cœur : un dôme, pas un cylindre.
        assert_eq!(c.a[texel(-5_000.0, 3_000.0)], 0);
        let bord = texel(5_000.0 - 320.0, -3_000.0);
        assert!(c.a[bord] > 0 && c.a[bord + 2] < c.a[o + 2]);
        assert!(c.bas < 1_301.0 && c.haut > 2_000.0);
    }

    #[test]
    fn la_grille_borne_la_matiere_en_hauteur() {
        let c = dessiner(
            &[nuage(5_000.0, -3_000.0)],
            (0.0, 0.0),
            (0.0, 0.0),
            |_, _| 100.0,
        );
        let case = |est: f64, nord: f64| {
            let o = case_du_texel(texel(est, nord) / 4) * 4;
            let m = |v: u8| f64::from(v) / 255.0 * ALT_SOMMET_MAX;
            (
                c.grille[o],
                m(c.grille[o + 1]),
                m(c.grille[o + 2]),
                c.grille[o + 3],
            )
        };
        // Sous le nuage : sa base (1 300 m) et sa cime (2 000 m) sont entre le plancher et le plafond, sans grande marge.
        let (occupee, plancher, plafond, voiles) = case(5_000.0, -3_000.0);
        assert_eq!((occupee, voiles), (255, 0));
        assert!(
            (1_100.0..1_290.0).contains(&plancher),
            "plancher {plancher}"
        );
        assert!((2_000.0..2_200.0).contains(&plafond), "plafond {plafond}");
        // Au loin : rien à aucune hauteur.
        assert_eq!(case(-20_000.0, 10_000.0), (0, ALT_SOMMET_MAX, 0.0, 0));
    }

    #[test]
    fn la_carte_se_repete_d_un_bord_a_l_autre() {
        let c = dessiner(
            &[nuage(COTE_M / 2.0 - 30.0, 0.0)],
            (0.0, 0.0),
            (0.0, 0.0),
            |_, _| 0.0,
        );
        assert!(c.a[texel(-COTE_M / 2.0 + 30.0, 0.0)] > 200);
    }

    #[test]
    fn le_bruit_a_tous_ses_niveaux_et_du_relief() {
        let v = cuire_bruit();
        let attendu: usize = (0..NIVEAUX).map(|n| (BRUIT >> n).pow(3) * 4).sum();
        assert_eq!(v.len(), attendu);
        let masse: Vec<u8> = v[..BRUIT.pow(3) * 4].iter().step_by(4).copied().collect();
        let moyenne = masse.iter().map(|&m| f64::from(m)).sum::<f64>() / masse.len() as f64;
        assert!((60.0..200.0).contains(&moyenne), "moyenne {moyenne}");
        assert!(masse.iter().any(|&m| m < 40) && masse.iter().any(|&m| m > 215));
    }
}
