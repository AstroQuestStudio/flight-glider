//! Menu principal et réglages graphiques. Lancé quand le programme démarre **sans argument** (ou avec `--menu`) : une petite
//! fenêtre de menu (aucun terrain, aucune simulation) qui écrit les réglages dans `config/graphismes.txt` puis démarre le
//! simulateur dans un nouveau processus avec les bonnes options, et se ferme. Souris, ou flèches haut/bas + Entrée + Échap.
//!
//! La police de l'interface n'a pas les lettres accentuées : les libellés sont écrits sans accents.

// `Interaction` est marquée obsolète dans Bevy 0.20 mais reste le suivi de survol/clic de l'interface sans picking ; elle
// doit être insérée à la main (le composant `Button` a disparu).
#![allow(deprecated)]

use std::process::Command;

use bevy::prelude::*;

use crate::gfx::{GfxSettings, Quality};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Screen {
    Main,
    Settings,
}

/// Ce que fait un bouton.
#[derive(Component, Clone, Debug, PartialEq)]
enum Action {
    /// Démarre le simulateur avec ces options (le premier mot est une étiquette pour la barre d'état).
    Launch(&'static str, Vec<&'static str>),
    OpenSettings,
    Back,
    CycleQuality,
    CycleAa,
    ToggleSharpen,
    MicroLess,
    MicroMore,
    TreesLess,
    TreesMore,
    Quit,
}

#[derive(Resource)]
struct MenuState {
    screen: Screen,
    settings: GfxSettings,
    selected: usize,
    dirty: bool,
    /// Message affiché en bas (erreur de lancement, données absentes).
    status: String,
    data_present: bool,
}

#[derive(Component)]
struct MenuRoot;

const BG: Color = Color::srgb(0.07, 0.11, 0.18);
const BTN: Color = Color::srgb(0.14, 0.22, 0.34);
const BTN_HOVER: Color = Color::srgb(0.22, 0.36, 0.56);
const BTN_SELECTED: Color = Color::srgb(0.30, 0.50, 0.78);

/// Le menu s'ouvre sans argument, ou avec `--menu` (`--reglages` : directement sur les réglages) ; `--sans-menu` force le simulateur seul.
pub fn wanted() -> bool {
    let args: Vec<String> = std::env::args().skip(1).collect();
    !args.iter().any(|a| a == "--sans-menu")
        && (args.is_empty() || args.iter().any(|a| a == "--menu" || a == "--reglages"))
}

pub fn run() {
    let settings = GfxSettings::load(GfxSettings::preset(Quality::Medium));
    let data_present = std::path::Path::new("data/mnt").exists();
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "flight-glider : menu".into(),
                resolution: (1100u32, 720u32).into(),
                ..default()
            }),
            ..default()
        }))
        .insert_resource(ClearColor(BG))
        .insert_resource(MenuState {
            screen: if std::env::args().any(|a| a == "--reglages") {
                Screen::Settings
            } else {
                Screen::Main
            },
            settings,
            selected: 0,
            dirty: true,
            status: String::new(),
            data_present,
        })
        .add_systems(Startup, |mut c: Commands| {
            c.spawn(Camera2d);
        })
        .add_systems(Update, (rebuild, interact, keyboard).chain())
        .run();
}

/// Entrées du menu principal : (libellé, action).
fn main_entries(data: bool) -> Vec<(String, Action)> {
    let lyon: Vec<&'static str> = if data { vec!["--lyon"] } else { vec![] };
    let with = |extra: &[&'static str]| {
        let mut v = lyon.clone();
        v.extend_from_slice(extra);
        v
    };
    vec![
        (
            "Voler a Corbas : remorquage (planeur)".into(),
            Action::Launch("remorquage", with(&["--remorque", "--cap", "0"])),
        ),
        (
            "Voler en vol libre (thermiques)".into(),
            Action::Launch("vol libre", with(&[])),
        ),
        (
            "Formation : piloter le remorqueur".into(),
            Action::Launch(
                "formation",
                with(&["--formation", "standard", "--cap", "0"]),
            ),
        ),
        (
            "Poste de pilotage : decor seul".into(),
            Action::Launch(
                "decor",
                with(&["--remorque", "--cap", "0", "--view", "decor"]),
            ),
        ),
        ("Reglages graphiques".into(), Action::OpenSettings),
        ("Quitter".into(), Action::Quit),
    ]
}

