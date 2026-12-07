//! Parseur AC3D (`.ac`, format ASCII `AC3Db`) pour charger de vrais maillages 3D de planeurs open-source
//! (FlightGear / GPLv2+ : `dg101g.ac`, `asw20.ac`, `ask21.ac`).
//!
//! Transforme automatiquement le repère AC3D/FlightGear (`-X` avant, `+Y` haut, `±Z` envergure) vers le repère
//! Bevy (`-Z` avant, `+Y` haut, `+X` droite) avec un déterminant `+1` préservant l'orientation des faces, centre
//! l'avion autour de son CG approximatif, met à l'échelle selon l'envergure cible et sépare les sous-maillages
//! (`body`, `trim`, `dark`, `canopy`) pour appliquer la livrée et la verrière PBR.

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, VertexAttributeValues},
    prelude::*,
    render::render_resource::PrimitiveTopology,
};

use crate::menu_data::GliderKind;

/// Matériau déclaré en tête d'un fichier `.ac`.
#[derive(Debug, Clone)]
pub struct AcMaterial {
    pub name: String,
    pub rgb: [f32; 3],
    pub trans: f32,
}

impl Default for AcMaterial {
    fn default() -> Self {
        Self {
            name: "DefaultWhite".to_string(),
            rgb: [0.92, 0.92, 0.92],
            trans: 0.0,
        }
    }
}

/// Catégorie visuelle d'une surface dans le planeur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Bucket {
    /// Fuselage et ailes blancs principaux (reçoit la couleur de livrée).
    Body,
    /// Bandes de couleur / saumons / accents.
    Trim,
    /// Intérieur cockpit, train, pneus, métal sombre.
    Dark,
    /// Verrière transparente.
    Canopy,
}

#[derive(Default)]
struct GeoAccum {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

impl GeoAccum {
    fn push_triangle(
        &mut self,
        p0: [f32; 3],
        p1: [f32; 3],
        p2: [f32; 3],
        uv0: [f32; 2],
        uv1: [f32; 2],
        uv2: [f32; 2],
    ) {
        let e1 = Vec3::from(p1) - Vec3::from(p0);
        let e2 = Vec3::from(p2) - Vec3::from(p0);
        let cross = e1.cross(e2);
        if cross.length_squared() < 1e-12 {
            return;
        }
        let n = cross.normalize().to_array();
        let base = self.positions.len() as u32;
        self.positions.extend_from_slice(&[p0, p1, p2]);
        self.normals.extend_from_slice(&[n, n, n]);
        self.uvs.extend_from_slice(&[uv0, uv1, uv2]);
        self.indices.extend_from_slice(&[base, base + 1, base + 2]);
    }

    fn into_mesh(self) -> Option<Mesh> {
        if self.indices.is_empty() {
            return None;
        }
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs);
        mesh.insert_indices(Indices::U32(self.indices));
        Some(mesh)
    }
}

/// Maillages 3D extraits d'un fichier `.ac` et prêts à être instanciés dans Bevy.
pub struct GliderAcMeshes {
    /// Coque / fuselage / ailes principales (reçoit la couleur de livrée).
    pub body: Mesh,
    /// Bandes et accents colorés éventuels.
    pub trim: Option<Mesh>,
    /// Pièces sombres : cockpit, train d'atterrissage, pneus.
    pub dark: Option<Mesh>,
    /// Verrière transparente.
    pub canopy: Option<Mesh>,
    /// Envergure réelle après normalisation (m).
    pub wingspan_m: f32,
}

/// Chemin relatif du fichier `.ac` uniquement si un vrai maillage correspondant au type exact existe.
/// NG-03 : aucun remplacement silencieux (`ASH31 != ASW20`, `DG500 != DG101G`).
pub fn glider_ac_path(kind: GliderKind) -> Option<&'static str> {
    match kind {
        GliderKind::Ask21 => Some("assets/models/planeurs/ask21.ac"),
        GliderKind::Dg101g => Some("assets/models/planeurs/dg101g.ac"),
        GliderKind::Asw20 => Some("assets/models/planeurs/asw20.ac"),
        GliderKind::Ash31Mi => None,
    }
}

