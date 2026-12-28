//! Parseur AC3D (`.ac`, format ASCII `AC3Db`) pour charger de vrais maillages 3D de planeurs open-source
//! (FlightGear / GPLv2+ : `dg101g.ac`, `asw20.ac`, `ask21.ac`).
//!
//! Transforme automatiquement le repère AC3D/FlightGear (`-X` avant, `+Y` haut, `±Z` envergure) vers le repère
//! Bevy (`-Z` avant, `+Y` haut, `+X` droite) avec un déterminant `+1` préservant l'orientation des faces, centre
//! l'avion autour de son CG approximatif, met à l'échelle selon l'envergure cible et sépare les sous-maillages
//! (`body`, `trim`, `dark`, `canopy`) pour appliquer la livrée et la verrière PBR.

use std::collections::HashMap;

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

/// Catégorie de matériau d'une surface AC3D.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AcMaterialKind {
    /// Fuselage et ailes blancs principaux (reçoit la couleur de livrée).
    Body,
    /// Bandes de couleur / saumons / accents.
    Trim,
    /// Intérieur cockpit, train, pneus, métal sombre.
    Dark,
    /// Verrière transparente.
    Canopy,
}

/// Rôle d'une gouverne ou surface mobile extraite du maillage AC3D (NG-11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ControlSurfaceRole {
    AileronLeft,
    AileronRight,
    Elevator,
    Rudder,
    AirbrakeLeft,
    AirbrakeRight,
    /// Verrière (avant) articulée sur sa charnière.
    Canopy,
    /// Seconde verrière d'un biplace.
    CanopyRear,
}

impl ControlSurfaceRole {
    pub fn from_obj_name(name: &str) -> Option<Self> {
        let l = name.to_ascii_lowercase();
        if l == "aileronl" || l == "aileron.l" || l.starts_with("aileronl") {
            Some(Self::AileronLeft)
        } else if l == "aileronr" || l == "aileron.r" || l.starts_with("aileronr") {
            Some(Self::AileronRight)
        } else if l == "elevator" || l.starts_with("elevator") {
            Some(Self::Elevator)
        } else if l == "rudder" || l.starts_with("rudder") {
            Some(Self::Rudder)
        } else if l.starts_with("speedbrakel") || l.starts_with("airbrakel") {
            Some(Self::AirbrakeLeft)
        } else if l.starts_with("speedbraker") || l.starts_with("airbraker") {
            Some(Self::AirbrakeRight)
        } else {
            None
        }
    }

    /// Verrières : elles ne suivent pas les commandes de vol, mais l'embarquement du pilote.
    pub fn est_verriere(self) -> bool {
        matches!(self, Self::Canopy | Self::CanopyRear)
    }

    pub fn is_wing_mounted(self) -> bool {
        matches!(
            self,
            Self::AileronLeft | Self::AileronRight | Self::AirbrakeLeft | Self::AirbrakeRight
        )
    }

    /// Course physique `(min_rad, max_rad)` pour les surfaces rotatives (ou `(0, 0.16)` en mètres pour les aérofreins).
    pub fn default_limits(self) -> (f32, f32) {
        match self {
            // ASK 21 : −22° haut, +16° bas (différentiel)
            Self::AileronLeft | Self::AileronRight => (-22f32.to_radians(), 16f32.to_radians()),
            // Profondeur : −20° à +22°
            Self::Elevator => (-20f32.to_radians(), 22f32.to_radians()),
            // Direction : ±30°
            Self::Rudder => (-30f32.to_radians(), 30f32.to_radians()),
            // Aérofreins : extension verticale 0..0.16 m
            Self::AirbrakeLeft | Self::AirbrakeRight => (0.0, 0.16),
            // La course d'une verrière vient du modèle.
            Self::Canopy | Self::CanopyRear => (0.0, 0.0),
        }
    }
}

/// Partie d'un appareil selon ce qui la fait disparaître.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Zone {
    #[default]
    Coque,
    /// Garniture du poste : remplacée par le cockpit détaillé quand il est affiché.
    Habitacle,
    Pilote,
}

impl Zone {
    pub fn du_noeud(nom: &str) -> Self {
        if nom.starts_with("cockpit_tub_pilot") {
            Self::Pilote
        } else if nom.starts_with("cockpit_tub") {
            Self::Habitacle
        } else {
            Self::Coque
        }
    }
}

