//! Dessin instancié des arbres lointains, ajouté à la passe opaque de Bevy.
//!
//! Le système de matières de Bevy dessine un maillage tel quel : quatre sommets par arbre, chacun répétant la place, la
//! forme et la teinte (152 octets par arbre). Ici chaque cellule de forêt n'envoie qu'**une entrée de 24 octets par
//! arbre**, et la carte graphique dessine le même carré autant de fois qu'il y a d'arbres. L'éclairage, le brouillard et
//! la perspective aérienne restent ceux du moteur : le programme est bâti sur son `MeshPipeline`.
//!
//! Repère des instances : celui du rendu avant recentrage (x est, y altitude, z = −nord), recentré par un uniforme.

use std::sync::Arc;

use bevy::{
    asset::AssetServer,
    camera::visibility::{self, VisibilityClass},
    core_pipeline::core_3d::{Opaque3d, Opaque3dBatchSetKey, Opaque3dBinKey},
    ecs::{
        query::ROQueryItem,
        system::{SystemParamItem, lifetimeless::SRes},
    },
    mesh::{MeshVertexBufferLayoutRef, MeshVertexBufferLayouts, VertexBufferLayout},
    pbr::{
        MeshPipeline, MeshPipelineKey, MeshPipelineSystems, SetMeshViewBindGroup,
        SetMeshViewBindingArrayBindGroup, SetMeshViewEmptyBindGroup, ViewKeyCache,
    },
    prelude::*,
    render::{
        Render, RenderApp, RenderStartup, RenderSystems,
        camera::{DirtySpecializations, PendingQueues},
        extract_component::{ExtractComponent, ExtractComponentPlugin},
        extract_resource::{ExtractResource, ExtractResourcePlugin},
        mesh::allocator::MeshSlabs,
        render_asset::RenderAssets,
        render_phase::{
            AddRenderCommand, BinnedRenderPhaseType, DrawFunctions, InputUniformIndex, PhaseItem,
            RenderCommand, RenderCommandResult, SetItemPipeline, TrackedRenderPass,
            ViewBinnedRenderPhases,
        },
        render_resource::{
            binding_types::{sampler, texture_2d, uniform_buffer, uniform_buffer_sized},
            *,
        },
        renderer::{RenderDevice, RenderQueue},
        sync_world::{MainEntity, MainEntityHashMap, MainEntityHashSet},
        texture::GpuImage,
        view::{ExtractedView, RenderVisibleEntities},
    },
};

use crate::foret_preuve::{CompterTentative, Compteurs, Preuve};

/// Octets d'une instance : place (3 × f32), forme (4 × u16 normalisés), teinte (4 × u8).
pub const OCTETS_PAR_ARBRE: usize = 24;
/// Bornes des valeurs de forme, décodées par `foret_imposteur.wesl`.
const HAUTEUR_MAX: f32 = 100.0;
const LARGEUR_MAX: f32 = 8.0;

/// Cases de l'atlas (essences et variantes) et vues par case : voir `foret_imposteur.wesl`.
const CASES_ATLAS: (usize, usize) = (4, 6);
const VUES: usize = 8;
/// Rectangles de silhouette envoyés au programme : un par vue de chaque case.
const CADRES: usize = CASES_ATLAS.0 * CASES_ATLAS.1 * VUES * VUES;

/// Rectangle occupé dans chaque vue de l'atlas (u0, v0, u1, v1, de 0 à 1) : les texels dont l'alpha atteint le seuil du
/// programme. Le carré de chaque arbre est rogné à ces rectangles, la carte n'a plus à calculer le vide autour. Une vue
/// vide a u0 > u1. Rendu en `f32` petit-boutiste, prêt pour le tampon.
pub fn cadres(atlas: &[u8], largeur: usize) -> Arc<[u8]> {
    let vue = largeur / (CASES_ATLAS.0 * VUES);
    let mut octets = Vec::with_capacity(CADRES * 16);
    for k in 0..CADRES {
        let (cas, v) = (k / (VUES * VUES), k % (VUES * VUES));
        let x0 = ((cas % CASES_ATLAS.0) * VUES + v % VUES) * vue;
        let y0 = ((cas / CASES_ATLAS.0) * VUES + v / VUES) * vue;
        let (mut u0, mut v0, mut u1, mut v1) = (vue, vue, 0, 0);
        for y in 0..vue {
            let ligne = ((y0 + y) * largeur + x0) * 4;
            for x in 0..vue {
                if atlas
                    .get(ligne + x * 4 + 3)
                    .is_some_and(|&a| a >= SEUIL_ALPHA)
                {
                    (u0, v0) = (u0.min(x), v0.min(y));
                    (u1, v1) = (u1.max(x + 1), v1.max(y + 1));
                }
            }
        }
        let d = vue.max(1) as f32;
        for c in [u0, v0, u1, v1] {
            octets.extend_from_slice(&(c as f32 / d).to_le_bytes());
        }
    }
    octets.into()
}