/// Envergure cible (m) pour mettre le maillage `.ac` à la vraie cote du planeur choisi.
pub fn target_wingspan_m(kind: GliderKind) -> f32 {
    match kind {
        GliderKind::Ask21 => 17.0,
        GliderKind::Dg101g => 15.0,
        GliderKind::Asw20 => 15.0,
        GliderKind::Ash31Mi => 21.0,
    }
}

/// Charge le modèle `.ac` du planeur sélectionné uniquement s'il correspond au type exact.
pub fn load_glider_ac(kind: GliderKind) -> Option<GliderAcMeshes> {
    let path = glider_ac_path(kind)?;
    let src = read_asset_text(path)?;
    parse_ac3d_glider(&src, target_wingspan_m(kind))
}

/// Chemin du maillage `.ac` du remorqueur uniquement si un modèle exact correspond (WT9 Dynamic uniquement).
pub fn towplane_ac_path(kind: fg_sim::fg_vol::tug::TugKind) -> Option<&'static str> {
    match kind {
        fg_sim::fg_vol::tug::TugKind::Wt9Dynamic => {
            Some("assets/models/remorqueur/wt9_dynamic.ac")
        }
        _ => None,
    }
}

/// Charge le maillage `.ac` du remorqueur uniquement si son type réel est disponible (`wt9_dynamic.ac` pour WT-9).
pub fn load_towplane_ac(kind: fg_sim::fg_vol::tug::TugKind) -> Option<GliderAcMeshes> {
    let path = towplane_ac_path(kind)?;
    let src = read_asset_text(path)?;
    parse_ac3d_glider(&src, 9.0)
}

/// Charge un maillage `.ac` brut sans mise à l'échelle ni recentrage (cockpit, cadrans, fil de laine),
/// converti du repère FlightGear (`-X` avant, `+Y` haut, `±Z` envergure) vers Bevy (`-Z` avant, `+Y` haut, `+X` droite).
pub fn load_ac_raw(rel_path: &str) -> Option<GliderAcMeshes> {
    let src = read_asset_text(rel_path)?;
    parse_ac3d_raw(&src)
}

fn read_asset_text(rel: &str) -> Option<String> {
    let candidates = [
        std::path::PathBuf::from(rel),
        std::path::PathBuf::from("../..").join(rel),
    ];
    let path = candidates.into_iter().find(|p| p.is_file())?;
    std::fs::read_to_string(path).ok()
}

