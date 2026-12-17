//! Écran de chargement : entre le menu et le vol, dans la même fenêtre, d'un seul tenant (même décor, barre continue).
//!
//! Deux temps, tous deux avec une progression **réelle** (pas une animation de façade) :
//! 1. état `Loading` (0 à 30 %) : `session::prepare` (relief, bâti, forêts, eau, photos, cœur de simulation) tourne dans un fil à
//!    part, chaque étape signale son avancement ;
//! 2. état `Flight` avec `FlightIntro` (30 à 100 %) : la scène est construite et le terrain se fabrique en tâche de fond ; le
//!    cœur reste en pause tant que le **premier anneau** de morceaux de terrain (ceux demandés à la première image) n'est pas
//!    prêt, puis l'écran s'efface en fondu. Le terrain plus lointain continue de se charger en vol, comme d'habitude.
//!
//! Les vols lancés en ligne de commande (captures, bancs, `--sans-menu`) n'ont pas d'écran de chargement : leurs mesures ne
//! changent pas.

use std::sync::{Arc, Mutex, mpsc};

use bevy::prelude::*;

use crate::menu::PendingFlight;
use crate::premier_lancement::{self, FirstDownload};
use crate::session::{self, Prepared};
use crate::ui::{ACCENT, BG, ICE, UiFonts, approach};
use crate::{AppState, Clock};

/// Conseils affichés pendant le chargement (un par tranche de quelques secondes).
const TIPS: [&str; 5] = [
    "Pour monter, cherchez les cumulus : leur base plate marque le haut de l'ascendance.",
    "En remorquage, restez dans le sillage du remorqueur : la poignée de largage se tire d'un coup net.",
    "Le vario sonore monte en fréquence dans l'ascendance : tournez là où il chante le plus fort.",
    "Les modèles du planeur, du cockpit et du remorqueur sont provisoires, comme le modèle de vol.",
    "Échap ouvre le menu de pause pendant le vol : reprendre, régler l'image, revenir au menu.",
];

/// Part de la barre occupée par le premier temps (préparation des données).
const PREPARE_SHARE: f32 = 0.30;
/// Durée du fondu final et délai maximal d'attente du terrain (s).
const FADE_OUT: f32 = 0.9;
const TERRAIN_TIMEOUT: f32 = 90.0;

/// Tâche de chargement en cours.
#[derive(Resource)]
struct LoadJob {
    rx: Mutex<mpsc::Receiver<Prepared>>,
    progress: Arc<Mutex<(f32, String)>>,
    shown: f32,
    age: f32,
}

/// Racines de l'écran du premier temps (état `Loading`) : détruites en le quittant.
#[derive(Component)]
pub(crate) struct LoadingEntity;
/// Racine de l'écran du second temps (état `Flight`).
#[derive(Component)]
struct IntroEntity;
/// Image de fond rognée pour couvrir la fenêtre sans déformation ni bandes (`cover`).
#[derive(Component)]
struct Cover;
#[derive(Component)]
struct Bar;
#[derive(Component)]
struct StepText;
#[derive(Component)]
struct PercentText;
#[derive(Component)]
struct TipText;
/// Opacité de base d'un élément de l'écran du second temps, que le fondu final multiplie par `1 - k`.
#[derive(Component, Clone, Copy)]
struct Fade(f32);

/// Second temps du chargement : présent seulement pour un vol lancé depuis le menu.
#[derive(Resource)]
pub struct FlightIntro {
    shown: f32,
    age: f32,
    /// Nombre de morceaux demandés à la première image : le « premier anneau », dont la fabrication fait la barre.
    first_ring: Option<usize>,
    /// Instant (s) où le terrain est devenu prêt ; ensuite l'écran s'efface.
    ready_at: Option<f32>,
    paused_by_us: bool,
}

