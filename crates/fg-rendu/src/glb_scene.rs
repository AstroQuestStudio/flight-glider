//! Lecture d'un `.glb` en gardant sa hiérarchie, ses matériaux et ses textures : c'est le chemin des cockpits, vus de près et
//! dont les commandes bougent. (Les planeurs vus de l'extérieur passent par `glb_aircraft`, qui fusionne pour aller vite.)

use std::collections::HashMap;

use bevy::{
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::Face,
};

/// Mouvement déclaré sur un nœud (propriétés `axe`, `course`, `mouvement` du fichier).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mouvement {
    /// Axe de rotation ou direction de course, dans le repère du nœud.
    pub axe: Vec3,
    /// Degrés pour une rotation, mètres pour une translation.
    pub course: f32,
    pub translation: bool,
}

pub fn mouvement(node: &gltf::Node<'_>) -> Option<Mouvement> {
    lire_mouvement(node.extras().as_ref()?.get())
}

fn lire_mouvement(json: &str) -> Option<Mouvement> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let axe = v.get("axe")?.as_array()?;
    let c = |i: usize| axe.get(i).and_then(serde_json::Value::as_f64);
    let axe = Vec3::new(c(0)? as f32, c(1)? as f32, c(2)? as f32).try_normalize()?;
    Some(Mouvement {
        axe,
        course: v
            .get("course")
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(0.0) as f32,
        translation: v.get("mouvement").and_then(serde_json::Value::as_str) == Some("translation"),
    })
}

pub struct Noeud {
    pub nom: String,
    pub transform: Transform,
    pub mouvement: Option<Mouvement>,
    /// Maillages et rang du matériau dans [`Modele::materiaux`].
    pub maillages: Vec<(Mesh, usize)>,
    pub enfants: Vec<Noeud>,
}

pub struct Modele {
    pub noeuds: Vec<Noeud>,
    pub materiaux: Vec<StandardMaterial>,
}

impl Modele {
    /// Position d'un nœud dans le repère du modèle.
    pub fn position(&self, nom: &str) -> Option<Vec3> {
        fn chercher(noeuds: &[Noeud], parent: Transform, nom: &str) -> Option<Vec3> {
            noeuds.iter().find_map(|n| {
                let t = parent * n.transform;
                if n.nom == nom {
                    Some(t.translation)
                } else {
                    chercher(&n.enfants, t, nom)
                }
            })
        }
        chercher(&self.noeuds, Transform::IDENTITY, nom)
    }
}

/// Images décodées une seule fois par fichier : (rang, sRGB) → poignée.
struct Textures<'a> {
    blob: &'a [u8],
    faites: HashMap<(usize, bool), Option<Handle<Image>>>,
}

impl Textures<'_> {
    fn image(
        &mut self,
        texture: gltf::Texture<'_>,
        srgb: bool,
        images: &mut Assets<Image>,
    ) -> Option<Handle<Image>> {
        let source = texture.source();
        let blob = self.blob;
        self.faites
            .entry((source.index(), srgb))
            .or_insert_with(|| {
                let gltf::image::Source::View { view, .. } = source.source() else {
                    return None;
                };
                let octets = blob.get(view.offset()..view.offset() + view.length())?;
                let rgba = image::load_from_memory(octets).ok()?.to_rgba8();
                let (w, h) = (rgba.width() as usize, rgba.height() as usize);
                Some(images.add(crate::toits_tuiles::image_depuis_rgba(
                    w,
                    h,
                    rgba.as_raw(),
                    srgb,
                )))
            })
            .clone()
    }
}

fn materiau(
    m: &gltf::Material<'_>,
    t: &mut Textures,
    images: &mut Assets<Image>,
) -> StandardMaterial {
    let pbr = m.pbr_metallic_roughness();
    let [r, g, b, a] = pbr.base_color_factor();
    let [er, eg, eb] = m.emissive_factor();
    let orm = pbr
        .metallic_roughness_texture()
        .and_then(|i| t.image(i.texture(), false, images));
    StandardMaterial {
        base_color: Color::linear_rgba(r, g, b, a),
        base_color_texture: pbr
            .base_color_texture()
            .and_then(|i| t.image(i.texture(), true, images)),
        metallic: pbr.metallic_factor(),
        perceptual_roughness: pbr.roughness_factor(),
        metallic_roughness_texture: orm.clone(),
        occlusion_texture: m.occlusion_texture().and(orm),
        normal_map_texture: m
            .normal_texture()
            .and_then(|i| t.image(i.texture(), false, images)),
        emissive: LinearRgba::rgb(er, eg, eb),
        emissive_texture: m
            .emissive_texture()
            .and_then(|i| t.image(i.texture(), true, images)),
        alpha_mode: if m.alpha_mode() == gltf::material::AlphaMode::Blend {
            AlphaMode::Blend
        } else {
            AlphaMode::Opaque
        },
        double_sided: m.double_sided(),
        cull_mode: (!m.double_sided()).then_some(Face::Back),
        ..default()
    }
}

