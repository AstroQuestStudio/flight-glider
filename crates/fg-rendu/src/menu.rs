//! Menu principal : des scènes du simulateur en fondu enchaîné avec lent travelling occupent tout l'écran, une colonne de
//! boutons animés se tient à gauche. « JOUER » ouvre la carte de France : on clique un aérodrome, on prépare le vol
//! (remorqueur, mois, heure, journée, aide), puis « DECOLLER » passe à l'écran de chargement et au vol, dans la même fenêtre,
//! avec les bonnes options. Lancé **sans argument** (ou `--menu`) ; `--reglages` ouvre directement les réglages graphiques, `--carte` la
//! carte ; `--sans-menu` force le simulateur seul. Souris, ou flèches + Entrée + Échap (gauche/droite : aérodrome suivant).
//!
//! La police de l'interface n'a pas les lettres accentuées : les libellés sont écrits sans accents.
//!
//! Honnêteté : seul Corbas a ses données ; les autres aérodromes de la carte ne sont pas simulés (le menu le dit). Les
//! scènes sont des captures réelles du simulateur (planeur et cockpit provisoires), pas des images de synthèse.

// `Interaction` est marquée obsolète dans Bevy 0.20 mais reste le suivi de survol/clic de l'interface sans picking ; elle
// doit être insérée à la main (le composant `Button` a disparu).
#![allow(deprecated)]

use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    window::PrimaryWindow,
};

use crate::AppState;
use crate::gfx::{GfxSettings, Quality};
use crate::hud::ascii;
use crate::menu_map::{self, MapView, Site};
use crate::ui::BG;
use crate::window_cfg::WindowCfg;

const ACCENT: Color = Color::srgb(1.0, 0.62, 0.15);
const ICE: Color = Color::srgb(0.62, 0.90, 1.0);
const TEXT_DIM: [f32; 3] = [0.78, 0.85, 0.93];
const GREEN: Color = Color::srgb(0.45, 0.90, 0.55);
const GREY: Color = Color::srgb(0.62, 0.66, 0.72);

/// Scènes : (image, titre, légende). Captures réelles du simulateur (`--capture`, HUD masqué par `--sans-hud`).
const SCENES: [(&str, &str, &str); 5] = [
    (
        "menu/scene1.jpg",
        "Remorquage a Corbas",
        "Relief IGN, photos a 0,5 m, batiments et arbres en 3D",
    ),
    (
        "menu/scene2.jpg",
        "Poste de pilotage",
        "Instruments animes, vue cockpit (modele provisoire)",
    ),
    (
        "menu/scene3.jpg",
        "Survol de Lyon-Est",
        "Ville en 3D et ombres du soleil reel de Lyon",
    ),
    (
        "menu/scene4.jpg",
        "Vue d'aile",
        "Planeur provisoire : modele de vol en cours d'etalonnage",
    ),
    (
        "menu/scene5.jpg",
        "Survol de la plaine",
        "Terrain reel autour de Lyon (IGN), brume atmospherique",
    ),
];
/// Durée d'une scène et du fondu (s).
const SCENE_SECS: f32 = 8.0;
const FADE_SECS: f32 = 1.6;

/// Remorqueurs proposés : (argument de `--remorque`, libellé).
const TUGS: [(&str, &str); 8] = [
    ("commodore180", "Rallye Commodore 180"),
    ("commodore150", "Rallye Commodore 150"),
    ("dr400", "Robin DR400 180R"),
    ("pawnee", "Piper Pawnee 235"),
    ("supercub", "Piper Super Cub 150"),
    ("wilga", "PZL Wilga 35A"),
    ("husky", "Aviat Husky 180"),
    ("do27", "Dornier Do 27A"),
];
const MONTHS: [&str; 12] = [
    "Janvier",
    "Fevrier",
    "Mars",
    "Avril",
    "Mai",
    "Juin",
    "Juillet",
    "Aout",
    "Septembre",
    "Octobre",
    "Novembre",
    "Decembre",
];
/// Journées : (argument de `--journee`, libellé).
const DAYS: [(&str, &str); 4] = [
    ("mediocre", "mediocre"),
    ("moyenne", "moyenne"),
    ("bonne", "bonne"),
    ("excellente", "excellente"),
];
const MICRO_STEPS: [f32; 5] = [0.0, 1.0, 1.5, 2.0, 3.0];
const TREE_STEPS: [f64; 5] = [0.0, 600.0, 1_000.0, 2_000.0, 4_000.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Screen {
    Main,
    Settings,
    Play,
}

/// Vols rapides du menu principal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Quick {
    Tow,
    Training,
    Scenery,
}

