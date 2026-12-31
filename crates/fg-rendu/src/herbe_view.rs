//! Herbe proche : brins d'herbe en 3D (voir `fg_zone::herbe`) posés par cellules de 24 m autour de la caméra, **seulement
//! quand elle est à moins de 70 m du sol** (au décollage, à l'atterrissage, en rase-mottes) et là où la photo aérienne est
//! verte. Les cellules sont fabriquées une par image et retirées quand la caméra s'éloigne.
//!
//! Limites : pas de vent, pas de fondu au bord du rayon (les brins y sont déjà minuscules), un seul niveau de densité (30 brins
//! par m², **valeur d'essai**), pas d'herbe sans photo aérienne (la couleur du sol en décide). Coût mesuré dans le README.
//! `--herbe m` règle le rayon (0 coupe l'herbe), `--densite-herbe n` la densité.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::Indices,
    pbr::{ExtendedMaterial, MaterialExtension, MaterialPlugin},
    prelude::*,
    reflect::TypePath,
    render::render_resource::{AsBindGroup, PrimitiveTopology},
    shader::ShaderRef,
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
};
use fg_sim::fg_base::DVec3;
use fg_sim::fg_zone::herbe::{GrassMesh, grass_cell};

use crate::{
    CameraSim, RenderOrigin, TerrainSeed,
    airfield_view::{Emprise, emprises, emprises_revetues},
    to_render,
};

/// Côté d'une cellule (m), rayon par défaut (m), densité par défaut (brins par m²) et hauteur maximale de la caméra (m).
const CELL: f64 = 24.0;
pub const DEFAULT_RADIUS: f64 = 45.0;
pub const DEFAULT_DENSITY: f64 = 30.0;
const MAX_AGL: f64 = 70.0;
/// Autour des pistes l'herbe est tondue : distance à l'axe (m) et part de la hauteur gardée (10–38 cm → 3–11 cm).
const TONDU_M: f64 = 220.0;
const TONTE: f32 = 0.3;

/// Raccourcit chaque brin (trois sommets : deux au pied, la pointe) sans toucher à son pied.
fn tondre(positions: &mut [[f32; 3]], garde: f32) {
    for brin in positions.as_chunks_mut::<3>().0 {
        let pied = [0, 1, 2].map(|i| 0.5 * (brin[0][i] + brin[1][i]));
        for i in 0..3 {
            brin[2][i] = pied[i] + (brin[2][i] - pied[i]) * garde;
        }
    }
}

/// Cellules en cours de fabrication en tâche de fond au plus (le fil principal ne calcule jamais de brins).
const MAX_BUILDING: usize = 3;

/// Vent dans l'herbe : extension du matériau standard dont le shader de sommets (`herbe_vent.wesl`) déplace la pointe des
/// brins (poids = alpha de la couleur de sommet). Le fragment reste celui de Bevy.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct GrassWind {
    /// x : temps (s), y : amplitude de la pointe (m ; 0 = pas de vent), zw : réservé.
    #[uniform(100)]
    pub tune: Vec4,
    /// Le vent de la météo ([`Brise::uniforme`]).
    #[uniform(100)]
    pub brise: Vec4,
    /// xy : position XZ en repère rendu de la source de souffle (remorqueur ou planeur bas), z : rayon (m), w : force (m).
    #[uniform(100)]
    pub wash: Vec4,
}

impl MaterialExtension for GrassWind {
    fn vertex_shader() -> ShaderRef {
        "embedded://fg_rendu/herbe_vent.wesl".into()
    }

    /// La passe préalable (TAA) dessinerait les brins sans le vent : la profondeur ne correspondrait plus et le ciel
    /// percerait à travers l'herbe. Les brins restent donc hors de cette passe.
    fn enable_prepass() -> bool {
        false
    }
}

pub type GrassMaterial = ExtendedMaterial<StandardMaterial, GrassWind>;

/// Amplitude du vent par défaut à la pointe d'un brin (m). NON VÉRIFIÉ : valeur d'essai, lisible sans caricature.
pub const DEFAULT_WIND: f32 = 0.05;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "herbe_vent.wesl");
    app.add_plugins(MaterialPlugin::<GrassMaterial>::default());
}

