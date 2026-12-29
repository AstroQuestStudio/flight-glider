//! Bâti en 3D (BD TOPO de l'IGN) : les bâtiments proches de la caméra sont extrudés (murs et toit plat) et fusionnés
//! en un maillage par cellule de 400 m, créé à la volée et retiré quand la caméra s'éloigne.
//!
//! Toits à deux pans pour les petites maisons rectangulaires (hypothèse de forme, la BD TOPO ne donne que l'emprise et la
//! hauteur), toits plats sinon. Chaque bâtiment a sa matière (enduit, brique, pierre, béton) et sa teinte, choisies par
//! hachage de sa position ; fenêtres, volets et matières viennent de `toits_tuiles`.
//! Les données viennent de `tools/telecharger-bati.ps1` (dossier `data/bati`), absentes : rien n'est affiché.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use bevy::{
    asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology,
};
use fg_sim::fg_base::{DVec3, Ground};
use fg_sim::fg_zone::bati::{
    Building, BuildingMesh, FLOOR_HEIGHT, PLAIN_UV, ROLE_BRICK, ROLE_DOOR, ROLE_GLASS, centroid,
    extrude_at, extrude_detailed_at, extrude_roofed_at, grid, merge, signed_area,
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

impl BatiView {
    /// Le matériau des façades, pour les murs et les clochers des repères.
    pub fn materiau(&self) -> Handle<BuildingMaterial> {
        self.material.clone()
    }
}

#[derive(Component)]
pub struct BatiCell(pub (i64, i64));

/// Couleur de chaque toit sur la photo aérienne, et la liste de bâtiments pour laquelle elle a été relevée.
#[derive(Default)]
pub struct Toits {
    pour: usize,
    couleurs: Vec<Option<[u8; 3]>>,
}

pub fn setup(
    mut commands: Commands,
    mut materials: ResMut<Assets<BuildingMaterial>>,
    mut images: ResMut<Assets<Image>>,
    args: Res<crate::Args>,
) {
    let base = StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.9,
        reflectance: 0.1,
        ..default()
    };
    let relief = if args.no_tiles {
        0.0
    } else {
        DEFAULT_TILE_STRENGTH
    };
    let material = materials.add(BuildingMaterial {
        base,
        extension: RoofTiles::new(
            relief,
            !args.no_facades,
            crate::toits_tuiles::fabriquer(&mut images),
        ),
    });
    commands.insert_resource(BatiView {
        material,
        live: HashMap::new(),
    });
}

fn cell_center(c: (i64, i64)) -> [f64; 2] {
    [(c.0 as f64 + 0.5) * CELL, (c.1 as f64 + 0.5) * CELL]
}

/// Murs enduits (crème, blanc cassé, ocre, rose pâle, gris clair, jaune pâle, beige ; teintes d'essai NON VÉRIFIÉES).
const WALLS: [[f32; 3]; 7] = [
    [0.660, 0.580, 0.450],
    [0.720, 0.700, 0.630],
    [0.580, 0.430, 0.220],
    [0.600, 0.410, 0.330],
    [0.470, 0.470, 0.440],
    [0.680, 0.580, 0.310],
    [0.550, 0.520, 0.390],
];

/// Matière d'un mur, couche du shader des façades : 0 enduit, 1 brique, 2 pierre, 3 béton.
const ENDUIT: u8 = 0;
const BRIQUE: u8 = 1;
const PIERRE: u8 = 2;
const BETON: u8 = 3;
/// Au-delà de cette emprise (m²), un bâtiment est souvent en béton ou en bardage (entrepôt, gymnase, immeuble).
const GRANDE_EMPRISE: f64 = 600.0;

/// La matière des murs d'un bâtiment, choisie par hachage de sa position. Proportions NON VÉRIFIÉES : enduit, brique et
/// pierre calcaire pour les maisons, plus de béton pour les grandes emprises.
fn matiere_mur(x: f64, y: f64, emprise: f64) -> u8 {
    let h = fg_sim::fg_base::hash_cell(41, (x * 0.5).floor() as i64, (y * 0.5).floor() as i64, 0);
    let t = fg_sim::fg_base::unit(h);
    if emprise > GRANDE_EMPRISE {
        if t < 0.6 { BETON } else { ENDUIT }
    } else if t < 0.48 {
        ENDUIT
    } else if t < 0.72 {
        BRIQUE
    } else {
        PIERRE
    }
}