/// Ce que fait un bouton ou un repère de la carte.
#[derive(Component, Clone, Debug, PartialEq)]
enum Action {
    Play,
    Quick(Quick),
    Settings,
    Back,
    CycleQuality,
    CycleAa,
    ToggleSharpen,
    CycleMicro,
    CycleTrees,
    ToggleFullscreen,
    SelectSite(usize),
    CycleTug,
    CycleMonth,
    CycleHour,
    CycleDay,
    ToggleAssist,
    Takeoff,
    Quit,
    /// Bouton grisé (par exemple décoller depuis un site sans données).
    Disabled,
}

/// Préparation du vol sur l'écran de la carte.
#[derive(Clone, Debug, PartialEq)]
struct Loadout {
    tug: usize,
    month: u32,
    hour: u32,
    day: usize,
    assist: bool,
}

impl Default for Loadout {
    fn default() -> Self {
        Self {
            tug: 0,
            month: 7,
            hour: 14,
            day: 2,
            assist: false,
        }
    }
}

#[derive(Resource)]
struct MenuState {
    screen: Screen,
    settings: GfxSettings,
    /// Mode de fenêtre (plein écran), enregistré dans `config/fenetre.txt` à chaque changement.
    window: WindowCfg,
    selected: usize,
    /// L'interface doit être reconstruite.
    dirty: bool,
    /// Rejouer l'entrée en cascade des boutons (changement d'écran, pas simple choix d'une option).
    cascade: bool,
    status: String,
    data_present: bool,
    sites: Vec<Site>,
    site: usize,
    loadout: Loadout,
    /// Vol demandé (arguments du simulateur) : repris par `start_flight`, qui passe à l'écran de chargement.
    launch: Option<Vec<String>>,
    /// Quitter demandé : `quit_if_asked` envoie la sortie de l'application.
    quit: bool,
}

/// Arguments du vol choisi dans le menu, lus par l'écran de chargement.
#[derive(Resource, Clone, Debug)]
pub struct PendingFlight(pub Vec<String>);

/// Écran du menu à l'ouverture (`--reglages`, `--carte`, sinon l'accueil).
#[derive(Resource, Clone, Copy)]
struct StartScreen(Screen);

/// Entités du menu : détruites en quittant l'état `Menu`.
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
    /// Opacité de l'assombrissement (0 = scène nue, 1 = noir) suivie en douceur.
    dim: f32,
}

#[derive(Resource)]
struct MapImage(Handle<Image>, MapView);

/// Racine de l'interface reconstruite à chaque changement d'écran.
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

/// Animation d'un bouton : entrée en cascade (glissement + apparition), survol (décalage, barre d'accent).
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

/// Le menu s'ouvre sans argument, ou avec `--menu` (`--reglages` : directement sur les réglages, `--carte` : sur la carte) ;
/// `--sans-menu` force le simulateur seul.
pub fn wanted() -> bool {
    let args: Vec<String> = std::env::args().skip(1).collect();
    !args.iter().any(|a| a == "--sans-menu")
        && (args.is_empty()
            || args
                .iter()
                .any(|a| a == "--menu" || a == "--reglages" || a == "--carte" || a == "--vol-auto"))
}

/// Branche le menu sur l'application : il vit dans l'état `Menu`, dans la fenêtre unique du simulateur.
pub fn plugin(app: &mut App) {
    let screen = if std::env::args().any(|a| a == "--reglages") {
        Screen::Settings
    } else if std::env::args().any(|a| a == "--carte") {
        Screen::Play
    } else {
        Screen::Main
    };
    app.insert_resource(StartScreen(screen))
        .add_systems(OnEnter(AppState::Menu), setup)
        .add_systems(OnExit(AppState::Menu), teardown)
        .add_systems(
            Update,
            (
                rebuild,
                interact,
                keyboard,
                start_flight,
                quit_if_asked,
                animate_buttons,
                animate_markers,
                cinema_tick,
                fit_ui_scale,
                sync_window_mode,
            )
                .chain()
                .run_if(in_state(AppState::Menu)),
        );
}

/// Quitte le menu : retire toute l'interface et rend l'échelle d'interface au simulateur.
fn teardown(
    mut commands: Commands,
    entities: Query<Entity, (Or<(With<MenuEntity>, With<MenuContent>)>, Without<ChildOf>)>,
    mut scale: ResMut<UiScale>,
) {
    for e in &entities {
        commands.entity(e).despawn();
    }
    commands.remove_resource::<MenuState>();
    commands.remove_resource::<Cinema>();
    commands.remove_resource::<MapImage>();
    scale.0 = 1.0;
}

