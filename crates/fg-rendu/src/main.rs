//! Client Bevy : affiche le monde calculé par le cœur (`fg-sim`) et lui transmet les commandes du pilote.
//!
//! Règle d'architecture (ADR 0002, 0004) : le rendu lit des instantanés et interpole entre deux d'entre eux ; il ne
//! modifie jamais la physique. Le cœur avance à pas fixe, quel que soit le nombre d'images par seconde.

// Les systèmes Bevy prennent beaucoup de paramètres (requêtes, ressources) et ont des types de requêtes composés :
// ces deux lints, systématiques avec Bevy, sont écartés pour tout le client.
#![allow(clippy::too_many_arguments, clippy::type_complexity)]
mod a_pied;
mod ac3d;
mod aerodrome;
mod airfield_view;
mod atmo_view;
mod audio_cfg;
mod bati_view;
mod bench;
mod bilan;
mod brise;
mod casters;
mod chargement;
mod ciel_vol;
mod cli;
mod cockpit_dials;
mod cockpit_view;
mod correctifs_bevy;
mod couches;
mod crew_view;
mod data_out;
mod donnees_joueur;
mod eau_surface;
mod eau_view;
mod echelle;
mod env_lighting;
mod fai_task;
mod fenetre_sol;
mod foret_gpu;
mod foret_preuve;
mod foret_textures;
mod foret_view;
mod fumee;
mod gfx;
mod glb_aircraft;
mod glb_scene;
mod globe_3d;
mod ground_detail;
mod hangar_3d;
mod head_track;
mod herbe_gpu;
mod herbe_view;
mod hud;
mod ign_stream;
mod instructeur_view;
mod keybinds;
mod lan_play;
mod live_weather;
mod lod;
mod lx9000;
mod manette;
mod memoire;
mod menu;
mod menu_data;
mod menu_map;
mod mobiles;
mod models;
mod monde_stream;
mod occupation;
mod oiseaux_view;
mod ombres;
mod ortho;
mod pause;
mod poussiere_view;
mod power_view;
mod premier_lancement;
mod prof;
mod radio_audio;
mod reperes_view;
mod ressenti;
mod retour_view;
mod routes_view;
mod saison;
mod salon;
mod scene;
mod session;
#[cfg(test)]
mod shaders_test;
mod sky;
mod telechargement;
mod terrain;
mod toits_tuiles;
mod tornade_view;
mod tow_feel;
mod tow_view;
mod ui;
mod ui_glass;
mod vario_audio;
mod vie_piste;
mod views;
mod voitures;
mod voix;
mod vortex_view;
mod window_cfg;

use std::sync::Arc;

use bevy::{prelude::*, window::PresentMode};
use fg_sim::{
    Controls, Scenario, Sim, Snapshot,
    fg_base::{DT, DVec3},
};

pub use cli::Args;
use terrain::Terrain;

/// Origine de rendu (m, plan x/y du cœur). Les coordonnées envoyées au GPU sont relatives à elle (`f32`).
#[derive(Resource, Default)]
pub struct RenderOrigin(pub DVec3);

/// Position de la caméra dans le repère du cœur (pour choisir les niveaux de détail du terrain).
#[derive(Resource, Default)]
pub struct CameraSim {
    pub pos: DVec3,
}

/// Repère du cœur (x est, y nord, z haut) vers le repère de rendu (x est, y haut, z sud), relatif à l'origine.
pub fn to_render(p: DVec3, origin: DVec3) -> Vec3 {
    Vec3::new(
        (p.x - origin.x) as f32,
        p.z as f32,
        -(p.y - origin.y) as f32,
    )
}

/// Horloge de simulation : accumulateur de temps réel, deux instantanés pour interpoler.
#[derive(Resource)]
pub struct Clock {
    pub sim: Sim,
    pub scenario: Scenario,
    acc: f64,
    pub prev: Snapshot,
    pub cur: Snapshot,
    pub speed: f64,
    pub paused: bool,
    /// Nombre de fois où le retard a dû être abandonné (jamais de grand pas de rattrapage, ADR 0004).
    pub dropped: u64,
}

