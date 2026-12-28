//! Ciel et cumulus.
//!
//! * Un **dôme** dégradé (zénith bleu profond → horizon qui se fond dans la brume de distance, halo autour du soleil)
//!   qui suit la caméra. Sans éclairage, sans brouillard : sa couleur d'horizon est celle du brouillard, de sorte que le
//!   terrain lointain s'y dissout sans ligne dure.
//! * Un **parc de cumulus** réutilisés. Chaque nuage vient d'un thermique réel de l'atmosphère (`Atmosphere::cumulus_in`) :
//!   il apparaît au-dessus de l'ascendance, dérive avec elle et disparaît quand elle meurt. Ce que le pilote voit dans le
//!   ciel est donc l'état réel de l'air, pas un décor.
//!
//! Simplification assumée : la base du nuage est à `niveau de condensation` au-dessus du sol local, donc elle suit le relief.

use std::collections::HashMap;

use bevy::light::NotShadowCaster;
use bevy::{
    asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology,
};
use fg_sim::fg_base::{DVec3, hash_cell, unit};

use crate::{Clock, RenderOrigin, scene::MainCamera, to_render};

const DOME_RADIUS: f32 = 330_000.0;
/// Nombre maximal de nuages affichés en même temps, et boules par nuage.
const POOL: usize = 256;
const PUFFS: usize = 7;
/// Distance (m) au-delà de laquelle on n'affiche plus de nuage.
const CLOUD_RANGE: f64 = 22_000.0;
/// Hystérésis : un nuage déjà affiché n'est retiré qu'au-delà de `CLOUD_RANGE × CLOUD_KEEP`.
const CLOUD_KEEP: f64 = 1.12;
/// Durée (s) d'apparition et de disparition d'un nuage (fondu d'échelle).
const FADE_S: f32 = 2.5;

/// Échelle (0..1) d'un nuage d'après son opacité de fondu `f` : lissage cubique (vitesse nulle aux deux bouts).
fn shown(f: f32) -> f32 {
    f * f * (3.0 - 2.0 * f)
}

/// Fait avancer le fondu de `dt` secondes vers 1 (nuage qui apparaît) ou 0 (nuage qui s'efface).
fn fade_step(f: f32, dt: f32, appearing: bool) -> f32 {
    if appearing {
        (f + dt / FADE_S).min(1.0)
    } else {
        (f - dt / FADE_S).max(0.0)
    }
}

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

#[derive(Component)]
pub struct CloudSlot;

/// Correspondance entre l'identité d'un nuage et l'emplacement du parc qui l'affiche.
#[derive(Resource, Default)]
pub struct CloudPool {
    map: HashMap<u64, usize>,
    /// Nuages disparus qui s'effacent encore (même emplacement, même forme) : s'ils reviennent, ils reprennent leur place
    /// au lieu d'être recréés (c'est ce qui donnait l'impression de nuages qui se régénèrent pour rien).
    ghosts: HashMap<u64, usize>,
    /// Par emplacement : opacité de fondu (0 à 1) et échelle de base du nuage.
    fade: Vec<f32>,
    base: Vec<Vec3>,
    /// Signature des cartes présentes dans chaque emplacement (imposteurs).
    forme: Vec<u64>,
    free: Vec<usize>,
    slots: Vec<Entity>,
}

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

/// Force de la diffusion multiple des nuages : 1 par défaut, 0 avec `--sans-diffusion` (éclairage à diffusion simple).
fn multi_scatter(off: bool) -> f32 {
    if off { 0.0 } else { 1.0 }
}