/// Applique une flexion parabolique réaliste des ailes (`load_factor - 1`) sur les sommets d'un maillage `.ac`.
pub fn apply_wing_flex(mesh: &mut Mesh, base_positions: &[[f32; 3]], half_span: f32, flex_m: f32) {
    let inv_span = 1.0 / half_span.max(1.0);
    if let Some(VertexAttributeValues::Float32x3(pts)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
    {
        for (dst, src) in pts.iter_mut().zip(base_positions.iter()) {
            let x_abs = src[0].abs();
            // Ne fléchir que la voilure (au-delà de 0,45 m du plan de symétrie fuselage).
            let t = ((x_abs - 0.45) * inv_span).clamp(0.0, 1.0);
            *dst = [src[0], src[1] + flex_m * t * t, src[2]];
        }
    }
}

fn classify_bucket(obj_name: &str, mat: &AcMaterial) -> Bucket {
    let name_l = obj_name.to_ascii_lowercase();
    let mat_l = mat.name.to_ascii_lowercase();
    if mat.trans > 0.05
        || name_l.contains("canopy")
        || name_l.contains("glass")
        || name_l.contains("verriere")
        || mat_l.contains("glass")
        || mat_l.contains("tr-")
        || mat_l.contains("trans")
    {
        return Bucket::Canopy;
    }

    let lum = 0.2126 * mat.rgb[0] + 0.7152 * mat.rgb[1] + 0.0722 * mat.rgb[2];
    let max_c = mat.rgb[0].max(mat.rgb[1]).max(mat.rgb[2]);
    let min_c = mat.rgb[0].min(mat.rgb[1]).min(mat.rgb[2]);
    let chroma = max_c - min_c;

    if lum < 0.48
        || name_l.contains("wheel")
        || name_l.contains("tyre")
        || name_l.contains("tire")
        || name_l.contains("cockpit")
        || name_l.contains("panel")
        || name_l.contains("seat")
        || name_l.contains("pilot")
        || mat_l.contains("black")
        || mat_l.contains("dark")
        || mat_l.contains("tyre")
    {
        return Bucket::Dark;
    }

    if chroma > 0.22 {
        return Bucket::Trim;
    }

    Bucket::Body
}

fn parse_quoted_or_token(rest: &str) -> String {
    let trimmed = rest.trim();
    if let Some(stripped) = trimmed.strip_prefix('"') {
        if let Some(end) = stripped.find('"') {
            return stripped[..end].to_string();
        }
    }
    trimmed.split_whitespace().next().unwrap_or("").to_string()
}

fn parse_material_line(line: &str) -> Option<AcMaterial> {
    // MATERIAL "name" rgb R G B amb ... emis ... spec ... shi ... trans T
    let after_kw = line.strip_prefix("MATERIAL")?.trim();
    let name = parse_quoted_or_token(after_kw);
    let tokens: Vec<&str> = after_kw.split_whitespace().collect();
    let mut rgb = [0.92, 0.92, 0.92];
    let mut trans = 0.0;
    let mut i = 0;
    while i < tokens.len() {
        match tokens[i] {
            "rgb" if i + 3 < tokens.len() => {
                rgb[0] = tokens[i + 1].parse().unwrap_or(0.92);
                rgb[1] = tokens[i + 2].parse().unwrap_or(0.92);
                rgb[2] = tokens[i + 3].parse().unwrap_or(0.92);
                i += 4;
            }
            "trans" if i + 1 < tokens.len() => {
                trans = tokens[i + 1].parse().unwrap_or(0.0);
                i += 2;
            }
            _ => i += 1,
        }
    }
    Some(AcMaterial { name, rgb, trans })
}

#[derive(Clone, Copy)]
struct NodeTransform {
    rot: Mat3,
    loc: Vec3,
}

impl Default for NodeTransform {
    fn default() -> Self {
        Self {
            rot: Mat3::IDENTITY,
            loc: Vec3::ZERO,
        }
    }
}

impl NodeTransform {
    fn mul_point(&self, p: Vec3) -> Vec3 {
        self.rot * p + self.loc
    }

    fn combine(&self, child: &Self) -> Self {
        Self {
            rot: self.rot * child.rot,
            loc: self.rot * child.loc + self.loc,
        }
    }
}

struct ObjectFrame {
    name: String,
    world_xf: NodeTransform,
    local_xf: NodeTransform,
    verts: Vec<Vec3>,
    remaining_kids: usize,
}

/// Parse un texte AC3D complet et retourne les sous-maillages normalisés pour Bevy.
pub fn parse_ac3d_glider(src: &str, target_span_m: f32) -> Option<GliderAcMeshes> {
    let mut lines = src.lines().peekable();
    let header = lines.next()?.trim();
    if !header.starts_with("AC3D") {
        return None;
    }

    let mut materials: Vec<AcMaterial> = Vec::new();
    let mut stack: Vec<ObjectFrame> = Vec::new();

    let mut body = GeoAccum::default();
    let mut trim = GeoAccum::default();
    let mut dark = GeoAccum::default();
    let mut canopy = GeoAccum::default();

    while let Some(raw_line) = lines.next() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with("MATERIAL ") {
            if let Some(m) = parse_material_line(line) {
                materials.push(m);
            }
            continue;
        }
        if line.starts_with("OBJECT ") {
            let parent_xf = stack.last().map(|f| f.world_xf).unwrap_or_default();
            stack.push(ObjectFrame {
                name: String::new(),
                world_xf: parent_xf,
                local_xf: NodeTransform::default(),
                verts: Vec::new(),
                remaining_kids: 0,
            });
            continue;
        }

        let Some(frame) = stack.last_mut() else {
            continue;
        };

        if let Some(rest) = line.strip_prefix("name ") {
            frame.name = parse_quoted_or_token(rest);
        } else if let Some(rest) = line.strip_prefix("loc ") {
            let nums: Vec<f32> = rest
                .split_whitespace()
                .filter_map(|t| t.parse::<f32>().ok())
                .collect();
            if nums.len() >= 3 {
                frame.local_xf.loc = Vec3::new(nums[0], nums[1], nums[2]);
                let parent_xf = if stack.len() >= 2 {
                    stack[stack.len() - 2].world_xf
                } else {
                    NodeTransform::default()
                };
                stack.last_mut().unwrap().world_xf = parent_xf.combine(&stack.last().unwrap().local_xf);
            }
        } else if let Some(rest) = line.strip_prefix("rot ") {
            let nums: Vec<f32> = rest
                .split_whitespace()
                .filter_map(|t| t.parse::<f32>().ok())
                .collect();
            if nums.len() >= 9 {
                frame.local_xf.rot = Mat3::from_cols_array(&[
                    nums[0], nums[3], nums[6], nums[1], nums[4], nums[7], nums[2], nums[5], nums[8],
                ]);
                let parent_xf = if stack.len() >= 2 {
                    stack[stack.len() - 2].world_xf
                } else {
                    NodeTransform::default()
                };
                stack.last_mut().unwrap().world_xf = parent_xf.combine(&stack.last().unwrap().local_xf);
            }
        } else if let Some(rest) = line.strip_prefix("numvert ") {
            let count: usize = rest.trim().parse().unwrap_or(0);
            frame.verts.reserve(count);
            for _ in 0..count {
                if let Some(vl) = lines.next() {
                    let nums: Vec<f32> = vl
                        .split_whitespace()
                        .filter_map(|t| t.parse::<f32>().ok())
                        .collect();
                    if nums.len() >= 3 {
                        let local = Vec3::new(nums[0], nums[1], nums[2]);
                        let world = frame.world_xf.mul_point(local);
                        // Repère AC3D (-X avant, +Y haut, ±Z envergure) -> Bevy (-Z avant, +Y haut, +X droite)
                        frame.verts.push(Vec3::new(-world.z, world.y, world.x));
                    } else {
                        frame.verts.push(Vec3::ZERO);
                    }
                }
            }
        } else if let Some(rest) = line.strip_prefix("numsurf ") {
            let count: usize = rest.trim().parse().unwrap_or(0);
            let obj_name = frame.name.clone();
            let verts = &frame.verts;
            for _ in 0..count {
                let mut surf_flags: u32 = 0;
                let mut mat_idx: usize = 0;
                let mut refs_count: usize = 0;
                while let Some(sl) = lines.next() {
                    let st = sl.trim();
                    if let Some(r) = st.strip_prefix("SURF ") {
                        let hex = r.trim().trim_start_matches("0x").trim_start_matches("0X");
                        surf_flags = u32::from_str_radix(hex, 16).unwrap_or(0);
                    } else if let Some(r) = st.strip_prefix("mat ") {
                        mat_idx = r.trim().parse().unwrap_or(0);
                    } else if let Some(r) = st.strip_prefix("refs ") {
                        refs_count = r.trim().parse().unwrap_or(0);
                        break;
                    }
                }
                let mut poly: Vec<(usize, [f32; 2])> = Vec::with_capacity(refs_count);
                for _ in 0..refs_count {
                    if let Some(rl) = lines.next() {
                        let mut parts = rl.split_whitespace();
                        let idx = parts.next().and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
                        let u = parts.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                        let v = parts.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                        poly.push((idx, [u, v]));
                    }
                }
                // Ignorer les lignes/polylignes (surf_flags & 0x0F != 0 -> 1 = closed line, 2 = line)
                if (surf_flags & 0x0F) != 0 || poly.len() < 3 {
                    continue;
                }
                let mat = materials.get(mat_idx).cloned().unwrap_or_default();
                let target = match classify_bucket(&obj_name, &mat) {
                    Bucket::Body => &mut body,
                    Bucket::Trim => &mut trim,
                    Bucket::Dark => &mut dark,
                    Bucket::Canopy => &mut canopy,
                };
                for i in 1..(poly.len() - 1) {
                    let (i0, uv0) = poly[0];
                    let (i1, uv1) = poly[i];
                    let (i2, uv2) = poly[i + 1];
                    if let (Some(&p0), Some(&p1), Some(&p2)) =
                        (verts.get(i0), verts.get(i1), verts.get(i2))
                    {
                        target.push_triangle(
                            p0.to_array(),
                            p1.to_array(),
                            p2.to_array(),
                            uv0,
                            uv1,
                            uv2,
                        );
                    }
                }
            }
        } else if let Some(rest) = line.strip_prefix("kids ") {
            let kids: usize = rest.trim().parse().unwrap_or(0);
            frame.remaining_kids = kids;
            while let Some(top) = stack.last() {
                if top.remaining_kids == 0 {
                    stack.pop();
                    if let Some(parent) = stack.last_mut() {
                        parent.remaining_kids = parent.remaining_kids.saturating_sub(1);
                    }
                } else {
                    break;
                }
            }
        }
    }

    if body.positions.is_empty() {
        return None;
    }

    // Calculer la boîte englobante globale pour centrer et mettre à l'échelle selon l'envergure cible.
    let mut min_v = Vec3::splat(f32::MAX);
    let mut max_v = Vec3::splat(f32::MIN);
    for acc in [&body, &trim, &dark, &canopy] {
        for p in &acc.positions {
            let v = Vec3::from(*p);
            min_v = min_v.min(v);
            max_v = max_v.max(v);
        }
    }
    let raw_span = (max_v.x - min_v.x).max(0.1);
    let scale = target_span_m / raw_span;
    let center_x = 0.5 * (min_v.x + max_v.x);
    let center_y = 0.35 * min_v.y + 0.65 * max_v.y; // centrage vertical proche du CG fuselage/aile
    let center_z = min_v.z + 0.36 * (max_v.z - min_v.z); // CG longitudinal (~36% depuis le nez)
    let offset = Vec3::new(center_x, center_y, center_z);

    let transform_acc = |acc: &mut GeoAccum| {
        for p in &mut acc.positions {
            let v = (Vec3::from(*p) - offset) * scale;
            *p = v.to_array();
        }
    };
    transform_acc(&mut body);
    transform_acc(&mut trim);
    transform_acc(&mut dark);
    transform_acc(&mut canopy);

    let body_mesh = body.into_mesh()?;
    Some(GliderAcMeshes {
        body: body_mesh,
        trim: trim.into_mesh(),
        dark: dark.into_mesh(),
        canopy: canopy.into_mesh(),
        wingspan_m: target_span_m,
    })
}

