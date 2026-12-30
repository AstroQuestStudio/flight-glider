//! Éléments 3D de l'aérodrome de Lyon-Corbas (LFHJ) : manche à air animée par le vent réel de l'atmosphère,
//! balises latérales de piste 18/36 et aire d'attente texturée.
//!
//! Chaque objet est placé en coordonnées locales Lambert-93 par rapport à `RenderOrigin` et suit l'altitude réelle
//! du terrain (`TerrainSeed::ground`).

use bevy::{
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use fg_sim::fg_base::DVec3;

use crate::{Clock, RenderOrigin, TerrainSeed, to_render};

#[derive(Component)]
pub struct WindsockPivot {
    pub local_pos: DVec3,
}

#[derive(Component)]
pub struct AirfieldProp {
    pub local_pos: DVec3,
}

#[derive(Component, Clone, Copy)]
pub struct AiTrafficGlider {
    pub center_xy: (f64, f64),
    pub ground_z: f64,
    pub radius_m: f64,
    pub speed_ms: f64,
    pub alt_agl: f64,
    pub phase_off: f64,
}

/// Position et orientation d'un planeur IA en circuit/spirale d'attente à bonne séparation verticale.
pub fn ai_circuit_pose(
    time_s: f64,
    center_xy: (f64, f64),
    ground_z: f64,
    radius_m: f64,
    speed_ms: f64,
    alt_agl: f64,
    phase_off: f64,
) -> (DVec3, Quat) {
    let r = radius_m.max(300.0);
    let omega = speed_ms / r;
    let theta = phase_off + time_s * omega;
    let px = center_xy.0 + r * theta.cos();
    let py = center_xy.1 + r * theta.sin();
    let pz = ground_z + alt_agl.max(250.0) + 18.0 * (theta * 2.0).sin();

    // Vecteur vitesse tangentiel en coordonnées locales (+X est, +Y nord) -> repère rendu (+X, +Y, -Z).
    let vx = -speed_ms * theta.sin();
    let vy = speed_ms * theta.cos();
    let fwd = Vec3::new(vx as f32, 0.0, (-vy) as f32).normalize_or(Vec3::NEG_Z);
    let yaw = (-fwd.x).atan2(-fwd.z);
    let bank = (speed_ms * speed_ms / (r * 9.81)).atan().clamp(0.18, 0.62) as f32;
    let rot = Quat::from_rotation_y(yaw) * Quat::from_rotation_z(-bank);
    (DVec3::new(px, py, pz), rot)
}

#[derive(Clone, Debug)]
pub struct RunwaySpec {
    #[allow(dead_code)] // identifiants conservés pour l'affichage futur
    pub ident: String,
    #[allow(dead_code)] // identifiants conservés pour l'affichage futur
    pub le_ident: String,
    #[allow(dead_code)] // identifiants conservés pour l'affichage futur
    pub he_ident: String,
    pub length_m: f64,
    pub width_m: f64,
    pub paved: bool,
    pub le_lat: f64,
    pub le_lon: f64,
    pub he_lat: f64,
    pub he_lon: f64,
}

const PISTES_CSV: &str = include_str!("../../../assets/carte/pistes_fr.csv");
/// Reste du monde : OurAirports `runways.csv` (domaine public), mêmes colonnes.
const PISTES_MONDE_CSV: &str = include_str!("../../../assets/carte/pistes_monde.csv");

pub fn parse_runways(ident: &str) -> Vec<RunwaySpec> {
    // « LFMX@44.12_6.04 » : départ en vol placé ailleurs que sur l'aérodrome, les pistes restent les siennes.
    let ident = ident.split('@').next().unwrap_or_default();
    let target = ident.trim().to_ascii_uppercase();
    // Une fiche d'aérodrome, relevée sur place, passe avant la base mondiale.
    if let Some((a, b, largeur)) = crate::aerodrome::charger(&target).and_then(|f| f.piste) {
        let (x, y) = crate::monde_stream::local_site(a, b.0, b.1);
        return vec![RunwaySpec {
            ident: target,
            le_ident: String::new(),
            he_ident: String::new(),
            length_m: x.hypot(y),
            width_m: largeur,
            paved: false,
            le_lat: a.0,
            le_lon: a.1,
            he_lat: b.0,
            he_lon: b.1,
        }];
    }
    let fr = runways_in(PISTES_CSV, &target);
    if fr.is_empty() {
        runways_in(PISTES_MONDE_CSV, &target)
    } else {
        fr
    }
}

/// Départ au sol : seuil de la piste la plus longue, face au vent, et cap du cœur (0 = est, sens trigonométrique).
/// `wind` est la vitesse de l'air (vers où il souffle). `None` si aucune piste n'est connue pour le terrain.
pub fn depart_sur_piste(
    ident: &str,
    site: (f64, f64),
    wind: (f64, f64),
) -> Option<((f64, f64), f64)> {
    // Marge derrière le planeur : le seuil reste visible et la roue de queue est sur la piste.
    const RETRAIT_M: f64 = 40.0;
    let piste = parse_runways(ident)
        .into_iter()
        .max_by(|a, b| a.length_m.total_cmp(&b.length_m))?;
    let le = crate::monde_stream::local_site(site, piste.le_lat, piste.le_lon);
    let he = crate::monde_stream::local_site(site, piste.he_lat, piste.he_lon);
    let longueur = (he.0 - le.0).hypot(he.1 - le.1);
    if longueur < 2.0 * RETRAIT_M {
        return None;
    }
    let mut u = ((he.0 - le.0) / longueur, (he.1 - le.1) / longueur);
    let mut seuil = le;
    if wind.0 * u.0 + wind.1 * u.1 > 0.0 {
        u = (-u.0, -u.1);
        seuil = he;
    }
    Some((
        (seuil.0 + u.0 * RETRAIT_M, seuil.1 + u.1 * RETRAIT_M),
        u.1.atan2(u.0),
    ))
}

#[cfg(test)]
mod tests_depart {
    use super::*;

    #[test]
    fn on_decolle_dans_l_axe_et_face_au_vent() {
        let site = (46.534_10, 9.884_11);
        let (p, cap) = depart_sur_piste("LSZS", site, (0.0, -5.0)).expect("piste de Samedan");
        // Vent venant du nord : on part vers le nord-est (piste 03), depuis l'extrémité sud.
        assert!(cap.sin() > 0.5 && p.1 < 0.0, "{p:?} {cap}");
        let (q, inverse) = depart_sur_piste("LSZS", site, (0.0, 5.0)).unwrap();
        assert!(inverse.sin() < -0.5 && q.1 > 0.0, "{q:?} {inverse}");
        assert!(depart_sur_piste("ZZZZ", site, (0.0, 0.0)).is_none());
    }
}

/// Bande occupée par une piste, en repère local (axe `a` → `b`) : rien ne doit y pousser.
#[derive(Clone, Copy, Debug)]
pub struct Emprise {
    a: (f64, f64),
    b: (f64, f64),
    demi_largeur: f64,
}

impl Emprise {
    /// Le point est à moins de `marge` m de l'axe de la piste : terrain d'aviation, tenu tondu.
    pub fn proche(&self, x: f64, y: f64, marge: f64) -> bool {
        let (dx, dy) = (self.b.0 - self.a.0, self.b.1 - self.a.1);
        let l2 = (dx * dx + dy * dy).max(1e-9);
        let k = (((x - self.a.0) * dx + (y - self.a.1) * dy) / l2).clamp(0.0, 1.0);
        (x - self.a.0 - k * dx).hypot(y - self.a.1 - k * dy) <= marge
    }

    pub fn demi_largeur(&self) -> f64 {
        self.demi_largeur
    }

    pub fn contient(&self, x: f64, y: f64) -> bool {
        let (dx, dy) = (self.b.0 - self.a.0, self.b.1 - self.a.1);
        let l2 = dx * dx + dy * dy;
        if l2 <= 0.0 {
            return false;
        }
        let k = ((x - self.a.0) * dx + (y - self.a.1) * dy) / l2;
        let ecart = ((x - self.a.0) * dy - (y - self.a.1) * dx).abs() / l2.sqrt();
        (0.0..=1.0).contains(&k) && ecart <= self.demi_largeur
    }
}

/// Emprises des pistes dessinées par [`setup`], avec 1 m de marge (piste par défaut 18/36 si aucune n'est connue).
pub fn emprises(ident: &str, site: (f64, f64)) -> Vec<Emprise> {
    const MARGE_M: f64 = 1.0;
    let pistes: Vec<Emprise> = parse_runways(ident)
        .iter()
        .map(|r| emprise(r, site, MARGE_M))
        .collect();
    if pistes.is_empty() {
        return vec![Emprise {
            a: (0.0, -450.0),
            b: (0.0, 450.0),
            demi_largeur: 12.0 + MARGE_M,
        }];
    }
    pistes
}

fn emprise(r: &RunwaySpec, site: (f64, f64), marge: f64) -> Emprise {
    Emprise {
        a: crate::monde_stream::local_site(site, r.le_lat, r.le_lon),
        b: crate::monde_stream::local_site(site, r.he_lat, r.he_lon),
        demi_largeur: 0.5 * r.width_m.clamp(18.0, 120.0) + marge,
    }
}

/// Les seules pistes revêtues : rien n'y pousse. Une piste en herbe garde ses brins, tondus.
pub fn emprises_revetues(ident: &str, site: (f64, f64)) -> Vec<Emprise> {
    parse_runways(ident)
        .iter()
        .filter(|r| r.paved)
        .map(|r| emprise(r, site, 1.0))
        .collect()
}

#[cfg(test)]
mod tests_emprise {
    use super::*;

    #[test]
    fn l_emprise_couvre_la_piste_et_pas_ses_abords() {
        let site = (46.534_10, 9.884_11);
        let pistes = emprises("LSZS", site);
        let (p, cap) = depart_sur_piste("LSZS", site, (0.0, -5.0)).expect("piste de Samedan");
        let dedans = |x: f64, y: f64| pistes.iter().any(|e| e.contient(x, y));
        assert!(dedans(p.0, p.1));
        // 100 m à côté de l'axe : hors de toute bande.
        assert!(!dedans(p.0 - 100.0 * cap.sin(), p.1 + 100.0 * cap.cos()));
        // Terrain inconnu : la piste par défaut.
        assert!(emprises("ZZZZ", site)[0].contient(5.0, 100.0));
    }
}

fn runways_in(csv: &str, target: &str) -> Vec<RunwaySpec> {
    csv.lines()
        .skip(1)
        .filter_map(|line| {
            let cols: Vec<&str> = line.split(',').collect();
            if cols.len() < 11 || cols[0].trim() != target {
                return None;
            }
            Some(RunwaySpec {
                ident: cols[0].trim().to_string(),
                le_ident: cols[1].trim().to_string(),
                he_ident: cols[2].trim().to_string(),
                length_m: cols[3].parse().ok()?,
                width_m: cols[4].parse().ok()?,
                paved: cols[5].trim() == "ASP",
                le_lat: cols[7].parse().ok()?,
                le_lon: cols[8].parse().ok()?,
                he_lat: cols[9].parse().ok()?,
                he_lon: cols[10].parse().ok()?,
            })
        })
        .collect()
}

fn load_gen_texture(
    images: &mut Assets<Image>,
    path: &str,
    fallback_rgba: [u8; 4],
) -> Handle<Image> {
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
            TextureFormat::Rgba8UnormSrgb,
            bevy::asset::RenderAssetUsages::RENDER_WORLD,
        );
        im.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::Repeat,
            address_mode_v: ImageAddressMode::Repeat,
            ..ImageSamplerDescriptor::linear()
        });
        return images.add(im);
    }
    images.add(Image::new(
        Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        fallback_rgba.to_vec(),
        TextureFormat::Rgba8UnormSrgb,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    ))
}

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    ts: Res<TerrainSeed>,
    args: Res<crate::Args>,
) {
    let (ident, site_lat, site_lon) = args
        .lancement
        .stream_site
        .as_ref()
        .map(|(id, la, lo)| (id.as_str(), *la, *lo))
        .unwrap_or(("LFHJ", 45.654, 4.909));

    // Terrain relevé sur place : ses balises, sa manche, ses hangars et ses appareils remplacent le décor générique.
    let fiche = crate::aerodrome::charger(ident);
    if let Some(f) = &fiche {
        crate::aerodrome::poser(
            &mut commands,
            &mut meshes,
            &mut materials,
            &mut images,
            &ts,
            (site_lat, site_lon),
            f,
        );
    }

    // 1. Manche à air près du seuil (visible dès le roulage).
    let sock_tex = load_gen_texture(
        &mut images,
        "assets/textures/gen/manche_a_air.jpg",
        [240, 100, 20, 255],
    );
    let sock_mat = materials.add(StandardMaterial {
        base_color_texture: Some(sock_tex),
        perceptual_roughness: 0.75,
        cull_mode: None,
        double_sided: true,
        ..default()
    });
    let mast_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.90, 0.90, 0.92),
        perceptual_roughness: 0.4,
        metallic: 0.3,
        ..default()
    });

    if fiche.as_ref().is_none_or(|f| f.manche_a_air.is_none()) {
        let (sx, sy) = (-26.0, 45.0);
        let sz = ts.ground.height(sx, sy);
        let mast_mesh = meshes.add(Cylinder::new(0.08, 6.5));
        commands.spawn((
            Mesh3d(mast_mesh),
            MeshMaterial3d(mast_mat),
            Transform::default(),
            AirfieldProp {
                local_pos: DVec3::new(sx, sy, sz + 3.25),
            },
        ));

        let sock_mesh = meshes.add(Cone::new(0.42, 2.6));
        commands.spawn((
            Mesh3d(sock_mesh),
            MeshMaterial3d(sock_mat),
            Transform::default(),
            WindsockPivot {
                local_pos: DVec3::new(sx, sy, sz + 6.3),
            },
        ));
    }

    // 2. Pistes réelles de l'aérodrome (OurAirports France) suivies au plus près du relief local.
    let runway_tex = load_gen_texture(
        &mut images,
        "assets/textures/gen/piste_asphalte_marquage.jpg",
        [60, 60, 62, 255],
    );
    let paved_mat = materials.add(StandardMaterial {
        base_color_texture: Some(runway_tex.clone()),
        perceptual_roughness: 0.85,
        ..default()
    });
    let grass_strip_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.24, 0.36, 0.16),
        perceptual_roughness: 0.92,
        ..default()
    });
    let white_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.95, 0.95, 0.96),
        perceptual_roughness: 0.6,
        ..default()
    });
    let orange_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.96, 0.42, 0.06),
        perceptual_roughness: 0.6,
        ..default()
    });
    let cone_mesh = meshes.add(Cone::new(0.35, 0.55));

    let runways = parse_runways(ident);
    let mut primary_center = (0.0_f64, 0.0_f64);
    let mut primary_dir = (0.0_f64, 1.0_f64);
    let mut primary_width = 24.0_f64;

    if let (Some(rwy), true) = (runways.first(), fiche.is_some()) {
        // La photo montre la bande : rien n'est dessiné par-dessus.
        let site = (site_lat, site_lon);
        let (p0x, p0y) = crate::monde_stream::local_site(site, rwy.le_lat, rwy.le_lon);
        let (p1x, p1y) = crate::monde_stream::local_site(site, rwy.he_lat, rwy.he_lon);
        primary_center = ((p0x + p1x) * 0.5, (p0y + p1y) * 0.5);
        if !rwy.paved {
            commands.insert_resource(crate::ground_detail::BandeTondue {
                a: (p0x, p0y),
                b: (p1x, p1y),
                largeur: rwy.width_m,
                appareils: fiche
                    .iter()
                    .flat_map(|f| &f.stationnement)
                    .map(|s| crate::monde_stream::local_site(site, s.p.0, s.p.1))
                    .collect(),
            });
        }
    } else if runways.is_empty() {
        // Piste par défaut 18/36 (900 × 24 m) centrée sur l'aérodrome.
        let seg_mesh = meshes.add(Cuboid::new(24.0, 0.08, 90.0));
        for i in -5..5 {
            let y = (i as f64 + 0.5) * 90.0;
            let z = ts.ground.height(0.0, y);
            commands.spawn((
                Mesh3d(seg_mesh.clone()),
                MeshMaterial3d(paved_mat.clone()),
                Transform::default(),
                AirfieldProp {
                    local_pos: DVec3::new(0.0, y, z + 0.04),
                },
            ));
        }
        for step in -4i32..=4 {
            let y = (step as f64) * 100.0;
            for &x in &[-14.0_f64, 14.0_f64] {
                let z = ts.ground.height(x, y);
                let mat = if step.abs() >= 4 {
                    orange_mat.clone()
                } else {
                    white_mat.clone()
                };
                commands.spawn((
                    Mesh3d(cone_mesh.clone()),
                    MeshMaterial3d(mat),
                    Transform::default(),
                    AirfieldProp {
                        local_pos: DVec3::new(x, y, z + 0.25),
                    },
                ));
            }
        }
    } else {
        for (idx, rwy) in runways.iter().enumerate() {
            let site = (site_lat, site_lon);
            let (p0x, p0y) = crate::monde_stream::local_site(site, rwy.le_lat, rwy.le_lon);
            let (p1x, p1y) = crate::monde_stream::local_site(site, rwy.he_lat, rwy.he_lon);
            let dx = p1x - p0x;
            let dy = p1y - p0y;
            let len = dx.hypot(dy).max(rwy.length_m).max(200.0);
            let ux = dx / len;
            let uy = dy / len;
            let nx = -uy;
            let ny = ux;
            // En repère rendu (+X est, -Z nord), l'axe Z local pointe vers (0, 0, -1) après rotation Y(yaw).
            let yaw = (-ux).atan2(uy) as f32;
            let rot = Quat::from_rotation_y(yaw);
            if idx == 0 {
                primary_center = ((p0x + p1x) * 0.5, (p0y + p1y) * 0.5);
                primary_dir = (ux, uy);
                primary_width = rwy.width_m.clamp(18.0, 48.0);
            }
            let segs = (len / 80.0).ceil().max(2.0) as usize;
            let seg_len = len / segs as f64;
            let wid = rwy.width_m.clamp(18.0, 48.0);
            let seg_mesh = meshes.add(Cuboid::new(wid as f32, 0.09, seg_len as f32));
            let mat = if rwy.paved {
                paved_mat.clone()
            } else {
                grass_strip_mat.clone()
            };
            for s in 0..segs {
                let frac = (s as f64 + 0.5) / segs as f64;
                let rx = p0x + dx * frac;
                let ry = p0y + dy * frac;
                // Chaque tronçon suit la pente entre ses deux bouts : posé à plat, il disparaît à moitié dans le sol.
                let h = seg_len * 0.5;
                let z0 = ts.ground.height(rx - ux * h, ry - uy * h);
                let z1 = ts.ground.height(rx + ux * h, ry + uy * h);
                let pente = (z1 - z0).atan2(seg_len) as f32;
                commands.spawn((
                    Mesh3d(seg_mesh.clone()),
                    MeshMaterial3d(mat.clone()),
                    Transform::from_rotation(rot * Quat::from_rotation_x(pente)),
                    AirfieldProp {
                        local_pos: DVec3::new(rx, ry, 0.5 * (z0 + z1) + 0.07),
                    },
                ));
            }
            let marker_steps = (len / 100.0).floor().max(2.0) as usize;
            for s in 0..=marker_steps {
                let frac = s as f64 / marker_steps as f64;
                let mx = p0x + dx * frac;
                let my = p0y + dy * frac;
                let edge = wid * 0.5 + 1.5;
                let m_mat = if s == 0 || s == marker_steps {
                    orange_mat.clone()
                } else {
                    white_mat.clone()
                };
                for sign in [-1.0_f64, 1.0_f64] {
                    let cx = mx + nx * edge * sign;
                    let cy = my + ny * edge * sign;
                    let cz = ts.ground.height(cx, cy);
                    commands.spawn((
                        Mesh3d(cone_mesh.clone()),
                        MeshMaterial3d(m_mat.clone()),
                        Transform::default(),
                        AirfieldProp {
                            local_pos: DVec3::new(cx, cy, cz + 0.25),
                        },
                    ));
                }
            }

            // Marquages peints réalistes sur pistes revêtues : axe central, peignes de seuil et raquettes.
            if rwy.paved {
                let dash_mesh = meshes.add(Cuboid::new(0.45, 0.02, 22.0));
                let dash_steps = (len / 50.0).floor().max(2.0) as usize;
                for s in 1..dash_steps {
                    let frac = s as f64 / dash_steps as f64;
                    let rx = p0x + dx * frac;
                    let ry = p0y + dy * frac;
                    let rz = ts.ground.height(rx, ry);
                    commands.spawn((
                        Mesh3d(dash_mesh.clone()),
                        MeshMaterial3d(white_mat.clone()),
                        Transform::from_rotation(rot),
                        AirfieldProp {
                            local_pos: DVec3::new(rx, ry, rz + 0.13),
                        },
                    ));
                }
                let bar_mesh = meshes.add(Cuboid::new(1.3, 0.02, 24.0));
                let bar_count = ((wid * 0.36) as i32).clamp(2, 5);
                let pad_mesh = meshes.add(Cuboid::new(wid as f32 * 1.35, 0.08, 28.0));
                for end_frac in [0.025_f64, 0.975_f64] {
                    let ex = p0x + dx * end_frac;
                    let ey = p0y + dy * end_frac;
                    // Raquette de demi-tour pavée au seuil de piste (NG-30 Saint-Auban / Corbas).
                    let (px, py) = (ex + nx * (wid * 0.25), ey + ny * (wid * 0.25));
                    let pz = ts.ground.height(px, py);
                    commands.spawn((
                        Mesh3d(pad_mesh.clone()),
                        MeshMaterial3d(paved_mat.clone()),
                        Transform::from_rotation(rot),
                        AirfieldProp {
                            local_pos: DVec3::new(px, py, pz + 0.045),
                        },
                    ));
                    for b in -bar_count..=bar_count {
                        if b == 0 {
                            continue;
                        }
                        let off = b as f64 * 2.4;
                        let bx = ex + nx * off;
                        let by = ey + ny * off;
                        let bz = ts.ground.height(bx, by);
                        commands.spawn((
                            Mesh3d(bar_mesh.clone()),
                            MeshMaterial3d(white_mat.clone()),
                            Transform::from_rotation(rot),
                            AirfieldProp {
                                local_pos: DVec3::new(bx, by, bz + 0.13),
                            },
                        ));
                    }
                }
            }
        }
    }

    // 3. Infrastructures du club : hangar vélivole, tour de contrôle et 2 planeurs parqués près de la piste principale.
    let (ux, uy) = primary_dir;
    let (nx, ny) = (-uy, ux);
    let side_dist = primary_width * 0.5 + 34.0;
    let (hx, hy) = (
        primary_center.0 + nx * side_dist,
        primary_center.1 + ny * side_dist,
    );
    let hz = ts.ground.height(hx, hy);
    let club_yaw = (-ux).atan2(uy) as f32;
    let club_rot = Quat::from_rotation_y(club_yaw);

    let wall_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.84, 0.84, 0.82),
        perceptual_roughness: 0.78,
        ..default()
    });
    let roof_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.32, 0.36, 0.42),
        perceptual_roughness: 0.65,
        metallic: 0.25,
        ..default()
    });
    let glass_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.14, 0.28, 0.42),
        perceptual_roughness: 0.12,
        reflectance: 0.90,
        ..default()
    });
    if fiche.is_none() {
        // Hangar principal ouvert côté piste (3 murs + grande baie ouverte 22 m) + tablier béton.
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(38.0, 0.10, 30.0))),
            MeshMaterial3d(paved_mat),
            Transform::from_rotation(club_rot),
            AirfieldProp {
                local_pos: DVec3::new(hx - nx * 7.0, hy - ny * 7.0, hz + 0.05),
            },
        ));
        // Mur arrière + deux murs latéraux (laisse la façade vers la piste grande ouverte).
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(0.45, 5.4, 28.0))),
            MeshMaterial3d(wall_mat.clone()),
            Transform::from_rotation(club_rot),
            AirfieldProp {
                local_pos: DVec3::new(hx + nx * 9.0, hy + ny * 9.0, hz + 2.7),
            },
        ));
        for end_sign in [-1.0_f64, 1.0_f64] {
            commands.spawn((
                Mesh3d(meshes.add(Cuboid::new(18.0, 5.4, 0.45))),
                MeshMaterial3d(wall_mat.clone()),
                Transform::from_rotation(club_rot),
                AirfieldProp {
                    local_pos: DVec3::new(
                        hx + ux * 13.8 * end_sign,
                        hy + uy * 13.8 * end_sign,
                        hz + 2.7,
                    ),
                },
            ));
        }
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(19.6, 0.6, 29.4))),
            MeshMaterial3d(roof_mat),
            Transform::from_rotation(club_rot),
            AirfieldProp {
                local_pos: DVec3::new(hx, hy, hz + 5.7),
            },
        ));
        // Tour de contrôle / club-house à côté du hangar.
        let (tx, ty) = (hx + ux * 24.0, hy + uy * 24.0);
        let tz = ts.ground.height(tx, ty);
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(6.5, 7.5, 6.5))),
            MeshMaterial3d(wall_mat),
            Transform::from_rotation(club_rot),
            AirfieldProp {
                local_pos: DVec3::new(tx, ty, tz + 3.75),
            },
        ));
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(7.4, 2.2, 7.4))),
            MeshMaterial3d(glass_mat.clone()),
            Transform::from_rotation(club_rot),
            AirfieldProp {
                local_pos: DVec3::new(tx, ty, tz + 8.6),
            },
        ));
    }

    // Ligne de planeurs 3D réels (.ac) parqués devant le hangar et en attente de piste.
    let park_white = materials.add(StandardMaterial {
        base_color: Color::srgb(0.96, 0.96, 0.95),
        perceptual_roughness: 0.18,
        clearcoat: 0.85,
        ..default()
    });
    let park_trim = materials.add(StandardMaterial {
        base_color: Color::srgb(0.86, 0.16, 0.14),
        perceptual_roughness: 0.22,
        ..default()
    });
    let park_dark = materials.add(StandardMaterial {
        base_color: Color::srgb(0.14, 0.15, 0.17),
        perceptual_roughness: 0.72,
        ..default()
    });
    let parked_kinds = [
        crate::menu_data::GliderKind::Ask21,
        crate::menu_data::GliderKind::Dg101g,
        crate::menu_data::GliderKind::Asw20,
    ];
    let park_fus = meshes.add(crate::models::glider_fuselage());
    let park_wr = meshes.add(crate::models::glider_half_wing());
    let park_wl = meshes.add(crate::models::glider_half_wing_mirrored());
    if let Some(f) = &fiche {
        stationner(
            &mut commands,
            &mut meshes,
            &mut materials,
            &mut images,
            &ts,
            (site_lat, site_lon),
            f,
            [&park_white, &park_trim, &park_dark, &glass_mat],
        );
        crate::vie_piste::poser(
            &mut commands,
            &mut meshes,
            &mut materials,
            &ts,
            (site_lat, site_lon),
            f,
        );
    }
    let decor = fiche.is_none();
    for (g_idx, kind) in parked_kinds.iter().enumerate().filter(|_| decor) {
        let (gx, gy) = if g_idx == 0 {
            // Premier planeur abrité à l'entrée du hangar ouvert.
            (hx - nx * 2.5, hy - ny * 2.5)
        } else {
            (
                hx - nx * 16.5 + ux * ((g_idx as f64 - 1.5) * 24.0),
                hy - ny * 16.5 + uy * ((g_idx as f64 - 1.5) * 24.0),
            )
        };
        let gz = ts.ground.height(gx, gy);
        let ac_opt = crate::ac3d::load_glider_ac(*kind);
        let [park_white, park_trim, park_dark] = crate::glb_aircraft::habiller(
            ac_opt.as_ref().and_then(|a| a.atlas.as_deref()),
            &mut images,
            &mut materials,
            [&park_white, &park_trim, &park_dark],
        );
        commands
            .spawn((
                Transform::from_rotation(club_rot * Quat::from_rotation_y(1.35)),
                Visibility::default(),
                AirfieldProp {
                    local_pos: DVec3::new(gx, gy, gz + 0.55),
                },
            ))
            .with_children(|p| {
                if let Some(ac) = ac_opt {
                    garnir_machine(
                        p,
                        Appareil::alleger(ac).a_vide(),
                        &mut meshes,
                        [&park_white, &park_trim, &park_dark, &glass_mat],
                    );
                } else {
                    p.spawn((
                        Mesh3d(park_fus.clone()),
                        MeshMaterial3d(park_white.clone()),
                        Transform::default(),
                    ));
                    p.spawn((
                        Mesh3d(park_wr.clone()),
                        MeshMaterial3d(park_white.clone()),
                        Transform::default(),
                    ));
                    p.spawn((
                        Mesh3d(park_wl.clone()),
                        MeshMaterial3d(park_white.clone()),
                        Transform::default(),
                    ));
                }
            });
    }

    // Rangée de 4 remorques à planeur blanches à côté du hangar (NG-30).
    let trailer_box = meshes.add(Cuboid::new(1.6, 1.35, 8.8));
    for tr_i in (0..4).filter(|_| decor) {
        let off_u = -24.0 + tr_i as f64 * 4.2;
        let (trx, try_) = (hx + nx * 16.0 + ux * off_u, hy + ny * 16.0 + uy * off_u);
        let trz = ts.ground.height(trx, try_);
        commands.spawn((
            Mesh3d(trailer_box.clone()),
            MeshMaterial3d(park_white.clone()),
            Transform::from_rotation(club_rot),
            AirfieldProp {
                local_pos: DVec3::new(trx, try_, trz + 0.85),
            },
        ));
    }

    // Deux planeurs du club en spirale locale au-dessus du terrain (trafic IA à séparation verticale).
    let ground_center_z = ts.ground.height(primary_center.0, primary_center.1);
    for (ai_idx, (alt_agl, r_m, speed_ms, phase_off, gl_kind)) in [
        (
            380.0,
            950.0,
            27.5,
            0.0,
            crate::menu_data::GliderKind::Dg101g,
        ),
        (
            540.0,
            1250.0,
            30.0,
            2.6,
            crate::menu_data::GliderKind::Asw20,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let ai_ac = crate::ac3d::load_glider_ac(gl_kind);
        let [park_white, park_trim, park_dark] = crate::glb_aircraft::habiller(
            ai_ac.as_ref().and_then(|a| a.atlas.as_deref()),
            &mut images,
            &mut materials,
            [&park_white, &park_trim, &park_dark],
        );
        let traffic_comp = AiTrafficGlider {
            center_xy: primary_center,
            ground_z: ground_center_z,
            radius_m: r_m,
            speed_ms,
            alt_agl,
            phase_off,
        };
        let _ = ai_idx;
        commands
            .spawn((Transform::default(), Visibility::default(), traffic_comp))
            .with_children(|p| {
                if let Some(ac) = ai_ac {
                    let mut appareil = Appareil::alleger(ac);
                    // En vol, train rentré : pas de parties sombres à montrer.
                    appareil.autres[1].clear();
                    garnir_machine(
                        p,
                        appareil,
                        &mut meshes,
                        [&park_white, &park_trim, &park_dark, &glass_mat],
                    );
                } else {
                    p.spawn((
                        Mesh3d(park_fus.clone()),
                        MeshMaterial3d(park_white.clone()),
                        Transform::default(),
                    ));
                    p.spawn((
                        Mesh3d(park_wr.clone()),
                        MeshMaterial3d(park_white.clone()),
                        Transform::default(),
                    ));
                    p.spawn((
                        Mesh3d(park_wl.clone()),
                        MeshMaterial3d(park_white.clone()),
                        Transform::default(),
                    ));
                }
            });
    }

    if decor {
        // Véhicule de piste jaune (tracteur / 4x4 club) garé entre le hangar et la ligne de départ.
        let veh_yellow = materials.add(StandardMaterial {
            base_color: Color::srgb(0.94, 0.72, 0.08),
            perceptual_roughness: 0.38,
            ..default()
        });
        let (vx, vy) = (hx - nx * 13.0 - ux * 16.0, hy - ny * 13.0 - uy * 16.0);
        let vz = ts.ground.height(vx, vy);
        commands
            .spawn((
                Transform::from_rotation(club_rot * Quat::from_rotation_y(0.45)),
                Visibility::default(),
                AirfieldProp {
                    local_pos: DVec3::new(vx, vy, vz + 0.75),
                },
            ))
            .with_children(|p| {
                p.spawn((
                    Mesh3d(meshes.add(Cuboid::new(1.85, 0.95, 4.1))),
                    MeshMaterial3d(veh_yellow),
                    Transform::default(),
                ));
                p.spawn((
                    Mesh3d(meshes.add(Cuboid::new(1.65, 0.70, 1.9))),
                    MeshMaterial3d(glass_mat),
                    Transform::from_xyz(0.0, 0.75, -0.2),
                ));
            });
    }
}