impl FlightIntro {
    pub fn new() -> Self {
        Self {
            shown: PREPARE_SHARE,
            age: 0.0,
            first_ring: None,
            ready_at: None,
            paused_by_us: false,
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_plugins(crate::ui::plugin)
        .add_systems(OnEnter(AppState::Loading), start)
        .add_systems(
            Update,
            (update_screen, finish)
                .chain()
                .run_if(resource_exists::<LoadJob>)
                .run_if(in_state(AppState::Loading)),
        )
        .add_systems(
            Update,
            premier_lancement::tick
                .run_if(resource_exists::<FirstDownload>)
                .run_if(in_state(AppState::Loading)),
        )
        .add_systems(OnExit(AppState::Loading), cleanup)
        .add_systems(Update, cover)
        .add_systems(
            Update,
            intro
                .run_if(in_state(AppState::Flight))
                .run_if(resource_exists::<FlightIntro>),
        );
}

/// Choisit le décor du chargement (une scène du menu) d'après l'heure : change d'un lancement à l'autre.
fn backdrop() -> &'static str {
    ["menu/scene1.jpg", "menu/scene3.jpg", "menu/scene5.jpg"][(std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
        as usize)
        % 3]
}

/// Construit l'écran de chargement (décor, titre, étape, pourcentage, barre, conseil) ; renvoie sa racine. Avec `fade`, chaque
/// élément porte son opacité de base pour le fondu final.
fn spawn_screen(
    commands: &mut Commands,
    assets: &AssetServer,
    fonts: &UiFonts,
    scene: &str,
    z: i32,
    fade: bool,
    initial_step: &str,
) -> Entity {
    let mut root = commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            row_gap: px(34),
            ..default()
        },
        BackgroundColor(BG),
        GlobalZIndex(z),
    ));
    if fade {
        root.insert(Fade(1.0));
    }
    let root = root.id();
    let with_fade = |commands: &mut Commands, e: Entity, a: f32| {
        if fade {
            commands.entity(e).insert(Fade(a));
        }
        e
    };
    // Décor : une scène du menu, assombrie par un voile.
    let image = commands
        .spawn((
            Cover,
            ImageNode::new(assets.load(scene.to_string())),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
        ))
        .id();
    with_fade(commands, image, 1.0);
    let dim = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
            BackgroundColor(BG.with_alpha(0.80)),
        ))
        .id();
    with_fade(commands, dim, 0.80);
    let title = commands
        .spawn((
            Text::new("FLIGHT GLIDER"),
            fonts.text(&fonts.condensed, 76.0),
            TextColor(Color::WHITE),
        ))
        .id();
    with_fade(commands, title, 1.0);
    let step = commands
        .spawn((
            StepText,
            Text::new(initial_step.to_string()),
            fonts.text(&fonts.medium, 24.0),
            TextColor(ICE),
        ))
        .id();
    with_fade(commands, step, 1.0);
    let percent_text = commands
        .spawn((
            PercentText,
            Text::new("0 %"),
            fonts.text(&fonts.semibold, 24.0),
            TextColor(Color::WHITE),
        ))
        .id();
    with_fade(commands, percent_text, 1.0);
    let row = commands
        .spawn(Node {
            width: percent(100),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Baseline,
            ..default()
        })
        .add_children(&[step, percent_text])
        .id();
    let fill = commands
        .spawn((
            Bar,
            Node {
                width: percent(0),
                height: percent(100),
                ..default()
            },
            BackgroundColor(ACCENT),
        ))
        .id();
    with_fade(commands, fill, 1.0);
    let track = commands
        .spawn((
            Node {
                width: percent(100),
                height: px(8),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.16)),
        ))
        .id();
    with_fade(commands, track, 0.16);
    commands.entity(track).add_children(&[fill]);
    let panel = commands
        .spawn(Node {
            width: percent(46),
            min_width: px(420),
            flex_direction: FlexDirection::Column,
            row_gap: px(14),
            ..default()
        })
        .add_children(&[row, track])
        .id();
    let tip = commands
        .spawn((
            TipText,
            Text::new(TIPS[0]),
            fonts.text(&fonts.regular, 20.0),
            TextColor(Color::srgb(0.78, 0.85, 0.93)),
        ))
        .id();
    with_fade(commands, tip, 1.0);
    commands
        .entity(root)
        .add_children(&[image, dim, title, panel, tip]);
    root
}

/// Rogne l'image de fond pour qu'elle remplisse la fenêtre sans déformation (même méthode que le menu).
fn cover(
    images: Res<Assets<Image>>,
    window: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut q: Query<&mut ImageNode, With<Cover>>,
) {
    let Ok(w) = window.single() else { return };
    let aspect = w.width() / w.height().max(1.0);
    for mut img in &mut q {
        if let Some(im) = images.get(&img.image) {
            img.rect = Some(cover_rect(im.width() as f32, im.height() as f32, aspect));
        }
    }
}

/// Rectangle de l'image (pixels) qui, étiré sur une fenêtre de rapport `aspect`, la couvre sans déformer.
fn cover_rect(iw: f32, ih: f32, aspect: f32) -> Rect {
    if iw / ih > aspect {
        let w = ih * aspect;
        Rect::new((iw - w) * 0.5, 0.0, (iw + w) * 0.5, ih)
    } else {
        let h = iw / aspect;
        Rect::new(0.0, (ih - h) * 0.5, iw, (ih + h) * 0.5)
    }
}

fn start(
    mut commands: Commands,
    pending: Res<PendingFlight>,
    assets: Res<AssetServer>,
    fonts: Res<UiFonts>,
) {
    let args = pending.0.clone();
    commands.spawn((Camera2d, LoadingEntity));
    if !premier_lancement::propose(&mut commands, &fonts, &args) {
        begin(&mut commands, args, &assets, &fonts, None);
    }
}