fn noeud(n: &gltf::Node<'_>, blob: &[u8], sans_matiere: usize, avec_relief: &[bool]) -> Noeud {
    let (translation, rotation, scale) = n.transform().decomposed();
    let maillages = n
        .mesh()
        .into_iter()
        .flat_map(|m| m.primitives())
        .filter(|p| p.mode() == gltf::mesh::Mode::Triangles)
        .filter_map(|p| {
            let lecteur = p.reader(|b| (b.index() == 0).then_some(blob));
            let positions: Vec<[f32; 3]> = lecteur.read_positions()?.collect();
            let normales: Vec<[f32; 3]> = lecteur.read_normals()?.collect();
            let uvs: Vec<[f32; 2]> = lecteur.read_tex_coords(0).map_or_else(
                || vec![[0.0, 0.0]; positions.len()],
                |u| u.into_f32().collect(),
            );
            let indices: Vec<u32> = lecteur.read_indices().map_or_else(
                || (0..positions.len() as u32).collect(),
                |i| i.into_u32().collect(),
            );
            let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, default());
            mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
            mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normales);
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
            mesh.insert_indices(Indices::U32(indices));
            let rang = p.material().index().unwrap_or(sans_matiere);
            if avec_relief.get(rang) == Some(&true)
                && let Err(e) = mesh.generate_tangents()
            {
                warn!("tangentes impossibles dans un cockpit : {e}");
            }
            Some((mesh, rang))
        })
        .collect();
    Noeud {
        nom: n.name().unwrap_or("piece").to_string(),
        transform: Transform {
            translation: translation.into(),
            rotation: Quat::from_array(rotation),
            scale: scale.into(),
        },
        mouvement: mouvement(n),
        maillages,
        enfants: n
            .children()
            .map(|c| noeud(&c, blob, sans_matiere, avec_relief))
            .collect(),
    }
}

pub fn lire(octets: &[u8], images: &mut Assets<Image>) -> Option<Modele> {
    let gltf = gltf::Gltf::from_slice(octets).ok()?;
    let blob = gltf.blob.as_deref()?;
    let scene = gltf
        .document
        .default_scene()
        .or_else(|| gltf.document.scenes().next())?;
    let mut textures = Textures {
        blob,
        faites: HashMap::new(),
    };
    let mut materiaux: Vec<StandardMaterial> = gltf
        .document
        .materials()
        .map(|m| materiau(&m, &mut textures, images))
        .collect();
    let avec_relief: Vec<bool> = materiaux
        .iter()
        .map(|m| m.normal_map_texture.is_some())
        .collect();
    // Dernier rang : matériau des primitives qui n'en déclarent pas.
    let sans_matiere = materiaux.len();
    materiaux.push(StandardMaterial::default());
    Some(Modele {
        noeuds: scene
            .nodes()
            .map(|n| noeud(&n, blob, sans_matiere, &avec_relief))
            .collect(),
        materiaux,
    })
}

/// Pièce animée d'un cockpit : sa pose au repos et son mouvement.
#[derive(Component)]
pub struct Commande {
    pub nom: String,
    pub repos: Transform,
    pub mouvement: Mouvement,
}

impl Commande {
    /// Pose pour une fraction de la course (−1 à 1).
    pub fn pose(&self, fraction: f32) -> Transform {
        let mut t = self.repos;
        let x = fraction * self.mouvement.course;
        if self.mouvement.translation {
            t.translation += t.rotation * self.mouvement.axe * x;
        } else {
            t.rotation *= Quat::from_axis_angle(self.mouvement.axe, x.to_radians());
        }
        t
    }
}

/// Fait naître le modèle sous `parent`.
pub fn faire_naitre(
    commands: &mut Commands,
    parent: Entity,
    modele: Modele,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let poignees: Vec<_> = modele
        .materiaux
        .into_iter()
        .map(|m| materials.add(m))
        .collect();
    let mut file: Vec<(Entity, Noeud)> = modele.noeuds.into_iter().map(|n| (parent, n)).collect();
    while let Some((pere, n)) = file.pop() {
        let e = commands
            .spawn((n.transform, Visibility::default(), ChildOf(pere)))
            .id();
        if let Some(mouvement) = n.mouvement {
            commands.entity(e).insert(Commande {
                nom: n.nom,
                repos: n.transform,
                mouvement,
            });
        }
        for (mesh, rang) in n.maillages {
            commands.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(poignees[rang].clone()),
                ChildOf(e),
            ));
        }
        file.extend(n.enfants.into_iter().map(|c| (e, c)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_mouvement_se_lit_dans_les_proprietes_du_noeud() {
        let m = lire_mouvement(r#"{"axe":[0,0,2],"course":0.12,"mouvement":"translation"}"#)
            .expect("mouvement");
        assert_eq!((m.axe, m.translation), (Vec3::Z, true));
        assert!(lire_mouvement(r#"{"axe":[0,0,0]}"#).is_none());
        assert!(lire_mouvement("{}").is_none());
    }

    #[test]
    fn une_commande_suit_sa_course() {
        let c = |translation| Commande {
            nom: "x".into(),
            repos: Transform::from_xyz(1.0, 0.0, 0.0),
            mouvement: Mouvement {
                axe: Vec3::Z,
                course: if translation { 0.2 } else { 90.0 },
                translation,
            },
        };
        assert!(
            c(true)
                .pose(0.5)
                .translation
                .abs_diff_eq(Vec3::new(1.0, 0.0, 0.1), 1e-6)
        );
        let r = c(false).pose(1.0).rotation * Vec3::X;
        assert!(r.abs_diff_eq(Vec3::Y, 1e-5), "{r}");
    }
}