impl Clock {
    pub fn new(sc: Scenario) -> Self {
        Self::from_sim(sc, Sim::new(sc))
    }

    pub fn from_sim(sc: Scenario, sim: Sim) -> Self {
        let s = sim.snapshot();
        Self {
            sim,
            scenario: sc,
            acc: 0.0,
            prev: s,
            cur: s,
            speed: 1.0,
            paused: false,
            dropped: 0,
        }
    }
    /// Part de pas déjà écoulée, entre 0 et 1, pour l'interpolation.
    pub fn alpha(&self) -> f64 {
        (self.acc / DT).clamp(0.0, 1.0)
    }
}

/// Manche et palonnier lissés (le lissage est du côté du client, pas du cœur).
#[derive(Resource, Default)]
pub struct Stick {
    pub roll: f64,
    pub pitch: f64,
    pub brake: f64,
    pub rudder: f64,
    /// Poignée de largage du câble de remorquage.
    pub release: f64,
    /// Cycle d'attelage au sol (NG-08) : confirmer l'attache / prêt départ et interrompre.
    pub tow_ready: f64,
    pub tow_abort: f64,
    /// Interrupteur du mât (0 rentré, 1 sorti), contact moteur (0 arrêt, 1 marche) et gaz (0 à 1) du moto-planeur.
    pub mast: f64,
    pub ignition: f64,
    pub throttle: f64,
    /// Volets (−1 vitesse … +1 atterrissage), train rentré (0 sorti, 1 rentré), vidange du ballast (0 fermé, 1 ouvert).
    pub flap: f64,
    pub gear_up: f64,
    pub dump: f64,
    /// Réduction des gaz du remorqueur quand le joueur le pilote (0 = pleine puissance, comme l'IA, 1 = ralenti).
    pub tug_throttle_cut: f64,
    /// Verrouillage temporaire d'aérofreins et minuteurs d'impulsion issus des clics cockpit (NG-12).
    pub click_brake_target: Option<f64>,
    pub click_release_timer: f32,
    pub click_tow_ready_timer: f32,
}

/// Pilote automatique d'inclinaison (captures et banc) : commande de roulis qui tient l'inclinaison visée (rad).
pub fn bank_hold(current_bank: f64, target_bank: f64) -> f64 {
    (2.5 * (target_bank - current_bank)).clamp(-1.0, 1.0)
}

/// Pose le relief RGE ALTI à 5 m (`data/mnt-5m`, `tools/telecharger-mnt.ps1 -Couche …HIGHRES -Maille 5`) sur le relief de base,
/// avec un fondu de 600 m au bord de l'emprise. Sans le dossier, avec `--sans-relief-fin` ou si l'origine diffère : base seule.
fn fine_relief_over(
    args: &Args,
    coarse: Arc<dyn fg_sim::fg_base::Ground>,
    origin: (f64, f64),
) -> Arc<dyn fg_sim::fg_base::Ground> {
    const FADE_M: f64 = 600.0;
    if args.no_fine_relief {
        return coarse;
    }
    let dir = args
        .lancement
        .lyon
        .as_deref()
        .map(|d| std::path::Path::new(d).with_file_name("mnt-5m"))
        .filter(|p| p.is_dir())
        .unwrap_or_else(|| std::path::PathBuf::from("data/mnt-5m"));
    if !dir.is_dir() {
        return coarse;
    }
    // À la demande : seules les tuiles survolées sont lues (132 Ko chacune), le cache en garde 512 au plus (≈ 68 Mo).
    match fg_sim::fg_zone::real::load_mosaic_lazy(&dir, coarse.clone(), 512) {
        Ok((fine, info)) if info.origin_l93 == origin => {
            eprintln!(
                "relief fin à la demande : {} tuiles de {} m (RGE ALTI), emprise {:.0} à {:.0} / {:.0} à {:.0} m, fondu de {FADE_M} m — source : IGN",
                info.tiles, info.cell, info.bounds.0, info.bounds.2, info.bounds.1, info.bounds.3
            );
            Arc::new(fg_sim::fg_zone::tile::Blend::new(
                Arc::new(fine),
                coarse,
                info.bounds,
                FADE_M,
            ))
        }
        Ok((_, info)) => {
            eprintln!(
                "relief fin ignoré : origine Lambert-93 {:?} différente de {origin:?}",
                info.origin_l93
            );
            coarse
        }
        Err(e) => {
            eprintln!("relief fin indisponible ({e}) : relief de base seul.");
            coarse
        }
    }
}

