//! Ciel et soleil.
//!
//! Un **dôme** dégradé (zénith bleu profond → horizon qui se fond dans la brume de distance, halo autour du soleil) qui suit
//! la caméra. Sans éclairage, sans brouillard : sa couleur d'horizon est celle du brouillard, de sorte que le terrain lointain
//! s'y dissout sans ligne dure. Les nuages sont rendus à part, en volume (`ciel_vol.rs`).

use bevy::light::NotShadowCaster;
use bevy::{
    asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology,
};

use crate::{Clock, scene::MainCamera};

const DOME_RADIUS: f32 = 330_000.0;
/// Direction du soleil par défaut (vers le soleil), repère de rendu : valeur de repli et des tests. En vol, le soleil vient de
/// [`SunState`].
pub fn sun_direction() -> Vec3 {
    Vec3::new(-0.35, 0.75, 0.55).normalize()
}

/// Latitude et longitude de l'origine locale (aérodrome de Lyon-Corbas).
const ORIGIN_LAT_DEG: f64 = 45.6542;
const ORIGIN_LON_DEG: f64 = 4.9136;
/// Hauteur minimale du soleil retenue (degrés) : pas de nuit pour l'instant, le soleil reste au moins à cette hauteur.
const MIN_SUN_ELEVATION_DEG: f64 = 4.0;
/// Pas de quantification (degrés) de la position du soleil pour les cuissons (ciel, ombres et éclairage du sol) : un
/// changement de pas fait recuire petit à petit, en tâche de fond, ce qui dépend du soleil.
const SUN_BUCKET_DEG: f64 = 2.0;

/// Le soleil du jour : position réelle d'après le mois et l'heure UTC (`--mois`, `--heure`), qui avance avec le temps de
/// simulation. `bucket` ne change que tous les [`SUN_BUCKET_DEG`] degrés : c'est lui qui déclenche les recuissons.
#[derive(Resource, Clone, Copy, Debug)]
pub struct SunState {
    /// Direction vers le soleil, repère de rendu (x est, y haut, z sud), continue.
    pub dir: Vec3,
    pub bucket: i32,
    pub elevation_deg: f32,
}

impl Default for SunState {
    fn default() -> Self {
        let dir = sun_direction();
        Self {
            dir,
            bucket: 0,
            elevation_deg: dir.y.asin().to_degrees(),
        }
    }
}

impl SunState {
    /// Soleil au point (`lat`, `lon`), le mois `month` (1 à 12, jour du milieu du mois). `heure` est l'heure de la partie :
    /// l'heure UTC à la longitude de Lyon, décalée ailleurs pour que « 13 h » reste le début d'après-midi sur place.
    pub fn at(month: u32, heure: f64, lat: f64, lon: f64) -> Self {
        let utc_hours = heure - (lon - ORIGIN_LON_DEG) / 15.0;
        use fg_sim::fg_atmo::sun::{
            SolarPosition, mid_month_day_of_year, solar_position, sun_direction_enu,
        };
        let p = solar_position(lat, lon, mid_month_day_of_year(month), utc_hours);
        let p = SolarPosition {
            elevation_deg: p.elevation_deg.max(MIN_SUN_ELEVATION_DEG),
            azimuth_deg: p.azimuth_deg,
        };
        let [e, n, u] = sun_direction_enu(p);
        Self {
            // Local (x est, y nord, z haut) vers rendu (x, z, −y).
            dir: Vec3::new(e as f32, u as f32, -n as f32).normalize(),
            bucket: (p.azimuth_deg / SUN_BUCKET_DEG).round() as i32 * 1000
                + (p.elevation_deg / SUN_BUCKET_DEG).round() as i32,
            elevation_deg: p.elevation_deg as f32,
        }
    }
}

/// Lieu du vol pour le calcul du soleil (Corbas par défaut).
pub fn site_solaire(args: &crate::Args) -> (f64, f64) {
    args.lancement
        .stream_site
        .as_ref()
        .map_or((ORIGIN_LAT_DEG, ORIGIN_LON_DEG), |(_, la, lo)| (*la, *lo))
}

/// Lumière directionnelle du soleil (pour mettre à jour sa direction, son intensité et sa couleur).
#[derive(Component)]
pub struct SunLight;

/// Maillage du dôme du ciel, refait quand le soleil a assez bougé (le halo est cuit dans les couleurs de sommet).
#[allow(dead_code)]
#[derive(Resource)]
pub struct DomeMesh(pub Handle<Mesh>);