/// La matière passe au shader par l'alpha de la couleur de sommet.
fn code_matiere(m: u8) -> f32 {
    1.0 - f32::from(m) / 8.0
}

/// Étages des murs : `v = 1` au sol visible, un nombre entier d'étages jusqu'à la corniche (aucune fenêtre coupée), et
/// aucune fenêtre sur les annexes trop basses. Les faces sans façade (toits, pignons) gardent leur point uni.
fn etager(m: &mut BuildingMesh, sol: f32, hauteur: f32) {
    let etages = (hauteur / FLOOR_HEIGHT as f32 + 0.25).floor();
    for ((uv, p), n) in m.uvs.iter_mut().zip(&m.positions).zip(&m.normals) {
        if n[1].abs() < 0.5 && *uv != PLAIN_UV {
            uv[1] = if etages >= 1.0 {
                (p[1] - sol) * etages / hauteur + 1.0
            } else {
                0.0
            };
        }
    }
}

/// Toits plats (gravillons, membranes, bitume, zinc) : surtout des gris clairs, rarement un bitume sombre (teintes d'essai).
const FLAT_ROOFS: [[f32; 3]; 8] = [
    [0.100, 0.100, 0.095],
    [0.170, 0.160, 0.140],
    [0.240, 0.220, 0.190],
    [0.130, 0.130, 0.140],
    [0.420, 0.420, 0.400],
    [0.200, 0.180, 0.150],
    [0.080, 0.085, 0.095],
    [0.300, 0.300, 0.310],
];

/// Albédo d'un toit d'après sa couleur sur la photo (sRGB) : la teinte est gardée, un peu ravivée contre le voile de la
/// photo, et la clarté bornée à celles des couvertures (ardoise sombre à bac clair). Réglages jugés à l'œil.
fn couleur_de_toit(photo: [u8; 3]) -> [f32; 3] {
    let lin = photo.map(|v| (f32::from(v) / 255.0).powf(2.2));
    let lum = 0.2126 * lin[0] + 0.7152 * lin[1] + 0.0722 * lin[2];
    let k = lum.clamp(0.035, 0.30) / lum.max(1.0e-4);
    let gris = lum * k;
    lin.map(|v| (gris + (v * k - gris) * 1.25).max(0.01))
}

/// Couleur d'un sommet selon la pente de sa face (`ny` = composante verticale de la normale) : murs enduits (une teinte par
/// bâtiment), pans de toit en tuiles (terre cuite, brun ou ardoise selon le bâtiment), toit plat gris.
fn face_color(ny: f32, x: f64, y: f64, mur: u8, photo: Option<[u8; 3]>) -> [f32; 4] {
    const TILES: [[f32; 3]; 3] = [[0.36, 0.12, 0.06], [0.24, 0.13, 0.08], [0.10, 0.12, 0.16]];
    let cell = ((x * 0.5).floor() as i64, (y * 0.5).floor() as i64);
    // ± 6 % de luminosité par bâtiment.
    let bright = |h: u64| 0.94 + 0.12 * fg_sim::fg_base::unit(h >> 8) as f32;
    if ny > 0.3
        && let Some(p) = photo
    {
        // Le toit a la couleur qu'on lui voit d'en haut sur la photo aérienne.
        let c = couleur_de_toit(p);
        [c[0], c[1], c[2], 1.0]
    } else if ny > 0.99 {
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
        // Mur : la teinte de l'enduit ou du béton ; la brique et la pierre ont leur couleur, à peine nuancée.
        let h = fg_sim::fg_base::hash_cell(31, cell.0, cell.1, 0);
        let c = match mur {
            ENDUIT => WALLS[(h % WALLS.len() as u64) as usize],
            BETON => [0.55, 0.55, 0.52],
            _ => [0.95, 0.95, 0.95],
        };
        let k = bright(h);
        [c[0] * k, c[1] * k, c[2] * k, code_matiere(mur)]
    }
}

