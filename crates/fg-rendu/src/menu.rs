//! Menu principal : des scÃ¨nes du simulateur en fondu enchaÃ®nÃ© avec lent travelling occupent tout l'Ã©cran, une colonne de
//! boutons animÃ©s se tient Ã  gauche. Â« JOUER Â» ouvre la carte de France : on clique un aÃ©rodrome, on prÃ©pare le vol
//! (remorqueur, mois, heure, journÃ©e, aide), puis Â« DECOLLER Â» passe Ã  l'Ã©cran de chargement et au vol, dans la mÃªme fenÃªtre,
//! avec les bonnes options. LancÃ© **sans argument** (ou `--menu`) ; `--reglages` ouvre directement les rÃ©glages graphiques, `--carte` la
//! carte ; `--sans-menu` force le simulateur seul. Souris, ou flÃ¨ches + EntrÃ©e + Ã‰chap (gauche/droite : aÃ©rodrome suivant).
//!
//! La police de l'interface n'a pas les lettres accentuÃ©es : les libellÃ©s sont Ã©crits sans accents.
//!
//! HonnÃªtetÃ© : seul Corbas a ses donnÃ©es ; les autres aÃ©rodromes de la carte ne sont pas simulÃ©s (le menu le dit). Les
//! scÃ¨nes sont des captures rÃ©elles du simulateur (planeur et cockpit provisoires), pas des images de synthÃ¨se.

use bevy::{prelude::*, window::PrimaryWindow};

use crate::AppState;
use crate::audio_cfg::AudioCfg;
use crate::cli::{self, Args, DOSSIER_LYON, SANS_CYCLE_COMPLET};
use crate::gfx::{GfxSettings, Quality};
use crate::menu_data::{self, DAYS, Loadout, MODES, MONTHS, Mode, TRAININGS, TUGS};
use crate::menu_map::{self, Site};
use crate::ui::{ACCENT, BG, GREEN, GREY, ICE, face};
use crate::ui_glass::{GlassPanelMaterial, glass_node, polar_preview, shadow_depth};
use crate::window_cfg::WindowCfg;

#[derive(Component, Default, Clone, Copy, PartialEq, Eq)]
struct UiHover(bool);

#[derive(Component, Clone)]
struct GlassHandle(Handle<GlassPanelMaterial>);

const TEXT_DIM: [f32; 3] = [0.78, 0.85, 0.93];

/// ScÃ¨nes : (image, titre, lÃ©gende). Captures rÃ©elles du simulateur (`--capture`, HUD masquÃ© par `--sans-hud`).
const SCENES: [(&str, &str, &str); 17] = [
    (
        "menu/scene_alpes.jpg",
        "Alpes franÃ§aises en vol",
        "Streaming IGN France entiÃ¨re : relief 5 m et orthophotos 0,5 m/px",
    ),
    (
        "menu/scene_corbas_pro.jpg",
        "CrÃ©puscule sur l'aÃ©rodrome",
        "AtmosphÃ¨re Rayleigh/Mie, nuages volumÃ©triques et ombres douces PCSS",
    ),
    (
        "menu/scene9.jpg",
        "Saint-Auban & Alpes du Sud (Phase 2)",
        "ForÃªts texturÃ©es sans pop-in, ASH 31 Mi avec flexion d'aile et circuit FAI",
    ),
    (
        "menu/scene8.jpg",
        "Val de Durance & Circuits FAI",
        "Rues de cumulus alignÃ©es au vent et validation de cylindres en direct",
    ),
    (
        "menu/scene7.jpg",
        "Lyon-Est & Calculateur NAV LX",
        "Cumulus Ã  bourgeons, brume de vallÃ©e et calculateur de finesse",
    ),
    (
        "menu/scene6.jpg",
        "Corbas en remorquÃ©",
        "Ombres portÃ©es PCSS, bÃ¢ti 3D texturÃ© et arbres dÃ©taillÃ©s",
    ),
    (
        "menu/scene10.jpg",
        "Massif du Pilat en relief rÃ©el",
        "BD ALTI 25 m / RGE ALTI 5 m et textures roche/neige triplanaires",
    ),
    (
        "menu/scene11.jpg",
        "Cumulus volumÃ©triques & Rues de nuages",
        "Lancer de rayons adaptatif, diffusion multiple et ombres au sol",
    ),
    (
        "menu/scene12.jpg",
        "DÃ©part en remorquÃ©",
        "CÃ¢ble dynamique, remorqueur Rallye/DR400 et aÃ©rodrome 3D",
    ),
    (
        "menu/scene13.jpg",
        "JournÃ©e convective d'Ã©tÃ© (ERA5)",
        "Thermiques couplÃ©s aux cumulus sur 30 ans de climatologie rÃ©elle",
    ),
    (
        "menu/scene14.jpg",
        "Vue bout d'aile en spirale",
        "Enroulement d'ascendance et lecture de la dÃ©rive au vent",
    ),
    (
        "menu/scene15.jpg",
        "Vol Ã  l'eau & Ballast",
        "Gestion de la charge alaire et vidange des ballasts en vol",
    ),
    (
        "menu/scene1.jpg",
        "Remorquage Ã  Corbas",
        "Relief IGN, photos Ã  0,5 m, bÃ¢timents et arbres en 3D",
    ),
    (
        "menu/scene2.jpg",
        "Poste de pilotage & LX9000",
        "Tableau de bord carbone, carte dÃ©roulante et cadrans 3D",
    ),
    (
        "menu/scene3.jpg",
        "Survol de Lyon-Est",
        "Ville en 3D et ombres du soleil rÃ©el de France",
    ),
    (
        "menu/scene4.jpg",
        "Survol des crÃªtes",
        "Ascendances thermiques et brises de pente alpines",
    ),
    (
        "menu/scene5.jpg",
        "Plaine du RhÃ´ne",
        "Terrain rÃ©el IGN et perspective aÃ©rienne",
    ),
];
/// DurÃ©e d'une scÃ¨ne et du fondu (s).
const SCENE_SECS: f32 = 8.0;
const FADE_SECS: f32 = 1.6;

const MICRO_STEPS: [f32; 5] = [0.0, 1.0, 1.5, 2.0, 3.0];
const TREE_STEPS: [f64; 5] = [0.0, 600.0, 1_000.0, 2_000.0, 4_000.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Screen {
    Main,
    Settings,
    /// Liste des commandes (depuis les rÃ©glages).
    Controls,
    /// Ã‰tape 1 : la zone (carte de France).
    Zone,
    /// Ã‰tape 2 : le vol (mode, remorqueur, dÃ©part, aide).
    Vol,
    /// Ã‰tape 3 : la mÃ©tÃ©o et l'heure.
    Meteo,
    /// Ã‰tape 4 : le briefing et Â« PrÃªt Ã  voler Â».
    Briefing,
}

impl Screen {
    /// Rang dans le parcours de prÃ©paration (0 Ã  3), `None` hors parcours.
    fn step(self) -> Option<usize> {
        match self {
            Screen::Zone => Some(0),
            Screen::Vol => Some(1),
            Screen::Meteo => Some(2),
            Screen::Briefing => Some(3),
            _ => None,
        }
    }

    fn of_step(i: usize) -> Screen {
        [Screen::Zone, Screen::Vol, Screen::Meteo, Screen::Briefing][i.min(3)]
    }

    /// Ã‰cran prÃ©cÃ©dent (Ã‰chap, bouton Â« Retour Â»).
    fn previous(self) -> Screen {
        match self {
            Screen::Vol => Screen::Zone,
            Screen::Meteo => Screen::Vol,
            Screen::Briefing => Screen::Meteo,
            Screen::Controls => Screen::Settings,
            _ => Screen::Main,
        }
    }
}

/// Ã‰tapes du parcours : (libellÃ©, Ã©cran).
const STEPS: [&str; 4] = ["ZONE", "VOL", "MÃ‰TÃ‰O", "BRIEFING"];

/// Vols rapides du menu principal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Quick {
    Tow,
    Salon,
    Training,
    Scenery,
}

/// Ce que fait un bouton ou un repÃ¨re de la carte.
#[derive(Component, Clone, Debug, PartialEq)]
enum Action {
    Play,
    Quick(Quick),
    Settings,
    Back,
    /// Va Ã  un Ã©cran du parcours (Ã©tapes dÃ©jÃ  atteintes).
    Goto(Screen),
    CycleMode,
    CycleTraining,
    ToggleGround,
    /// Valeurs prÃ©cÃ©dentes (flÃ¨che gauche) pour le mois et l'heure.
    PrevMonth,
    PrevHour,
    CycleQuality,
    CycleAa,
    ToggleSharpen,
    CycleMicro,
    CycleTrees,
    CycleVolume,
    CycleVarioVol,
    CycleWindVol,
    CycleCableVol,
    CycleResolution,
    CycleKeyPreset,
    CycleDeadzone,
    CycleExpo,
    ToggleInvertPitch,
    ToggleInvertRudder,
    RemapKey(crate::keybinds::BindAction),
    ToggleClouds,
    ToggleFullscreen,
    SelectSite(usize),
    FilterRegion(crate::menu_map::Region),
    DownloadRegionPack,
    CycleTug,
    CycleMonth,
    CycleHour,
    CycleDay,
    ToggleAssist,
    CycleTask,
    CycleGlider,
    CycleLivery,
    CycleBallast,
    ToggleLiveWeather,
    Takeoff,
    Quit,
    /// Bouton grisÃ© (par exemple dÃ©coller depuis un site sans donnÃ©es).
    Disabled,
}

#[derive(Resource)]
struct MenuState {
    screen: Screen,
    settings: GfxSettings,
    /// Mode de fenÃªtre (plein Ã©cran), enregistrÃ© dans `config/fenetre.txt` Ã  chaque changement.
    window: WindowCfg,
    selected: usize,
    /// L'interface doit Ãªtre reconstruite.
    dirty: bool,
    /// Rejouer l'entrÃ©e en cascade des boutons (changement d'Ã©cran, pas simple choix d'une option).
    cascade: bool,
    status: String,
    data_present: bool,
    sites: Vec<Site>,
    site: usize,
    region_filter: crate::menu_map::Region,
    pack_progress: std::sync::Arc<crate::ign_stream::RegionPackProgress>,
    loadout: Loadout,
    /// Climat ERA5 de Lyon (mÃ©tÃ©o du briefing), s'il a Ã©tÃ© tÃ©lÃ©chargÃ©.
    climate: Option<fg_sim::fg_atmo::climate::Climate>,
    /// Retard ajoutÃ© Ã  la cascade des boutons Ã  la toute premiÃ¨re ouverture (le rideau s'efface d'abord).
    intro_delay: f32,
    /// DerniÃ¨re Ã©tape du parcours atteinte (les puces des Ã©tapes suivantes restent grisÃ©es).
    reached: usize,
    /// Volume gÃ©nÃ©ral (Ã©crit dans `config/audio.txt` Ã  chaque changement).
    audio: AudioCfg,
    /// Commandes clavier et axes analogiques (`config/commandes.txt`).
    keybinds: crate::keybinds::Keybinds,
    /// Action en attente d'une nouvelle touche dans l'Ã©cran Commandes.
    remap_target: Option<crate::keybinds::BindAction>,
    /// Vol demandÃ©, transmis Ã  l'Ã©cran de chargement.
    launch: Option<Args>,
    cycle_express_complet: bool,
    /// Quitter demandÃ© : `quit_if_asked` envoie la sortie de l'application.
    quit: bool,
}

/// Vol choisi dans le menu, transmis Ã  l'Ã©cran de chargement.
#[derive(Resource)]
pub struct PendingFlight(pub Args);

/// Ã‰cran du menu Ã  l'ouverture (`--reglages`, `--carte`, sinon l'accueil).
#[derive(Resource)]
struct StartScreen(Screen, bool, Option<String>);

/// EntitÃ©s du menu : dÃ©truites en quittant l'Ã©tat `Menu`.
#[derive(Component)]
struct MenuEntity;

impl MenuState {
    fn site(&self) -> &Site {
        &self.sites[self.site.min(self.sites.len() - 1)]
    }
}

#[derive(Resource)]
struct Cinema {
    t: f32,
    scenes: Vec<Handle<Image>>,
    /// OpacitÃ© de l'assombrissement (0 = scÃ¨ne nue, 1 = noir) suivie en douceur.
    dim: f32,
}

#[derive(Resource)]
struct MapImage;

#[derive(Resource)]
struct MenuLogo(Handle<Image>);

/// Racine de l'interface reconstruite Ã  chaque changement d'Ã©cran.
#[derive(Component)]
struct MenuContent;
#[derive(Component)]
struct CinemaLayer(usize);
#[derive(Component)]
struct DimOverlay;
#[derive(Component)]
struct CaptionTitle;
#[derive(Component)]
struct CaptionSub;
#[derive(Component)]
struct AccentBar;
#[derive(Component)]
struct MenuButton(usize);
#[derive(Component)]
struct MapMarker(usize);
/// Puce d'Ã©tape du parcours de prÃ©paration.
#[derive(Component)]
struct StepChip(usize);
/// Rideau noir de l'ouverture : s'efface en fondu la premiÃ¨re fois que le menu s'affiche.
#[derive(Component)]
struct Curtain(f32);
/// Marque que le menu s'est dÃ©jÃ  affichÃ© une fois : l'ouverture animÃ©e ne rejoue pas au retour d'un vol.
#[derive(Resource)]
struct MenuSeen;

/// Animation d'un bouton : entrÃ©e en cascade (glissement + apparition), survol (dÃ©calage, barre d'accent).
#[derive(Component)]
struct ButtonAnim {
    delay: f32,
    age: f32,
    hover: f32,
    label: Entity,
    hint: Option<Entity>,
    bar: Entity,
    enabled: bool,
    accent: bool,
}

