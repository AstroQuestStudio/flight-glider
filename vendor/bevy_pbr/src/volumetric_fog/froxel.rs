//! Brouillard volumétrique à froxels (Veystralis M-20), façon Unreal / Frostbite.
//!
//! Remplace le raymarching par pixel de [`super::render`] (une boucle de `step_count` pas par pixel,
//! sans réutilisation entre images) par une grille de froxels 160x90x64 rangée dans un atlas 2D :
//!   1. `inject`    : lumière diffusée et extinction de chaque froxel (directionnelles à ombres,
//!                    TOUTES les lumières locales des clusters, ambiant, densité de la boîte et
//!                    décroissance en hauteur), mélangée à l'image précédente reprojetée ;
//!   2. `integrate` : intégration le long de chaque rayon, tranche par tranche ;
//!   3. `compose`   : lecture à la profondeur de chaque pixel et fusion sur l'image.
//!
//! M-20b : jusqu'à 8 [`FogVolume`] additionnés (densité, couleur, asymétrie, hauteur le long de `up`,
//! poussière animée), phase des lumières locales à deux lobes, gains séparés, MSAA géré (profondeur
//! multi-échantillons lue à l'échantillon 0).
//!
//! M-20c : grille réglable par vue ([`VolumetricFog::froxel_grid`], paliers de qualité côté jeu), intégration en passe de
//! calcul (un fil par colonne, O(Z) lectures au lieu de O(Z²)), ombres locales et poussière coupables.
//!
//! Limites assumées : pas de texture de densité 3D, projection perspective uniquement.
//! Activé par [`VolumetricFog::froxel`].

use bevy_asset::{load_embedded_asset, AssetServer, Handle};
use bevy_color::ColorToComponents as _;
use bevy_core_pipeline::FullscreenShader;
use bevy_derive::{Deref, DerefMut};
use bevy_ecs::{
    component::Component,
    entity::Entity,
    resource::Resource,
    system::{Commands, Query, Res, ResMut},
};
use bevy_light::{FogVolume, VolumetricFog};
use bevy_math::{Mat4, UVec3, Vec3, Vec4};
use bevy_render::{
    diagnostic::RecordDiagnostics,
    render_resource::{
        binding_types::{
            sampler, texture_2d, texture_depth_2d, texture_depth_2d_multisampled,
            texture_storage_2d, uniform_buffer,
        },
        AddressMode, BindGroupEntries, CachedComputePipelineId, ComputePassDescriptor,
        ComputePipelineDescriptor, StorageTextureAccess, BindGroupLayoutDescriptor, BindGroupLayoutEntries,
        BlendComponent, BlendFactor, BlendOperation, BlendState, CachedRenderPipelineId,
        ColorTargetState, ColorWrites, DynamicUniformBuffer, Extent3d, FilterMode, FragmentState,
        LoadOp, Operations, PipelineCache, RenderPassColorAttachment, RenderPassDescriptor,
        RenderPipelineDescriptor, Sampler, SamplerBindingType, SamplerDescriptor, ShaderStages,
        ShaderType, SpecializedRenderPipeline, SpecializedRenderPipelines, StoreOp, Texture,
        TextureDescriptor, TextureDimension, TextureFormat, TextureSampleType, TextureUsages,
        TextureView, TextureViewDescriptor,
    },
    renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery},
    view::{ExtractedView, Msaa, ViewDepthStencilTexture, ViewTarget},
};
use bevy_shader::Shader;
use bevy_transform::components::GlobalTransform;
use bevy_utils::prelude::default;

use crate::{MeshPipelineViewLayoutKey, MeshPipelineViewLayouts, MeshViewBindGroup, ViewKeyCache};

/// Largeur de l'atlas en tuiles (une tuile par tranche) : les tranches sont un multiple de 8.
const TILES_X: u32 = 8;

/// Dimensions effectives de la grille (bornées ; tranches arrondies au multiple de `TILES_X` supérieur).
fn grid_dims(fog: &VolumetricFog) -> UVec3 {
    let g = fog.froxel_grid;
    UVec3::new(
        g.x.clamp(16, 384),
        g.y.clamp(9, 216),
        g.z.clamp(TILES_X, 256).div_ceil(TILES_X) * TILES_X,
    )
}

const ENTRY_POINTS: [&str; 3] = ["inject", "integrate", "compose"];

