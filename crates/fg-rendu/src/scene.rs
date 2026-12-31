//! Scène : lumière, ciel, caméra, planeur de substitution, entrées, capture d'écran.

use bevy::{
    light::light_consts::lux,
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};
use fg_sim::{
    Snapshot,
    fg_base::{DQuat, DVec3},
};

use crate::{
    Args, CameraSim, Clock, RenderOrigin, Stick, TerrainSeed, make_terrain, terrain::Terrain,
    to_render,
};

/// Couleur du ciel d'essai (en attendant l'atmosphère de Bevy ou la nôtre).
pub const SKY: Color = Color::srgb(0.42, 0.62, 0.90);

#[derive(Component)]
pub struct GliderRoot;

#[derive(Component)]
pub struct GliderWing {
    pub side: f32,
    pub span_scale: f32,
}

#[derive(Component)]
pub struct GliderAcFlex {
    pub base_positions: Vec<[f32; 3]>,
    pub half_span: f32,
    pub last_flex_m: f32,
}

#[derive(Component)]
pub struct GliderAirbrake {
    pub side: f32,
}

#[derive(Component)]
pub struct GliderWheel;

#[derive(Component)]
pub struct GliderControlPart {
    pub role: crate::ac3d::ControlSurfaceRole,
    pub base_pivot: Vec3,
    pub axis: Vec3,
    pub min_limit: f32,
    pub max_limit: f32,
    pub half_span: f32,
}

/// Caméra du rétroviseur du remorqueur : elle rend vers une image, affichée en interface avec une inversion
/// gauche-droite (un vrai miroir), active seulement en vue « remorqueur ».
#[derive(Component)]
pub struct MirrorCamera;

/// Cadre d'interface qui montre l'image du rétroviseur.
#[derive(Component)]
pub struct MirrorUi;

/// Définition de l'image du rétroviseur (largeur, hauteur) : rapport 2,4 comme le cadre affiché.
const MIRROR_SIZE: (u32, u32) = (720, 300);

#[derive(Component)]
pub struct MainCamera;

#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum CamMode {
    #[default]
    Chase,
    Cockpit,
    /// Vue « décor + fil de laine » : au point d'œil du pilote, sans planeur ni cockpit, avec seulement le fil de laine
    /// (pour ceux qui ont un cockpit réel mais veulent le fil de laine à l'écran).
    Wool,
    /// Vue « décor seul » : au point d'œil du pilote, sans planeur, sans cockpit, sans fil de laine.
    Scenery,
    Wing,
    Far,
    /// Vue depuis le poste du pilote du remorqueur, tournée vers le planeur derrière.
    Tug,
}

impl CamMode {
    fn next(self) -> Self {
        match self {
            Self::Chase => Self::Cockpit,
            Self::Cockpit => Self::Wool,
            Self::Wool => Self::Scenery,
            Self::Scenery => Self::Wing,
            Self::Wing => Self::Far,
            Self::Far => Self::Tug,
            Self::Tug => Self::Chase,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Chase => "poursuite",
            Self::Cockpit => "cockpit",
            Self::Wool => "décor + fil de laine",
            Self::Scenery => "décor seul",
            Self::Wing => "bout d'aile",
            Self::Far => "lointaine",
            Self::Tug => "remorqueur",
        }
    }
}

/// Cascades d'ombres du soleil jusqu'à `portee` mètres : serrées près du cockpit, larges au loin.
pub fn cascades(portee: f32) -> bevy::light::CascadeShadowConfig {
    bevy::light::CascadeShadowConfigBuilder {
        num_cascades: 4,
        minimum_distance: 0.12,
        first_cascade_far_bound: 14.0,
        maximum_distance: portee,
        overlap_proportion: 0.35,
    }
    .build()
}

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    ts: Res<TerrainSeed>,
    args: Res<Args>,
    mut mode: ResMut<CamMode>,
    mut images: ResMut<Assets<Image>>,
    mut ground_materials: ResMut<Assets<crate::ground_detail::GroundMaterial>>,
    origin: Res<RenderOrigin>,
) {
    // Terrain : un matériau unique, couleurs par sommet.
    // Variantes d'essai pour l'audit GPU (FG_SOL=unlit | cull) ; sans variable : réglage normal.
    let variant = if args.pbr_ground {
        "pbr".to_string()
    } else {
        "unlit".to_string()
    };
    let strength = if args.no_micro {
        0.0
    } else {
        args.micro.unwrap_or(crate::ground_detail::DEFAULT_STRENGTH)
    };
    // Matières du sol, fabriquées sur place ; `--sans-textures-libres` les coupe.
    let matieres = if args.no_free_textures {
        [None, None, None, None]
    } else {
        crate::ground_detail::fabriquer_matieres(&mut images)
    };
    let rock = (!args.no_free_textures)
        .then(|| {
            crate::toits_tuiles::load_tiling_image(
                "assets/textures/gen/roche_falaise_alpes.jpg",
                true,
            )
        })
        .flatten()
        .map(|i| images.add(i));
    let snow = (!args.no_free_textures)
        .then(|| {
            crate::toits_tuiles::load_tiling_image(
                "assets/textures/gen/neige_glacier_alpes.jpg",
                true,
            )
        })
        .flatten()
        .map(|i| images.add(i));
    let ground_mat = ground_materials.add(crate::ground_detail::GroundMaterial {
        base: StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 1.0,
            reflectance: 0.04,
            double_sided: variant != "cull",
            cull_mode: if variant == "cull" {
                Some(bevy::render::render_resource::Face::Back)
            } else {
                None
            },
            unlit: variant == "unlit",
            ..default()
        },
        extension: crate::ground_detail::GroundDetail::new(strength, origin.0)
            .with_relief(args.relief.unwrap_or(crate::ground_detail::DEFAULT_RELIEF))
            .with_textures(matieres, 1.0)
            .with_alpine(rock, snow)
            .with_eclairage(variant != "unlit")
            .with_saison(args.lancement.month.unwrap_or(7)),
    });
    commands.insert_resource(make_terrain(&ts, ground_mat));

    // Soleil : cascades 3D serrées (18 m / 220 m) activées en qualité Élevée et Ultra via `gfx::apply_settings`.
    commands.insert_resource(bevy::light::DirectionalLightShadowMap { size: 2048 });
    commands.spawn((
        DirectionalLight {
            illuminance: lux::AMBIENT_DAYLIGHT * 1.2,
            shadow_maps_enabled: false,
            shadow_depth_bias: 0.025,
            shadow_normal_bias: 1.15,
            color: Color::srgb(1.0, 0.96, 0.88),
            ..default()
        },
        cascades(1_100.0),
        Transform::from_xyz(-0.35, 0.75, 0.55).looking_at(Vec3::ZERO, Vec3::Y),
        crate::sky::SunLight,
    ));

    let camera = commands
        .spawn((
            Camera3d::default(),
            Projection::Perspective(PerspectiveProjection {
                fov: 62f32.to_radians(),
                near: 0.12,
                far: 420_000.0,
                ..default()
            }),
            Msaa::Off,
            bevy::post_process::bloom::Bloom {
                intensity: 0.06,
                ..bevy::post_process::bloom::Bloom::NATURAL
            },
            Transform::default(),
            MainCamera,
            // Le HUD reste sur la caméra principale (et non sur le rétroviseur, d'ordre supérieur).
            IsDefaultUiCamera,
        ))
        .id();
    crate::sky::habiller(&mut commands.entity(camera));
    // Passe de profondeur préalable (option `--prepass`) : chaque pixel n'est coloré qu'une fois, mais elle retraite tous
    // les sommets. Mesure 22/11 : −1,4 ms de fragments, +1,7 ms de sommets sur l'iGPU : bilan négatif, désactivée.
    if args.prepass {
        commands
            .entity(camera)
            .insert(bevy::core_pipeline::prepass::DepthPrepass);
    }

    // Rétroviseur du remorqueur : rendu vers une image (avant la caméra principale, `order` -1), éteint hors vue
    // « remorqueur » (il ne coûte rien alors). L'image est affichée en interface avec `flip_x` : vrai miroir.
    let mirror_image = images.add(Image::new_target_texture(
        MIRROR_SIZE.0,
        MIRROR_SIZE.1,
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        None,
    ));
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            right: Val::Percent(2.0),
            top: Val::Percent(24.0),
            width: Val::Percent(30.0),
            height: Val::Percent(22.0),
            border: UiRect::all(Val::Px(3.0)),
            ..default()
        },
        BorderColor::all(Color::srgb(0.05, 0.05, 0.05)),
        ImageNode {
            image: mirror_image.clone(),
            flip_x: true,
            ..default()
        },
        Visibility::Hidden,
        MirrorUi,
    ));
    commands.spawn((
        Camera3d::default(),
        Camera {
            order: -1,
            is_active: false,
            ..default()
        },
        bevy::camera::RenderTarget::from(mirror_image),
        Projection::Perspective(PerspectiveProjection {
            // Champ serré : le planeur est à 60-70 m, il doit se lire dans une petite fenêtre.
            fov: 14f32.to_radians(),
            near: 0.4,
            far: 420_000.0,
            ..default()
        }),
        Msaa::Off,
        Transform::default(),
        // Sans ciel : il ne le reçoit qu'à l'allumage, voir `update_mirror`.
        MirrorCamera,
    ));

    spawn_glider(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &args,
    );

    if let Some(v) = &args.view {
        *mode = match v.as_str() {
            "cockpit" => CamMode::Cockpit,
            "decor" | "décor" | "scenery" => CamMode::Scenery,
            "fil" | "laine" | "wool" => CamMode::Wool,
            "wing" => CamMode::Wing,
            "far" => CamMode::Far,
            "tug" | "remorqueur" => CamMode::Tug,
            _ => CamMode::Chase,
        };
    } else if args.lancement.tug_pilot {
        *mode = CamMode::Tug;
    }
}