/// Le menu s'ouvre sans argument, ou avec `--menu` (`--reglages` : directement sur les rÃ©glages, `--carte` : sur la carte) ;
/// `--sans-menu` force le simulateur seul.
pub fn wanted() -> bool {
    let args: Vec<String> = std::env::args().skip(1).collect();
    !args.iter().any(|a| a == "--sans-menu")
        && (args.is_empty()
            || args.iter().any(|a| {
                a == "--menu"
                    || a == "--reglages"
                    || a == "--carte"
                    || a == "--vol-auto"
                    || a == "--menu-ecran"
            }))
}

/// Branche le menu sur l'application : il vit dans l'Ã©tat `Menu`, dans la fenÃªtre unique du simulateur.
pub fn plugin(app: &mut App) {
    let args: Vec<String> = std::env::args().collect();
    let named = args
        .iter()
        .position(|a| a == "--menu-ecran")
        .and_then(|i| args.get(i + 1))
        .map(String::as_str);
    let screen = match named {
        Some("zone") => Screen::Zone,
        Some("vol") => Screen::Vol,
        Some("meteo") => Screen::Meteo,
        Some("briefing") => Screen::Briefing,
        Some("reglages") => Screen::Settings,
        Some("commandes") => Screen::Controls,
        _ if args.iter().any(|a| a == "--reglages") => Screen::Settings,
        _ if args.iter().any(|a| a == "--carte") => Screen::Zone,
        _ => Screen::Main,
    };
    // SÃ©lection initiale reproductible avec --carte --menu-terrain <OACI>.
    let terrain = args
        .windows(2)
        .find(|pair| pair[0] == "--menu-terrain")
        .map(|pair| pair[1].clone());
    let cycle_express_complet = !args.iter().any(|a| a == SANS_CYCLE_COMPLET);
    app.insert_resource(StartScreen(screen, cycle_express_complet, terrain))
        .add_observer(on_ui_over)
        .add_observer(on_ui_out)
        .add_observer(on_ui_click)
        .add_systems(OnEnter(AppState::Menu), setup)
        .add_systems(OnExit(AppState::Menu), teardown)
        .add_systems(
            Update,
            (
                rebuild,
                keyboard,
                sync_keybinds,
                start_flight,
                sync_volume,
                quit_if_asked,
                animate_buttons,
                animate_markers,
                animate_chips,
                curtain_tick,
                cinema_tick,
                globe_tick,
                hangar_system,
                crate::globe_3d::globe_ortho_tick,
                fit_ui_scale,
                sync_window_mode,
            )
                .chain()
                .run_if(in_state(AppState::Menu)),
        );
}

/// Quitte le menu : retire toute l'interface et rend l'Ã©chelle d'interface au simulateur.
fn teardown(
    mut commands: Commands,
    entities: Query<
        Entity,
        (
            Or<(
                With<MenuEntity>,
                With<MenuContent>,
                With<crate::globe_3d::GlobeEntity>,
                With<crate::hangar_3d::HangarEntity>,
            )>,
            Without<ChildOf>,
        ),
    >,
    mut scale: ResMut<UiScale>,
) {
    for e in &entities {
        commands.entity(e).despawn();
    }
    commands.remove_resource::<MenuState>();
    commands.remove_resource::<Cinema>();
    commands.remove_resource::<MapImage>();
    commands.remove_resource::<crate::globe_3d::GlobeView>();
    scale.0 = 1.0;
}

/// Passe Ã  l'Ã©cran de chargement quand un vol a Ã©tÃ© demandÃ©.
fn start_flight(
    mut commands: Commands,
    mut state: ResMut<MenuState>,
    mut next: ResMut<NextState<AppState>>,
    time: Res<Time>,
) {
    // `--vol-auto <options du simulateur>` : lance ce vol seul aprÃ¨s 1,5 s (essais de la chaÃ®ne menu, chargement, vol).
    if state.launch.is_none()
        && time.elapsed_secs() > 1.5
        && let Some(args) = auto_flight()
    {
        state.launch = Some(cli::parse_args_from(args));
    }
    if let Some(args) = state.launch.take() {
        state.settings.save();
        eprintln!("menu : chargement du vol avec {:?}", args.lancement);
        commands.insert_resource(PendingFlight(args));
        next.set(AppState::Loading);
    }
}

/// Options qui suivent `--vol-auto` sur la ligne de commande.
fn auto_flight() -> Option<Vec<String>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let i = args.iter().position(|a| a == "--vol-auto")?;
    Some(args[i + 1..].to_vec())
}

/// Le volume choisi dans les rÃ©glages devient le volume gÃ©nÃ©ral des sons lancÃ©s ensuite.
fn sync_volume(state: Res<MenuState>, mut global: ResMut<bevy::audio::GlobalVolume>) {
    if state.is_changed() {
        global.volume = state.audio.volume();
    }
}

fn quit_if_asked(state: Res<MenuState>, mut exit: MessageWriter<AppExit>) {
    if state.quit {
        exit.write(AppExit::Success);
    }
}

fn setup(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    start: Res<StartScreen>,
    seen: Option<Res<MenuSeen>>,
) {
    let sites = menu_map::parse_sites(menu_map::AERODROMES);
    let default_site = start
        .2
        .as_ref()
        .and_then(|ident| {
            sites
                .iter()
                .position(|s| s.ident.eq_ignore_ascii_case(ident))
        })
        .or_else(|| sites.iter().position(|s| s.ident == "LFMX"))
        .or_else(|| sites.iter().position(|s| s.playable()))
        .unwrap_or(0);
    commands.insert_resource(MenuState {
        intro_delay: if seen.is_none() { 0.9 } else { 0.0 },
        screen: start.0,
        settings: GfxSettings::load(GfxSettings::preset(Quality::Medium)),
        window: WindowCfg::load(),
        selected: 0,
        dirty: true,
        cascade: true,
        status: String::new(),
        data_present: std::path::Path::new(DOSSIER_LYON).exists(),
        sites,
        site: default_site,
        region_filter: crate::menu_map::Region::Toutes,
        pack_progress: std::sync::Arc::new(crate::ign_stream::RegionPackProgress::default()),
        loadout: Loadout::default(),
        climate: fg_sim::fg_atmo::climate::Climate::load(std::path::Path::new(
            "data/climat/era5-lyon.csv",
        ))
        .ok(),
        audio: AudioCfg::load(),
        keybinds: crate::keybinds::Keybinds::load(),
        remap_target: None,
        reached: start.0.step().unwrap_or(0),
        launch: None,
        cycle_express_complet: start.1,
        quit: false,
    });
    commands.insert_resource(ClearColor(BG));
    commands.spawn((Camera2d, MenuEntity));
    commands.insert_resource(crate::globe_3d::GlobeView::default());
    crate::globe_3d::spawn_globe_scene(&mut commands, &mut meshes, &mut materials);
    crate::hangar_3d::spawn_hangar_scene(&mut commands, &mut meshes, &mut materials, &mut images);
    if seen.is_none() {
        // PremiÃ¨re ouverture : on part du noir (le titre et les boutons arrivent ensuite en cascade).
        commands.insert_resource(MenuSeen);
        commands.spawn((
            MenuEntity,
            Curtain(0.0),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
            BackgroundColor(Color::BLACK),
            GlobalZIndex(100),
        ));
    }
    let scenes: Vec<Handle<Image>> = SCENES.iter().map(|s| assets.load(s.0)).collect();
    commands.insert_resource(MenuLogo(assets.load("menu/logo.png")));

    let _ = (&mut images,);
    commands.insert_resource(MapImage);

    commands.insert_resource(Cinema {
        t: 0.0,
        scenes: scenes.clone(),
        dim: 0.0,
    });

    // Couche des scÃ¨nes (rognÃ©e) : deux images superposÃ©es pour le fondu enchaÃ®nÃ©.
    let cinema = commands
        .spawn((
            MenuEntity,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                overflow: Overflow::clip(),
                ..default()
            },
            GlobalZIndex(-10),
        ))
        .id();
    for slot in 0..2 {
        let layer = commands
            .spawn((
                CinemaLayer(slot),
                ImageNode::new(scenes[slot % scenes.len()].clone()),
                Node {
                    position_type: PositionType::Absolute,
                    width: percent(100),
                    height: percent(100),
                    ..default()
                },
            ))
            .id();
        commands.entity(cinema).add_child(layer);
    }

    // Voiles de lisibilitÃ© : dÃ©gradÃ© Ã  gauche et en bas, puis assombrissement pilotÃ© par l'Ã©cran.
    let bg = |a: f32| Color::srgba(0.03, 0.05, 0.09, a);
    commands.spawn((
        MenuEntity,
        Node {
            position_type: PositionType::Absolute,
            width: percent(62),
            height: percent(100),
            ..default()
        },
        BackgroundGradient::from(LinearGradient::to_right(vec![
            ColorStop::new(bg(0.97), percent(0)),
            ColorStop::new(bg(0.88), percent(52)),
            ColorStop::new(bg(0.0), percent(100)),
        ])),
        GlobalZIndex(-8),
    ));
    commands.spawn((
        MenuEntity,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(22),
            bottom: px(0),
            ..default()
        },
        BackgroundGradient::from(LinearGradient::to_top(vec![
            ColorStop::new(bg(0.78), percent(0)),
            ColorStop::new(bg(0.0), percent(100)),
        ])),
        GlobalZIndex(-8),
    ));
    commands.spawn((
        MenuEntity,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        BackgroundColor(bg(0.0)),
        DimOverlay,
        GlobalZIndex(-6),
    ));

    // LÃ©gende de la scÃ¨ne (en bas Ã  droite).
    let title = commands
        .spawn((
            CaptionTitle,
            Text::new(""),
            face(30.0),
            TextColor(Color::WHITE),
        ))
        .id();
    let sub = commands
        .spawn((CaptionSub, Text::new(""), face(17.0), TextColor(ICE)))
        .id();
    let caption = commands
        .spawn((
            MenuEntity,
            Node {
                position_type: PositionType::Absolute,
                right: px(56),
                bottom: px(46),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexEnd,
                row_gap: px(4),
                ..default()
            },
            GlobalZIndex(-4),
        ))
        .id();
    commands.entity(caption).add_children(&[title, sub]);
}

// ---------------------------------------------------------------------------------------------------------------------
// LibellÃ©s et options de lancement
// ---------------------------------------------------------------------------------------------------------------------

/// (libellÃ©, indication, action) du menu principal.
fn main_entries() -> Vec<(&'static str, &'static str, Action)> {
    vec![
        (
            "VOL EXPRESS",
            "ASK 21 Â· DÃ©part remorquÃ© Ã  Corbas",
            Action::Quick(Quick::Tow),
        ),
        (
            "PRÃ‰PARER UN VOL",
            "Carte France 3D, Hangar PBR, mÃ©tÃ©o ERA5 & briefing",
            Action::Play,
        ),
        (
            "MODE SALON / DÃ‰COUVERTE",
            "Aides douces, tutoriel 30 s, sessions 5 min Â· R pour relancer",
            Action::Quick(Quick::Salon),
        ),
        (
            "ACADÃ‰MIE REMORQUAGE",
            "Piloter le remorqueur en sÃ©ance notÃ©e avec incidents",
            Action::Quick(Quick::Training),
        ),
        (
            "DÃ‰COR COCKPIT RÃ‰EL",
            "Vue paysage seule pour simulateur matÃ©riel",
            Action::Quick(Quick::Scenery),
        ),
        (
            "RÃ‰GLAGES",
            "QualitÃ© graphique, anticrÃ©nelage, audio & touches",
            Action::Settings,
        ),
        ("QUITTER", "", Action::Quit),
    ]
}

/// Profil du simulateur pour un vol rapide.
fn quick_args(q: Quick, data: bool, cycle_express_complet: bool) -> Args {
    use fg_sim::fg_vol::tug::TugKind::Commodore180;

    let mut args = Args::default();
    if data {
        args.lancement.lyon = Some(DOSSIER_LYON.into());
    }
    match q {
        Quick::Tow => args.appliquer_vol_express(data, cycle_express_complet),
        Quick::Salon => {
            args.lancement.tow = Some(Commodore180);
            args.lancement.ground = true;
            args.lancement.salon = true;
            args.adaptive_fps = Some(60.0);
        }
        Quick::Training => {
            args.lancement.training = Some("standard".into());
            args.lancement.tug_pilot = true;
            args.lancement.heading_deg = Some(0.0);
        }
        Quick::Scenery => {
            args.lancement.tow = Some(Commodore180);
            args.lancement.heading_deg = Some(0.0);
            args.view = Some("decor".into());
        }
    }
    args
}

fn next_in<T: PartialEq + Copy>(steps: &[T], current: T) -> T {
    let i = steps.iter().position(|s| *s == current);
    steps[i.map_or(0, |i| (i + 1) % steps.len())]
}