/// États de l'application : une seule fenêtre, trois temps (menu, chargement, vol).
#[derive(States, Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AppState {
    #[default]
    Menu,
    Loading,
    Flight,
    /// Nouvelle interface (`--interface`) : accueil, hangar, carte, réglages, briefing.
    Interface,
}

fn find_project_root(exe_path: &std::path::Path) -> Option<std::path::PathBuf> {
    exe_path
        .ancestors()
        .find(|dir| dir.join("assets").is_dir())
        .map(std::path::Path::to_path_buf)
}

fn ensure_project_root_cwd() {
    if std::path::Path::new("assets").is_dir() {
        return;
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(root) = find_project_root(&exe)
    {
        let _ = std::env::set_current_dir(root);
    }
}

/// Suite d'instruments réutilisables (NG-13) : IAS, QNH, vario TE filtré, batterie, radio VHF et FLARM.
#[derive(Resource, Default, Deref, DerefMut)]
pub struct Instruments(pub fg_avionique::instruments::InstrumentSuite);

/// Cibles vues par le radar de trafic. Le remorqueur n'en est pas une tant que le câble est attaché : il vole en
/// formation par construction (CA-24) ; il le redevient une fois largué ou rompu, pour éviter la collision au dégagement.
fn flarm_targets(s: &fg_sim::Snapshot) -> Vec<fg_avionique::instruments::FlarmTarget> {
    s.tow
        .filter(|t| !matches!(t.status, fg_sim::TowStatus::Attached))
        .map(|t| fg_avionique::instruments::FlarmTarget {
            pos: t.tug_pos,
            vel: t.tug_vel,
        })
        .into_iter()
        .collect()
}

/// Vent de face (m/s, positif face au planeur) : `wind` est la vitesse de l'air (vers où il souffle) et
/// `heading` le cap du cœur (0 = est, sens trigonométrique). Convention attendue par `fg_avionique`.
fn vent_de_face(wind: (f64, f64), heading: f64) -> f64 {
    let (sin, cos) = heading.sin_cos();
    -(wind.0 * cos + wind.1 * sin)
}

fn update_instruments(
    clock: Res<Clock>,
    mut inst: Option<ResMut<Instruments>>,
    mut last: Local<Option<f64>>,
) {
    let Some(inst) = inst.as_deref_mut() else {
        return;
    };
    let s = &clock.cur;
    let gh = clock.sim.ground.height(s.pos.x, s.pos.y);
    let wind = clock.sim.atmo.mean_wind((s.pos.z - gh).max(0.0));
    let headwind = vent_de_face(wind, s.heading);
    // Les instruments vivent au temps simulé : la pause les fige et l'accélération les suit.
    let dt = last.map_or(1.0 / 60.0, |t| s.time - t).max(1e-6);
    *last = Some(s.time);
    let targets = flarm_targets(s);
    inst.0.step(
        dt, s.pos, s.vel, s.airspeed, s.te_vario, s.heading, headwind, &targets,
    );
}

fn main() {
    ensure_project_root_cwd();
    let args = cli::parse_args();
    if args.list_games {
        let games = lan_play::scan_games();
        if games.is_empty() {
            println!("aucune partie trouvée sur le réseau local");
        }
        for (addr, a) in &games {
            println!("{addr}  « {} »  {} joueur(s)", a.name, a.players);
        }
        return;
    }
    // Sans argument (ou avec `--menu`) : on démarre sur le menu, dans la même fenêtre que le vol ; sinon directement en vol.
    let nouvelle_interface = ui::shell::voulue();
    let in_menu = menu::wanted() || nouvelle_interface;
    // Capture et banc tournent sans synchronisation verticale : on veut mesurer la machine, pas l'écran.
    let capture_mode = args.capture.is_some() || args.bench.is_some();
    let res = args.res;
    let profile = args.profile;
    // Mode de fenêtre : fichier, puis options ; en capture on garde la fenêtre telle quelle (taille exacte demandée).
    let wcfg = {
        let mut c = window_cfg::WindowCfg::load();
        if let Some(f) = args.fullscreen {
            c.fullscreen = f;
        }
        c.borderless |= args.borderless;
        if args.win_pos.is_some() {
            c.position = args.win_pos;
        }
        if capture_mode {
            c.fullscreen = false;
        }
        c
    };
    let mut app = App::new();
    app.add_plugins({
        // Dossier des assets (modèles du cockpit et du pilote) : `assets/` du dossier de lancement, pas celui de l'exécutable.
        let assets_dir = std::env::current_dir()
            .map(|d| d.join("assets").to_string_lossy().into_owned())
            .unwrap_or_else(|_| "assets".into());
        let plugins = DefaultPlugins
            .set(AssetPlugin {
                file_path: assets_dir,
                ..default()
            })
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Flight Glider".into(),
                    resolution: res.into(),
                    mode: wcfg.mode(),
                    decorations: !wcfg.borderless,
                    position: wcfg.window_position(),
                    present_mode: PresentMode::AutoNoVsync,
                    ..default()
                }),
                ..default()
            });
        if profile {
            // Horodatages GPU par passe de rendu (si la carte les supporte).
            use bevy::render::{
                RenderPlugin,
                render_resource::WgpuFeatures,
                settings::{RenderCreation, WgpuSettings},
            };
            plugins.set(RenderPlugin {
                render_creation: RenderCreation::Automatic(Box::new(WgpuSettings {
                    features: WgpuFeatures::TIMESTAMP_QUERY
                        | WgpuFeatures::TIMESTAMP_QUERY_INSIDE_ENCODERS
                        | WgpuFeatures::TIMESTAMP_QUERY_INSIDE_PASSES,
                    ..default()
                })),
                ..default()
            })
        } else {
            plugins
        }
    });
    if profile {
        app.add_plugins(bevy::render::diagnostic::RenderDiagnosticsPlugin);
    }
    app.insert_state(if nouvelle_interface {
        AppState::Interface
    } else if in_menu {
        AppState::Menu
    } else {
        AppState::Flight
    })
    .add_plugins(vario_audio::plugin)
    .add_plugins(radio_audio::plugin)
    .add_plugins(ciel_vol::plugin)
    .add_plugins(couches::plugin)
    .add_plugins(ground_detail::plugin)
    .add_plugins(eau_surface::plugin)
    .add_plugins(toits_tuiles::plugin)
    .add_plugins(routes_view::plugin)
    .add_plugins(herbe_view::plugin)
    .add_plugins(herbe_gpu::plugin)
    .add_plugins(memoire::MemoirePlugin)
    .add_plugins(ui_glass::plugin)
    .add_plugins((foret_view::plugin, correctifs_bevy::plugin))
    .add_plugins(tornade_view::plugin)
    .add_plugins(fumee::plugin)
    .init_resource::<brise::Brise>()
    .add_plugins(ombres::plugin)
    .add_plugins(menu::plugin)
    .add_plugins(chargement::plugin)
    .add_plugins(audio_cfg::plugin)
    .add_plugins(keybinds::plugin)
    .add_plugins(bilan::plugin)
    .add_plugins(pause::plugin)
    .add_plugins(flight_plugin);
    // Vol lancé en ligne de commande : tout est préparé avant l'ouverture de la fenêtre, comme avant.
    if !in_menu {
        session::prepare(args, &|_, _| {}).install(app.world_mut());
    }
    app.run();
}