/// Parse un fichier `.ac` sans normalisation (garde les cotes d'origine pour cockpit et instruments).
pub fn parse_ac3d_raw(src: &str) -> Option<GliderAcMeshes> {
    let parsed = parse_ac3d_buckets(src)?;
    let (body, trim, dark, canopy) = parsed;
    let body_mesh = body
        .into_mesh()
        .or_else(|| dark.clone_fallback())?;
    let span = span_of_mesh(&body_mesh);
    Some(GliderAcMeshes {
        body: body_mesh,
        trim: trim.into_mesh(),
        dark: dark.into_mesh(),
        canopy: canopy.into_mesh(),
        wingspan_m: span,
    })
}

fn span_of_mesh(mesh: &Mesh) -> f32 {
    let Some(VertexAttributeValues::Float32x3(pts)) =
        mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        return 1.0;
    };
    let mut min_x = f32::MAX;
    let mut max_x = f32::MIN;
    for p in pts {
        min_x = min_x.min(p[0]);
        max_x = max_x.max(p[0]);
    }
    (max_x - min_x).max(0.01)
}

impl GeoAccum {
    fn clone_fallback(&self) -> Option<Mesh> {
        if self.indices.is_empty() {
            return None;
        }
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions.clone());
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals.clone());
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs.clone());
        mesh.insert_indices(Indices::U32(self.indices.clone()));
        Some(mesh)
    }
}