/// (libellÃ©, indication, action) des rÃ©glages graphiques.
fn settings_entries(
    s: &GfxSettings,
    window: &WindowCfg,
    audio: AudioCfg,
) -> Vec<(String, &'static str, Action)> {
    vec![
        (
            format!("QualitÃ© : {}", s.quality.display()),
            "PrÃ©rÃ©glage complet : lÃ©ger, moyen, Ã©levÃ©, ultra",
            Action::CycleQuality,
        ),
        (
            format!("AnticrÃ©nelage : {}", s.aa.display()),
            "FXAA, SMAA, MSAA, TAA",
            Action::CycleAa,
        ),
        (
            format!(
                "NettetÃ© adaptative : {}",
                if s.sharpen { "oui" } else { "non" }
            ),
            "Accentue les dÃ©tails aprÃ¨s l'anticrÃ©nelage",
            Action::ToggleSharpen,
        ),
        (
            format!(
                "DÃ©tail fin du sol : {}",
                menu_data::fr(f64::from(s.micro), 1)
            ),
            "Herbe, sillons, mottes (0 = coupÃ©)",
            Action::CycleMicro,
        ),
        (
            format!(
                "Nuages : {}",
                if s.volumetric_clouds {
                    "volumÃ©triques"
                } else {
                    "simples"
                }
            ),
            "Cumulus Ã  bourgeons et lumiÃ¨re diffusÃ©e (+ 0,1 ms) ; au prochain vol",
            Action::ToggleClouds,
        ),
        (
            format!(
                "Distance des arbres : {} m",
                menu_data::fr_int(s.tree_radius.round() as i64)
            ),
            "Rayon d'affichage des arbres en 3D",
            Action::CycleTrees,
        ),
        (
            format!("Volume gÃ©nÃ©ral : {}", audio.label()),
            "Niveau maÃ®tre ; config/audio.txt",
            Action::CycleVolume,
        ),
        (
            format!("Volume variomÃ¨tre : {}", audio.vario_label()),
            "Bips d'ascendance et vitesse Ã  adopter",
            Action::CycleVarioVol,
        ),
        (
            format!("Volume vent : {}", audio.wind_label()),
            "Ã‰coulement d'air sur la verriÃ¨re",
            Action::CycleWindVol,
        ),
        (
            format!("Volume cÃ¢ble : {}", audio.cable_label()),
            "Tension et claquement au remorquage",
            Action::CycleCableVol,
        ),
        (
            format!("Mode fenÃªtre : {}", window.mode_label()),
            "FenÃªtrÃ©, sans bordure ou plein Ã©cran ; F11 en vol",
            Action::ToggleFullscreen,
        ),
        (
            format!("RÃ©solution : {}", window.resolution_label()),
            "Taille de fenÃªtre (mode fenÃªtrÃ© / sans bordure)",
            Action::CycleResolution,
        ),
        (
            "Commandes".into(),
            "Touches du clavier et de la manette",
            Action::Goto(Screen::Controls),
        ),
        ("RETOUR".into(), "", Action::Back),
    ]
}

/// (libellÃ©, indication, action, mise en avant) des Ã©crans du parcours (zone, vol, mÃ©tÃ©o, briefing).
fn step_entries(state: &MenuState) -> Vec<(String, String, Action, bool)> {
    let l = &state.loadout;
    let e =
        |label: String, hint: &str, a: Action, accent: bool| (label, hint.to_string(), a, accent);
    let yes_no = |b: bool| if b { "oui" } else { "non" };
    match state.screen {
        Screen::Zone => {
            let active = state
                .pack_progress
                .active
                .load(std::sync::atomic::Ordering::Relaxed);
            let done = state
                .pack_progress
                .done
                .load(std::sync::atomic::Ordering::Relaxed);
            let total = state
                .pack_progress
                .total
                .load(std::sync::atomic::Ordering::Relaxed);
            let cache_gb =
                crate::ign_stream::total_cache_bytes() as f64 / (1024.0 * 1024.0 * 1024.0);
            let pack_label = if active {
                format!("TÃ©lÃ©chargement rÃ©gion ({done}/{total})â€¦")
            } else {
                format!("Pack rÃ©gion : {}", state.region_filter.short())
            };
            vec![
                if state.site().playable() {
                    e(
                        "CONTINUER : LE VOL".into(),
                        "Mode, remorqueur, dÃ©part",
                        Action::Goto(Screen::Vol),
                        true,
                    )
                } else {
                    e(
                        "DONNÃ‰ES ABSENTES".into(),
                        "Ce site n'est pas simulÃ© pour l'instant",
                        Action::Disabled,
                        true,
                    )
                },
                e(
                    pack_label,
                    &format!("Cache disque : {cache_gb:.2} / 80 Go max"),
                    Action::DownloadRegionPack,
                    false,
                ),
                e("Retour".into(), "", Action::Back, false),
            ]
        }
        Screen::Vol => {
            let mut v = vec![e(
                format!("Mode : {}", MODES[l.mode % MODES.len()].1),
                "Cliquer pour changer",
                Action::CycleMode,
                false,
            )];
            match l.mode() {
                Mode::Tow => {
                    v.push(e(
                        format!("Remorqueur : {}", TUGS[l.tug % TUGS.len()].1),
                        "",
                        Action::CycleTug,
                        false,
                    ));
                    v.push(e(
                        format!(
                            "DÃ©part : {}",
                            if l.ground {
                                "au sol, sur la piste"
                            } else {
                                "en l'air, cÃ¢ble tendu"
                            }
                        ),
                        "",
                        Action::ToggleGround,
                        false,
                    ));
                }
                Mode::Training => v.push(e(
                    format!("ScÃ©nario : {}", TRAININGS[l.training % TRAININGS.len()].1),
                    "",
                    Action::CycleTraining,
                    false,
                )),
                _ => {}
            }
            v.push(e(
                format!("Planeur : {}", l.glider_kind().label()),
                l.glider_kind()
                    .prototype_reason()
                    .unwrap_or("Maillage & cockpit FlightGear ASK 21 (GPL-2.0-or-later)"),
                Action::CycleGlider,
                false,
            ));
            v.push(e(
                format!("LivrÃ©e hangar : {}", l.livery_kind().label()),
                "Peinture fuselage & dÃ©rive",
                Action::CycleLivery,
                false,
            ));
            v.push(e(
                format!("Ballast eau : {} L", l.ballast_kg()),
                "Charge alaire pour optimiser la vitesse de croisiÃ¨re",
                Action::CycleBallast,
                false,
            ));
            v.push(e(
                format!(
                    "Circuit FAI : {}",
                    crate::fai_task::TaskPreset::ALL
                        [l.task % crate::fai_task::TaskPreset::ALL.len()]
                    .label()
                ),
                "TÃ¢che chronomÃ©trÃ©e & validation de cylindres",
                Action::CycleTask,
                false,
            ));
            v.push(e(
                format!("Aide au pilotage : {}", yes_no(l.assist)),
                "Protection de dÃ©crochage, palonnier automatique",
                Action::ToggleAssist,
                false,
            ));
            v.push(e(
                "CONTINUER : LA MÃ‰TÃ‰O".into(),
                "",
                Action::Goto(Screen::Meteo),
                true,
            ));
            v.push(e("Retour".into(), "", Action::Back, false));
            v
        }
        Screen::Meteo => vec![
            e(
                format!(
                    "Mois : {}",
                    capitalize(MONTHS[(l.month as usize + 11) % 12])
                ),
                "",
                Action::CycleMonth,
                false,
            ),
            e(
                format!("Heure : {} h (heure lÃ©gale)", l.hour),
                "",
                Action::CycleHour,
                false,
            ),
            e(
                format!("JournÃ©e : {}", DAYS[l.day % DAYS.len()].1),
                "Du mÃ©diocre Ã  l'excellent, d'aprÃ¨s 30 ans d'ERA5",
                Action::CycleDay,
                false,
            ),
            e(
                format!("MÃ©tÃ©o rÃ©elle en ligne : {}", yes_no(l.live_weather)),
                "Vent, nÃ©bulositÃ© et plafond en direct (Open-Meteo)",
                Action::ToggleLiveWeather,
                false,
            ),
            e(
                "CONTINUER : LE BRIEFING".into(),
                "",
                Action::Goto(Screen::Briefing),
                true,
            ),
            e("Retour".into(), "", Action::Back, false),
        ],
        Screen::Briefing => {
            let blocked = l.validated_training_allowed().err();
            vec![
                e(
                    if blocked.is_some() {
                        "DÃ‰COLLAGE REFUSÃ‰ (PROTOTYPE)".into()
                    } else {
                        "PRÃŠT Ã€ VOLER".into()
                    },
                    blocked.unwrap_or("Charger le monde et dÃ©coller"),
                    if blocked.is_some() {
                        Action::Disabled
                    } else {
                        Action::Takeoff
                    },
                    true,
                ),
                e(
                    "Modifier le vol".into(),
                    "",
                    Action::Goto(Screen::Vol),
                    false,
                ),
                e("Retour".into(), "", Action::Back, false),
            ]
        }
        _ => Vec::new(),
    }
}

/// PremiÃ¨re lettre en majuscule (les mois sont Ã©crits en minuscules dans les donnÃ©es).
fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// Ligne d'une fiche : (Ã©tiquette, valeur, couleur de la valeur).
type Row = (String, String, Color);

const SOFT: Color = Color::srgb(0.78, 0.85, 0.93);

fn confidence_label(c: fg_sim::fg_vol::tug::Confidence) -> &'static str {
    use fg_sim::fg_vol::tug::Confidence::*;
    match c {
        Fait => "sourcÃ©",
        Annonce => "annonce commerciale",
        Estimation => "estimÃ©",
        Hypothese => "hypothÃ¨se",
    }
}

fn vol_rows(state: &MenuState) -> Vec<Row> {
    let l = &state.loadout;
    let mut v: Vec<Row> = vec![
        (
            "Planeur".into(),
            "Planeur d'essai : modÃ¨le de vol et maillage provisoires".into(),
            Color::WHITE,
        ),
        (
            "Mode".into(),
            MODES[l.mode % MODES.len()].1.into(),
            Color::WHITE,
        ),
        (
            "Principe".into(),
            MODES[l.mode % MODES.len()].2.into(),
            SOFT,
        ),
    ];
    match l.mode() {
        Mode::Tow => {
            let (id, name) = TUGS[l.tug % TUGS.len()];
            let tug = fg_sim::fg_vol::tug::find(id).map_or_else(
                || name.to_string(),
                |t| {
                    format!(
                        "{name} : {:.0} ch ({})",
                        t.power_hp.value,
                        confidence_label(t.power_hp.confidence)
                    )
                },
            );
            v.push(("Remorqueur".into(), tug, Color::WHITE));
            v.push((
                "DÃ©part".into(),
                if l.ground {
                    "Au sol sur la piste de Corbas : roulage, puis dÃ©collage derriÃ¨re le remorqueur"
                } else {
                    "En l'air, 60 m derriÃ¨re le remorqueur, cÃ¢ble tendu"
                }
                .into(),
                Color::WHITE,
            ));
        }
        Mode::Training => {
            let (arg, name) = TRAININGS[l.training % TRAININGS.len()];
            v.push(("ScÃ©nario".into(), name.into(), Color::WHITE));
            if let Some(ts) = crate::training_scenario(arg) {
                v.push(("Consigne".into(), ts.description().into(), SOFT));
            }
        }
        _ => {}
    }
    v.push((
        "Aide au pilotage".into(),
        if l.assist {
            "active : protection de dÃ©crochage, palonnier automatique"
        } else {
            "aucune : pilotage complet"
        }
        .into(),
        Color::WHITE,
    ));
    v
}

fn meteo_rows(state: &MenuState) -> Vec<Row> {
    use fg_sim::fg_atmo::climate::Climate;
    let l = &state.loadout;
    let mut v: Vec<Row> = vec![(
        "Moment".into(),
        format!(
            "{} {} h, heure lÃ©gale (UTC+{:.0})",
            MONTHS[(l.month as usize + 11) % 12],
            l.hour,
            Climate::utc_offset_hours(l.month)
        ),
        Color::WHITE,
    )];
    for (k, val) in menu_data::weather_rows(state.climate.as_ref(), l.month, l.hour, l.day_class())
    {
        let color = if k == "Source" { GREY } else { Color::WHITE };
        v.push((k, val, color));
    }
    v
}

fn briefing_rows(state: &MenuState) -> Vec<Row> {
    let l = &state.loadout;
    let site = state.site();
    let mode = MODES[l.mode % MODES.len()];
    let detail = match l.mode() {
        Mode::Tow => format!(
            "{}, {}",
            TUGS[l.tug % TUGS.len()].1,
            if l.ground {
                "dÃ©part au sol"
            } else {
                "dÃ©part en l'air"
            }
        ),
        Mode::Training => TRAININGS[l.training % TRAININGS.len()].1.to_string(),
        _ => String::new(),
    };
    let mut v: Vec<Row> = vec![
        (
            "Zone".into(),
            format!("{} ({})", site.short_name(), site.ident),
            Color::WHITE,
        ),
        (
            "Vol".into(),
            if detail.is_empty() {
                mode.1.to_string()
            } else {
                format!("{} : {detail}", mode.1)
            },
            Color::WHITE,
        ),
        (
            "Circuit".into(),
            crate::fai_task::TaskPreset::ALL[l.task % crate::fai_task::TaskPreset::ALL.len()]
                .label()
                .into(),
            ICE,
        ),
        (
            "MÃ©tÃ©o".into(),
            format!(
                "{} {} h, journÃ©e {}",
                MONTHS[(l.month as usize + 11) % 12],
                l.hour,
                DAYS[l.day % DAYS.len()].1
            ),
            Color::WHITE,
        ),
    ];
    for (name, present, detail) in menu_data::data_rows(std::path::Path::new(".")) {
        v.push((
            name,
            if present {
                format!("prÃ©sent ({detail})")
            } else {
                "absent : terrain d'essai ou valeurs par dÃ©faut".into()
            },
            if present { GREEN } else { ACCENT },
        ));
    }
    v.push((
        "FidÃ©litÃ©".into(),
        "Outil pÃ©dagogique non homologuÃ© (voir docs/REGISTRE-FIDELITE.md)".into(),
        ACCENT,
    ));
    v.push((
        "Commandes".into(),
        "A/D inclinaison, W/S tangage, Q/E palonnier, Espace aÃ©rofreins, L largage, C camÃ©ra, P pause, Ã‰chap menu".into(),
        SOFT,
    ));
    v
}

