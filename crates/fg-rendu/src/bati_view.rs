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
    Building, BuildingMesh, FLOOR_HEIGHT, PLAIN_UV, ROLE_BRICK, ROLE_DOOR, ROLE_GLASS, ROLE_ZINC,
    centroid, extrude_at, extrude_detailed_at, extrude_roofed_at, grid, house_hash, merge,
    signed_area,
};
use fg_sim::fg_zone::fiche::{self, Couverture, Paroi, Style};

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

/// La matière passe au shader par l'alpha de la couleur de sommet.
fn code_matiere(m: Paroi) -> f32 {
    1.0 - f32::from(m as u8) / 8.0
}

/// Étages des murs : `v = 1` au sol visible, un nombre entier d'étages jusqu'à la corniche (aucune fenêtre coupée), et
/// aucune fenêtre sur les annexes trop basses. Les faces sans façade (toits, pignons) gardent leur point uni.
fn etager(m: &mut BuildingMesh, sol: f32, hauteur: f32) -> f32 {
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
    etages.max(0.0)
}

/// Hauteur (m) du haut des façades au-dessus du sol visible : la gouttière, sous le toit.
fn hauteur_des_murs(m: &BuildingMesh, sol: f32) -> f32 {
    m.positions
        .iter()
        .zip(&m.uvs)
        .zip(&m.normals)
        .filter(|((_, uv), n)| n[1].abs() < 0.5 && **uv != PLAIN_UV)
        .map(|((p, _), _)| p[1] - sol)
        .fold(0.0, f32::max)
}

/// La fiche que lit le shader, par sommet : nombre de travées du mur, puis
/// étages + 16 × style + 128 × couverture + 512 × graine du bâtiment (0 à 255, pour ses choix de couleurs et de portes).
fn fiches_de_sommet(
    m: &BuildingMesh,
    etages: f32,
    style: Style,
    couverture: Couverture,
    graine: u8,
) -> Vec<[f32; 2]> {
    let mut travees = vec![0.0f32; m.positions.len()];
    for t in m.indices.as_chunks::<3>().0 {
        let ids = [t[0] as usize, t[1] as usize, t[2] as usize];
        if ids.iter().any(|&i| m.uvs[i] == PLAIN_UV) {
            continue;
        }
        let n = ids.iter().map(|&i| m.uvs[i][0]).fold(0.0, f32::max);
        for i in ids {
            travees[i] = travees[i].max(n);
        }
    }
    let code = etages.min(15.0)
        + 16.0 * f32::from(style as u8)
        + 128.0 * f32::from(couverture as u8)
        + 512.0 * f32::from(graine);
    travees.into_iter().map(|n| [n, code]).collect()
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
    // Le shader multiplie par la texture de couverture et son gain (1,4) : on vise donc plus bas que la photo.
    let k = (lum * 0.72).clamp(0.028, 0.20) / lum.max(1.0e-4);
    let gris = lum * k;
    lin.map(|v| (gris + (v * k - gris) * 1.35).max(0.01))
}

/// Enduits clairs de la reconstruction et pavillons (teintes d'essai NON VÉRIFIÉES).
const WALLS_CLAIRS: [[f32; 3]; 3] = [
    [0.720, 0.680, 0.560],
    [0.750, 0.730, 0.660],
    [0.640, 0.590, 0.470],
];
/// Pierre calcaire : blonde, crème, grise (multiplie la texture de pierre).
const PIERRES: [[f32; 3]; 4] = [
    [1.00, 0.93, 0.78],
    [1.00, 0.96, 0.86],
    [0.92, 0.84, 0.68],
    [0.82, 0.80, 0.74],
];
/// Bardages de bois : brut grisé, brun, noirci.
const BOIS: [[f32; 3]; 3] = [
    [0.230, 0.200, 0.160],
    [0.220, 0.120, 0.055],
    [0.070, 0.055, 0.045],
];
/// Bacs acier et fibrociment : gris, vert, sable, ardoise, blanc cassé, rouille.
const METAUX: [[f32; 3]; 6] = [
    [0.380, 0.390, 0.390],
    [0.090, 0.180, 0.120],
    [0.460, 0.400, 0.280],
    [0.130, 0.160, 0.200],
    [0.640, 0.640, 0.600],
    [0.260, 0.120, 0.070],
];
/// Portes : bois sombre, vert, bleu, rouge, blanc, anthracite.
const PORTES: [[f32; 3]; 6] = [
    [0.160, 0.085, 0.040],
    [0.050, 0.120, 0.085],
    [0.055, 0.110, 0.190],
    [0.190, 0.035, 0.030],
    [0.640, 0.630, 0.590],
    [0.045, 0.050, 0.058],
];