/// Les systèmes du vol : construits en entrant dans l'état `Flight`, exécutés tant qu'on y reste, retirés en le quittant.
fn flight_plugin(app: &mut App) {
    app.init_resource::<vortex_view::VortexTrail>();
    app.add_systems(
        OnEnter(AppState::Flight),
        (
            (
                session::mark_baseline,
                session::stamp("entrée en vol"),
                scene::setup,
                lx9000::setup,
                fai_task::setup,
                session::stamp("après scene::setup"),
                hud::setup,
                (
                    instructeur_view::setup,
                    oiseaux_view::setup,
                    poussiere_view::setup,
                ),
                session::stamp("après hud::setup"),
                sky::setup,
                ciel_vol::setup,
                tornade_view::setup,
                session::stamp("après sky::setup"),
                tow_view::setup,
                session::stamp("après tow_view::setup"),
                vario_audio::setup,
                radio_audio::setup,
                session::stamp("après vario_audio::setup"),
                bati_view::setup,
                session::stamp("après bati_view::setup"),
            )
                .chain(),
            // Le mât et l'hélice s'accrochent au planeur : il doit déjà exister (d'où l'ordre).
            (
                foret_view::setup,
                session::stamp("après foret_view::setup"),
                eau_view::setup,
                session::stamp("après eau_view::setup"),
                herbe_view::setup,
                session::stamp("après herbe_view::setup"),
                // Groupés : la liste du moteur s'arrête à vingt éléments.
                (
                    airfield_view::setup,
                    session::stamp("après airfield_view::setup"),
                    reperes_view::setup,
                    routes_view::setup,
                    session::stamp("après reperes_view::setup"),
                    ground_detail::charger_fine,
                    session::stamp("après charger_fine"),
                )
                    .chain(),
                crew_view::setup,
                session::stamp("après crew_view::setup"),
                power_view::setup,
                session::stamp("après power_view::setup"),
                cockpit_view::setup,
                a_pied::setup,
                session::stamp("après cockpit_view::setup"),
                views::spawn_views,
                session::stamp("après views::spawn_views"),
            )
                .chain(),
        )
            .chain(),
    )
    .add_systems(OnExit(AppState::Flight), session::teardown)
    .add_systems(
        Update,
        (
            (
                cockpit_view::interact,
                scene::input.run_if(a_pied::en_vol),
                a_pied::se_baisser,
                a_pied::piloter,
            )
                .chain(),
            lan_play::host_poll,
            (
                advance_sim.run_if(a_pied::en_vol),
                retour_view::retour.run_if(a_pied::en_vol),
                update_instruments,
                lan_play::client_frame,
            )
                .chain(),
            (
                recenter_origin,
                ground_detail::update_origin,
                ground_detail::update_bande,
                ground_detail::update_fine,
                fenetre_sol::update,
                ground_detail::update_champs,
                ground_detail::update_sun,
                ombres::cuire,
                ground_detail::update_cloud_shadows,
                (brise::update, eau_surface::update).chain(),
                toits_tuiles::update_origin,
            )
                .chain(),
            (scene::update_glider, mobiles::animer).chain(),
            (
                scene::update_camera,
                tow_feel::apply,
                ressenti::apply,
                a_pied::camera,
            )
                .chain(),
            scene::update_mirror,
            (sky::update_sun, ciel_vol::update, tornade_view::update).chain(),
            tow_view::update,
            power_view::update,
            (vario_audio::update, radio_audio::update).chain(),
            terrain::stream_terrain,
            (
                gfx::auto_detect,
                terrain::place_chunks,
                gfx::hotkeys,
                gfx::apply_settings,
                echelle::appliquer,
                gfx::adaptive_tick,
                gfx::taa_reset_on_recenter,
            )
                .chain(),
            (
                bati_view::update,
                (foret_view::installer, foret_view::update).chain(),
                (
                    reperes_view::tourner,
                    reperes_view::clotures_autour,
                    routes_view::autour,
                ),
                eau_view::update,
                airfield_view::update,
                herbe_view::update,
                herbe_view::wind_tick,
                herbe_gpu::poser,
                herbe_gpu::suivre,
            )
                .chain(),
            (
                crew_view::update,
                vie_piste::depart,
                atmo_view::toggle,
                atmo_view::draw,
                cockpit_view::head_keys,
                cockpit_view::look_mouse,
                head_track::poll,
                window_cfg::toggle_fullscreen,
                data_out::emit,
                cockpit_view::update_visibility,
                cockpit_view::link_parts,
                cockpit_view::fix_glass,
                cockpit_view::animate,
                (
                    cockpit_view::animer_cockpit_fidele,
                    cockpit_view::bras_du_pilote,
                ),
                cockpit_view::visibilite_zones,
                hud::ecarter_de_la_planche,
                lx9000::update,
                vortex_view::update,
                views::update_views,
                views::spawn_blend,
            )
                .chain(),
            (
                salon::update_academy_and_salon,
                hud::update,
                hud::update_hover_banner,
                hud::update_help,
                instructeur_view::update,
                (oiseaux_view::update, poussiere_view::update, fumee::update),
                fai_task::update,
                inflight_stream_tick,
            )
                .chain(),
            scene::capture,
            scene::bench,
        )
            .chain()
            .run_if(in_state(AppState::Flight)),
    );
}