/// Fiche Ã  droite de l'Ã©cran : titre et lignes (Ã©tiquette en petit, valeur en grand).
fn spawn_card(
    commands: &mut Commands,
    glass_mats: &mut Assets<GlassPanelMaterial>,
    title: &str,
    rows: &[Row],
) {
    let t = text(commands, title, 15.0, ACCENT);
    commands.entity(t).insert(Node {
        margin: UiRect::bottom(px(16)),
        ..default()
    });
    let mut kids = vec![t];
    for (k, v, color) in rows {
        let key = text(commands, k.to_uppercase(), 13.0, ICE);
        let val = text(commands, v.clone(), 19.0, *color);
        let row = commands
            .spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(1),
                margin: UiRect::bottom(px(11)),
                ..default()
            })
            .add_children(&[key, val])
            .id();
        kids.push(row);
    }
    let (mat_node, _) = glass_node(glass_mats, GlassPanelMaterial::card());
    let panel = commands
        .spawn((
            Node {
                width: px(560),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(34)),
                border_radius: BorderRadius::all(px(12)),
                ..default()
            },
            mat_node,
            shadow_depth(false),
        ))
        .add_children(&kids)
        .id();
    commands
        .spawn((
            MenuContent,
            Node {
                position_type: PositionType::Absolute,
                right: px(72),
                top: px(0),
                bottom: px(0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            GlobalZIndex(0),
        ))
        .add_children(&[panel]);
}

/// Fiche des commandes : cliquer sur une ligne pour rÃ©affecter la touche correspondante.
fn spawn_controls_card(
    commands: &mut Commands,
    kb: &crate::keybinds::Keybinds,
    remap_target: Option<crate::keybinds::BindAction>,
) {
    use crate::keybinds::{BindAction, key_label};

    let mut kids = Vec::new();
    let head = text(
        commands,
        "CLAVIER (CLIQUER UNE LIGNE POUR RÃ‰AFFECTER)",
        14.0,
        ACCENT,
    );
    commands.entity(head).insert(Node {
        margin: UiRect::new(px(0), px(0), px(4), px(6)),
        ..default()
    });
    kids.push(head);

    let shown_actions: [BindAction; 18] = [
        BindAction::RollLeft,
        BindAction::RollRight,
        BindAction::PitchDown,
        BindAction::PitchUp,
        BindAction::RudderLeft,
        BindAction::RudderRight,
        BindAction::Airbrakes,
        BindAction::Release,
        BindAction::FlapsLanding,
        BindAction::FlapsSpeed,
        BindAction::Gear,
        BindAction::Dump,
        BindAction::Mast,
        BindAction::Ignition,
        BindAction::ThrottleUp,
        BindAction::ThrottleDown,
        BindAction::Camera,
        BindAction::QuickHelp,
    ];

    for a in shown_actions {
        let listening = remap_target == Some(a);
        let key_str = if listening {
            "Appuyez sur une toucheâ€¦".to_string()
        } else {
            key_label(kb.key(a)).to_string()
        };
        let k_color = if listening { ACCENT } else { Color::WHITE };
        let k = text(commands, key_str, 15.0, k_color);
        commands.entity(k).insert((
            Pickable::IGNORE,
            Node {
                width: px(230),
                ..default()
            },
        ));
        let act = text(commands, a.label(), 15.0, SOFT);
        commands.entity(act).insert(Pickable::IGNORE);
        let row_bg = if listening {
            Color::srgba(0.95, 0.62, 0.14, 0.16)
        } else {
            Color::srgba(1.0, 1.0, 1.0, 0.03)
        };
        let row = commands
            .spawn((
                UiHover::default(),
                Action::RemapKey(a),
                Node {
                    padding: UiRect::axes(px(8), px(3)),
                    margin: UiRect::bottom(px(2)),
                    border_radius: BorderRadius::all(px(5)),
                    ..default()
                },
                BackgroundColor(row_bg),
            ))
            .add_children(&[k, act])
            .id();
        kids.push(row);
    }

    let pad_head = text(
        commands,
        "MANETTE / JOYSTICK (AXES ANALOGIQUES)",
        14.0,
        ACCENT,
    );
    commands.entity(pad_head).insert(Node {
        margin: UiRect::new(px(0), px(0), px(10), px(4)),
        ..default()
    });
    kids.push(pad_head);
    for (k_txt, a_txt) in [
        (
            "Stick gauche",
            "inclinaison & tangage (zone morte + courbe expo)",
        ),
        (
            "GÃ¢chette droite / LBÂ·RB",
            "aÃ©rofreins progressifs / palonnier",
        ),
        (
            "B / Croix / YÂ·XÂ·Select",
            "larguer / volets & gaz / train, ballast, camÃ©ra",
        ),
    ] {
        let k = text(commands, k_txt, 14.0, Color::WHITE);
        commands.entity(k).insert(Node {
            width: px(230),
            ..default()
        });
        let a = text(commands, a_txt, 14.0, SOFT);
        let row = commands
            .spawn(Node {
                margin: UiRect::bottom(px(2)),
                ..default()
            })
            .add_children(&[k, a])
            .id();
        kids.push(row);
    }

    let panel = commands
        .spawn((
            Node {
                width: px(740),
                flex_direction: FlexDirection::Column,
                padding: UiRect::axes(px(28), px(18)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.05, 0.09, 0.82)),
        ))
        .add_children(&kids)
        .id();
    commands
        .spawn((
            MenuContent,
            Node {
                position_type: PositionType::Absolute,
                right: px(72),
                top: px(0),
                bottom: px(0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            GlobalZIndex(0),
        ))
        .add_children(&[panel]);
}

/// Puces des Ã©tapes (haut de l'Ã©cran) : l'Ã©tape courante en accent, les atteintes cliquables, les autres grisÃ©es.
fn spawn_step_bar(commands: &mut Commands, current: usize, reached: usize) {
    let mut chips = Vec::new();
    for (i, name) in STEPS.iter().enumerate() {
        let enabled = i <= reached;
        let action = if enabled && i != current {
            Action::Goto(Screen::of_step(i))
        } else {
            Action::Disabled
        };
        let color = if i == current {
            Color::srgb(0.05, 0.07, 0.10)
        } else if enabled {
            Color::WHITE
        } else {
            GREY.with_alpha(0.55)
        };
        let label = text(commands, format!("{}  {name}", i + 1), 15.0, color);
        commands.entity(label).insert(Pickable::IGNORE);
        let chip = commands
            .spawn((
                StepChip(i),
                UiHover::default(),
                action,
                Node {
                    padding: UiRect::axes(px(18), px(9)),
                    margin: UiRect::right(px(8)),
                    border_radius: BorderRadius::all(px(7)),
                    ..default()
                },
                BackgroundColor(if i == current {
                    ACCENT
                } else {
                    Color::srgba(1.0, 1.0, 1.0, 0.07)
                }),
            ))
            .add_children(&[label])
            .id();
        chips.push(chip);
    }
    commands
        .spawn((
            MenuContent,
            Node {
                position_type: PositionType::Absolute,
                left: px(72),
                top: px(34),
                ..default()
            },
            GlobalZIndex(1),
        ))
        .add_children(&chips);
}

fn coord_text(lat: f64, lon: f64) -> String {
    format!(
        "{:.3} {}   {:.3} {}",
        lat.abs(),
        if lat >= 0.0 { "N" } else { "S" },
        lon.abs(),
        if lon >= 0.0 { "E" } else { "O" }
    )
}

// ---------------------------------------------------------------------------------------------------------------------
// Construction de l'interface
// ---------------------------------------------------------------------------------------------------------------------

fn text(commands: &mut Commands, s: impl Into<String>, size: f32, color: Color) -> Entity {
    commands
        .spawn((Text::new(s.into()), face(size), TextColor(color)))
        .id()
}

/// Un bouton animÃ© ; renvoie son entitÃ© (Ã  ajouter Ã  la colonne).
#[allow(clippy::too_many_arguments)]
fn spawn_button(
    commands: &mut Commands,
    glass_mats: &mut Assets<GlassPanelMaterial>,
    index: usize,
    label: &str,
    hint: &str,
    action: Action,
    delay: f32,
    cascade: bool,
    accent: bool,
    height: f32,
) -> Entity {
    let enabled = action != Action::Disabled;
    let bar = commands
        .spawn((
            AccentBar,
            Pickable::IGNORE,
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                width: px(3),
                height: percent(100),
                ..default()
            },
            BackgroundColor(Color::srgba(1.0, 0.62, 0.15, 0.0)),
        ))
        .id();
    let label_e = text(
        commands,
        label.to_string(),
        if accent { 24.0 } else { 22.0 },
        Color::WHITE,
    );
    commands.entity(label_e).insert(Pickable::IGNORE);
    let hint_e = (!hint.is_empty()).then(|| {
        let e = text(commands, hint.to_string(), 14.5, ICE);
        commands.entity(e).insert(Pickable::IGNORE);
        e
    });
    let column = commands
        .spawn((
            Pickable::IGNORE,
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(2),
                ..default()
            },
        ))
        .id();
    commands.entity(column).add_child(label_e);
    if let Some(h) = hint_e {
        commands.entity(column).add_child(h);
    }
    let (mat_node, mat_handle) = glass_node(glass_mats, GlassPanelMaterial::panel(accent));
    let btn = commands
        .spawn((
            UiHover::default(),
            MenuButton(index),
            GlassHandle(mat_handle),
            action,
            ButtonAnim {
                delay,
                age: if cascade { 0.0 } else { 10.0 },
                hover: 0.0,
                label: label_e,
                hint: hint_e,
                bar,
                enabled,
                accent,
            },
            Node {
                width: percent(100),
                height: px(height),
                align_items: AlignItems::Center,
                padding: UiRect::left(px(26)),
                margin: UiRect::bottom(px(7)),
                border_radius: BorderRadius::all(px(10)),
                ..default()
            },
            mat_node,
            shadow_depth(accent),
        ))
        .id();
    commands.entity(btn).add_children(&[bar, column]);
    btn
}

/// Reconstruit l'interface quand l'Ã©tat a changÃ©.
fn rebuild(
    mut commands: Commands,
    mut state: ResMut<MenuState>,
    old: Query<Entity, (With<MenuContent>, Without<ChildOf>)>,
    _map: Res<MapImage>,
    logo_img: Res<MenuLogo>,
    mut glass_mats: ResMut<Assets<GlassPanelMaterial>>,
) {
    if !state.dirty {
        return;
    }
    state.dirty = false;
    let cascade = std::mem::take(&mut state.cascade);
    let intro = std::mem::take(&mut state.intro_delay);
    for e in &old {
        commands.entity(e).despawn();
    }

    // Colonne de gauche.
    let column = commands
        .spawn((
            MenuContent,
            Node {
                position_type: PositionType::Absolute,
                left: px(72),
                top: px(0),
                bottom: px(0),
                width: px(500),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                ..default()
            },
            GlobalZIndex(0),
        ))
        .id();
    let mut kids: Vec<Entity> = Vec::new();

    // Logo + emblÃ¨me : grand Ã  l'accueil, compact ailleurs.
    let big = state.screen == Screen::Main;
    let size = if big { 62.0 } else { 38.0 };
    let badge_px = if big { 86 } else { 44 };
    let badge = commands
        .spawn((
            ImageNode::new(logo_img.0.clone()),
            Node {
                width: px(badge_px),
                height: px(badge_px),
                margin: UiRect::right(px(if big { 18 } else { 12 })),
                ..default()
            },
        ))
        .id();
    let flight = text(
        &mut commands,
        if big { "FLIGHT" } else { "FLIGHT " },
        size,
        Color::WHITE,
    );
    let glider = text(&mut commands, "GLIDER", size, ACCENT);
    let title_stack = commands
        .spawn(Node {
            flex_direction: if big {
                FlexDirection::Column
            } else {
                FlexDirection::Row
            },
            justify_content: JustifyContent::Center,
            ..default()
        })
        .id();
    commands.entity(title_stack).add_children(&[flight, glider]);
    let logo = commands
        .spawn(Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            margin: UiRect::bottom(px(6)),
            ..default()
        })
        .id();
    commands.entity(logo).add_children(&[badge, title_stack]);
    kids.push(logo);
    let tagline = text(
        &mut commands,
        "SIMULATEUR DE VOL Ã€ VOILE  Â·  FRANCE & ALPES",
        14.5,
        ICE,
    );
    commands.entity(tagline).insert(Node {
        margin: UiRect::bottom(px(if big { 28 } else { 20 })),
        ..default()
    });
    kids.push(tagline);

    if big {
        // Carte d'Ã©tat & polaire en verre dÃ©poli en haut Ã  droite (sur Hangar 3D).
        let glider = state.loadout.glider_kind();
        let (polar_pts, best_ld, vmin_sink) = polar_preview(glider);
        let best_pt = polar_pts
            .iter()
            .max_by(|a, b| a.glide_ratio.total_cmp(&b.glide_ratio))
            .copied()
            .unwrap_or(polar_pts[1]);
        let (card_mat, _) = glass_node(&mut glass_mats, GlassPanelMaterial::card());
        let card = commands
            .spawn((
                MenuContent,
                Node {
                    position_type: PositionType::Absolute,
                    right: px(56),
                    top: px(38),
                    width: px(375),
                    padding: UiRect::all(px(18)),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(7),
                    border_radius: BorderRadius::all(px(12)),
                    ..default()
                },
                card_mat,
                shadow_depth(false),
                GlobalZIndex(0),
            ))
            .id();
        let h = text(&mut commands, "APPAREIL & Ã‰TAT SIMULATEUR", 13.0, ACCENT);
        let g_line = text(&mut commands, glider.label(), 15.0, Color::WHITE);
        let p_line = text(
            &mut commands,
            format!(
                "Finesse {best_ld:.0}:1 Ã  {:.0} km/h Â· Vz min {vmin_sink:.2} m/s",
                best_pt.speed_kmh
            ),
            13.5,
            GREEN,
        );
        let q_line = text(
            &mut commands,
            format!(
                "Rendu : {} Â· AA {} Â· {}",
                state.settings.quality.name(),
                state.settings.aa.name(),
                state.keybinds.preset.display()
            ),
            13.5,
            ICE,
        );
        let k_line = text(
            &mut commands,
            "Souris : orbiter Â· Molette : zoom Â· 1-5 Vues Â· M Carte",
            12.5,
            GREY,
        );
        commands
            .entity(card)
            .add_children(&[h, g_line, p_line, q_line, k_line]);
    }

    match state.screen {
        Screen::Main => {
            for (i, (label, hint, action)) in main_entries().into_iter().enumerate() {
                kids.push(spawn_button(
                    &mut commands,
                    &mut glass_mats,
                    i,
                    label,
                    hint,
                    action,
                    intro + 0.10 + 0.07 * i as f32,
                    cascade,
                    i == 0,
                    64.0,
                ));
            }
        }
        Screen::Settings => {
            let title = text(&mut commands, "RÃ‰GLAGES GRAPHIQUES", 20.0, ACCENT);
            commands.entity(title).insert(Node {
                margin: UiRect::bottom(px(10)),
                ..default()
            });
            kids.push(title);
            for (i, (label, hint, action)) in
                settings_entries(&state.settings, &state.window, state.audio)
                    .into_iter()
                    .enumerate()
            {
                kids.push(spawn_button(
                    &mut commands,
                    &mut glass_mats,
                    i,
                    &label,
                    hint,
                    action,
                    0.05 + 0.06 * i as f32,
                    cascade,
                    false,
                    60.0,
                ));
            }
            let note = text(
                &mut commands,
                "EnregistrÃ© dans config/graphismes.txt",
                14.0,
                GREY,
            );
            commands.entity(note).insert(Node {
                margin: UiRect::top(px(10)),
                ..default()
            });
            kids.push(note);
        }
        Screen::Controls => {
            let title = text(&mut commands, "COMMANDES & AXES", 20.0, ACCENT);
            commands.entity(title).insert(Node {
                margin: UiRect::bottom(px(10)),
                ..default()
            });
            kids.push(title);
            for (idx, (label, sub, act)) in
                controls_entries(&state.keybinds).into_iter().enumerate()
            {
                kids.push(spawn_button(
                    &mut commands,
                    &mut glass_mats,
                    idx,
                    &label,
                    &sub,
                    act,
                    intro + 0.04 * idx as f32,
                    cascade,
                    false,
                    56.0,
                ));
            }
            let note = text(
                &mut commands,
                if state.remap_target.is_some() {
                    "Appuyez sur une touche pour rÃ©affecter (Ã‰chap pour annuler)."
                } else {
                    "Profil sauvegardÃ© automatiquement dans config/commandes.txt."
                },
                13.5,
                if state.remap_target.is_some() {
                    ACCENT
                } else {
                    GREY
                },
            );
            commands.entity(note).insert(Node {
                margin: UiRect::top(px(10)),
                max_width: px(460),
                ..default()
            });
            kids.push(note);
        }
        Screen::Zone | Screen::Vol | Screen::Meteo | Screen::Briefing => {
            if state.screen == Screen::Zone {
                let site = state.site().clone();
                let altitude = fg_avionique::terrains::terrain(&site.ident)
                    .and_then(|terrain| terrain.altitude_ft.zip(terrain.altitude_m()))
                    .map_or_else(
                        || "Altitude inconnue".to_owned(),
                        |(ft, m)| format!("Altitude AD {ft} ft ({m:.0} m)"),
                    );
                let head = text(
                    &mut commands,
                    format!(
                        "GLOBE FRANCE 3D Â· {}",
                        site.region().label().to_uppercase()
                    ),
                    14.0,
                    ACCENT,
                );
                let name = text(&mut commands, site.short_name(), 32.0, Color::WHITE);
                let ident = text(
                    &mut commands,
                    format!(
                        "{}  Â·  {}  Â·  {altitude}",
                        site.ident,
                        coord_text(site.lat, site.lon)
                    ),
                    15.0,
                    ICE,
                );
                let meteo_preview = text(
                    &mut commands,
                    format!(
                        "AperÃ§u piste & mÃ©tÃ©o : {} {:.0} h Â· JournÃ©e {} Â· OrientÃ©e face au vent",
                        MONTHS[(state.loadout.month.saturating_sub(1) as usize).min(11)],
                        state.loadout.hour,
                        state.loadout.day_class().name().to_lowercase(),
                    ),
                    13.5,
                    GREY,
                );
                let (msg, color) = if site.ident == "LFHJ" && state.data_present {
                    (
                        "DonnÃ©es IGN locales : relief, photos 0,5 m, bÃ¢ti, forÃªts",
                        GREEN,
                    )
                } else if crate::ign_stream::is_cached(&site.ident) {
                    (
                        "Cache IGN local prÃªt : relief + photos aÃ©riennes (32Ã—32 km)",
                        GREEN,
                    )
                } else {
                    (
                        "Streaming IGN direct (30-40 Mo/s) + cache disque au dÃ©collage",
                        ICE,
                    )
                };
                let status = text(&mut commands, msg, 14.0, color);
                commands.entity(status).insert(Node {
                    margin: UiRect::bottom(px(10)),
                    ..default()
                });

                // Filtres par rÃ©gion franÃ§aise.
                let regions_row = commands
                    .spawn(Node {
                        flex_direction: FlexDirection::Row,
                        flex_wrap: FlexWrap::Wrap,
                        column_gap: px(6),
                        row_gap: px(6),
                        margin: UiRect::bottom(px(14)),
                        ..default()
                    })
                    .id();
                for &reg in crate::menu_map::Region::FILTERS.iter() {
                    let active = state.region_filter == reg;
                    let pill = commands
                        .spawn((
                            UiHover::default(),
                            Action::FilterRegion(reg),
                            Node {
                                padding: UiRect::axes(px(10), px(5)),
                                border: UiRect::all(px(1)),
                                border_radius: BorderRadius::all(px(6)),
                                ..default()
                            },
                            BackgroundColor(if active {
                                Color::srgba(0.95, 0.58, 0.16, 0.25)
                            } else {
                                Color::srgba(0.08, 0.12, 0.18, 0.72)
                            }),
                            BorderColor::all(if active {
                                ACCENT
                            } else {
                                Color::srgba(0.55, 0.72, 0.90, 0.25)
                            }),
                        ))
                        .id();
                    let lbl = text(
                        &mut commands,
                        reg.short(),
                        13.0,
                        if active { Color::WHITE } else { ICE },
                    );
                    commands.entity(lbl).insert(Pickable::IGNORE);
                    commands.entity(pill).add_child(lbl);
                    commands.entity(regions_row).add_child(pill);
                }

                let navigation = text(
                    &mut commands,
                    "Ne pas utiliser pour la navigation rÃ©elle",
                    12.0,
                    GREY,
                );
                kids.extend([
                    head,
                    name,
                    ident,
                    navigation,
                    meteo_preview,
                    status,
                    regions_row,
                ]);
            } else {
                let title = match state.screen {
                    Screen::Vol => "VOTRE VOL",
                    Screen::Meteo => "MÃ‰TÃ‰O ET HEURE",
                    _ => "BRIEFING",
                };
                let head = text(&mut commands, title, 20.0, ACCENT);
                commands.entity(head).insert(Node {
                    margin: UiRect::bottom(px(12)),
                    ..default()
                });
                kids.push(head);
            }
            for (i, (label, hint, action, accent)) in step_entries(&state).into_iter().enumerate() {
                kids.push(spawn_button(
                    &mut commands,
                    &mut glass_mats,
                    i,
                    &label,
                    &hint,
                    action,
                    intro + 0.04 + 0.05 * i as f32,
                    cascade,
                    accent,
                    if accent { 62.0 } else { 48.0 },
                ));
            }
        }
    }
    commands.entity(column).add_children(&kids);

    // Pied de page : version, honnÃªtetÃ© sur l'Ã©tat du produit.
    let foot = text(
        &mut commands,
        format!(
            "v{}  Â·  modÃ¨le de vol provisoire  Â·  donnÃ©es IGN : {}",
            env!("CARGO_PKG_VERSION"),
            if state.data_present {
                "prÃ©sentes"
            } else {
                "absentes"
            }
        ),
        14.0,
        GREY,
    );
    commands.entity(foot).insert((
        MenuContent,
        Node {
            position_type: PositionType::Absolute,
            left: px(72),
            bottom: px(26),
            ..default()
        },
        GlobalZIndex(0),
    ));
    if !state.status.is_empty() {
        let msg = text(&mut commands, state.status.clone(), 15.0, ACCENT);
        commands.entity(msg).insert((
            MenuContent,
            Node {
                position_type: PositionType::Absolute,
                left: px(72),
                bottom: px(52),
                ..default()
            },
            GlobalZIndex(0),
        ));
    }

    // Puces des Ã©tapes en haut, fiche Ã  droite pour le vol, la mÃ©tÃ©o et le briefing.
    if let Some(step) = state.screen.step() {
        spawn_step_bar(&mut commands, step, state.reached);
    }
    if state.screen == Screen::Controls {
        spawn_controls_card(&mut commands, &state.keybinds, state.remap_target);
    }
    match state.screen {
        Screen::Vol => spawn_card(
            &mut commands,
            &mut glass_mats,
            "VOTRE PLANEUR ET VOTRE VOL",
            &vol_rows(&state),
        ),
        Screen::Meteo => spawn_card(
            &mut commands,
            &mut glass_mats,
            "CONDITIONS MÃ‰TÃ‰O DU SITE",
            &meteo_rows(&state),
        ),
        Screen::Briefing => spawn_card(
            &mut commands,
            &mut glass_mats,
            "AVANT DE DÃ‰COLLER",
            &briefing_rows(&state),
        ),
        _ => {}
    }

    // Marqueurs d'aÃ©rodromes projetÃ©s en temps rÃ©el sur le Globe 3D France.
    if state.screen == Screen::Zone {
        let overlay = commands
            .spawn((
                MenuContent,
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0),
                    top: px(0),
                    width: percent(100),
                    height: percent(100),
                    ..default()
                },
                GlobalZIndex(1),
            ))
            .id();
        let mut markers = Vec::new();
        for (i, s) in state.sites.iter().enumerate() {
            let selected = i == state.site;
            if state.region_filter != crate::menu_map::Region::Toutes
                && s.region() != state.region_filter
                && !selected
            {
                continue;
            }
            let cached =
                (s.ident == "LFHJ" && state.data_present) || crate::ign_stream::is_cached(&s.ident);
            let size = if selected { 20.0 } else { 12.0 };
            let (col, border) = if selected {
                (ACCENT, Color::WHITE)
            } else if cached {
                (GREEN, Color::WHITE)
            } else {
                (Color::srgb(0.28, 0.62, 0.90), ICE)
            };
            let label = if selected {
                let pill = commands
                    .spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: px(size + 8.0),
                            top: px(-8),
                            padding: UiRect::axes(px(8), px(3)),
                            border: UiRect::all(px(1)),
                            border_radius: BorderRadius::all(px(5)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.04, 0.07, 0.12, 0.92)),
                        BorderColor::all(ACCENT),
                        GlobalZIndex(3),
                    ))
                    .id();
                let t = text(&mut commands, s.short_name(), 16.0, Color::WHITE);
                commands
                    .entity(t)
                    .insert(TextLayout::new(Justify::Left, LineBreak::NoWrap));
                commands.entity(pill).add_child(t);
                pill
            } else {
                let t = text(
                    &mut commands,
                    s.ident.clone(),
                    11.0,
                    Color::srgb(0.82, 0.90, 0.98),
                );
                commands.entity(t).insert((
                    TextLayout::new(Justify::Left, LineBreak::NoWrap),
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(size + 5.0),
                        top: px(-3),
                        ..default()
                    },
                ));
                t
            };
            commands.entity(label).insert(Pickable::IGNORE);
            let marker = commands
                .spawn((
                    MapMarker(i),
                    UiHover::default(),
                    Action::SelectSite(i),
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(-200),
                        top: px(-200),
                        width: px(size),
                        height: px(size),
                        border: UiRect::all(px(2)),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    UiTransform::from_translation(Val2::percent(-50.0, -50.0)),
                    BackgroundColor(col),
                    BorderColor::all(border),
                ))
                .id();
            commands.entity(marker).add_child(label);
            markers.push(marker);
        }
        let hint = text(
            &mut commands,
            "Globe 3D France Â· Cliquer-glisser pour pivoter Â· Molette pour zoomer",
            13.0,
            Color::srgba(0.70, 0.84, 0.96, 0.85),
        );
        commands.entity(hint).insert(Node {
            position_type: PositionType::Absolute,
            right: px(28),
            bottom: px(24),
            ..default()
        });
        commands.entity(overlay).add_children(&markers);
        commands.entity(overlay).add_child(hint);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Actions et clavier
