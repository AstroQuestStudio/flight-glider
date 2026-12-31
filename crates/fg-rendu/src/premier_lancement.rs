//! Accord et suivi du premier téléchargement avant la préparation du vol.
#![allow(deprecated)] // `Interaction` : voir menu.rs

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};

use crate::ign_stream::{self, SiteLease, SiteProgress};
use crate::ui::{ACCENT, BG, ICE, UiFonts};
use crate::{AppState, Args};

type DownloadResult = io::Result<SiteLease>;

#[derive(Resource)]
pub struct FirstDownload {
    args: Option<Args>,
    request: Option<Choice>,
    active: Option<Mutex<mpsc::Receiver<DownloadResult>>>,
    progress: Arc<SiteProgress>,
    cancel: Arc<AtomicBool>,
    error: Option<String>,
    ui: Entity,
    proof: Option<std::ffi::OsString>,
    proof_at: f64,
}

impl Drop for FirstDownload {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

#[derive(Component, Clone, Copy)]
pub(crate) enum Choice {
    Download,
    Back,
}

#[derive(Component)]
pub(crate) struct Label;
#[derive(Component)]
pub(crate) struct DownloadLabel;
#[derive(Component)]
pub(crate) struct Fill;

pub fn propose(commands: &mut Commands, fonts: &UiFonts, args: &Args) -> bool {
    let Some((ident, _, _)) = &args.lancement.stream_site else {
        return false;
    };
    if ign_stream::is_cached(ident) {
        return false;
    }
    let site_name = crate::menu_map::parse_sites(crate::menu_map::AERODROMES)
        .into_iter()
        .find(|site| &site.ident == ident)
        .map_or_else(|| ident.clone(), |site| site.short_name());
    let title = commands
        .spawn((
            Text::new(format!("Données de vol · {site_name}")),
            fonts.text(&fonts.semibold, 32.0),
            TextColor(Color::WHITE),
        ))
        .id();
    let label = commands
        .spawn((
            Label,
            Text::default(),
            fonts.text(&fonts.medium, 20.0),
            TextColor(ICE),
        ))
        .id();
    let fill = commands
        .spawn((
            Fill,
            Node {
                width: percent(0),
                height: percent(100),
                ..default()
            },
            BackgroundColor(ACCENT),
        ))
        .id();
    let track = commands
        .spawn((
            Node {
                width: percent(100),
                height: px(8),
                ..default()
            },
            BackgroundColor(ICE.with_alpha(0.18)),
        ))
        .add_child(fill)
        .id();
    let download = button(commands, fonts, Choice::Download, "Télécharger et voler");
    let back = button(commands, fonts, Choice::Back, "Annuler");
    let actions = commands
        .spawn(Node {
            column_gap: px(14),
            ..default()
        })
        .add_children(&[download, back])
        .id();
    let panel = commands
        .spawn(Node {
            width: percent(86),
            max_width: px(720),
            flex_direction: FlexDirection::Column,
            row_gap: px(24),
            ..default()
        })
        .add_children(&[title, label, track, actions])
        .id();
    let ui = commands
        .spawn((
            crate::chargement::LoadingEntity,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(BG),
        ))
        .add_child(panel)
        .id();
    // Utilisé uniquement par le parcours hors écran lancé explicitement avec --vol-auto.
    let proof = std::env::args()
        .any(|a| a == "--vol-auto")
        .then(|| std::env::var_os("FG_CAPTURE_TELECHARGEMENT"))
        .flatten();
    commands.insert_resource(FirstDownload {
        args: Some(args.clone()),
        request: None,
        active: None,
        progress: default(),
        cancel: default(),
        error: None,
        ui,
        proof,
        proof_at: 0.0,
    });
    true
}

fn button(commands: &mut Commands, fonts: &UiFonts, choice: Choice, title: &str) -> Entity {
    let label = commands
        .spawn((
            Text::new(title),
            fonts.text(&fonts.semibold, 18.0),
            TextColor(Color::WHITE),
            Pickable::IGNORE,
        ))
        .id();
    let mut entity = commands.spawn((
        choice,
        Node {
            padding: UiRect::axes(px(18), px(12)),
            ..default()
        },
        BackgroundColor(Color::srgb(0.13, 0.23, 0.34)),
        Interaction::default(),
    ));
    entity.add_child(label);
    if matches!(choice, Choice::Download) {
        entity.insert(DownloadLabel);
    }
    entity.id()
}

pub fn tick(
    mut commands: Commands,
    mut state: ResMut<FirstDownload>,
    pressed: Query<(&Interaction, &Choice), Changed<Interaction>>,
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    assets: Res<AssetServer>,
    fonts: Res<UiFonts>,
    mut next: ResMut<NextState<AppState>>,
    mut labels: Query<&mut Text, (With<Label>, Without<DownloadLabel>)>,
    mut download_buttons: Query<&mut Node, (With<DownloadLabel>, Without<Fill>)>,
    mut fills: Query<&mut Node, With<Fill>>,
) {
    if let Some((_, choice)) = pressed.iter().find(|(i, _)| **i == Interaction::Pressed) {
        state.request = Some(*choice);
    }
    let auto = state.proof.is_some() && state.proof_at == 0.0;
    let choice = if keys.just_pressed(KeyCode::Escape) {
        Some(Choice::Back)
    } else if keys.just_pressed(KeyCode::Enter) || auto {
        Some(Choice::Download)
    } else {
        state.request.take()
    };
    match choice {
        Some(Choice::Back) => {
            state.cancel.store(true, Ordering::Relaxed);
            next.set(AppState::Menu);
            return;
        }
        Some(Choice::Download) if state.active.is_none() => {
            let (ident, lat, lon) = state
                .args
                .as_ref()
                .unwrap()
                .lancement
                .stream_site
                .clone()
                .unwrap();
            state.error = None;
            state.progress = default();
            let progress = Arc::clone(&state.progress);
            let cancel = Arc::clone(&state.cancel);
            let (tx, rx) = mpsc::channel();
            match std::thread::Builder::new()
                .name("données IGN".into())
                .spawn(move || {
                    let result = ign_stream::install_site(&ident, lat, lon, &cancel, &progress);
                    let _ = tx.send(result);
                }) {
                Ok(_) => state.active = Some(Mutex::new(rx)),
                Err(e) => state.error = Some(download_error(&e)),
            }
            if auto {
                state.proof_at = time.elapsed_secs_f64() + 1.0;
            }
        }
        _ => {}
    }

    if state.proof_at > 0.0
        && time.elapsed_secs_f64() >= state.proof_at
        && let Some(path) = state.proof.take()
    {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(std::path::PathBuf::from(path)));
    }
    let received = state
        .active
        .as_ref()
        .map(|rx| rx.lock().unwrap().try_recv());
    match received {
        Some(Ok(Ok(lease))) => {
            commands.entity(state.ui).despawn();
            crate::chargement::begin(
                &mut commands,
                state.args.take().unwrap(),
                &assets,
                &fonts,
                Some(lease),
            );
            commands.remove_resource::<FirstDownload>();
            return;
        }
        Some(Ok(Err(e))) => {
            eprintln!("Premier téléchargement : {e}");
            state.error = Some(download_error(&e));
            state.active = None;
        }
        Some(Err(mpsc::TryRecvError::Disconnected)) => {
            state.error = Some("Le téléchargement s’est interrompu. Réessayez.".into());
            state.active = None;
        }
        _ => {}
    }