/// Pièces d'un appareil à l'arrêt sous `p`, avec ses matières `[coque, liseré, sombre, verre]`.
fn garnir_machine(
    p: &mut ChildSpawnerCommands,
    appareil: Appareil,
    meshes: &mut Assets<Mesh>,
    [coque, lisere, sombre, verre]: [&Handle<StandardMaterial>; 4],
) {
    let Appareil {
        corps,
        autres,
        mut ac,
    } = appareil;
    let mut piece =
        |(mesh, plage): crate::lod::Niveau, mat: &Handle<StandardMaterial>, at: Vec3| {
            let mut e = p.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(mat.clone()),
                Transform::from_translation(at),
            ));
            if let Some(plage) = plage {
                e.insert(plage);
            }
        };
    for niveau in corps {
        piece(niveau, coque, Vec3::ZERO);
    }
    for (niveaux, mat) in autres
        .into_iter()
        .zip([lisere, sombre, verre, sombre, sombre])
    {
        for niveau in niveaux {
            piece(niveau, mat, Vec3::ZERO);
        }
    }
    for part in std::mem::take(&mut ac.articulated) {
        let mat = match part.material {
            crate::ac3d::AcMaterialKind::Body => coque,
            crate::ac3d::AcMaterialKind::Trim => lisere,
            crate::ac3d::AcMaterialKind::Dark => sombre,
            crate::ac3d::AcMaterialKind::Canopy => verre,
        };
        piece((part.mesh, None), mat, part.pivot);
    }
    let racine = p.target_entity();
    crate::mobiles::garnir(
        &mut p.commands(),
        racine,
        ac.mobiles,
        meshes,
        [coque, lisere, sombre, verre],
        false,
        |_| {},
    );
}