#[derive(Component)]
pub struct SkyDome;

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn srgb_to_linear(c: [f32; 3]) -> [f32; 4] {
    let l = Color::srgb(c[0], c[1], c[2]).to_linear();
    [l.red, l.green, l.blue, 1.0]
}

/// Couleur du ciel dans la direction `d` (vecteur unitaire de rendu, y vers le haut), en sRGB.
fn sky_color(d: Vec3, sun: Vec3) -> [f32; 3] {
    let horizon = [0.70, 0.80, 0.92]; // = brouillard de la scène
    let mid = [0.38, 0.60, 0.90];
    let zenith = [0.15, 0.34, 0.76];
    let e = d.y.max(0.0);
    let base = lerp3(
        lerp3(horizon, mid, (e / 0.22).sqrt()),
        zenith,
        ((e - 0.2) / 0.8).max(0.0).sqrt(),
    );
    // Halo du soleil : blanc chaud, étroit près du disque, large autour.
    let cos = d.dot(sun).clamp(-1.0, 1.0);
    let glow = (-(1.0 - cos) * 60.0).exp() * 0.55 + (-(1.0 - cos) * 6.0).exp() * 0.12;
    let sun = [1.0, 0.96, 0.85];
    let c = lerp3(base, sun, glow.min(0.95));
    // Sous l'horizon on garde la teinte de brume pour ne jamais voir de couture.
    if d.y < 0.0 { horizon } else { c }
}