/// Passe à l'écran de chargement quand un vol a été demandé.
fn start_flight(
    mut commands: Commands,
    mut state: ResMut<MenuState>,
    mut next: ResMut<NextState<AppState>>,
    time: Res<Time>,
) {
    // `--vol-auto <options du simulateur>` : lance ce vol seul après 1,5 s (essais de la chaîne menu, chargement, vol).
    if state.launch.is_none()
        && time.elapsed_secs() > 1.5
        && let Some(args) = auto_flight()
    {
        state.launch = Some(args);
    }
    if let Some(args) = state.launch.take() {
        state.settings.save();
        eprintln!("menu : chargement du vol avec {args:?}");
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

fn quit_if_asked(state: Res<MenuState>, mut exit: MessageWriter<AppExit>) {
    if state.quit {
        exit.write(AppExit::Success);
    }
}

fn setup(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    start: Res<StartScreen>,
) {
    commands.insert_resource(MenuState {
        screen: start.0,
        settings: GfxSettings::load(GfxSettings::preset(Quality::Medium)),
        window: WindowCfg::load(),
        selected: 0,
        dirty: true,
        cascade: true,
        status: String::new(),
        data_present: std::path::Path::new("data/mnt").exists(),
        sites: menu_map::parse_sites(menu_map::AERODROMES),
        site: {
            let sites = menu_map::parse_sites(menu_map::AERODROMES);
            sites.iter().position(|s| s.playable()).unwrap_or(0)
        },
        loadout: Loadout::default(),
        launch: None,
        quit: false,
    });
    commands.insert_resource(ClearColor(BG));
    commands.spawn((Camera2d, MenuEntity));
    let scenes: Vec<Handle<Image>> = SCENES.iter().map(|s| assets.load(s.0)).collect();

    // Carte de France rastérisée une fois pour toutes (contour IGN simplifié, voir `menu_map`).
    let rings = menu_map::parse_rings(menu_map::CONTOUR);
    let view = MapView::fit(&rings);
    let size = 1100usize;
    let data = menu_map::rasterize(&rings, &view, size);
    let mut img = Image::new(
        Extent3d {
            width: size as u32,
            height: size as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    img.sampler = bevy::image::ImageSampler::linear();
    commands.insert_resource(MapImage(images.add(img), view));

    commands.insert_resource(Cinema {
        t: 0.0,
        scenes: scenes.clone(),
        dim: 0.0,
    });

    // Couche des scènes (rognée) : deux images superposées pour le fondu enchaîné.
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

    // Voiles de lisibilité : dégradé à gauche et en bas, puis assombrissement piloté par l'écran.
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

    // Légende de la scène (en bas à droite).
    let title = commands
        .spawn((
            CaptionTitle,
            Text::new(""),
            TextFont {
                font_size: FontSize::Px(30.0),
                ..default()
            },
            TextColor(Color::WHITE),
        ))
        .id();
    let sub = commands
        .spawn((
            CaptionSub,
            Text::new(""),
            TextFont {
                font_size: FontSize::Px(17.0),
                ..default()
            },
            TextColor(ICE),
        ))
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
// Libellés et options de lancement
// ---------------------------------------------------------------------------------------------------------------------

/// (libellé, indication, action) du menu principal.
fn main_entries() -> Vec<(&'static str, &'static str, Action)> {
    vec![
        (
            "JOUER",
            "Carte de France : choisir un aerodrome",
            Action::Play,
        ),
        (
            "VOL RAPIDE",
            "Remorquage a Corbas, en vol tout de suite",
            Action::Quick(Quick::Tow),
        ),
        (
            "FORMATION",
            "Piloter le remorqueur, seance notee",
            Action::Quick(Quick::Training),
        ),
        (
            "POSTE DE PILOTAGE",
            "Decor seul, pour un cockpit reel",
            Action::Quick(Quick::Scenery),
        ),
        (
            "REGLAGES",
            "Graphismes, anticrenelage, qualite",
            Action::Settings,
        ),
        ("QUITTER", "", Action::Quit),
    ]
}

/// Arguments du simulateur pour un vol rapide.
fn quick_args(q: Quick, data: bool) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    if data {
        v.push("--lyon".into());
    }
    let extra: &[&str] = match q {
        Quick::Tow => &["--remorque", "--cap", "0"],
        Quick::Training => &["--formation", "standard", "--cap", "0"],
        Quick::Scenery => &["--remorque", "--cap", "0", "--view", "decor"],
    };
    v.extend(extra.iter().map(|s| s.to_string()));
    v
}

/// Arguments du simulateur pour le vol préparé sur l'écran de la carte.
fn takeoff_args(l: &Loadout, data: bool) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    if data {
        v.push("--lyon".into());
    }
    v.extend(
        [
            "--remorque",
            TUGS[l.tug % TUGS.len()].0,
            "--cap",
            "0",
            "--mois",
            &l.month.to_string(),
            "--heure",
            &l.hour.to_string(),
            "--journee",
            DAYS[l.day % DAYS.len()].0,
        ]
        .map(String::from),
    );
    if l.assist {
        v.push("--aide".into());
    }
    v
}

fn next_in<T: PartialEq + Copy>(steps: &[T], current: T) -> T {
    let i = steps.iter().position(|s| *s == current);
    steps[i.map_or(0, |i| (i + 1) % steps.len())]
}

/// (libellé, indication, action) des réglages graphiques.
fn settings_entries(s: &GfxSettings, window: &WindowCfg) -> Vec<(String, &'static str, Action)> {
    vec![
        (
            format!("Qualite : {}", s.quality.name()),
            "Preset complet : leger, moyen, eleve, ultra",
            Action::CycleQuality,
        ),
        (
            format!("Anticrenelage : {}", s.aa.name()),
            "FXAA, SMAA, MSAA, TAA",
            Action::CycleAa,
        ),
        (
            format!(
                "Nettete adaptative : {}",
                if s.sharpen { "oui" } else { "non" }
            ),
            "Accentue les details apres l'anticrenelage",
            Action::ToggleSharpen,
        ),
        (
            format!("Detail fin du sol : {:.1}", s.micro),
            "Herbe, sillons, mottes (0 = coupe)",
            Action::CycleMicro,
        ),
        (
            format!("Distance des arbres : {:.0} m", s.tree_radius),
            "Rayon d'affichage des arbres en 3D",
            Action::CycleTrees,
        ),
        (
            format!(
                "Plein ecran : {}",
                if window.fullscreen { "oui" } else { "non" }
            ),
            "Sans bordure ; F11 en vol ; config/fenetre.txt",
            Action::ToggleFullscreen,
        ),
        ("RETOUR".into(), "", Action::Back),
    ]
}

/// (libellé, indication, action, mise en avant) de la colonne de gauche de l'écran de la carte.
fn play_entries(state: &MenuState) -> Vec<(String, &'static str, Action, bool)> {
    let l = &state.loadout;
    let takeoff = if state.site().playable() {
        ("DECOLLER".to_string(), "", Action::Takeoff, true)
    } else {
        ("DONNEES ABSENTES".to_string(), "", Action::Disabled, true)
    };
    vec![
        (
            format!("Remorqueur : {}", TUGS[l.tug % TUGS.len()].1),
            "",
            Action::CycleTug,
            false,
        ),
        (
            format!("Mois : {}", MONTHS[(l.month as usize - 1) % 12]),
            "",
            Action::CycleMonth,
            false,
        ),
        (
            format!("Heure : {} h (UTC)", l.hour),
            "",
            Action::CycleHour,
            false,
        ),
        (
            format!("Journee : {}", DAYS[l.day % DAYS.len()].1),
            "",
            Action::CycleDay,
            false,
        ),
        (
            format!(
                "Aide au pilotage : {}",
                if l.assist { "oui" } else { "non" }
            ),
            "",
            Action::ToggleAssist,
            false,
        ),
        takeoff,
        ("RETOUR".to_string(), "", Action::Back, false),
    ]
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
        .spawn((
            Text::new(s.into()),
            TextFont {
                font_size: FontSize::Px(size),
                ..default()
            },
            TextColor(color),
        ))
        .id()
}

/// Un bouton animé ; renvoie son entité (à ajouter à la colonne).
#[allow(clippy::too_many_arguments)]
fn spawn_button(
    commands: &mut Commands,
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
        ascii(label),
        if accent { 24.0 } else { 23.0 },
        Color::WHITE,
    );
    let hint_e = (!hint.is_empty()).then(|| text(commands, ascii(hint), 15.0, ICE));
    let column = commands
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(2),
            ..default()
        })
        .id();
    commands.entity(column).add_child(label_e);
    if let Some(h) = hint_e {
        commands.entity(column).add_child(h);
    }
    let btn = commands
        .spawn((
            Interaction::None,
            MenuButton(index),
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
                margin: UiRect::bottom(px(6)),
                ..default()
            },
            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.0)),
        ))
        .id();
    commands.entity(btn).add_children(&[bar, column]);
    btn
}

