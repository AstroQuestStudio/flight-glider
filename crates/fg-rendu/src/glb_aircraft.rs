//! Chargeur binaire `.glb` (glTF 2.0) pour les aéronefs générés Blender CC0-1.0 (NG-22 / NG-33).
//! Extrait instantanément sans attente asynchrone les maillages lissés (`body`, `trim`, `dark`,
//! `canopy`), les transformations hiérarchiques des nœuds et les gouvernes articulées
//! (`aileronL/R`, `elevator`, `rudder`, `speedbrakeL/R`) vers le format unifié `GliderAcMeshes`.

use std::{
    collections::{HashMap, hash_map::DefaultHasher},
    hash::{Hash, Hasher},
    sync::Arc,
};

use bevy::{asset::uuid::Uuid, prelude::*};

use crate::ac3d::{
    AcMaterialKind, AcObjectNode, AcParsedCore, ControlSurfaceRole, GeoAccum, GliderAcMeshes, Zone,
    finalize_parsed_glider,
};
use crate::mobiles::{Commande, PieceBrute};

pub(crate) fn read_asset_bytes(rel: &str) -> Option<Vec<u8>> {
    let candidates = [
        std::path::PathBuf::from(rel),
        std::path::PathBuf::from("../..").join(rel),
    ];
    let path = candidates.into_iter().find(|p| p.is_file())?;
    std::fs::read(path).ok()
}

/// Textures embarquées d'un `.glb`, communes aux matériaux opaques (coque, liseré, pièces sombres). Gardées **encodées** :
/// elles ne sont décodées que si la carte graphique ne les a pas déjà.
#[derive(Debug)]
pub struct Atlas {
    /// Empreinte des images : deux chargements du même avion partagent les mêmes textures.
    cle: u64,
    couleur: Vec<u8>,
    /// R : occlusion, V : rugosité, B : métal (format glTF, canaux regroupés).
    orm: Option<Vec<u8>>,
    normales: Option<Vec<u8>>,
    /// Images décodées d'avance par [`Atlas::preparer`], retirées à leur premier emploi.
    pretes: std::sync::Mutex<[Option<Image>; 3]>,
}

/// Images des avions déjà remises au moteur : inutile de les décoder une seconde fois d'avance.
static DEJA: std::sync::Mutex<std::collections::BTreeSet<u128>> =
    std::sync::Mutex::new(std::collections::BTreeSet::new());

/// Côté au plus des cartes linéaires (ORM, normales) : leur finesse ne se voit pas au-delà.
const COTE_CARTES_MAX: u32 = 1024;