/// Style des nuages volumétriques pour le shader : 0 ancien rendu en disque lisse (`--nuages-simple`), 1 cumulus à ellipsoïde
/// (`--sans-bourgeons`), 2 cumulus à bourgeons (par défaut).
fn cloud_style(plain: bool, no_buds: bool) -> f32 {
    if plain {
        0.0
    } else if no_buds {
        1.0
    } else {
        2.0
    }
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

/// Matériau partagé des nuages volumétriques (si `--nuages-vol`).
#[derive(Resource)]
pub struct VolClouds(pub Handle<crate::cloud_vol::CloudMaterial>);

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
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut sky_materials: ResMut<Assets<crate::sky_dome::SkyDomeMaterial>>,
    mut vol_materials: ResMut<Assets<crate::cloud_vol::CloudMaterial>>,
    mut cumulus: ResMut<Assets<crate::nuages_view::Cumulus>>,
    mut tubas: ResMut<Assets<crate::nuages_view::Tuba>>,
    reglages: Option<Res<crate::gfx::GfxSettings>>,
    args: Res<crate::Args>,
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
    commands.spawn((
        Mesh3d(dome),
        MeshMaterial3d(dome_mat),
        Transform::default(),
        SkyDome,
        // Le dôme englobe toute la scène : sans cette exclusion, il met tous les objets à l'ombre.
        NotShadowCaster,
    ));

    // Parc de nuages : chaque emplacement est un parent invisible portant quelques boules aplaties.
    let puff = meshes.add(Sphere::new(1.0).mesh().ico(2).expect("sphère de détail 2"));
    let cloud_mat = materials.add(StandardMaterial {
        // Blanc très légèrement chaud : le soleil éclaire le dessus, l'émission (diffusion du ciel) évite un dessous noir.
        base_color: Color::srgb(1.0, 0.99, 0.96),
        perceptual_roughness: 1.0,
        reflectance: 0.0,
        emissive: LinearRgba::rgb(0.60, 0.62, 0.67),
        ..default()
    });
    let vol = args.vol_clouds.then(|| {
        let h = vol_materials.add(crate::cloud_vol::CloudMaterial {
            sun: sun.dir.extend(0.0),
            // 12 pas, extinction 9, brume à 70 km (comme le brouillard de la scène), style cumulus sauf `--nuages-simple`.
            tune: Vec4::new(
                12.0,
                9.0,
                70_000.0,
                cloud_style(args.vol_clouds_plain, args.no_buds),
            ),
            extra: Vec4::new(
                multi_scatter(args.no_multi_scatter),
                multi_scatter(args.no_phase),
                0.0,
                0.0,
            ),
        });
        commands.insert_resource(VolClouds(h.clone()));
        h
    });
    // Par défaut : amas d'imposteurs ; `--nuages-boules` garde les boules, `--nuages-vol` le lancer de rayons.
    let imposteurs = (vol.is_none() && !args.no_vol_clouds)
        .then(|| {
            let leger = reglages
                .as_ref()
                .is_some_and(|g| g.quality == crate::gfx::Quality::Light);
            crate::nuages_view::Fabrique::charger(
                &mut meshes,
                &mut images,
                &mut cumulus,
                &mut tubas,
                !args.no_bc,
                if leger { 1.0 } else { 4.0 },
            )
        })
        .flatten();
    // Proxy sphérique de diamètre 1 : seuls les pixels de la silhouette lancent un rayon (un cube en gaspillerait ~50 %).
    let cube = meshes.add(Sphere::new(0.5).mesh().ico(2).expect("sphère de détail 2"));
    let mut slots = Vec::with_capacity(POOL);
    for i in 0..POOL {
        let parent = commands
            .spawn((Transform::default(), Visibility::Hidden, CloudSlot))
            .with_children(|p| {
                if let Some(h) = &vol {
                    // Un seul cube : l'ellipsoïde de densité est calculée dans le shader.
                    p.spawn((
                        Mesh3d(cube.clone()),
                        MeshMaterial3d(h.clone()),
                        Transform::from_xyz(0.0, 0.35, 0.0).with_scale(Vec3::new(1.9, 1.2, 1.9)),
                        NotShadowCaster,
                    ));
                    return;
                }
                // Les imposteurs sont créés d'après chaque nuage, au fil de la météo.
                if imposteurs.is_some() {
                    return;
                }
                for k in 0..PUFFS {
                    let h = |n: i64| unit(hash_cell(77, i as i64, k as i64, n)) as f32;
                    // Boules réparties dans un disque, plus grosses et plus basses au centre : un chou-fleur aplati.
                    let a = h(0) * std::f32::consts::TAU;
                    let r = h(1).sqrt() * 0.72;
                    let height = h(2) * 0.55 * (1.0 - 0.6 * r);
                    let size = 0.50 - 0.22 * height - 0.10 * r;
                    p.spawn((
                        Mesh3d(puff.clone()),
                        MeshMaterial3d(cloud_mat.clone()),
                        Transform::from_xyz(a.cos() * r, height + size * 0.55, a.sin() * r)
                            .with_scale(Vec3::new(size, size * 0.72, size)),
                        // Les ombres des nuages sont calculées à part, sur le sol.
                        NotShadowCaster,
                    ));
                }
            })
            .id();
        slots.push(parent);
    }
    if let Some(f) = imposteurs {
        commands.insert_resource(f);
    }
    commands.insert_resource(CloudPool {
        forme: vec![0; POOL],
        map: HashMap::new(),
        ghosts: HashMap::new(),
        fade: vec![0.0; POOL],
        base: vec![Vec3::ONE; POOL],
        free: (0..POOL).rev().collect(),
        slots,
    });
}