/// Sous-maillage articulé d'une gouverne avec pivot et axe dans le repère normalisé du planeur (NG-11).
pub struct AcArticulatedPart {
    pub role: ControlSurfaceRole,
    pub material: AcMaterialKind,
    pub zone: Zone,
    pub mesh: Mesh,
    pub pivot: Vec3,
    pub axis: Vec3,
    pub min_limit: f32,
    pub max_limit: f32,
}

/// Calcule le débattement `(translation_delta, rotation)` d'une surface articulée d'après les commandes.
pub fn control_surface_pose(
    role: ControlSurfaceRole,
    axis: Vec3,
    min_limit: f32,
    max_limit: f32,
    roll: f32,
    pitch: f32,
    rudder: f32,
    airbrake: f32,
) -> (Vec3, Quat) {
    let clamp_angle = |u: f32| {
        if u >= 0.0 {
            u * max_limit
        } else {
            u * (-min_limit)
        }
    };
    let ax = axis.normalize_or(Vec3::X);
    match role {
        // Roulis à droite (`roll > 0`) : aileron droit monte (−angle autour +X), gauche descend (+angle autour +X).
        ControlSurfaceRole::AileronLeft => {
            let a = clamp_angle(roll.clamp(-1.0, 1.0));
            (Vec3::ZERO, Quat::from_axis_angle(ax, a))
        }
        ControlSurfaceRole::AileronRight => {
            let a = clamp_angle((-roll).clamp(-1.0, 1.0));
            (Vec3::ZERO, Quat::from_axis_angle(ax, a))
        }
        // Cabré (`pitch > 0`) : bord de fuite profondeur monte (−angle autour +X).
        ControlSurfaceRole::Elevator => {
            let a = clamp_angle((-pitch).clamp(-1.0, 1.0));
            (Vec3::ZERO, Quat::from_axis_angle(ax, a))
        }
        // Palonnier droit (`rudder > 0`) : bord de fuite va vers +X (+angle autour +Y).
        ControlSurfaceRole::Rudder => {
            let a = clamp_angle(rudder.clamp(-1.0, 1.0));
            (Vec3::ZERO, Quat::from_axis_angle(ax, a))
        }
        // Aérofreins : translation verticale le long de +Y.
        ControlSurfaceRole::AirbrakeLeft | ControlSurfaceRole::AirbrakeRight => {
            let ext = airbrake.clamp(0.0, 1.0) * max_limit.max(0.0);
            (ax * ext, Quat::IDENTITY)
        }
        ControlSurfaceRole::Canopy | ControlSurfaceRole::CanopyRear => (Vec3::ZERO, Quat::IDENTITY),
    }
}

#[derive(Default)]
pub(crate) struct GeoAccum {
    pub(crate) positions: Vec<[f32; 3]>,
    pub(crate) normals: Vec<[f32; 3]>,
    pub(crate) uvs: Vec<[f32; 2]>,
    pub(crate) indices: Vec<u32>,
}

impl GeoAccum {
    pub(crate) fn push_indexed_mesh(
        &mut self,
        positions: &[[f32; 3]],
        normals: &[[f32; 3]],
        uvs: &[[f32; 2]],
        indices: &[u32],
    ) {
        let base = self.positions.len() as u32;
        self.positions.extend_from_slice(positions);
        if normals.len() == positions.len() {
            self.normals.extend_from_slice(normals);
        } else {
            self.normals
                .extend(std::iter::repeat_n([0.0, 1.0, 0.0], positions.len()));
        }
        if uvs.len() == positions.len() {
            self.uvs.extend_from_slice(uvs);
        } else {
            self.uvs
                .extend(std::iter::repeat_n([0.0, 0.0], positions.len()));
        }
        self.indices.extend(indices.iter().map(|i| base + *i));
    }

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