/// Force de couchement de l'herbe sous le souffle d'hélice / effet de sol (m).
pub fn wash_strength(agl_m: f64, speed_ms: f64, towing: bool) -> f32 {
    if agl_m > 16.0 {
        return 0.0;
    }
    let prox = (1.0 - agl_m / 16.0).clamp(0.0, 1.0) as f32;
    let dyn_k = ((speed_ms / 28.0).clamp(0.25, 1.4) as f32) + if towing { 0.45 } else { 0.0 };
    (prox * prox * 0.22 * dyn_k).min(0.38)
}

/// Souffle qui couche l'herbe : remorqueur au sol ou appareil du pilote en passage rasant. xy position (x, z) de rendu,
/// z rayon (m), w force (m).
pub fn souffle(clock: &crate::Clock, origine: DVec3) -> Vec4 {
    let cur = &clock.cur;
    let ground_z = cur.pos.z - cur.agl;
    let src = cur
        .tow
        .as_ref()
        .filter(|t| {
            !t.tug_failed
                && (t.tug_on_runway || (t.tug_pos.z - ground_z) < 16.0)
                && matches!(t.status, fg_sim::tow::TowStatus::Attached)
        })
        .map(|t| (t.tug_pos, (t.tug_pos.z - ground_z).max(0.0), true))
        .unwrap_or((cur.pos, cur.agl, false));
    let p = to_render(src.0, origine);
    let w = wash_strength(src.1, cur.airspeed, src.2);
    Vec4::new(p.x, p.z, 15.0, w)
}

/// Avance le temps du vent et le souffle d'hélice/passage bas (un seul matériau, mis à jour à chaque image).
pub fn wind_tick(
    time: Res<Time>,
    clock: Res<crate::Clock>,
    brise: Res<crate::brise::Brise>,
    origin: Res<RenderOrigin>,
    view: Res<GrassView>,
    mut materials: ResMut<Assets<GrassMaterial>>,
) {
    if let Some(mut m) = materials.get_mut(&view.material) {
        m.extension.tune.x = time.elapsed_secs_wrapped();
        m.extension.brise = brise.uniforme();
        m.extension.wash = souffle(&clock, origin.0);
    }
}

#[derive(Resource)]
pub struct GrassData {
    /// Rayon (m) autour de la caméra ; 0 coupe l'herbe.
    pub radius: f64,
    pub density: f64,
    /// Multiplicateur de la portée des anneaux de la carte graphique.
    pub portee: f32,
    /// Amplitude du vent à la pointe (m) ; 0 = herbe immobile.
    pub wind: f32,
}

/// État d'une cellule : en fabrication (tâche de fond) ou prête (entité).
enum Cell {
    Building(Task<GrassMesh>),
    Ready(Entity),
}

#[derive(Resource, Default)]
pub struct GrassView {
    material: Handle<GrassMaterial>,
    /// Bandes des pistes de l'aérodrome : l'herbe y est rase, ainsi qu'autour.
    pistes: Arc<Vec<Emprise>>,
    /// Pistes revêtues : aucun brin dessus.
    revetues: Arc<Vec<Emprise>>,
    live: HashMap<(i64, i64), Cell>,
}

#[derive(Component)]
pub struct GrassCell(pub (i64, i64));

pub fn setup(
    mut commands: Commands,
    mut materials: ResMut<Assets<GrassMaterial>>,
    data: Res<GrassData>,
    args: Res<crate::Args>,
) {
    let (ident, lat, lon) = args
        .lancement
        .stream_site
        .as_ref()
        .map_or(("LFHJ", 45.654, 4.909), |(id, la, lo)| {
            (id.as_str(), *la, *lo)
        });
    let material = materials.add(GrassMaterial {
        base: StandardMaterial {
            // Les touffes prennent la teinte du mois, comme les brins du sol.
            base_color: {
                let t = crate::saison::Saison::du_mois(args.lancement.month.unwrap_or(7)).teinte;
                Color::linear_rgb(t.x, t.y, t.z)
            },
            perceptual_roughness: 1.0,
            reflectance: 0.05,
            // Comme le sol, qui est cuit : la couleur de la photo sans éclairage par pixel, sinon les brins pâlissent.
            unlit: true,
            // Les deux faces du brin sont tracées avec la même normale (vers le haut) : `double_sided` retournerait la
            // normale de la face arrière et la rendrait noire.
            double_sided: false,
            cull_mode: None,
            ..default()
        },
        extension: GrassWind {
            tune: Vec4::new(0.0, data.wind, 0.0, 0.0),
            brise: Vec4::X,
            wash: Vec4::ZERO,
        },
    });
    commands.insert_resource(GrassView {
        material,
        pistes: Arc::new(emprises(ident, (lat, lon))),
        revetues: Arc::new(emprises_revetues(ident, (lat, lon))),
        live: HashMap::new(),
    });
}

