//! Globe terrestre 3D de l'écran « carte » : toute la Terre (ellipsoïde WGS84, positions en f64), tuiles à niveaux de détail
//! choisis selon la distance de la caméra, rotation en glissant avec inertie, zoom continu de l'espace jusqu'à
//! l'aérodrome, vol de caméra vers un résultat de recherche, marqueurs d'aérodromes regroupés selon le zoom.
//!
//! Imagerie : Natural Earth I avec relief ombré (domaine public), 4096 × 2048, `assets/carte/terre_4096.jpg`. Il n'y a pas
//! de modèle numérique de terrain mondial dans le dépôt : le relief est celui de l'ombrage de l'image. Au plus près du sol,
//! la texture reste floue (un texel mesure environ 10 km) : c'est la texture de remplacement documentée, en attendant
//! une imagerie mondiale à plus haute résolution.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, mpsc};

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::RenderLayers,
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    input::mouse::{AccumulatedMouseScroll, MouseScrollUnit},
    mesh::{Indices, PrimitiveTopology},
    picking::{
        hover::{HoverMap, Hovered},
        pointer::PointerId,
    },
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    window::PrimaryWindow,
};

use super::monde::*;
use super::shell::{Ecran, EntiteShell, Nav};
use super::theme::*;
use super::widgets::Bulle;

/// Couche de rendu du globe (les autres scènes de l'interface n'y voient rien).
pub const COUCHE: usize = 2;

const JPEG_TERRE: &[u8] = include_bytes!("../../../../assets/carte/terre_4096.jpg");

/// Texture de la Terre, décodée dans un fil d'exécution à part (le décodage et les mipmaps prennent une fraction de seconde).
#[derive(Resource)]
pub struct TextureTerre {
    pub image: Option<Handle<Image>>,
    reception: Mutex<mpsc::Receiver<Image>>,
}

/// Lance le décodage de la texture au passage dans la nouvelle interface.
pub fn charger_texture(mut commands: Commands) {
    let (tx, rx) = mpsc::channel();
    // La base des aérodromes se charge en même temps : l'écran carte s'ouvre sans à-coup.
    std::thread::spawn(|| {
        let _ = base();
    });
    std::thread::spawn(move || {
        if let Some(img) = decoder_terre() {
            let _ = tx.send(img);
        }
    });
    commands.insert_resource(TextureTerre {
        image: None,
        reception: Mutex::new(rx),
    });
}