// ---------------------------------------------------------------------------------------------------------------------

/// Demande le vol : `start_flight` enregistre les rÃ©glages et passe Ã  l'Ã©cran de chargement (mÃªme fenÃªtre, mÃªme processus).
fn launch(state: &mut MenuState, mut args: Args) {
    args.lancement.graphismes = Some(state.settings.clone());
    state.launch = Some(args);
}

/// Applique une action ; met Ã  jour `dirty` et `cascade` de l'Ã©tat.
fn apply(state: &mut MenuState, action: &Action) {
    // Par dÃ©faut un simple choix reconstruit l'interface sans rejouer la cascade.
    let mut changed = true;
    match action {
        Action::Play => {
            state.screen = Screen::Zone;
            state.reached = 0;
            state.selected = 0;
            state.cascade = true;
        }
        Action::Goto(to) => {
            if let Some(step) = to.step() {
                state.reached = state.reached.max(step);
            }
            state.screen = *to;
            state.selected = 0;
            state.cascade = true;
        }
        Action::Quick(q) => {
            let args = quick_args(*q, state.data_present, state.cycle_express_complet);
            launch(state, args);
        }
        Action::Settings => {
            state.screen = Screen::Settings;
            state.selected = 0;
            state.cascade = true;
        }
        Action::Back => {
            if state.screen == Screen::Settings {
                state.settings.save();
            }
            state.screen = state.screen.previous();
            state.selected = 0;
            state.cascade = true;
        }
        Action::CycleMode => state.loadout.mode = (state.loadout.mode + 1) % MODES.len(),
        Action::CycleTraining => {
            state.loadout.training = (state.loadout.training + 1) % TRAININGS.len()
        }
        Action::ToggleGround => state.loadout.ground = !state.loadout.ground,
        Action::CycleQuality => state.settings = GfxSettings::preset(state.settings.quality.next()),
        Action::CycleAa => state.settings.aa = state.settings.aa.next(),
        Action::ToggleSharpen => state.settings.sharpen = !state.settings.sharpen,
        Action::CycleMicro => state.settings.micro = next_in(&MICRO_STEPS, state.settings.micro),
        Action::CycleTrees => {
            state.settings.tree_radius = next_in(&TREE_STEPS, state.settings.tree_radius)
        }
        Action::ToggleFullscreen => {
            state.window = state.window.cycle_mode();
            state.window.save();
        }
        Action::CycleResolution => {
            state.window = state.window.next_resolution();
            state.window.save();
        }
        Action::ToggleClouds => {
            state.settings.volumetric_clouds = !state.settings.volumetric_clouds
        }
        Action::CycleVolume => {
            state.audio = state.audio.next();
            state.audio.save();
        }
        Action::CycleVarioVol => {
            state.audio = state.audio.next_vario();
            state.audio.save();
        }
        Action::CycleWindVol => {
            state.audio = state.audio.next_wind();
            state.audio.save();
        }
        Action::CycleCableVol => {
            state.audio = state.audio.next_cable();
            state.audio.save();
        }
        Action::CycleKeyPreset => {
            let next = state.keybinds.preset.next_standard();
            state.keybinds.set_preset(next);
            state.remap_target = None;
        }
        Action::CycleDeadzone => {
            let steps = [0.00_f32, 0.06, 0.12, 0.18];
            let i = steps
                .iter()
                .position(|&x| (x - state.keybinds.axis.deadzone).abs() < 0.02)
                .unwrap_or(1);
            state.keybinds.axis.deadzone = steps[(i + 1) % steps.len()];
            state.keybinds.save();
        }
        Action::CycleExpo => {
            let steps = [0.00_f32, 0.35, 0.60];
            let i = steps
                .iter()
                .position(|&x| (x - state.keybinds.axis.expo).abs() < 0.05)
                .unwrap_or(1);
            state.keybinds.axis.expo = steps[(i + 1) % steps.len()];
            state.keybinds.save();
        }
        Action::ToggleInvertPitch => {
            state.keybinds.axis.invert_pitch = !state.keybinds.axis.invert_pitch;
            state.keybinds.save();
        }
        Action::ToggleInvertRudder => {
            state.keybinds.axis.invert_rudder = !state.keybinds.axis.invert_rudder;
            state.keybinds.save();
        }
        Action::RemapKey(a) => {
            state.remap_target = if state.remap_target == Some(*a) {
                None
            } else {
                Some(*a)
            };
        }
        Action::SelectSite(i) => {
            state.site = (*i).min(state.sites.len() - 1);
        }
        Action::FilterRegion(reg) => {
            state.region_filter = *reg;
            if *reg != crate::menu_map::Region::Toutes
                && state.site().region() != *reg
                && let Some(pos) = state.sites.iter().position(|s| s.region() == *reg)
            {
                state.site = pos;
            }
        }
        Action::DownloadRegionPack => {
            let list: Vec<(String, f64, f64)> = state
                .sites
                .iter()
                .filter(|s| {
                    state.region_filter == crate::menu_map::Region::Toutes
                        || s.region() == state.region_filter
                })
                .map(|s| (s.ident.clone(), s.lat, s.lon))
                .collect();
            if !list.is_empty() {
                crate::ign_stream::start_region_pack(list, state.pack_progress.clone());
                state.status = format!(
                    "TÃ©lÃ©chargement pack {} lancÃ© en arriÃ¨re-planâ€¦",
                    state.region_filter.label()
                );
            }
        }
        Action::CycleTug => state.loadout.tug = (state.loadout.tug + 1) % TUGS.len(),
        Action::CycleMonth => state.loadout.month = state.loadout.month % 12 + 1,
        Action::CycleHour => state.loadout.next_hour(),
        Action::PrevHour => state.loadout.prev_hour(),
        Action::PrevMonth => state.loadout.month = (state.loadout.month + 10) % 12 + 1,
        Action::CycleDay => state.loadout.day = (state.loadout.day + 1) % DAYS.len(),
        Action::ToggleAssist => state.loadout.assist = !state.loadout.assist,
        Action::CycleTask => {
            state.loadout.task = (state.loadout.task + 1) % crate::fai_task::TaskPreset::ALL.len();
        }
        Action::CycleGlider => {
            state.loadout.glider =
                (state.loadout.glider + 1) % crate::menu_data::GliderKind::ALL.len();
        }
        Action::CycleLivery => {
            state.loadout.livery =
                (state.loadout.livery + 1) % crate::menu_data::GliderLivery::ALL.len();
        }
        Action::CycleBallast => {
            state.loadout.ballast_idx =
                (state.loadout.ballast_idx + 1) % crate::menu_data::BALLAST_OPTIONS_KG.len();
        }
        Action::ToggleLiveWeather => {
            state.loadout.live_weather = !state.loadout.live_weather;
        }
        Action::Takeoff => {
            if let Err(msg) = state.loadout.validated_training_allowed() {
                eprintln!("NG-03 : {msg}");
                changed = false;
            } else {
                let site = state.site().clone();
                let use_lyon = site.ident == "LFHJ" && state.data_present;
                let mut options = state.loadout.args(use_lyon);
                if !use_lyon {
                    options.extend([
                        "--zone-ign".into(),
                        site.ident.clone(),
                        format!("{:.5}", site.lat),
                        format!("{:.5}", site.lon),
                    ]);
                }
                launch(state, cli::parse_args_from(options));
            }
        }
        Action::Quit => state.quit = true,
        Action::Disabled => changed = false,
    }
    if changed {
        state.dirty = true;
    }
}