impl Atlas {
    fn lire(document: &gltf::Document, blob: &[u8]) -> Option<Self> {
        let octets = |image: gltf::Image<'_>| -> Option<Vec<u8>> {
            let gltf::image::Source::View { view, .. } = image.source() else {
                return None;
            };
            blob.get(view.offset()..view.offset() + view.length())
                .map(<[u8]>::to_vec)
        };
        let materiau = document.materials().find(|m| {
            m.alpha_mode() != gltf::material::AlphaMode::Blend
                && m.pbr_metallic_roughness().base_color_texture().is_some()
        })?;
        let pbr = materiau.pbr_metallic_roughness();
        let couleur = octets(pbr.base_color_texture()?.texture().source())?;
        let orm = pbr
            .metallic_roughness_texture()
            .and_then(|t| octets(t.texture().source()));
        let normales = materiau
            .normal_texture()
            .and_then(|t| octets(t.texture().source()));
        let mut h = DefaultHasher::new();
        (&couleur, &orm, &normales).hash(&mut h);
        Some(Self {
            cle: h.finish(),
            couleur,
            orm,
            normales,
            pretes: std::sync::Mutex::default(),
        })
    }

    fn identite(&self, rang: u8) -> u128 {
        (u128::from(self.cle) << 8) | u128::from(rang)
    }

    /// Décode une carte et la met à son format de carte graphique : de loin le plus long au chargement d'un avion.
    fn fabriquer(rang: u8, octets: &[u8]) -> Option<Image> {
        let mut rgba = image::load_from_memory(octets).ok()?.to_rgba8();
        let couleur = rang == 0;
        if !couleur && rgba.width().max(rgba.height()) > COTE_CARTES_MAX {
            rgba = image::imageops::resize(
                &rgba,
                COTE_CARTES_MAX,
                COTE_CARTES_MAX,
                image::imageops::FilterType::Triangle,
            );
        }
        let (w, h) = (rgba.width() as usize, rgba.height() as usize);
        use crate::toits_tuiles::{Carte, carte_depuis_rgba, image_depuis_rgba};
        Some(match rang {
            0 => image_depuis_rgba(w, h, rgba.as_raw(), true),
            1 => carte_depuis_rgba(w, h, rgba.as_raw(), Carte::Orm),
            _ => carte_depuis_rgba(w, h, rgba.as_raw(), Carte::Normales),
        })
    }

    /// Décode d'avance les cartes que le moteur n'a pas encore, chacune sur son fil.
    pub fn preparer(&self) {
        let cartes = [
            Some(self.couleur.as_slice()),
            self.orm.as_deref(),
            self.normales.as_deref(),
        ];
        std::thread::scope(|s| {
            for (rang, octets) in cartes.into_iter().enumerate() {
                let Some(octets) = octets else { continue };
                let connue = DEJA
                    .lock()
                    .is_ok_and(|d| d.contains(&self.identite(rang as u8)));
                if connue || self.pretes.lock().is_ok_and(|p| p[rang].is_some()) {
                    continue;
                }
                s.spawn(move || {
                    let im = Self::fabriquer(rang as u8, octets);
                    if let Ok(mut pretes) = self.pretes.lock() {
                        pretes[rang] = im;
                    }
                });
            }
        });
    }

    /// Poignée stable de l'image `rang` de cet atlas, décodée et ajoutée si elle manque.
    fn image(&self, rang: u8, octets: &[u8], images: &mut Assets<Image>) -> Option<Handle<Image>> {
        let uuid = Uuid::from_u128(self.identite(rang));
        let id = AssetId::<Image>::Uuid { uuid };
        if !images.contains(id) {
            let prete = self
                .pretes
                .lock()
                .ok()
                .and_then(|mut p| p[usize::from(rang)].take());
            let im = match prete {
                Some(im) => im,
                None => Self::fabriquer(rang, octets)?,
            };
            images.insert(id, im).ok()?;
            if let Ok(mut d) = DEJA.lock() {
                d.insert(self.identite(rang));
            }
        }
        Some(Handle::Uuid(uuid, default()))
    }
}

/// Matériaux `[coque, liseré, sombre]` habillés de l'atlas du modèle ; les originaux si le modèle n'en a pas. La couleur de
/// la coque et du liseré (la livrée) teinte l'atlas ; les pièces sombres gardent les couleurs de l'atlas.
pub fn habiller(
    atlas: Option<&Atlas>,
    images: &mut Assets<Image>,
    materials: &mut Assets<StandardMaterial>,
    originaux: [&Handle<StandardMaterial>; 3],
) -> [Handle<StandardMaterial>; 3] {
    let garder = || originaux.map(Clone::clone);
    let Some(a) = atlas else {
        return garder();
    };
    // Les cartes pas encore décodées le sont ensemble, sur plusieurs cœurs.
    a.preparer();
    let Some(couleur) = a.image(0, &a.couleur, images) else {
        return garder();
    };
    let orm = a.orm.as_deref().and_then(|o| a.image(1, o, images));
    let normales = a.normales.as_deref().and_then(|o| a.image(2, o, images));
    let mut rang = 0;
    originaux.map(|poignee| {
        let sombre = rang == 2;
        let coque = rang == 0;
        rang += 1;
        let Some(mut m) = materials.get(poignee).cloned() else {
            return poignee.clone();
        };
        m.base_color_texture = Some(couleur.clone());
        if sombre {
            m.base_color = Color::WHITE;
        }
        if let Some(orm) = &orm {
            // Les facteurs multiplient la carte : à 1, c'est elle qui décide.
            m.perceptual_roughness = 1.0;
            m.metallic = 1.0;
            m.metallic_roughness_texture = Some(orm.clone());
            m.occlusion_texture = Some(orm.clone());
        }
        m.normal_map_texture = normales.clone();
        if coque {
            // Vernis du gelcoat.
            m.clearcoat = 0.6;
            m.clearcoat_perceptual_roughness = 0.08;
        }
        materials.add(m)
    })
}