/// Planeur de substitution : maillages procéduraux aux dimensions d'un 21 m d'envergure. Ce n'est PAS le modèle du planeur
/// (règle du projet : les planeurs et cockpits viennent de la réalité, jamais inventés) ; il matérialise la position.
fn spawn_glider(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    args: &crate::Args,
) {
    let kind = args.lancement.glider_kind();
    let livery = args
        .lancement
        .livery
        .as_deref()
        .map(crate::menu_data::GliderLivery::parse);
    let span_scale = kind.span_scale();
    let fc = livery.map_or_else(|| kind.fin_color(), |l| l.trim_color());
    let bc = livery.map_or([0.97, 0.97, 0.95], |l| l.body_color());
    let white = materials.add(StandardMaterial {
        base_color: Color::srgb(bc[0], bc[1], bc[2]),
        perceptual_roughness: 0.15,
        reflectance: 0.72,
        clearcoat: 0.85,
        clearcoat_perceptual_roughness: 0.08,
        ..default()
    });
    let red = materials.add(StandardMaterial {
        base_color: Color::srgb(fc[0], fc[1], fc[2]),
        perceptual_roughness: 0.18,
        reflectance: 0.65,
        clearcoat: 0.80,
        clearcoat_perceptual_roughness: 0.10,
        ..default()
    });
    let tire_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.08, 0.08, 0.09),
        perceptual_roughness: 0.88,
        ..default()
    });
    let glass = materials.add(StandardMaterial {
        base_color: Color::srgb(0.08, 0.13, 0.20),
        perceptual_roughness: 0.08,
        reflectance: 0.92,
        metallic: 0.10,
        clearcoat: 1.0,
        clearcoat_perceptual_roughness: 0.05,
        ..default()
    });

    let ac_meshes = crate::ac3d::load_glider_ac(kind);
    let dark_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.14, 0.15, 0.17),
        perceptual_roughness: 0.72,
        metallic: 0.25,
        ..default()
    });
    let airbrake_mesh = meshes.add(Cuboid::new(1.15, 0.04, 0.12));
    let wheel_mesh = meshes.add(Cylinder::new(0.17, 0.11));

    commands
        .spawn((Transform::default(), Visibility::default(), GliderRoot))
        .with_children(|p| {
            let has_ac_airbrakes = ac_meshes.as_ref().is_some_and(|ac| {
                ac.articulated.iter().any(|p| {
                    matches!(
                        p.role,
                        crate::ac3d::ControlSurfaceRole::AirbrakeLeft
                            | crate::ac3d::ControlSurfaceRole::AirbrakeRight
                    )
                })
            });
            let roues_du_modele = ac_meshes.as_ref().is_some_and(|ac| ac.atlas.is_some());
            if let Some(ac) = ac_meshes {
                let [white, red, dark_mat] = crate::glb_aircraft::habiller(
                    ac.atlas.as_deref(),
                    images,
                    materials,
                    [&white, &red, &dark_mat],
                );
                let half_span = 0.5 * ac.wingspan_m;
                let base_body = match ac.body.attribute(Mesh::ATTRIBUTE_POSITION) {
                    Some(bevy::mesh::VertexAttributeValues::Float32x3(v)) => v.clone(),
                    _ => Vec::new(),
                };
                p.spawn((
                    Mesh3d(meshes.add(ac.body)),
                    MeshMaterial3d(white.clone()),
                    Transform::default(),
                    crate::cockpit_view::ExteriorBody,
                    GliderAcFlex {
                        base_positions: base_body,
                        half_span,
                        last_flex_m: 0.0,
                    },
                ));
                if let Some(trim_m) = ac.trim {
                    let base_trim = match trim_m.attribute(Mesh::ATTRIBUTE_POSITION) {
                        Some(bevy::mesh::VertexAttributeValues::Float32x3(v)) => v.clone(),
                        _ => Vec::new(),
                    };
                    p.spawn((
                        Mesh3d(meshes.add(trim_m)),
                        MeshMaterial3d(red.clone()),
                        Transform::default(),
                        crate::cockpit_view::ExteriorBody,
                        GliderAcFlex {
                            base_positions: base_trim,
                            half_span,
                            last_flex_m: 0.0,
                        },
                    ));
                }
                if let Some(dark_m) = ac.dark {
                    p.spawn((
                        Mesh3d(meshes.add(dark_m)),
                        MeshMaterial3d(dark_mat.clone()),
                        Transform::default(),
                        crate::cockpit_view::ExteriorBody,
                    ));
                }
                if let Some(canopy_m) = ac.canopy {
                    p.spawn((
                        Mesh3d(meshes.add(canopy_m)),
                        MeshMaterial3d(glass.clone()),
                        Transform::default(),
                        crate::cockpit_view::ExteriorBody,
                    ));
                }
                for (zone, mesh) in [
                    (crate::ac3d::Zone::Habitacle, ac.habitacle),
                    (crate::ac3d::Zone::Pilote, ac.pilotes),
                ] {
                    if let Some(mesh) = mesh {
                        p.spawn((
                            Mesh3d(meshes.add(mesh)),
                            MeshMaterial3d(dark_mat.clone()),
                            Transform::default(),
                            zone,
                        ));
                    }
                }
                {
                    let racine = p.target_entity();
                    crate::mobiles::garnir(
                        &mut p.commands(),
                        racine,
                        ac.mobiles,
                        meshes,
                        [&white, &red, &dark_mat, &glass],
                        true,
                        |e| {
                            e.insert(crate::cockpit_view::ExteriorBody);
                        },
                    );
                }
                for part in ac.articulated {
                    let mat = match part.material {
                        crate::ac3d::AcMaterialKind::Body => white.clone(),
                        crate::ac3d::AcMaterialKind::Trim => red.clone(),
                        crate::ac3d::AcMaterialKind::Dark => dark_mat.clone(),
                        crate::ac3d::AcMaterialKind::Canopy => glass.clone(),
                    };
                    p.spawn((
                        Mesh3d(meshes.add(part.mesh)),
                        MeshMaterial3d(mat),
                        Transform::from_translation(part.pivot),
                        crate::cockpit_view::ExteriorBody,
                        part.zone,
                        GliderControlPart {
                            role: part.role,
                            base_pivot: part.pivot,
                            axis: part.axis,
                            min_limit: part.min_limit,
                            max_limit: part.max_limit,
                            half_span,
                        },
                    ));
                }
            } else {
                // Repli procédural si le fichier `.ac` est absent du disque.
                let fuselage = meshes.add(crate::models::glider_fuselage());
                let wing_r = meshes.add(crate::models::glider_half_wing());
                let wing_l = meshes.add(crate::models::glider_half_wing_mirrored());
                let tailplane = meshes.add(crate::models::glider_tailplane());
                let fin = meshes.add(crate::models::glider_fin());
                let canopy = meshes.add(crate::models::glider_canopy());
                p.spawn((
                    Mesh3d(fuselage),
                    MeshMaterial3d(white.clone()),
                    Transform::default(),
                    crate::cockpit_view::ExteriorBody,
                ));
                p.spawn((
                    Mesh3d(wing_r),
                    MeshMaterial3d(white.clone()),
                    Transform::from_scale(Vec3::new(span_scale, 1.0, 1.0)),
                    GliderWing {
                        side: 1.0,
                        span_scale,
                    },
                ));
                p.spawn((
                    Mesh3d(wing_l),
                    MeshMaterial3d(white.clone()),
                    Transform::from_scale(Vec3::new(span_scale, 1.0, 1.0)),
                    GliderWing {
                        side: -1.0,
                        span_scale,
                    },
                ));
                p.spawn((
                    Mesh3d(tailplane),
                    MeshMaterial3d(white),
                    Transform::default(),
                ));
                p.spawn((
                    Mesh3d(fin),
                    MeshMaterial3d(red.clone()),
                    Transform::default(),
                ));
                p.spawn((
                    Mesh3d(canopy),
                    MeshMaterial3d(glass),
                    Transform::default(),
                    crate::cockpit_view::ExteriorBody,
                ));
            }
            if !has_ac_airbrakes {
                p.spawn((
                    Mesh3d(airbrake_mesh.clone()),
                    MeshMaterial3d(red.clone()),
                    Transform::from_xyz(2.8 * span_scale, 0.04, 0.06),
                    Visibility::Hidden,
                    GliderAirbrake { side: 1.0 },
                ));
                p.spawn((
                    Mesh3d(airbrake_mesh),
                    MeshMaterial3d(red),
                    Transform::from_xyz(-2.8 * span_scale, 0.04, 0.06),
                    Visibility::Hidden,
                    GliderAirbrake { side: -1.0 },
                ));
            }
            // Les modèles texturés ont leurs roues.
            if !roues_du_modele {
                p.spawn((
                    Mesh3d(wheel_mesh),
                    MeshMaterial3d(tire_mat),
                    Transform::from_xyz(0.0, -0.34, -0.15)
                        .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
                    GliderWheel,
                ));
            }
        });
}
/// Clavier et manette vers manche lissé. Pousser (W / haut) = piqué = plus vite ; tirer (S / bas) = cabré = plus lent.
pub fn input(
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    time: Res<Time>,
    mut stick: ResMut<Stick>,
    mut clock: ResMut<Clock>,
    mut mode: ResMut<CamMode>,
    mut hud: ResMut<crate::hud::HudState>,
    args: Res<Args>,
    ts: Res<TerrainSeed>,
    mut stats: ResMut<crate::bilan::FlightStats>,
    mut training: ResMut<crate::TowTraining>,
    keybinds: Res<crate::keybinds::Keybinds>,
    mut salon: Option<ResMut<crate::salon::SalonMode>>,
    mut academy: Option<ResMut<crate::salon::AcademyState>>,
) {
    use crate::keybinds::{AxisSettings, BindAction};
    let _prof = crate::prof::scope("scene::input");
    let axis = |neg: &[KeyCode], pos: &[KeyCode]| {
        let n = neg.iter().any(|k| keys.pressed(*k));
        let p = pos.iter().any(|k| keys.pressed(*k));
        (p as i32 - n as i32) as f64
    };
    let mut roll_t = axis(
        &[keybinds.key(BindAction::RollLeft), KeyCode::ArrowLeft],
        &[keybinds.key(BindAction::RollRight), KeyCode::ArrowRight],
    );
    let mut pitch_t = axis(
        &[keybinds.key(BindAction::PitchDown), KeyCode::ArrowUp],
        &[keybinds.key(BindAction::PitchUp), KeyCode::ArrowDown],
    );
    let mut brake_t: f64 = if keys.pressed(keybinds.key(BindAction::Airbrakes)) {
        stick.click_brake_target = None;
        1.0
    } else if let Some(target) = stick.click_brake_target {
        target.clamp(0.0, 1.0)
    } else {
        0.0
    };

    // Banc : virages en S automatiques pour que la caméra bouge et que le terrain défile.
    if args.bench.is_some() {
        let target = 30f64.to_radians() * (time.elapsed_secs_f64() / 12.0).sin();
        roll_t = crate::bank_hold(clock.cur.bank, target);
    }
    let mut rudder_t = axis(
        &[keybinds.key(BindAction::RudderLeft)],
        &[keybinds.key(BindAction::RudderRight)],
    );
    // Largage du câble : L (maintenir). Banc et captures en remorquage : le pilote automatique tient la position.
    let dt32 = time.delta_secs();
    if stick.click_release_timer > 0.0 {
        stick.click_release_timer = (stick.click_release_timer - dt32).max(0.0);
    }
    if stick.click_tow_ready_timer > 0.0 {
        stick.click_tow_ready_timer = (stick.click_tow_ready_timer - dt32).max(0.0);
    }
    let mut release_t: f64 =
        if keys.pressed(keybinds.key(BindAction::Release)) || stick.click_release_timer > 0.0 {
            1.0
        } else {
            0.0
        };
    // Moto-planeur en capture ou en banc : le pilote automatique sort le mât, démarre et tient V_y.
    if args.lancement.powered
        && (args.bench.is_some() || args.capture.is_some())
        && clock.cur.power.is_some()
    {
        let c = fg_sim::moto_autopilot(&clock.cur);
        pitch_t = c.pitch;
        stick.mast = 1.0;
        stick.ignition = 1.0;
        stick.throttle = 1.0;
    }
    let auto_tow = (args.bench.is_some() || args.capture.is_some()) && clock.cur.tow.is_some();
    if auto_tow {
        let c = fg_sim::tow::autopilot(&clock.cur);
        roll_t = c.roll;
        pitch_t = c.pitch;
    }

    let mut analog = false;
    let mut pad_intents = Vec::new();
    for pad in &pads {
        pad_intents.push(crate::manette::intent(&crate::manette::read(pad)));
        let (x, y) = (
            pad.get(GamepadAxis::LeftStickX).unwrap_or(0.0),
            pad.get(GamepadAxis::LeftStickY).unwrap_or(0.0),
        );
        let ax = keybinds.axis;
        if x.abs() > ax.deadzone || y.abs() > ax.deadzone {
            roll_t = AxisSettings::shape(x, ax.deadzone, ax.expo, ax.invert_roll);
            pitch_t = AxisSettings::shape(-y, ax.deadzone, ax.expo, ax.invert_pitch);
            analog = true;
        }
        if let Some(t) = pad.get(GamepadButton::RightTrigger2) {
            brake_t = brake_t.max(t as f64);
        }
    }

    // Boutons de la manette : palonnier, largage ; les crans de volets, le train, la vidange, la caméra et les gaz plus bas.
    for i in &pad_intents {
        if i.rudder != 0.0 {
            rudder_t = if keybinds.axis.invert_rudder {
                -i.rudder
            } else {
                i.rudder
            };
        }
        release_t = release_t.max(f64::from(u8::from(i.release)));
    }
    // Lissage : le clavier est tout ou rien, on rampe ; la manette passe presque telle quelle.
    let dt = time.delta_secs_f64();
    let rate = if analog { 12.0 } else { 2.2 };
    let ramp = |cur: f64, tgt: f64| {
        let step = rate * dt;
        if (tgt - cur).abs() <= step {
            tgt
        } else {
            cur + step * (tgt - cur).signum()
        }
    };
    stick.roll = ramp(stick.roll, roll_t);
    stick.pitch = ramp(stick.pitch, pitch_t);
    stick.brake = ramp(stick.brake, brake_t);
    stick.rudder = ramp(stick.rudder, rudder_t);
    stick.release = release_t;
    stick.tow_ready =
        if keys.pressed(keybinds.key(BindAction::TowReady)) || stick.click_tow_ready_timer > 0.0 {
            1.0
        } else {
            0.0
        };
    stick.tow_abort = if keys.pressed(keybinds.key(BindAction::TowAbort)) {
        1.0
    } else {
        0.0
    };
    // Moto-planeur : M sort ou rentre le mât, I met ou coupe le contact, U et J règlent les gaz.
    if keys.just_pressed(keybinds.key(BindAction::Mast)) {
        stick.mast = 1.0 - stick.mast;
    }
    if keys.just_pressed(keybinds.key(BindAction::Ignition)) {
        stick.ignition = 1.0 - stick.ignition;
    }
    // Si c'est le joueur qui pilote le remorqueur, U et J règlent les gaz du remorqueur (et non ceux du moto-planeur).
    if args.lancement.tug_pilot {
        if keys.pressed(keybinds.key(BindAction::ThrottleUp)) {
            stick.tug_throttle_cut = (stick.tug_throttle_cut - 0.5 * dt).max(0.0);
        }
        if keys.pressed(keybinds.key(BindAction::ThrottleDown)) {
            stick.tug_throttle_cut = (stick.tug_throttle_cut + 0.5 * dt).min(1.0);
        }
    } else {
        if keys.pressed(keybinds.key(BindAction::ThrottleUp)) {
            stick.throttle = (stick.throttle + 0.5 * dt).min(1.0);
        }
        if keys.pressed(keybinds.key(BindAction::ThrottleDown)) {
            stick.throttle = (stick.throttle - 0.5 * dt).max(0.0);
        }
    }

    // Volets : F vers l'atterrissage, G vers la vitesse (crans de 0,5) ; T rentre ou sort le train ; Y ouvre ou ferme
    // la vidange du ballast d'eau.
    if keys.just_pressed(keybinds.key(BindAction::FlapsLanding)) {
        stick.flap = (stick.flap + 0.5).min(1.0);
    }
    if keys.just_pressed(keybinds.key(BindAction::FlapsSpeed)) {
        stick.flap = (stick.flap - 0.5).max(-1.0);
    }
    for i in &pad_intents {
        stick.flap = (stick.flap + 0.5 * f64::from(i.flap_step)).clamp(-1.0, 1.0);
        if i.toggle_gear {
            stick.gear_up = 1.0 - stick.gear_up;
        }
        if i.toggle_dump {
            stick.dump = 1.0 - stick.dump;
        }
        if i.next_camera {
            *mode = mode.next();
        }
        if i.throttle_rate != 0.0 {
            if args.lancement.tug_pilot {
                stick.tug_throttle_cut =
                    (stick.tug_throttle_cut - 0.5 * i.throttle_rate * dt).clamp(0.0, 1.0);
            } else {
                stick.throttle = (stick.throttle + 0.5 * i.throttle_rate * dt).clamp(0.0, 1.0);
            }
        }
    }
    if keys.just_pressed(keybinds.key(BindAction::Gear)) {
        stick.gear_up = 1.0 - stick.gear_up;
    }
    if keys.just_pressed(keybinds.key(BindAction::Dump)) {
        stick.dump = 1.0 - stick.dump;
    }

    if keys.just_pressed(keybinds.key(BindAction::Camera)) {
        *mode = mode.next();
    }
    if keys.just_pressed(keybinds.key(BindAction::Pause)) {
        clock.paused = !clock.paused;
    }
    if keys.just_pressed(keybinds.key(BindAction::TimeFaster))
        || keys.just_pressed(KeyCode::NumpadAdd)
    {
        clock.speed = (clock.speed * 2.0).min(16.0);
    }
    if keys.just_pressed(keybinds.key(BindAction::TimeSlower))
        || keys.just_pressed(KeyCode::NumpadSubtract)
    {
        clock.speed = (clock.speed / 2.0).max(0.125);
    }
    if keys.just_pressed(keybinds.key(BindAction::Restart)) {
        // Cœur neuf sur le sol réel du vol (et non le terrain d'essai de `Sim::new`).
        crate::bilan::restart(&mut clock, ts.ground.clone(), &mut stats, &mut training);
        if let Some(s) = &mut salon {
            s.reset();
        }
        if let Some(a) = &mut academy {
            a.checklist = Default::default();
        }
    }
    if keys.just_pressed(keybinds.key(BindAction::Hud)) {
        hud.visible = !hud.visible;
    }
}