fn settings_entries(s: &GfxSettings) -> Vec<(String, Action)> {
    vec![
        (
            format!("Qualite : {}   (suivant)", s.quality.name()),
            Action::CycleQuality,
        ),
        (
            format!("Anticrenelage : {}   (suivant)", s.aa.name()),
            Action::CycleAa,
        ),
        (
            format!(
                "Nettete adaptative : {}",
                if s.sharpen { "oui" } else { "non" }
            ),
            Action::ToggleSharpen,
        ),
        (
            format!("Detail fin du sol : {:.1}   (moins)", s.micro),
            Action::MicroLess,
        ),
        ("Detail fin du sol   (plus)".into(), Action::MicroMore),
        (
            format!("Distance des arbres : {:.0} m   (moins)", s.tree_radius),
            Action::TreesLess,
        ),
        ("Distance des arbres   (plus)".into(), Action::TreesMore),
        ("Retour".into(), Action::Back),
    ]
}

fn entries(state: &MenuState) -> Vec<(String, Action)> {
    match state.screen {
        Screen::Main => main_entries(state.data_present),
        Screen::Settings => settings_entries(&state.settings),
    }
}

/// Reconstruit l'interface quand l'état a changé.
fn rebuild(
    mut commands: Commands,
    mut state: ResMut<MenuState>,
    old: Query<Entity, With<MenuRoot>>,
) {
    if !state.dirty {
        return;
    }
    state.dirty = false;
    for e in &old {
        commands.entity(e).despawn();
    }
    let list = entries(&state);
    state.selected = state.selected.min(list.len().saturating_sub(1));
    let title = match state.screen {
        Screen::Main => "flight-glider",
        Screen::Settings => "Reglages graphiques",
    };
    let subtitle = match state.screen {
        Screen::Main => "Simulateur de vol a voile - IPSA Flight (Lyon)",
        Screen::Settings => "Les changements sont enregistres dans config/graphismes.txt",
    };
    let selected = state.selected;
    let status = if state.status.is_empty() {
        if state.data_present {
            "Donnees IGN (relief, photos, bati) : presentes".to_string()
        } else {
            "Donnees IGN absentes : terrain d'essai (voir tools/telecharger-*.ps1)".to_string()
        }
    } else {
        state.status.clone()
    };
    commands
        .spawn((
            Node {
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: px(10),
                ..default()
            },
            MenuRoot,
        ))
        .with_children(|root| {
            root.spawn((
                Text::new(title),
                TextFont {
                    font_size: FontSize::Px(54.0),
                    ..default()
                },
                TextColor(Color::srgb(0.92, 0.96, 1.0)),
            ));
            root.spawn((
                Text::new(subtitle),
                TextFont {
                    font_size: FontSize::Px(20.0),
                    ..default()
                },
                TextColor(Color::srgb(0.62, 0.72, 0.86)),
                Node {
                    margin: UiRect::bottom(px(24)),
                    ..default()
                },
            ));
            for (i, (label, action)) in list.into_iter().enumerate() {
                root.spawn((
                    Interaction::None,
                    Node {
                        width: px(520),
                        height: px(46),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(if i == selected { BTN_SELECTED } else { BTN }),
                    action,
                ))
                .with_children(|b| {
                    b.spawn((
                        Text::new(label),
                        TextFont {
                            font_size: FontSize::Px(22.0),
                            ..default()
                        },
                        TextColor(Color::WHITE),
                    ));
                });
            }
            root.spawn((
                Text::new(status),
                TextFont {
                    font_size: FontSize::Px(16.0),
                    ..default()
                },
                TextColor(Color::srgb(0.62, 0.72, 0.86)),
                Node {
                    margin: UiRect::top(px(24)),
                    ..default()
                },
            ));
        });
}

/// Applique une action ; renvoie vrai si l'interface doit être reconstruite.
fn apply(state: &mut MenuState, action: &Action) -> bool {
    match action {
        Action::Launch(label, args) => {
            state.settings.save();
            match std::env::current_exe().and_then(|exe| {
                Command::new(exe)
                    .args(args.iter().copied().chain(["--sans-menu"]))
                    .spawn()
            }) {
                Ok(_) => {
                    eprintln!("menu : lancement de « {label} »");
                    std::process::exit(0);
                }
                Err(e) => {
                    state.status = format!("Lancement impossible : {e}");
                    true
                }
            }
        }
        Action::OpenSettings => {
            state.screen = Screen::Settings;
            state.selected = 0;
            true
        }
        Action::Back => {
            state.settings.save();
            state.screen = Screen::Main;
            state.selected = 0;
            true
        }
        Action::CycleQuality => {
            state.settings = GfxSettings::preset(state.settings.quality.next());
            true
        }
        Action::CycleAa => {
            state.settings.aa = state.settings.aa.next();
            true
        }
        Action::ToggleSharpen => {
            state.settings.sharpen = !state.settings.sharpen;
            true
        }
        Action::MicroLess => {
            state.settings.micro = (state.settings.micro - 0.5).max(0.0);
            true
        }
        Action::MicroMore => {
            state.settings.micro = (state.settings.micro + 0.5).min(6.0);
            true
        }
        Action::TreesLess => {
            state.settings.tree_radius = (state.settings.tree_radius - 400.0).max(0.0);
            true
        }
        Action::TreesMore => {
            state.settings.tree_radius = (state.settings.tree_radius + 400.0).min(8_000.0);
            true
        }
        Action::Quit => {
            std::process::exit(0);
        }
    }
}

fn interact(
    mut state: ResMut<MenuState>,
    mut q: Query<(&Interaction, &Action, &mut BackgroundColor), Changed<Interaction>>,
) {
    for (i, a, mut bg) in &mut q {
        match i {
            Interaction::Pressed => {
                let a = a.clone();
                if apply(&mut state, &a) {
                    state.dirty = true;
                }
            }
            Interaction::Hovered => *bg = BackgroundColor(BTN_HOVER),
            Interaction::None => *bg = BackgroundColor(BTN),
        }
    }
}

fn keyboard(keys: Res<ButtonInput<KeyCode>>, mut state: ResMut<MenuState>) {
    let n = entries(&state).len();
    if n == 0 {
        return;
    }
    let mut moved = false;
    if keys.just_pressed(KeyCode::ArrowDown) {
        state.selected = (state.selected + 1) % n;
        moved = true;
    }
    if keys.just_pressed(KeyCode::ArrowUp) {
        state.selected = (state.selected + n - 1) % n;
        moved = true;
    }
    if keys.just_pressed(KeyCode::Escape) {
        if state.screen == Screen::Settings {
            state.settings.save();
            state.screen = Screen::Main;
            state.selected = 0;
            moved = true;
        } else {
            std::process::exit(0);
        }
    }
    if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter) {
        let a = entries(&state)[state.selected].1.clone();
        if apply(&mut state, &a) {
            moved = true;
        }
    }
    if moved {
        state.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::AaMode;

    #[test]
    fn le_menu_principal_propose_de_voler_regler_et_quitter() {
        for data in [true, false] {
            let m = main_entries(data);
            assert!(m.iter().any(|(_, a)| *a == Action::OpenSettings));
            assert!(m.iter().any(|(_, a)| *a == Action::Quit));
            let launches: Vec<&Vec<&str>> = m
                .iter()
                .filter_map(|(_, a)| match a {
                    Action::Launch(_, v) => Some(v),
                    _ => None,
                })
                .collect();
            assert!(launches.len() >= 3);
            // Les données IGN ne sont demandées (`--lyon`) que si elles sont présentes.
            assert_eq!(launches.iter().all(|v| v.contains(&"--lyon")), data);
        }
    }

    #[test]
    fn les_libelles_sont_sans_accent_et_les_reglages_se_changent() {
        let s = GfxSettings::preset(Quality::Medium);
        for (label, _) in main_entries(true).iter().chain(settings_entries(&s).iter()) {
            assert!(label.is_ascii(), "{label}");
        }
        let mut st = MenuState {
            screen: Screen::Settings,
            settings: s.clone(),
            selected: 0,
            dirty: false,
            status: String::new(),
            data_present: true,
        };
        assert!(apply(&mut st, &Action::CycleAa));
        assert_ne!(st.settings.aa, s.aa);
        assert!(apply(&mut st, &Action::MicroMore));
        assert!(st.settings.micro > s.micro);
        for _ in 0..40 {
            apply(&mut st, &Action::MicroLess);
            apply(&mut st, &Action::TreesLess);
        }
        assert_eq!(st.settings.micro, 0.0);
        assert_eq!(st.settings.tree_radius, 0.0);
        assert!(AaMode::ALL.contains(&st.settings.aa));
    }
}
