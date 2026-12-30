//! L'instructeur à bord dans le jeu : la réplique en sous-titre et à voix haute. Ce qu'il dit et quand vient de
//! `fg_sim::instructeur`. `--sans-instructeur` le fait taire, `--sans-voix` garde le texte seul.

use bevy::prelude::*;
use fg_sim::fg_base::DVec3;
use fg_sim::instructeur::{Contexte, Instructeur};
use fg_sim::{Snapshot, Status};

use crate::voix::Voix;

/// Temps d'affichage d'une réplique (s réelles).
const AFFICHAGE_S: f32 = 7.0;

#[derive(Component)]
pub struct Bandeau;

#[derive(Component)]
pub struct Replique;

#[derive(Default)]
pub struct Etat {
    coeur: Instructeur,
    voix: Voix,
    /// Temps de simulation de la dernière observation.
    vu: f64,
    reste: f32,
}

pub fn setup(mut commands: Commands) {
    let texte = commands
        .spawn((
            Replique,
            Text::new(""),
            crate::ui::face(19.0),
            TextColor(Color::WHITE),
        ))
        .id();
    commands
        .spawn((
            Bandeau,
            Node {
                position_type: PositionType::Absolute,
                bottom: px(244),
                left: percent(24),
                right: percent(24),
                justify_content: JustifyContent::Center,
                padding: UiRect::axes(px(16), px(8)),
                border_radius: BorderRadius::all(px(12)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.05, 0.09, 0.78)),
            Visibility::Hidden,
            Pickable::IGNORE,
        ))
        .add_children(&[texte]);
}

pub fn update(
    time: Res<Time>,
    clock: Res<crate::Clock>,
    args: Res<crate::Args>,
    hud: Res<crate::hud::HudState>,
    mut etat: Local<Etat>,
    mut bandeau: Query<&mut Visibility, With<Bandeau>>,
    mut texte: Query<&mut Text, With<Replique>>,
) {
    if args.no_instructor || args.lancement.tug_pilot {
        return;
    }
    let s: &Snapshot = &clock.cur;
    // Vol relancé : on repart de zéro, sauf la voix.
    if s.time < etat.vu {
        etat.coeur = Instructeur::default();
        etat.vu = 0.0;
        etat.reste = 0.0;
    }
    let dt = s.time - etat.vu;
    if !clock.paused && dt >= 0.1 {
        etat.vu = s.time;
        if s.status == Status::Flying {
            let v_decrochage = clock
                .sim
                .rigid
                .as_ref()
                .map_or(19.0, |r| r.frame.stall_speed(1.0));
            let (x, y) = (s.pos.x, s.pos.y);
            let buses = clock
                .sim
                .atmo
                .buses_in((x - 1_200.0, y - 1_200.0, x + 1_200.0, y + 1_200.0), s.time)
                .into_iter()
                .min_by(|a, b| {
                    (a.x - x)
                        .hypot(a.y - y)
                        .total_cmp(&(b.x - x).hypot(b.y - y))
                })
                .map(|b| DVec3::new(b.x, b.y, 0.0));
            let poussiere = clock
                .sim
                .atmo
                .poussieres_in((x - 2_000.0, y - 2_000.0, x + 2_000.0, y + 2_000.0), s.time)
                .into_iter()
                // Les plus petits ne se voient pas d'en haut.
                .filter(|p| p.hauteur > 30.0 && p.force > 0.5)
                .min_by(|a, b| {
                    (a.x - x)
                        .hypot(a.y - y)
                        .total_cmp(&(b.x - x).hypot(b.y - y))
                })
                .map(|p| DVec3::new(p.x, p.y, 0.0));
            let ctx = Contexte {
                v_decrochage,
                terrain: DVec3::ZERO,
                buses,
                poussiere,
            };
            if let Some(p) = etat.coeur.observe(s, &ctx, dt) {
                if !args.no_voice && args.capture.is_none() {
                    etat.voix.dire(&p.texte);
                }
                for mut t in &mut texte {
                    t.0.clone_from(&p.texte);
                }
                etat.reste = AFFICHAGE_S;
            }
        }
    }
    etat.reste -= time.delta_secs();
    for mut v in &mut bandeau {
        v.set_if_neq(if etat.reste > 0.0 && hud.visible {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}