    pub(crate) fn into_mesh(self) -> Option<Mesh> {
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

/// Nœud de hiérarchie AC3D conservé (nom, type `world/group/poly`, transform, sous-objets).
#[derive(Debug, Clone, PartialEq)]
pub struct AcObjectNode {
    pub name: String,
    pub object_type: String,
    pub world_origin: Vec3,
    pub vertex_count: usize,
    pub triangle_count: usize,
    pub children: Vec<AcObjectNode>,
}

impl AcObjectNode {
    /// Cherche un nœud nommé dans l'arborescence.
    #[allow(dead_code)] // API de l'arborescence AC3D, utilisée par les tests et le SDK
    pub fn find(&self, target: &str) -> Option<&AcObjectNode> {
        if self.name == target {
            return Some(self);
        }
        self.children.iter().find_map(|c| c.find(target))
    }

    /// Compte total de nœuds dans l'arbre.
    #[allow(dead_code)] // API de l'arborescence AC3D, utilisée par les tests
    pub fn total_nodes(&self) -> usize {
        1 + self.children.iter().map(Self::total_nodes).sum::<usize>()
    }
}

/// Maillages 3D extraits d'un fichier `.ac` et prêts à être instanciés dans Bevy,
/// accompagnés de l'arborescence d'objets préservée (NG-04).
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
    /// Facteur appliqué au fichier source pour obtenir cette envergure (le cockpit séparé doit recevoir le même).
    pub echelle: f32,
    /// Arborescence AC3D complète (hiérarchie + noms des gouvernes/pièces).
    #[allow(dead_code)] // conservée pour le validateur SDK
    pub hierarchy: Vec<AcObjectNode>,
    /// Gouvernes et aérofreins riggés avec leur pivot et axe locaux (NG-11).
    pub articulated: Vec<AcArticulatedPart>,
    /// Garniture du poste vue de l'extérieur (masquée quand le cockpit détaillé est affiché).
    pub habitacle: Option<Mesh>,
    /// Pilotes assis (masqués à l'arrêt et en vue pilote).
    pub pilotes: Option<Mesh>,
    /// Textures embarquées (modèles `.glb` seulement).
    pub atlas: Option<std::sync::Arc<crate::glb_aircraft::Atlas>>,
    /// Pièces mobiles imbriquées (modèles `.glb` qui les décrivent), voir `mobiles.rs`.
    pub mobiles: Vec<crate::mobiles::Piece>,
}

impl GliderAcMeshes {
    /// Une verrière transparente existe, fixe ou articulée.
    #[cfg(test)]
    pub fn a_une_verriere(&self) -> bool {
        self.canopy.is_some()
            || self
                .mobiles
                .iter()
                .any(|p| p.maillages.iter().any(|m| m.0 == AcMaterialKind::Canopy))
            || self
                .articulated
                .iter()
                .any(|p| p.role.est_verriere() && p.material == AcMaterialKind::Canopy)
    }
}

/// Chemin relatif du fichier `.ac` uniquement si un vrai maillage correspondant au type exact existe.
/// NG-03 : aucun remplacement silencieux (`ASH31 != ASW20`, `DG500 != DG101G`).
pub fn glider_ac_path(kind: GliderKind) -> Option<&'static str> {
    match kind {
        GliderKind::Ask21 => Some("assets/models/planeurs/ask21.ac"),
        GliderKind::Dg101g | GliderKind::Asw20 | GliderKind::Ash31Mi => None,
    }
}

/// Chemin `.glb` Blender PBR généré en CC0-1.0 pour la flotte monoplace et haute performance.
pub fn glider_glb_path(kind: GliderKind) -> Option<&'static str> {
    match kind {
        // Repli sur `ask21.ac` si le fichier manque.
        GliderKind::Ask21 => Some("assets/models/planeurs/ask21.glb"),
        GliderKind::Dg101g => Some("assets/models/planeurs/dg101g.glb"),
        GliderKind::Asw20 => Some("assets/models/planeurs/asw20.glb"),
        GliderKind::Ash31Mi => Some("assets/models/planeurs/ash31mi.glb"),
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

/// Sous-objets du kit moteur `-mi` présents dans `ask21.ac`, à masquer en configuration planeur pur.
const ASK21_MI_PARTS: &[&str] = &[
    "fuselage-mi",
    "gearfairing1mi",
    "engine",
    "engine_attach",
    "engdoorL",
    "engdoorR",
    "propeller",
    "propeller.na",
    "propblur",
    "propdisc",
];

/// Charge le modèle `.ac` (ASK 21 réel) ou `.glb` PBR Blender (DG-101G, ASW 20, ASH 31 Mi) selon le type exact.
pub fn load_glider_ac(kind: GliderKind) -> Option<GliderAcMeshes> {
    if let Some(glb_path) = glider_glb_path(kind)
        && let Some(loaded) =
            crate::glb_aircraft::load_glb_aircraft(glb_path, target_wingspan_m(kind))
    {
        return Some(loaded);
    }
    let path = glider_ac_path(kind)?;
    let src = read_asset_text(path)?;
    let exclude = if kind == GliderKind::Ask21 {
        ASK21_MI_PARTS
    } else {
        &[]
    };
    parse_ac3d_glider_filtered(&src, target_wingspan_m(kind), exclude)
}

/// Chemin du maillage `.ac` du remorqueur uniquement si un modèle exact correspond (WT9 Dynamic uniquement).
pub fn towplane_ac_path(kind: fg_sim::fg_vol::tug::TugKind) -> Option<&'static str> {
    let _ = kind;
    None
}

