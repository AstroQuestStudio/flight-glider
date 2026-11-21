//! Affichage tête haute : instruments en texte pour l'instant.

use bevy::prelude::*;

use crate::{Clock, scene::CamMode};
use fg_sim::fg_base::DT;

#[derive(Resource)]
pub struct HudState {
    pub visible: bool,
    fps: f64,
}

impl Default for HudState {
    fn default() -> Self {
        Self {
            visible: true,
            fps: 60.0,
        }
    }
}

#[derive(Component)]
pub struct HudMain;
#[derive(Component)]
pub struct HudHelp;

pub fn setup(mut commands: Commands) {
    commands.spawn((
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(20.0),
            ..default()
        },
        TextColor(Color::srgb(0.05, 0.08, 0.12)),
        Node {
            position_type: PositionType::Absolute,
            top: px(12),
            left: px(14),
            ..default()
        },
        HudMain,
    ));
    commands.spawn((
        Text::new(
            "A/D : inclinaison   W/S : piquer/cabrer   Q/E : palonnier   Espace : aerofreins\n\
             C : camera   P : pause   +/- : vitesse du temps   R : recommencer   H : masquer",
        ),
        TextFont {
            font_size: FontSize::Px(15.0),
            ..default()
        },
        TextColor(Color::srgb(0.05, 0.08, 0.12)),
        Node {
            position_type: PositionType::Absolute,
            bottom: px(10),
            left: px(14),
            ..default()
        },
        HudHelp,
    ));
}

pub fn update(
    clock: Res<Clock>,
    time: Res<Time>,
    mode: Res<CamMode>,
    mut hud: ResMut<HudState>,
    mut main: Query<(&mut Text, &mut Visibility), (With<HudMain>, Without<HudHelp>)>,
    mut help: Query<&mut Visibility, (With<HudHelp>, Without<HudMain>)>,
) {
    let d = time.delta_secs_f64();
    if d > 0.0 {
        hud.fps += (1.0 / d - hud.fps) * 0.05;
    }
    let vis = if hud.visible {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for mut v in &mut help {
        *v = vis;
    }
    let s = &clock.cur;
    for (mut text, mut v) in &mut main {
        *v = vis;
        let compass = (90.0 - s.heading.to_degrees()).rem_euclid(360.0);
        let secs = s.time as u64;
        // Vitesse indiquée : celle que lit le pilote et à laquelle le planeur décroche, quelle que soit l'altitude.
        let sigma =
            fg_sim::fg_base::geo::isa::density(s.pos.z.max(0.0)) / fg_sim::fg_base::geo::isa::RHO0;
        let ias = s.airspeed * sigma.sqrt();
        let etat = match s.status {
            fg_sim::fg_vol::Status::Landed => "   POSE",
            fg_sim::fg_vol::Status::Crashed => "   ACCIDENT - R pour recommencer",
            fg_sim::fg_vol::Status::Flying if s.attached < 0.5 => "   DECROCHAGE !",
            fg_sim::fg_vol::Status::Flying if s.attached < 0.9 => "   ALERTE DECROCHAGE",
            fg_sim::fg_vol::Status::Flying => "",
        };
        // Ligne de remorquage : remorqueur, tension du câble, état.
        let remorque = match s.tow {
            Some(tow) => {
                let etat = match tow.status {
                    fg_sim::TowStatus::Attached if tow.tension < 30.0 => "mou",
                    fg_sim::TowStatus::Attached => "tendu",
                    fg_sim::TowStatus::Released => "LARGUE",
                    fg_sim::TowStatus::Broken => "ROMPU",
                };
                format!(
                    "\nREMORQUAGE {}   TENSION {:>4.0} N ({} % du faible maillon)   cable {}   L : larguer",
                    tow.tug_kind.name(),
                    tow.tension,
                    (tow.tension / 60.0).round(),
                    etat
                )
            }
            None => String::new(),
        };
        text.0 = format!(
            "VI {:>4.0} km/h    ALT {:>5.0} m    SOL {:>5.0} m{}\n\
             VARIO {:>+5.1} m/s    TE {:>+5.1}    AIR {:>+5.1}    G {:>4.2}    INCIDENCE {:>+4.1}\n\
             INCL {:>+4.0}   CAP {:>3.0}   {:02}:{:02}:{:02}   x{}{}   {:.0} i/s   cam {}",
            ias * 3.6,
            s.pos.z,
            s.agl,
            etat,
            s.vario,
            s.te_vario,
            s.air_w,
            s.load_factor,
            s.alpha.to_degrees(),
            s.bank.to_degrees(),
            compass,
            secs / 3600 % 24,
            secs / 60 % 60,
            secs % 60,
            clock.speed,
            if clock.paused { " PAUSE" } else { "" },
            hud.fps,
            mode.label(),
        );
        text.0.push_str(&remorque);
    }
    let _ = DT;
}