pub fn begin(
    commands: &mut Commands,
    args: crate::Args,
    assets: &AssetServer,
    fonts: &UiFonts,
    lease: Option<crate::ign_stream::SiteLease>,
) {
    let progress = Arc::new(Mutex::new((0.0f32, String::from("Démarrage"))));
    let (tx, rx) = mpsc::channel();
    let shared = progress.clone();
    std::thread::Builder::new()
        .name("chargement".into())
        .spawn(move || {
            let _lease = lease;
            let t0 = std::time::Instant::now();
            let report = |p: f32, t: &str| {
                eprintln!(
                    "chargement : {:>3.0} % {t} ({:.1} s)",
                    100.0 * p,
                    t0.elapsed().as_secs_f32()
                );
                if let Ok(mut g) = shared.lock() {
                    *g = (p, t.to_string());
                }
            };
            let prepared = session::prepare(args, &report);
            let _ = tx.send(prepared);
        })
        .expect("fil de chargement");
    commands.insert_resource(LoadJob {
        rx: Mutex::new(rx),
        progress,
        shown: 0.0,
        age: 0.0,
    });
    let root = spawn_screen(commands, assets, fonts, backdrop(), 0, false, "Démarrage");
    commands.entity(root).insert(LoadingEntity);
}

type StepQ<'w, 's> =
    Query<'w, 's, &'static mut Text, (With<StepText>, Without<PercentText>, Without<TipText>)>;
type PctQ<'w, 's> =
    Query<'w, 's, &'static mut Text, (With<PercentText>, Without<StepText>, Without<TipText>)>;
type TipQ<'w, 's> =
    Query<'w, 's, &'static mut Text, (With<TipText>, Without<StepText>, Without<PercentText>)>;

/// Texte, barre et conseil communs aux deux temps.
fn show(
    shown: f32,
    label: &str,
    age: f32,
    bar: &mut Query<&mut Node, With<Bar>>,
    step: &mut StepQ,
    pct: &mut PctQ,
    tip: &mut TipQ,
) {
    for mut n in bar.iter_mut() {
        n.width = percent(100.0 * shown);
    }
    for mut t in step.iter_mut() {
        if t.0 != label {
            t.0 = label.to_string();
        }
    }
    for mut t in pct.iter_mut() {
        t.0 = format!("{:.0} %", 100.0 * shown);
    }
    let i = (age / 6.0) as usize % TIPS.len();
    for mut t in tip.iter_mut() {
        if t.0 != TIPS[i] {
            t.0 = TIPS[i].to_string();
        }
    }
}

fn update_screen(
    time: Res<Time>,
    mut job: ResMut<LoadJob>,
    mut bar: Query<&mut Node, With<Bar>>,
    mut step: StepQ,
    mut pct: PctQ,
    mut tip: TipQ,
) {
    let dt = time.delta_secs();
    job.age += dt;
    let (done, label) = job
        .progress
        .lock()
        .map_or((0.0, String::new()), |g| g.clone());
    let target = PREPARE_SHARE * done;
    job.shown = approach(job.shown, target, 6.0, dt).min(target.max(job.shown));
    show(
        job.shown, &label, job.age, &mut bar, &mut step, &mut pct, &mut tip,
    );
}

/// Quand le fil a fini : installe le vol dans le monde, prépare le second temps et passe à l'état `Flight`.
fn finish(world: &mut World) {
    let received = {
        let job = world.resource::<LoadJob>();
        let r = job.rx.lock().map(|rx| rx.try_recv());
        match r {
            Ok(Ok(p)) => Some(Ok(p)),
            Ok(Err(mpsc::TryRecvError::Empty)) | Err(_) => None,
            Ok(Err(mpsc::TryRecvError::Disconnected)) => Some(Err(())),
        }
    };
    match received {
        Some(Ok(prepared)) => {
            prepared.install(world);
            world.insert_resource(FlightIntro::new());
            world
                .resource_mut::<NextState<AppState>>()
                .set(AppState::Flight);
        }
        Some(Err(())) => {
            eprintln!(
                "chargement : le fil de préparation s'est arrêté sans résultat ; retour au menu."
            );
            world
                .resource_mut::<NextState<AppState>>()
                .set(AppState::Menu);
        }
        None => {}
    }
}

fn cleanup(mut commands: Commands, entities: Query<Entity, With<LoadingEntity>>) {
    for e in &entities {
        commands.entity(e).despawn();
    }
    commands.remove_resource::<LoadJob>();
    commands.remove_resource::<FirstDownload>();
    commands.remove_resource::<PendingFlight>();
}