/// Charge le maillage du remorqueur (`dr400_180r.glb` généré Blender CC0 pour `Commodore180` / DR400).
pub fn load_towplane_ac(kind: fg_sim::fg_vol::tug::TugKind) -> Option<GliderAcMeshes> {
    use fg_sim::fg_vol::tug::TugKind;
    // Le DR400 a son modèle ; le Commodore 180 l'emprunte en attendant le sien.
    if matches!(kind, TugKind::Commodore180 | TugKind::Dr400_180R)
        && let Some(loaded) =
            crate::glb_aircraft::load_glb_aircraft("assets/models/remorqueur/dr400_180r.glb", 8.72)
    {
        return Some(loaded);
    }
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

fn classify_bucket(obj_name: &str, mat: &AcMaterial) -> AcMaterialKind {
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
        return AcMaterialKind::Canopy;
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
        return AcMaterialKind::Dark;
    }

    if chroma > 0.22 {
        return AcMaterialKind::Trim;
    }

    AcMaterialKind::Body
}

fn parse_quoted_or_token(rest: &str) -> String {
    let trimmed = rest.trim();
    if let Some(stripped) = trimmed.strip_prefix('"')
        && let Some(end) = stripped.find('"')
    {
        return stripped[..end].to_string();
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
    object_type: String,
    world_xf: NodeTransform,
    local_xf: NodeTransform,
    verts: Vec<Vec3>,
    triangle_count: usize,
    remaining_kids: usize,
    children: Vec<AcObjectNode>,
}

impl ObjectFrame {
    fn into_node(self) -> AcObjectNode {
        let loc = self.world_xf.loc;
        AcObjectNode {
            name: self.name,
            object_type: self.object_type,
            world_origin: Vec3::new(-loc.z, loc.y, loc.x),
            vertex_count: self.verts.len(),
            triangle_count: self.triangle_count,
            children: self.children,
        }
    }
}

fn close_completed_frames(stack: &mut Vec<ObjectFrame>, roots: &mut Vec<AcObjectNode>) {
    while let Some(top) = stack.last() {
        if top.remaining_kids == 0 {
            let done = stack.pop().unwrap().into_node();
            if let Some(parent) = stack.last_mut() {
                parent.children.push(done);
                parent.remaining_kids = parent.remaining_kids.saturating_sub(1);
            } else {
                roots.push(done);
            }
        } else {
            break;
        }
    }
}

pub(crate) struct AcParsedCore {
    pub(crate) body: GeoAccum,
    pub(crate) trim: GeoAccum,
    pub(crate) dark: GeoAccum,
    pub(crate) canopy: GeoAccum,
    pub(crate) articulated: HashMap<(ControlSurfaceRole, AcMaterialKind, Zone), GeoAccum>,
    /// Garniture du poste et pilotes vus de l'extérieur, à part pour pouvoir les masquer.
    pub(crate) habitacle: GeoAccum,
    pub(crate) pilotes: GeoAccum,
    pub(crate) hierarchy: Vec<AcObjectNode>,
    /// Charnières déclarées par le fichier : pivot, axe et course (rad).
    pub(crate) charnieres: HashMap<ControlSurfaceRole, (Vec3, Vec3, f32)>,
    /// Pièces mobiles décrites par le fichier (modèles `.glb`), parents avant enfants.
    pub(crate) mobiles: Vec<crate::mobiles::PieceBrute>,
}

fn parse_ac3d_core(src: &str, exclude: &[&str], extract_controls: bool) -> Option<AcParsedCore> {
    let mut lines = src.lines().peekable();
    let header = lines.next()?.trim();
    if !header.starts_with("AC3D") {
        return None;
    }

    let mut materials: Vec<AcMaterial> = Vec::new();
    let mut stack: Vec<ObjectFrame> = Vec::new();
    let mut roots: Vec<AcObjectNode> = Vec::new();

    let mut body = GeoAccum::default();
    let mut trim = GeoAccum::default();
    let mut dark = GeoAccum::default();
    let mut canopy = GeoAccum::default();
    let mut articulated: HashMap<(ControlSurfaceRole, AcMaterialKind, Zone), GeoAccum> =
        HashMap::new();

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
        if let Some(obj_ty) = line.strip_prefix("OBJECT ") {
            let parent_xf = stack.last().map(|f| f.world_xf).unwrap_or_default();
            stack.push(ObjectFrame {
                name: String::new(),
                object_type: obj_ty.trim().to_string(),
                world_xf: parent_xf,
                local_xf: NodeTransform::default(),
                verts: Vec::new(),
                triangle_count: 0,
                remaining_kids: 0,
                children: Vec::new(),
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
                stack.last_mut().unwrap().world_xf =
                    parent_xf.combine(&stack.last().unwrap().local_xf);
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
                stack.last_mut().unwrap().world_xf =
                    parent_xf.combine(&stack.last().unwrap().local_xf);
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
            let excluded = exclude.iter().any(|ex| *ex == obj_name);
            let verts = &frame.verts;
            let mut tris_added = 0usize;
            for _ in 0..count {
                let mut surf_flags: u32 = 0;
                let mut mat_idx: usize = 0;
                let mut refs_count: usize = 0;
                for sl in lines.by_ref() {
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
                        let idx = parts
                            .next()
                            .and_then(|s| s.parse::<usize>().ok())
                            .unwrap_or(0);
                        let u = parts
                            .next()
                            .and_then(|s| s.parse::<f32>().ok())
                            .unwrap_or(0.0);
                        let v = parts
                            .next()
                            .and_then(|s| s.parse::<f32>().ok())
                            .unwrap_or(0.0);
                        poly.push((idx, [u, v]));
                    }
                }
                if excluded || (surf_flags & 0x0F) != 0 || poly.len() < 3 {
                    continue;
                }
                let mat = materials.get(mat_idx).cloned().unwrap_or_default();
                let kind = classify_bucket(&obj_name, &mat);
                let role = if extract_controls {
                    ControlSurfaceRole::from_obj_name(&obj_name)
                } else {
                    None
                };
                let target = if let Some(r) = role {
                    articulated.entry((r, kind, Zone::Coque)).or_default()
                } else {
                    match kind {
                        AcMaterialKind::Body => &mut body,
                        AcMaterialKind::Trim => &mut trim,
                        AcMaterialKind::Dark => &mut dark,
                        AcMaterialKind::Canopy => &mut canopy,
                    }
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
                        tris_added += 1;
                    }
                }
            }
            if let Some(f) = stack.last_mut() {
                f.triangle_count += tris_added;
            }
        } else if let Some(rest) = line.strip_prefix("kids ") {
            let kids: usize = rest.trim().parse().unwrap_or(0);
            frame.remaining_kids = kids;
            close_completed_frames(&mut stack, &mut roots);
        }
    }
    while let Some(mut top) = stack.pop() {
        top.remaining_kids = 0;
        let node = top.into_node();
        if let Some(parent) = stack.last_mut() {
            parent.children.push(node);
        } else {
            roots.push(node);
        }
    }

    Some(AcParsedCore {
        body,
        trim,
        dark,
        canopy,
        articulated,
        charnieres: HashMap::new(),
        habitacle: GeoAccum::default(),
        pilotes: GeoAccum::default(),
        hierarchy: roots,
        mobiles: Vec::new(),
    })
}