/// Maillage fusionné de tous les bâtiments d'une cellule, centré sur le centre de la cellule, avec une couleur de
/// sommet par bâtiment.
fn build_cell(
    data: &BatiData,
    ground: &dyn Ground,
    c: (i64, i64),
    lod: u8,
    toits: &[Option<[u8; 3]>],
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
            let mut m = if data.flat_roofs {
                extrude_at(&taller, gh, center)
            } else if lod == 0 {
                // Proche : débord de toit, cheminée, porte (le sol visible est à `gh + EMBED`).
                extrude_detailed_at(&taller, gh, center, gh + EMBED)
            } else {
                extrude_roofed_at(&taller, gh, center)
            };
            let ground_vis = (gh + EMBED) as f32;
            etager(&mut m, ground_vis, b.height as f32);
            let matiere = matiere_mur(cx, cy, signed_area(&b.footprint).abs());
            colors.extend(m.normals.iter().enumerate().map(|(k, n)| {
                let mut c = match m.roles.get(k).copied().unwrap_or(0) {
                    ROLE_BRICK => [0.95, 0.90, 0.88, code_matiere(BRIQUE)],
                    ROLE_DOOR => [0.28, 0.19, 0.12, 1.0],
                    ROLE_GLASS => [0.14, 0.19, 0.27, 1.0],
                    _ => face_color(n[1], cx, cy, matiere, toits.get(i).copied().flatten()),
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
    terrain: Option<Res<crate::terrain::Terrain>>,
    mut toits: Local<Toits>,
) {
    let _prof = crate::prof::scope("bati_view::update");
    if data.cells.is_empty() {
        return;
    }
    // Les couleurs des toits, relevées une fois par terrain : les cellules déjà faites sans elles sont à refaire.
    if let Some(photos) = terrain.as_ref().and_then(|t| t.photos())
        && toits.pour != Arc::as_ptr(&data.buildings) as usize
    {
        let centres: Vec<[f64; 2]> = data
            .buildings
            .iter()
            .map(|b| centroid(&b.footprint))
            .collect();
        toits.pour = Arc::as_ptr(&data.buildings) as usize;
        toits.couleurs = photos.couleurs_detail(&centres);
        for (_, (e, _)) in view.live.drain() {
            commands.entity(e).despawn();
        }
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
        let Some((m, colors)) = build_cell(&data, ts.ground.as_ref(), *c, lod, &toits.couleurs)
        else {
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
    fn les_etages_commencent_au_sol_et_tombent_juste_sous_la_corniche() {
        let b = Building {
            footprint: vec![[0.0, 0.0], [12.0, 0.0], [12.0, 8.0], [0.0, 8.0]],
            height: 7.0 + EMBED,
            ground: 0.0,
        };
        let mut m = extrude_at(&b, -EMBED, [0.0, 0.0]);
        etager(&mut m, 0.0, 7.0);
        // 7 m : deux étages entiers, de v = 1 au sol à v = 3 à la corniche.
        let haut = m.uvs.iter().map(|u| u[1]).fold(0.0, f32::max);
        assert!((haut - 3.0).abs() < 1e-4, "{haut}");
        // Sous le sol (la partie enfoncée) : v < 1, donc pas de fenêtre enterrée.
        let enterres: Vec<f32> = m
            .positions
            .iter()
            .zip(&m.uvs)
            .filter(|(p, _)| p[1] < 0.0)
            .map(|(_, u)| u[1])
            .collect();
        assert!(!enterres.is_empty() && enterres.iter().all(|&v| v < 1.0));
        // Une annexe de 2 m n'a pas de fenêtre.
        etager(&mut m, 0.0, 2.0);
        assert!(
            m.uvs
                .iter()
                .zip(&m.normals)
                .all(|(u, n)| n[1].abs() > 0.5 || u[1] < 1.0)
        );
    }

    #[test]
    fn la_matiere_du_mur_est_stable_et_tient_dans_l_alpha() {
        let toutes: std::collections::HashSet<u8> = (0..400)
            .map(|i| matiere_mur(f64::from(i) * 37.0, 12.0, 90.0))
            .collect();
        assert_eq!(toutes, [ENDUIT, BRIQUE, PIERRE].into_iter().collect());
        for m in [ENDUIT, BRIQUE, PIERRE, BETON] {
            // Le shader relit : (1 − alpha) × 8, arrondi.
            assert_eq!(((1.0 - code_matiere(m)) * 8.0).round() as u8, m);
        }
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
