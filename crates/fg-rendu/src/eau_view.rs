//! Eau en surface (BD TOPO de l'IGN) : plans d'eau et cours d'eau tracés comme des surfaces brillantes et légèrement
//! transparentes posées sur le relief (+ 0,4 m), par cellules de 800 m créées à la volée dans un rayon de 8 km. La photo
//! aérienne montre déjà l'eau ; la surface y ajoute le **reflet du soleil** (très brillante, peu opaque). Un objet est tracé
//! dans la cellule de son coin sud-ouest, tout entier, quelle que soit la cellule que voit la caméra.
//!
//! La surface a des **vagues** et réfléchit le **ciel** et le soleil (`eau_surface.rs`, `--eau-simple` pour l'ancien aspect).
//!
//! Limites : rubans de rivière sans berges, largeurs de la BD TOPO ou valeurs de repli **NON VÉRIFIÉES**. `--sans-eau` coupe tout.
//! Les données viennent de `tools/telecharger-sols.ps1` (dossiers `data/eau` et `data/cours_eau`) ; absentes : rien.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use bevy::{
    asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology,
};
use fg_sim::fg_base::{DVec3, Ground};
use fg_sim::fg_zone::bati::cell_of;
use fg_sim::fg_zone::eau::{
    BANK_WIDTH, WaterMesh, pond_bank_mesh, pond_mesh, river_bank_mesh, river_mesh,
};
use fg_sim::fg_zone::vegetation::{River, WaterBody};

use crate::eau_surface::{DEFAULT_REFLECTION, DEFAULT_WAVES, WaterMaterial, WaterSurface};
use crate::{Args, CameraSim, RenderOrigin, TerrainSeed, to_render};

/// Côté d'une cellule (m) et rayon d'affichage par défaut (m).
const CELL: f64 = 800.0;
pub const DEFAULT_RADIUS: f64 = 8_000.0;
/// Cellules fabriquées par image.
const BUILD_PER_FRAME: usize = 1;
/// Hauteur de la surface au-dessus du relief (m) : le maillage du terrain (25 m) ne suit pas exactement le relief.
const LIFT: f64 = 0.4;

/// Eau chargée : objets et cellule d'origine de chacun (indices des plans d'eau, indices des rivières).
#[derive(Resource)]
pub struct WaterData {
    pub ponds: Arc<Vec<WaterBody>>,
    pub rivers: Arc<Vec<River>>,
    pub cells: HashMap<(i64, i64), (Vec<usize>, Vec<usize>)>,
    pub radius: f64,
}

impl WaterData {
    pub fn new(ponds: Vec<WaterBody>, rivers: Vec<River>, radius: f64) -> Self {
        let mut cells: HashMap<(i64, i64), (Vec<usize>, Vec<usize>)> = HashMap::new();
        for (i, p) in ponds.iter().enumerate() {
            if let Some((x0, y0, _, _)) = p.bounds() {
                cells.entry(cell_of(x0, y0, CELL)).or_default().0.push(i);
            }
        }
        for (i, r) in rivers.iter().enumerate() {
            if let Some((x0, y0, _, _)) = r.bounds() {
                cells.entry(cell_of(x0, y0, CELL)).or_default().1.push(i);
            }
        }
        Self {
            ponds: Arc::new(ponds),
            rivers: Arc::new(rivers),
            cells,
            radius,
        }
    }
}

#[derive(Resource, Default)]
pub struct WaterView {
    material: Handle<WaterMaterial>,
    /// Berges des rivières (sol humide) ; `None` avec `--sans-berges`.
    bank_material: Option<Handle<StandardMaterial>>,
    /// Berges des plans d'eau (`--berges-etangs`) : désactivées par défaut, la photo montre déjà leur rive.
    pond_banks: bool,
    live: HashMap<(i64, i64), Entity>,
}

#[derive(Component)]
pub struct WaterCell(pub (i64, i64));

pub fn setup(
    mut commands: Commands,
    mut materials: ResMut<Assets<WaterMaterial>>,
    mut standard: ResMut<Assets<StandardMaterial>>,
    args: Res<Args>,
) {
    let (waves, reflection) = if args.water_simple {
        (0.0, 0.0)
    } else {
        (
            args.water_waves.unwrap_or(DEFAULT_WAVES),
            args.water_reflection.unwrap_or(DEFAULT_REFLECTION),
        )
    };
    let base = StandardMaterial {
        // Bleu-vert sombre à 45 % : la photo reste visible dessous ; très lisse pour que le soleil y brille.
        base_color: Color::srgba(0.07, 0.20, 0.27, 0.45),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.05,
        reflectance: 0.9,
        metallic: 0.0,
        double_sided: true,
        cull_mode: None,
        // Tirée un peu vers la caméra contre le scintillement avec le relief.
        depth_bias: 1.0,
        ..default()
    };
    let material = materials.add(WaterMaterial {
        base,
        extension: WaterSurface::new(waves, reflection),
    });
    // Berge : sol humide brun sombre, translucide pour laisser voir la photo, posé à la hauteur du ruban.
    let bank_material = (!args.no_banks).then(|| {
        standard.add(StandardMaterial {
            base_color: Color::srgba(0.17, 0.13, 0.08, 0.55),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.9,
            double_sided: true,
            cull_mode: None,
            depth_bias: 0.5,
            ..default()
        })
    });
    commands.insert_resource(WaterView {
        material,
        bank_material,
        pond_banks: args.pond_banks,
        live: HashMap::new(),
    });
}

fn cell_center(c: (i64, i64)) -> [f64; 2] {
    [(c.0 as f64 + 0.5) * CELL, (c.1 as f64 + 0.5) * CELL]
}