fn lerp_angle(a: f64, b: f64, t: f64) -> f64 {
    let d = (b - a + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
    a + d * t
}

/// Pose interpolée du planeur entre les deux derniers instantanés : position, cap, orientation exacte.
pub struct Pose {
    pub pos: DVec3,
    pub heading: f64,
    /// Orientation exacte du cœur (corps avant-droite-bas vers monde est-nord-haut), interpolée par slerp.
    pub quat: DQuat,
}

pub fn interpolate(prev: &Snapshot, cur: &Snapshot, alpha: f64) -> Pose {
    Pose {
        pos: prev.pos.lerp(cur.pos, alpha),
        heading: lerp_angle(prev.heading, cur.heading, alpha),
        quat: prev.quat.slerp(cur.quat, alpha).normalize() * calage(cur.agl),
    }
}

/// Calage de l'aile sur le fuselage (degrés). L'axe du modèle de vol est la corde de l'aile ; sur un planeur, l'aile est
/// calée de quelques degrés pour que le fuselage reste dans le vent en vol (manuel d'entretien de l'ASW 27 : -2,35° sur
/// l'axe de la poutre). Valeur d'ordre de grandeur, NON VÉRIFIÉE pour les planeurs du jeu.
const CALAGE_AILE_DEG: f64 = 3.5;

/// Rotation qui passe de la corde au fuselage dessiné : sans elle le nez est cabré d'autant et le tableau de bord masque
/// l'horizon. Au sol l'assiette est celle des roues : le calage s'efface près du sol.
fn calage(agl: f64) -> DQuat {
    let en_vol = ((agl - 0.5) / 2.5).clamp(0.0, 1.0);
    DQuat::from_rotation_y((-CALAGE_AILE_DEG * en_vol).to_radians())
}

/// Rotation de rendu du planeur à partir du quaternion du cœur. Vaut pour toute attitude, y compris le dos et la
/// verticale, là où des angles d'Euler seraient ambigus.
///
/// Repère du cœur : x est, y nord, z haut ; corps : x avant, y droite, z bas.
/// Repère de rendu : x est, y haut, z sud ; modèle : nez vers −Z, aile droite vers +X, dessus vers +Y.
/// Le passage monde → rendu envoie (x, y, z) sur (x, z, −y) (rotation propre, déterminant +1).
pub fn glider_rotation(p: &Pose) -> Quat {
    quat_to_render(p.quat)
}

/// Convertit une orientation du cœur (corps avant-droite-bas vers monde est-nord-haut) en rotation de rendu.
pub fn quat_to_render(q: DQuat) -> Quat {
    let m = |v: DVec3| Vec3::new(v.x as f32, v.z as f32, -v.y as f32);
    let (front, right, down) = (q * DVec3::X, q * DVec3::Y, q * DVec3::Z);
    // Colonnes : droite du modèle (+X), dessus (+Y) et arrière (+Z = −avant).
    Quat::from_mat3(&Mat3::from_cols(m(right), m(-down), m(-front))).normalize()
}
pub fn update_glider(
    clock: Res<Clock>,
    origin: Res<RenderOrigin>,
    mut meshes: ResMut<Assets<Mesh>>,
    verriere: Option<Res<crate::a_pied::Verriere>>,
    mut q: Query<
        &mut Transform,
        (
            With<GliderRoot>,
            Without<GliderWing>,
            Without<GliderAirbrake>,
            Without<GliderWheel>,
            Without<GliderControlPart>,
        ),
    >,
    mut wings: Query<
        (&GliderWing, &mut Transform),
        (
            Without<GliderRoot>,
            Without<GliderAirbrake>,
            Without<GliderWheel>,
            Without<GliderControlPart>,
        ),
    >,
    mut ac_flex: Query<(&Mesh3d, &mut GliderAcFlex)>,
    mut ac_controls: Query<
        (&GliderControlPart, &mut Transform),
        (
            Without<GliderRoot>,
            Without<GliderWing>,
            Without<GliderAirbrake>,
            Without<GliderWheel>,
        ),
    >,
    mut brakes: Query<
        (&GliderAirbrake, &mut Transform, &mut Visibility),
        (
            Without<GliderRoot>,
            Without<GliderWing>,
            Without<GliderWheel>,
            Without<GliderControlPart>,
        ),
    >,
    mut wheels: Query<
        &mut Transform,
        (
            With<GliderWheel>,
            Without<GliderRoot>,
            Without<GliderWing>,
            Without<GliderAirbrake>,
            Without<GliderControlPart>,
        ),
    >,
) {
    let _prof = crate::prof::scope("scene::update_glider");
    let pose = interpolate(&clock.prev, &clock.cur, clock.alpha());
    for mut t in &mut q {
        t.translation = to_render(pose.pos, origin.0);
        t.rotation = glider_rotation(&pose);
    }
    let flex_rad = ((clock.cur.load_factor as f32 - 1.0) * 0.022).clamp(-0.06, 0.11);
    for (w, mut t) in &mut wings {
        t.rotation = Quat::from_rotation_z(-w.side * flex_rad);
        t.scale = Vec3::new(w.span_scale, 1.0, 1.0);
    }
    let flex_m = ((clock.cur.load_factor as f32 - 1.0) * 0.24).clamp(-0.35, 0.85);
    for (mesh_h, mut flex) in &mut ac_flex {
        if (flex_m - flex.last_flex_m).abs() > 0.008
            && !flex.base_positions.is_empty()
            && let Some(mut mesh) = meshes.get_mut(&mesh_h.0)
        {
            crate::ac3d::apply_wing_flex(&mut mesh, &flex.base_positions, flex.half_span, flex_m);
            flex.last_flex_m = flex_m;
        }
    }
    let c = clock.cur.controls;
    let ab = c.airbrake as f32;
    let ouverture = verriere.map_or(0.0, |v| v.0);
    for (part, mut t) in &mut ac_controls {
        let (delta, mut rot) = crate::ac3d::control_surface_pose(
            part.role,
            part.axis,
            part.min_limit,
            part.max_limit,
            c.roll as f32,
            c.pitch as f32,
            c.rudder as f32,
            ab,
        );
        if part.role.est_verriere() {
            rot = Quat::from_axis_angle(part.axis, ouverture * part.max_limit);
        }
        let flex_y = if part.role.is_wing_mounted() {
            let u = ((part.base_pivot.x.abs() - 0.45) / part.half_span.max(1.0)).clamp(0.0, 1.0);
            flex_m * u * u
        } else {
            0.0
        };
        t.translation = part.base_pivot + delta + Vec3::new(0.0, flex_y, 0.0);
        t.rotation = rot;
    }
    for (b, mut t, mut vis) in &mut brakes {
        t.translation.y = 0.03 + 0.15 * ab;
        t.translation.y += b.side.abs() * 0.0;
        *vis = if ab > 0.02 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    let gear = clock.cur.gear as f32;
    for mut t in &mut wheels {
        t.translation.y = -0.05 - 0.29 * gear;
    }
}

/// Travelling de départ : après le fondu du chargement, la caméra de poursuite part d'un point de vue large, de côté et plus
/// haut, et vient se placer derrière le planeur en `CINE_SECS` secondes. Seulement pour un vol lancé depuis le menu.
#[derive(Resource, Default)]
pub struct CineStart(pub f32);

pub const CINE_SECS: f32 = 5.0;

/// Écarts de la caméra de poursuite à l'instant `t` du travelling : (angle autour du planeur en rad, distance en plus en m,
/// hauteur en plus en m). Nuls à la fin ; décroissance douce (lissage cubique).
pub fn cine_offset(t: f32) -> (f32, f32, f32) {
    let u = (t / CINE_SECS).clamp(0.0, 1.0);
    let k = 1.0 - u * u * (3.0 - 2.0 * u);
    (1.2 * k, 34.0 * k, 6.0 * k)
}

pub fn update_camera(
    clock: Res<Clock>,
    origin: Res<RenderOrigin>,
    mode: Res<CamMode>,
    time: Res<Time>,
    terrain: Option<Res<Terrain>>,
    mut cam_sim: ResMut<CameraSim>,
    head: Res<crate::cockpit_view::Head>,
    oeil: Option<Res<crate::cockpit_view::OeilCockpit>>,
    seat: Option<Res<crate::cockpit_view::CockpitSeat>>,
    look: Res<crate::cockpit_view::HeadLook>,
    track: Res<crate::head_track::HeadTrack>,
    args: Res<crate::Args>,
    mut commands: Commands,
    mut cine: Option<ResMut<CineStart>>,
    mut yaw: Local<Option<f64>>,
    mut q: Query<&mut Transform, With<MainCamera>>,
) {
    let _prof = crate::prof::scope("scene::update_camera");
    let pose = interpolate(&clock.prev, &clock.cur, clock.alpha());
    let target = to_render(pose.pos, origin.0);
    let rot = glider_rotation(&pose);
    let Ok(mut t) = q.single_mut() else { return };
    if let Some(c) = cine.as_deref_mut() {
        c.0 += time.delta_secs();
        if c.0 >= CINE_SECS {
            commands.remove_resource::<CineStart>();
        }
    }

    // Cap de la caméra de poursuite : suit le cap du planeur avec une constante de temps de 0,7 s.
    let cy = yaw.get_or_insert(pose.heading);
    let k = 1.0 - (-time.delta_secs_f64() / 0.7).exp();
    *cy = lerp_angle(*cy, pose.heading, k);
    let behind = Vec3::new(-(*cy).cos() as f32, 0.0, ((*cy).sin()) as f32);

    let (mut pos, mut look_at) = match *mode {
        CamMode::Chase => {
            let (angle, extra, up) = cine
                .as_deref()
                .map_or((0.0, 0.0, 0.0), |c| cine_offset(c.0));
            let b = Quat::from_rotation_y(angle) * behind;
            (
                target + b * (26.0 + extra) + Vec3::Y * (7.0 + up),
                target + Vec3::Y * 1.5,
            )
        }
        CamMode::Far => (target + behind * 90.0 + Vec3::Y * 28.0, target),
        CamMode::Tug => match clock.cur.tow {
            Some(tow) => {
                let p = to_render(tow.tug_pos, origin.0);
                let r = quat_to_render(tow.tug_quat);
                // Oeil du pilote (légèrement au-dessus du centre) : on regarde devant, le planeur se voit dans le rétroviseur.
                let eye = p + r * Vec3::new(0.0, 0.8, 0.6);
                (eye, eye + r * Vec3::NEG_Z * 200.0)
            }
            None => (
                target + behind * 26.0 + Vec3::Y * 7.0,
                target + Vec3::Y * 1.5,
            ),
        },
        CamMode::Wing => (
            target + rot * Vec3::new(11.5, 1.6, 3.0),
            target + rot * Vec3::new(0.0, 0.2, -2.0),
        ),
        CamMode::Cockpit | CamMode::Wool | CamMode::Scenery => {
            // Point d'œil du pilote (réglable : pavé numérique), regard vers l'avant du planeur.
            // Regard = souris puis suivi de tête ; l'œil bouge avec la tête suivie (pavé numérique + capteur).
            let siege = seat.as_deref().copied().unwrap_or_default();
            let base = oeil
                .as_ref()
                .map_or_else(|| head.eye() + siege.offset(), |o| o.pour(siege) + head.0);
            let eye = target + rot * (base + track.offset);
            let gaze = look.rotation() * track.rotation();
            (eye, eye + rot * (gaze * Vec3::NEG_Z) * 10.0)
        }
    };
    // `--cam-fixe` : caméra immobile à une position et un regard donnés (captures rapprochées), quel que soit le vol.
    if let Some([x, y, agl, az, el]) = args.fixed_cam {
        let ground = terrain.as_ref().map_or(0.0, |t| t.ground.height(x, y));
        let (p, dir) = fixed_camera(x, y, ground, agl, az, el, origin.0);
        pos = p;
        look_at = p + dir * 100.0;
    }
    // En cockpit l'horizon penche avec le planeur ; ailleurs la caméra reste à plat.
    let up = if matches!(*mode, CamMode::Cockpit | CamMode::Wool | CamMode::Scenery) {
        rot * ((look.rotation() * track.rotation()) * Vec3::Y)
    } else {
        Vec3::Y
    };
    *t = Transform::from_translation(pos).looking_at(look_at, up);

    // La caméra ne passe jamais sous le terrain.
    if let Some(terrain) = terrain {
        let sim_x = pos.x as f64 + origin.0.x;
        let sim_y = -(pos.z as f64) + origin.0.y;
        let gh = terrain.ground.height(sim_x, sim_y) as f32;
        let garde = if args.fixed_cam.is_some() {
            garde_au_sol(CamMode::Chase)
        } else {
            garde_au_sol(*mode)
        };
        t.translation.y = t.translation.y.max(gh + garde);
        cam_sim.pos = DVec3::new(sim_x, sim_y, t.translation.y as f64);
    } else {
        cam_sim.pos = pose.pos;
    }
}

/// Hauteur minimale de la caméra au-dessus du sol (m). Au poste, l'œil d'un pilote de planeur posé est vers 1 m :
/// la marge des vues extérieures le sortirait du cockpit.
pub fn garde_au_sol(mode: CamMode) -> f32 {
    match mode {
        CamMode::Cockpit | CamMode::Wool | CamMode::Scenery => 0.25,
        CamMode::Chase | CamMode::Far | CamMode::Tug | CamMode::Wing => 2.0,
    }
}

/// Pose d'une caméra fixe : position de rendu (point `(x, y)` du repère local, `agl` mètres au-dessus du sol de hauteur
/// `ground`) et direction unitaire du regard (`az` en degrés dans le sens horaire depuis le nord, `el` au-dessus de l'horizon).
pub fn fixed_camera(
    x: f64,
    y: f64,
    ground: f64,
    agl: f64,
    az: f64,
    el: f64,
    origin: DVec3,
) -> (Vec3, Vec3) {
    let pos = to_render(DVec3::new(x, y, ground + agl), origin);
    let (a, e) = (az.to_radians() as f32, el.to_radians() as f32);
    // Repère de rendu : x est, y haut, z = −nord.
    let dir = Vec3::new(a.sin() * e.cos(), e.sin(), -a.cos() * e.cos());
    (pos, dir)
}

/// Rétroviseur du remorqueur : allumé en vue « remorqueur » seulement, petite fenêtre à droite, sous le texte du HUD, qui
/// regarde vers l'arrière, vers le planeur au bout du câble.
pub fn update_mirror(
    mut commands: Commands,
    clock: Res<Clock>,
    origin: Res<RenderOrigin>,
    mode: Res<CamMode>,
    mut q: Query<(Entity, &mut Camera, &mut Transform), With<MirrorCamera>>,
    mut ui: Query<&mut Visibility, With<MirrorUi>>,
) {
    let _prof = crate::prof::scope("scene::update_mirror");
    let Ok((camera, mut cam, mut t)) = q.single_mut() else {
        return;
    };
    let on = matches!((clock.cur.tow, *mode), (Some(_), CamMode::Tug));
    if cam.is_active != on {
        cam.is_active = on;
        if on {
            crate::sky::habiller(&mut commands.entity(camera));
        } else {
            crate::sky::deshabiller(&mut commands.entity(camera));
        }
    }
    for mut v in &mut ui {
        *v = if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    let (Some(tow), true) = (clock.cur.tow, on) else {
        return;
    };
    let p = to_render(tow.tug_pos, origin.0);
    let r = quat_to_render(tow.tug_quat);
    let eye = p + r * Vec3::new(0.0, 1.2, 0.6);
    let glider = to_render(clock.cur.pos, origin.0);
    *t = Transform::from_translation(eye).looking_at(glider + Vec3::Y * 0.5, Vec3::Y);
}

/// Fichier de la vue `k` d'une série : le chemin demandé pour la première, puis `nom_1.png`, `nom_2.png`…
fn fichier_de_vue(chemin: &str, k: usize) -> String {
    if k == 0 {
        return chemin.to_owned();
    }
    match chemin.rsplit_once('.') {
        Some((nom, ext)) => format!("{nom}_{k}.{ext}"),
        None => format!("{chemin}_{k}"),
    }
}

/// Pas d'une image de film (s) et images avancées avant la première enregistrée.
const PAS_FILM_S: f64 = 1.0 / 60.0;
const CHAUFFE_FILM: u32 = 40;

/// Nom de l'image `k` du film : `vue.png` → `vue_f00.png`.
fn image_de_film(chemin: &str, k: u32) -> String {
    match chemin.rsplit_once('.') {
        Some((nom, ext)) => format!("{nom}_f{k:02}.{ext}"),
        None => format!("{chemin}_f{k:02}"),
    }
}

/// Mode capture : attend que le terrain soit construit, enregistre une image (ou la série `--capture-vues`), quitte.
pub fn capture(
    mut commands: Commands,
    mut args: ResMut<Args>,
    terrain: Option<Res<Terrain>>,
    mut frames: Local<u32>,
    mut ready_frames: Local<u32>,
    mut ready_since: Local<Option<f64>>,
    mut delay_since: Local<Option<f64>>,
    mut vue: Local<usize>,
    mut debut_vue: Local<f64>,
    time: Res<Time>,
    mut state: Local<u8>,
    cam: Query<&Transform, With<MainCamera>>,
    glider: Query<(&Transform, &Visibility, &InheritedVisibility), With<GliderRoot>>,
    foret: Option<Res<crate::foret_view::ForetEnFabrication>>,
) {
    let Some(path) = &args.capture else { return };
    let path = fichier_de_vue(path, *vue);
    // Après la première vue, pipelines et textures sont prêts : il ne reste qu'à laisser le terrain et le TAA suivre.
    let (images_min, attente_min, delai) = if *vue == 0 {
        (60, 3.0, args.capture_delay)
    } else {
        (12, 1.0, args.capture_delay.min(2.0))
    };
    let Some(terrain) = terrain else { return };
    *frames += 1;
    match *state {
        0 => {
            // On compte les images écoulées DEPUIS que tout le terrain est construit : photographier plus tôt donnait
            // des images vides (le maillage n'était pas encore extrait vers le rendu).
            // Les pipelines de rendu se compilent de façon asynchrone et prennent parfois plus d'une seconde sur une carte
            // intégrée : on exige aussi 3 s de temps réel, pas seulement des images, sinon la photo est un ciel vide.
            if terrain.pending() == 0 && terrain.ready() > 0 && foret.is_none() {
                *ready_frames += 1;
                ready_since.get_or_insert(time.elapsed_secs_f64());
            } else {
                *ready_frames = 0;
                *ready_since = None;
            }
            let waited = ready_since
                .map(|t| time.elapsed_secs_f64() - t)
                .unwrap_or(0.0);
            // Le délai supplémentaire court depuis la PREMIÈRE fois que la condition de base est remplie : le terrain continue de
            // se construire en vol et remettrait sinon le compte à zéro.
            if *ready_frames >= images_min && waited >= attente_min {
                delay_since.get_or_insert(time.elapsed_secs_f64());
            }
            let delayed = delay_since.is_some_and(|t| time.elapsed_secs_f64() - t >= delai);
            if delayed {
                if std::env::var("FG_DIAG").is_ok()
                    && let (Ok(c), Ok((g, vis, inh))) = (cam.single(), glider.single())
                {
                    println!(
                        "diag : caméra {:?} regarde {:?} ; planeur {:?} rot {:?} vis {:?} hérité {:?}",
                        c.translation,
                        c.rotation * Vec3::NEG_Z,
                        g.translation,
                        g.rotation,
                        vis,
                        inh.get()
                    );
                }
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(path.clone()));
                *state = 1;
                *frames = 0;
            } else if time.elapsed_secs_f64() - *debut_vue > 600.0 + args.capture_delay {
                // Limite en temps réel (10 min par vue) et non en images : sur une machine lente ou bridée, des milliers d'images
                // passent sans que les textures de 2048 px soient prêtes.
                eprintln!(
                    "capture : terrain jamais prêt ({} en attente)",
                    terrain.pending()
                );
                std::process::exit(2);
            }
        }
        2 => {
            let v = args.capture_glide;
            if let Some(cam) = &mut args.fixed_cam {
                let az = cam[3].to_radians();
                cam[0] += az.sin() * v * PAS_FILM_S;
                cam[1] += az.cos() * v * PAS_FILM_S;
            }
            // Quelques images de mise en route, pour que le lissage temporel ait un historique en mouvement.
            let chemin = args.capture.clone().unwrap_or_default();
            let n = frames.saturating_sub(CHAUFFE_FILM);
            if n >= 1 && n <= args.capture_film {
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(image_de_film(&chemin, n - 1)));
            }
            let ecrite =
                |k| std::fs::metadata(image_de_film(&chemin, k)).is_ok_and(|m| m.len() > 0);
            if n > args.capture_film + 30 && (0..args.capture_film).all(ecrite) {
                println!("film enregistré : {} images", args.capture_film);
                std::process::exit(0);
            } else if n > args.capture_film + 1_200 {
                eprintln!("capture : film incomplet");
                std::process::exit(3);
            }
        }
        _ => {
            if *frames > 30
                && std::fs::metadata(&path)
                    .map(|m| m.len() > 0)
                    .unwrap_or(false)
            {
                println!(
                    "capture enregistrée : {path} ({} morceaux de terrain)",
                    terrain.ready()
                );
                let Some(suivante) = args.capture_views.get(*vue).copied() else {
                    if args.capture_film == 0 {
                        std::process::exit(0);
                    }
                    // Pas fixe à partir d'ici : une image vaut 1/60 s quel que soit le temps qu'elle a pris à dessiner.
                    commands.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                        std::time::Duration::from_secs_f64(PAS_FILM_S),
                    ));
                    *state = 2;
                    *frames = 0;
                    return;
                };
                args.fixed_cam = Some(suivante);
                *vue += 1;
                *state = 0;
                *frames = 0;
                *ready_frames = 0;
                *ready_since = None;
                *delay_since = None;
                *debut_vue = time.elapsed_secs_f64();
            } else if *frames > 600 {
                eprintln!("capture : fichier jamais écrit");
                std::process::exit(3);
            }
        }
    }
}

