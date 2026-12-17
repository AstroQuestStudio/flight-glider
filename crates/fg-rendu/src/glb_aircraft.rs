//! Chargeur binaire `.glb` (glTF 2.0) pour les aéronefs générés Blender CC0-1.0 (NG-22 / NG-33).
//! Extrait instantanément sans attente asynchrone les maillages lissés (`body`, `trim`, `dark`,
//! `canopy`), les transformations hiérarchiques des nœuds et les gouvernes articulées
//! (`aileronL/R`, `elevator`, `rudder`, `speedbrakeL/R`) vers le format unifié `GliderAcMeshes`.

use std::collections::HashMap;

use bevy::prelude::*;

use crate::ac3d::{
    AcMaterialKind, AcObjectNode, AcParsedCore, ControlSurfaceRole, GeoAccum, GliderAcMeshes,
    finalize_parsed_glider,
};

fn read_asset_bytes(rel: &str) -> Option<Vec<u8>> {
    let candidates = [
        std::path::PathBuf::from(rel),
        std::path::PathBuf::from("../..").join(rel),
    ];
    let path = candidates.into_iter().find(|p| p.is_file())?;
    std::fs::read(path).ok()
}

fn classify_glb_material(
    node_name: &str,
    mat_name: Option<&str>,
    base_alpha: f32,
) -> AcMaterialKind {
    let m = mat_name.unwrap_or("").to_ascii_lowercase();
    let n = node_name.to_ascii_lowercase();
    if base_alpha < 0.95 || m.contains("canopy") || n.contains("canopy") || m.contains("glass") {
        AcMaterialKind::Canopy
    } else if m.contains("trim") || n.contains("trim") || n.contains("spinner") {
        AcMaterialKind::Trim
    } else if m.contains("dark")
        || n.contains("wheel")
        || n.contains("cockpit_tub")
        || n.contains("tow_hook")
    {
        AcMaterialKind::Dark
    } else {
        AcMaterialKind::Body
    }
}

fn visit_node(
    node: &gltf::Node<'_>,
    parent_tf: Mat4,
    blob: &[u8],
    core: &mut AcParsedCore,
) -> AcObjectNode {
    let local = Mat4::from_cols_array_2d(&node.transform().matrix());
    let world = parent_tf * local;
    let node_name = node.name().unwrap_or("part").to_string();
    let role = ControlSurfaceRole::from_obj_name(&node_name);
    let mut vertex_count = 0usize;
    let mut triangle_count = 0usize;

    if let Some(mesh) = node.mesh() {
        for prim in mesh.primitives() {
            if prim.mode() != gltf::mesh::Mode::Triangles {
                continue;
            }
            let reader = prim.reader(|b| (b.index() == 0).then_some(blob));
            let Some(pos_iter) = reader.read_positions() else {
                continue;
            };
            let positions: Vec<[f32; 3]> = pos_iter
                .map(|p| world.transform_point3(Vec3::from(p)).to_array())
                .collect();
            let normal_mat = Mat3::from_mat4(world);
            let normals: Vec<[f32; 3]> = match reader.read_normals() {
                Some(ns) => ns
                    .map(|n| {
                        (normal_mat * Vec3::from(n))
                            .normalize_or(Vec3::Y)
                            .to_array()
                    })
                    .collect(),
                None => vec![[0.0, 1.0, 0.0]; positions.len()],
            };
            let uvs: Vec<[f32; 2]> = match reader.read_tex_coords(0) {
                Some(t) => t.into_f32().collect(),
                None => vec![[0.0, 0.0]; positions.len()],
            };
            let indices: Vec<u32> = match reader.read_indices() {
                Some(idx) => idx.into_u32().collect(),
                None => (0..positions.len() as u32).collect(),
            };

            vertex_count += positions.len();
            triangle_count += indices.len() / 3;

            let mat = prim.material();
            let base_alpha = mat.pbr_metallic_roughness().base_color_factor()[3];
            let kind = classify_glb_material(&node_name, mat.name(), base_alpha);

            let target = if let Some(r) = role {
                core.articulated.entry((r, kind)).or_default()
            } else {
                match kind {
                    AcMaterialKind::Body => &mut core.body,
                    AcMaterialKind::Trim => &mut core.trim,
                    AcMaterialKind::Dark => &mut core.dark,
                    AcMaterialKind::Canopy => &mut core.canopy,
                }
            };
            target.push_indexed_mesh(&positions, &normals, &uvs, &indices);
        }
    }

    let children: Vec<AcObjectNode> = node
        .children()
        .map(|c| visit_node(&c, world, blob, core))
        .collect();

    let (_, _, world_origin) = world.to_scale_rotation_translation();
    AcObjectNode {
        name: node_name,
        object_type: "poly".into(),
        world_origin,
        vertex_count,
        triangle_count,
        children,
    }
}

/// Charge un fichier `.glb` et extrait ses sous-maillages PBR + gouvernes articulées.
pub fn parse_glb_aircraft(bytes: &[u8], target_span_m: f32) -> Option<GliderAcMeshes> {
    let gltf = gltf::Gltf::from_slice(bytes).ok()?;
    let blob = gltf.blob.as_deref()?;
    let scene = gltf
        .document
        .default_scene()
        .or_else(|| gltf.document.scenes().next())?;
    let mut core = AcParsedCore {
        body: GeoAccum::default(),
        trim: GeoAccum::default(),
        dark: GeoAccum::default(),
        canopy: GeoAccum::default(),
        articulated: HashMap::new(),
        hierarchy: Vec::new(),
    };
    for node in scene.nodes() {
        let obj = visit_node(&node, Mat4::IDENTITY, blob, &mut core);
        core.hierarchy.push(obj);
    }
    finalize_parsed_glider(core, target_span_m, false)
}

/// Lit et parse un fichier `.glb` depuis le dépôt d'assets (`assets/models/...`).
pub fn load_glb_aircraft(rel_path: &str, target_span_m: f32) -> Option<GliderAcMeshes> {
    let bytes = read_asset_bytes(rel_path)?;
    parse_glb_aircraft(&bytes, target_span_m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu_data::GliderKind;

    #[test]
    fn ng22_charge_flotte_glb_blender_et_gouvernes() {
        for (kind, expected_span) in [
            (GliderKind::Dg101g, 15.0),
            (GliderKind::Asw20, 15.0),
            (GliderKind::Ash31Mi, 21.0),
        ] {
            let m = crate::ac3d::load_glider_ac(kind)
                .unwrap_or_else(|| panic!("échec chargement GLB pour {:?}", kind));
            assert!((m.wingspan_m - expected_span).abs() < 0.01);
            assert!(crate::ac3d::mesh_vertex_count(&m.body) > 100);
            assert!(m.canopy.is_some());
            assert!(
                m.articulated.len() >= 6,
                "gouvernes attendues pour {:?}, reçu {}",
                kind,
                m.articulated.len()
            );
        }
        let discus = load_glb_aircraft("assets/models/planeurs/discus2c.glb", 18.0)
            .expect("discus2c.glb manquant");
        assert!(crate::ac3d::mesh_vertex_count(&discus.body) > 100);
        assert!(discus.articulated.len() >= 6);

        let tug = crate::ac3d::load_towplane_ac(fg_sim::fg_vol::tug::TugKind::Commodore180)
            .expect("dr400_180r.glb manquant");
        assert!(crate::ac3d::mesh_vertex_count(&tug.body) > 100);
        assert!(tug.canopy.is_some());
    }
}