fn parse_ac3d_buckets(src: &str) -> Option<(GeoAccum, GeoAccum, GeoAccum, GeoAccum)> {
    let mut lines = src.lines().peekable();
    let header = lines.next()?.trim();
    if !header.starts_with("AC3D") {
        return None;
    }

    let mut materials: Vec<AcMaterial> = Vec::new();
    let mut stack: Vec<ObjectFrame> = Vec::new();

    let mut body = GeoAccum::default();
    let mut trim = GeoAccum::default();
    let mut dark = GeoAccum::default();
    let mut canopy = GeoAccum::default();

    while let Some(raw_line) = lines.next() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with("MATERIAL ") {
            if let Some(m) = parse_material_line(line) {
                materials.push(m);
            }
            continue;
        }
        if line.starts_with("OBJECT ") {
            let parent_xf = stack.last().map(|f| f.world_xf).unwrap_or_default();
            stack.push(ObjectFrame {
                name: String::new(),
                world_xf: parent_xf,
                local_xf: NodeTransform::default(),
                verts: Vec::new(),
                remaining_kids: 0,
            });
            continue;
        }

        let Some(frame) = stack.last_mut() else {
            continue;
        };

        if let Some(rest) = line.strip_prefix("name ") {
            frame.name = parse_quoted_or_token(rest);
        } else if let Some(rest) = line.strip_prefix("loc ") {
            let nums: Vec<f32> = rest
                .split_whitespace()
                .filter_map(|t| t.parse::<f32>().ok())
                .collect();
            if nums.len() >= 3 {
                frame.local_xf.loc = Vec3::new(nums[0], nums[1], nums[2]);
                let parent_xf = if stack.len() >= 2 {
                    stack[stack.len() - 2].world_xf
                } else {
                    NodeTransform::default()
                };
                stack.last_mut().unwrap().world_xf = parent_xf.combine(&stack.last().unwrap().local_xf);
            }
        } else if let Some(rest) = line.strip_prefix("rot ") {
            let nums: Vec<f32> = rest
                .split_whitespace()
                .filter_map(|t| t.parse::<f32>().ok())
                .collect();
            if nums.len() >= 9 {
                frame.local_xf.rot = Mat3::from_cols_array(&[
                    nums[0], nums[3], nums[6], nums[1], nums[4], nums[7], nums[2], nums[5], nums[8],
                ]);
                let parent_xf = if stack.len() >= 2 {
                    stack[stack.len() - 2].world_xf
                } else {
                    NodeTransform::default()
                };
                stack.last_mut().unwrap().world_xf = parent_xf.combine(&stack.last().unwrap().local_xf);
            }
        } else if let Some(rest) = line.strip_prefix("numvert ") {
            let count: usize = rest.trim().parse().unwrap_or(0);
            frame.verts.reserve(count);
            for _ in 0..count {
                if let Some(vl) = lines.next() {
                    let nums: Vec<f32> = vl
                        .split_whitespace()
                        .filter_map(|t| t.parse::<f32>().ok())
                        .collect();
                    if nums.len() >= 3 {
                        let local = Vec3::new(nums[0], nums[1], nums[2]);
                        let world = frame.world_xf.mul_point(local);
                        frame.verts.push(Vec3::new(-world.z, world.y, world.x));
                    } else {
                        frame.verts.push(Vec3::ZERO);
                    }
                }
            }
        } else if let Some(rest) = line.strip_prefix("numsurf ") {
            let count: usize = rest.trim().parse().unwrap_or(0);
            let obj_name = frame.name.clone();
            let verts = &frame.verts;
            for _ in 0..count {
                let mut surf_flags: u32 = 0;
                let mut mat_idx: usize = 0;
                let mut refs_count: usize = 0;
                while let Some(sl) = lines.next() {
                    let st = sl.trim();
                    if let Some(r) = st.strip_prefix("SURF ") {
                        let hex = r.trim().trim_start_matches("0x").trim_start_matches("0X");
                        surf_flags = u32::from_str_radix(hex, 16).unwrap_or(0);
                    } else if let Some(r) = st.strip_prefix("mat ") {
                        mat_idx = r.trim().parse().unwrap_or(0);
                    } else if let Some(r) = st.strip_prefix("refs ") {
                        refs_count = r.trim().parse().unwrap_or(0);
                        break;
                    }
                }
                let mut poly: Vec<(usize, [f32; 2])> = Vec::with_capacity(refs_count);
                for _ in 0..refs_count {
                    if let Some(rl) = lines.next() {
                        let mut parts = rl.split_whitespace();
                        let idx = parts.next().and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
                        let u = parts.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                        let v = parts.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                        poly.push((idx, [u, v]));
                    }
                }
                if (surf_flags & 0x0F) != 0 || poly.len() < 3 {
                    continue;
                }
                let mat = materials.get(mat_idx).cloned().unwrap_or_default();
                let target = match classify_bucket(&obj_name, &mat) {
                    Bucket::Body => &mut body,
                    Bucket::Trim => &mut trim,
                    Bucket::Dark => &mut dark,
                    Bucket::Canopy => &mut canopy,
                };
                for i in 1..(poly.len() - 1) {
                    let (i0, uv0) = poly[0];
                    let (i1, uv1) = poly[i];
                    let (i2, uv2) = poly[i + 1];
                    if let (Some(&p0), Some(&p1), Some(&p2)) =
                        (verts.get(i0), verts.get(i1), verts.get(i2))
                    {
                        target.push_triangle(
                            p0.to_array(),
                            p1.to_array(),
                            p2.to_array(),
                            uv0,
                            uv1,
                            uv2,
                        );
                    }
                }
            }
        } else if let Some(rest) = line.strip_prefix("kids ") {
            let kids: usize = rest.trim().parse().unwrap_or(0);
            frame.remaining_kids = kids;
            while let Some(top) = stack.last() {
                if top.remaining_kids == 0 {
                    stack.pop();
                    if let Some(parent) = stack.last_mut() {
                        parent.remaining_kids = parent.remaining_kids.saturating_sub(1);
                    }
                } else {
                    break;
                }
            }
        }
    }
    Some((body, trim, dark, canopy))
}