/// Les trois pipelines (injection, intégration, composition) d'une vue en mode froxels.
#[derive(Component)]
pub struct ViewFroxelPipelines {
    pub inject: CachedRenderPipelineId,
    pub compose: CachedRenderPipelineId,
}

/// Décalage de l'uniforme de la vue dans le tampon dynamique.
#[derive(Component)]
pub struct ViewFroxel {
    pub uniform_offset: u32,
    /// Vue multi-échantillons : la composition lit la profondeur à l'échantillon 0.
    pub multisampled: bool,
    /// Dimensions de la grille (x, y, tranches).
    pub dims: UVec3,
}

/// Textures d'une vue : deux atlas d'injection en ping-pong (historique temporel) et un atlas intégré.
#[derive(Component)]
pub struct FroxelTextures {
    views: [TextureView; 2],
    integrated_view: TextureView,
    // Les textures doivent vivre autant que leurs vues.
    _textures: [Texture; 2],
    _integrated: Texture,
    /// Indice de l'atlas d'injection écrit cette image.
    cur: usize,
    /// Dimensions de grille avec lesquelles les atlas ont été créés (recréés si elles changent).
    dims: UVec3,
    prev_clip_from_world: Mat4,
    valid: bool,
    frame: u32,
}

#[derive(Resource)]
pub struct FroxelPipeline {
    mesh_view_layouts: MeshPipelineViewLayouts,
    fullscreen_shader: FullscreenShader,
    shader: Handle<Shader>,
    layouts: [BindGroupLayoutDescriptor; 4],
    linear_sampler: Sampler,
    /// Intégration le long des colonnes (passe de calcul, indépendante de la vue).
    integrate: CachedComputePipelineId,
}

#[derive(PartialEq, Eq, Hash, Clone)]
pub struct FroxelPipelineKey {
    pass: u8,
    mesh_pipeline_view_key: MeshPipelineViewLayoutKey,
    target_format: TextureFormat,
}

/// Nombre maximal de FogVolume pris en compte (identique à `MAX_VOLUMES` du shader).
const MAX_VOLUMES: usize = 8;

/// Même disposition que `struct FogVol` du shader.
#[derive(ShaderType, Clone, Copy, Default)]
pub struct FroxelVolume {
    local_from_world: Mat4,
    /// rgb = couleur du brouillard * teinte de lumière * intensité lumineuse ; w = densité.
    color: Vec4,
    /// diffusion, absorption, asymétrie, décroissance en hauteur.
    p0: Vec4,
    /// xyz = haut (normalisé) ; w = hauteur du sol (m le long du haut, depuis le centre).
    up_ground: Vec4,
    /// xyz = centre monde ; w = amplitude de la poussière.
    center_dust: Vec4,
    /// fréquence de la poussière (1/m), vitesse de dérive (m/s), -, -.
    dust: Vec4,
}

/// Même disposition que `struct Froxel` du shader.
#[derive(ShaderType)]
pub struct FroxelUniform {
    prev_clip_from_world: Mat4,
    /// rgb = couleur ambiante * intensité.
    ambient: Vec4,
    /// xyz = jitter de Halton ; w = poids de l'historique.
    jitter: Vec4,
    /// gain des lumières locales, gain des directionnelles, asymétrie du lobe avant local, poids du lobe avant.
    gains: Vec4,
    /// nombre de volumes, proche, lointain, historique valide (0/1).
    params1: Vec4,
    /// tranches x, y, z de la grille ; tuiles de l'atlas en largeur.
    grid: Vec4,
    /// ombres des lumières locales (0/1), poussière (0/1), -, -.
    opts: Vec4,
    /// Matrice vue <- clip (rayons de la passe de calcul, qui n'a pas les liaisons de la vue).
    view_from_clip: Mat4,
    volumes: [FroxelVolume; MAX_VOLUMES],
}

#[derive(Resource, Default, Deref, DerefMut)]
pub struct FroxelUniformBuffer(pub DynamicUniformBuffer<FroxelUniform>);