/// Décode le JPEG et construit la chaîne de mipmaps (moyenne 2 × 2) pour que la Terre ne scintille pas de loin.
fn decoder_terre() -> Option<Image> {
    let im = image::load_from_memory_with_format(JPEG_TERRE, image::ImageFormat::Jpeg)
        .ok()?
        .to_rgba8();
    let (l, h) = (im.width() as usize, im.height() as usize);
    let mut niveaux = vec![im.into_raw()];
    let (mut cl, mut ch) = (l, h);
    while cl > 1 && ch > 1 {
        let (nl, nh) = (cl / 2, ch / 2);
        let src = niveaux.last()?;
        let mut dst = vec![0u8; nl * nh * 4];
        for y in 0..nh {
            for x in 0..nl {
                for c in 0..4 {
                    let i =
                        |dx: usize, dy: usize| src[((y * 2 + dy) * cl + x * 2 + dx) * 4 + c] as u32;
                    dst[(y * nl + x) * 4 + c] =
                        ((i(0, 0) + i(1, 0) + i(0, 1) + i(1, 1) + 2) / 4) as u8;
                }
            }
        }
        niveaux.push(dst);
        cl = nl;
        ch = nh;
        if niveaux.len() >= 9 {
            break;
        }
    }
    let n = niveaux.len();
    let data: Vec<u8> = niveaux.iter().flatten().copied().collect();
    let mut image = Image::new(
        Extent3d {
            width: l as u32,
            height: h as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        niveaux[0].clone(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.mip_level_count = n as u32;
    image.data = Some(data);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::ClampToEdge,
        anisotropy_clamp: 8,
        ..ImageSamplerDescriptor::linear()
    });
    Some(image)
}

/// Reçoit l'image décodée et l'ajoute aux ressources.
pub fn recevoir_texture(mut tex: ResMut<TextureTerre>, mut images: ResMut<Assets<Image>>) {
    if tex.image.is_some() {
        return;
    }
    let recu = tex.reception.lock().ok().and_then(|r| r.try_recv().ok());
    if let Some(img) = recu {
        tex.image = Some(images.add(img));
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// État du globe
// ---------------------------------------------------------------------------------------------------------------------

/// Vol de caméra vers une destination.
struct VolCamera {
    de: Vue,
    vers: Vue,
    t: f64,
    duree: f64,
}

#[derive(Resource)]
pub struct Globe {
    pub vue: Vue,
    /// Altitude visée par le zoom (la vue la rejoint en douceur).
    pub alt_cible: f64,
    /// Vitesse de rotation en degrés par seconde (inertie).
    vitesse: (f64, f64),
    vol: Option<VolCamera>,
    /// Aérodrome sélectionné (indice dans la base).
    pub selection: Option<usize>,
    /// Point de départ en vol choisi par un clic sur le globe : (latitude, longitude).
    pub point_vol: Option<(f64, f64)>,
    tuiles: HashMap<Tuile, Entity>,
    materiau: Handle<StandardMaterial>,
    materiau_a_texture: bool,
    /// Point du globe attrapé par le curseur au début du glissement.
    attrape: Option<(f64, f64)>,
    /// Position du curseur à l'appui (pour distinguer un clic d'un glissement).
    appui: Option<Vec2>,
    dernier_curseur: Option<Vec2>,
    /// La vue ou la fenêtre a changé : tuiles et marqueurs à recalculer.
    modifiee: bool,
    taille: Vec2,
    /// Les vues utilisées par le dernier calcul des marqueurs (pour ne pas tout refaire à chaque image).
    derniers_marqueurs: Option<(Vue, Vec2, Option<usize>, Option<(f64, f64)>)>,
}

impl Globe {
    /// Demande un vol de caméra vers un point, à une altitude donnée.
    pub fn voler_vers(&mut self, lat: f64, lon: f64, alt_km: f64) {
        let vers = Vue {
            lat,
            lon,
            alt_km: alt_km.clamp(ALT_MIN_KM, ALT_MAX_KM),
            cap: 0.0,
        };
        let distance = distance_km(self.vue.lat, self.vue.lon, lat, lon);
        let duree = (0.9 + distance / 4500.0).clamp(0.9, 3.2);
        self.vol = Some(VolCamera {
            de: self.vue,
            vers,
            t: 0.0,
            duree,
        });
        self.vitesse = (0.0, 0.0);
        self.alt_cible = vers.alt_km;
    }

    pub fn zoom(&mut self, facteur: f64) {
        self.vol = None;
        self.alt_cible = (self.alt_cible * facteur).clamp(ALT_MIN_KM, ALT_MAX_KM);
    }
}

#[derive(Component)]
pub struct CameraGlobe;

#[derive(Component)]
pub struct SoleilGlobe;

#[derive(Component)]
pub struct EntiteGlobe;

/// Coque de l'atmosphère : un halo bleu autour de la Terre, visible de l'espace seulement.
#[derive(Component)]
pub struct Halo;

/// Vue d'ouverture : la Terre vue de loin, centrée sur l'Europe.
pub fn vue_initiale() -> Vue {
    Vue {
        lat: 40.0,
        lon: 8.0,
        alt_km: 17_000.0,
        cap: 0.0,
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Création et destruction
// ---------------------------------------------------------------------------------------------------------------------

/// Crée ou détruit la scène du globe selon l'écran courant.
pub fn gerer_vie(
    mut commands: Commands,
    nav: Option<Res<Nav>>,
    globe: Option<Res<Globe>>,
    entites: Query<Entity, With<EntiteGlobe>>,
    mut materiaux: ResMut<Assets<StandardMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    etat: Res<super::carte::EtatCarte>,
    prep: Res<super::shell::Preparation>,
) {
    let Some(nav) = nav else {
        return;
    };
    let veut = nav.ecran == Ecran::Carte;
    if veut && globe.is_none() {
        let materiau = materiaux.add(StandardMaterial {
            base_color: Color::srgb(0.05, 0.10, 0.20),
            perceptual_roughness: 0.9,
            reflectance: 0.04,
            cull_mode: None,
            ..default()
        });
        let base = base();
        let mut vue = vue_initiale();
        let mut selection = None;
        // Reprend la sélection précédente, ou celle du terrain choisi.
        let id = etat
            .selection
            .clone()
            .unwrap_or_else(|| prep.terrain.ident.clone());
        let mut arrivee = None;
        if let Some(i) = base.trouver(&id) {
            let a = &base.liste[i];
            arrivee = Some((a.lat, a.lon));
            selection = Some(i);
        }
        // Essais et captures : `--globe-vue <lat> <lon> <altitude km>`.
        let a: Vec<String> = std::env::args().collect();
        if let Some(i) = a.iter().position(|x| x == "--globe-vue") {
            let n = |k: usize| a.get(i + k).and_then(|v| v.parse::<f64>().ok());
            if let (Some(lat), Some(lon), Some(alt)) = (n(1), n(2), n(3)) {
                vue = Vue {
                    lat,
                    lon,
                    alt_km: alt.clamp(ALT_MIN_KM, ALT_MAX_KM),
                    cap: 0.0,
                };
                arrivee = None;
            }
        }
        let mut neuf = Globe {
            vue,
            alt_cible: vue.alt_km,
            vitesse: (0.0, 0.0),
            vol: None,
            selection,
            point_vol: None,
            tuiles: HashMap::new(),
            materiau,
            materiau_a_texture: false,
            attrape: None,
            appui: None,
            dernier_curseur: None,
            modifiee: true,
            taille: Vec2::ZERO,
            derniers_marqueurs: None,
        };
        // On arrive de l'espace : la caméra descend vers le terrain choisi.
        if let Some((lat, lon)) = arrivee {
            neuf.voler_vers(lat, lon, 2500.0);
        }
        commands.insert_resource(neuf);
        commands.spawn((
            EntiteGlobe,
            EntiteShell,
            CameraGlobe,
            Camera3d::default(),
            Camera {
                order: 1,
                clear_color: ClearColorConfig::Custom(Color::srgb(0.012, 0.018, 0.035)),
                ..default()
            },
            Projection::Perspective(PerspectiveProjection {
                fov: FOV_VERTICAL as f32,
                near: 0.05,
                far: 60_000.0,
                ..default()
            }),
            Msaa::Sample4,
            AmbientLight {
                color: Color::srgb(0.70, 0.80, 1.0),
                brightness: 260.0,
                affects_lightmapped_meshes: false,
            },
            RenderLayers::layer(COUCHE),
            Transform::from_xyz(0.0, 0.0, 30_000.0).looking_at(Vec3::ZERO, Vec3::Y),
        ));
        commands.spawn((
            EntiteGlobe,
            EntiteShell,
            SoleilGlobe,
            DirectionalLight {
                illuminance: 9_000.0,
                color: Color::srgb(1.0, 0.97, 0.92),
                shadow_maps_enabled: false,
                ..default()
            },
            RenderLayers::layer(COUCHE),
            Transform::default(),
        ));
        // Atmosphère : trois coques additives faibles, vues par l'intérieur, forment un dégradé autour de la Terre.
        let coque = meshes.add(Sphere::new(1.0).mesh().uv(72, 36));
        for (echelle, intensite) in [(1.007, 0.050), (1.016, 0.028), (1.030, 0.014)] {
            let a = WGS84_A as f32 / 1000.0 * echelle;
            commands.spawn((
                EntiteGlobe,
                Halo,
                Mesh3d(coque.clone()),
                MeshMaterial3d(materiaux.add(StandardMaterial {
                    base_color: Color::srgb(0.25, 0.55, 1.0).with_alpha(intensite),
                    unlit: true,
                    alpha_mode: AlphaMode::Add,
                    cull_mode: Some(bevy::render::render_resource::Face::Front),
                    ..default()
                })),
                Transform::from_scale(Vec3::new(a, a * (1.0 - WGS84_F as f32), a)),
                RenderLayers::layer(COUCHE),
            ));
        }
    } else if !veut && globe.is_some() {
        for e in &entites {
            commands.entity(e).despawn();
        }
        commands.remove_resource::<Globe>();
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Entrées : glisser, zoom, inertie, vol
// ---------------------------------------------------------------------------------------------------------------------

fn vec3(v: [f64; 3]) -> Vec3 {
    Vec3::new(v[0] as f32, v[1] as f32, v[2] as f32)
}

/// Un nœud d'interface qui capte la souris est survolé : le globe ne doit pas réagir.
fn interface_survolee(hover: &HoverMap, marques: &Query<(), With<Marque>>) -> bool {
    hover
        .get(&PointerId::Mouse)
        .is_some_and(|m| m.keys().any(|e| marques.get(*e).is_err()))
}

#[allow(clippy::too_many_arguments)]
pub fn entrees(
    temps: Res<Time>,
    fenetre: Query<&Window, With<PrimaryWindow>>,
    souris: Res<ButtonInput<MouseButton>>,
    clavier: Res<ButtonInput<KeyCode>>,
    molette: Res<AccumulatedMouseScroll>,
    hover: Res<HoverMap>,
    marques: Query<(), With<Marque>>,
    saisie: Res<super::carte::EtatCarte>,
    pref: Res<super::reglages::PrefInterface>,
    prep: Res<super::shell::Preparation>,
    globe: Option<ResMut<Globe>>,
) {
    let Some(mut g) = globe else {
        return;
    };
    let Ok(f) = fenetre.single() else {
        return;
    };
    let dt = temps.delta_secs_f64().min(0.1);
    let taille = Vec2::new(f.width(), f.height());
    if g.taille != taille {
        g.taille = taille;
        g.modifiee = true;
    }
    let curseur = f.cursor_position();
    let libre = curseur.is_some() && !interface_survolee(&hover, &marques);

    // Vol de caméra en cours : il l'emporte sur le glissement (un nouveau glissement l'interrompt).
    let mut vol_termine = false;
    if let Some(vol) = g.vol.as_mut() {
        vol.t += if pref.animations_reduites {
            1.0
        } else {
            dt / vol.duree
        };
        let v = interpoler(&vol.de, &vol.vers, vol.t);
        vol_termine = vol.t >= 1.0;
        g.vue = v;
        g.modifiee = true;
    }
    if vol_termine {
        g.vol = None;
    }
    let glisse = souris.pressed(MouseButton::Left);
    if souris.just_pressed(MouseButton::Left) && libre {
        g.vol = None;
        g.attrape = curseur.and_then(|c| {
            let r = g.vue.repere();
            viser(&r, c.x as f64, c.y as f64, taille.x as f64, taille.y as f64)
        });
        g.vitesse = (0.0, 0.0);
        g.appui = curseur;
    }
    // Un simple clic (sans glissement) place le point de départ en vol, en France.
    if souris.just_released(MouseButton::Left)
        && let (Some(p0), Some(c)) = (g.appui.take(), curseur)
        && p0.distance(c) < 5.0
        && matches!(prep.depart, super::shell::Depart::Vol { .. })
    {
        let r = g.vue.repere();
        if let Some((la, lo)) = viser(&r, c.x as f64, c.y as f64, taille.x as f64, taille.y as f64)
            && en_france(la, lo)
        {
            g.point_vol = Some((la, lo));
            g.derniers_marqueurs = None;
        }
    }
    if !glisse {
        g.attrape = None;
    }
    if let (Some((la0, lo0)), Some(c)) = (g.attrape, curseur) {
        let r = g.vue.repere();
        if let Some((la1, lo1)) =
            viser(&r, c.x as f64, c.y as f64, taille.x as f64, taille.y as f64)
        {
            let dlat = la0 - la1;
            let mut dlon = lo0 - lo1;
            if dlon > 180.0 {
                dlon -= 360.0;
            } else if dlon < -180.0 {
                dlon += 360.0;
            }
            g.vue.lat = (g.vue.lat + dlat).clamp(-85.0, 85.0);
            g.vue.lon = lon_normalisee(g.vue.lon + dlon);
            // Vitesse lissée pour l'inertie au relâchement.
            let (vl, vo) = (dlat / dt.max(1e-3), dlon / dt.max(1e-3));
            g.vitesse = (g.vitesse.0 * 0.6 + vl * 0.4, g.vitesse.1 * 0.6 + vo * 0.4);
            g.modifiee = true;
        }
    } else if g.vol.is_none() && (g.vitesse.0.abs() > 0.02 || g.vitesse.1.abs() > 0.02) {
        let (vl, vo) = g.vitesse;
        g.vue.lat = (g.vue.lat + vl * dt).clamp(-85.0, 85.0);
        g.vue.lon = lon_normalisee(g.vue.lon + vo * dt);
        let k = (-3.2 * dt).exp();
        g.vitesse = (vl * k, vo * k);
        g.modifiee = true;
    }

    // Zoom à la molette (continu), au clavier (+ et -) quand aucune saisie n'est en cours.
    let mut facteur = 1.0;
    if libre && molette.delta.y != 0.0 {
        let pas = match molette.unit {
            MouseScrollUnit::Line => molette.delta.y as f64,
            MouseScrollUnit::Pixel => molette.delta.y as f64 / 40.0,
        };
        facteur *= (-pas * 0.16).exp();
    }
    if !saisie.saisie {
        if clavier.pressed(KeyCode::Equal) || clavier.pressed(KeyCode::NumpadAdd) {
            facteur *= (-1.6 * dt).exp();
        }
        if clavier.pressed(KeyCode::Minus) || clavier.pressed(KeyCode::NumpadSubtract) {
            facteur *= (1.6 * dt).exp();
        }
    }
    if facteur != 1.0 {
        g.zoom(facteur);
    }
    // Rotation du cap au bouton droit (glisser horizontalement).
    if souris.pressed(MouseButton::Right) && libre {
        let (cur, dernier) = (curseur.unwrap_or_default(), g.dernier_curseur);
        if let Some(d) = dernier {
            g.vue.cap = (g.vue.cap + (cur.x - d.x) as f64 * 0.25).rem_euclid(360.0);
            g.modifiee = true;
        }
    }
    g.dernier_curseur = curseur;
    // L'altitude rejoint sa cible en douceur (hors vol : le vol règle lui-même l'altitude).
    if g.vol.is_none() && (g.vue.alt_km - g.alt_cible).abs() > g.vue.alt_km * 1e-4 {
        let k = 1.0 - (-9.0 * dt).exp();
        let cible = g.alt_cible;
        g.vue.alt_km = (g.vue.alt_km.ln() + (cible.ln() - g.vue.alt_km.ln()) * k).exp();
        g.modifiee = true;
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Caméra, soleil, tuiles
// ---------------------------------------------------------------------------------------------------------------------

#[allow(clippy::type_complexity)]
pub fn placer_camera(
    globe: Option<Res<Globe>>,
    mut camera: Query<(&mut Transform, &mut Projection), (With<CameraGlobe>, Without<SoleilGlobe>)>,
    mut soleil: Query<&mut Transform, (With<SoleilGlobe>, Without<CameraGlobe>)>,
    mut halos: Query<&mut Visibility, With<Halo>>,
) {
    let Some(g) = globe else {
        return;
    };
    let Ok((mut tf, mut proj)) = camera.single_mut() else {
        return;
    };
    for mut v in &mut halos {
        let voulu = if g.vue.alt_km > 500.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *v != voulu {
            *v = voulu;
        }
    }
    let r = g.vue.repere();
    *tf = Transform::from_translation(vec3(r.pos)).looking_to(vec3(r.avant), vec3(r.haut));
    if let Projection::Perspective(p) = proj.as_mut() {
        p.near = (g.vue.alt_km * 0.12).clamp(0.03, 800.0) as f32;
        p.far = (norme(r.pos) + 8000.0) as f32;
    }
    // Le soleil éclaire l'hémisphère visible, un peu de côté : le relief et la rondeur ressortent.
    if let Ok(mut s) = soleil.single_mut() {
        let dir = Quat::from_rotation_y(0.55) * Quat::from_rotation_x(-0.45);
        s.rotation = tf.rotation * dir;
    }
}

fn mesh_tuile(t: Tuile) -> Mesh {
    const N: usize = 16;
    let (s, n, o, e) = t.bornes();
    let cote_km = t.taille_deg().to_radians() * RAYON_KM;
    let jupe = (cote_km * 0.04).clamp(0.3, 500.0);
    // Sommets de surface : de haut en bas (nord vers sud), de gauche à droite (ouest vers est).
    let mut pts: Vec<(f64, f64, f64)> = Vec::with_capacity((N + 1) * (N + 1) + 4 * (N + 1));
    for j in 0..=N {
        let lat = n + (s - n) * j as f64 / N as f64;
        for i in 0..=N {
            pts.push((lat, o + (e - o) * i as f64 / N as f64, 0.0));
        }
    }
    // Jupes sous les bords : elles cachent les fentes entre tuiles de niveaux différents.
    let base_jupe = pts.len() as u32;
    for i in 0..=N {
        pts.push((n, o + (e - o) * i as f64 / N as f64, -jupe)); // nord
    }
    for i in 0..=N {
        pts.push((s, o + (e - o) * i as f64 / N as f64, -jupe)); // sud
    }
    for j in 0..=N {
        pts.push((n + (s - n) * j as f64 / N as f64, o, -jupe)); // ouest
    }
    for j in 0..=N {
        pts.push((n + (s - n) * j as f64 / N as f64, e, -jupe)); // est
    }
    let mut pos: Vec<[f32; 3]> = Vec::with_capacity(pts.len());
    let mut nor: Vec<[f32; 3]> = Vec::with_capacity(pts.len());
    let mut uv: Vec<[f32; 2]> = Vec::with_capacity(pts.len());
    for (lat, lon, h) in &pts {
        let p = ecef_km(*lat, *lon, *h);
        let (phi, lam) = (lat.to_radians(), lon.to_radians());
        pos.push([p[0] as f32, p[1] as f32, p[2] as f32]);
        nor.push([
            (phi.cos() * lam.cos()) as f32,
            phi.sin() as f32,
            (-phi.cos() * lam.sin()) as f32,
        ]);
        uv.push([
            ((lon + 180.0) / 360.0) as f32,
            ((90.0 - lat) / 180.0) as f32,
        ]);
    }
    let mut idx: Vec<u32> = Vec::new();
    let w = (N + 1) as u32;
    for j in 0..N as u32 {
        for i in 0..N as u32 {
            let a = j * w + i;
            idx.extend([a, a + w, a + 1, a + 1, a + w, a + w + 1]);
        }
    }
    // Quatre jupes : indice du sommet de surface qui correspond au i-ème sommet de jupe du bord k.
    let surface = |k: usize, i: u32| -> u32 {
        match k {
            0 => i,
            1 => N as u32 * w + i,
            2 => i * w,
            _ => i * w + N as u32,
        }
    };
    for k in 0..4 {
        for i in 0..N as u32 {
            let (a, b) = (surface(k, i), surface(k, i + 1));
            let (c, d) = (
                base_jupe + k as u32 * w + i,
                base_jupe + k as u32 * w + i + 1,
            );
            idx.extend([a, c, b, b, c, d]);
        }
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    mesh.insert_indices(Indices::U32(idx));
    mesh
}

/// Met à jour l'ensemble des tuiles affichées (créées à la volée, retirées quand la caméra s'éloigne).
pub fn maj_tuiles(
    mut commands: Commands,
    globe: Option<ResMut<Globe>>,
    tex: Option<Res<TextureTerre>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materiaux: ResMut<Assets<StandardMaterial>>,
) {
    let Some(mut g) = globe else {
        return;
    };
    // La texture arrive : le matériau la prend.
    if !g.materiau_a_texture
        && let Some(h) = tex.as_ref().and_then(|t| t.image.clone())
        && let Some(mut m) = materiaux.get_mut(&g.materiau)
    {
        // Teinte légèrement assombrie : les textes de l'interface restent lisibles sur la Terre claire.
        m.base_color = Color::srgb(0.66, 0.70, 0.76);
        m.base_color_texture = Some(h);
        g.materiau_a_texture = true;
    }
    if !g.modifiee {
        return;
    }
    let voulues: HashSet<Tuile> = choisir_tuiles(&g.vue.repere()).into_iter().collect();
    let retirer: Vec<Tuile> = g
        .tuiles
        .keys()
        .filter(|t| !voulues.contains(t))
        .copied()
        .collect();
    for t in retirer {
        if let Some(e) = g.tuiles.remove(&t) {
            commands.entity(e).despawn();
        }
    }
    for t in voulues {
        if g.tuiles.contains_key(&t) {
            continue;
        }
        let e = commands
            .spawn((
                EntiteGlobe,
                Mesh3d(meshes.add(mesh_tuile(t))),
                MeshMaterial3d(g.materiau.clone()),
                Transform::default(),
                RenderLayers::layer(COUCHE),
            ))
            .id();
        g.tuiles.insert(t, e);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Marqueurs (nœuds d'interface réutilisés)
// ---------------------------------------------------------------------------------------------------------------------

const POOL: usize = 220;

/// Ce que représente un marqueur.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cible {
    Aerodrome(usize),
    Groupe {
        lat: f64,
        lon: f64,
    },
    /// Point de départ en vol choisi par un clic.
    Depart,
}

#[derive(Component)]
pub struct Marque {
    pub cible: Option<Cible>,
}

#[derive(Component)]
pub struct RacineMarqueurs;

#[derive(Component)]
pub struct TexteMarque;

/// Crée le réservoir de marqueurs (une fois, avec le globe) : des nœuds absolus, invisibles tant qu'inutilisés.
pub fn creer_marqueurs(
    mut commands: Commands,
    globe: Option<Res<Globe>>,
    existants: Query<(), With<RacineMarqueurs>>,
) {
    if globe.is_none() || !existants.is_empty() {
        return;
    }
    let racine = commands
        .spawn((
            EntiteGlobe,
            EntiteShell,
            RacineMarqueurs,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
            GlobalZIndex(-5),
            Pickable::IGNORE,
        ))
        .id();
    for _ in 0..POOL {
        let t = commands
            .spawn((
                TexteMarque,
                Text::new(""),
                police(T_PETIT, Graisse::Gras),
                TextColor(TEXTE),
                Pickable::IGNORE,
            ))
            .id();
        let m = commands
            .spawn((
                Marque { cible: None },
                Node {
                    position_type: PositionType::Absolute,
                    display: Display::None,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(2.5)),
                    ..default()
                },
                BackgroundColor(Color::NONE),
                BorderColor::all(Color::NONE),
                Hovered::default(),
                Bulle(String::new()),
            ))
            .add_child(t)
            .id();
        commands.entity(racine).add_child(m);
    }
}

/// Clic sur un marqueur : sélection d'un aérodrome, ou zoom sur un groupe.
pub fn clic_marque(
    mut ev: On<PointerClick>,
    marques: Query<&Marque>,
    globe: Option<ResMut<Globe>>,
    mut etat: ResMut<super::carte::EtatCarte>,
    nav: Option<ResMut<Nav>>,
) {
    let (Some(mut g), Some(mut nav)) = (globe, nav) else {
        return;
    };
    let Ok(m) = marques.get(ev.entity) else {
        return;
    };
    match m.cible {
        Some(Cible::Aerodrome(i)) => {
            g.selection = Some(i);
            etat.selection = Some(base().liste[i].ident.clone());
            nav.actualiser();
        }
        Some(Cible::Groupe { lat, lon }) => {
            let alt = (g.vue.alt_km * 0.32).max(ALT_MIN_KM * 2.0);
            g.voler_vers(lat, lon, alt);
        }
        Some(Cible::Depart) | None => return,
    }
    ev.propagate(false);
}

#[allow(clippy::too_many_arguments)]
pub fn maj_marqueurs(
    globe: Option<ResMut<Globe>>,
    scale: Res<UiScale>,
    mut marques: Query<(
        &mut Marque,
        &mut Node,
        &mut BackgroundColor,
        &mut BorderColor,
        &mut Bulle,
        &Children,
    )>,
    mut textes: Query<(&mut Text, &mut TextColor), With<TexteMarque>>,
) {
    let Some(mut g) = globe else {
        return;
    };
    if g.taille == Vec2::ZERO {
        return;
    }
    let courant = (g.vue, g.taille, g.selection, g.point_vol);
    let inchange = g.derniers_marqueurs.is_some_and(|(v, t, s, p)| {
        (v.lat - courant.0.lat).abs() < 1e-5
            && (v.lon - courant.0.lon).abs() < 1e-5
            && (v.alt_km / courant.0.alt_km - 1.0).abs() < 1e-4
            && (v.cap - courant.0.cap).abs() < 1e-4
            && t == courant.1
            && s == courant.2
            && p == courant.3
    });
    if inchange {
        return;
    }
    g.derniers_marqueurs = Some(courant);
    let (l, h) = (g.taille.x as f64, g.taille.y as f64);
    let r = g.vue.repere();
    let cellule = if g.vue.alt_km > 5000.0 { 86.0 } else { 56.0 };
    let mut liste = marqueurs(base(), &r, g.vue.alt_km, l, h, cellule, POOL - 2);
    // Le terrain sélectionné est toujours montré, seul.
    if let Some(i) = g.selection {
        liste.retain(|m| !matches!(m, Marqueur::Seul { idx, .. } if *idx == i));
        let p = base().liste[i].pos;
        if visible(&r, p)
            && let Some((x, y)) = projeter(&r, p, l, h)
        {
            liste.insert(
                0,
                Marqueur::Seul {
                    idx: i,
                    x: x as f32,
                    y: y as f32,
                },
            );
        }
    }
    if let Some((la, lo)) = g.point_vol {
        let p = ecef_km(la, lo, 0.0);
        if visible(&r, p)
            && let Some((x, y)) = projeter(&r, p, l, h)
        {
            liste.insert(
                0,
                Marqueur::Depart {
                    x: x as f32,
                    y: y as f32,
                },
            );
        }
    }
    let k = 1.0 / scale.0.max(0.1);
    let mut suivants = liste.iter();
    for (mut m, mut n, mut fond, mut bord, mut bulle, enfants) in &mut marques {
        let Some(mq) = suivants.next() else {
            if n.display != Display::None {
                n.display = Display::None;
                m.cible = None;
            }
            continue;
        };
        let (cible, x, y, taille, couleur_fond, couleur_bord, texte, nom, couleur_texte) = match mq
        {
            Marqueur::Seul { idx, x, y } => {
                let a = &base().liste[*idx];
                let choisi = g.selection == Some(*idx);
                let (fond, bord) = if a.jouable() {
                    (
                        if choisi { Color::WHITE } else { ACCENT },
                        if choisi {
                            ACCENT
                        } else {
                            Color::srgba(1.0, 1.0, 1.0, 0.85)
                        },
                    )
                } else {
                    (
                        Color::srgba(0.05, 0.07, 0.10, 0.55),
                        Color::srgba(0.75, 0.80, 0.88, 0.50),
                    )
                };
                let t = if choisi {
                    26.0
                } else if a.jouable() {
                    17.0
                } else {
                    11.0
                };
                let nom = if a.jouable() {
                    a.nom.clone()
                } else {
                    format!("{} · bientôt", a.nom)
                };
                (
                    Cible::Aerodrome(*idx),
                    *x,
                    *y,
                    t,
                    fond,
                    bord,
                    String::new(),
                    nom,
                    TEXTE,
                )
            }
            Marqueur::Depart { x, y } => (
                Cible::Depart,
                *x,
                *y,
                20.0,
                ACCENT,
                Color::WHITE,
                String::new(),
                "Départ en vol".to_string(),
                TEXTE,
            ),
            Marqueur::Groupe { n, lat, lon, x, y } => {
                let t = if *n >= 100 {
                    46.0
                } else if *n >= 10 {
                    40.0
                } else {
                    34.0
                };
                (
                    Cible::Groupe {
                        lat: *lat,
                        lon: *lon,
                    },
                    *x,
                    *y,
                    t,
                    Color::srgba(0.06, 0.12, 0.20, 0.78),
                    Color::srgba(0.60, 0.80, 1.0, 0.55),
                    if *n >= 1000 {
                        format!("{}k", n / 1000)
                    } else {
                        n.to_string()
                    },
                    format!("{n} aérodromes"),
                    TEXTE,
                )
            }
        };
        m.cible = Some(cible);
        n.display = Display::Flex;
        n.width = px(taille);
        n.height = px(taille);
        n.border_radius = BorderRadius::all(px(taille / 2.0));
        n.left = px(x * k - taille / 2.0);
        n.top = px(y * k - taille / 2.0);
        fond.0 = couleur_fond;
        *bord = BorderColor::all(couleur_bord);
        if bulle.0 != nom {
            bulle.0 = nom;
        }
        for e in enfants.iter() {
            if let Ok((mut t, mut c)) = textes.get_mut(e) {
                if t.0 != texte {
                    t.0 = texte.clone();
                }
                c.0 = couleur_texte;
            }
        }
    }
}

pub fn plugin(app: &mut App) {
    use super::shell::Gestion;
    use crate::AppState;
    app.add_observer(clic_marque)
        .add_systems(OnEnter(AppState::Interface), charger_texture)
        .add_systems(
            Update,
            (
                recevoir_texture.run_if(resource_exists::<TextureTerre>),
                gerer_vie,
                (
                    entrees,
                    placer_camera,
                    maj_tuiles,
                    creer_marqueurs,
                    maj_marqueurs,
                )
                    .chain()
                    .after(gerer_vie),
            )
                .in_set(Gestion)
                .run_if(in_state(AppState::Interface)),
        );
}
