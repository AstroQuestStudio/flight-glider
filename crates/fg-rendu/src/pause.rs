//! Menu de pause en vol (Échap ou bouton Start de la manette) : reprendre, régler l'image, revenir au menu principal sans
//! relancer le programme, quitter. Le cœur de simulation est en pause tant que le menu est ouvert.
//!
//! Souris, clavier (flèches + Entrée) ou manette (croix directionnelle + A).

#![allow(deprecated)] // `Interaction` : voir menu.rs

use bevy::audio::{AudioSink, GlobalVolume};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::audio_cfg::{self, AudioCfg};
use crate::chargement::FlightIntro;
use crate::gfx::GfxSettings;
use crate::ui::{ACCENT, ICE, UiFonts};
use crate::{AppState, Clock};

#[derive(Resource, Default)]
struct Pause {
    open: bool,
    selected: usize,
    /// Le cœur était déjà en pause quand on a ouvert le menu (on ne le relance pas à la fermeture).
    was_paused: bool,
    dirty: bool,
    /// Durée écoulée depuis l'entrée en vol (pour l'essai automatique `--retour-menu-apres`).
    age: f32,
    auto_opened: bool,
}

#[derive(Component)]
struct PauseUi;

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
enum Entry {
    Resume,
    Quality,
    Antialiasing,
    Volume,
    Fullscreen,
    ToMenu,
    Quit,
}

const ENTRIES: [Entry; 7] = [
    Entry::Resume,
    Entry::Quality,
    Entry::Antialiasing,
    Entry::Volume,
    Entry::Fullscreen,
    Entry::ToMenu,
    Entry::Quit,
];

pub fn plugin(app: &mut App) {
    app.init_resource::<Pause>()
        .add_systems(OnEnter(AppState::Flight), reset)
        .add_systems(
            Update,
            (toggle, focus_lost, navigate, interact, rebuild, auto_return)
                .chain()
                .run_if(in_state(AppState::Flight)),
        );
}

fn reset(mut pause: ResMut<Pause>) {
    *pause = Pause::default();
}

fn toggle(
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    mut pause: ResMut<Pause>,
    mut clock: ResMut<Clock>,
    intro: Option<Res<FlightIntro>>,
) {
    if intro.is_some() {
        return;
    }
    let start = pads.iter().any(|g| g.just_pressed(GamepadButton::Start));
    if keys.just_pressed(KeyCode::Escape) || start {
        close_or_open(&mut pause, &mut clock);
    }
}

/// La fenêtre perd le focus (Alt+Tab, clic ailleurs) : le vol se met en pause plutôt que de se poursuivre sans pilote. Pas pendant
/// le chargement, après la fin du vol, ni pour les captures et les bancs (leur fenêtre n'a pas forcément le focus).
fn focus_lost(
    mut events: MessageReader<bevy::window::WindowFocused>,
    mut pause: ResMut<Pause>,
    mut clock: ResMut<Clock>,
    intro: Option<Res<FlightIntro>>,
    stats: Res<crate::bilan::FlightStats>,
    args: Res<crate::Args>,
) {
    let lost = events.read().any(|e| !e.focused);
    if lost
        && should_auto_pause(
            pause.open,
            intro.is_some(),
            stats.ended(),
            args.capture.is_some() || args.bench.is_some(),
        )
    {
        close_or_open(&mut pause, &mut clock);
    }
}

/// Décision de la pause automatique à la perte de focus.
fn should_auto_pause(already_open: bool, loading: bool, ended: bool, automated: bool) -> bool {
    !already_open && !loading && !ended && !automated
}

fn close_or_open(pause: &mut Pause, clock: &mut Clock) {
    pause.open = !pause.open;
    pause.selected = 0;
    pause.dirty = true;
    if pause.open {
        pause.was_paused = clock.paused;
        clock.paused = true;
    } else {
        clock.paused = pause.was_paused;
    }
}

/// Étiquette et indication de chaque entrée, d'après les réglages courants.
fn label(e: Entry, gfx: &GfxSettings, fullscreen: bool, audio: AudioCfg) -> (String, String) {
    match e {
        Entry::Resume => ("Reprendre le vol".into(), "Échap".into()),
        Entry::Quality => (
            format!("Qualité graphique : {}", gfx.quality.display()),
            "Léger, moyen, élevé, ultra".into(),
        ),
        Entry::Antialiasing => (
            format!("Anticrénelage : {}", gfx.aa.display()),
            "Lissage des arêtes".into(),
        ),
        Entry::Volume => (
            format!("Volume général : {}", audio.label()),
            "Variomètre, vent, câble, moteur".into(),
        ),
        Entry::Fullscreen => (
            format!(
                "Affichage : {}",
                if fullscreen {
                    "plein écran"
                } else {
                    "fenêtre"
                }
            ),
            "Bascule plein écran".into(),
        ),
        Entry::ToMenu => (
            "Retour au menu principal".into(),
            "Le vol en cours est abandonné".into(),
        ),
        Entry::Quit => ("Quitter le simulateur".into(), String::new()),
    }
}