/// Alpha (sur 255) à partir duquel `foret_imposteur.wesl` garde un pixel (0,42).
const SEUIL_ALPHA: u8 = 107;

/// Ajoute un arbre au tampon d'instances.
pub fn pousser(
    tampon: &mut Vec<u8>,
    pied: Vec3,
    hauteur: f32,
    largeur: f32,
    cap: f32,
    cas: u8,
    teinte: [u8; 4],
) {
    let unorm = |v: f32| (v.clamp(0.0, 1.0) * 65_535.0).round() as u16;
    for v in pied.to_array() {
        tampon.extend_from_slice(&v.to_le_bytes());
    }
    for v in [
        unorm(hauteur / HAUTEUR_MAX),
        unorm(largeur / LARGEUR_MAX),
        unorm(cap.rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU),
        u16::from(cas),
    ] {
        tampon.extend_from_slice(&v.to_le_bytes());
    }
    tampon.extend_from_slice(&teinte);
}

/// Les arbres lointains d'une cellule. La boîte englobante (`Aabb`) sert à ne pas dessiner les cellules hors champ.
#[derive(Clone, Component, ExtractComponent)]
#[require(VisibilityClass, Visibility)]
#[component(on_add = visibility::add_visibility_class::<Imposteurs>)]
#[extract_app(RenderApp)]
pub struct Imposteurs(pub Arc<[u8]>);

#[derive(Clone, Copy, Default, ShaderType)]
pub struct Uniformes {
    /// xy : vent en XZ de rendu (m/s), z : temps (s), w : vues mélangées (1 ou 3).
    pub vent: Vec4,
    /// x : rayon des maillages proches, y : largeur de leur fondu, z : portée, w : largeur du fondu lointain (m).
    pub portee: Vec4,
    /// Carte des ombres de nuages, voir `ombres.rs`.
    pub ombre: Vec4,
    /// xyz : origine du rendu, à retrancher de la place des instances.
    pub origine: Vec4,
    /// x : les essences sans feuilles ce mois-ci, un bit chacune.
    pub nues: Vec4,
}

/// Réglages de l'image en cours et images communes à toutes les cellules.
#[derive(Resource, Clone, Default, ExtractResource)]
#[extract_app(RenderApp)]
pub struct ReglagesForet {
    pub uniformes: Uniformes,
    pub couleur: Handle<Image>,
    pub normales: Handle<Image>,
    /// Silhouettes des vues (voir [`cadres`]), vide tant que la forêt n'est pas fabriquée.
    pub cadres: Arc<[u8]>,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<ReglagesForet>().add_plugins((
        crate::foret_preuve::plugin,
        ExtractComponentPlugin::<Imposteurs>::default(),
        ExtractResourcePlugin::<ReglagesForet>::default(),
    ));
    let Some(rendu) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    rendu
        .init_resource::<SpecializedMeshPipelines<PipelineForet>>()
        .init_resource::<Tampons>()
        .init_resource::<EnAttente>()
        .add_render_command::<Opaque3d, DessinForet>()
        .add_systems(RenderStartup, preparer_pipeline.after(MeshPipelineSystems))
        .add_systems(
            Render,
            (
                queue.in_set(RenderSystems::QueueMeshes),
                preparer.in_set(RenderSystems::PrepareResources),
                grouper.in_set(RenderSystems::PrepareBindGroups),
            ),
        );
}

#[derive(Resource)]
struct PipelineForet {
    mesh: MeshPipeline,
    shader: Handle<Shader>,
    groupe: BindGroupLayoutDescriptor,
    /// Le `MeshPipeline` exige une description de sommets ; elle est remplacée par celle des instances.
    factice: MeshVertexBufferLayoutRef,
}