fn on_ui_over(
    mut ev: On<PointerOver>,
    mut q: Query<(&mut UiHover, Option<&MenuButton>)>,
    mut state: Option<ResMut<MenuState>>,
) {
    if let Ok((mut h, button)) = q.get_mut(ev.entity) {
        h.0 = true;
        if let (Some(b), Some(st)) = (button, state.as_deref_mut())
            && st.selected != b.0
        {
            st.selected = b.0;
        }
        ev.propagate(false);
    }
}

fn on_ui_out(mut ev: On<PointerOut>, mut q: Query<&mut UiHover>) {
    if let Ok(mut h) = q.get_mut(ev.entity) {
        h.0 = false;
        ev.propagate(false);
    }
}

fn on_ui_click(
    mut ev: On<PointerClick>,
    q: Query<&Action>,
    state: Option<ResMut<MenuState>>,
    globe: Option<ResMut<crate::globe_3d::GlobeView>>,
) {
    let Ok(a) = q.get(ev.entity) else {
        return;
    };
    let a = a.clone();
    ev.propagate(false);
    let Some(mut state) = state else {
        return;
    };
    apply(&mut state, &a);
    if matches!(a, Action::SelectSite(_) | Action::FilterRegion(_))
        && let Some(mut globe) = globe
    {
        let s = state.site();
        globe.focus_on(s.lat, s.lon);
    }
}

fn controls_entries(kb: &crate::keybinds::Keybinds) -> Vec<(String, String, Action)> {
    vec![
        (
            format!("Disposition : {}", kb.preset.display()),
            "Clavier franÃ§ais AZERTY ou QWERTY".into(),
            Action::CycleKeyPreset,
        ),
        (
            format!("Zone morte stick : {:.0} %", kb.axis.deadzone * 100.0),
            "Filtre le jeu au centre du stick".into(),
            Action::CycleDeadzone,
        ),
        (
            format!("Courbe expo : {:.0} %", kb.axis.expo * 100.0),
            "Douceur au neutre, plein dÃ©battement aux bouts".into(),
            Action::CycleExpo,
        ),
        (
            format!(
                "Inverser tangage : {}",
                if kb.axis.invert_pitch { "Oui" } else { "Non" }
            ),
            "Pour manche ou manette inversÃ©e".into(),
            Action::ToggleInvertPitch,
        ),
        (
            format!(
                "Inverser palonnier : {}",
                if kb.axis.invert_rudder { "Oui" } else { "Non" }
            ),
            "".into(),
            Action::ToggleInvertRudder,
        ),
        ("RETOUR".into(), "".into(), Action::Back),
    ]
}

fn sync_keybinds(state: Res<MenuState>, mut kb: ResMut<crate::keybinds::Keybinds>) {
    if state.is_changed() && *kb != state.keybinds {
        *kb = state.keybinds.clone();
    }
}

/// Actions de la colonne de gauche de l'Ã©cran courant, dans l'ordre d'affichage.
fn current_actions(state: &MenuState) -> Vec<Action> {
    match state.screen {
        Screen::Main => main_entries().into_iter().map(|e| e.2).collect(),
        Screen::Settings => settings_entries(&state.settings, &state.window, state.audio)
            .into_iter()
            .map(|e| e.2)
            .collect(),
        Screen::Controls => controls_entries(&state.keybinds)
            .into_iter()
            .map(|e| e.2)
            .collect(),
        _ => step_entries(state).into_iter().map(|e| e.2).collect(),
    }
}

fn keyboard(keys: Res<ButtonInput<KeyCode>>, pads: Query<&Gamepad>, mut state: ResMut<MenuState>) {
    if let Some(target) = state.remap_target {
        if keys.just_pressed(KeyCode::Escape) {
            state.remap_target = None;
            state.dirty = true;
            return;
        }
        if let Some(&k) = keys
            .get_just_pressed()
            .find(|&&k| crate::keybinds::serialize_key(k).is_some())
        {
            state.keybinds.set_key(target, k);
            state.remap_target = None;
            state.dirty = true;
        }
        return;
    }
    let actions = current_actions(&state);
    let n = actions.len();
    let pad = |b: GamepadButton| pads.iter().any(|g| g.just_pressed(b));
    state.selected = state.selected.min(n.saturating_sub(1));
    if keys.just_pressed(KeyCode::ArrowDown) || pad(GamepadButton::DPadDown) {
        state.selected = (state.selected + 1) % n;
    }
    if keys.just_pressed(KeyCode::ArrowUp) || pad(GamepadButton::DPadUp) {
        state.selected = (state.selected + n - 1) % n;
    }
    if state.screen == Screen::Zone {
        let m = state.sites.len();
        if keys.just_pressed(KeyCode::ArrowRight) || pad(GamepadButton::DPadRight) {
            state.site = (state.site + 1) % m;
            state.dirty = true;
        }
        if keys.just_pressed(KeyCode::ArrowLeft) || pad(GamepadButton::DPadLeft) {
            state.site = (state.site + m - 1) % m;
            state.dirty = true;
        }
    }
    // FlÃ¨ches gauche et droite sur un rÃ©glage : valeur prÃ©cÃ©dente ou suivante.
    if !matches!(state.screen, Screen::Zone | Screen::Main) {
        let left = keys.just_pressed(KeyCode::ArrowLeft) || pad(GamepadButton::DPadLeft);
        let right = keys.just_pressed(KeyCode::ArrowRight) || pad(GamepadButton::DPadRight);
        let current = actions[state.selected].clone();
        let is_setting = matches!(
            current,
            Action::CycleMode
                | Action::CycleTug
                | Action::CycleTraining
                | Action::ToggleGround
                | Action::ToggleAssist
                | Action::CycleMonth
                | Action::CycleHour
                | Action::CycleDay
                | Action::CycleQuality
                | Action::CycleAa
                | Action::ToggleSharpen
                | Action::CycleMicro
                | Action::CycleTrees
                | Action::CycleVolume
                | Action::CycleVarioVol
                | Action::CycleWindVol
                | Action::CycleCableVol
                | Action::CycleResolution
                | Action::CycleKeyPreset
                | Action::CycleDeadzone
                | Action::CycleExpo
                | Action::ToggleInvertPitch
                | Action::ToggleInvertRudder
                | Action::ToggleClouds
                | Action::ToggleFullscreen
        );
        if is_setting && (left || right) {
            let a = match (&current, left) {
                (Action::CycleMonth, true) => Action::PrevMonth,
                (Action::CycleHour, true) => Action::PrevHour,
                _ => current,
            };
            apply(&mut state, &a);
            return;
        }
    }
    if keys.just_pressed(KeyCode::Escape) || pad(GamepadButton::East) {
        if state.screen == Screen::Main {
            state.quit = keys.just_pressed(KeyCode::Escape);
            return;
        }
        apply(&mut state, &Action::Back);
        return;
    }
    if keys.just_pressed(KeyCode::Enter)
        || keys.just_pressed(KeyCode::NumpadEnter)
        || pad(GamepadButton::South)
    {
        let a = actions[state.selected].clone();
        apply(&mut state, &a);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Animations
// ---------------------------------------------------------------------------------------------------------------------

fn ease_out(x: f32) -> f32 {
    1.0 - (1.0 - x.clamp(0.0, 1.0)).powi(3)
}

fn animate_buttons(
    time: Res<Time>,
    state: Res<MenuState>,
    mut glass_mats: ResMut<Assets<GlassPanelMaterial>>,
    mut buttons: Query<(
        &MenuButton,
        &UiHover,
        &GlassHandle,
        &mut ButtonAnim,
        &mut UiTransform,
    )>,
    mut texts: Query<&mut TextColor>,
    mut bars: Query<(&mut Node, &mut BackgroundColor), With<AccentBar>>,
) {
    if matches!(state.screen, Screen::Zone) {
        return;
    }
    let dt = time.delta_secs();
    let t = time.elapsed_secs();
    let beat = 0.5 + 0.5 * (t * 2.6).sin();
    for (idx, hover, glass, mut a, mut tr) in &mut buttons {
        a.age += dt;
        let appear = ease_out((a.age - a.delay) / 0.45);
        let prev_hover = a.hover;
        let prev_appear = ease_out((a.age - dt - a.delay) / 0.45);
        let target = if a.enabled && (hover.0 || state.selected == idx.0) {
            1.0
        } else {
            0.0
        };
        a.hover += (target - a.hover) * (dt * 28.0).min(1.0);
        if (target - a.hover).abs() < 0.002 {
            a.hover = target;
        }
        if !a.accent && appear >= 1.0 && prev_appear >= 1.0 && (a.hover - prev_hover).abs() < 1e-4 {
            continue;
        }
        let alpha = appear * if a.enabled { 1.0 } else { 0.42 };
        tr.translation = Val2::px(-(1.0 - appear) * 70.0 + a.hover * 12.0, 0.0);
        let h = a.hover;
        if let Some(mut mat) = glass_mats.get_mut(&glass.0) {
            mat.state = Vec4::new(
                h,
                t,
                if a.accent { 1.0 } else { 0.0 },
                if a.accent { 0.35 + 0.65 * beat } else { 0.0 },
            );
            mat.tint.alpha = alpha * if a.accent { 0.88 } else { 0.72 + 0.16 * h };
        }
        if let Ok(mut c) = texts.get_mut(a.label) {
            let base = if a.accent {
                [0.05, 0.07, 0.10]
            } else {
                [
                    TEXT_DIM[0] + (1.0 - TEXT_DIM[0]) * h,
                    TEXT_DIM[1] + (1.0 - TEXT_DIM[1]) * h,
                    TEXT_DIM[2] + (1.0 - TEXT_DIM[2]) * h,
                ]
            };
            *c = TextColor(Color::srgba(base[0], base[1], base[2], alpha));
        }
        if let Some(hint) = a.hint
            && let Ok(mut c) = texts.get_mut(hint)
        {
            *c = TextColor(if a.accent {
                Color::srgba(0.05, 0.07, 0.10, alpha * (0.62 + 0.2 * h))
            } else {
                Color::srgba(0.62, 0.90, 1.0, alpha * (0.55 + 0.45 * h))
            });
        }
        if let Ok((mut node, mut bar)) = bars.get_mut(a.bar) {
            node.width = px(3.0 + 7.0 * h);
            *bar = BackgroundColor(Color::srgba(
                1.0,
                0.62,
                0.15,
                if a.accent {
                    0.0
                } else {
                    alpha * (0.35 + 0.65 * h)
                },
            ));
        }
    }
}

/// RepÃ¨res de la carte : couleur selon le survol et l'aÃ©rodrome choisi, battement du site choisi.
fn animate_markers(
    time: Res<Time>,
    state: Res<MenuState>,
    mut markers: Query<(&MapMarker, &UiHover, &mut UiTransform, &mut BackgroundColor)>,
) {
    let t = time.elapsed_secs();
    for (m, inter, mut tr, mut bg) in &mut markers {
        let s = &state.sites[m.0.min(state.sites.len() - 1)];
        let hovered = inter.0;
        let selected = m.0 == state.site;
        let pulse = if selected {
            1.0 + 0.16 * (t * 3.2).sin()
        } else {
            1.0
        };
        tr.scale = Vec2::splat(pulse * if hovered { 1.35 } else { 1.0 });
        *bg = BackgroundColor(if s.playable() {
            if hovered {
                Color::srgb(1.0, 0.78, 0.35)
            } else {
                ACCENT
            }
        } else if hovered || selected {
            Color::srgb(0.55, 0.80, 0.95)
        } else {
            Color::srgb(0.30, 0.50, 0.66)
        });
    }
}

/// Puces d'Ã©tapes : un peu plus claires au survol quand elles sont cliquables.
fn animate_chips(
    mut chips: Query<(&StepChip, &UiHover, &Action, &mut BackgroundColor)>,
    state: Res<MenuState>,
) {
    for (chip, inter, action, mut bg) in &mut chips {
        if state.screen.step() == Some(chip.0) {
            continue;
        }
        let hot = inter.0 && *action != Action::Disabled;
        *bg = BackgroundColor(Color::srgba(1.0, 1.0, 1.0, if hot { 0.20 } else { 0.07 }));
    }
}

/// Rideau de l'ouverture : noir, puis fondu de 1,4 s aprÃ¨s un court silence.
fn curtain_tick(
    mut commands: Commands,
    time: Res<Time>,
    mut curtains: Query<(Entity, &mut Curtain, &mut BackgroundColor)>,
) {
    for (e, mut c, mut bg) in &mut curtains {
        c.0 += time.delta_secs();
        let k = smoothstep((c.0 - 0.25) / 1.4);
        *bg = BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 1.0 - k));
        if k >= 1.0 {
            commands.entity(e).despawn();
        }
    }
}