/// Ce que les actions du menu de pause peuvent modifier.
#[derive(SystemParam)]
struct Ctx<'w, 's> {
    clock: ResMut<'w, Clock>,
    gfx: ResMut<'w, GfxSettings>,
    audio: ResMut<'w, AudioCfg>,
    global: ResMut<'w, GlobalVolume>,
    sinks: Query<'w, 's, &'static mut AudioSink>,
    windows: Query<'w, 's, &'static mut Window, With<bevy::window::PrimaryWindow>>,
    next: ResMut<'w, NextState<AppState>>,
    exit: MessageWriter<'w, AppExit>,
}

fn run(entry: Entry, pause: &mut Pause, c: &mut Ctx) {
    let Ctx {
        clock,
        gfx,
        audio,
        global,
        sinks,
        windows,
        next,
        exit,
    } = c;
    match entry {
        Entry::Resume => close_or_open(pause, clock),
        Entry::Volume => {
            **audio = audio.next();
            audio.save();
            global.volume = audio.volume();
            audio_cfg::apply_to_sinks(**audio, sinks);
            pause.dirty = true;
        }
        Entry::Quality => {
            **gfx = GfxSettings::preset(gfx.quality.next());
            gfx.save();
            pause.dirty = true;
        }
        Entry::Antialiasing => {
            gfx.aa = gfx.aa.next();
            gfx.save();
            pause.dirty = true;
        }
        Entry::Fullscreen => {
            use bevy::window::{MonitorSelection, WindowMode};
            if let Ok(mut w) = windows.single_mut() {
                let full = matches!(w.mode, WindowMode::Windowed);
                w.mode = if full {
                    WindowMode::BorderlessFullscreen(MonitorSelection::Current)
                } else {
                    WindowMode::Windowed
                };
                let mut cfg = crate::window_cfg::WindowCfg::load();
                cfg.fullscreen = full;
                cfg.save();
            }
            pause.dirty = true;
        }
        Entry::ToMenu => {
            clock.paused = false;
            next.set(AppState::Menu);
        }
        Entry::Quit => {
            exit.write(AppExit::Success);
        }
    }
}

fn navigate(
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    mut pause: ResMut<Pause>,
    mut ctx: Ctx,
) {
    if !pause.open {
        return;
    }
    let down = keys.just_pressed(KeyCode::ArrowDown)
        || pads.iter().any(|g| g.just_pressed(GamepadButton::DPadDown));
    let up = keys.just_pressed(KeyCode::ArrowUp)
        || pads.iter().any(|g| g.just_pressed(GamepadButton::DPadUp));
    let enter = keys.just_pressed(KeyCode::Enter)
        || keys.just_pressed(KeyCode::NumpadEnter)
        || pads.iter().any(|g| g.just_pressed(GamepadButton::South));
    if down {
        pause.selected = (pause.selected + 1) % ENTRIES.len();
        pause.dirty = true;
    }
    if up {
        pause.selected = (pause.selected + ENTRIES.len() - 1) % ENTRIES.len();
        pause.dirty = true;
    }
    if enter {
        let e = ENTRIES[pause.selected];
        run(e, &mut pause, &mut ctx);
    }
}

fn interact(
    buttons: Query<(&Interaction, &Entry), Changed<Interaction>>,
    mut pause: ResMut<Pause>,
    mut ctx: Ctx,
) {
    for (i, e) in &buttons {
        match i {
            Interaction::Hovered => {
                if let Some(k) = ENTRIES.iter().position(|x| x == e)
                    && pause.selected != k
                {
                    pause.selected = k;
                    pause.dirty = true;
                }
            }
            Interaction::Pressed => {
                run(*e, &mut pause, &mut ctx);
            }
            Interaction::None => {}
        }
    }
}