fn preparer_pipeline(
    mut commands: Commands,
    mesh: Res<MeshPipeline>,
    assets: Res<AssetServer>,
    mut layouts: ResMut<MeshVertexBufferLayouts>,
) {
    let groupe = BindGroupLayoutDescriptor::new(
        "foret_lointaine",
        &BindGroupLayoutEntries::with_indices(
            ShaderStages::VERTEX_FRAGMENT,
            (
                (100, uniform_buffer::<Uniformes>(false)),
                (
                    101,
                    texture_2d(TextureSampleType::Float { filterable: true }),
                ),
                (102, sampler(SamplerBindingType::Filtering)),
                (
                    103,
                    texture_2d(TextureSampleType::Float { filterable: true }),
                ),
                (
                    112,
                    texture_2d(TextureSampleType::Float { filterable: true }),
                ),
                (113, sampler(SamplerBindingType::Filtering)),
                (
                    104,
                    uniform_buffer_sized(false, std::num::NonZeroU64::new(CADRES as u64 * 16)),
                ),
            ),
        ),
    );
    let factice = Mesh::new(
        PrimitiveTopology::TriangleList,
        bevy::asset::RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0_f32; 3]; 3])
    .get_mesh_vertex_buffer_layout(&mut layouts);
    commands.insert_resource(PipelineForet {
        mesh: mesh.clone(),
        shader: assets.load("embedded://fg_rendu/foret_imposteur.wesl"),
        groupe,
        factice,
    });
}

impl SpecializedMeshPipeline for PipelineForet {
    type Key = MeshPipelineKey;

    fn specialize(
        &self,
        key: Self::Key,
        layout: &MeshVertexBufferLayoutRef,
    ) -> Result<RenderPipelineDescriptor, SpecializedMeshPipelineError> {
        let mut d = self.mesh.specialize(key, layout)?;
        d.label = Some("foret_lointaine".into());
        d.vertex.shader = self.shader.clone();
        d.vertex.buffers = vec![VertexBufferLayout {
            array_stride: OCTETS_PAR_ARBRE as u64,
            step_mode: VertexStepMode::Instance,
            attributes: vec![
                VertexAttribute {
                    format: VertexFormat::Float32x3,
                    offset: 0,
                    shader_location: 0,
                },
                VertexAttribute {
                    format: VertexFormat::Unorm16x4,
                    offset: 12,
                    shader_location: 1,
                },
                VertexAttribute {
                    format: VertexFormat::Unorm8x4,
                    offset: 20,
                    shader_location: 2,
                },
            ],
        }];
        if let Some(f) = d.fragment.as_mut() {
            f.shader = self.shader.clone();
        }
        // Groupe 2 (maillage) laissé vide : la place des arbres vient des instances. Le nôtre est le groupe 3, celui des
        // matières.
        d.layout.truncate(2);
        d.layout.push(BindGroupLayoutDescriptor::new("vide", &[]));
        d.layout.push(self.groupe.clone());
        d.primitive.cull_mode = None;
        Ok(d)
    }
}

/// Tampons d'instances par cellule. Le contenu d'une cellule ne change jamais : elle est détruite et recréée.
#[derive(Resource, Default)]
struct Tampons(MainEntityHashMap<Tampon>);

struct Tampon {
    sommets: Buffer,
    arbres: u32,
    /// Les octets envoyés, partagés avec la cellule : le banc en tire l'identité des arbres dessinés.
    instances: Arc<[u8]>,
}

#[derive(Resource)]
struct Commun {
    indices: Buffer,
    uniformes: UniformBuffer<Uniformes>,
    groupe: Option<BindGroup>,
    /// Silhouettes déjà envoyées, et leur tampon.
    cadres: Option<(Arc<[u8]>, Buffer)>,
}