/// Retourne le nombre de sommets d'un `Mesh` (utile pour les tests et journaux).
pub fn mesh_vertex_count(mesh: &Mesh) -> usize {
    match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
        Some(VertexAttributeValues::Float32x3(v)) => v.len(),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_synthetic_ac3d_with_canopy_and_wingspan_scaling() {
        let sample = r#"AC3Db
MATERIAL "White" rgb 0.95 0.95 0.95 amb 0.5 0.5 0.5 emis 0 0 0 spec 0.5 0.5 0.5 shi 32 trans 0
MATERIAL "Glass" rgb 0.7 0.85 0.95 amb 0.5 0.5 0.5 emis 0 0 0 spec 0.9 0.9 0.9 shi 64 trans 0.75
OBJECT world
kids 2
OBJECT poly
name "wings"
numvert 4
-1.0 0.0 -5.0
1.0 0.0 -5.0
1.0 0.0 5.0
-1.0 0.0 5.0
numsurf 1
SURF 0x10
mat 0
refs 4
0 0 0
1 1 0
2 1 1
3 0 1
kids 0
OBJECT poly
name "canopy"
loc -0.5 0.3 0.0
numvert 3
0.0 0.0 -0.3
0.5 0.2 0.0
0.0 0.0 0.3
numsurf 1
SURF 0x10
mat 1
refs 3
0 0 0
1 1 0
2 0.5 1
kids 0
"#;
        let parsed = parse_ac3d_glider(sample, 20.0).expect("doit parser le sample AC3D");
        assert!(mesh_vertex_count(&parsed.body) >= 6);
        assert!(parsed.canopy.is_some());
        if let Some(VertexAttributeValues::Float32x3(pts)) =
            parsed.body.attribute(Mesh::ATTRIBUTE_POSITION)
        {
            let min_x = pts.iter().map(|p| p[0]).fold(f32::MAX, f32::min);
            let max_x = pts.iter().map(|p| p[0]).fold(f32::MIN, f32::max);
            assert!((max_x - min_x - 20.0).abs() < 0.05);
        }
    }

    #[test]
    fn loads_real_flightgear_glider_models() {
        for kind in [GliderKind::Ask21, GliderKind::Dg101g, GliderKind::Asw20] {
            let meshes = load_glider_ac(kind)
                .unwrap_or_else(|| panic!("échec chargement .ac pour {:?}", kind));
            assert!(
                mesh_vertex_count(&meshes.body) > 500,
                "le modèle {:?} devrait contenir >500 sommets",
                kind
            );
            assert!(
                meshes.canopy.is_some(),
                "le modèle {:?} devrait séparer une verrière transparente",
                kind
            );
        }
        assert!(
            load_glider_ac(GliderKind::Ash31Mi).is_none(),
            "NG-03 : ASH 31 Mi ne doit jamais substituer silencieusement asw20.ac"
        );
        let wt9 = load_towplane_ac(fg_sim::fg_vol::tug::TugKind::Wt9Dynamic)
            .expect("wt9_dynamic.ac doit charger pour Wt9Dynamic");
        assert!(mesh_vertex_count(&wt9.body) > 500);
        assert!(
            load_towplane_ac(fg_sim::fg_vol::tug::TugKind::Commodore180).is_none(),
            "NG-03 : Rallye Commodore ne doit pas utiliser wt9_dynamic.ac"
        );
        let cockpit = load_ac_raw("assets/models/cockpit/interior.ac")
            .expect("interior.ac doit charger");
        assert!(mesh_vertex_count(&cockpit.body) > 500);
    }

    #[test]
    fn wing_flex_bends_outer_tips_and_keeps_fuselage_fixed() {
        let mut meshes = load_glider_ac(GliderKind::Ask21).unwrap();
        let base = match meshes.body.attribute(Mesh::ATTRIBUTE_POSITION) {
            Some(VertexAttributeValues::Float32x3(v)) => v.clone(),
            _ => panic!("positions manquantes"),
        };
        apply_wing_flex(&mut meshes.body, &base, 11.0, 0.50);
        if let Some(VertexAttributeValues::Float32x3(after)) =
            meshes.body.attribute(Mesh::ATTRIBUTE_POSITION)
        {
            let mut bent = 0usize;
            for (b, a) in base.iter().zip(after.iter()) {
                if b[0].abs() < 0.40 {
                    assert!((a[1] - b[1]).abs() < 1e-6);
                } else if b[0].abs() > 8.0 {
                    assert!(a[1] > b[1] + 0.10);
                    bent += 1;
                }
            }
            assert!(bent > 10);
        }
    }
}
