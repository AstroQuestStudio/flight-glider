//! Dôme de ciel atmosphérique (Rayleigh + Mie + couche de cirrus).

use bevy::{
    asset::embedded_asset,
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    mesh::MeshVertexBufferLayoutRef,
    pbr::{Material, MaterialPipeline, MaterialPipelineKey, MaterialPlugin},
    prelude::*,
    reflect::TypePath,
    render::render_resource::{
        AsBindGroup, Extent3d, RenderPipelineDescriptor, SpecializedMeshPipelineError,
        TextureDimension, TextureFormat,
    },
    shader::ShaderRef,
};

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct SkyDomeMaterial {
    #[uniform(0)]
    pub sun: Vec4,
    #[uniform(0)]
    pub fog_color: Vec4,
    #[uniform(0)]
    pub cirrus: Vec4,
    #[texture(1)]
    #[sampler(2)]
    pub cirrus_tex: Handle<Image>,
}

impl Material for SkyDomeMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://fg_rendu/sky_dome.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Opaque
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

/// Charge `assets/textures/gen/cirrus_clouds.jpg` avec répétition infinie, ou une texture noire 1×1 en repli.
pub fn load_cirrus_texture(images: &mut Assets<Image>) -> Handle<Image> {
    let path = std::path::Path::new("assets/textures/gen/cirrus_clouds.jpg");
    if let Ok(bytes) = std::fs::read(path)
        && let Ok(dyn_img) = image::load_from_memory(&bytes)
    {
        let rgba = dyn_img.to_rgba8();
        let (w, h) = rgba.dimensions();
        let mut im = Image::new(
            Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            rgba.into_raw(),
            TextureFormat::Rgba8Unorm,
            bevy::asset::RenderAssetUsages::RENDER_WORLD,
        );
        im.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::Repeat,
            address_mode_v: ImageAddressMode::Repeat,
            ..ImageSamplerDescriptor::linear()
        });
        return images.add(im);
    }
    let fallback = Image::new(
        Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        vec![0, 0, 0, 255],
        TextureFormat::Rgba8Unorm,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    );
    images.add(fallback)
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "sky_dome.wesl");
    app.add_plugins(MaterialPlugin::<SkyDomeMaterial>::default());
}