fn preparer(
    mut commands: Commands,
    cellules: Query<(&MainEntity, &Imposteurs)>,
    mut tampons: ResMut<Tampons>,
    reglages: Res<ReglagesForet>,
    commun: Option<ResMut<Commun>>,
    device: Res<RenderDevice>,
    file: Res<RenderQueue>,
) {
    let mut presentes = MainEntityHashSet::default();
    for (entite, donnees) in &cellules {
        presentes.insert(*entite);
        tampons.0.entry(*entite).or_insert_with(|| {
            let tampon = device.create_buffer_with_data(&BufferInitDescriptor {
                label: Some("arbres_lointains"),
                contents: &donnees.0,
                usage: BufferUsages::VERTEX,
            });
            Tampon {
                sommets: tampon,
                arbres: (donnees.0.len() / OCTETS_PAR_ARBRE) as u32,
                instances: donnees.0.clone(),
            }
        });
    }
    tampons.0.retain(|k, _| presentes.contains(k));
    match commun {
        Some(mut c) => {
            c.uniformes.set(reglages.uniformes);
            c.uniformes.write_buffer(&device, &file);
        }
        None => {
            let indices: Vec<u8> = [0_u16, 1, 2, 0, 2, 3]
                .iter()
                .flat_map(|i| i.to_le_bytes())
                .collect();
            let mut uniformes = UniformBuffer::from(reglages.uniformes);
            uniformes.write_buffer(&device, &file);
            commands.insert_resource(Commun {
                indices: device.create_buffer_with_data(&BufferInitDescriptor {
                    label: Some("carre_arbre"),
                    contents: &indices,
                    usage: BufferUsages::INDEX,
                }),
                uniformes,
                groupe: None,
                cadres: None,
            });
        }
    }
}

fn grouper(
    commun: Option<ResMut<Commun>>,
    pipeline: Res<PipelineForet>,
    reglages: Res<ReglagesForet>,
    images: Res<RenderAssets<GpuImage>>,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
) {
    let Some(mut commun) = commun else { return };
    if reglages.cadres.len() == CADRES * 16
        && commun
            .cadres
            .as_ref()
            .is_none_or(|(d, _)| !Arc::ptr_eq(d, &reglages.cadres))
    {
        let tampon = device.create_buffer_with_data(&BufferInitDescriptor {
            label: Some("silhouettes_arbres"),
            contents: &reglages.cadres,
            usage: BufferUsages::UNIFORM,
        });
        commun.cadres = Some((reglages.cadres.clone(), tampon));
    }
    let Some((_, silhouettes)) = commun.cadres.clone() else {
        commun.groupe = None;
        return;
    };
    let (Some(couleur), Some(normales), Some(ombres), Some(liaison)) = (
        images.get(&reglages.couleur),
        images.get(&reglages.normales),
        images.get(&crate::ombres::CARTE),
        commun.uniformes.binding(),
    ) else {
        // Une image retirée : ne pas continuer à dessiner avec l'ancienne liaison.
        commun.groupe = None;
        return;
    };
    let groupe = device.create_bind_group(
        "foret_lointaine",
        &cache.get_bind_group_layout(&pipeline.groupe),
        &BindGroupEntries::with_indices((
            (100, liaison),
            (101, &couleur.texture_view),
            (102, &couleur.sampler),
            (103, &normales.texture_view),
            (112, &ombres.texture_view),
            (113, &ombres.sampler),
            (104, silhouettes.as_entire_binding()),
        )),
    );
    commun.groupe = Some(groupe);
}

#[derive(Default, Resource, Deref, DerefMut)]
struct EnAttente(PendingQueues);