/// Précharge en tâche de fond les tuiles IGN (relief 5 m, photos, occupation) autour de ce que l'on voit : la caméra, qui
/// suit le planeur sauf en vue extérieure.
fn inflight_stream_tick(
    clock: Res<Clock>,
    cam: Res<CameraSim>,
    mut ctx: ResMut<session::StreamContext>,
) {
    let (Some(dir), Some(orig)) = (ctx.mnt_dir.clone(), ctx.origin_l93) else {
        return;
    };
    let pos = cam.pos;
    let vel = clock.cur.vel;
    let tile = (
        (pos.x / 1280.0).floor() as i32,
        (pos.y / 1280.0).floor() as i32,
    );
    if ctx.last_tile == Some(tile) {
        return;
    }
    ctx.last_tile = Some(tile);
    ign_stream::prefetch_ahead(
        &dir,
        pos.x,
        pos.y,
        vel.x,
        vel.y,
        orig,
        ctx.cache_lease.as_ref(),
    );
}

/// Événements scriptés du scénario de formation choisi (largage prématuré du planeur, baisse de gaz du remorqueur).
#[derive(Resource, Default)]
pub struct TrainingEvents(pub Option<fg_sim::training::ScriptedEvents>);

/// Nom court (`--formation`) vers scénario de formation.
fn training_scenario(name: &str) -> Option<fg_sim::training::TrainingScenario> {
    use fg_sim::training::TrainingScenario as T;
    match name {
        "standard" => Some(T::Standard),
        "vent" => Some(T::VentDeTravers),
        "turbulence" => Some(T::Turbulence),
        "rupture" => Some(T::RuptureDuFaibleMaillon),
        "largage" => Some(T::LargagePrematureDuPlaneur),
        "cable" => Some(T::CableMou),
        _ => None,
    }
}