fn compute_hinge(role: ControlSurfaceRole, acc: &GeoAccum) -> (Vec3, Vec3) {
    let mut min_v = Vec3::splat(f32::MAX);
    let mut max_v = Vec3::splat(f32::MIN);
    for p in &acc.positions {
        let v = Vec3::from(*p);
        min_v = min_v.min(v);
        max_v = max_v.max(v);
    }
    let mid = 0.5 * (min_v + max_v);
    match role {
        ControlSurfaceRole::AileronLeft | ControlSurfaceRole::AileronRight => {
            // Charnière le long du bord d'attaque (`min_z`) entre les extrémités interne et externe en X.
            let span_x = (max_v.x - min_v.x).max(0.05);
            let mut in_sum = Vec3::ZERO;
            let mut in_n = 0usize;
            let mut out_sum = Vec3::ZERO;
            let mut out_n = 0usize;
            let mut front_y_sum = 0.0f32;
            let mut front_n = 0usize;
            let z_band = min_v.z + 0.15 * (max_v.z - min_v.z).max(0.02);
            for p in &acc.positions {
                if p[2] <= z_band {
                    front_y_sum += p[1];
                    front_n += 1;
                }
                if p[0] <= min_v.x + 0.18 * span_x {
                    in_sum += Vec3::from(*p);
                    in_n += 1;
                }
                if p[0] >= max_v.x - 0.18 * span_x {
                    out_sum += Vec3::from(*p);
                    out_n += 1;
                }
            }
            let hinge_y = if front_n > 0 {
                front_y_sum / front_n as f32
            } else {
                mid.y
            };
            let pivot = Vec3::new(mid.x, hinge_y, min_v.z);
            let axis = if in_n > 0 && out_n > 0 {
                let a = (out_sum / out_n as f32) - (in_sum / in_n as f32);
                Vec3::new(a.x, a.y, a.z).normalize_or(Vec3::X)
            } else {
                Vec3::X
            };
            (pivot, if axis.x < 0.0 { -axis } else { axis })
        }
        ControlSurfaceRole::Elevator => (Vec3::new(mid.x, mid.y, min_v.z), Vec3::X),
        ControlSurfaceRole::Rudder => (Vec3::new(mid.x, mid.y, min_v.z), Vec3::Y),
        ControlSurfaceRole::AirbrakeLeft | ControlSurfaceRole::AirbrakeRight => (mid, Vec3::Y),
        // Repli sans charnière déclarée : le long du bord droit, comme sur la plupart des planeurs.
        ControlSurfaceRole::Canopy | ControlSurfaceRole::CanopyRear => {
            (Vec3::new(max_v.x, min_v.y, mid.z), Vec3::Z)
        }
    }
}

