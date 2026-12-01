//! Nuages volumétriques (essai) : un cube par cumulus, rendu par lancer de rayons dans une ellipsoïde de densité
//! (voir `cloud_vol.wesl`). Activé par `--nuages-vol`. Coût mesuré dans `docs/PLAN-ULTIME.md`.

use bevy::{
    asset::embedded_asset,
    mesh::MeshVertexBufferLayoutRef,
    pbr::{Material, MaterialPipeline, MaterialPipelineKey, MaterialPlugin},
    prelude::*,
    reflect::TypePath,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct CloudMaterial {
    /// xyz : direction du soleil ; w : temps (s).
    #[uniform(0)]
    pub sun: Vec4,
    /// x : pas de lancer de rayons, y : extinction, z : distance de brume (m), w : style (0 à 3).
    #[uniform(0)]
    pub tune: Vec4,
    /// x : force de la diffusion multiple (0 = éclairage à diffusion simple d'avant), yzw : réservés.
    #[uniform(0)]
    pub extra: Vec4,
}

impl Material for CloudMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://fg_rendu/cloud_vol.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // Le rayon part de la caméra : le cube doit se voir de l'extérieur comme de l'intérieur.
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "cloud_vol.wesl");
    app.add_plugins(MaterialPlugin::<CloudMaterial>::default());
}