/// L'interface est dessinÃ©e pour une fenÃªtre de 900 px de haut ; on l'Ã©chelonne pour les autres tailles.
fn fit_ui_scale(window: Query<&Window, With<PrimaryWindow>>, mut scale: ResMut<UiScale>) {
    if let Ok(w) = window.single() {
        let s = (w.height() / 900.0).clamp(0.55, 2.0);
        if (scale.0 - s).abs() > 1e-3 {
            scale.0 = s;
        }
    }
}

/// La fenÃªtre du menu suit le rÃ©glage Â« plein Ã©cran Â».
fn sync_window_mode(state: Res<MenuState>, mut windows: Query<&mut Window, With<PrimaryWindow>>) {
    use bevy::window::{MonitorSelection, WindowMode};
    if !state.is_changed() {
        return;
    }
    if let Ok(mut w) = windows.single_mut() {
        let want = if state.window.fullscreen {
            WindowMode::BorderlessFullscreen(MonitorSelection::Current)
        } else {
            WindowMode::Windowed
        };
        if w.mode != want {
            w.mode = want;
        }
        w.decorations = !state.window.borderless;
        if !state.window.fullscreen
            && let Some((rw, rh)) = state.window.resolution
        {
            w.resolution.set(rw as f32, rh as f32);
        }
    }
}