/// Parse un texte AC3D complet et retourne les sous-maillages normalisés pour Bevy (sans filtrage).
pub fn parse_ac3d_glider(src: &str, target_span_m: f32) -> Option<GliderAcMeshes> {
    parse_ac3d_glider_filtered(src, target_span_m, &[])
}

/// Parse un texte AC3D complet avec filtrage optionnel des sous-objets exclus (ex: kit moteur `-mi`).
pub fn parse_ac3d_glider_filtered(
    src: &str,
    target_span_m: f32,
    exclude: &[&str],
) -> Option<GliderAcMeshes> {
    let parsed = parse_ac3d_core(src, exclude, true)?;
    finalize_parsed_glider(parsed, target_span_m, true)
}

pub(crate) fn finalize_parsed_glider(
    mut parsed: AcParsedCore,
    target_span_m: f32,
    recenter_cg: bool,
) -> Option<GliderAcMeshes> {
    if parsed.body.positions.is_empty() {
        return None;
    }

    // Calculer la boîte englobante globale (statique + gouvernes) pour centrer et mettre à l'échelle.
    let mut min_v = Vec3::splat(f32::MAX);
    let mut max_v = Vec3::splat(f32::MIN);
    for acc in [
        &parsed.body,
        &parsed.trim,
        &parsed.dark,
        &parsed.canopy,
        &parsed.habitacle,
        &parsed.pilotes,
    ]
    .into_iter()
    .chain(parsed.articulated.values())
    {
        for p in &acc.positions {
            let v = Vec3::from(*p);
            min_v = min_v.min(v);
            max_v = max_v.max(v);
        }
    }
    let mut places: Vec<Mat4> = Vec::with_capacity(parsed.mobiles.len());
    for piece in &parsed.mobiles {
        let porteur = piece.parent.map_or(Mat4::IDENTITY, |i| places[i]);
        let m = porteur * piece.repos.to_matrix();
        places.push(m);
        for acc in piece.geos.values() {
            for p in &acc.positions {
                let v = m.transform_point3(Vec3::from(*p));
                min_v = min_v.min(v);
                max_v = max_v.max(v);
            }
        }
    }
    let raw_span = (max_v.x - min_v.x).max(0.1);
    let scale = target_span_m / raw_span;
    let offset = if recenter_cg {
        let center_x = 0.5 * (min_v.x + max_v.x);
        let center_y = 0.35 * min_v.y + 0.65 * max_v.y;
        let center_z = min_v.z + 0.36 * (max_v.z - min_v.z);
        Vec3::new(center_x, center_y, center_z)
    } else {
        Vec3::ZERO
    };

    let transform_acc = |acc: &mut GeoAccum| {
        for p in &mut acc.positions {
            let v = (Vec3::from(*p) - offset) * scale;
            *p = v.to_array();
        }
    };
    transform_acc(&mut parsed.body);
    transform_acc(&mut parsed.trim);
    transform_acc(&mut parsed.dark);
    transform_acc(&mut parsed.canopy);
    transform_acc(&mut parsed.habitacle);
    transform_acc(&mut parsed.pilotes);

    let mut articulated = Vec::new();
    for ((role, material, zone), mut acc) in parsed.articulated {
        if acc.indices.is_empty() {
            continue;
        }
        transform_acc(&mut acc);
        let (mut pivot, mut axis) = compute_hinge(role, &acc);
        let (mut min_limit, mut max_limit) = role.default_limits();
        if let Some(&(p, a, course)) = parsed.charnieres.get(&role) {
            (pivot, axis, min_limit, max_limit) = ((p - offset) * scale, a, 0.0, course);
        }
        for p in &mut acc.positions {
            let local = Vec3::from(*p) - pivot;
            *p = local.to_array();
        }
        if let Some(mesh) = acc.into_mesh() {
            articulated.push(AcArticulatedPart {
                role,
                material,
                zone,
                mesh,
                pivot,
                axis,
                min_limit,
                max_limit,
            });
        }
    }

    let body_mesh = parsed.body.into_mesh()?;
    Some(GliderAcMeshes {
        body: body_mesh,
        trim: parsed.trim.into_mesh(),
        dark: parsed.dark.into_mesh(),
        canopy: parsed.canopy.into_mesh(),
        wingspan_m: target_span_m,
        echelle: scale,
        hierarchy: parsed.hierarchy,
        articulated,
        atlas: None,
        habitacle: parsed.habitacle.into_mesh(),
        pilotes: parsed.pilotes.into_mesh(),
        mobiles: crate::mobiles::finir(parsed.mobiles, scale, offset, 0.5 * target_span_m),
    })
}