/// Images au plus laissées au monde de rendu pour renvoyer ses derniers relevés.
const VIDAGE_MAX: u32 = 240;

/// Ce que le banc retient d'une image à l'autre.
#[derive(Default)]
pub struct EtatBanc {
    samples: Vec<f64>,
    elapsed: f64,
    reset_done: bool,
    waited: f64,
    quiet_frames: u32,
    ready: bool,
    /// Rapport arrêté à la fin de la mesure, en attente des relevés du rendu.
    rapport: Option<crate::bench::BenchReport>,
    vidage: u32,
}

/// Mode banc (`--bench <secondes>`) : fait voler un virage en S, mesure les temps d'image après 3 s d'échauffement,
/// affiche moyenne, 1 % min, p50, p95, p99, max, RAM/VRAM/CPU/GPU, écrit le JSON si `--bench-out`, puis quitte.
pub fn bench(
    args: Res<Args>,
    time: Res<Time>,
    terrain: Option<Res<Terrain>>,
    diagnostics: Res<bevy::diagnostic::DiagnosticsStore>,
    mut timing: Option<ResMut<crate::bench::LoadTiming>>,
    gfx: Option<Res<crate::gfx::GfxSettings>>,
    adapter: Option<Res<bevy::render::renderer::RenderAdapterInfo>>,
    images: Res<Assets<Image>>,
    meshes: Res<Assets<Mesh>>,
    entities: Query<Entity>,
    mut etat: Local<EtatBanc>,
    mut foret: crate::foret_preuve::BancForet,
) {
    if let Some(t) = timing.as_deref_mut()
        && t.first_frame_ms.is_none()
        && let Some(enter) = t.flight_enter
    {
        t.first_frame_ms = Some(enter.elapsed().as_secs_f64() * 1000.0);
    }
    if let Some(t) = timing.as_deref_mut()
        && t.terrain_ready_ms.is_none()
        && terrain
            .as_ref()
            .is_some_and(|tr| tr.pending() == 0 && tr.ready() > 0)
        && let Some(enter) = t.flight_enter
    {
        t.terrain_ready_ms = Some(enter.elapsed().as_secs_f64() * 1000.0);
    }
    let Some(duration) = args.bench else { return };
    let dt = time.delta_secs_f64();
    foret.nouvelle_image(&args);
    if etat.rapport.is_some() {
        etat.vidage += 1;
        if foret.releves_complets() || etat.vidage > VIDAGE_MAX {
            let mut report = etat.rapport.take().expect("rapport en attente");
            report.forest_proof = foret.rapport(&args, false);
            terminer_banc(&args, &report);
        }
        return;
    }
    // `--attendre-terrain` : l'échauffement de 3 s ne commence qu'une fois tout le terrain fabriqué et la forêt
    // dessinée, pendant 60 images de suite (au plus 300 s d'attente, au-delà le passage est invalide).
    if args.wait_terrain && !etat.ready {
        etat.waited += dt;
        let done = terrain
            .as_ref()
            .is_some_and(|t| t.pending() == 0 && t.ready() > 0)
            && foret.prete();
        etat.quiet_frames = if done { etat.quiet_frames + 1 } else { 0 };
        foret.attente(etat.quiet_frames);
        if etat.quiet_frames >= crate::foret_preuve::IMAGES_STABLES {
            etat.ready = true;
            eprintln!("banc : terrain prêt après {:.1} s d'attente", etat.waited);
        } else if etat.waited > 300.0 {
            expirer_banc(&args, foret.rapport(&args, true));
        }
        return;
    }
    etat.elapsed += dt;
    if etat.elapsed < 3.0 {
        return;
    }
    // Les compteurs CPU repartent de zéro quand la fenêtre de mesure commence (après les 3 s de chauffe).
    if !etat.reset_done {
        crate::prof::reset();
        etat.reset_done = true;
    }
    etat.samples.push(dt * 1000.0);
    foret.echantillon();
    if etat.elapsed - 3.0 >= duration {
        let Some(stats) = crate::bench::FrameStats::from_samples(&etat.samples, duration) else {
            std::process::exit(0);
        };
        let mem = crate::bench::process_memory_mib();
        let assets = crate::bench::assets_memory_mib(&images, &meshes);
        let terrain_chunks = terrain.as_ref().map(|t| t.ready()).unwrap_or(0);
        let world_entities = entities.iter().count() as u32;
        println!(
            "BANC : {} images en {:.1} s | moyenne {:.2} ms ({:.0} i/s) | 1% min {:.0} i/s | p50 {:.2} | p95 {:.2} | p99 {:.2} | max {:.2} ms | RAM {:.0} MiB (pic {:.0} MiB) | actifs {:.0}+{:.0} MiB | terrain : {} morceaux",
            stats.count,
            duration,
            stats.mean_ms,
            stats.avg_fps,
            stats.low_1pct_fps,
            stats.p50_ms,
            stats.p95_ms,
            stats.p99_ms,
            stats.max_ms,
            mem.rss_mib,
            mem.peak_rss_mib,
            assets.images_mib,
            assets.meshes_mib,
            terrain_chunks
        );

        let mut render_cpu: Vec<(String, f64)> = diagnostics
            .iter()
            .filter(|d| {
                d.path().as_str().starts_with("render/")
                    && d.path().as_str().ends_with("elapsed_cpu")
            })
            .filter_map(|d| d.average().map(|v| (d.path().as_str().to_string(), v)))
            .collect();
        render_cpu.sort_by(|a, b| b.1.total_cmp(&a.1));

        let mut gpu: Vec<(String, f64)> = diagnostics
            .iter()
            .filter(|d| {
                d.path().as_str().starts_with("render/")
                    && d.path().as_str().ends_with("elapsed_gpu")
            })
            .filter_map(|d| d.average().map(|v| (d.path().as_str().to_string(), v)))
            .collect();
        gpu.sort_by(|a, b| b.1.total_cmp(&a.1));

        let cpu_scopes: Vec<(String, f64, u64)> = crate::prof::report()
            .into_iter()
            .take(14)
            .map(|(n, total, c)| (n.to_string(), total, c))
            .collect();

        if args.profile {
            let frames = stats.count as f64;
            println!(
                "PROFIL CPU (ms par image, moyenne sur {} images ; les tâches de fond s'additionnent entre fils) :",
                stats.count
            );
            for (name, total, calls) in &cpu_scopes {
                println!(
                    "  {:<42} {:>7.3} ms/image   ({} appels, {:.3} ms par appel)",
                    name,
                    total / frames,
                    calls,
                    total / *calls as f64
                );
            }
            println!("TOUTES LES MESURES DE BEVY (moyenne) :");
            let mut all: Vec<(String, f64)> = diagnostics
                .iter()
                .filter_map(|d| d.average().map(|v| (d.path().as_str().to_string(), v)))
                .collect();
            all.sort_by(|a, b| a.0.cmp(&b.0));
            for (name, v) in &all {
                println!("  {:<62} {:>12.3}", name, v);
            }
            println!("PROFIL CPU DU RENDU (encodage des passes, ms par image) :");
            for (name, ms) in render_cpu.iter().take(8) {
                println!("  {:<58} {:>7.3} ms", name, ms);
            }
            if gpu.is_empty() {
                println!(
                    "PROFIL GPU : aucun horodatage disponible (carte ou pilote sans TIMESTAMP_QUERY)."
                );
            } else {
                println!("PROFIL GPU (ms par image, moyenne) :");
                let total: f64 = gpu.iter().map(|g| g.1).sum();
                for (name, ms) in gpu.iter().take(16) {
                    println!("  {:<58} {:>7.3} ms", name, ms);
                }
                println!("  (somme des passes mesurées : {:.3} ms)", total);
            }
        }

        let lt = timing.as_deref().cloned().unwrap_or_default();
        etat.rapport = Some(crate::bench::BenchReport {
            label: args
                .bench_name
                .clone()
                .unwrap_or_else(|| "defaut".to_string()),
            run_kind: if args.bench_warm { "warm" } else { "cold" }.into(),
            seed: lt.seed,
            glider: lt.glider,
            site: lt.site,
            res: args.res,
            quality: gfx
                .as_ref()
                .map(|g| g.quality.name().to_string())
                .or_else(|| args.quality.clone())
                .unwrap_or_else(|| "defaut".to_string()),
            aa: gfx
                .as_ref()
                .map(|g| g.aa.name().to_string())
                .or_else(|| args.aa.clone())
                .unwrap_or_else(|| "defaut".to_string()),
            stats,
            mem,
            assets,
            terrain_chunks,
            world_entities,
            prepare_ms: lt.prepare_ms,
            first_frame_ms: lt.first_frame_ms.unwrap_or(0.0),
            terrain_ready_ms: lt.terrain_ready_ms,
            adapter_name: adapter.as_ref().map(|a| a.name.clone()).unwrap_or_default(),
            adapter_backend: adapter
                .as_ref()
                .map(|a| format!("{:?}", a.backend))
                .unwrap_or_default(),
            adapter_type: adapter
                .as_ref()
                .map(|a| format!("{:?}", a.device_type))
                .unwrap_or_default(),
            adapter_driver: adapter
                .as_ref()
                .map(|a| a.driver_info.clone())
                .unwrap_or_default(),
            cpu_scopes_ms: cpu_scopes,
            render_cpu_passes_ms: render_cpu.into_iter().take(12).collect(),
            gpu_passes_ms: gpu.into_iter().take(16).collect(),
            forest_proof: None,
        });
    }
}