    let total = state.progress.total.load(Ordering::Relaxed);
    let done = state.progress.done.load(Ordering::Relaxed);
    let mib = state.progress.bytes.load(Ordering::Relaxed) as f64 / (1024.0 * 1024.0);
    let detail = state.progress.detail.load(Ordering::Relaxed);
    let active = state.active.is_some();
    let text = if let Some(error) = &state.error {
        error.clone()
    } else if active && total == 0 {
        texte_preparation(detail)
    } else if active {
        format!("Téléchargement IGN · {done}/{total} fichiers · {mib:.1} Mio reçus")
    } else {
        format!(
            "Environ {} Mio à télécharger auprès de l’IGN.",
            ign_stream::ESTIMATED_SITE_MIB
        )
    };
    if let Ok(mut label) = labels.single_mut()
        && label.0 != text
    {
        label.0 = text;
    }
    if let Ok(mut button) = download_buttons.single_mut() {
        button.display = if active { Display::None } else { Display::Flex };
    }
    if let Ok(mut fill) = fills.single_mut() {
        fill.width = percent(100.0 * done as f32 / total.max(1) as f32);
    }
}

/// Ligne affichée tant que le nombre de fichiers du téléchargement principal n'est pas connu.
fn texte_preparation(detail: usize) -> String {
    match detail
        .checked_sub(1)
        .and_then(|i| ign_stream::DETAILS.get(i))
    {
        Some(nom) => format!(
            "Détails du terrain {detail}/{} · {nom}…",
            ign_stream::DETAILS.len()
        ),
        None => "Préparation du téléchargement…".into(),
    }
}

fn download_error(err: &io::Error) -> String {
    if err.kind() == io::ErrorKind::StorageFull {
        "Disque plein. Libérez de l’espace, puis reprenez le téléchargement.".into()
    } else {
        format!("Téléchargement interrompu. Réessayez. {err}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_preparation_nomme_l_etape_au_lieu_d_afficher_zero_sur_zero() {
        assert_eq!(texte_preparation(0), "Préparation du téléchargement…");
        assert_eq!(
            texte_preparation(1),
            "Détails du terrain 1/5 · photo proche du terrain…"
        );
        assert_eq!(texte_preparation(9), "Préparation du téléchargement…");
    }
}