/// Parse un fichier `.ac` sans normalisation (garde les cotes d'origine pour cockpit et instruments).
pub fn parse_ac3d_raw(src: &str) -> Option<GliderAcMeshes> {
    let parsed = parse_ac3d_core(src, &[], false)?;
    let body_mesh = parsed
        .body
        .into_mesh()
        .or_else(|| parsed.dark.clone_fallback())?;
    let span = span_of_mesh(&body_mesh);
    Some(GliderAcMeshes {
        body: body_mesh,
        trim: parsed.trim.into_mesh(),
        dark: parsed.dark.into_mesh(),
        canopy: parsed.canopy.into_mesh(),
        wingspan_m: span,
        echelle: 1.0,
        hierarchy: parsed.hierarchy,
        articulated: Vec::new(),
        atlas: None,
        habitacle: None,
        pilotes: None,
        mobiles: Vec::new(),
    })
}

fn span_of_mesh(mesh: &Mesh) -> f32 {
    let Some(VertexAttributeValues::Float32x3(pts)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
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

/// Retourne le nombre de sommets d'un `Mesh` (utile pour les tests et journaux).
#[allow(dead_code)] // utilisée par les mesures de maillage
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
        let ask21 = load_glider_ac(GliderKind::Ask21)
            .expect("échec chargement .ac pour ASK 21 (GPL-2.0-or-later)");
        assert!(
            mesh_vertex_count(&ask21.body) > 500,
            "ASK 21 devrait contenir >500 sommets"
        );
        assert!(
            ask21.a_une_verriere(),
            "ASK 21 devrait séparer une verrière transparente"
        );
        for (proto, span) in [
            (GliderKind::Dg101g, 15.0f32),
            (GliderKind::Asw20, 15.0f32),
            (GliderKind::Ash31Mi, 21.0f32),
        ] {
            assert!(
                glider_ac_path(proto).is_none(),
                "NG-03 : {:?} n'a pas de .ac tiers redistribué",
                proto
            );
            let glb = load_glider_ac(proto)
                .unwrap_or_else(|| panic!("modèle Blender .glb attendu pour {:?}", proto));
            assert!((glb.wingspan_m - span).abs() < 0.01);
        }
        assert!(
            load_towplane_ac(fg_sim::fg_vol::tug::TugKind::Wt9Dynamic).is_none(),
            "NG-03 : WT9 Dynamic sans modèle tiers non vérifié"
        );
        assert!(
            load_towplane_ac(fg_sim::fg_vol::tug::TugKind::Commodore180).is_some(),
            "NG-22 : DR400-180R Blender .glb disponible pour Commodore180"
        );
        let cockpit =
            load_ac_raw("assets/models/cockpit/interior.ac").expect("interior.ac doit charger");
        assert!(mesh_vertex_count(&cockpit.body) > 500);
        // NG-04 : la hiérarchie AC3D est préservée et les pièces moteur -mi sont filtrées sur ASK 21 pur.
        // Le `.ac` reste le repli si le `.glb` manque : lu directement ici.
        let repli = parse_ac3d_glider_filtered(
            &read_asset_text(glider_ac_path(GliderKind::Ask21).unwrap()).expect("ask21.ac"),
            17.0,
            ASK21_MI_PARTS,
        )
        .expect("repli ASK 21");
        assert!(repli.canopy.is_some());
        let root = &repli.hierarchy[0];
        assert!(root.find("aileronL").is_some());
        assert!(root.find("elevator").is_some());
        assert!(root.find("rudder").is_some());
        assert_eq!(root.find("engine").unwrap().triangle_count, 0);
        assert!(cockpit.hierarchy[0].find("stick-front").is_some());
        assert!(cockpit.hierarchy[0].find("releasecable-front").is_some());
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

    #[test]
    fn ng11_ask21_extrait_toutes_les_gouvernes_et_limites() {
        let ask21 = load_glider_ac(GliderKind::Ask21).expect("ASK 21 chargé");
        use crate::mobiles::{Canal, Etat};
        // Chaque gouverne est une pièce mobile du fichier : présente (des deux côtés s'il y a lieu), avec une
        // géométrie, et braquée dans le bon sens. `sens` : déplacement attendu du milieu de la pièce (x droite, y haut)
        // pour une commande à +1.
        let pousse = |e: &mut Etat, canal: Canal| match canal {
            Canal::Aileron => e.aileron = 1.0,
            Canal::Profondeur => e.profondeur = 1.0,
            Canal::Direction => e.direction = 1.0,
            _ => e.aerofreins = 1.0,
        };
        for (canal, cotes) in [
            (Canal::Aileron, 2),
            (Canal::Profondeur, 1),
            (Canal::Direction, 1),
            (Canal::Aerofreins, 2),
        ] {
            let mut trouves = std::collections::HashSet::new();
            let mut etat = Etat::default();
            pousse(&mut etat, canal);
            for p in ask21
                .mobiles
                .iter()
                .filter(|p| p.commande.canal == canal && p.parent.is_none())
            {
                let (mut n, mut somme) = (0usize, Vec3::ZERO);
                for (_, _, mesh) in &p.maillages {
                    let pos = mesh
                        .attribute(Mesh::ATTRIBUTE_POSITION)
                        .and_then(|a| a.as_float3())
                        .expect("sommets");
                    n += pos.len();
                    somme += pos.iter().map(|v| Vec3::from(*v)).sum::<Vec3>();
                }
                if n < 6 {
                    continue;
                }
                let milieu = somme / n as f32;
                let avant = p.repos.transform_point(milieu);
                let apres = p.commande.placer(&p.repos, &etat).transform_point(milieu);
                let droite = p.repos.translation.x > 0.0;
                trouves.insert(cotes == 2 && droite);
                assert!(p.commande.axe.length() > 0.5);
                match canal {
                    // Roulis à droite : l'aileron droit monte, le gauche descend.
                    Canal::Aileron => {
                        assert_eq!(apres.y > avant.y, droite, "aileron {avant:?} {apres:?}")
                    }
                    Canal::Profondeur => {
                        assert!(apres.y > avant.y, "profondeur {avant:?} {apres:?}")
                    }
                    Canal::Direction => assert!(apres.x > avant.x, "direction {avant:?} {apres:?}"),
                    _ => assert!(apres.y > avant.y, "aérofrein {avant:?} {apres:?}"),
                }
            }
            assert_eq!(trouves.len(), cotes, "gouverne manquante : {canal:?}");
        }
        // Roulis droite : l'aileron droit monte (angle négatif autour +X) et reste dans [min, max].
        let (min_l, max_l) = ControlSurfaceRole::AileronLeft.default_limits();
        let (_, q_r) = control_surface_pose(
            ControlSurfaceRole::AileronRight,
            Vec3::X,
            min_l,
            max_l,
            1.0,
            0.0,
            0.0,
            0.0,
        );
        let (_, q_l) = control_surface_pose(
            ControlSurfaceRole::AileronLeft,
            Vec3::X,
            min_l,
            max_l,
            1.0,
            0.0,
            0.0,
            0.0,
        );
        assert!(
            q_r.x < -0.10,
            "aileron droit doit braquer vers le haut : {:?}",
            q_r
        );
        assert!(
            q_l.x > 0.10,
            "aileron gauche doit braquer vers le bas : {:?}",
            q_l
        );
    }
}
