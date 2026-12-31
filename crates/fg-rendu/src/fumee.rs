//! La fumée des cheminées autour de l'œil, pendant la saison de chauffe. Elle sort des souches des maisons détaillées et
//! prend le vent de la météo : c'est l'un des indices qu'un pilote lit avant de se poser dans un champ.

use std::sync::Arc;

use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    camera::visibility::NoFrustumCulling,
    light::NotShadowCaster,
    mesh::{Indices, MeshVertexBufferLayoutRef},
    pbr::{Material, MaterialPipeline, MaterialPipelineKey, MaterialPlugin},
    prelude::*,
    reflect::TypePath,
    render::render_resource::{
        AsBindGroup, PrimitiveTopology, RenderPipelineDescriptor, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use fg_sim::fg_base::{DVec3, Ground};
use fg_sim::fg_zone::bati::{Building, centroid, cheminees, house_hash};

use crate::{CameraSim, RenderOrigin, TerrainSeed, bati_view::BatiData, brise::Brise, to_render};

/// Rayon (m) autour de l'œil où les foyers fument ; au-delà, un panache ne fait plus un pixel.
const RAYON_M: f64 = 2_200.0;
/// Déplacement (m) de l'œil au-delà duquel la liste des foyers est refaite.
const PAS_M: f64 = 350.0;
/// Panaches dessinés au plus, les plus proches d'abord.
const AU_PLUS: usize = 700;
/// Segments le long d'un panache.
const SEGMENTS: u32 = 12;

/// Part (%) des maisons à cheminée qui fument, selon le mois. NON VÉRIFIÉ : réglée pour se lire sans enfumer le village.
fn part_allumee(mois: u32) -> u64 {
    match mois {
        12 | 1 | 2 => 45,
        3 | 11 => 30,
        4 | 10 => 14,
        _ => 0,
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct Fumee {
    /// xy : direction du vent (rendu), z : chemin parcouru (m), w : vitesse (m/s).
    #[uniform(0)]
    vent: Vec4,
}

impl Material for Fumee {
    fn vertex_shader() -> ShaderRef {
        "embedded://fg_rendu/fumee.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://fg_rendu/fumee.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

#[derive(Resource, Default)]
pub struct Fumees {
    matiere: Handle<Fumee>,
    /// Le maillage affiché et le point (repère du cœur) autour duquel il est fait.
    vue: Option<(Entity, [f64; 2])>,
    /// La liste en cours de fabrication et son centre.
    tache: Option<(Task<Option<Mesh>>, [f64; 2])>,
    /// La liste de bâtiments pour laquelle la vue est faite.
    pour: usize,
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "fumee.wesl");
    app.add_plugins(MaterialPlugin::<Fumee>::default())
        .init_resource::<Fumees>()
        .add_systems(Startup, setup);
}

fn setup(mut matieres: ResMut<Assets<Fumee>>, mut fumees: ResMut<Fumees>) {
    fumees.matiere = matieres.add(Fumee {
        vent: Vec4::new(1.0, 0.0, 0.0, 0.0),
    });
}

/// Les rubans des bouches `foyers` (repère local autour de `centre`, rendu), chacun avec son tirage.
fn rubans(foyers: &[([f32; 3], f32)]) -> Option<Mesh> {
    if foyers.is_empty() {
        return None;
    }
    let (mut positions, mut ages, mut tirages, mut indices) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for &(bouche, tirage) in foyers {
        let premier = positions.len() as u32;
        for k in 0..=SEGMENTS {
            // Plus de segments près de la bouche, où le panache tourne.
            let age = (k as f32 / SEGMENTS as f32).powf(1.6);
            for cote in [-1.0f32, 1.0] {
                positions.push(bouche);
                ages.push([age, cote]);
                tirages.push([tirage, 0.0]);
            }
        }
        for k in 0..SEGMENTS {
            let a = premier + 2 * k;
            indices.extend([a, a + 1, a + 3, a, a + 3, a + 2]);
        }
    }
    Some(
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, ages)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, tirages)
        .with_inserted_indices(Indices::U32(indices)),
    )
}

/// Les bouches qui fument parmi `maisons`, les plus proches de `centre` d'abord.
fn foyers(
    buildings: &[Building],
    maisons: Vec<usize>,
    ground: &dyn Ground,
    centre: [f64; 2],
    part: u64,
) -> Vec<([f32; 3], f32)> {
    let mut out = Vec::new();
    for i in maisons {
        let b = &buildings[i];
        // Un autre tirage que celui de la présence de la souche : les deux ne sont pas liés.
        let h = house_hash(b).rotate_left(23);
        if h % 100 >= part {
            continue;
        }
        let [cx, cy] = centroid(&b.footprint);
        let bouches = cheminees(b, ground.height(cx, cy), centre);
        if let Some(&bouche) = bouches.get((h >> 32) as usize % bouches.len().max(1)) {
            out.push((bouche, ((h >> 8) & 0xffff) as f32 / 65_535.0));
            if out.len() == AU_PLUS {
                break;
            }
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
pub fn update(
    mut commands: Commands,
    mut fumees: ResMut<Fumees>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut matieres: ResMut<Assets<Fumee>>,
    args: Res<crate::Args>,
    brise: Res<Brise>,
    data: Res<BatiData>,
    ts: Res<TerrainSeed>,
    cam: Res<CameraSim>,
    origin: Res<RenderOrigin>,
    mut q: Query<&mut Transform>,
) {
    let part = part_allumee(args.lancement.month.unwrap_or(7));
    if part == 0 || data.cells.is_empty() {
        return;
    }
    if let Some(mut m) = matieres.get_mut(&fumees.matiere) {
        m.vent = Vec4::new(brise.dir.x, brise.dir.y, brise.avance, brise.ms);
    }
    let ici = [cam.pos.x, cam.pos.y];
    let liste = Arc::as_ptr(&data.buildings) as usize;
    let perime = fumees.pour != liste
        || fumees
            .vue
            .is_none_or(|(_, c)| (c[0] - ici[0]).hypot(c[1] - ici[1]) > PAS_M);
    if fumees.tache.is_none() && perime {
        let cote = crate::bati_view::CELL;
        let portee = (RAYON_M / cote).ceil() as i64;
        let (i0, j0) = (
            (ici[0] / cote).floor() as i64,
            (ici[1] / cote).floor() as i64,
        );
        let mut proches: Vec<(f64, usize)> = (j0 - portee..=j0 + portee)
            .flat_map(|j| (i0 - portee..=i0 + portee).map(move |i| (i, j)))
            .filter_map(|c| data.cells.get(&c))
            .flatten()
            .map(|&i| {
                let [x, y] = centroid(&data.buildings[i].footprint);
                ((x - ici[0]).hypot(y - ici[1]), i)
            })
            .filter(|&(d, _)| d < RAYON_M)
            .collect();
        proches.sort_by(|a, b| a.0.total_cmp(&b.0));
        let maisons: Vec<usize> = proches.into_iter().map(|p| p.1).collect();
        let (buildings, ground) = (data.buildings.clone(), ts.ground.clone());
        let tache = AsyncComputeTaskPool::get()
            .spawn(async move { rubans(&foyers(&buildings, maisons, ground.as_ref(), ici, part)) });
        fumees.tache = Some((tache, ici));
        fumees.pour = liste;
    }
    if let Some((tache, centre)) = fumees.tache.as_mut()
        && let Some(mesh) = block_on(poll_once(tache))
    {
        let centre = *centre;
        fumees.tache = None;
        if let Some((e, _)) = fumees.vue.take()
            && let Ok(mut c) = commands.get_entity(e)
        {
            c.despawn();
        }
        let mut entite = commands.spawn((
            Transform::from_translation(to_render(DVec3::new(centre[0], centre[1], 0.0), origin.0)),
            NotShadowCaster,
            // Les sommets sont posés à la bouche : la boîte du maillage ne couvre pas le panache.
            NoFrustumCulling,
        ));
        if let Some(mesh) = mesh {
            entite.insert((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(fumees.matiere.clone()),
            ));
        }
        fumees.vue = Some((entite.id(), centre));
    }
    if let Some((e, centre)) = fumees.vue
        && let Ok(mut t) = q.get_mut(e)
    {
        t.translation = to_render(DVec3::new(centre[0], centre[1], 0.0), origin.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn on_chauffe_l_hiver_et_pas_en_ete() {
        assert_eq!((part_allumee(7), part_allumee(9)), (0, 0));
        assert!(part_allumee(1) > part_allumee(3) && part_allumee(3) > part_allumee(4));
    }

    #[test]
    fn un_ruban_par_foyer_de_la_bouche_au_bout() {
        assert!(rubans(&[]).is_none());
        let m = rubans(&[([1.0, 2.0, 3.0], 0.5), ([4.0, 5.0, 6.0], 0.25)]).unwrap();
        let sommets = 2 * (SEGMENTS as usize + 1) * 2;
        assert_eq!(m.count_vertices(), sommets);
        let Some(Indices::U32(i)) = m.indices() else {
            panic!("indices attendus");
        };
        assert_eq!(i.len(), 2 * SEGMENTS as usize * 6);
        assert_eq!(i.iter().max(), Some(&(sommets as u32 - 1)));
    }
}
