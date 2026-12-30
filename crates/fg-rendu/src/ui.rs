//! Habillage commun de l'interface (menu, chargement, pause) : polices avec accents, palette, aides de construction.
//!
//! Polices : Barlow (SIL Open Font License, voir `assets/fonts/OFL-Barlow.txt`), qui contient les lettres accentuées du
//! français, contrairement à la police intégrée de Bevy.

use bevy::{ecs::system::SystemParam, prelude::*};

pub mod accueil;
pub mod affiche;
pub mod briefing;
pub mod carte;
pub mod globe;
pub mod graphismes;
pub mod hangar;
pub mod icones;
pub mod monde;
pub mod options_appareil;
pub mod reglages;
pub mod scene_hangar;
pub mod shell;
pub mod theme;
pub mod widgets;

pub const BG: Color = Color::srgb(0.03, 0.05, 0.09);
pub const ACCENT: Color = Color::srgb(1.0, 0.62, 0.15);
pub const ICE: Color = Color::srgb(0.62, 0.90, 1.0);
pub const GREEN: Color = Color::srgb(0.45, 0.90, 0.55);
pub const GREY: Color = Color::srgb(0.62, 0.66, 0.72);

/// Polices chargées une fois au démarrage.
#[derive(Resource, Clone)]
pub struct UiFonts {
    pub regular: Handle<Font>,
    pub medium: Handle<Font>,
    pub semibold: Handle<Font>,
    /// Étroite, pour les grands titres et les cadrans.
    pub condensed: Handle<Font>,
}

impl UiFonts {
    pub fn text(&self, face: &Handle<Font>, size: f32) -> TextFont {
        TextFont {
            font: FontSource::Handle(face.clone()),
            font_size: FontSize::Px(size),
            ..default()
        }
    }
}

static FONTS: std::sync::OnceLock<UiFonts> = std::sync::OnceLock::new();

/// Police et taille pour un texte d'interface : la graisse suit la taille (petit : normal, grand : gras). Avant le chargement
/// des polices (premières images), la police intégrée de Bevy.
pub fn face(size: f32) -> TextFont {
    match FONTS.get() {
        Some(f) => {
            let h = if size >= 40.0 {
                &f.condensed
            } else if size >= 21.0 {
                &f.semibold
            } else if size >= 16.0 {
                &f.medium
            } else {
                &f.regular
            };
            f.text(h, size)
        }
        None => TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
    }
}

pub fn plugin(app: &mut App) {
    // Les polices sont demandées dès la construction de l'application : un vol lancé en ligne de commande construit son
    // affichage dès la première image, avant les systèmes de démarrage.
    let assets = app.world().resource::<AssetServer>().clone();
    let fonts = UiFonts {
        regular: assets.load("fonts/Barlow-Regular.ttf"),
        medium: assets.load("fonts/Barlow-Medium.ttf"),
        semibold: assets.load("fonts/Barlow-SemiBold.ttf"),
        condensed: assets.load("fonts/BarlowCondensed-SemiBold.ttf"),
    };
    let _ = FONTS.set(fonts.clone());
    app.insert_resource(fonts)
        .add_systems(Update, (ecran_capture, graphismes::suivre))
        .add_plugins((
            widgets::plugin,
            affiche::plugin,
            shell::plugin,
            globe::plugin,
            nouvelle_interface,
        ));
}

/// État partagé que les écrans de la nouvelle interface lisent pour se construire.
#[derive(SystemParam)]
pub struct Ecrans<'w, 's> {
    pub fenetres: Query<'w, 's, &'static Window, With<bevy::window::PrimaryWindow>>,
    pub prep: Res<'w, shell::Preparation>,
    pub etat_carte: Res<'w, carte::EtatCarte>,
    pub etat_reglages: Res<'w, reglages::EtatReglages>,
    pub gfx: Res<'w, reglages::GfxMenu>,
    pub touches: Res<'w, crate::keybinds::Keybinds>,
    pub audio: Res<'w, crate::audio_cfg::AudioCfg>,
    pub pref: Res<'w, reglages::PrefInterface>,
    pub etat_briefing: Res<'w, briefing::EtatBriefing>,
    #[allow(dead_code)] // images conservées pour le rechargement des icônes
    pub images: ResMut<'w, Assets<Image>>,
}

/// Branche les écrans de la nouvelle interface (état `AppState::Interface`).
fn nouvelle_interface(app: &mut App) {
    use crate::AppState;
    use shell::Gestion;
    app.add_systems(
        OnEnter(AppState::Interface),
        scene_hangar::creer.after(shell::entrer),
    )
    .add_systems(
        Update,
        (
            accueil::gerer,
            accueil::glisser,
            carte::gerer,
            hangar::gerer,
            hangar::charger_portraits,
            reglages::gerer,
            reglages::capturer_touche,
            briefing::gerer,
            hangar::rotation_souris,
            carte::saisie_clavier,
            scene_hangar::appliquer_preparation,
            scene_hangar::piloter_vue,
        )
            .in_set(Gestion)
            .run_if(in_state(AppState::Interface)),
    );
}

/// Essai : `--ecran-capture <fichier> <secondes>` photographie la fenêtre (menu, chargement, pause… quel que soit l'état)
/// après ce délai, puis quitte. Sert aux captures d'écran de l'interface dans le README.
fn ecran_capture(
    mut commands: Commands,
    time: Res<Time>,
    mut step: Local<(u8, u32)>,
    mut cache: Local<Option<(String, f32)>>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    if cache.is_none() {
        let a: Vec<String> = std::env::args().collect();
        *cache = Some(
            a.iter()
                .position(|x| x == "--ecran-capture")
                .and_then(|i| Some((a.get(i + 1)?.clone(), a.get(i + 2)?.parse().ok()?)))
                .unwrap_or((String::new(), f32::INFINITY)),
        );
    }
    let (path, delay) = cache.clone().unwrap_or_default();
    if path.is_empty() {
        return;
    }
    match step.0 {
        0 if time.elapsed_secs() >= delay => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(path.clone()));
            step.0 = 1;
        }
        1 => {
            step.1 += 1;
            if step.1 > 30 && std::fs::metadata(&path).is_ok_and(|m| m.len() > 0) {
                println!("capture d'écran enregistrée : {path}");
                std::process::exit(0);
            }
            if step.1 > 900 {
                eprintln!("capture d'écran : fichier jamais écrit");
                std::process::exit(3);
            }
        }
        _ => {}
    }
}

/// Lissage exponentiel indépendant du nombre d'images par seconde : `rate` en 1/s.
pub fn approach(current: f32, target: f32, rate: f32, dt: f32) -> f32 {
    current + (target - current) * (1.0 - (-rate * dt).exp())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_lissage_converge_sans_depasser() {
        let mut x = 0.0;
        for _ in 0..600 {
            x = approach(x, 1.0, 6.0, 1.0 / 60.0);
            assert!((0.0..=1.0).contains(&x));
        }
        assert!(x > 0.999);
    }

    #[test]
    fn le_lissage_ne_depend_pas_de_la_cadence() {
        let (mut a, mut b) = (0.0, 0.0);
        for _ in 0..60 {
            a = approach(a, 1.0, 4.0, 1.0 / 60.0);
        }
        for _ in 0..240 {
            b = approach(b, 1.0, 4.0, 1.0 / 240.0);
        }
        assert!((a - b).abs() < 1e-4);
    }
}
