//! Cumulus en imposteurs : chaque nuage est un amas de quelques cartes face à la caméra, qui montrent un cumulus
//! « cuit » sous 6 élévations et 4 azimuts (`tools/nuages.py`) avec la lumière venant de six directions. Le shader
//! recompose l'éclairage du soleil du moment : dessus éclatant, base grise, liseré à contre-jour, pour quelques lectures
//! de texture au lieu d'un lancer de rayons.

use bevy::{
    asset::embedded_asset,
    camera::primitives::Aabb,
    light::NotShadowCaster,
    mesh::{Indices, MeshTag, MeshVertexBufferLayoutRef},
    pbr::{Material, MaterialPipeline, MaterialPipelineKey, MaterialPlugin},
    prelude::*,
    reflect::TypePath,
    render::render_resource::{
        AsBindGroup, PrimitiveTopology, RenderPipelineDescriptor, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};
use fg_sim::fg_base::{hash_cell, unit};

use crate::foret_textures::{Rgba, image_gpu};

/// Côté d'une vue de l'atlas (px), voir `tools/nuages.py`.
const CASE: usize = 192;

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct Cumulus {
    /// x : nombre de vues mélangées (1 ou 4), y : distance de brume (m), zw : réservés.
    #[uniform(0)]
    pub reglage: Vec4,
    #[texture(1)]
    #[sampler(2)]
    pub lumiere_a: Handle<Image>,
    #[texture(3)]
    pub lumiere_b: Handle<Image>,
}

impl Material for Cumulus {
    fn vertex_shader() -> ShaderRef {
        "embedded://fg_rendu/nuages.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://fg_rendu/nuages.wesl".into()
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

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "nuages.wesl");
    app.add_plugins(MaterialPlugin::<Cumulus>::default());
}

/// De quoi créer les cartes d'un nuage.
pub struct Fabrique {
    carte: Handle<Mesh>,
    materiau: Handle<Cumulus>,
}

impl Fabrique {
    /// `None` si les images ne sont pas là (le ciel retombe alors sur les boules).
    pub fn charger(
        meshes: &mut Assets<Mesh>,
        images: &mut Assets<Image>,
        materiaux: &mut Assets<Cumulus>,
        compresse: bool,
        vues: f32,
    ) -> Option<Self> {
        let lire = |nom: &str| {
            Rgba::lire(&std::path::Path::new("assets/textures/nuages").join(nom))
                .map_err(|e| eprintln!("nuages : {e}"))
                .ok()
        };
        let (a, b) = (lire("cumulus_a.png")?, lire("cumulus_b.png")?);
        let lumiere_a = images.add(image_gpu(&a.mipmaps(CASE, false), false, compresse));
        let lumiere_b = images.add(image_gpu(&b.mipmaps(CASE, false), false, compresse));
        let carte = meshes.add(
            Mesh::new(PrimitiveTopology::TriangleList, default())
                .with_inserted_attribute(
                    Mesh::ATTRIBUTE_POSITION,
                    vec![
                        [-1.0f32, -1.0, 0.0],
                        [1.0, -1.0, 0.0],
                        [1.0, 1.0, 0.0],
                        [-1.0, 1.0, 0.0],
                    ],
                )
                .with_inserted_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3])),
        );
        let materiau = materiaux.add(Cumulus {
            reglage: Vec4::new(vues, 70_000.0, 0.0, 0.0),
            lumiere_a,
            lumiere_b,
        });
        Some(Self { carte, materiau })
    }

    /// Ajoute les cartes d'un nuage à son parent (échelle : rayon, épaisseur, rayon ; origine à la base).
    pub fn garnir(&self, parent: &mut ChildSpawnerCommands, rang: usize) {
        for carte in amas(rang) {
            parent.spawn((
                Mesh3d(self.carte.clone()),
                MeshMaterial3d(self.materiau.clone()),
                carte.place,
                MeshTag::new(carte.etiquette),
                Aabb::from_min_max(Vec3::splat(-1.2), Vec3::splat(1.2)),
                NotShadowCaster,
            ));
        }
    }
}

struct Carte {
    place: Transform,
    /// Forme (bits 0-7), rotation propre (8-15), éclat (16-23).
    etiquette: u32,
}

/// Disposition des cartes du nuage numéro `rang` : un corps et quelques bourgeons, à base commune.
fn amas(rang: usize) -> Vec<Carte> {
    let n = 3 + rang % 3;
    (0..=n)
        .map(|k| {
            let h = |s: i64| unit(hash_cell(83, rang as i64, k as i64, s)) as f32;
            let (x, z, large, haut) = if k == 0 {
                (0.0, 0.0, 1.55, 1.9)
            } else {
                let a = (k as f32 + h(0) * 0.6) / n as f32 * std::f32::consts::TAU;
                let r = 0.45 + 0.35 * h(1);
                let large = 0.65 + 0.45 * h(2);
                (a.cos() * r, a.sin() * r, large, large * (0.8 + 0.6 * h(3)))
            };
            // La base cuite est à −0,2 du centre : toutes les cartes posent sur la même base.
            let y = 0.2 * haut;
            let forme = (rang + k) % 4;
            let tour = (h(4) * 255.0) as u32;
            let eclat = (h(5) * 255.0) as u32;
            Carte {
                place: Transform::from_xyz(x, y, z).with_scale(Vec3::new(large, haut, large)),
                etiquette: forme as u32 | (tour << 8) | (eclat << 16),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_cartes_d_un_nuage_partagent_la_base() {
        for rang in [0, 1, 2, 77] {
            let a = amas(rang);
            assert!((4..=6).contains(&a.len()));
            for c in &a {
                let base = c.place.translation.y - 0.2 * c.place.scale.y;
                assert!(base.abs() < 1e-5, "{base}");
                assert!(c.etiquette & 255 < 4);
            }
        }
    }
}