/// Écrit le rapport (`--bench-out`).
fn ecrire_banc(out_path: &str, contenu: &str) {
    if let Some(parent) = std::path::Path::new(out_path).parent()
        && !parent.as_os_str().is_empty()
    {
        let _ = std::fs::create_dir_all(parent);
    }
    match std::fs::write(out_path, contenu) {
        Ok(()) => eprintln!("banc : rapport JSON écrit dans {out_path}"),
        Err(e) => eprintln!("banc : impossible d'écrire {out_path} ({e})"),
    }
}

/// Écrit le rapport puis quitte. Sans preuve de forêt alors qu'elle était demandée, le passage échoue (code 4).
fn terminer_banc(args: &Args, report: &crate::bench::BenchReport) -> ! {
    if let Some(out_path) = &args.bench_out {
        ecrire_banc(out_path, &report.to_json());
    }
    let mut code = 0;
    if let Some(p) = &report.forest_proof {
        let images = report.stats.count;
        match p.defaut(images) {
            None => eprintln!(
                "banc : forêt prouvée ({} à {} arbres soumis par image)",
                p.min_instances, p.max_instances
            ),
            Some(raison) => eprintln!("banc : preuve de forêt IRRECEVABLE : {raison}"),
        }
        if p.sans_preuve(images) {
            code = 4;
        }
    }
    std::process::exit(code);
}