/// Notation de la séance quand le joueur pilote le remorqueur (`--remorqueur-pilote`) : outil d'entraînement, seuils NON VÉRIFIÉS.
#[derive(Resource)]
pub struct TowTraining(pub Option<fg_sim::training::TowTrainer>);

#[derive(Resource)]
pub struct TerrainSeed {
    pub ground: Arc<dyn fg_sim::fg_base::Ground>,
    pub seed: u64,
    /// Occulteurs (bâtiments, forêts) des ombres cuites dans la texture du sol.
    pub casters: Option<Arc<casters::Casters>>,
    /// Photos aériennes de l'IGN si elles sont présentes (`--lyon`, dossier `data/ortho`).
    pub ortho: Option<Arc<ortho::Ortho>>,
}

/// Avance le cœur à pas fixe. Au plus `MAX_STEPS` pas par image : en cas de surcharge on ralentit, on ne rattrape jamais.
fn advance_sim(
    mut clock: ResMut<Clock>,
    time: Res<Time>,
    stick: Res<Stick>,
    args: Res<Args>,
    mut training: ResMut<TowTraining>,
    mut events: ResMut<TrainingEvents>,
    mut lan: ResMut<lan_play::Lan>,
    keys: Res<ButtonInput<KeyCode>>,
    assists: Option<Res<salon::RuntimeAssists>>,
) {
    let _prof = crate::prof::scope("main::advance_sim");
    const MAX_STEPS: u32 = 256;
    // Client LAN : pas de simulation locale, l'état vient de l'hôte (voir `lan_play::client_frame`).
    if clock.paused || args.temps_fige || lan.is_client() {
        return;
    }
    // Mode instructeur (séance au poste du remorqueur) : 1 fait larguer le planeur, 2 coupe les gaz du remorqueur 4 s.
    if args.lancement.tug_pilot {
        let t = clock.sim.time();
        if keys.just_pressed(KeyCode::Digit1) {
            events
                .0
                .get_or_insert_with(Default::default)
                .glider_release_at_s = Some(t);
            eprintln!("instructeur : largage du planeur à {t:.1} s");
        }
        if keys.just_pressed(KeyCode::Digit2) {
            events
                .0
                .get_or_insert_with(Default::default)
                .tug_throttle_dip = Some((t, 4.0, 0.7));
            eprintln!("instructeur : baisse de gaz du remorqueur à {t:.1} s");
        }
    }
    let dt = time.delta_secs_f64().min(0.1) * clock.speed;
    clock.acc += dt;
    let c = Controls {
        roll: stick.roll,
        pitch: stick.pitch,
        airbrake: stick.brake,
        rudder: stick.rudder,
        release: stick.release,
        mast: stick.mast,
        ignition: stick.ignition,
        throttle: stick.throttle,
        flap: stick.flap,
        gear: 1.0 - stick.gear_up,
        dump_water: stick.dump,
        tug_turn: 0.0,
        tug_throttle: 1.0,
        tug_pitch: 0.0,
        tow_ready: stick.tow_ready,
        tow_abort: stick.tow_abort,
    };
    // Joueur dans le remorqueur : le planeur est piloté par l'IA de test, le joueur commande le virage et le largage.
    let mut c = if args.lancement.tug_pilot && clock.cur.tow.is_some() {
        let mut ai = fg_sim::tow::autopilot(&clock.cur);
        ai.tug_turn = stick.roll;
        ai.tug_throttle = 1.0 - stick.tug_throttle_cut;
        ai.tug_pitch = stick.pitch;
        ai.release = ai.release.max(stick.release);
        ai
    } else {
        c
    };
    if let Some(ev) = &events.0 {
        ev.apply(clock.sim.time(), &mut c);
    }
    // Hôte LAN : les commandes du remorqueur viennent du client (s'il y en a un), celles du planeur du joueur local.
    if let lan_play::Lan::Host(h) = &*lan {
        c = h.merge(&c);
    }
    if !args.lancement.tug_pilot
        && let Some(a) = &assists
    {
        c =
            a.0.apply_runtime(c, clock.cur.pitch, clock.cur.tow, clock.cur.pos);
    }
    clock.sim.set_controls(c);
    let mut n = 0;
    while clock.acc >= DT && n < MAX_STEPS {
        clock.sim.step();
        clock.prev = clock.cur;
        clock.cur = clock.sim.snapshot();
        if let Some(t) = training.0.as_mut() {
            t.observe(&clock.cur, DT);
        }
        clock.acc -= DT;
        n += 1;
    }
    if clock.acc >= DT {
        clock.acc = 0.0;
        clock.dropped += 1;
    }
    let snap = clock.cur;
    lan_play::host_send(&mut lan, &snap);
}