fn cell_center(c: (i64, i64), cote: f64) -> [f64; 2] {
    [(c.0 as f64 + 0.5) * cote, (c.1 as f64 + 0.5) * cote]
}

fn to_bevy(m: GrassMesh) -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, m.positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, m.normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, m.colors)
    .with_inserted_indices(Indices::U32(m.indices))
}

/// Cellules à tenir autour de `(cx, cy)` dans `radius`, les plus proches d'abord (distance au centre de la cellule).
fn wanted_cells(cx: f64, cy: f64, radius: f64, cote: f64) -> Vec<((i64, i64), f64)> {
    let reach = (radius / cote).ceil() as i64 + 1;
    let (c0x, c0y) = ((cx / cote).floor() as i64, (cy / cote).floor() as i64);
    let mut out = Vec::new();
    for j in c0y - reach..=c0y + reach {
        for i in c0x - reach..=c0x + reach {
            let [mx, my] = cell_center((i, j), cote);
            let d = ((mx - cx).powi(2) + (my - cy).powi(2)).sqrt();
            // Une cellule est utile si une partie est dans le rayon : son centre à rayon + demi-diagonale.
            if d < radius + cote * 0.71 {
                out.push(((i, j), d));
            }
        }
    }
    out.sort_by(|a, b| a.1.total_cmp(&b.1));
    out
}