/// Reconstruit l'interface quand l'état a changé.
fn rebuild(
    mut commands: Commands,
    mut state: ResMut<MenuState>,
    old: Query<Entity, (With<MenuContent>, Without<ChildOf>)>,
    map: Res<MapImage>,
) {
    if !state.dirty {
        return;
    }
    state.dirty = false;
    let cascade = std::mem::take(&mut state.cascade);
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

    // Logo : empilé et grand à l'accueil, sur une ligne ailleurs.
    let big = state.screen == Screen::Main;
    let size = if big { 74.0 } else { 42.0 };
    let flight = text(
        &mut commands,
        if big { "FLIGHT" } else { "FLIGHT " },
        size,
        Color::WHITE,
    );
    let glider = text(&mut commands, "GLIDER", size, ACCENT);
    let logo = commands
        .spawn(Node {
            flex_direction: if big {
                FlexDirection::Column
            } else {
                FlexDirection::Row
            },
            margin: UiRect::bottom(px(2)),
            ..default()
        })
        .id();
    commands.entity(logo).add_children(&[flight, glider]);
    kids.push(logo);
    let tagline = text(
        &mut commands,
        "SIMULATEUR DE VOL A VOILE  -  IPSA FLIGHT, LYON",
        15.0,
        ICE,
    );
    commands.entity(tagline).insert(Node {
        margin: UiRect::bottom(px(if big { 34 } else { 22 })),
        ..default()
    });
    kids.push(tagline);

    match state.screen {
        Screen::Main => {
            for (i, (label, hint, action)) in main_entries().into_iter().enumerate() {
                kids.push(spawn_button(
                    &mut commands,
                    i,
                    label,
                    hint,
                    action,
                    0.10 + 0.07 * i as f32,
                    cascade,
                    false,
                    64.0,
                ));
            }
        }
        Screen::Settings => {
            let title = text(&mut commands, "REGLAGES GRAPHIQUES", 20.0, ACCENT);
            commands.entity(title).insert(Node {
                margin: UiRect::bottom(px(10)),
                ..default()
            });
            kids.push(title);
            for (i, (label, hint, action)) in settings_entries(&state.settings, &state.window)
                .into_iter()
                .enumerate()
            {
                kids.push(spawn_button(
                    &mut commands,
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
                "Enregistre dans config/graphismes.txt",
                14.0,
                GREY,
            );
            commands.entity(note).insert(Node {
                margin: UiRect::top(px(10)),
                ..default()
            });
            kids.push(note);
        }
        Screen::Play => {
            let site = state.site().clone();
            let head = text(&mut commands, "AERODROME", 15.0, ACCENT);
            let name = text(&mut commands, ascii(&site.short_name()), 34.0, Color::WHITE);
            let ident = text(
                &mut commands,
                format!("{}    {}", site.ident, coord_text(site.lat, site.lon)),
                16.0,
                ICE,
            );
            let (msg, color) = if site.playable() && state.data_present {
                (
                    "Donnees IGN presentes : relief, photos 0,5 m, batiments, arbres",
                    GREEN,
                )
            } else if site.playable() {
                (
                    "Donnees IGN absentes : terrain d'essai (tools/telecharger-*.ps1)",
                    ACCENT,
                )
            } else {
                ("Aucune donnee : site non simule pour l'instant", GREY)
            };
            let status = text(&mut commands, msg, 15.0, color);
            commands.entity(status).insert(Node {
                margin: UiRect::bottom(px(18)),
                ..default()
            });
            kids.extend([head, name, ident, status]);
            for (i, (label, hint, action, accent)) in play_entries(&state).into_iter().enumerate() {
                kids.push(spawn_button(
                    &mut commands,
                    i,
                    &label,
                    hint,
                    action,
                    0.04 + 0.05 * i as f32,
                    cascade,
                    accent,
                    if accent { 58.0 } else { 46.0 },
                ));
            }
        }
    }
    commands.entity(column).add_children(&kids);

    // Pied de page : version, honnêteté sur l'état du produit.
    let foot = text(
        &mut commands,
        format!(
            "v{}  |  modele de vol provisoire  |  donnees IGN : {}",
            env!("CARGO_PKG_VERSION"),
            if state.data_present {
                "presentes"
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

    // Carte de France à droite, avec les aérodromes cliquables.
    if state.screen == Screen::Play {
        let area = commands
            .spawn((
                MenuContent,
                Node {
                    position_type: PositionType::Absolute,
                    right: px(0),
                    top: px(0),
                    width: percent(60),
                    height: percent(100),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                GlobalZIndex(0),
            ))
            .id();
        let square = commands
            .spawn((
                ImageNode::new(map.0.clone()),
                Node {
                    height: percent(90),
                    aspect_ratio: Some(1.0),
                    ..default()
                },
            ))
            .id();
        let mut markers = Vec::new();
        for (i, s) in state.sites.iter().enumerate() {
            let u = map.1.unit_of(s.lon, s.lat);
            let selected = i == state.site;
            let size = if selected { 22.0 } else { 14.0 };
            let (col, border) = if s.playable() {
                (ACCENT, Color::WHITE)
            } else {
                (Color::srgb(0.30, 0.50, 0.66), ICE)
            };
            let label = text(
                &mut commands,
                if selected {
                    ascii(&s.short_name())
                } else {
                    s.ident.clone()
                },
                if selected { 18.0 } else { 12.0 },
                if selected {
                    Color::WHITE
                } else {
                    Color::srgb(0.75, 0.85, 0.95)
                },
            );
            commands.entity(label).insert((
                TextLayout::new(Justify::Left, LineBreak::NoWrap),
                if selected {
                    Node {
                        position_type: PositionType::Absolute,
                        right: px(-6),
                        top: px(-30),
                        ..default()
                    }
                } else {
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(size + 8.0),
                        top: px(-3),
                        ..default()
                    }
                },
            ));
            let marker = commands
                .spawn((
                    MapMarker(i),
                    Interaction::None,
                    Action::SelectSite(i),
                    Node {
                        position_type: PositionType::Absolute,
                        left: percent(u.x * 100.0),
                        top: percent(u.y * 100.0),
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
        commands.entity(square).add_children(&markers);
        commands.entity(area).add_child(square);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Actions et clavier
// ---------------------------------------------------------------------------------------------------------------------

/// Demande le vol : `start_flight` enregistre les réglages et passe à l'écran de chargement (même fenêtre, même processus).
fn launch(state: &mut MenuState, args: Vec<String>) {
    state.launch = Some(args);
}

/// Applique une action ; met à jour `dirty` et `cascade` de l'état.
fn apply(state: &mut MenuState, action: &Action) {
    // Par défaut un simple choix reconstruit l'interface sans rejouer la cascade.
    let mut changed = true;
    match action {
        Action::Play => {
            state.screen = Screen::Play;
            state.selected = 5;
            state.cascade = true;
        }
        Action::Quick(q) => {
            let args = quick_args(*q, state.data_present);
            launch(state, args);
        }
        Action::Settings => {
            state.screen = Screen::Settings;
            state.selected = 0;
            state.cascade = true;
        }
        Action::Back => {
            state.settings.save();
            state.screen = Screen::Main;
            state.selected = 0;
            state.cascade = true;
        }
        Action::CycleQuality => state.settings = GfxSettings::preset(state.settings.quality.next()),
        Action::CycleAa => state.settings.aa = state.settings.aa.next(),
        Action::ToggleSharpen => state.settings.sharpen = !state.settings.sharpen,
        Action::CycleMicro => state.settings.micro = next_in(&MICRO_STEPS, state.settings.micro),
        Action::CycleTrees => {
            state.settings.tree_radius = next_in(&TREE_STEPS, state.settings.tree_radius)
        }
        Action::ToggleFullscreen => {
            state.window.fullscreen = !state.window.fullscreen;
            state.window.save();
        }
        Action::SelectSite(i) => state.site = (*i).min(state.sites.len() - 1),
        Action::CycleTug => state.loadout.tug = (state.loadout.tug + 1) % TUGS.len(),
        Action::CycleMonth => state.loadout.month = state.loadout.month % 12 + 1,
        Action::CycleHour => {
            state.loadout.hour = if state.loadout.hour >= 19 {
                7
            } else {
                state.loadout.hour + 1
            }
        }
        Action::CycleDay => state.loadout.day = (state.loadout.day + 1) % DAYS.len(),
        Action::ToggleAssist => state.loadout.assist = !state.loadout.assist,
        Action::Takeoff => {
            let args = takeoff_args(&state.loadout, state.data_present);
            launch(state, args);
        }
        Action::Quit => state.quit = true,
        Action::Disabled => changed = false,
    }
    if changed {
        state.dirty = true;
    }
}

fn interact(
    mut state: ResMut<MenuState>,
    q: Query<(&Interaction, &Action, Option<&MenuButton>), Changed<Interaction>>,
) {
    for (i, a, button) in &q {
        match i {
            Interaction::Pressed => {
                let a = a.clone();
                apply(&mut state, &a);
            }
            Interaction::Hovered => {
                if let Some(b) = button
                    && state.selected != b.0
                {
                    state.selected = b.0;
                }
            }
            Interaction::None => {}
        }
    }
}

/// Actions de la colonne de gauche de l'écran courant, dans l'ordre d'affichage.
fn current_actions(state: &MenuState) -> Vec<Action> {
    match state.screen {
        Screen::Main => main_entries().into_iter().map(|e| e.2).collect(),
        Screen::Settings => settings_entries(&state.settings, &state.window)
            .into_iter()
            .map(|e| e.2)
            .collect(),
        Screen::Play => play_entries(state).into_iter().map(|e| e.2).collect(),
    }
}

fn keyboard(keys: Res<ButtonInput<KeyCode>>, mut state: ResMut<MenuState>) {
    let actions = current_actions(&state);
    let n = actions.len();
    state.selected = state.selected.min(n.saturating_sub(1));
    if keys.just_pressed(KeyCode::ArrowDown) {
        state.selected = (state.selected + 1) % n;
    }
    if keys.just_pressed(KeyCode::ArrowUp) {
        state.selected = (state.selected + n - 1) % n;
    }
    if state.screen == Screen::Play {
        let m = state.sites.len();
        if keys.just_pressed(KeyCode::ArrowRight) {
            state.site = (state.site + 1) % m;
            state.dirty = true;
        }
        if keys.just_pressed(KeyCode::ArrowLeft) {
            state.site = (state.site + m - 1) % m;
            state.dirty = true;
        }
    }
    if keys.just_pressed(KeyCode::Escape) {
        if state.screen == Screen::Main {
            state.quit = true;
            return;
        }
        apply(&mut state, &Action::Back);
    }
    if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter) {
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
    mut buttons: Query<
        (
            &MenuButton,
            &Interaction,
            &mut ButtonAnim,
            &mut UiTransform,
            &mut BackgroundColor,
        ),
        Without<AccentBar>,
    >,
    mut texts: Query<&mut TextColor>,
    mut bars: Query<(&mut Node, &mut BackgroundColor), With<AccentBar>>,
) {
    let dt = time.delta_secs();
    for (idx, inter, mut a, mut tr, mut bg) in &mut buttons {
        a.age += dt;
        let appear = ease_out((a.age - a.delay) / 0.45);
        let target = if a.enabled && (*inter == Interaction::Hovered || state.selected == idx.0) {
            1.0
        } else {
            0.0
        };
        a.hover += (target - a.hover) * (dt * 14.0).min(1.0);
        let alpha = appear * if a.enabled { 1.0 } else { 0.42 };
        tr.translation = Val2::px(-(1.0 - appear) * 70.0 + a.hover * 12.0, 0.0);
        let h = a.hover;
        *bg = if a.accent {
            BackgroundColor(Color::srgba(
                1.0,
                0.62 + 0.2 * h,
                0.15 + 0.2 * h,
                alpha * (0.82 + 0.18 * h),
            ))
        } else {
            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, alpha * 0.11 * h))
        };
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
            *c = TextColor(Color::srgba(0.62, 0.90, 1.0, alpha * (0.55 + 0.45 * h)));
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

/// Repères de la carte : couleur selon le survol et l'aérodrome choisi, battement du site choisi.
fn animate_markers(
    time: Res<Time>,
    state: Res<MenuState>,
    mut markers: Query<(
        &MapMarker,
        &Interaction,
        &mut UiTransform,
        &mut BackgroundColor,
    )>,
) {
    let t = time.elapsed_secs();
    for (m, inter, mut tr, mut bg) in &mut markers {
        let s = &state.sites[m.0.min(state.sites.len() - 1)];
        let hovered = *inter == Interaction::Hovered;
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

/// L'interface est dessinée pour une fenêtre de 900 px de haut ; on l'échelonne pour les autres tailles.
fn fit_ui_scale(window: Query<&Window, With<PrimaryWindow>>, mut scale: ResMut<UiScale>) {
    if let Ok(w) = window.single() {
        let s = (w.height() / 900.0).clamp(0.55, 2.0);
        if (scale.0 - s).abs() > 1e-3 {
            scale.0 = s;
        }
    }
}

/// La fenêtre du menu suit le réglage « plein écran ».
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
    }
}

fn smoothstep(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Enchaîne les scènes : fondu, lent travelling (zoom et dérive), légende, assombrissement selon l'écran.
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
        // La couche 0 montre la scène courante, la couche 1 la suivante qui apparaît en fondu.
        let scene = (k + layer.0) % n;
        let local_t = if layer.0 == 0 { local } else { 0.0 };
        if img.image != cin.scenes[scene] {
            img.image = cin.scenes[scene].clone();
        }
        img.color = Color::srgba(1.0, 1.0, 1.0, if layer.0 == 0 { 1.0 } else { fade });
        // Rognage « couvrir » : l'image remplit la fenêtre sans déformation.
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
        // Travelling : zoom lent et dérive propre à chaque scène.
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

    // Légende : apparaît puis s'efface avec la scène (masquée sur la carte).
    let visible = if state.screen == Screen::Play {
        0.0
    } else {
        1.0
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

    // Assombrissement : fort sur la carte (elle doit se lire), léger dans les réglages.
    let target = match state.screen {
        Screen::Main => 0.0,
        Screen::Settings => 0.22,
        Screen::Play => 0.74,
    };
    cin.dim += (target - cin.dim) * (dt * 4.0).min(1.0);
    if let Ok(mut bg) = dim.single_mut() {
        *bg = BackgroundColor(Color::srgba(0.03, 0.05, 0.09, cin.dim));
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
            loadout: Loadout::default(),
            launch: None,
            quit: false,
        }
    }

    #[test]
    fn le_menu_principal_propose_de_jouer_regler_et_quitter() {
        let m = main_entries();
        assert!(m.iter().any(|e| e.2 == Action::Play));
        assert!(m.iter().any(|e| e.2 == Action::Settings));
        assert!(m.iter().any(|e| e.2 == Action::Quit));
        assert!(m.iter().filter(|e| matches!(e.2, Action::Quick(_))).count() >= 3);
    }

    #[test]
    fn les_options_de_lancement_sont_celles_du_simulateur() {
        // Vol rapide : données IGN demandées seulement si elles sont présentes.
        assert!(quick_args(Quick::Tow, true).contains(&"--lyon".to_string()));
        assert!(!quick_args(Quick::Tow, false).contains(&"--lyon".to_string()));
        assert!(
            quick_args(Quick::Scenery, true)
                .windows(2)
                .any(|w| w == ["--view", "decor"])
        );
        // Décollage préparé sur la carte : remorqueur, mois, heure, journée.
        let l = Loadout {
            tug: 2,
            month: 9,
            hour: 11,
            day: 3,
            assist: true,
        };
        assert_eq!(
            takeoff_args(&l, true).join(" "),
            "--lyon --remorque dr400 --cap 0 --mois 9 --heure 11 --journee excellente --aide"
        );
    }

    #[test]
    fn tous_les_libelles_sont_sans_accent() {
        let s = GfxSettings::preset(Quality::Medium);
        for (label, hint, _) in main_entries() {
            assert!(label.is_ascii() && hint.is_ascii(), "{label}");
        }
        for (label, hint, _) in settings_entries(&s, &WindowCfg::default()) {
            assert!(label.is_ascii() && hint.is_ascii(), "{label}");
        }
        for sc in SCENES {
            assert!(sc.1.is_ascii() && sc.2.is_ascii(), "{}", sc.1);
        }
        for t in TUGS {
            assert!(t.1.is_ascii());
        }
        for site in &state().sites {
            assert!(ascii(&site.short_name()).is_ascii(), "{}", site.name);
        }
    }

    #[test]
    fn les_reglages_et_la_preparation_se_changent() {
        let mut st = state();
        let aa = st.settings.aa;
        apply(&mut st, &Action::CycleAa);
        assert_ne!(st.settings.aa, aa);
        // Les cycles reviennent à leur point de départ.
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
        // L'heure reste dans la journée de vol.
        for _ in 0..40 {
            apply(&mut st, &Action::CycleHour);
            assert!((7..=19).contains(&st.loadout.hour));
        }
    }

    #[test]
    fn on_ne_decolle_que_de_corbas_et_le_choix_de_site_reste_dans_la_liste() {
        let mut st = state();
        st.screen = Screen::Play;
        let corbas = st.sites.iter().position(|s| s.playable()).unwrap();
        let other = st.sites.iter().position(|s| !s.playable()).unwrap();
        st.site = corbas;
        assert!(play_entries(&st).iter().any(|e| e.2 == Action::Takeoff));
        apply(&mut st, &Action::SelectSite(other));
        assert!(play_entries(&st).iter().all(|e| e.2 != Action::Takeoff));
        assert!(play_entries(&st).iter().any(|e| e.2 == Action::Disabled));
        // Un index hors liste est ramené au dernier site.
        apply(&mut st, &Action::SelectSite(10_000));
        assert_eq!(st.site, st.sites.len() - 1);
        // Désactivé : ne reconstruit rien.
        st.dirty = false;
        apply(&mut st, &Action::Disabled);
        assert!(!st.dirty);
    }

    #[test]
    fn coordonnees_en_texte() {
        assert_eq!(coord_text(45.6542, 4.9136), "45.654 N   4.914 E");
        assert_eq!(coord_text(-12.0, -3.5), "12.000 S   3.500 O");
    }
}