/// Un appareil au parking : ses grandes pièces fixes en plusieurs niveaux de détail, et le reste du modèle.
struct Appareil {
    corps: Vec<crate::lod::Niveau>,
    /// Liseré, parties sombres, verrière, habitacle, pilotes.
    autres: [Vec<crate::lod::Niveau>; 5],
    ac: crate::ac3d::GliderAcMeshes,
}

impl Appareil {
    fn alleger(mut ac: crate::ac3d::GliderAcMeshes) -> Self {
        let vide = Mesh::new(
            bevy::mesh::PrimitiveTopology::TriangleList,
            bevy::asset::RenderAssetUsages::default(),
        );
        let corps = crate::lod::niveaux(std::mem::replace(&mut ac.body, vide));
        let autres = [
            &mut ac.trim,
            &mut ac.dark,
            &mut ac.canopy,
            &mut ac.habitacle,
            &mut ac.pilotes,
        ]
        .map(|m| m.take().map(crate::lod::niveaux).unwrap_or_default());
        Self { corps, autres, ac }
    }

    /// Au parking, personne à bord.
    fn a_vide(mut self) -> Self {
        self.autres[4].clear();
        self
    }

    fn lisere(&self) -> Option<&Mesh> {
        self.autres[0].first().map(|n| &n.0)
    }