fn smoothstep(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// EnchaÃ®ne les scÃ¨nes : fondu, lent travelling (zoom et dÃ©rive), lÃ©gende, assombrissement selon l'Ã©cran.
#[allow(clippy::too_many_arguments)]
fn cinema_tick(
    time: Res<Time>,
    state: Res<MenuState>,
    mut cin: ResMut<Cinema>,
    images: Res<Assets<Image>>,
    window: Query<&Window, With<PrimaryWindow>>,
    mut layers: Query<(&CinemaLayer, &mut ImageNode, &mut UiTransform)>,
    mut dim: Query<&mut BackgroundColor, With<DimOverlay>>,
    mut title: Query<(&mut Text, &mut TextColor), (With<CaptionTitle>, Without<CaptionSub>)>,
    mut sub: Query<(&mut Text, &mut TextColor), (With<CaptionSub>, Without<CaptionTitle>)>,
) {
    if matches!(state.screen, Screen::Main | Screen::Zone | Screen::Vol) {
        return;
    }
    let dt = time.delta_secs();
    cin.t += dt;
    let n = cin.scenes.len();
    let k = (cin.t / SCENE_SECS) as usize;
    let local = cin.t - k as f32 * SCENE_SECS;
    let fade = smoothstep((local - (SCENE_SECS - FADE_SECS)) / FADE_SECS);
    let (win_w, win_h) = window
        .single()
        .map(|w| (w.width(), w.height()))
        .unwrap_or((1600.0, 900.0));
    let aspect = win_w / win_h.max(1.0);

    for (layer, mut img, mut tr) in &mut layers {
        // La couche 0 montre la scÃ¨ne courante, la couche 1 la suivante qui apparaÃ®t en fondu.
        let scene = (k + layer.0) % n;
        let local_t = if layer.0 == 0 { local } else { 0.0 };
        if img.image != cin.scenes[scene] {
            img.image = cin.scenes[scene].clone();
        }
        img.color = Color::srgba(1.0, 1.0, 1.0, if layer.0 == 0 { 1.0 } else { fade });
        // Rognage Â« couvrir Â» : l'image remplit la fenÃªtre sans dÃ©formation.
        if let Some(im) = images.get(&cin.scenes[scene]) {
            let (iw, ih) = (im.width() as f32, im.height() as f32);
            img.rect = Some(if iw / ih > aspect {
                let w = ih * aspect;
                Rect::new((iw - w) * 0.5, 0.0, (iw + w) * 0.5, ih)
            } else {
                let h = iw / aspect;
                Rect::new(0.0, (ih - h) * 0.5, iw, (ih + h) * 0.5)
            });
        }
        // Travelling : zoom lent et dÃ©rive propre Ã  chaque scÃ¨ne.
        let u = local_t / SCENE_SECS;
        let dir = [
            Vec2::new(-1.0, 0.0),
            Vec2::new(1.0, 0.2),
            Vec2::new(0.0, -1.0),
            Vec2::new(-1.0, 0.5),
            Vec2::new(1.0, -0.4),
        ][scene % 5];
        tr.scale = Vec2::splat(1.05 + 0.13 * u);
        tr.translation = Val2::px(
            dir.x * 0.03 * win_w * (u - 0.5),
            dir.y * 0.03 * win_h * (u - 0.5),
        );
    }

    // LÃ©gende : apparaÃ®t puis s'efface avec la scÃ¨ne (masquÃ©e sur la carte).
    let visible = if matches!(state.screen, Screen::Main | Screen::Settings) {
        1.0
    } else {
        0.0
    };
    let a = ease_out(local) * (1.0 - fade) * visible;
    let (_, t_txt, s_txt) = SCENES[k % n];
    if let Ok((mut t, mut c)) = title.single_mut() {
        if t.0 != t_txt {
            t.0 = t_txt.to_string();
        }
        *c = TextColor(Color::srgba(1.0, 1.0, 1.0, a));
    }
    if let Ok((mut t, mut c)) = sub.single_mut() {
        if t.0 != s_txt {
            t.0 = s_txt.to_string();
        }
        *c = TextColor(Color::srgba(0.62, 0.90, 1.0, a * 0.9));
    }

    // Assombrissement : fort sur les fiches, transparent sur la scÃ¨ne 3D (Camera3d dessous).
    let is_3d_stage = matches!(state.screen, Screen::Main | Screen::Zone | Screen::Vol);
    let target = match state.screen {
        Screen::Main => 0.0,
        Screen::Settings => 0.22,
        Screen::Controls => 0.62,
        Screen::Zone | Screen::Vol => 0.0,
        Screen::Meteo | Screen::Briefing => 0.62,
    };
    cin.dim += (target - cin.dim) * (dt * 4.0).min(1.0);
    if let Ok(mut bg) = dim.single_mut() {
        *bg = BackgroundColor(Color::srgba(
            0.03,
            0.05,
            0.09,
            if is_3d_stage { 0.0 } else { cin.dim },
        ));
    }
}

#[allow(clippy::too_many_arguments)]
fn hangar_system(
    time: Res<Time>,
    state: Res<MenuState>,
    mut view: ResMut<crate::hangar_3d::HangarView>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut cam_q: Query<(&mut Camera, &mut Transform), With<crate::hangar_3d::HangarCamera>>,
    mut stage_q: Query<
        &mut Visibility,
        (
            With<crate::hangar_3d::HangarStageVis>,
            Without<crate::hangar_3d::HangarAcSlot>,
        ),
    >,
    mut root_q: Query<
        &mut Transform,
        (
            With<crate::hangar_3d::HangarGliderRoot>,
            Without<crate::hangar_3d::HangarCamera>,
        ),
    >,
    mut wing_q: Query<
        &mut Transform,
        (
            With<crate::hangar_3d::HangarWing>,
            Without<crate::hangar_3d::HangarGliderRoot>,
            Without<crate::hangar_3d::HangarCamera>,
        ),
    >,
    mut slot_q: Query<
        (&crate::hangar_3d::HangarAcSlot, &mut Visibility),
        Without<crate::hangar_3d::HangarStageVis>,
    >,
    mouse_btn: Res<ButtonInput<MouseButton>>,
    mut motion: MessageReader<bevy::input::mouse::MouseMotion>,
    mut wheel: MessageReader<bevy::input::mouse::MouseWheel>,
) {
    let mut drag_delta = Vec2::ZERO;
    for ev in motion.read() {
        drag_delta += ev.delta;
    }
    let mut wheel_delta = 0.0f32;
    for ev in wheel.read() {
        wheel_delta += ev.y;
    }
    let dragging = mouse_btn.pressed(MouseButton::Right) || mouse_btn.pressed(MouseButton::Left);
    crate::hangar_3d::hangar_tick(
        time,
        matches!(state.screen, Screen::Main | Screen::Vol),
        state.screen == Screen::Main,
        state.loadout.glider_kind(),
        state.loadout.livery_kind(),
        drag_delta,
        wheel_delta,
        dragging,
        &mut view,
        &mut materials,
        &mut cam_q,
        &mut stage_q,
        &mut root_q,
        &mut wing_q,
        &mut slot_q,
    );
}

/// Pilote le Globe 3D France : camÃ©ra, rotation souris, zoom molette et projection des marqueurs.
#[allow(clippy::too_many_arguments)]
fn globe_tick(
    time: Res<Time>,
    mut state: ResMut<MenuState>,
    mut globe: ResMut<crate::globe_3d::GlobeView>,
    mouse_btn: Res<ButtonInput<MouseButton>>,
    mut motion: MessageReader<bevy::input::mouse::MouseMotion>,
    mut wheel: MessageReader<bevy::input::mouse::MouseWheel>,
    windows: Query<&Window, With<PrimaryWindow>>,
    ui_scale: Res<UiScale>,
    mut cam_3d: Query<
        (&mut Camera, &mut Transform, &GlobalTransform),
        (With<crate::globe_3d::GlobeCamera>, Without<Camera2d>),
    >,
    mut cam_2d: Query<&mut Camera, (With<Camera2d>, Without<crate::globe_3d::GlobeCamera>)>,
    mut cinema_imgs: Query<
        &mut Visibility,
        (With<CinemaLayer>, Without<crate::globe_3d::GlobeEntity>),
    >,
    mut globe_meshes: Query<
        &mut Visibility,
        (
            With<crate::globe_3d::GlobeEntity>,
            Without<crate::globe_3d::GlobeCamera>,
            Without<CinemaLayer>,
        ),
    >,
    mut markers: Query<(&MapMarker, &mut Node)>,
) {
    let in_zone = state.screen == Screen::Zone;
    let in_3d = matches!(state.screen, Screen::Main | Screen::Zone | Screen::Vol);
    for mut vis in &mut cinema_imgs {
        *vis = if in_3d {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
    for mut vis in &mut globe_meshes {
        *vis = if in_zone {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    if let Ok(mut c2) = cam_2d.single_mut() {
        c2.clear_color = if in_3d {
            ClearColorConfig::None
        } else {
            ClearColorConfig::Default
        };
    }
    let Ok((mut c3, mut tf3, gtf3)) = cam_3d.single_mut() else {
        return;
    };
    c3.is_active = in_zone;
    if !in_zone {
        globe.dragging = false;
        motion.clear();
        wheel.clear();
        return;
    }

    // RafraÃ®chit l'UI si un pack rÃ©gional est en cours de tÃ©lÃ©chargement.
    if state
        .pack_progress
        .active
        .load(std::sync::atomic::Ordering::Relaxed)
    {
        state.dirty = true;
    }

    if let Ok(win) = windows.single() {
        let on_right = win
            .cursor_position()
            .is_some_and(|p| p.x > win.width() * 0.36);
        if mouse_btn.just_pressed(MouseButton::Left) && on_right {
            globe.dragging = true;
        }
        if mouse_btn.just_released(MouseButton::Left) {
            globe.dragging = false;
        }
        if globe.dragging {
            for ev in motion.read() {
                globe.target_yaw = (globe.target_yaw - ev.delta.x * 0.0045).clamp(-0.95, 0.95);
                globe.target_pitch = (globe.target_pitch - ev.delta.y * 0.0045).clamp(-0.95, 0.55);
            }
        } else {
            motion.clear();
        }
        if on_right {
            for ev in wheel.read() {
                globe.target_zoom = (globe.target_zoom * (1.0 + ev.y * 0.12)).clamp(0.55, 2.6);
            }
        } else {
            wheel.clear();
        }
    }

    let k = (time.delta_secs() * 10.0).min(1.0);
    globe.yaw += (globe.target_yaw - globe.yaw) * k;
    globe.pitch += (globe.target_pitch - globe.pitch) * k;
    globe.zoom += (globe.target_zoom - globe.zoom) * k;
    *tf3 = crate::globe_3d::globe_camera_transform(&globe);
    let cam_gtf = GlobalTransform::from(*tf3);
    let _ = gtf3;

    let sc = ui_scale.0.max(0.1);
    for (MapMarker(idx), mut node) in &mut markers {
        if let Some(s) = state.sites.get(*idx) {
            let elev = crate::globe_3d::france_elevation_m(s.lat, s.lon);
            let wp = crate::globe_3d::lat_lon_to_globe(s.lat, s.lon, elev + 80.0);
            if let Ok(vp) = c3.world_to_viewport(&cam_gtf, wp) {
                node.left = px(vp.x / sc);
                node.top = px(vp.y / sc);
            } else {
                node.left = px(-500);
                node.top = px(-500);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> MenuState {
        MenuState {
            screen: Screen::Main,
            settings: GfxSettings::preset(Quality::Medium),
            window: WindowCfg::default(),
            selected: 0,
            dirty: false,
            cascade: false,
            status: String::new(),
            data_present: true,
            sites: menu_map::parse_sites(menu_map::AERODROMES),
            site: 0,
            region_filter: crate::menu_map::Region::Toutes,
            pack_progress: std::sync::Arc::new(crate::ign_stream::RegionPackProgress::default()),
            loadout: Loadout::default(),
            climate: None,
            audio: AudioCfg::default(),
            keybinds: crate::keybinds::Keybinds::default(),
            remap_target: None,
            reached: 0,
            intro_delay: 0.0,
            launch: None,
            cycle_express_complet: true,
            quit: false,
        }
    }

    fn playable(st: &mut MenuState) {
        st.site = st.sites.iter().position(|s| s.playable()).unwrap();
    }

    #[test]
    fn le_menu_principal_propose_de_voler_regler_et_quitter() {
        let m = main_entries();
        assert!(m.iter().any(|e| e.2 == Action::Play));
        assert!(m.iter().any(|e| e.2 == Action::Settings));
        assert!(m.iter().any(|e| e.2 == Action::Quit));
        assert!(m.iter().filter(|e| matches!(e.2, Action::Quick(_))).count() >= 3);
    }

    #[test]
    fn les_profils_menu_et_cli_coincident() {
        let mut st = state();
        let data = std::path::Path::new(DOSSIER_LYON).exists();
        for (quick, options) in [
            (Quick::Tow, &["--vol-express"][..]),
            (
                Quick::Salon,
                &["--remorque", "--sol", "--salon", "--adaptatif"],
            ),
            (Quick::Training, &["--formation", "standard", "--cap", "0"]),
            (
                Quick::Scenery,
                &["--remorque", "--cap", "0", "--view", "decor"],
            ),
        ] {
            st.data_present = data;
            apply(&mut st, &Action::Quick(quick));
            let menu = st.launch.take().expect("vol demandÃ©");
            let cli = cli::parse_args_from(
                options
                    .iter()
                    .copied()
                    .chain(data.then_some("--lyon"))
                    .chain(["--qualite", "moyen"])
                    .map(String::from)
                    .collect(),
            );
            assert_eq!(menu.lancement, cli.lancement);
            assert_eq!(menu.adaptive_fps, cli.adaptive_fps);
            assert_eq!(menu.view, cli.view);
        }

        st.cycle_express_complet = false;
        apply(&mut st, &Action::Quick(Quick::Tow));
        let menu = st.launch.take().expect("vol express demandÃ©");
        let cli = cli::parse_args_from(
            ["--vol-express", SANS_CYCLE_COMPLET, "--qualite", "moyen"]
                .map(String::from)
                .to_vec(),
        );
        assert_eq!(menu.lancement, cli.lancement);
        assert!(!menu.lancement.ground && !menu.lancement.ground_cycle && !menu.lancement.tug_6dof);
    }

    #[test]
    fn les_libelles_ont_leurs_accents() {
        // La police Barlow porte les accents : les libellÃ©s les utilisent.
        assert!(main_entries().iter().any(|e| e.0 == "RÃ‰GLAGES"));
        assert!(main_entries().iter().any(|e| e.1.contains("mÃ©tÃ©o")));
        let mut st = state();
        playable(&mut st);
        st.screen = Screen::Briefing;
        assert!(step_entries(&st).iter().any(|e| e.0 == "PRÃŠT Ã€ VOLER"));
        st.screen = Screen::Meteo;
        assert!(
            step_entries(&st)
                .iter()
                .any(|e| e.0.starts_with("JournÃ©e"))
        );
        // Les noms de sites sont repris tels quels, avec leurs accents Ã©ventuels.
        assert!(!state().sites.is_empty());
    }

    #[test]
    fn les_reglages_et_la_preparation_se_changent() {
        let mut st = state();
        let aa = st.settings.aa;
        apply(&mut st, &Action::CycleAa);
        assert_ne!(st.settings.aa, aa);
        let micro = st.settings.micro;
        for _ in 0..MICRO_STEPS.len() {
            apply(&mut st, &Action::CycleMicro);
        }
        assert_eq!(st.settings.micro, micro);
        for _ in 0..12 {
            apply(&mut st, &Action::CycleMonth);
        }
        assert_eq!(st.loadout.month, 7);
        for _ in 0..TUGS.len() {
            apply(&mut st, &Action::CycleTug);
        }
        assert_eq!(st.loadout.tug, 0);
        for _ in 0..MODES.len() {
            apply(&mut st, &Action::CycleMode);
        }
        assert_eq!(st.loadout.mode, 0);
        for _ in 0..TRAININGS.len() {
            apply(&mut st, &Action::CycleTraining);
        }
        assert_eq!(st.loadout.training, 0);
        apply(&mut st, &Action::ToggleGround);
        assert!(st.loadout.ground);
        for _ in 0..40 {
            apply(&mut st, &Action::CycleHour);
            assert!((7..=19).contains(&st.loadout.hour));
        }
    }

    #[test]
    fn le_parcours_suit_les_etapes_et_retourne_en_arriere() {
        let mut st = state();
        playable(&mut st);
        apply(&mut st, &Action::Play);
        assert_eq!(st.screen, Screen::Zone);
        assert_eq!(st.reached, 0);
        apply(&mut st, &Action::Goto(Screen::Vol));
        apply(&mut st, &Action::Goto(Screen::Meteo));
        apply(&mut st, &Action::Goto(Screen::Briefing));
        assert_eq!(st.screen, Screen::Briefing);
        assert_eq!(st.reached, 3);
        // Retour : briefing, mÃ©tÃ©o, vol, zone, accueil.
        for expected in [Screen::Meteo, Screen::Vol, Screen::Zone, Screen::Main] {
            apply(&mut st, &Action::Back);
            assert_eq!(st.screen, expected);
        }
        // Les puces des Ã©tapes atteintes restent cliquables aprÃ¨s un retour.
        assert_eq!(st.reached, 3);
    }

    #[test]
    fn l_ecran_des_commandes_s_ouvre_des_reglages_et_y_retourne() {
        let mut st = state();
        st.screen = Screen::Settings;
        assert!(
            settings_entries(&st.settings, &st.window, st.audio)
                .iter()
                .any(|e| e.2 == Action::Goto(Screen::Controls))
        );
        apply(&mut st, &Action::Goto(Screen::Controls));
        assert_eq!(st.screen, Screen::Controls);
        assert!(current_actions(&st).contains(&Action::Back));
        apply(&mut st, &Action::CycleKeyPreset);
        assert_eq!(st.keybinds.preset, crate::keybinds::Preset::Qwerty);
        apply(&mut st, &Action::Back);
        assert_eq!(st.screen, Screen::Settings);
        // Un Ã©cran hors parcours ne change pas la progression des Ã©tapes.
        assert_eq!(st.reached, 0);
    }

    #[test]
    fn tous_les_aerodromes_de_france_sont_jouables_et_selectionnables() {
        let mut st = state();
        st.screen = Screen::Zone;
        let corbas = st.sites.iter().position(|s| s.ident == "LFHJ").unwrap();
        let other = st.sites.iter().position(|s| s.ident != "LFHJ").unwrap();
        st.site = corbas;
        assert!(
            step_entries(&st)
                .iter()
                .any(|e| e.2 == Action::Goto(Screen::Vol))
        );
        apply(&mut st, &Action::SelectSite(other));
        assert!(
            step_entries(&st)
                .iter()
                .any(|e| e.2 == Action::Goto(Screen::Vol))
        );
        apply(&mut st, &Action::SelectSite(10_000));
        assert_eq!(st.site, st.sites.len() - 1);
        st.dirty = false;
        apply(&mut st, &Action::Disabled);
        assert!(!st.dirty);
    }

    #[test]
    fn pret_a_voler_demande_le_vol_avec_les_bons_arguments() {
        let mut st = state();
        st.site = st.sites.iter().position(|s| s.ident == "LFHJ").unwrap();
        st.screen = Screen::Briefing;
        st.loadout.tug = 2;
        apply(&mut st, &Action::Takeoff);
        let args = st.launch.clone().expect("vol demandÃ©");
        let cli = cli::parse_args_from(
            [
                "--lyon",
                "--remorque",
                "dr400",
                "--cap",
                "0",
                "--mois",
                "7",
                "--heure",
                "14",
                "--journee",
                "bonne",
                "--qualite",
                "moyen",
            ]
            .map(String::from)
            .to_vec(),
        );
        assert_eq!(args.lancement, cli.lancement);

        let other = st.sites.iter().position(|s| s.ident != "LFHJ").unwrap();
        st.site = other;
        apply(&mut st, &Action::Takeoff);
        let args_other = st.launch.clone().expect("vol streaming demandÃ©");
        assert_eq!(
            args_other
                .lancement
                .stream_site
                .as_ref()
                .map(|(id, _, _)| id),
            Some(&st.sites[other].ident),
        );
    }

    #[test]
    fn l_ecran_vol_s_adapte_au_mode() {
        let mut st = state();
        playable(&mut st);
        st.screen = Screen::Vol;
        let has = |st: &MenuState, a: Action| step_entries(st).iter().any(|e| e.2 == a);
        // RemorquÃ© : remorqueur et dÃ©part.
        assert!(has(&st, Action::CycleTug) && has(&st, Action::ToggleGround));
        // Formation : scÃ©nario, plus de remorqueur au choix.
        st.loadout.mode = 1;
        assert!(has(&st, Action::CycleTraining) && !has(&st, Action::CycleTug));
        // Vol libre : ni l'un ni l'autre.
        st.loadout.mode = 2;
        assert!(!has(&st, Action::CycleTraining) && !has(&st, Action::CycleTug));
        // Les fiches de droite existent pour chaque mode.
        for m in 0..MODES.len() {
            st.loadout.mode = m;
            assert!(vol_rows(&st).len() >= 4);
        }
    }

    #[test]
    fn les_fiches_meteo_et_briefing_sont_remplies() {
        let mut st = state();
        playable(&mut st);
        assert!(meteo_rows(&st).iter().any(|r| r.0 == "Moment"));
        let b = briefing_rows(&st);
        assert!(b.iter().any(|r| r.0 == "Zone"));
        assert!(b.iter().any(|r| r.0 == "Commandes"));
        assert!(b.iter().filter(|r| r.0.contains("Relief")).count() >= 2);
    }

    #[test]
    fn coordonnees_en_texte() {
        assert_eq!(coord_text(45.6542, 4.9136), "45.654 N   4.914 E");
        assert_eq!(coord_text(-12.0, -3.5), "12.000 S   3.500 O");
    }

    #[test]
    fn les_mois_prennent_une_majuscule() {
        assert_eq!(capitalize("fÃ©vrier"), "FÃ©vrier");
        assert_eq!(capitalize("aoÃ»t"), "AoÃ»t");
        assert_eq!(capitalize(""), "");
    }
}