/// Second temps : tant que le premier anneau de terrain n'est pas fabriqué, le cœur est en pause et l'écran de chargement
/// recouvre la scène ; puis fondu.
fn intro(
    mut commands: Commands,
    time: Res<Time>,
    mut intro: ResMut<FlightIntro>,
    mut clock: ResMut<Clock>,
    terrain: Option<Res<crate::terrain::Terrain>>,
    assets: Res<AssetServer>,
    fonts: Res<UiFonts>,
    mut bar: Query<&mut Node, With<Bar>>,
    mut step: StepQ,
    mut pct: PctQ,
    mut tip: TipQ,
    mut fades: ParamSet<(
        Query<(&Fade, &mut BackgroundColor)>,
        Query<(&Fade, &mut ImageNode)>,
        Query<(&Fade, &mut TextColor)>,
    )>,
    roots: Query<Entity, With<IntroEntity>>,
) {
    let dt = time.delta_secs();
    if roots.is_empty() && intro.age == 0.0 {
        // Première image du vol : on pose l'écran et on met le cœur en pause.
        if !clock.paused {
            clock.paused = true;
            intro.paused_by_us = true;
        }
        let root = spawn_screen(
            &mut commands,
            &assets,
            &fonts,
            backdrop(),
            1000,
            true,
            "Construction du terrain",
        );
        commands.entity(root).insert(IntroEntity);
    }
    intro.age += dt.max(1e-4);
    let (ready, pending) = terrain
        .as_ref()
        .map_or((0, 0), |t| (t.ready(), t.pending()));
    // Premier anneau : les morceaux demandés dès la première image où le terrain en demande.
    if intro.first_ring.is_none() && ready + pending > 0 {
        intro.first_ring = Some(ready + pending);
    }
    let ring = intro.first_ring.unwrap_or(1).max(1);
    let done = intro.first_ring.is_some() && ready >= ring;
    let target = PREPARE_SHARE + (1.0 - PREPARE_SHARE) * (ready as f32 / ring as f32).min(1.0);
    intro.shown = approach(intro.shown, target, 5.0, dt).max(intro.shown.min(target));
    if std::env::var_os("FG_CHRONO").is_some()
        && (intro.age * 2.0).floor() != ((intro.age - dt) * 2.0).floor()
    {
        eprintln!(
            "chrono : écran {:>6.1} s, image de {:>6.1} ms, terrain {ready} prêts / {pending} en cours (anneau {ring})",
            intro.age,
            dt * 1000.0
        );
    }
    if intro.ready_at.is_none() && (done || intro.age > TERRAIN_TIMEOUT) {
        intro.ready_at = Some(intro.age);
        eprintln!(
            "vol : premier anneau de terrain ({ring} morceaux) prêt après {:.1} s d'écran de chargement",
            intro.age
        );
        if intro.paused_by_us {
            clock.paused = false;
        }
    }
    let label = if intro.ready_at.is_some() {
        "Prêt au décollage".to_string()
    } else {
        format!("Construction du terrain : {ready} / {ring} morceaux")
    };
    let shown = if intro.ready_at.is_some() {
        1.0
    } else {
        intro.shown
    };
    show(
        shown, &label, intro.age, &mut bar, &mut step, &mut pct, &mut tip,
    );
    if let Some(t0) = intro.ready_at {
        let k = ((intro.age - t0 - 0.35) / FADE_OUT).clamp(0.0, 1.0);
        let a = 1.0 - k;
        for (f, mut c) in fades.p0().iter_mut() {
            c.0 = c.0.with_alpha(f.0 * a);
        }
        for (f, mut c) in fades.p1().iter_mut() {
            c.color = c.color.with_alpha(f.0 * a);
        }
        for (f, mut c) in fades.p2().iter_mut() {
            c.0 = c.0.with_alpha(f.0 * a);
        }
        if k >= 1.0 {
            for e in &roots {
                commands.entity(e).despawn();
            }
            commands.remove_resource::<FlightIntro>();
            commands.insert_resource(crate::scene::CineStart::default());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_rognage_couvre_sans_deformer() {
        // Image 16:9 dans une fenêtre 16:10 : on garde toute la hauteur et on rogne les côtés.
        let r = cover_rect(1920.0, 1080.0, 16.0 / 10.0);
        assert!((r.height() - 1080.0).abs() < 1e-3);
        assert!((r.width() / r.height() - 1.6).abs() < 1e-4);
        assert!((r.center().x - 960.0).abs() < 1e-3);
        // Même rapport : l'image entière.
        let r = cover_rect(1920.0, 1080.0, 16.0 / 9.0);
        assert!((r.width() - 1920.0).abs() < 1e-2 && (r.height() - 1080.0).abs() < 1e-2);
        // Fenêtre plus large que l'image : on garde toute la largeur.
        let r = cover_rect(1920.0, 1080.0, 21.0 / 9.0);
        assert!((r.width() - 1920.0).abs() < 1e-3);
        assert!((r.width() / r.height() - 21.0 / 9.0).abs() < 1e-4);
    }
}