pub fn init_froxel_pipeline(
    mut commands: Commands,
    pipeline_cache: Res<PipelineCache>,
    render_device: Res<RenderDevice>,
    mesh_view_layouts: Res<MeshPipelineViewLayouts>,
    fullscreen_shader: Res<FullscreenShader>,
    asset_server: Res<AssetServer>,
) {
    let filterable = TextureSampleType::Float { filterable: true };
    // Les indices de liaison sont distincts d'une passe à l'autre : le shader les déclare tous,
    // chaque pipeline n'utilise que les siens.
    let inject = BindGroupLayoutDescriptor::new(
        "froxel inject layout",
        &BindGroupLayoutEntries::with_indices(
            ShaderStages::FRAGMENT,
            (
                (0, uniform_buffer::<FroxelUniform>(true)),
                (1, texture_2d(filterable)),
                (2, sampler(SamplerBindingType::Filtering)),
            ),
        ),
    );
    let integrate = BindGroupLayoutDescriptor::new(
        "froxel integrate layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (
                uniform_buffer::<FroxelUniform>(true),
                texture_2d(TextureSampleType::Float { filterable: false }),
                texture_storage_2d(TextureFormat::Rgba16Float, StorageTextureAccess::WriteOnly),
            ),
        ),
    );
    let compose = BindGroupLayoutDescriptor::new(
        "froxel compose layout",
        &BindGroupLayoutEntries::with_indices(
            ShaderStages::FRAGMENT,
            (
                (0, uniform_buffer::<FroxelUniform>(true)),
                (4, texture_2d(filterable)),
                (5, sampler(SamplerBindingType::Filtering)),
                (6, texture_depth_2d()),
            ),
        ),
    );
    let compose_ms = BindGroupLayoutDescriptor::new(
        "froxel compose layout (MSAA)",
        &BindGroupLayoutEntries::with_indices(
            ShaderStages::FRAGMENT,
            (
                (0, uniform_buffer::<FroxelUniform>(true)),
                (4, texture_2d(filterable)),
                (5, sampler(SamplerBindingType::Filtering)),
                (6, texture_depth_2d_multisampled()),
            ),
        ),
    );

    let linear_sampler = render_device.create_sampler(&SamplerDescriptor {
        label: "froxel linear sampler".into(),
        address_mode_u: AddressMode::ClampToEdge,
        address_mode_v: AddressMode::ClampToEdge,
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        ..default()
    });

    let integrate_pipeline = pipeline_cache.queue_compute_pipeline(ComputePipelineDescriptor {
        label: Some("froxel integrate pipeline".into()),
        layout: vec![integrate.clone()],
        shader: load_embedded_asset!(asset_server.as_ref(), "volumetric_froxel_integrate.wesl"),
        entry_point: Some("integrate".into()),
        ..default()
    });

    commands.insert_resource(FroxelPipeline {
        mesh_view_layouts: mesh_view_layouts.clone(),
        fullscreen_shader: fullscreen_shader.clone(),
        shader: load_embedded_asset!(asset_server.as_ref(), "volumetric_froxel.wesl"),
        layouts: [inject, integrate, compose, compose_ms],
        linear_sampler,
        integrate: integrate_pipeline,
    });
}

impl SpecializedRenderPipeline for FroxelPipeline {
    type Key = FroxelPipelineKey;

    fn specialize(&self, key: Self::Key) -> RenderPipelineDescriptor {
        // Même filtrage d'ombres que l'ancien chemin : 2x2 matériel.
        let mut shader_defs = vec!["SHADOW_FILTER_METHOD_HARDWARE_2X2".into()];
        if key
            .mesh_pipeline_view_key
            .contains(MeshPipelineViewLayoutKey::MULTISAMPLED)
        {
            shader_defs.push("MULTISAMPLED".into());
        }
        if key
            .mesh_pipeline_view_key
            .contains(MeshPipelineViewLayoutKey::ATMOSPHERE)
        {
            shader_defs.push("ATMOSPHERE".into());
        }

        let view_layout = self
            .mesh_view_layouts
            .get_view_layout(key.mesh_pipeline_view_key);
        let multisampled = key
            .mesh_pipeline_view_key
            .contains(MeshPipelineViewLayoutKey::MULTISAMPLED);
        let layout_index = if key.pass == 2 && multisampled { 3 } else { key.pass as usize };
        let layout = vec![view_layout.main_layout, self.layouts[layout_index].clone()];

        let target = if key.pass == 2 {
            ColorTargetState {
                format: key.target_format,
                // Fusion sur l'image : L + fond * T avec alpha = 1 - T.
                blend: Some(BlendState {
                    color: BlendComponent {
                        src_factor: BlendFactor::One,
                        dst_factor: BlendFactor::OneMinusSrcAlpha,
                        operation: BlendOperation::Add,
                    },
                    alpha: BlendComponent {
                        src_factor: BlendFactor::Zero,
                        dst_factor: BlendFactor::One,
                        operation: BlendOperation::Add,
                    },
                }),
                write_mask: ColorWrites::ALL,
            }
        } else {
            ColorTargetState {
                format: TextureFormat::Rgba16Float,
                blend: None,
                write_mask: ColorWrites::ALL,
            }
        };

        RenderPipelineDescriptor {
            label: Some(format!("froxel {} pipeline", ENTRY_POINTS[key.pass as usize]).into()),
            layout,
            vertex: self.fullscreen_shader.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: self.shader.clone(),
                shader_defs,
                entry_point: Some(ENTRY_POINTS[key.pass as usize].into()),
                targets: vec![Some(target)],
                ..default()
            }),
            ..default()
        }
    }
}