/// Fait avancer le soleil avec le temps de simulation : lumière, halo du ciel (dôme refait par pas de 2°), nuages
/// volumétriques. La quantification `bucket` sert aux recuissons du sol (voir `terrain.rs`).
pub fn update_sun(
    ombres: Option<Res<crate::ombres::Ombres>>,
    clock: Res<Clock>,
    args: Res<crate::Args>,
    mut state: ResMut<SunState>,
    dome_mat: Option<Res<DomeMat>>,
    mut sky_materials: ResMut<Assets<crate::sky_dome::SkyDomeMaterial>>,
    mut light: Query<(&mut Transform, &mut DirectionalLight), With<SunLight>>,
    vol: Option<Res<VolClouds>>,
    mut vol_materials: ResMut<Assets<crate::cloud_vol::CloudMaterial>>,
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
    }
    if let Some(v) = vol
        && let Some(mut m) = vol_materials.get_mut(&v.0)
    {
        m.sun = new.dir.extend(m.sun.w);
    }
}

pub fn update(
    time: Res<Time>,
    vol: Option<Res<VolClouds>>,
    mut vol_materials: ResMut<Assets<crate::cloud_vol::CloudMaterial>>,
    dome_mat: Option<Res<DomeMat>>,
    mut sky_materials: ResMut<Assets<crate::sky_dome::SkyDomeMaterial>>,
    clock: Res<Clock>,
    origin: Res<RenderOrigin>,
    mut pool: ResMut<CloudPool>,
    fabrique: Option<Res<crate::nuages_view::Fabrique>>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    cam: Query<&Transform, (With<MainCamera>, Without<SkyDome>, Without<CloudSlot>)>,
    mut dome: Query<&mut Transform, (With<SkyDome>, Without<MainCamera>, Without<CloudSlot>)>,
    mut slots: Query<
        (&mut Transform, &mut Visibility),
        (With<CloudSlot>, Without<SkyDome>, Without<MainCamera>),
    >,
) {
    let _prof = crate::prof::scope("sky::update (nuages)");
    if let Some(dm) = dome_mat
        && let Some(mut sm) = sky_materials.get_mut(&dm.0)
    {
        sm.sun.w = time.elapsed_secs();
    }
    if let Some(v) = vol
        && let Some(mut m) = vol_materials.get_mut(&v.0)
    {
        m.sun.w = time.elapsed_secs();
    }
    // Le dôme suit la caméra : on ne s'en approche jamais.
    if let (Ok(c), Ok(mut d)) = (cam.single(), dome.single_mut()) {
        d.translation = c.translation;
    }

    if std::env::var("FG_SANS_NUAGES").is_ok() {
        return;
    }
    // Nuages autour du planeur, d'après l'état réel de l'air.
    let dt = time.delta_secs().min(0.1);
    let g = clock.cur.pos;
    let keep = CLOUD_RANGE * CLOUD_KEEP;
    let rect = (g.x - keep, g.y - keep, g.x + keep, g.y + keep);
    let dist = |c: &fg_sim::fg_atmo::Cloud| ((c.x - g.x).powi(2) + (c.y - g.y).powi(2)).sqrt();
    let mut clouds = clock.sim.atmo.cumulus_in(rect, clock.sim.time());
    // Hystérésis : un nuage déjà connu reste jusqu'à `keep`, un nouveau n'entre qu'en deçà de `CLOUD_RANGE`.
    clouds.retain(|c| {
        let d = dist(c);
        if pool.map.contains_key(&c.id) || pool.ghosts.contains_key(&c.id) {
            d < keep
        } else {
            d < CLOUD_RANGE
        }
    });
    // Les plus proches d'abord : quand le parc est plein, ce sont les nouveaux lointains qui attendent, jamais un nuage
    // déjà affiché qui est évincé.
    // Les orages passent avant tout : une tour de 12 km se voit de bien plus loin qu'un petit cumulus.
    clouds.sort_by(|a, b| {
        let rang = |c: &fg_sim::fg_atmo::Cloud| dist(c) - 4.0 * c.thickness;
        rang(a).total_cmp(&rang(b))
    });

    // Les nuages disparus ne sont pas retirés d'un coup : ils s'effacent sur place.
    let present: std::collections::HashSet<u64> = clouds.iter().map(|c| c.id).collect();
    let gone: Vec<u64> = pool
        .map
        .keys()
        .copied()
        .filter(|id| !present.contains(id))
        .collect();
    for id in gone {
        if let Some(slot) = pool.map.remove(&id) {
            pool.ghosts.insert(id, slot);
        }
    }

    // Lissage de l'échelle (smoothstep) ; en dessous de 1 % on masque le nuage (pas d'échelle nulle dans le moteur).
    for c in &clouds {
        let slot = if let Some(&s) = pool.map.get(&c.id) {
            s
        } else if let Some(s) = pool.ghosts.remove(&c.id) {
            pool.map.insert(c.id, s);
            s
        } else if let Some(s) = pool.free.pop() {
            pool.map.insert(c.id, s);
            pool.fade[s] = 0.0;
            s
        } else {
            continue;
        };
        pool.fade[slot] = fade_step(pool.fade[slot], dt, true);
        let Ok((mut t, mut v)) = slots.get_mut(pool.slots[slot]) else {
            continue;
        };
        let base = clock.sim.ground.height(c.x, c.y) + c.base_agl;
        t.translation = to_render(DVec3::new(c.x, c.y, base), origin.0);
        if let Some(f) = &fabrique {
            // Cartes en mètres, refaites seulement quand la forme calculée change sensiblement.
            let proche = dist(c) < 9_000.0;
            let signature = crate::nuages_view::signature(c, proche);
            if pool.forme[slot] != signature {
                pool.forme[slot] = signature;
                let parent = pool.slots[slot];
                commands.entity(parent).despawn_children();
                let sol = c
                    .tornade
                    .map_or(0.0, |v| clock.sim.ground.height(v.x, v.y) - base);
                f.garnir(&mut commands, &mut meshes, parent, c, proche, sol as f32);
            }
            pool.base[slot] = Vec3::ONE;
            let k = shown(pool.fade[slot]);
            t.rotation = Quat::IDENTITY;
            t.scale = Vec3::splat(k.max(0.01));
            *v = if k < 0.01 {
                Visibility::Hidden
            } else {
                Visibility::Visible
            };
            continue;
        }
        // Orientation propre à chaque nuage, stable pendant sa vie (tirée de son identifiant) : elle varie la forme
        // des amas de sphères et sert de graine au bruit des nuages volumétriques.
        t.rotation = Quat::from_rotation_y(
            unit(hash_cell(31, (c.id >> 32) as i64, c.id as u32 as i64, 0)) as f32
                * std::f32::consts::TAU,
        );
        // Nuage plus large que le thermique : le chou-fleur déborde de la colonne d'air qui le nourrit.
        let radius = (c.radius * 1.6).max(60.0) as f32;
        let full = Vec3::new(radius, (c.thickness.max(60.0)) as f32, radius);
        pool.base[slot] = full;
        let k = shown(pool.fade[slot]);
        t.scale = full * k.max(0.01);
        *v = if k < 0.01 {
            Visibility::Hidden
        } else {
            Visibility::Visible
        };
    }

    // Fantômes : même forme, même place, échelle qui décroît ; l'emplacement est libéré une fois effacé.
    let ids: Vec<(u64, usize)> = pool.ghosts.iter().map(|(&i, &s)| (i, s)).collect();
    for (id, slot) in ids {
        pool.fade[slot] = fade_step(pool.fade[slot], dt, false);
        let k = shown(pool.fade[slot]);
        if let Ok((mut t, mut v)) = slots.get_mut(pool.slots[slot]) {
            t.scale = pool.base[slot] * k.max(0.01);
            if k < 0.01 {
                *v = Visibility::Hidden;
            }
        }
        if pool.fade[slot] <= 0.0 {
            pool.ghosts.remove(&id);
            pool.free.push(slot);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_fondu_d_un_nuage_est_monotone_borne_et_sans_saut() {
        // Apparition à 60 i/s, puis à 10 i/s (le pas est borné à 0,1 s dans le système) : l'échelle monte sans jamais reculer,
        // commence à 0, finit à 1 exactement, et ne bouge jamais de plus de 1,5 × dt / FADE_S par image (pente maximale du
        // lissage cubique : 1,5).
        for dt in [1.0f32 / 240.0, 1.0 / 60.0, 0.1] {
            let (mut f, mut prev) = (0.0f32, shown(0.0));
            assert_eq!(prev, 0.0);
            let mut frames = 0;
            while f < 1.0 {
                f = fade_step(f, dt, true);
                let s = shown(f);
                assert!(s >= prev, "recul à {f}");
                assert!(
                    s - prev <= 1.5 * dt / FADE_S + 1e-6,
                    "saut de {} à dt = {dt}",
                    s - prev
                );
                prev = s;
                frames += 1;
                assert!(frames < 100_000);
            }
            assert_eq!((f, shown(f)), (1.0, 1.0));
            // Durée : FADE_S secondes, à un pas près.
            assert!(
                (frames as f32 * dt - FADE_S).abs() <= dt + 1e-4,
                "{frames} images à dt = {dt}"
            );
        }
    }

    #[test]
    fn le_fondu_inverse_ramene_exactement_a_zero_et_une_reapparition_reprend_ou_elle_en_est() {
        // Disparition complète.
        let mut f = 1.0f32;
        for _ in 0..1000 {
            f = fade_step(f, 0.1, false);
        }
        assert_eq!((f, shown(f)), (0.0, 0.0));
        // Un nuage qui s'efface à mi-course puis revient (hystérésis, « fantôme » récupéré) reprend sans saut : l'opacité est
        // continue, seul le sens change.
        let a = fade_step(0.0, 1.0, true); // 0,4
        let b = fade_step(a, 0.5, false); // 0,2
        let c = fade_step(b, 0.5, true); // 0,4
        assert!((a - 0.4).abs() < 1e-6 && (b - 0.2).abs() < 1e-6 && (c - 0.4).abs() < 1e-6);
        // Valeurs folles : borné dans [0, 1].
        assert_eq!(fade_step(0.5, f32::INFINITY, true), 1.0);
        assert_eq!(fade_step(0.5, f32::INFINITY, false), 0.0);
    }

    #[test]
    fn la_diffusion_multiple_et_la_phase_sont_actives_par_defaut_et_se_coupent() {
        // `multi_scatter` sert aux deux réglages (1 par défaut, 0 une fois coupé).
        assert_eq!(multi_scatter(false), 1.0);
        assert_eq!(multi_scatter(true), 0.0);
    }

    #[test]
    fn le_style_des_nuages_suit_les_options() {
        assert_eq!(cloud_style(false, false), 2.0); // défaut : bourgeons
        assert_eq!(cloud_style(false, true), 1.0); // --sans-bourgeons
        assert_eq!(cloud_style(true, false), 0.0); // --nuages-simple
        assert_eq!(cloud_style(true, true), 0.0); // le rendu simple l'emporte
    }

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