/// Attente expirée : un rapport explicitement invalide remplace celui d'un passage précédent.
fn expirer_banc(args: &Args, preuve: Option<crate::foret_preuve::RapportForet>) -> ! {
    eprintln!("banc : INVALIDE, scène toujours pas prête après 300 s (terrain ou forêt)");
    if let Some(out_path) = &args.bench_out {
        let preuve = preuve.map_or_else(|| "null".to_string(), |p| p.to_json());
        ecrire_banc(
            out_path,
            &format!("{{\n  \"timed_out\": true,\n  \"forest_proof\": {preuve}\n}}\n"),
        );
    }
    std::process::exit(4);
}

#[cfg(test)]
mod cam_fixe_tests {
    use super::*;

    #[test]
    fn en_vol_le_fuselage_est_sous_la_corde_de_l_aile_et_au_sol_il_ne_bouge_pas() {
        let nez = |agl| calage(agl) * DVec3::X;
        assert!(nez(0.0).abs_diff_eq(DVec3::X, 1e-9));
        // Corps avant-droite-bas : le nez qui descend va vers +z.
        let en_vol = nez(100.0);
        assert!(
            (en_vol.z - CALAGE_AILE_DEG.to_radians().sin()).abs() < 1e-9,
            "{en_vol}"
        );
    }

