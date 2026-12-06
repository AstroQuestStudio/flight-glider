//! Globe 3D interactif de la France seule pour la sélection d'aérodrome et des packs régionaux.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::f64::consts::FRAC_PI_2;

use crate::menu_map::{CONTOUR, Ring, parse_rings};

pub const GLOBE_RADIUS: f32 = 14.0;
const CENTER_LAT: f64 = 46.5;
const CENTER_LON: f64 = 2.5;
const ELEV_SCALE: f32 = 0.000052; // 4800 m -> ~0.25 unités de relief propre et réaliste sur le globe

/// Marqueur sur la caméra 3D du globe.
#[derive(Component)]
pub struct GlobeCamera;

/// Marqueur sur les entités 3D du globe (maillage France, contour, océan, lumière).
#[derive(Component)]
pub struct GlobeEntity;

/// État interactif d'orbite et de zoom du globe 3D France.
#[derive(Resource)]
pub struct GlobeView {
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub target_yaw: f32,
    pub target_pitch: f32,
    pub target_zoom: f32,
    pub dragging: bool,
}

impl Default for GlobeView {
    fn default() -> Self {
        Self {
            yaw: 0.10,
            pitch: -0.28,
            zoom: 1.0,
            target_yaw: 0.10,
            target_pitch: -0.28,
            target_zoom: 1.0,
            dragging: false,
        }
    }
}

impl GlobeView {
    /// Oriente doucement le globe vers un aérodrome (lat, lon) en degrés.
    pub fn focus_on(&mut self, lat: f64, lon: f64) {
        let dlon = ((lon - CENTER_LON) * 0.0174532925) as f32;
        let dlat = ((lat - CENTER_LAT) * 0.0174532925) as f32;
        self.target_yaw = (dlon * 0.85).clamp(-0.65, 0.65);
        self.target_pitch = (-0.28 + dlat * 0.75).clamp(-0.85, 0.35);
    }
}

/// Convertit (lat, lon, altitude_m) en position 3D sur le globe centré sur la France (+Z vers la caméra, +Y nord, +X est).
pub fn lat_lon_to_globe(lat_deg: f64, lon_deg: f64, alt_m: f32) -> Vec3 {
    let lat = lat_deg.to_radians();
    let dlon = (lon_deg - CENTER_LON).to_radians();
    let p = Vec3::new(
        (lat.cos() * dlon.sin()) as f32,
        lat.sin() as f32,
        (lat.cos() * dlon.cos()) as f32,
    );
    let c0 = CENTER_LAT.to_radians().cos() as f32;
    let s0 = CENTER_LAT.to_radians().sin() as f32;
    // Rotation autour de X pour amener (46.5°N, 2.5°E) sur (0, 0, 1).
    let rotated = Vec3::new(p.x, p.y * c0 - p.z * s0, p.y * s0 + p.z * c0);
    rotated * (GLOBE_RADIUS + alt_m * ELEV_SCALE)
}

/// Relief synthétique réaliste des massifs français (mètres) pour le globe 3D.
pub fn france_elevation_m(lat: f64, lon: f64) -> f32 {
    let gauss = |clat: f64, clon: f64, slat: f64, slon: f64, amp: f32| -> f32 {
        let dla = (lat - clat) / slat;
        let dlo = (lon - clon) / slon;
        amp * (-0.5 * (dla * dla + dlo * dlo)).exp() as f32
    };
    // Crêtes douces multi-octaves (sans aliasing sur la grille 148×148).
    let r1 = 1.0 - ((lat * 3.8 + lon * 2.9).sin() * (lat * 2.6 - lon * 4.1).cos()).abs() as f32;
    let r2 = 0.5 + 0.5 * ((lat * 7.5 - lon * 6.2).sin()) as f32;
    let detail = (0.68 + 0.22 * r1 + 0.14 * r2).clamp(0.55, 1.08);

    // Alpes (Mont-Blanc, Vanoise, Écrins, Mercantour)
    let alpes = gauss(45.83, 6.86, 0.55, 0.65, 4200.0)
        + gauss(45.05, 6.35, 0.65, 0.70, 3400.0)
        + gauss(44.25, 6.55, 0.55, 0.65, 2800.0);
    // Pyrénées
    let pyrenees = gauss(42.72, 0.35, 0.32, 1.55, 3100.0)
        + gauss(42.58, 1.75, 0.28, 0.85, 2500.0);
    // Massif Central (Sancy, Cantal, Cévennes)
    let mc = gauss(45.35, 2.85, 0.75, 0.85, 1650.0)
        + gauss(44.45, 3.75, 0.45, 0.55, 1350.0);
    // Jura & Vosges
    let jura = gauss(46.65, 6.15, 0.60, 0.45, 1450.0);
    let vosges = gauss(48.05, 7.05, 0.42, 0.30, 1250.0);
    // Corse (Monte Cinto)
    let corse = gauss(42.28, 9.02, 0.45, 0.28, 2500.0);
    // Bretagne / Normandie légères
    let armorique = gauss(48.35, -3.1, 0.50, 0.90, 340.0);

    let base = (alpes + pyrenees + mc + jura + vosges + corse + armorique) * detail;
    // Coupure douce dans la vallée du Rhône (lon ~4.8)
    let rhone_dip = 1.0 - 0.55 * (-((lon - 4.78) / 0.28).powi(2) - ((lat - 45.0) / 1.4).powi(2)).exp() as f32;
    (base * rhone_dip + 45.0).clamp(15.0, 4810.0)
}