pub fn update(
    mut commands: Commands,
    data: Res<GrassData>,
    mut view: ResMut<GrassView>,
    mut meshes: ResMut<Assets<Mesh>>,
    sols: Option<Res<crate::ground_detail::SolsRevetus>>,
    proche: Res<crate::herbe_gpu::HerbeProche>,
    champs: Option<Res<crate::ground_detail::Champs>>,
    ts: Res<TerrainSeed>,
    cam: Res<CameraSim>,
    origin: Res<RenderOrigin>,
    mut q: Query<(&GrassCell, &mut Transform)>,
) {
    let _prof = crate::prof::scope("herbe_view::update");
    let (cx, cy) = (cam.pos.x, cam.pos.y);
    let agl = cam.pos.z - ts.ground.height(cx, cy);
    // Autour du terrain, l'herbe de la carte graphique s'en charge. Ailleurs : pas de photo, rayon nul ou trop haut,
    // plus d'herbe du tout.
    let mut wanted: Vec<((i64, i64), f64)> = Vec::new();
    if data.radius > 0.0
        && data.density > 0.0
        && ts.ortho.is_some()
        && agl < MAX_AGL
        && !proche.couvre(cx, cy)
    {
        wanted = wanted_cells(cx, cy, data.radius, CELL);
    }
    let wanted_set: HashSet<(i64, i64)> = wanted.iter().map(|w| w.0).collect();
    let far: Vec<(i64, i64)> = view
        .live
        .keys()
        .filter(|k| !wanted_set.contains(k))
        .copied()
        .collect();
    for k in far {
        if let Some(Cell::Ready(e)) = view.live.remove(&k) {
            commands.entity(e).despawn();
        }
    }
    let Some(ortho) = ts.ortho.as_ref() else {
        return;
    };
    // Intégrer les cellules terminées.
    let material = view.material.clone();
    let keys: Vec<(i64, i64)> = view.live.keys().copied().collect();
    for key in keys {
        if let Some(Cell::Building(task)) = view.live.get_mut(&key)
            && let Some(m) = check_ready(task)
        {
            let center = cell_center(key, CELL);
            // Cellule sans herbe : une entité cachée, pour ne pas la recalculer à chaque image.
            let e = if m.blade_count() == 0 {
                commands
                    .spawn((Transform::default(), Visibility::Hidden, GrassCell(key)))
                    .id()
            } else {
                commands
                    .spawn((
                        Mesh3d(meshes.add(to_bevy(m))),
                        MeshMaterial3d(material.clone()),
                        Transform::from_translation(to_render(
                            DVec3::new(center[0], center[1], 0.0),
                            origin.0,
                        )),
                        GrassCell(key),
                        // Le sol est cuit sans ombres en direct : des brins ombrés s'en détachent en grain bleuté. Les
                        // exclure évite aussi de les redessiner dans chaque cascade.
                        NotShadowCaster,
                        NotShadowReceiver,
                    ))
                    .id()
            };
            view.live.insert(key, Cell::Ready(e));
        }
    }
    // Lancer les nouvelles, les plus proches d'abord, en tâche de fond.
    let mut building = view
        .live
        .values()
        .filter(|c| matches!(c, Cell::Building(_)))
        .count();
    let pool = AsyncComputeTaskPool::get();
    for (c, _) in &wanted {
        if building >= MAX_BUILDING {
            break;
        }
        if view.live.contains_key(c) {
            continue;
        }
        building += 1;
        let (cell, density) = (*c, data.density);
        let (ground, ortho) = (ts.ground.clone(), ortho.clone());
        let (pistes, revetues) = (view.pistes.clone(), view.revetues.clone());
        let sols = sols.as_ref().map(|s| s.carte.clone());
        let champs = champs.as_ref().map(|c| c.carte.clone());
        let task = pool.spawn(async move {
            let mut herbe = grass_cell(
                cell,
                CELL,
                density,
                cell_center(cell, CELL),
                &|x, y| {
                    if revetues.iter().any(|e| e.contient(x, y))
                        || sols.as_ref().is_some_and(|s| s.nu(x, y))
                        // Pas d'herbe verte au milieu d'un champ cultivé.
                        || champs.as_ref().is_some_and(|c| {
                            use fg_sim::fg_zone::parcelles::Culture;
                            !matches!(
                                c.culture_en(x, y),
                                Culture::Aucune | Culture::Prairie | Culture::Jachere
                            )
                        })
                    {
                        None
                    } else {
                        ortho.sample(x, y)
                    }
                },
                &|x, y| crate::terrain::hauteur_maillage(&*ground, x, y),
            );
            let [mx, my] = cell_center(cell, CELL);
            if pistes
                .iter()
                .any(|e| e.proche(mx, my, TONDU_M.max(e.demi_largeur())))
            {
                tondre(&mut herbe.positions, TONTE);
            }
            herbe
        });
        view.live.insert(*c, Cell::Building(task));
    }
    for (tag, mut t) in &mut q {
        let [mx, my] = cell_center(tag.0, CELL);
        t.translation = to_render(DVec3::new(mx, my, 0.0), origin.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_tonte_abaisse_la_pointe_et_garde_le_pied() {
        let mut p = [[0.0, 0.0, 0.0], [0.04, 0.0, 0.0], [0.12, 0.30, 0.0]];
        tondre(&mut p, 0.5);
        assert_eq!(p[0], [0.0, 0.0, 0.0]);
        assert!((p[2][1] - 0.15).abs() < 1e-6 && (p[2][0] - 0.07).abs() < 1e-6);
    }

    #[test]
    fn les_cellules_voulues_couvrent_le_rayon_les_plus_proches_d_abord() {
        let w = wanted_cells(10.0, 10.0, 45.0, CELL);
        assert!(w.len() > 10);
        // Triées par distance.
        assert!(w.windows(2).all(|p| p[0].1 <= p[1].1));
        // La cellule du point est la première et toute cellule retenue est assez proche.
        assert_eq!(w[0].0, (0, 0));
        assert!(w.iter().all(|(_, d)| *d < 45.0 + CELL * 0.71));
        // Rayon nul : au plus les cellules voisines immédiates, jamais de cellule lointaine.
        assert!(wanted_cells(0.0, 0.0, 0.0, CELL).len() <= 9);
    }

    #[test]
    fn la_zone_de_cellules_suit_la_position_negative() {
        let w = wanted_cells(-100.0, -250.0, 30.0, CELL);
        assert_eq!(
            w[0].0,
            (
                (-100.0f64 / CELL).floor() as i64,
                (-250.0f64 / CELL).floor() as i64
            )
        );
    }

    #[test]
    fn ng31_souffle_herbe_actif_pres_sol_et_nul_en_altitude() {
        assert!(wash_strength(1.5, 22.0, true) > wash_strength(1.5, 22.0, false));
        assert!(wash_strength(2.0, 25.0, false) > 0.08);
        assert_eq!(wash_strength(30.0, 35.0, true), 0.0);
    }
}
