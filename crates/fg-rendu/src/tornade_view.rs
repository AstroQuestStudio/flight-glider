//! Les tornades de la météo : le tube de condensation et la gerbe de débris à son pied. Leur forme suit la dépression du
//! tourbillon calculé par `fg-atmo`. Les nuages qui les portent sont rendus en volume (`ciel_vol.rs`).

use std::collections::HashMap;

use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    light::NotShadowCaster,
    mesh::{Indices, MeshVertexBufferLayoutRef},
    pbr::{Material, MaterialPipeline, MaterialPipelineKey, MaterialPlugin},
    prelude::*,
    reflect::TypePath,
    render::render_resource::{
        AsBindGroup, PrimitiveTopology, RenderPipelineDescriptor, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};
use fg_sim::fg_atmo::orage::Tornade;
use fg_sim::fg_base::DVec3;

use crate::{Clock, RenderOrigin, scene::MainCamera, to_render};

/// Distance (m) jusqu'à laquelle les tornades sont cherchées.
const PORTEE: f64 = 30_000.0;
/// Intervalle entre deux recherches (s de simulation).
const PERIODE_S: f64 = 2.0;

/// Le tube de condensation d'une tornade.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct Tuba {
    #[uniform(0)]
    pub reglage: Vec4,
}

impl Material for Tuba {
    fn vertex_shader() -> ShaderRef {
        "embedded://fg_rendu/tuba.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://fg_rendu/tuba.wesl".into()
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

/// Une tornade affichée : son entité et où la poser (repère local : est, nord, altitude du sol).
struct Vue {
    entite: Entity,
    pied: DVec3,
    vitesse: f64,
}

#[derive(Resource, Default)]
pub struct Tornades {
    vues: HashMap<u64, Vue>,
    lu_a: Option<f64>,
    matiere: Handle<Tuba>,
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "tuba.wesl");
    app.add_plugins(MaterialPlugin::<Tuba>::default());
}

pub fn setup(mut commands: Commands, mut matieres: ResMut<Assets<Tuba>>) {
    commands.insert_resource(Tornades {
        matiere: matieres.add(Tuba {
            reglage: Vec4::ZERO,
        }),
        ..default()
    });
}

pub fn update(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    tornades: Option<ResMut<Tornades>>,
    clock: Res<Clock>,
    origin: Res<RenderOrigin>,
    cam: Query<&Transform, With<MainCamera>>,
    mut lieux: Query<&mut Transform, Without<MainCamera>>,
) {
    let (Some(mut tornades), Ok(cam)) = (tornades, cam.single()) else {
        return;
    };
    let t = clock.sim.time();
    if tornades.lu_a.is_none_or(|a| (t - a).abs() >= PERIODE_S) {
        tornades.lu_a = Some(t);
        let x = origin.0.x + f64::from(cam.translation.x);
        let y = origin.0.y - f64::from(cam.translation.z);
        let nuages = clock
            .sim
            .atmo
            .cumulus_in((x - PORTEE, y - PORTEE, x + PORTEE, y + PORTEE), t);
        let mut avant = std::mem::take(&mut tornades.vues);
        for c in nuages {
            let Some(v) = c.tornade else { continue };
            let sol = clock.sim.ground.height(v.x, v.y);
            let pied = DVec3::new(v.x, v.y, sol);
            // Refaite seulement quand le vent du tourbillon a sensiblement changé.
            let gardee = avant
                .remove(&c.id)
                .filter(|a| (a.vitesse - v.vitesse).abs() < 3.0);
            let vue = match gardee {
                Some(a) => Vue { pied, ..a },
                None => {
                    let hauteur =
                        (clock.sim.ground.height(c.x, c.y) + c.base_agl - sol).max(100.0) as f32;
                    let entite = commands
                        .spawn((Transform::default(), Visibility::default()))
                        .id();
                    for mesh in [tube(&v, hauteur), gerbe(&v)].into_iter().flatten() {
                        commands.spawn((
                            Mesh3d(meshes.add(mesh)),
                            MeshMaterial3d(tornades.matiere.clone()),
                            NotShadowCaster,
                            ChildOf(entite),
                        ));
                    }
                    Vue {
                        entite,
                        pied,
                        vitesse: v.vitesse,
                    }
                }
            };
            tornades.vues.insert(c.id, vue);
        }
        for morte in avant.into_values() {
            commands.entity(morte.entite).despawn();
        }
    }
    for v in tornades.vues.values() {
        if let Ok(mut t) = lieux.get_mut(v.entite) {
            t.translation = to_render(v.pied, origin.0);
        }
    }
}

/// Maillage de révolution à partir de `(hauteur, rayon, décalage)` par anneau ; `uv.y` va de 0 (bas) à 1 (haut).
pub(crate) fn revolution(anneaux: &[(f32, f32, Vec2)]) -> Option<Mesh> {
    const COTES: usize = 28;
    if anneaux.len() < 2 {
        return None;
    }
    let mut pos = Vec::new();
    let mut normales = Vec::new();
    let mut uv = Vec::new();
    for (i, &(z, r, c_)) in anneaux.iter().enumerate() {
        let v = i as f32 / (anneaux.len() - 1) as f32;
        for j in 0..=COTES {
            let u = j as f32 / COTES as f32;
            let (s, c) = (u * std::f32::consts::TAU).sin_cos();
            pos.push([c_.x + c * r, z, c_.y + s * r]);
            normales.push([c, 0.0, s]);
            uv.push([u, v]);
        }
    }
    let mut indices = Vec::new();
    for i in 0..anneaux.len() - 1 {
        for j in 0..COTES {
            let a = (i * (COTES + 1) + j) as u32;
            let b = a + (COTES + 1) as u32;
            indices.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    Some(
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normales)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(indices)),
    )
}

/// Tube de condensation (repère local : sol à y = 0, base du nuage à `hauteur`). La forme suit la dépression du
/// tourbillon : `None` si elle ne condense nulle part.
fn tube(t: &Tornade, hauteur: f32) -> Option<Mesh> {
    const ANNEAUX: usize = 40;
    let coeur = t.coeur as f32;
    let anneaux: Vec<_> = (0..=ANNEAUX)
        .filter_map(|i| {
            let v = i as f32 / ANNEAUX as f32;
            // Le haut du tube entre dans le nuage, où son bord disparaît.
            let z = v * hauteur * 1.08;
            let r = t.rayon_condense(f64::from(z.min(hauteur)), f64::from(hauteur))?;
            // Le tube s'évase en se raccordant au nuage et ondule un peu près du sol.
            let r = (r as f32).min(3.0 * coeur).max(2.0 * coeur * v.powi(8));
            let ondule = Vec2::new((v * 7.3).sin(), (v * 5.1).cos()) * coeur * 0.8 * (1.0 - v);
            Some((z, r, ondule))
        })
        .collect();
    revolution(&anneaux)
}

/// Gerbe de débris : le vent du tourbillon soulève le sol même quand le tuba ne le touche pas.
fn gerbe(t: &Tornade) -> Option<Mesh> {
    if t.vitesse <= 35.0 {
        return None;
    }
    let coeur = t.coeur as f32;
    let haut = coeur * ((t.vitesse as f32 - 35.0) / 25.0).clamp(0.5, 2.5);
    let anneaux: Vec<_> = (0..=8)
        .map(|i| {
            let v = i as f32 / 8.0;
            (haut * v, coeur * (3.2 - 2.0 * v.sqrt()), Vec2::ZERO)
        })
        .collect();
    revolution(&anneaux)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bornes(m: &Mesh) -> (f32, f32) {
        m.attribute(Mesh::ATTRIBUTE_POSITION)
            .and_then(|a| a.as_float3())
            .map(|p| {
                p.iter().fold((f32::MAX, f32::MIN), |(bas, haut), p| {
                    (bas.min(p[1]), haut.max(p[1]))
                })
            })
            .unwrap_or_default()
    }

    #[test]
    fn le_tube_descend_plus_bas_quand_la_tornade_force() {
        let mut t = Tornade {
            x: 0.0,
            y: 0.0,
            vitesse: 30.0,
            coeur: 80.0,
        };
        assert!(gerbe(&t).is_none());
        t.vitesse = 50.0;
        let faible = tube(&t, 900.0).expect("tuba");
        assert!(bornes(&faible).0 > 500.0);
        t.vitesse = 100.0;
        assert!(bornes(&tube(&t, 900.0).expect("tornade")).0 < 1.0);
        let debris = bornes(&gerbe(&t).expect("gerbe"));
        assert!(debris.0 == 0.0 && debris.1 > 100.0, "{debris:?}");
    }
}