    #[test]
    fn la_marge_au_sol_ne_sort_pas_le_pilote_du_cockpit() {
        assert!(garde_au_sol(CamMode::Cockpit) < 0.5);
        assert!(garde_au_sol(CamMode::Chase) >= 2.0);
    }

    #[test]
    fn le_travelling_de_depart_part_large_et_finit_derriere_le_planeur() {
        let (a0, d0, h0) = cine_offset(0.0);
        assert!(a0 > 1.0 && d0 > 30.0 && h0 > 5.0);
        let (a, d, h) = cine_offset(CINE_SECS);
        assert!(a.abs() < 1e-6 && d.abs() < 1e-6 && h.abs() < 1e-6);
        // Au-delà de la durée, ou avant zéro : bornes.
        assert_eq!(cine_offset(CINE_SECS * 3.0), cine_offset(CINE_SECS));
        assert_eq!(cine_offset(-2.0), cine_offset(0.0));
        // Décroissance monotone, sans à-coup (moins de 20 % de l'amplitude entre deux images à 60 i/s).
        let mut prev = cine_offset(0.0).1;
        let mut t = 0.0;
        while t < CINE_SECS {
            t += 1.0 / 60.0;
            let d = cine_offset(t).1;
            assert!(d <= prev + 1e-6 && prev - d < 0.2 * 34.0);
            prev = d;
        }
    }