fn build_dome(sun: Vec3) -> Mesh {
    let (rings, segs) = (40usize, 72usize);
    let mut pos = Vec::new();
    let mut nrm = Vec::new();
    let mut col = Vec::new();
    for i in 0..=rings {
        // De −90° (nadir) à +90° (zénith), plus dense près de l'horizon où les couleurs changent vite.
        let t = i as f32 / rings as f32;
        let lat = (t * 2.0 - 1.0) * std::f32::consts::FRAC_PI_2;
        let lat = lat.signum() * lat.abs().powf(1.35) * (std::f32::consts::FRAC_PI_2).powf(-0.35);
        for j in 0..=segs {
            let lon = j as f32 / segs as f32 * std::f32::consts::TAU;
            let d = Vec3::new(lat.cos() * lon.cos(), lat.sin(), lat.cos() * lon.sin());
            pos.push((d * DOME_RADIUS).to_array());
            nrm.push((-d).to_array());
            col.push(srgb_to_linear(sky_color(d, sun)));
        }
    }
    let mut idx = Vec::new();
    let w = (segs + 1) as u32;
    for i in 0..rings as u32 {
        for j in 0..segs as u32 {
            let a = i * w + j;
            idx.extend_from_slice(&[a, a + 1, a + w, a + 1, a + w + 1, a + w]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
    .with_inserted_indices(Indices::U32(idx))
}

/// Matériau du dôme atmosphérique (Rayleigh + Mie + cirrus).
#[derive(Resource)]
pub struct DomeMat(pub Handle<crate::sky_dome::SkyDomeMaterial>);

fn horizon_fog_color() -> Color {
    Color::srgb(0.70, 0.80, 0.92)
}

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut sky_materials: ResMut<Assets<crate::sky_dome::SkyDomeMaterial>>,
    sun: Res<SunState>,
) {
    let cirrus_tex = crate::sky_dome::load_cirrus_texture(&mut images);
    let h_fog = horizon_fog_color();
    let fog_lin = h_fog.to_linear();
    let dome_mat = sky_materials.add(crate::sky_dome::SkyDomeMaterial {
        sun: sun.dir.extend(0.0),
        fog_color: Vec4::new(fog_lin.red, fog_lin.green, fog_lin.blue, sun.dir.y),
        cirrus: Vec4::new(0.65, 0.16, 0.45, 1.0),
        cirrus_tex,
    });
    commands.insert_resource(DomeMat(dome_mat.clone()));
    let dome = meshes.add(build_dome(sun.dir));
    commands.insert_resource(DomeMesh(dome.clone()));
    if std::env::var("FG_ATMO").is_ok() {
        return;
    }
    commands.spawn((
        Mesh3d(dome),
        MeshMaterial3d(dome_mat),
        Transform::default(),
        SkyDome,
        // Le dôme englobe toute la scène : sans cette exclusion, il met tous les objets à l'ombre.
        NotShadowCaster,
    ));
}

/// Fait avancer le soleil avec le temps de simulation : lumière et halo du ciel. La quantification `bucket` sert aux recuissons du sol (voir `terrain.rs`).
pub fn update_sun(
    ombres: Option<Res<crate::ombres::Ombres>>,
    clock: Res<Clock>,
    args: Res<crate::Args>,
    mut state: ResMut<SunState>,
    dome_mat: Option<Res<DomeMat>>,
    mut sky_materials: ResMut<Assets<crate::sky_dome::SkyDomeMaterial>>,
    mut light: Query<(&mut Transform, &mut DirectionalLight), With<SunLight>>,
) {
    let _prof = crate::prof::scope("sky::update_sun");
    let (lat, lon) = site_solaire(&args);
    let new = SunState::at(
        args.lancement.month.unwrap_or(7),
        clock.cur.time / 3600.0,
        lat,
        lon,
    );
    if let Some(dm) = dome_mat
        && let Some(mut sm) = sky_materials.get_mut(&dm.0)
    {
        let fog_lin = horizon_fog_color().to_linear();
        sm.sun = new.dir.extend(sm.sun.w);
        sm.fog_color = Vec4::new(fog_lin.red, fog_lin.green, fog_lin.blue, new.dir.y);
    }
    *state = new;
    // Éclairage : plus faible et plus chaud quand le soleil est bas.
    let sin_el = new.elevation_deg.to_radians().sin();
    // Sous un nuage, le planeur et le cockpit perdent une bonne part du soleil direct.
    let ombre = ombres.map_or(0.0, |o| o.a(clock.cur.pos.x, clock.cur.pos.y));
    let k = (sin_el / 55f32.to_radians().sin()).clamp(0.3, 1.1) * (1.0 - 0.55 * ombre);
    let warm = ((25.0 - new.elevation_deg) / 25.0).clamp(0.0, 1.0);
    for (mut t, mut l) in &mut light {
        *t = Transform::default().looking_to(-new.dir, Vec3::Y);
        l.illuminance = bevy::light::light_consts::lux::AMBIENT_DAYLIGHT * 1.2 * k;
        l.color = Color::srgb(1.0, 0.96 - 0.16 * warm, 0.88 - 0.28 * warm);
        if std::env::var("FG_ATMO").is_ok() {
            // Soleil hors atmosphère : c'est elle qui le filtre et le colore.
            l.illuminance = bevy::light::light_consts::lux::RAW_SUNLIGHT * (1.0 - 0.55 * ombre);
            l.color = Color::WHITE;
        }
    }
}

/// Le dôme suit la caméra (on ne s'en approche jamais) ; ses cirrus dérivent avec le temps.
pub fn update(
    time: Res<Time>,
    dome_mat: Option<Res<DomeMat>>,
    mut sky_materials: ResMut<Assets<crate::sky_dome::SkyDomeMaterial>>,
    cam: Query<&Transform, (With<MainCamera>, Without<SkyDome>)>,
    mut dome: Query<&mut Transform, (With<SkyDome>, Without<MainCamera>)>,
) {
    if let Some(dm) = dome_mat
        && let Some(mut sm) = sky_materials.get_mut(&dm.0)
    {
        sm.sun.w = time.elapsed_secs();
    }
    if let (Ok(c), Ok(mut d)) = (cam.single(), dome.single_mut()) {
        d.translation = c.translation;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn l_horizon_a_la_couleur_de_la_brume() {
        let h = sky_color(Vec3::new(1.0, 0.0, 0.0), sun_direction());
        // Brouillard de la scène : (0.66, 0.78, 0.92) ; l'horizon est un peu plus clair mais de même teinte.
        assert!(
            (h[2] - 0.92).abs() < 0.05 && (h[1] - 0.80).abs() < 0.05,
            "{h:?}"
        );
        // Le zénith est plus sombre et plus bleu que l'horizon.
        let z = sky_color(Vec3::Y, sun_direction());
        assert!(z[0] < h[0] - 0.4 && z[2] < h[2], "{z:?}");
        // Sous l'horizon : même teinte que l'horizon.
        let sous = sky_color(Vec3::new(0.0, -1.0, 0.0), sun_direction());
        assert!(
            (0..3).all(|i| (sous[i] - h[i]).abs() < 1e-3),
            "{sous:?} contre {h:?}"
        );
    }

    #[test]
    fn le_soleil_eclaircit_le_ciel_autour_de_lui() {
        let s = sun_direction();
        let loin = sky_color(Vec3::new(-s.x, s.y, -s.z).normalize(), s);
        assert!(sky_color(s, s)[0] > loin[0] + 0.2);
    }

    #[test]
    fn le_dome_est_un_maillage_valide() {
        let m = build_dome(sun_direction());
        let n = m.count_vertices();
        let Some(Indices::U32(idx)) = m.indices() else {
            panic!("indices u32 attendus")
        };
        assert!(idx.iter().all(|&i| (i as usize) < n) && idx.len() % 3 == 0);
    }
}