/// Maillage de toute l'eau d'origine dans la cellule `c`, centré sur le centre de la cellule.
/// Maillages d'une cellule : l'eau et ses berges.
struct CellMeshes {
    water: WaterMesh,
    banks: WaterMesh,
}

fn build_cell(
    data: &WaterData,
    ground: &dyn Ground,
    c: (i64, i64),
    with_banks: bool,
    pond_banks: bool,
) -> Option<CellMeshes> {
    let (ponds, rivers) = data.cells.get(&c)?;
    let center = cell_center(c);
    let mut out = WaterMesh::default();
    let mut banks = WaterMesh::default();
    for &i in ponds {
        let p = &data.ponds[i];
        let Some((x0, y0, x1, y1)) = p.bounds() else {
            continue;
        };
        // Le relief sous un plan d'eau est sa surface : on lit l'altitude au centre de la boîte englobante.
        let level = ground.height((x0 + x1) * 0.5, (y0 + y1) * 0.5) + LIFT;
        if let Some(m) = pond_mesh(p, level, center) {
            out.append(&m);
        }
        if with_banks
            && pond_banks
            && let Some(m) = pond_bank_mesh(p, level, center, BANK_WIDTH)
        {
            banks.append(&m);
        }
    }
    for &i in rivers {
        let r = &data.rivers[i];
        let levels: Vec<f64> = r
            .line
            .iter()
            .map(|p| ground.height(p[0], p[1]) + LIFT)
            .collect();
        if let Some(m) = river_mesh(r, &levels, center) {
            out.append(&m);
        }
        if with_banks && let Some(m) = river_bank_mesh(r, &levels, center, BANK_WIDTH) {
            banks.append(&m);
        }
    }
    (!out.is_empty()).then_some(CellMeshes { water: out, banks })
}

fn to_bevy(m: WaterMesh) -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, m.positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, m.normals)
    .with_inserted_indices(Indices::U32(m.indices))
}

/// Crée les cellules proches, retire les lointaines, place chacune par rapport à l'origine de rendu.
pub fn update(
    mut commands: Commands,
    data: Res<WaterData>,
    mut view: ResMut<WaterView>,
    mut meshes: ResMut<Assets<Mesh>>,
    ts: Res<TerrainSeed>,
    cam: Res<CameraSim>,
    origin: Res<RenderOrigin>,
    mut q: Query<(&WaterCell, &mut Transform)>,
) {
    let _prof = crate::prof::scope("eau_view::update");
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
        let Some(cell) = build_cell(
            &data,
            ts.ground.as_ref(),
            *c,
            view.bank_material.is_some(),
            view.pond_banks,
        ) else {
            continue;
        };
        let [mx, my] = cell_center(*c);
        let e = commands
            .spawn((
                Mesh3d(meshes.add(to_bevy(cell.water))),
                MeshMaterial3d(view.material.clone()),
                Transform::from_translation(to_render(DVec3::new(mx, my, 0.0), origin.0)),
                WaterCell(*c),
            ))
            .id();
        if let (false, Some(bank_mat)) = (cell.banks.is_empty(), view.bank_material.clone()) {
            // Les berges sont un enfant de la cellule : elles la suivent et disparaissent avec elle.
            let child = commands
                .spawn((
                    Mesh3d(meshes.add(to_bevy(cell.banks))),
                    MeshMaterial3d(bank_mat),
                    Transform::IDENTITY,
                ))
                .id();
            commands.entity(e).add_child(child);
        }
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

    struct Flat(f64);
    impl Ground for Flat {
        fn height(&self, _x: f64, _y: f64) -> f64 {
            self.0
        }
    }

    fn pond(x: f64, y: f64) -> WaterBody {
        WaterBody {
            id: "p".into(),
            nature: String::new(),
            rings: vec![vec![
                [x, y],
                [x + 50.0, y],
                [x + 50.0, y + 50.0],
                [x, y + 50.0],
            ]],
        }
    }

    #[test]
    fn chaque_objet_est_dans_la_cellule_de_son_coin_sud_ouest_une_seule_fois() {
        // Un plan d'eau à cheval sur deux cellules (x = 790 → 840) n'est rangé que dans la première.
        let d = WaterData::new(
            vec![pond(790.0, 10.0), pond(1_000.0, 10.0)],
            vec![River {
                id: "r".into(),
                width_m: 5.0,
                line: vec![[10.0, 1_700.0], [900.0, 1_700.0]],
            }],
            DEFAULT_RADIUS,
        );
        assert_eq!(d.cells[&(0, 0)].0, vec![0]);
        assert_eq!(d.cells[&(1, 0)].0, vec![1]);
        assert_eq!(d.cells[&(0, 2)].1, vec![0]);
        let total: usize = d.cells.values().map(|(p, r)| p.len() + r.len()).sum();
        assert_eq!(total, 3);
    }

    #[test]
    fn la_surface_est_posee_sur_le_relief_avec_le_decalage() {
        let d = WaterData::new(
            vec![pond(100.0, 100.0)],
            vec![River {
                id: "r".into(),
                width_m: 6.0,
                line: vec![[10.0, 300.0], [300.0, 300.0]],
            }],
            DEFAULT_RADIUS,
        );
        let m = build_cell(&d, &Flat(200.0), (0, 0), true, true)
            .unwrap()
            .water;
        // Plan d'eau (4 sommets) et ruban (4 sommets) ; tout à 200 + LIFT.
        assert_eq!(m.positions.len(), 8);
        assert!(
            m.positions
                .iter()
                .all(|p| (f64::from(p[1]) - (200.0 + LIFT)).abs() < 1e-4)
        );
        // Cellule sans eau : rien.
        assert!(build_cell(&d, &Flat(0.0), (5, 5), true, true).is_none());
    }
}