/// Recentre l'origine de rendu quand le planeur s'en éloigne de plus de 6 km (ADR 0003 : ~8 km chez Veystralis).
fn recenter_origin(clock: Res<Clock>, mut origin: ResMut<RenderOrigin>) {
    let _prof = crate::prof::scope("main::recenter_origin");
    let p = clock.cur.pos;
    let d = ((p.x - origin.0.x).powi(2) + (p.y - origin.0.y).powi(2)).sqrt();
    if d > 6_000.0 {
        origin.0 = DVec3::new(p.x, p.y, 0.0);
    }
}

pub fn make_terrain(ts: &TerrainSeed, material: Handle<ground_detail::GroundMaterial>) -> Terrain {
    Terrain::new(ts.ground.clone(), ts.seed, material)
        .with_ortho(ts.ortho.clone())
        .with_casters(ts.casters.clone())
}

#[cfg(test)]
mod tests {
    use super::{find_project_root, flarm_targets};

    #[test]
    fn le_remorqueur_n_est_une_cible_radar_qu_une_fois_le_cable_libre() {
        use fg_sim::{Scenario, Sim, TowSetup, TowStatus};
        let sc = Scenario {
            tow: Some(TowSetup::commodore()),
            ..Scenario::rigid()
        };
        let mut s = Sim::new(sc).snapshot();
        s.tow.as_mut().expect("remorquage").status = TowStatus::Attached;
        assert!(
            flarm_targets(&s).is_empty(),
            "attaché : pas de fausse alarme"
        );
        s.tow.as_mut().unwrap().status = TowStatus::Released;
        assert_eq!(
            flarm_targets(&s).len(),
            1,
            "largué : le remorqueur redevient une cible"
        );
        s.tow = None;
        assert!(flarm_targets(&s).is_empty());
    }