fn point_in_ring(lon: f64, lat: f64, pts: &[(f64, f64)]) -> bool {
    let mut inside = false;
    let n = pts.len();
    let mut j = n.saturating_sub(1);
    for i in 0..n {
        let (xi, yi) = pts[i];
        let (xj, yj) = pts[j];
        if ((yi > lat) != (yj > lat)) && (lon < (xj - xi) * (lat - yi) / (yj - yi + 1e-12) + xi) {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn point_in_france(lon: f64, lat: f64, rings: &[Ring]) -> bool {
    rings.iter().any(|r| point_in_ring(lon, lat, &r.pts))
}

fn hypsometric_color(elev_m: f32) -> [f32; 4] {
    if elev_m > 2250.0 {
        // Neige et névés alpins
        let t = ((elev_m - 2250.0) / 900.0).clamp(0.0, 1.0);
        [
            0.78 + 0.19 * t,
            0.82 + 0.16 * t,
            0.88 + 0.11 * t,
            1.0,
        ]
    } else if elev_m > 1450.0 {
        // Roche calcaire / granit d'altitude
        let t = ((elev_m - 1450.0) / 800.0).clamp(0.0, 1.0);
        [
            0.22 + 0.24 * t,
            0.30 + 0.14 * t,
            0.20 + 0.20 * t,
            1.0,
        ]
    } else if elev_m > 480.0 {
        // Collines & forêts de moyenne montagne
        let t = ((elev_m - 480.0) / 970.0).clamp(0.0, 1.0);
        [
            0.12 + 0.08 * t,
            0.30 - 0.03 * t,
            0.16 + 0.02 * t,
            1.0,
        ]
    } else {
        // Plaines & vallées françaises
        let t = (elev_m / 480.0).clamp(0.0, 1.0);
        [
            0.13 + 0.04 * t,
            0.34 - 0.04 * t,
            0.21 - 0.03 * t,
            1.0,
        ]
    }
}

/// Construit le maillage 3D de la France seule sculptée en relief sur le globe.
pub fn build_france_relief_mesh() -> Mesh {
    let rings = parse_rings(CONTOUR);
    let nx = 220usize;
    let ny = 220usize;
    let (lon_min, lon_max) = (-5.5_f64, 9.8_f64);
    let (lat_min, lat_max) = (41.2_f64, 51.3_f64);

    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut colors: Vec<[f32; 4]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    let mut grid_idx = vec![u32::MAX; (nx + 1) * (ny + 1)];

    let mut inside = vec![false; (nx + 1) * (ny + 1)];
    let mut elevs = vec![0.0f32; (nx + 1) * (ny + 1)];

    for iy in 0..=ny {
        let lat = lat_min + (lat_max - lat_min) * (iy as f64 / ny as f64);
        for ix in 0..=nx {
            let lon = lon_min + (lon_max - lon_min) * (ix as f64 / nx as f64);
            let k = iy * (nx + 1) + ix;
            if point_in_france(lon, lat, &rings) {
                inside[k] = true;
                elevs[k] = france_elevation_m(lat, lon);
            }
        }
    }

    // Garde aussi la bordure côtière à 1 cellule pour des triangles propres sans trous.
    let mut keep = inside.clone();
    for iy in 0..=ny {
        for ix in 0..=nx {
            let k = iy * (nx + 1) + ix;
            if inside[k] {
                continue;
            }
            let near = (ix > 0 && inside[k - 1])
                || (ix < nx && inside[k + 1])
                || (iy > 0 && inside[k - (nx + 1)])
                || (iy < ny && inside[k + (nx + 1)]);
            if near {
                keep[k] = true;
                elevs[k] = 5.0;
            }
        }
    }

    for iy in 0..=ny {
        let lat = lat_min + (lat_max - lat_min) * (iy as f64 / ny as f64);
        for ix in 0..=nx {
            let lon = lon_min + (lon_max - lon_min) * (ix as f64 / nx as f64);
            let k = iy * (nx + 1) + ix;
            if !keep[k] {
                continue;
            }
            let e = elevs[k];
            let p = lat_lon_to_globe(lat, lon, e);
            // Normale locale par différences finies sur le relief.
            let dl = 0.04;
            let px = lat_lon_to_globe(lat, lon + dl, france_elevation_m(lat, lon + dl));
            let py = lat_lon_to_globe(lat + dl, lon, france_elevation_m(lat + dl, lon));
            let n = (px - p).cross(py - p).normalize_or_zero();
            let n = if n.dot(p) < 0.0 { -n } else { n };

            grid_idx[k] = positions.len() as u32;
            positions.push(p.into());
            normals.push(n.into());
            let u = ((lon - lon_min) / (lon_max - lon_min)) as f32;
            let v = ((lat_max - lat) / (lat_max - lat_min)) as f32;
            uvs.push([u, v]);
            colors.push(if inside[k] {
                hypsometric_color(e)
            } else {
                [0.08, 0.22, 0.30, 1.0]
            });
        }
    }

    for iy in 0..ny {
        for ix in 0..nx {
            let a = grid_idx[iy * (nx + 1) + ix];
            let b = grid_idx[iy * (nx + 1) + ix + 1];
            let c = grid_idx[(iy + 1) * (nx + 1) + ix];
            let d = grid_idx[(iy + 1) * (nx + 1) + ix + 1];
            if a != u32::MAX && b != u32::MAX && c != u32::MAX && d != u32::MAX {
                indices.extend([a, b, d, a, d, c]);
            }
        }
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// Construit le ruban lumineux du contour officiel de la France (Métropole + Corse) sur le globe 3D.
pub fn build_france_border_mesh() -> Mesh {
    let rings = parse_rings(CONTOUR);
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    for ring in &rings {
        let m = ring.pts.len();
        if m < 3 {
            continue;
        }
        for i in 0..m {
            let (lo0, la0) = ring.pts[i];
            let (lo1, la1) = ring.pts[(i + 1) % m];
            let p0 = lat_lon_to_globe(la0, lo0, 65.0);
            let p1 = lat_lon_to_globe(la1, lo1, 65.0);
            let dir = (p1 - p0).normalize_or_zero();
            let up = p0.normalize_or_zero();
            let side = dir.cross(up).normalize_or_zero() * 0.022;
            let base = positions.len() as u32;
            positions.push((p0 - side).into());
            positions.push((p0 + side).into());
            positions.push((p1 + side).into());
            positions.push((p1 - side).into());
            for _ in 0..4 {
                normals.push(up.into());
            }
            indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// Marqueur du maillage de la France sur le globe 3D (pour y appliquer la texture satellite IGN HD).
#[derive(Component)]
pub struct GlobeFranceMesh;

/// État de chargement asynchrone de la texture satellite IGN du Globe France 3D.
#[derive(Resource)]
pub struct GlobeOrthoState {
    pub mesh: Handle<Mesh>,
    pub mat: Handle<StandardMaterial>,
    pub path: std::sync::Arc<std::sync::Mutex<Option<std::path::PathBuf>>>,
    pub ready: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub applied: bool,
}

/// Spawne les entités du globe 3D France (inactif hors `Screen::Zone`).
pub fn spawn_globe_scene(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    // Caméra 3D du globe (ordre -1 pour dessiner sous l'UI Camera2d).
    commands.spawn((
        GlobeCamera,
        GlobeEntity,
        Camera3d::default(),
        Camera {
            order: -1,
            is_active: false,
            clear_color: ClearColorConfig::Custom(Color::srgb(0.020, 0.036, 0.072)),
            ..default()
        },
        Transform::from_xyz(0.0, 0.0, GLOBE_RADIUS + 4.5).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    // Océan / calotte orbitale sombre sous la France (courbure de la Terre).
    commands.spawn((
        GlobeEntity,
        Mesh3d(meshes.add(Sphere::new(GLOBE_RADIUS - 0.015).mesh().uv(64, 48))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.032, 0.068, 0.135),
            perceptual_roughness: 0.78,
            metallic: 0.08,
            ..default()
        })),
        Transform::default(),
    ));

    // Relief 3D de la France seule.
    let france_mesh = meshes.add(build_france_relief_mesh());
    let france_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.76,
        metallic: 0.02,
        ..default()
    });
    commands.spawn((
        GlobeEntity,
        GlobeFranceMesh,
        Mesh3d(france_mesh.clone()),
        MeshMaterial3d(france_mat.clone()),
        Transform::default(),
    ));
    let shared_path = std::sync::Arc::new(std::sync::Mutex::new(None));
    let shared_ready = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let p_clone = std::sync::Arc::clone(&shared_path);
    let r_clone = std::sync::Arc::clone(&shared_ready);
    std::thread::spawn(move || {
        let res = crate::ign_stream::ensure_france_globe_ortho();
        if let Ok(mut guard) = p_clone.lock() {
            *guard = res;
        }
        r_clone.store(true, std::sync::atomic::Ordering::Release);
    });
    commands.insert_resource(GlobeOrthoState {
        mesh: france_mesh,
        mat: france_mat,
        path: shared_path,
        ready: shared_ready,
        applied: false,
    });

    // Contour lumineux de la France.
    commands.spawn((
        GlobeEntity,
        Mesh3d(meshes.add(build_france_border_mesh())),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.55, 0.90, 1.0),
            emissive: LinearRgba::rgb(0.35, 0.78, 1.05),
            unlit: true,
            ..default()
        })),
        Transform::default(),
    ));

    // Soleil rasant pour sculpter Alpes, Pyrénées et Massif Central.
    commands.spawn((
        GlobeEntity,
        DirectionalLight {
            illuminance: 14_000.0,
            color: Color::srgb(1.0, 0.96, 0.90),
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(
            EulerRot::YXZ,
            0.75,
            -0.55,
            0.0,
        )),
    ));

    // Lumière d'ambiance bleutée orbitale.
    commands.spawn((
        GlobeEntity,
        AmbientLight {
            color: Color::srgb(0.50, 0.70, 0.95),
            brightness: 420.0,
            affects_lightmapped_meshes: false,
        },
    ));
}

/// Calcule la position et l'orientation de la caméra orbitale centrée sur la droite de l'écran.
pub fn globe_camera_transform(view: &GlobeView) -> Transform {
    let dist = (3.65 / view.zoom.clamp(0.45, 2.8)).clamp(1.15, 7.2);
    let rot = Quat::from_euler(EulerRot::YXZ, view.yaw, view.pitch, 0.0);
    // Point visé légèrement décalé à l'ouest/sud-ouest pour cadrer toute la France + la Corse dans la partie droite.
    let look_target = lat_lon_to_globe(CENTER_LAT - 0.45, CENTER_LON - 1.50, 0.0);
    let dir = (rot * Vec3::Z).normalize();
    let cam_pos = look_target + dir * dist;
    Transform::from_translation(cam_pos).looking_at(look_target, Vec3::Y)
}

pub fn globe_ortho_tick(
    state: Option<ResMut<GlobeOrthoState>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(mut state) = state else {
        return;
    };
    if state.applied || !state.ready.load(std::sync::atomic::Ordering::Acquire) {
        return;
    }
    state.applied = true;
    let Some(path) = state.path.lock().ok().and_then(|mut g| g.take()) else {
        return;
    };
    let Ok(dyn_img) = image::open(&path) else {
        return;
    };
    let tex = images.add(Image::from_dynamic(dyn_img, true, RenderAssetUsages::default()));
    if let Some(mut mat) = materials.get_mut(&state.mat) {
        mat.base_color_texture = Some(tex);
        mat.base_color = Color::srgb(1.12, 1.12, 1.10);
    }
    // Remplace les couleurs sombres de secours par un blanc neutre pour révéler l'orthophoto IGN HD.
    if let Some(mut mesh) = meshes.get_mut(&state.mesh)
        && let Some(bevy::mesh::VertexAttributeValues::Float32x4(cols)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_COLOR)
    {
        for c in cols.iter_mut() {
            *c = [0.95, 0.96, 0.98, 1.0];
        }
    }
}

pub fn _unused_half_pi_marker() -> f64 {
    FRAC_PI_2
}