/// Les cartes de normales demandent des tangentes (un maillage sans UV utile les refuse : il garde alors son ombrage lisse).
fn avec_tangentes(mesh: &mut Mesh) {
    if let Err(e) = mesh.generate_tangents() {
        warn!("tangentes impossibles pour un maillage d'avion : {e}");
    }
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

/// Matière d'une pièce mobile : celle de la primitive prime sur le nom du nœud (le cadre d'une verrière n'est pas vitré).
fn matiere_mobile(node_name: &str, mat_name: Option<&str>, base_alpha: f32) -> AcMaterialKind {
    let m = mat_name.unwrap_or("").to_ascii_lowercase();
    if base_alpha >= 0.95 {
        if m.contains("body") {
            return AcMaterialKind::Body;
        }
        if m.contains("trim") {
            return AcMaterialKind::Trim;
        }
        if m.contains("dark") {
            return AcMaterialKind::Dark;
        }
    }
    classify_glb_material(node_name, mat_name, base_alpha)
}

fn visit_node(
    node: &gltf::Node<'_>,
    parent_tf: Mat4,
    herite: Option<ControlSurfaceRole>,
    zone_heritee: Zone,
    porteur: Option<(usize, Mat4)>,
    blob: &[u8],
    core: &mut AcParsedCore,
) -> AcObjectNode {
    let local = Mat4::from_cols_array_2d(&node.transform().matrix());
    let world = parent_tf * local;
    let node_name = node.name().unwrap_or("part").to_string();
    let mut zone = Zone::du_noeud(&node_name);
    if zone == Zone::Coque {
        zone = zone_heritee;
    }
    // Pièce mobile décrite par le fichier : elle devient une entité à part (le rôle tiré du nom ne s'applique plus).
    let commande = node.extras().as_ref().and_then(|e| {
        let json: serde_json::Value = serde_json::from_str(e.get()).ok()?;
        Commande::du_json(&json)
    });
    let porteur = match commande {
        Some(commande) => {
            let dans = porteur.map_or(Mat4::IDENTITY, |(_, m)| m);
            core.mobiles.push(PieceBrute {
                commande,
                repos: Transform::from_matrix(dans.inverse() * world),
                parent: porteur.map(|(i, _)| i),
                geos: HashMap::new(),
            });
            Some((core.mobiles.len() - 1, world))
        }
        None => porteur,
    };
    let mut role = if porteur.is_some() {
        None
    } else {
        ControlSurfaceRole::from_obj_name(&node_name).or(herite)
    };
    // Une verrière ne s'ouvre que si le fichier déclare sa charnière (sinon elle reste fondue dans le maillage fixe).
    let verriere = match node_name.as_str() {
        "canopy" => Some(ControlSurfaceRole::Canopy),
        "canopy_rear" => Some(ControlSurfaceRole::CanopyRear),
        _ => None,
    };
    if porteur.is_none()
        && let Some(v) = verriere
        && let Some(m) = crate::glb_scene::mouvement(node)
    {
        let (_, rotation, pivot) = world.to_scale_rotation_translation();
        let axe = (rotation * m.axe).normalize_or(Vec3::Z);
        core.charnieres
            .insert(v, (pivot, axe, m.course.to_radians()));
        role = Some(v);
    }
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
            // Dans le repère de la pièce mobile porteuse, sinon dans celui de l'appareil.
            let place = porteur.map_or(world, |(_, m)| m.inverse() * world);
            let positions: Vec<[f32; 3]> = pos_iter
                .map(|p| place.transform_point3(Vec3::from(p)).to_array())
                .collect();
            let normal_mat = Mat3::from_mat4(place);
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
            let kind = if porteur.is_some() {
                matiere_mobile(&node_name, mat.name(), base_alpha)
            } else {
                classify_glb_material(&node_name, mat.name(), base_alpha)
            };

            let target = if let Some((i, _)) = porteur {
                core.mobiles[i].geos.entry((kind, zone)).or_default()
            } else if let Some(r) = role {
                core.articulated.entry((r, kind, zone)).or_default()
            } else if zone == Zone::Habitacle {
                &mut core.habitacle
            } else if zone == Zone::Pilote {
                &mut core.pilotes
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
        .map(|c| visit_node(&c, world, role, zone, porteur, blob, core))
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
        charnieres: HashMap::new(),
        hierarchy: Vec::new(),
        habitacle: GeoAccum::default(),
        pilotes: GeoAccum::default(),
        mobiles: Vec::new(),
    };
    for node in scene.nodes() {
        let obj = visit_node(
            &node,
            Mat4::IDENTITY,
            None,
            Zone::Coque,
            None,
            blob,
            &mut core,
        );
        core.hierarchy.push(obj);
    }
    let mut meshes = finalize_parsed_glider(core, target_span_m, false)?;
    let atlas = Atlas::lire(&gltf.document, blob);
    if atlas.as_ref().is_some_and(|a| a.normales.is_some()) {
        avec_tangentes(&mut meshes.body);
        [
            &mut meshes.trim,
            &mut meshes.dark,
            &mut meshes.habitacle,
            &mut meshes.pilotes,
        ]
        .into_iter()
        .flatten()
        .for_each(avec_tangentes);
        meshes
            .articulated
            .iter_mut()
            .for_each(|p| avec_tangentes(&mut p.mesh));
        meshes
            .mobiles
            .iter_mut()
            .flat_map(|p| &mut p.maillages)
            .for_each(|(_, _, m)| avec_tangentes(m));
    }
    meshes.atlas = atlas.map(Arc::new);
    Some(meshes)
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

    /// Un triangle texturé (couleur, ORM, normales) rangé dans un `.glb` fait à la main.
    fn glb_texture() -> Vec<u8> {
        glb_essai(serde_json::json!({"name": "fuselage", "mesh": 0}))
    }

    /// Un `.glb` d'un seul nœud (description libre) portant le triangle texturé.
    fn glb_essai(noeud: serde_json::Value) -> Vec<u8> {
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(4, 4, image::Rgba([200, 180, 160, 255]))
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let png = png.into_inner();
        let mut bin = Vec::new();
        for f in [
            // Positions, normales, UV.
            -1.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, -1.0, //
            0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, //
            0.0, 0.0, 1.0, 0.0, 0.5, 1.0,
        ] {
            bin.extend_from_slice(&f.to_le_bytes());
        }
        bin.extend_from_slice(&png);
        bin.resize(bin.len().next_multiple_of(4), 0);
        let json = serde_json::json!({
            "asset": {"version": "2.0"},
            "scene": 0,
            "scenes": [{"nodes": [0]}],
            "nodes": [noeud],
            "meshes": [{"primitives": [{
                "attributes": {"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2}, "material": 0}]}],
            "materials": [{"name": "Mat_Body",
                "pbrMetallicRoughness": {
                    "baseColorTexture": {"index": 0}, "metallicRoughnessTexture": {"index": 0}},
                "normalTexture": {"index": 0}}],
            "textures": [{"source": 0}],
            "images": [{"bufferView": 3, "mimeType": "image/png"}],
            "buffers": [{"byteLength": bin.len()}],
            "bufferViews": [
                {"buffer": 0, "byteOffset": 0, "byteLength": 36},
                {"buffer": 0, "byteOffset": 36, "byteLength": 36},
                {"buffer": 0, "byteOffset": 72, "byteLength": 24},
                {"buffer": 0, "byteOffset": 96, "byteLength": png.len()}
            ],
            "accessors": [
                {"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
                 "min": [-1.0, 0.0, -1.0], "max": [1.0, 0.0, 0.0]},
                {"bufferView": 1, "componentType": 5126, "count": 3, "type": "VEC3"},
                {"bufferView": 2, "componentType": 5126, "count": 3, "type": "VEC2"}
            ]
        });
        let mut json = serde_json::to_vec(&json).unwrap();
        json.resize(json.len().next_multiple_of(4), b' ');
        let total = 12 + 8 + json.len() + 8 + bin.len();
        let mut glb = Vec::new();
        for v in [
            0x4654_6C67u32,
            2,
            total as u32,
            json.len() as u32,
            0x4E4F_534A,
        ] {
            glb.extend_from_slice(&v.to_le_bytes());
        }
        glb.extend_from_slice(&json);
        for v in [bin.len() as u32, 0x004E_4942] {
            glb.extend_from_slice(&v.to_le_bytes());
        }
        glb.extend_from_slice(&bin);
        glb
    }

    #[test]
    fn une_verriere_ne_s_articule_que_si_le_fichier_declare_sa_charniere() {
        let glb = glb_essai(serde_json::json!({
            "name": "canopy", "mesh": 0, "translation": [0.5, 0.2, 0.0],
            "extras": {"axe": [0.0, 0.0, 1.0], "course": 90.0}
        }));
        // Le triangle seul est une verrière : un maillage fixe est ajouté par l'appelant pour la coque.
        let gltf = gltf::Gltf::from_slice(&glb).unwrap();
        let noeud = gltf.document.nodes().next().unwrap();
        let mut core = AcParsedCore {
            body: GeoAccum::default(),
            trim: GeoAccum::default(),
            dark: GeoAccum::default(),
            canopy: GeoAccum::default(),
            articulated: HashMap::new(),
            charnieres: HashMap::new(),
            hierarchy: Vec::new(),
            habitacle: GeoAccum::default(),
            pilotes: GeoAccum::default(),
            mobiles: Vec::new(),
        };
        visit_node(
            &noeud,
            Mat4::IDENTITY,
            None,
            Zone::Coque,
            None,
            gltf.blob.as_deref().unwrap(),
            &mut core,
        );
        let (pivot, axe, course) = core.charnieres[&ControlSurfaceRole::Canopy];
        assert!(pivot.abs_diff_eq(Vec3::new(0.5, 0.2, 0.0), 1e-6));
        assert!(axe.abs_diff_eq(Vec3::Z, 1e-6));
        assert!((course - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        assert!(core.canopy.indices.is_empty() && !core.articulated.is_empty());
    }

    #[test]
    fn les_textures_embarquees_habillent_les_materiaux() {
        let m = parse_glb_aircraft(&glb_texture(), 2.0).expect("glb texturé");
        assert!(m.body.attribute(Mesh::ATTRIBUTE_TANGENT).is_some());
        let atlas = m.atlas.expect("atlas lu");
        let mut images = Assets::<Image>::default();
        let mut materials = Assets::<StandardMaterial>::default();
        let livree = materials.add(StandardMaterial {
            base_color: Color::srgb(0.9, 0.1, 0.1),
            ..default()
        });
        let [coque, lisere, sombre] = habiller(
            Some(&atlas),
            &mut images,
            &mut materials,
            [&livree, &livree, &livree],
        );
        for h in [&coque, &lisere, &sombre] {
            let m = materials.get(h).unwrap();
            assert!(m.base_color_texture.is_some() && m.normal_map_texture.is_some());
            assert!(m.metallic_roughness_texture.is_some());
        }
        // La livrée teinte la coque ; les pièces sombres gardent les couleurs de l'atlas.
        assert_eq!(materials.get(&sombre).unwrap().base_color, Color::WHITE);
        assert_ne!(materials.get(&coque).unwrap().base_color, Color::WHITE);
        // Un second habillage réutilise les mêmes images.
        let n = images.len();
        habiller(
            Some(&atlas),
            &mut images,
            &mut materials,
            [&livree, &livree, &livree],
        );
        assert_eq!(images.len(), n);
        // Sans atlas, les matériaux d'origine sont rendus tels quels.
        let [a, ..] = habiller(
            None,
            &mut images,
            &mut materials,
            [&livree, &livree, &livree],
        );
        assert_eq!(a, livree);
    }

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
            assert!(m.a_une_verriere(), "verrière attendue pour {kind:?}");
            // Les nouveaux fichiers apportent leur charnière, leur garniture et leur pilote.
            assert!(
                m.mobiles
                    .iter()
                    .any(|p| p.commande.canal == crate::mobiles::Canal::Verriere)
            );
            assert!(m.habitacle.is_some() && m.pilotes.is_some());
            assert!(
                m.mobiles.len() >= 6,
                "gouvernes attendues pour {:?}, reçu {}",
                kind,
                m.mobiles.len()
            );
        }
        let discus = load_glb_aircraft("assets/models/planeurs/discus2c.glb", 18.0)
            .expect("discus2c.glb manquant");
        assert!(crate::ac3d::mesh_vertex_count(&discus.body) > 100);
        assert!(discus.mobiles.len() >= 6);

        let tug = crate::ac3d::load_towplane_ac(fg_sim::fg_vol::tug::TugKind::Commodore180)
            .expect("dr400_180r.glb manquant");
        assert!(crate::ac3d::mesh_vertex_count(&tug.body) > 100);
        assert!(tug.canopy.is_some());
    }
}