    #[test]
    fn la_camera_fixe_regarde_dans_la_bonne_direction_du_repere_de_rendu() {
        let o = DVec3::ZERO;
        let dir = |az, el| fixed_camera(0.0, 0.0, 0.0, 0.0, az, el, o).1;
        // Nord = −z en rendu, est = +x, sud = +z, ouest = −x, zénith = +y.
        let near = |a: Vec3, b: Vec3| (a - b).length() < 1e-5;
        assert!(near(dir(0.0, 0.0), Vec3::NEG_Z));
        assert!(near(dir(90.0, 0.0), Vec3::X));
        assert!(near(dir(180.0, 0.0), Vec3::Z));
        assert!(near(dir(270.0, 0.0), Vec3::NEG_X));
        assert!(near(dir(123.0, 90.0), Vec3::Y));
        for (az, el) in [(10.0, 5.0), (200.0, -30.0), (-45.0, 60.0)] {
            assert!((dir(az, el).length() - 1.0).abs() < 1e-5);
        }
        // Une élévation positive monte, une négative descend.
        assert!(dir(40.0, 20.0).y > 0.0 && dir(40.0, -20.0).y < 0.0);
    }

    #[test]
    fn la_camera_fixe_est_a_la_hauteur_demandee_au_dessus_du_sol_et_suit_l_origine() {
        let origin = DVec3::new(1000.0, -500.0, 0.0);
        let (p, _) = fixed_camera(1200.0, -400.0, 180.0, 6.5, 0.0, 0.0, origin);
        // Repère de rendu : x = est − origine, z = −(nord − origine), y = altitude du sol + agl.
        assert!((p.x - 200.0).abs() < 1e-3);
        assert!((p.z - (-100.0)).abs() < 1e-3);
        assert!((p.y - 186.5).abs() < 1e-3);
        // Recentrer l'origine déplace la position de rendu de la même quantité : la caméra reste au même endroit du monde.
        let o2 = DVec3::new(900.0, -450.0, 0.0);
        let (p2, _) = fixed_camera(1200.0, -400.0, 180.0, 6.5, 0.0, 0.0, o2);
        assert!((p2.x - p.x - 100.0).abs() < 1e-3 && (p2.z - p.z - 50.0).abs() < 1e-3);
    }
}