fn rebuild(
    mut commands: Commands,
    mut pause: ResMut<Pause>,
    old: Query<Entity, With<PauseUi>>,
    fonts: Res<UiFonts>,
    gfx: Res<GfxSettings>,
    audio: Res<AudioCfg>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
) {
    if !pause.dirty {
        return;
    }
    pause.dirty = false;
    for e in &old {
        commands.entity(e).despawn();
    }
    if !pause.open {
        return;
    }
    let fullscreen = windows
        .single()
        .is_ok_and(|w| !matches!(w.mode, bevy::window::WindowMode::Windowed));
    let title = commands
        .spawn((
            Text::new("PAUSE"),
            fonts.text(&fonts.bold, 40.0),
            TextColor(Color::WHITE),
        ))
        .id();
    let sub = commands
        .spawn((
            Text::new("Le vol est suspendu"),
            fonts.text(&fonts.medium, 20.0),
            TextColor(ICE),
            Node {
                margin: UiRect::bottom(px(12)),
                ..default()
            },
        ))
        .id();
    let mut kids = vec![title, sub];
    for (k, e) in ENTRIES.iter().enumerate() {
        let (main, hint) = label(*e, &gfx, fullscreen, *audio);
        let selected = k == pause.selected;
        let name = commands
            .spawn((
                Text::new(main),
                fonts.text(&fonts.semibold, 22.0),
                TextColor(if selected {
                    Color::WHITE
                } else {
                    Color::srgb(0.78, 0.85, 0.93)
                }),
            ))
            .id();
        let hint_e = commands
            .spawn((
                Text::new(hint),
                fonts.text(&fonts.regular, 14.0),
                TextColor(if selected {
                    ACCENT
                } else {
                    Color::srgb(0.55, 0.62, 0.70)
                }),
            ))
            .id();
        let bar = commands
            .spawn((
                Node {
                    width: px(5),
                    height: percent(100),
                    ..default()
                },
                BackgroundColor(if selected { ACCENT } else { Color::NONE }),
            ))
            .id();
        let col = commands
            .spawn(Node {
                flex_direction: FlexDirection::Column,
                margin: UiRect::left(px(18)),
                ..default()
            })
            .add_children(&[name, hint_e])
            .id();
        let row = commands
            .spawn((
                *e,
                Interaction::default(),
                Node {
                    width: percent(100),
                    min_height: px(52),
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(if selected {
                    Color::srgba(1.0, 1.0, 1.0, 0.10)
                } else {
                    Color::srgba(1.0, 1.0, 1.0, 0.03)
                }),
            ))
            .add_children(&[bar, col])
            .id();
        kids.push(row);
    }
    let panel = commands
        .spawn((
            Node {
                width: px(560),
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
                padding: UiRect::all(px(24)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.05, 0.09, 0.92)),
        ))
        .add_children(&kids)
        .id();
    commands
        .spawn((
            PauseUi,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.01, 0.02, 0.04, 0.55)),
            GlobalZIndex(500),
        ))
        .add_children(&[panel]);
}

/// Essai automatique : `--retour-menu-apres <s>` revient au menu après ce nombre de secondes de vol.
fn auto_return(
    time: Res<Time>,
    mut clock: ResMut<Clock>,
    mut pause: ResMut<Pause>,
    intro: Option<Res<FlightIntro>>,
    mut next: ResMut<NextState<AppState>>,
) {
    if intro.is_some() {
        return;
    }
    pause.age += time.delta_secs();
    let args: Vec<String> = std::env::args().collect();
    // Essai : `--ouvrir-pause <s>` ouvre le menu de pause après ce nombre de secondes de vol.
    if let Some(i) = args.iter().position(|a| a == "--ouvrir-pause")
        && let Some(s) = args.get(i + 1).and_then(|v| v.parse::<f32>().ok())
        && pause.age > s
        && !pause.open
        && !pause.auto_opened
    {
        pause.auto_opened = true;
        close_or_open(&mut pause, &mut clock);
    }
    if let Some(i) = args.iter().position(|a| a == "--retour-menu-apres")
        && let Some(s) = args.get(i + 1).and_then(|v| v.parse::<f32>().ok())
        && pause.age > s
    {
        pause.age = f32::NEG_INFINITY;
        next.set(AppState::Menu);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::Quality;

    #[test]
    fn le_menu_de_pause_commence_par_reprendre_et_finit_par_quitter() {
        assert_eq!(ENTRIES[0], Entry::Resume);
        assert_eq!(*ENTRIES.last().unwrap(), Entry::Quit);
        assert!(ENTRIES.contains(&Entry::ToMenu));
    }

    #[test]
    fn la_pause_automatique_ne_s_ouvre_que_pour_un_vol_en_cours_et_interactif() {
        assert!(should_auto_pause(false, false, false, false));
        assert!(
            !should_auto_pause(true, false, false, false),
            "déjà ouverte"
        );
        assert!(
            !should_auto_pause(false, true, false, false),
            "pendant le chargement"
        );
        assert!(!should_auto_pause(false, false, true, false), "vol terminé");
        assert!(
            !should_auto_pause(false, false, false, true),
            "capture ou banc"
        );
    }

    #[test]
    fn les_etiquettes_ont_leurs_accents() {
        let g = GfxSettings::preset(Quality::Medium);
        let (a, _) = label(Entry::Quality, &g, false, AudioCfg::default());
        assert!(a.contains("Qualité"));
        let (b, _) = label(Entry::Fullscreen, &g, true, AudioCfg::default());
        assert!(b.contains("plein écran"));
    }
}