    fn sombre(&self) -> Option<&Mesh> {
        self.autres[1].first().map(|n| &n.0)
    }
}

/// Appareils de la fiche à leur place, roues au sol.
#[allow(clippy::too_many_arguments)]
fn stationner(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    ts: &TerrainSeed,
    site: (f64, f64),
    fiche: &crate::aerodrome::Fiche,
    teintes: [&Handle<StandardMaterial>; 4],
) {
    use crate::menu_data::GliderKind;
    let [coque, lisere, sombre, verre] = teintes;
    let planeurs = [
        GliderKind::Ask21,
        GliderKind::Dg101g,
        GliderKind::Asw20,
        GliderKind::Discus2c,
    ];
    // Quel planeur à quelle place ; `None` pour un avion.
    let mut n = 0;
    let demandes: Vec<Option<GliderKind>> = fiche
        .stationnement
        .iter()
        .map(|p| {
            (!p.avion).then(|| {
                n += 1;
                planeurs[(n - 1) % planeurs.len()]
            })
        })
        .collect();
    // Un fil par appareil : lire le modèle et décoder ses textures est de loin le plus long du chargement de l'aérodrome.
    let modeles: Vec<_> = std::thread::scope(|s| {
        let fils: Vec<_> = demandes
            .iter()
            .map(|&d| {
                s.spawn(move || {
                    let ac = match d {
                        Some(kind) => crate::ac3d::load_glider_ac(kind),
                        None => crate::ac3d::load_towplane_ac(
                            fg_sim::fg_vol::tug::TugKind::Commodore180,
                        ),
                    };
                    if let Some(atlas) = ac.as_ref().and_then(|a| a.atlas.as_deref()) {
                        atlas.preparer();
                    }
                    ac.map(|ac| Appareil::alleger(ac).a_vide())
                })
            })
            .collect();
        fils.into_iter()
            .map(|f| f.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .collect()
    });
    let pneu = meshes.add(crate::vie_piste::lest());
    let gomme = crate::vie_piste::matieres(materials).peint;
    let mut rang = 0;
    for (place, ac) in fiche.stationnement.iter().zip(modeles) {
        if !place.avion {
            rang += 1;
        }
        let Some(ac) = ac else { continue };
        let (x, y) = crate::monde_stream::local_site(site, place.p.0, place.p.1);
        let [a, b, c] = crate::glb_aircraft::habiller(
            ac.ac.atlas.as_deref(),
            images,
            materials,
            [coque, lisere, sombre],
        );
        let bas = [Some(&ac.corps[0].0), ac.sombre(), ac.lisere()]
            .into_iter()
            .flatten()
            .filter_map(crate::ui::scene_hangar::y_min)
            .reduce(f32::min)
            .unwrap_or(-0.55);
        // Un planeur à l'arrêt repose sur sa roue et un bout d'aile, lesté d'un pneu.
        let cote: f32 = if rang % 2 == 0 { -1.0 } else { 1.0 };
        let saumon = (!place.avion)
            .then(|| saumon(&ac.corps[0].0, cote))
            .flatten();
        let gite = saumon.map_or(0.0, |p| -cote * ((p.y - bas) / p.x.abs()).atan());
        commands
            .spawn((
                Transform::from_rotation(
                    Quat::from_rotation_y(-(place.cap as f32).to_radians())
                        * Quat::from_rotation_z(gite),
                ),
                Visibility::default(),
                AirfieldProp {
                    local_pos: DVec3::new(x, y, ts.ground.height(x, y) - f64::from(bas)),
                },
            ))
            .with_children(|p| {
                if let Some(s) = saumon {
                    // Posé sur le dessus de l'aile, un peu en retrait du bout.
                    p.spawn((
                        Mesh3d(pneu.clone()),
                        MeshMaterial3d(gomme.clone()),
                        Transform::from_translation(s + Vec3::new(-cote * 0.35, 0.09, 0.0)),
                    ));
                }
                garnir_machine(p, ac, meshes, [&a, &b, &c, verre]);
            });
    }
}

/// Point le plus bas du bout d'aile du côté `cote` (+1 : X positif), en repère du modèle.
fn saumon(corps: &Mesh, cote: f32) -> Option<Vec3> {
    let pts = corps.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
    let bout = pts.iter().map(|p| p[0] * cote).fold(0.0f32, f32::max);
    pts.iter()
        .filter(|p| p[0] * cote > bout - 0.6)
        .min_by(|a, b| a[1].total_cmp(&b[1]))
        .map(|&p| Vec3::from(p))
        .filter(|p| p.x.abs() > 3.0)
}

/// Calcule l'orientation de la manche à air (lacet vers où souffle le vent, inclinaison selon la vitesse du vent).
pub fn windsock_rotation(wind_east: f32, wind_north: f32, time_s: f32) -> Quat {
    let speed = wind_east.hypot(wind_north);
    // Direction vers où souffle le vent en repère rendu (+X est, -Z nord).
    let dir = if speed > 0.2 {
        Vec3::new(wind_east, 0.0, -wind_north).normalize()
    } else {
        Vec3::new(0.0, 0.0, -1.0)
    };
    let yaw = (-dir.x).atan2(-dir.z);
    // À vent faible (< 2 m/s), la manche pend ; à >= 8 m/s elle est presque horizontale.
    let lift = (speed / 8.0).clamp(0.08, 1.0);
    let droop = (1.0 - lift) * 1.15;
    let flutter = (time_s * (3.5 + speed * 0.6)).sin() * 0.07 * lift;
    // Le cône pointe vers +Y par défaut : on le bascule de +90° (PI/2) pour l'allonger horizontalement vers -Z.
    Quat::from_rotation_y(yaw + flutter)
        * Quat::from_rotation_x(-(std::f32::consts::FRAC_PI_2 - droop))
}

pub fn update(
    time: Res<Time>,
    clock: Res<Clock>,
    origin: Res<RenderOrigin>,
    mut props: Query<
        (&AirfieldProp, &mut Transform),
        (Without<WindsockPivot>, Without<AiTrafficGlider>),
    >,
    mut socks: Query<
        (&WindsockPivot, &mut Transform),
        (Without<AirfieldProp>, Without<AiTrafficGlider>),
    >,
    mut traffic: Query<
        (&AiTrafficGlider, &mut Transform),
        (Without<AirfieldProp>, Without<WindsockPivot>),
    >,
) {
    for (p, mut tf) in &mut props {
        tf.translation = to_render(p.local_pos, origin.0);
    }
    let t_sim = clock.cur.time;
    for (ai, mut tf) in &mut traffic {
        let (pos, rot) = ai_circuit_pose(
            t_sim,
            ai.center_xy,
            ai.ground_z,
            ai.radius_m,
            ai.speed_ms,
            ai.alt_agl,
            ai.phase_off,
        );
        tf.translation = to_render(pos, origin.0);
        tf.rotation = rot;
    }
    let (we, wn) = clock.sim.atmo.mean_wind(10.0);
    let rot = windsock_rotation(we as f32, wn as f32, time.elapsed_secs());
    for (s, mut tf) in &mut socks {
        let base = to_render(s.local_pos, origin.0);
        // Décaler le centre du cône de la moitié de sa longueur dans la direction du vent pour qu'il pivote au mât.
        let tip_offset = rot * Vec3::new(0.0, -1.25, 0.0);
        tf.translation = base + tip_offset;
        tf.rotation = rot;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manche_a_air_reagit_au_vent() {
        let calm = windsock_rotation(0.0, 0.0, 0.0);
        let strong = windsock_rotation(10.0, 0.0, 0.0);
        assert_ne!(calm, strong);
        // Vecteur pointe (+Y local du cône) dirigé vers l'est (+X rendu) quand wind_east = 10.
        let axis = strong * Vec3::Y;
        assert!(axis.x > 0.7, "doit pointer vers l'est, reçu {axis:?}");
    }

    #[test]
    fn pistes_reelles_france_se_lisent_et_couvrent_saint_auban() {
        let r = parse_runways("LFMX");
        assert!(!r.is_empty(), "Saint-Auban doit avoir sa piste réelle");
        assert!(r[0].length_m > 500.0);
        let r_challes = parse_runways("LFLE");
        assert!(
            !r_challes.is_empty() && r_challes[0].paved,
            "Challes-les-Eaux LFLE doit avoir une piste en dur"
        );
    }

    #[test]
    fn ng30_trafic_local_ia_determine_et_separe_verticalement() {
        let (p1, rot1) = ai_circuit_pose(12.0, (0.0, 0.0), 200.0, 950.0, 27.5, 380.0, 0.0);
        let (p2, _) = ai_circuit_pose(12.0, (0.0, 0.0), 200.0, 1250.0, 30.0, 540.0, 2.6);
        assert!(p1.z >= 200.0 + 350.0);
        assert!(p2.z - p1.z > 100.0, "séparation verticale attendue");
        assert!(rot1.is_finite());
    }
}