fn halton(mut i: u32, base: u32) -> f32 {
    let mut f = 1.0;
    let mut r = 0.0;
    while i > 0 {
        f /= base as f32;
        r += f * (i % base) as f32;
        i /= base;
    }
    r
}

fn create_atlas(
    render_device: &RenderDevice,
    label: &'static str,
    dims: UVec3,
    usage: TextureUsages,
) -> (Texture, TextureView) {
    let texture = render_device.create_texture(&TextureDescriptor {
        label: Some(label),
        size: Extent3d {
            width: dims.x * TILES_X,
            height: dims.y * (dims.z / TILES_X),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::Rgba16Float,
        usage: usage | TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let view = texture.create_view(&TextureViewDescriptor::default());
    (texture, view)
}

/// Retire tout ce qui concerne le mode froxels d'une vue.
pub fn remove_froxel(commands: &mut Commands, entity: Entity) {
    commands
        .entity(entity)
        .remove::<(ViewFroxelPipelines, ViewFroxel, FroxelTextures)>();
}

/// Spécialise les pipelines, crée les textures et écrit l'uniforme de chaque vue en mode froxels.
pub fn prepare_froxel(
    mut commands: Commands,
    pipeline_cache: Res<PipelineCache>,
    mut pipelines: ResMut<SpecializedRenderPipelines<FroxelPipeline>>,
    froxel_pipeline: Res<FroxelPipeline>,
    mut uniform_buffer: ResMut<FroxelUniformBuffer>,
    mut views: Query<(
        Entity,
        &ExtractedView,
        &VolumetricFog,
        Option<&mut FroxelTextures>,
        Option<&Msaa>,
    )>,
    fog_volumes: Query<(&FogVolume, &GlobalTransform)>,
    view_key_cache: Res<ViewKeyCache>,
    render_device: Res<RenderDevice>,
    render_queue: Res<RenderQueue>,
) {
    let view_count = views.iter().count();
    let Some(mut writer) = uniform_buffer.get_writer(view_count, &render_device, &render_queue)
    else {
        return;
    };
    let volumes: Vec<(&FogVolume, &GlobalTransform)> = fog_volumes.iter().take(MAX_VOLUMES).collect();

    for (entity, extracted_view, volumetric_fog, textures, msaa) in views.iter_mut() {
        let perspective = extracted_view.clip_from_view.w_axis.w == 0.0;
        let multisampled = !matches!(msaa, None | Some(Msaa::Off));
        if volumes.is_empty() {
            remove_froxel(&mut commands, entity);
            continue;
        }
        if !volumetric_fog.froxel || !perspective {
            remove_froxel(&mut commands, entity);
            continue;
        }
        let Some(mesh_pipeline_key) = view_key_cache.get(&extracted_view.retained_view_entity)
        else {
            continue;
        };

        // Pipelines.
        let mut ids = [CachedRenderPipelineId::INVALID; 2];
        for (id, pass) in ids.iter_mut().zip([0u8, 2]) {
            *id = pipelines.specialize(
                &pipeline_cache,
                &froxel_pipeline,
                FroxelPipelineKey {
                    pass,
                    mesh_pipeline_view_key: (*mesh_pipeline_key).into(),
                    target_format: extracted_view.target_format,
                },
            );
        }
        commands.entity(entity).insert(ViewFroxelPipelines {
            inject: ids[0],
            compose: ids[1],
        });
        let dims = grid_dims(volumetric_fog);

        // Matrices : le point monde est reprojeté dans l'image précédente.
        let clip_from_view = extracted_view.clip_from_view;
        let view_from_world = Mat4::from(extracted_view.world_from_view.affine().inverse());
        let clip_from_world = clip_from_view * view_from_world;
        let near = clip_from_view.w_axis.z.max(0.05);
        let far = volumetric_fog.froxel_far.max(near * 2.0);

        // Textures (créées une fois, puis ping-pong).
        let (cur, prev_clip_from_world, valid, frame);
        match textures.filter(|t| t.dims == dims) {
            Some(mut t) => {
                t.cur ^= 1;
                t.frame = t.frame.wrapping_add(1);
                cur = t.cur;
                prev_clip_from_world = t.prev_clip_from_world;
                valid = t.valid;
                frame = t.frame;
                t.prev_clip_from_world = clip_from_world;
                t.valid = true;
            }
            None => {
                let ra = TextureUsages::RENDER_ATTACHMENT;
                let (t0, v0) = create_atlas(&render_device, "froxel injection 0", dims, ra);
                let (t1, v1) = create_atlas(&render_device, "froxel injection 1", dims, ra);
                let (ti, vi) = create_atlas(
                    &render_device,
                    "froxel integre",
                    dims,
                    TextureUsages::STORAGE_BINDING,
                );
                commands.entity(entity).insert(FroxelTextures {
                    views: [v0, v1],
                    integrated_view: vi,
                    _textures: [t0, t1],
                    _integrated: ti,
                    cur: 0,
                    dims,
                    prev_clip_from_world: clip_from_world,
                    valid: true,
                    frame: 0,
                });
                cur = 0;
                prev_clip_from_world = clip_from_world;
                valid = false;
                frame = 0;
            }
        }
        let _ = cur;

        // Uniforme.
        let ambient_rgb =
            volumetric_fog.ambient_color.to_linear().to_vec3() * volumetric_fog.ambient_intensity;
        let temporal = if valid {
            volumetric_fog.froxel_temporal.clamp(0.0, 0.98)
        } else {
            0.0
        };
        let index = frame % 16 + 1;
        let mut vols = [FroxelVolume::default(); MAX_VOLUMES];
        for (slot, (fog_volume, fog_transform)) in vols.iter_mut().zip(volumes.iter()) {
            let (scale, _, translation) = fog_transform.affine().to_scale_rotation_translation();
            let up = if fog_volume.up.length_squared() > 1e-8 {
                fog_volume.up.normalize()
            } else {
                Vec3::Y
            };
            let ground = fog_volume.ground_offset.unwrap_or(-0.5 * scale.y);
            let rgb = fog_volume.fog_color.to_linear().to_vec3()
                * fog_volume.light_tint.to_linear().to_vec3()
                * fog_volume.light_intensity;
            *slot = FroxelVolume {
                local_from_world: Mat4::from(fog_transform.affine().inverse()),
                color: rgb.extend(fog_volume.density_factor),
                p0: Vec4::new(
                    fog_volume.scattering,
                    fog_volume.absorption,
                    fog_volume.scattering_asymmetry,
                    fog_volume.height_falloff,
                ),
                up_ground: up.extend(ground),
                center_dust: translation.extend(fog_volume.dust.clamp(0.0, 1.0)),
                dust: Vec4::new(fog_volume.dust_scale, fog_volume.dust_speed, 0.0, 0.0),
            };
        }

        let uniform_offset = writer.write(&FroxelUniform {
            prev_clip_from_world,
            ambient: ambient_rgb.extend(0.0),
            jitter: Vec4::new(halton(index, 2), halton(index, 3), halton(index, 5), temporal),
            gains: Vec4::new(
                volumetric_fog.froxel_local_gain,
                volumetric_fog.froxel_dir_gain,
                volumetric_fog.froxel_local_g.clamp(0.0, 0.95),
                volumetric_fog.froxel_local_mix.clamp(0.0, 1.0),
            ),
            params1: Vec4::new(
                volumes.len() as f32,
                near,
                far,
                if valid { 1.0 } else { 0.0 },
            ),
            grid: Vec4::new(dims.x as f32, dims.y as f32, dims.z as f32, TILES_X as f32),
            opts: Vec4::new(
                if volumetric_fog.froxel_local_shadows { 1.0 } else { 0.0 },
                if volumetric_fog.froxel_dust { 1.0 } else { 0.0 },
                0.0,
                0.0,
            ),
            view_from_clip: extracted_view.clip_from_view.inverse(),
            volumes: vols,
        });
        commands.entity(entity).insert(ViewFroxel { uniform_offset, multisampled, dims });
    }
}

/// Les trois passes : injection (avec historique), intégration, composition sur l'image.
pub fn froxel_fog(
    view: ViewQuery<(
        &ViewTarget,
        &ViewDepthStencilTexture,
        &ViewFroxelPipelines,
        &ViewFroxel,
        &FroxelTextures,
        &MeshViewBindGroup,
    )>,
    pipeline_cache: Res<PipelineCache>,
    froxel_pipeline: Res<FroxelPipeline>,
    uniform_buffer: Res<FroxelUniformBuffer>,
    mut ctx: RenderContext,
) {
    let (view_target, view_depth_texture, pipelines, view_froxel, textures, view_bind_group) =
        view.into_inner();

    let (Some(inject), Some(integrate), Some(compose), Some(uniform_binding)) = (
        pipeline_cache.get_render_pipeline(pipelines.inject),
        pipeline_cache.get_compute_pipeline(froxel_pipeline.integrate),
        pipeline_cache.get_render_pipeline(pipelines.compose),
        uniform_buffer.binding(),
    ) else {
        return;
    };
    let Some(depth_view) = view_depth_texture
        .attachment
        .depth_stencil_views()
        .depth_only_view()
    else {
        return;
    };

    let cur = textures.cur;
    let history_view = &textures.views[1 - cur];
    let inject_view = &textures.views[cur];

    let device = ctx.render_device().clone();
    let inject_bg = device.create_bind_group(
        "froxel inject",
        &pipeline_cache.get_bind_group_layout(&froxel_pipeline.layouts[0]),
        &BindGroupEntries::with_indices((
            (0, uniform_binding.clone()),
            (1, history_view),
            (2, &froxel_pipeline.linear_sampler),
        )),
    );
    let integrate_bg = device.create_bind_group(
        "froxel integrate",
        &pipeline_cache.get_bind_group_layout(&froxel_pipeline.layouts[1]),
        &BindGroupEntries::sequential((
            uniform_binding.clone(),
            inject_view,
            &textures.integrated_view,
        )),
    );
    let compose_bg = device.create_bind_group(
        "froxel compose",
        &pipeline_cache.get_bind_group_layout(
            &froxel_pipeline.layouts[if view_froxel.multisampled { 3 } else { 2 }],
        ),
        &BindGroupEntries::with_indices((
            (0, uniform_binding.clone()),
            (4, &textures.integrated_view),
            (5, &froxel_pipeline.linear_sampler),
            (6, depth_view),
        )),
    );

    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let offsets = [view_froxel.uniform_offset];

    let passes: [(&str, &TextureView, bool, _, &_); 2] = [
        ("froxel_inject", inject_view, true, inject, &inject_bg),
        ("froxel_compose", view_target.main_texture_view(), false, compose, &compose_bg),
    ];
    for (name, target, clear, pipeline, bind_group) in passes {
        if name == "froxel_compose" {
            // Intégration : un fil par colonne (x, y) parcourt les tranches une seule fois.
            let time_span = diagnostics.time_span(ctx.command_encoder(), "froxel_integrate");
            let command_encoder = ctx.command_encoder();
            {
                let mut pass = command_encoder.begin_compute_pass(&ComputePassDescriptor {
                    label: Some("froxel_integrate"),
                    timestamp_writes: None,
                });
                pass.set_pipeline(integrate);
                pass.set_bind_group(0, &integrate_bg, &offsets);
                pass.dispatch_workgroups(
                    view_froxel.dims.x.div_ceil(8),
                    view_froxel.dims.y.div_ceil(8),
                    1,
                );
            }
            time_span.end(ctx.command_encoder());
        }
        let time_span = diagnostics.time_span(ctx.command_encoder(), name);
        let command_encoder = ctx.command_encoder();
        command_encoder.push_debug_group(name);
        {
            let mut render_pass = command_encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some(name),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: if clear {
                            LoadOp::Clear(Default::default())
                        } else {
                            LoadOp::Load
                        },
                        store: StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            render_pass.set_pipeline(pipeline);
            render_pass.set_bind_group(0, &view_bind_group.main, &view_bind_group.main_offsets);
            render_pass.set_bind_group(1, bind_group, &offsets);
            render_pass.draw(0..3, 0..1);
        }
        command_encoder.pop_debug_group();
        time_span.end(ctx.command_encoder());
    }
}