#[allow(clippy::too_many_arguments)]
fn queue(
    cache: Res<PipelineCache>,
    pipeline: Res<PipelineForet>,
    mut pipelines: ResMut<SpecializedMeshPipelines<PipelineForet>>,
    mut phases: ResMut<ViewBinnedRenderPhases<Opaque3d>>,
    fonctions: Res<DrawFunctions<Opaque3d>>,
    vues: Query<(&ExtractedView, &RenderVisibleEntities)>,
    cles: Res<ViewKeyCache>,
    sales: Res<DirtySpecializations>,
    mut en_attente: ResMut<EnAttente>,
    mut brouillon: Local<MainEntityHashSet>,
) {
    let fonction = fonctions.read().id::<DessinForet>();
    for (vue, visibles) in &vues {
        let Some(phase) = phases.get_mut(&vue.retained_view_entity) else {
            continue;
        };
        let (Some(&cle), Some(visibles)) = (
            cles.get(&vue.retained_view_entity),
            visibles.get::<Imposteurs>(),
        ) else {
            continue;
        };
        let attente = en_attente.prepare_for_new_frame(vue.retained_view_entity);
        for &entite in sales.iter_to_dequeue(vue.retained_view_entity, visibles) {
            phase.remove(entite);
        }
        for (rendu, entite) in sales.iter_to_queue(
            vue.retained_view_entity,
            visibles,
            &attente.prev_frame,
            &mut brouillon,
        ) {
            let cle = cle
                | MeshPipelineKey::from_primitive_topology_and_strip_index(
                    PrimitiveTopology::TriangleList,
                    None,
                );
            let programme = match pipelines.specialize(&cache, &pipeline, cle, &pipeline.factice) {
                Ok(p) => p,
                Err(e) => {
                    error_once!("forêt lointaine : {e}");
                    continue;
                }
            };
            phase.add(
                Opaque3dBatchSetKey {
                    draw_function: fonction,
                    pipeline: programme,
                    material_bind_group_index: None,
                    lightmap_slab: None,
                    slabs: MeshSlabs::default(),
                },
                Opaque3dBinKey {
                    asset_id: AssetId::<Mesh>::default().untyped(),
                },
                (*rendu, *entite),
                InputUniformIndex::default(),
                BinnedRenderPhaseType::NonMesh,
            );
        }
    }
}

type DessinForet = (
    CompterTentative,
    SetItemPipeline,
    SetMeshViewBindGroup<0>,
    SetMeshViewBindingArrayBindGroup<1>,
    SetMeshViewEmptyBindGroup<2>,
    DessinerArbres,
);

struct DessinerArbres;

impl<P: PhaseItem> RenderCommand<P> for DessinerArbres {
    type Param = (
        SRes<Tampons>,
        Option<SRes<Commun>>,
        SRes<Preuve>,
        SRes<Compteurs>,
    );
    type ViewQuery = &'static ExtractedView;
    type ItemQuery = ();

    fn render<'w>(
        item: &P,
        vue: ROQueryItem<'w, '_, Self::ViewQuery>,
        _: Option<ROQueryItem<'w, '_, Self::ItemQuery>>,
        (tampons, commun, preuve, compteurs): SystemParamItem<'w, '_, Self::Param>,
        passe: &mut TrackedRenderPass<'w>,
    ) -> RenderCommandResult {
        let Some(commun) = commun else {
            return RenderCommandResult::Skip;
        };
        let commun = commun.into_inner();
        let (Some(groupe), Some(tampon)) = (
            commun.groupe.as_ref(),
            tampons.into_inner().0.get(&item.main_entity()),
        ) else {
            return RenderCommandResult::Skip;
        };
        passe.set_bind_group(3, groupe, &[]);
        passe.set_vertex_buffer(0, tampon.sommets.slice(..));
        passe.set_index_buffer(commun.indices.slice(..), IndexFormat::Uint16);
        passe.draw_indexed(0..6, 0, 0..tampon.arbres);
        compteurs.dessin(
            &preuve,
            vue,
            item.main_entity(),
            &tampon.instances,
            tampon.arbres,
        );
        RenderCommandResult::Success
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn une_instance_tient_en_24_octets_et_se_relit() {
        let mut t = Vec::new();
        pousser(
            &mut t,
            Vec3::new(1.5, 120.0, -3.0),
            25.0,
            2.0,
            -std::f32::consts::FRAC_PI_2,
            23,
            [1, 2, 3, 4],
        );
        assert_eq!(t.len(), OCTETS_PAR_ARBRE);
        let u = |k: usize| u16::from_le_bytes([t[k], t[k + 1]]);
        assert_eq!(f32::from_le_bytes(t[4..8].try_into().unwrap()), 120.0);
        assert!((f32::from(u(12)) / 65_535.0 * HAUTEUR_MAX - 25.0).abs() < 0.002);
        assert!((f32::from(u(14)) / 65_535.0 * LARGEUR_MAX - 2.0).abs() < 0.001);
        // Un cap négatif revient dans [0, 1[ tour : −90° = 270°.
        assert!((f32::from(u(16)) / 65_535.0 - 0.75).abs() < 1e-4);
        assert_eq!(u(18), 23);
        assert_eq!(&t[20..], &[1, 2, 3, 4]);
    }
}
