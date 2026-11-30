//! Affichage tête haute : instruments en texte pour l'instant.

use bevy::prelude::*;

use crate::{Clock, scene::CamMode};
use fg_sim::fg_base::DT;

#[derive(Resource)]
pub struct HudState {
    pub visible: bool,
    fps: f64,
}

impl HudState {
    pub fn new(visible: bool) -> Self {
        Self {
            visible,
            ..Self::default()
        }
    }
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
             C : camera   P : pause   +/- : vitesse du temps   R : recommencer   H : masquer   O : ascendances   F5/F6/F7 : qualite/anticrenelage/nettete",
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

/// La police du HUD n'a pas les lettres accentuées : on les remplace par leur lettre de base.
pub(crate) fn ascii(s: &str) -> String {
    s.replace('°', " deg")
        .chars()
        .map(|c| match c {
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'à' | 'â' | 'ä' => 'a',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'É' | 'È' | 'Ê' => 'E',
            'À' => 'A',
            '’' | '«' | '»' => '\'',
            '–' | '—' => '-',
            c => c,
        })
        .collect()
}

pub fn update(
    clock: Res<Clock>,
    time: Res<Time>,
    mode: Res<CamMode>,
    args: Res<crate::Args>,
    audio: Res<crate::vario_audio::VarioAudio>,
    training: Res<crate::TowTraining>,
    lan: Res<crate::lan_play::Lan>,
    mut hud: ResMut<HudState>,
    mut main: Query<(&mut Text, &mut Visibility), (With<HudMain>, Without<HudHelp>)>,
    mut help: Query<&mut Visibility, (With<HudHelp>, Without<HudMain>)>,
) {
    let _prof = crate::prof::scope("hud::update");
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
            fg_sim::fg_vol::Status::Crashed => match s.failure {
                Some(fg_sim::fg_vol::rigid::Failure::Overload) => {
                    "   RUPTURE DES AILES (surcharge) - R pour recommencer"
                }
                Some(fg_sim::fg_vol::rigid::Failure::Flutter) => {
                    "   FLOTTEMENT (survitesse) - R pour recommencer"
                }
                _ => "   ACCIDENT - R pour recommencer",
            },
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
        // Ligne du moto-planeur : mât, régime, gaz, carburant, température, alertes.
        let moteur = match s.power {
            Some(p) => {
                use fg_sim::fg_vol::powerplant::{EngineState, MastState};
                let mat = match p.mast_state {
                    MastState::Retracted => "rentre",
                    MastState::Extending => "sort...",
                    MastState::Extended => "sorti",
                    MastState::Retracting => "rentre...",
                    MastState::Jammed => "COINCE",
                };
                let etat = match p.engine {
                    EngineState::Off => "arrete",
                    EngineState::Starting(_) => "demarre...",
                    EngineState::Running => "marche",
                    EngineState::Seized => "GRIPPE",
                };
                let mut alertes = String::new();
                if p.alerts.overheat {
                    alertes.push_str("  SURCHAUFFE");
                }
                if p.alerts.fuel_out {
                    alertes.push_str("  PLUS DE CARBURANT");
                }
                format!(
                    "\nMOTEUR {} / mat {} ({:.0} %)   {:>4.0} tr/min   gaz {:>3.0} %   carburant {:>4.1} L   temp {:>3.0} C{}   M mat  I contact  U/J gaz",
                    etat,
                    mat,
                    p.mast * 100.0,
                    p.rpm,
                    p.throttle * 100.0,
                    p.fuel_l,
                    p.temp_c,
                    alertes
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
        text.0.push_str(&format!(
            "\nVOLETS {:>+4.1}   TRAIN {}   MASSE {:>4.0} kg{}   F/G volets  T train  Y vidange  V son  K mode : {}",
            s.flap,
            if s.gear > 0.5 { "sorti" } else { "RENTRE" },
            s.mass_kg,
            if s.mass_kg > 540.0 { " (eau)" } else { "" },
            audio.label(),
        ));
        if args.tug_pilot {
            text.0.push_str(
                "\nVOUS PILOTEZ LE REMORQUEUR : A/D virage, W/S tangage, U/J gaz, L largage ; instructeur : 1 largage du planeur, 2 baisse de gaz",
            );
        }
        if let Some(l) = lan.label() {
            text.0.push_str(&format!(
                "
{l}"
            ));
        }
        if let Some(tr) = &training.0 {
            let r = tr.rapport();
            text.0.push_str(&format!(
                "
FORMATION : note {:.0}/100",
                r.note
            ));
            // Séance terminée (largage, rupture) : les trois remarques les plus graves, sans accents (police du HUD).
            if tr.metriques().largage != fg_sim::training::Largage::EnCours {
                for x in r.remarques.iter().take(3) {
                    text.0.push_str(&format!(
                        "
  - {}",
                        ascii(&x.texte)
                    ));
                }
            }
        }
        text.0.push_str(&remorque);
        text.0.push_str(&moteur);
    }
    let _ = DT;
}