/// Couleur d'un sommet selon la pente de sa face (`ny` = composante verticale de la normale) : murs, pans de toit, toit
/// plat ; `h` est le hachage du bâtiment, `photo` la couleur de son toit vu d'en haut.
fn face_color(
    ny: f32,
    h: u64,
    paroi: Paroi,
    style: Style,
    couverture: Couverture,
    photo: Option<[u8; 3]>,
) -> [f32; 4] {
    // ± 6 % de luminosité par bâtiment.
    let k = 0.94 + 0.12 * fg_sim::fg_base::unit(h >> 8) as f32;
    let de = |t: &[[f32; 3]]| t[((h >> 24) % t.len() as u64) as usize];
    let teinte = |c: [f32; 3], alpha: f32| [c[0] * k, c[1] * k, c[2] * k, alpha];
    if ny > 0.3
        && let Some(p) = photo
    {
        // Le toit a la couleur qu'on lui voit d'en haut sur la photo aérienne.
        let c = couleur_de_toit(p);
        [c[0], c[1], c[2], 1.0]
    } else if ny > 0.99 {
        // Toit plat (immeubles, entrepôts, maisons modernes).
        teinte(de(&FLAT_ROOFS), 1.0)
    } else if ny > 0.3 {
        teinte(
            match couverture {
                Couverture::Tuile => de(&[[0.36, 0.12, 0.06], [0.24, 0.13, 0.08]]),
                Couverture::Ardoise => [0.10, 0.12, 0.16],
                Couverture::Metal => de(&[[0.30, 0.31, 0.32], [0.22, 0.21, 0.19]]),
                Couverture::Plate => [0.24, 0.23, 0.21],
            },
            1.0,
        )
    } else {
        let c = match paroi {
            Paroi::Enduit if style == Style::Reconstruction => de(&WALLS_CLAIRS),
            Paroi::Enduit => de(&WALLS),
            Paroi::Brique => [0.95, 0.95, 0.95],
            Paroi::Pierre => de(&PIERRES),
            Paroi::Beton => [0.55, 0.55, 0.52],
            Paroi::Bois => de(&BOIS),
            Paroi::Metal => de(&METAUX),
        };
        teinte(c, code_matiere(paroi))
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
) -> Option<Cellule> {
    let ids = data.cells.get(&c)?;
    let center = cell_center(c);
    let mut colors: Vec<[f32; 4]> = Vec::new();
    let mut fiches: Vec<[f32; 2]> = Vec::new();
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
                fiche: b.fiche,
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
            let murs = hauteur_des_murs(&m, ground_vis);
            let etages = etager(&mut m, ground_vis, murs);
            let h = house_hash(b);
            let photo = toits.get(i).copied().flatten();
            let style = fiche::style(&b.fiche, signed_area(&b.footprint).abs(), h);
            let paroi = fiche::paroi(&b.fiche, style, h);
            let couverture = fiche::couverture(&b.fiche, style, photo, h);
            fiches.extend(fiches_de_sommet(
                &m,
                etages,
                style,
                couverture,
                (h >> 48) as u8,
            ));
            colors.extend(m.normals.iter().enumerate().map(|(k, n)| {
                let mut c = match m.roles.get(k).copied().unwrap_or(0) {
                    ROLE_BRICK => [0.95, 0.90, 0.88, code_matiere(Paroi::Brique)],
                    ROLE_DOOR => {
                        let p = PORTES[((h >> 40) % PORTES.len() as u64) as usize];
                        [p[0], p[1], p[2], 1.0]
                    }
                    ROLE_ZINC => [0.26, 0.28, 0.29, 1.0],
                    ROLE_GLASS => [0.14, 0.19, 0.27, 1.0],
                    _ => face_color(n[1], h, paroi, style, couverture, photo),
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
    (!m.indices.is_empty() && colors.len() == m.positions.len() && fiches.len() == colors.len())
        .then_some(Cellule {
            maillage: m,
            couleurs: colors,
            fiches,
        })
}

/// Une cellule prête : maillage, couleur et fiche de chaque sommet.
struct Cellule {
    maillage: BuildingMesh,
    couleurs: Vec<[f32; 4]>,
    fiches: Vec<[f32; 2]>,
}

fn to_bevy(c: Cellule) -> Mesh {
    let (m, colors) = (c.maillage, c.couleurs);
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, m.positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, m.normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, m.uvs)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, c.fiches)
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
        let Some(cellule) = build_cell(&data, ts.ground.as_ref(), *c, lod, &toits.couleurs) else {
            continue;
        };
        if let Some((old, _)) = view.live.remove(c) {
            commands.entity(old).despawn();
        }
        let [mx, my] = cell_center(*c);
        let mut ec = commands.spawn((
            Mesh3d(meshes.add(to_bevy(cellule))),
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
            fiche: Default::default(),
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
    fn la_matiere_tient_dans_l_alpha_et_la_fiche_dans_la_seconde_uv() {
        for m in [
            Paroi::Enduit,
            Paroi::Brique,
            Paroi::Pierre,
            Paroi::Beton,
            Paroi::Bois,
            Paroi::Metal,
        ] {
            // Le shader relit : (1 − alpha) × 8, arrondi.
            assert_eq!(((1.0 - code_matiere(m)) * 8.0).round() as u8, m as u8);
        }
        let b = Building {
            footprint: vec![[0.0, 0.0], [14.0, 0.0], [14.0, 7.0], [0.0, 7.0]],
            height: 6.0,
            ground: 0.0,
            fiche: Default::default(),
        };
        let mut m = extrude_at(&b, 0.0, [0.0, 0.0]);
        let murs = hauteur_des_murs(&m, 0.0);
        assert_eq!(murs, 6.0);
        let etages = etager(&mut m, 0.0, murs);
        let f = fiches_de_sommet(&m, etages, Style::Hangar, Couverture::Metal, 2);
        assert_eq!(f.len(), m.positions.len());
        // 14 m : quatre travées ; 2 étages, style 3, couverture 2, graine 2.
        assert_eq!(f[0], [4.0, 2.0 + 48.0 + 256.0 + 1024.0]);
        // Le toit n'a pas de travées.
        assert_eq!(f.last().map(|x| x[0]), Some(0.0));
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