    #[test]
    fn find_project_root_from_target_release_exe() {
        let base = std::env::temp_dir().join(format!("fg_root_test_{}", std::process::id()));
        let exe_dir = base.join("target").join("release");
        let assets_dir = base.join("assets");
        std::fs::create_dir_all(&exe_dir).unwrap();
        std::fs::create_dir_all(&assets_dir).unwrap();
        let fake_exe = exe_dir.join("fg-rendu.exe");
        let found = find_project_root(&fake_exe);
        assert_eq!(found.as_deref(), Some(base.as_path()));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn assets_manifest_and_notices_cover_core_files() {
        let root = [
            std::path::PathBuf::from("."),
            std::path::PathBuf::from("../.."),
        ]
        .into_iter()
        .find(|p| p.join("assets/manifest.json").exists())
        .expect("racine du projet introuvable pour vérifier assets/manifest.json");
        let manifest = std::fs::read_to_string(root.join("assets/manifest.json"))
            .expect("lecture assets/manifest.json");
        assert!(manifest.contains("\"schema_version\": 1"));
        for required in [
            "assets/models/planeurs/ask21.ac",
            "assets/models/cockpit/interior.ac",
            "assets/carte/aerodromes.csv",
            "assets/carte/pistes_fr.csv",
            "assets/carte/france_contour.txt",
        ] {
            assert!(
                manifest.contains(required),
                "asset manquant dans assets/manifest.json : {required}"
            );
        }
        let notices = std::fs::read_to_string(root.join("THIRD_PARTY_NOTICES.md"))
            .expect("lecture THIRD_PARTY_NOTICES.md");
        for lic in ["GPL-2.0-or-later", "CC0-1.0", "OFL-1.1", "Etalab-2.0"] {
            assert!(
                notices.contains(lic),
                "licence tierce manquante dans THIRD_PARTY_NOTICES.md : {lic}"
            );
        }
    }
}

#[cfg(test)]
mod tests_vent {
    use super::vent_de_face;

    #[test]
    fn signe_du_vent_de_face() {
        // Cap à l'est (0), air qui va vers l'ouest : vent de face.
        assert!((vent_de_face((-10.0, 0.0), 0.0) - 10.0).abs() < 1e-9);
        // Cap au nord, air qui va vers le nord : vent arrière.
        assert!((vent_de_face((0.0, 6.0), std::f64::consts::FRAC_PI_2) + 6.0).abs() < 1e-9);
    }
}
