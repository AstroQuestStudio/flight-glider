//! Affichage tête haute : le paysage d'abord. Vitesse, variomètre et altitude en bas au centre, cap en haut, retour au
//! terrain en haut à droite, sans aucun fond ; l'ombre portée des chiffres suffit à les lire sur le ciel comme sur le sol.
//! Fiche (remorquage, moteur, formation, réseau) en haut à gauche, aide et état détaillé sur `F1`. `H` masque tout.

use bevy::prelude::*;

use crate::menu_data::fr;
use crate::ui::{ACCENT, GREEN, ICE, face};
use crate::{Clock, scene::CamMode};

#[derive(Resource)]
pub struct HudState {
    pub visible: bool,
    pub help_visible: bool,
    /// Annonce passagère et l'instant où elle a été faite.
    pub annonce: Option<(&'static str, std::time::Instant)>,
    /// Effacé le temps du menu de pause, sans toucher au choix du joueur (`visible`).
    pub masque: bool,
    fps: f64,
}

impl HudState {
    fn affiche(&self) -> bool {
        self.visible && !self.masque
    }

    /// Images par seconde, lissées.
    pub fn ips(&self) -> f64 {
        self.fps
    }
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
            help_visible: false,
            annonce: None,
            masque: false,
            fps: 60.0,
        }
    }
}

/// Tout ce que `H` masque.
#[derive(Component)]
pub struct HudRoot;

/// La rangée vitesse, vario, altitude.
#[derive(Component)]
pub struct RangeeBasse;

/// Au poste d'un cockpit détaillé, les chiffres se rangent en colonne à droite pour laisser voir la planche.
pub fn ecarter_de_la_planche(
    mode: Res<CamMode>,
    fidele: Option<Res<crate::cockpit_view::CockpitFidele>>,
    mut rangee: Query<&mut Node, With<RangeeBasse>>,
) {
    let colonne = *mode == CamMode::Cockpit && fidele.is_some();
    for mut n in &mut rangee {
        let (sens, alignement, ecart) = if colonne {
            (FlexDirection::Column, AlignItems::FlexEnd, px(10))
        } else {
            (FlexDirection::Row, AlignItems::FlexEnd, px(44))
        };
        if n.flex_direction != sens {
            n.flex_direction = sens;
            n.align_items = alignement;
            n.row_gap = ecart;
            n.padding.right = if colonne { px(18) } else { px(0) };
        }
    }
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum Gauge {
    Speed,
    Altitude,
    Vario,
    Heading,
    Nav,
}

#[derive(Component)]
pub struct GaugeValue(pub Gauge);
#[derive(Component)]
pub struct GaugeSub(pub Gauge);
#[derive(Component)]
pub struct AlertText;
#[derive(Component)]
pub struct InfoPanel;
#[derive(Component)]
pub struct InfoText;
#[derive(Component)]
pub struct StatusText;
#[derive(Component)]
pub struct HelpOverlay;
#[derive(Component)]
pub struct HelpOverlayText;
#[derive(Component)]
pub struct HoverBanner;
#[derive(Component)]
pub struct HoverBannerText;

const PANEL: Color = Color::srgba(0.02, 0.04, 0.07, 0.34);
const SOFT: Color = Color::srgb(0.86, 0.91, 0.97);
const RED: Color = Color::srgb(1.0, 0.36, 0.30);

/// Aide des touches, montrée avec `F1`.
const HELP: &str = "F1 aide   ·   C caméra   ·   Retour arrière : 10 s plus tôt   ·   P pause   ·   +/− temps   ·   O ascendances   ·   H masquer   ·   F5/F6/F7 image   ·   Échap menu";

fn ombre() -> TextShadow {
    TextShadow {
        offset: Vec2::new(0.0, 1.5),
        color: Color::srgba(0.0, 0.0, 0.0, 0.85),
    }
}

/// Un instrument sans fond : nom, valeur, précision. `taille` est celle de la valeur.
fn gauge_cell(
    commands: &mut Commands,
    label: &str,
    g: Gauge,
    taille: f32,
    align: AlignItems,
) -> Entity {
    let name = commands
        .spawn((Text::new(label), face(12.0), TextColor(ICE), ombre()))
        .id();
    let value = commands
        .spawn((
            GaugeValue(g),
            Text::new("--"),
            face(taille),
            TextColor(Color::WHITE),
            ombre(),
        ))
        .id();
    let sub = commands
        .spawn((
            GaugeSub(g),
            Text::new(""),
            face(13.0),
            TextColor(SOFT),
            ombre(),
        ))
        .id();
    commands
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            align_items: align,
            min_width: px(150),
            ..default()
        })
        .add_children(&[name, value, sub])
        .id()
}

pub fn setup(mut commands: Commands) {
    let c = AlignItems::Center;
    let cells = [
        gauge_cell(&mut commands, "VITESSE  km/h", Gauge::Speed, 46.0, c),
        gauge_cell(&mut commands, "VARIO  m/s", Gauge::Vario, 66.0, c),
        gauge_cell(&mut commands, "ALTITUDE  m", Gauge::Altitude, 46.0, c),
    ];
    commands
        .spawn((
            HudRoot,
            RangeeBasse,
            Node {
                position_type: PositionType::Absolute,
                bottom: px(22),
                width: percent(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::FlexEnd,
                column_gap: px(44),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .add_children(&cells);

    // Cap, en haut au centre.
    let cap = gauge_cell(&mut commands, "CAP", Gauge::Heading, 30.0, c);
    commands
        .spawn((
            HudRoot,
            Node {
                position_type: PositionType::Absolute,
                top: px(12),
                width: percent(100),
                justify_content: JustifyContent::Center,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .add_children(&[cap]);

    // Retour au terrain, en haut à droite.
    let nav = gauge_cell(
        &mut commands,
        "FINESSE",
        Gauge::Nav,
        30.0,
        AlignItems::FlexEnd,
    );
    commands
        .spawn((
            HudRoot,
            Node {
                position_type: PositionType::Absolute,
                top: px(12),
                right: px(18),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .add_children(&[nav]);

    // Bandeau d'alerte, au centre sous le cap.
    let alert = commands
        .spawn((
            AlertText,
            Text::new(""),
            face(34.0),
            TextColor(RED),
            ombre(),
            Node {
                padding: UiRect::axes(px(22), px(6)),
                border_radius: BorderRadius::all(px(12)),
                ..default()
            },
            BackgroundColor(PANEL),
            Visibility::Hidden,
        ))
        .id();
    commands
        .spawn((
            HudRoot,
            Node {
                position_type: PositionType::Absolute,
                top: px(110),
                width: percent(100),
                justify_content: JustifyContent::Center,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .add_children(&[alert]);

    // Fiche d'informations (remorquage, moteur, formation, réseau), en haut à gauche ; masquée quand elle est vide.
    let info = commands
        .spawn((
            InfoText,
            Text::new(""),
            face(15.0),
            TextColor(Color::WHITE),
            ombre(),
        ))
        .id();
    commands
        .spawn((
            InfoPanel,
            Node {
                position_type: PositionType::Absolute,
                top: px(14),
                left: px(14),
                max_width: px(430),
                padding: UiRect::axes(px(14), px(9)),
                border_radius: BorderRadius::all(px(12)),
                ..default()
            },
            BackgroundColor(PANEL),
            Visibility::Hidden,
        ))
        .add_children(&[info]);

    // Aide rapide (F1), au centre.
    let help_txt = commands
        .spawn((
            HelpOverlayText,
            Text::new(""),
            face(15.0),
            TextColor(Color::WHITE),
        ))
        .id();
    commands
        .spawn((
            HelpOverlay,
            Node {
                position_type: PositionType::Absolute,
                top: percent(28),
                left: percent(32),
                max_width: px(560),
                padding: UiRect::axes(px(22), px(18)),
                border_radius: BorderRadius::all(px(14)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.05, 0.09, 0.93)),
            Visibility::Hidden,
        ))
        .add_children(&[help_txt]);

    // État (pause, accélération ; détail complet avec F1), en bas à gauche.
    let status = commands
        .spawn((
            StatusText,
            Text::new(""),
            face(13.0),
            TextColor(SOFT),
            ombre(),
        ))
        .id();
    commands
        .spawn((
            HudRoot,
            Node {
                position_type: PositionType::Absolute,
                bottom: px(4),
                left: px(14),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .add_children(&[status]);

    // Info-bulle discrète de commande cockpit cliquable (active même en vue pure sans HUD).
    let hover_txt = commands
        .spawn((HoverBannerText, Text::new(""), face(15.0), TextColor(ICE)))
        .id();
    commands
        .spawn((
            HoverBanner,
            Node {
                position_type: PositionType::Absolute,
                bottom: px(196),
                left: percent(30),
                right: percent(30),
                justify_content: JustifyContent::Center,
                padding: UiRect::axes(px(14), px(6)),
                border_radius: BorderRadius::all(px(12)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.05, 0.09, 0.80)),
            Visibility::Hidden,
        ))
        .add_children(&[hover_txt]);
}

/// Réel signé à la française (`+1,5`, `−0,3` avec le vrai signe moins).
/// Roulage au sol (vitesse air sous la vitesse de décrochage, roues au sol) : l'incidence et la fraction
/// d'écoulement attaché n'ont alors aucun sens (incidence –177° à l'arrêt) et ne doivent pas déclencher d'alerte.
fn au_roulage(s: &fg_sim::Snapshot) -> bool {
    s.agl < 2.0 && s.airspeed < 12.0
}

fn signed(x: f64, decimals: usize) -> String {
    let s = fr(x.abs(), decimals);
    // Un zéro affiché (`0,0`) ne porte pas de signe.
    if s.chars().all(|c| c == '0' || c == ',') {
        format!("+{s}")
    } else if x < 0.0 {
        format!("−{s}")
    } else {
        format!("+{s}")
    }
}

/// Cap boussole (0 = nord, sens horaire) d'après le cap du cœur (0 = est, sens trigonométrique).
fn compass_deg(heading_rad: f64) -> f64 {
    (90.0 - heading_rad.to_degrees()).rem_euclid(360.0)
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct HudEnv<'w> {
    pub args: Res<'w, crate::Args>,
    pub fai: Option<Res<'w, crate::fai_task::FaiTask>>,
    pub keybinds: Res<'w, crate::keybinds::Keybinds>,
    pub inst: Option<Res<'w, crate::Instruments>>,
    pub salon: Option<Res<'w, crate::salon::SalonMode>>,
    pub academy: Option<Res<'w, crate::salon::AcademyState>>,
}

pub fn update(
    clock: Res<Clock>,
    time: Res<Time>,
    mode: Res<CamMode>,
    env: HudEnv,
    audio: Res<crate::vario_audio::VarioAudio>,
    training: Res<crate::TowTraining>,
    lan: Res<crate::lan_play::Lan>,
    end: Res<crate::bilan::EndTimer>,
    mut hud: ResMut<HudState>,
    mut roots: Query<&mut Visibility, (With<HudRoot>, Without<InfoPanel>, Without<AlertText>)>,
    mut panel: Query<&mut Visibility, (With<InfoPanel>, Without<HudRoot>, Without<AlertText>)>,
    mut values: Query<
        (&GaugeValue, &mut Text, &mut TextColor),
        (
            Without<GaugeSub>,
            Without<AlertText>,
            Without<InfoText>,
            Without<StatusText>,
        ),
    >,
    mut subs: Query<
        (&GaugeSub, &mut Text),
        (
            Without<GaugeValue>,
            Without<AlertText>,
            Without<InfoText>,
            Without<StatusText>,
        ),
    >,
    mut alert: Query<
        (&mut Text, &mut TextColor, &mut Visibility),
        (
            With<AlertText>,
            Without<GaugeValue>,
            Without<GaugeSub>,
            Without<InfoText>,
            Without<StatusText>,
            Without<HudRoot>,
            Without<InfoPanel>,
            Without<HoverBanner>,
        ),
    >,
    mut info: Query<
        &mut Text,
        (
            With<InfoText>,
            Without<GaugeValue>,
            Without<GaugeSub>,
            Without<AlertText>,
            Without<StatusText>,
        ),
    >,
    mut status: Query<
        &mut Text,
        (
            With<StatusText>,
            Without<GaugeValue>,
            Without<GaugeSub>,
            Without<AlertText>,
            Without<InfoText>,
        ),
    >,
) {
    let _prof = crate::prof::scope("hud::update");
    let d = time.delta_secs_f64();
    if d > 0.0 {
        hud.fps += (1.0 / d - hud.fps) * 0.05;
    }
    let vis = if hud.affiche() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for mut v in &mut roots {
        *v = vis;
    }
    let s = &clock.cur;
    // Vitesse indiquée : celle que lit le pilote et à laquelle le planeur décroche, quelle que soit l'altitude.
    let sigma =
        fg_sim::fg_base::geo::isa::density(s.pos.z.max(0.0)) / fg_sim::fg_base::geo::isa::RHO0;
    let ias = s.airspeed * sigma.sqrt();

    let wind = clock.sim.atmo.mean_wind(s.agl.max(0.0));
    let home_z = clock.sim.ground.height(0.0, 0.0);
    let mc = env.inst.as_ref().map_or(0.0, |i| i.0.mc_ms);
    let (nav_val, mut nav_sub, nav_col) = nav_summary(s.pos, s.vel, wind, home_z, mc);
    if let Some(ref f) = env.fai
        && let Some(sum) = f.hud_summary(s.pos.x, s.pos.y, s.time)
    {
        nav_sub = sum;
    }

    // Grands instruments.
    let ias_kmh = env.inst.as_ref().map_or(ias * 3.6, |i| i.0.ias_kmh);
    let qnh_alt = env.inst.as_ref().map_or(s.pos.z, |i| i.0.indicated_alt_m);
    let qnh_hpa = env.inst.as_ref().map_or(1013.25, |i| i.0.altimeter.qnh_hpa);
    for (g, mut t, mut c) in &mut values {
        let (text, color) = match g.0 {
            Gauge::Speed => (format!("{:.0}", ias_kmh), Color::WHITE),
            Gauge::Altitude => (format!("{:.0}", qnh_alt), Color::WHITE),
            Gauge::Vario => (
                signed(s.vario, 1),
                if s.vario > 0.2 {
                    GREEN
                } else if s.vario < -2.0 {
                    ACCENT
                } else {
                    Color::WHITE
                },
            ),
            Gauge::Heading => (format!("{:03.0}°", compass_deg(s.heading)), Color::WHITE),
            Gauge::Nav => (nav_val.clone(), nav_col),
        };
        if t.0 != text {
            t.0 = text;
        }
        c.0 = color;
    }
    for (g, mut t) in &mut subs {
        t.0 = match g.0 {
            Gauge::Speed if au_roulage(s) => "incidence —".to_string(),
            Gauge::Speed => format!("incidence {}°", signed(s.alpha.to_degrees(), 1)),
            Gauge::Altitude => format!("sol {:.0} m · QNH {:.0}", s.agl, qnh_hpa),
            Gauge::Vario => format!("TE {}   air {}", signed(s.te_vario, 1), signed(s.air_w, 1)),
            Gauge::Heading => format!(
                "inclinaison {}°   {} g",
                signed(s.bank.to_degrees(), 0),
                fr(s.load_factor, 2)
            ),
            Gauge::Nav => nav_sub.clone(),
        };
    }

    // Alerte (la plus grave d'abord).
    let (alert_text, alert_color) = match s.status {
        fg_sim::fg_vol::Status::Landed => ("POSÉ", GREEN),
        fg_sim::fg_vol::Status::Crashed => (
            match s.failure {
                Some(fg_sim::fg_vol::rigid::Failure::Overload) => {
                    "RUPTURE DES AILES (surcharge) · R pour recommencer"
                }
                Some(fg_sim::fg_vol::rigid::Failure::Flutter) => {
                    "FLOTTEMENT (survitesse) · R pour recommencer"
                }
                _ => "ACCIDENT · R pour recommencer",
            },
            RED,
        ),
        // Avant le premier pas de calcul l'instantané est vide : pas d'alerte à l'ouverture.
        fg_sim::fg_vol::Status::Flying if s.time <= 0.0 => ("", RED),
        fg_sim::fg_vol::Status::Flying if !au_roulage(s) && s.attached < 0.5 => {
            ("DÉCROCHAGE !", RED)
        }
        fg_sim::fg_vol::Status::Flying if !au_roulage(s) && s.attached < 0.9 => {
            ("ALERTE DÉCROCHAGE", ACCENT)
        }
        fg_sim::fg_vol::Status::Flying => {
            if let Some(i) = env.inst.as_ref()
                && matches!(
                    i.0.flarm.level,
                    fg_avionique::instruments::FlarmAlertLevel::Alarm
                )
            {
                ("ALARME TRAFIC !", RED)
            } else {
                ("", RED)
            }
        }
    };
    for (mut t, mut c, mut v) in &mut alert {
        if t.0 != alert_text {
            t.0 = alert_text.to_string();
        }
        c.0 = alert_color;
        // L'écran de bilan prend le relais de l'alerte de fin de vol.
        *v = if alert_text.is_empty() || end.0 >= crate::bilan::SHOW_DELAY {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }

    // Fiche d'informations : une ligne par sujet actif.
    let mut lines: Vec<String> = Vec::new();
    if let Some((texte, quand)) = hud.annonce
        && quand.elapsed().as_secs_f32() < 3.0
    {
        lines.push(texte.to_string());
    }
    if let Some(tow) = s.tow {
        let rel_key =
            crate::keybinds::key_label(env.keybinds.key(crate::keybinds::BindAction::Release));
        let ready_key =
            crate::keybinds::key_label(env.keybinds.key(crate::keybinds::BindAction::TowReady));
        let abort_key =
            crate::keybinds::key_label(env.keybinds.key(crate::keybinds::BindAction::TowAbort));
        match tow.phase {
            fg_sim::TowPhase::Parking
            | fg_sim::TowPhase::TugTaxi
            | fg_sim::TowPhase::HookCheck
            | fg_sim::TowPhase::SlackTakeup => {
                lines.push(format!(
                    "ATTELAGE {} · {} ({:.0} N) · [{abort_key}] Interrompre",
                    tow.tug_kind.name(),
                    tow.phase.label_fr(),
                    tow.tension,
                ));
            }
            fg_sim::TowPhase::CableFree => {
                lines.push(format!(
                    "ATTELAGE {} · {} · [{ready_key}] Attacher le câble · [{abort_key}] Interrompre",
                    tow.tug_kind.name(),
                    tow.phase.label_fr(),
                ));
            }
            fg_sim::TowPhase::ReadyForTakeoff => {
                lines.push(format!(
                    "ATTELAGE {} · {} ({:.0} N) · [{ready_key}] Départ remorqué · [{abort_key}] Interrompre",
                    tow.tug_kind.name(),
                    tow.phase.label_fr(),
                    tow.tension,
                ));
            }
            fg_sim::TowPhase::Aborted => {
                lines.push(format!(
                    "REMORQUAGE {} · {}",
                    tow.tug_kind.name(),
                    tow.phase.label_fr(),
                ));
            }
            fg_sim::TowPhase::Separation | fg_sim::TowPhase::TugReturn => {
                lines.push(format!(
                    "REMORQUEUR {} · {}",
                    tow.tug_kind.name(),
                    tow.phase.label_fr(),
                ));
            }
            _ => match tow.status {
                fg_sim::TowStatus::Attached => {
                    let etat = if tow.tension < 30.0 { "mou" } else { "tendu" };
                    lines.push(format!(
                        "REMORQUAGE {} · {} · câble {etat} ({:.0} N, {:.0} % du faible maillon) · {rel_key} larguer",
                        tow.tug_kind.name(),
                        tow.phase.label_fr(),
                        tow.tension,
                        (tow.tension / 60.0).round()
                    ));
                }
                fg_sim::TowStatus::Broken => {
                    lines.push(
                        "CÂBLE ROMPU · Gardez votre vitesse et préparez un atterrissage en sécurité."
                            .to_string(),
                    );
                }
                fg_sim::TowStatus::Released => {}
            },
        }
    }
    let train_rentrant = env
        .args
        .lancement
        .glider_kind()
        .capacites_simulees()
        .train_rentrant();
    if let Some(guide) = beginner_guidance(
        s,
        &clock.sim.atmo,
        env.fai.as_deref(),
        &env.keybinds,
        train_rentrant,
    ) {
        lines.push(guide);
    }
    if let Some(p) = s.power {
        use fg_sim::fg_vol::powerplant::{EngineState, MastState};
        let mat = match p.mast_state {
            MastState::Retracted => "rentré",
            MastState::Extending => "sort…",
            MastState::Extended => "sorti",
            MastState::Retracting => "rentre…",
            MastState::Jammed => "COINCÉ",
        };
        let etat = match p.engine {
            EngineState::Off => "arrêté",
            EngineState::Starting(_) => "démarre…",
            EngineState::Running => "en marche",
            EngineState::Seized => "GRIPPÉ",
        };
        let mut alertes = String::new();
        if p.alerts.overheat {
            alertes.push_str(" · SURCHAUFFE");
        }
        if p.alerts.fuel_out {
            alertes.push_str(" · PLUS DE CARBURANT");
        }
        lines.push(format!(
            "MOTEUR {etat} · mât {mat} ({:.0} %) · {:.0} tr/min · gaz {:.0} % · carburant {} L · {:.0} °C{alertes} · M mât, I contact, U/J gaz",
            p.mast * 100.0,
            p.rpm,
            p.throttle * 100.0,
            fr(p.fuel_l, 1),
            p.temp_c
        ));
    }
    if env.args.lancement.tug_pilot {
        lines.push(
            "VOUS PILOTEZ LE REMORQUEUR : A/D virage, W/S tangage, U/J gaz, L largage · instructeur : 1 largage du planeur, 2 baisse de gaz"
                .to_string(),
        );
    }
    if let Some(l) = lan.label() {
        lines.push(l);
    }
    if let Some(tr) = &training.0 {
        let r = tr.rapport();
        lines.push(format!("FORMATION : note {:.0} / 100", r.note));
        // Séance terminée (largage, rupture) : les trois remarques les plus graves.
        if tr.metriques().largage != fg_sim::training::Largage::EnCours {
            for x in r.remarques.iter().take(3) {
                lines.push(format!("  – {}", x.texte));
            }
        }
    }
    if let Some(salon) = &env.salon
        && salon.active
    {
        let rem = salon.remaining_s().ceil() as u64;
        let tow_att = s
            .tow
            .is_some_and(|t| t.status == fg_sim::TowStatus::Attached);
        lines.push(format!(
            "SALON {:02}:{:02} · {}",
            rem / 60,
            rem % 60,
            salon.tutorial_hint(s.agl, tow_att)
        ));
    }
    if let Some(ac) = &env.academy
        && (ac.lesson.is_some() || (s.agl < 1.5 && !ac.checklist.is_complete()))
    {
        let (done, total) = ac.checklist.counts();
        let title = ac.lesson.map_or("Prévol", |l| l.title());
        lines.push(format!(
            "ACADÉMIE ({title}) · checklist {done}/{total} · {}",
            ac.checklist.next_item_label()
        ));
    }
    for mut v in &mut panel {
        *v = if hud.affiche() && !lines.is_empty() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    for mut t in &mut info {
        let text = lines.join("\n");
        if t.0 != text {
            t.0 = text;
        }
    }

    // État : au repos, seulement la pause ou l'accélération (et le rappel de F1 au début). Tout le reste avec F1.
    let pause = if clock.paused {
        "PAUSE".to_string()
    } else if clock.speed != 1.0 {
        format!("temps ×{}", clock.speed)
    } else if s.time < 15.0 {
        "F1 aide  ·  Échap menu".to_string()
    } else {
        String::new()
    };
    let line = if hud.help_visible {
        let glider_kind = env.args.lancement.glider_kind();
        let proto_badge = if glider_kind.is_prototype()
            || env
                .args
                .lancement
                .tow
                .is_some_and(|t| crate::ac3d::towplane_ac_path(t).is_none())
        {
            "  ·  [PROTOTYPE]"
        } else {
            ""
        };
        let secs = s.time as u64;
        format!(
            "{:02}:{:02}:{:02}  ·  ×{}{}  ·  {:.0} i/s  ·  caméra {}  ·  volets {}  ·  train {}  ·  masse {:.0} kg{}  ·  vario sonore : {}{}\n{HELP}",
            secs / 3600 % 24,
            secs / 60 % 60,
            secs % 60,
            clock.speed,
            if clock.paused { " · PAUSE" } else { "" },
            hud.fps,
            mode.label(),
            signed(s.flap, 1),
            if s.gear > 0.5 { "sorti" } else { "RENTRÉ" },
            s.mass_kg,
            if s.mass_kg > 540.0 { " (eau)" } else { "" },
            audio.label(),
            proto_badge,
        )
    } else {
        pause
    };
    for mut t in &mut status {
        if t.0 != line {
            t.0 = line.clone();
        }
    }
}

pub fn update_hover_banner(
    mode: Res<CamMode>,
    hovered: Option<Res<crate::cockpit_view::HoveredCockpitControl>>,
    mut hover_banner: Query<&mut Visibility, With<HoverBanner>>,
    mut hover_text: Query<&mut Text, With<HoverBannerText>>,
) {
    let hover_label = hovered.as_deref().and_then(|h| h.label);
    for mut v in &mut hover_banner {
        *v = if hover_label.is_some() && matches!(*mode, CamMode::Cockpit | CamMode::Wool) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    if let Some(lbl) = hover_label {
        for mut t in &mut hover_text {
            if t.0 != lbl {
                t.0 = lbl.to_string();
            }
        }
    }
}

pub fn update_help(
    keys: Res<ButtonInput<KeyCode>>,
    keybinds: Res<crate::keybinds::Keybinds>,
    mut hud: ResMut<HudState>,
    mut help_panel: Query<&mut Visibility, With<HelpOverlay>>,
    mut help_text: Query<&mut Text, With<HelpOverlayText>>,
) {
    if keys.just_pressed(keybinds.key(crate::keybinds::BindAction::QuickHelp)) {
        hud.help_visible = !hud.help_visible;
    }
    let help_vis = if hud.help_visible {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    for mut v in &mut help_panel {
        if *v != help_vis {
            *v = help_vis;
        }
    }
    if hud.help_visible {
        use crate::keybinds::{BindAction, key_label};
        let k = |a: BindAction| key_label(keybinds.key(a));
        let txt = format!(
            "COMMANDES ({})\n{} / {}  Inclinaison    {} / {}  Piquer / Cabrer\n{} / {}  Palonnier      {}  Aérofreins\n{}  Larguer câble     {} / {}  Volets\n{}  Train   {}  Ballast   {}  Caméra   {}  Thermiques",
            keybinds.preset.display(),
            k(BindAction::RollLeft),
            k(BindAction::RollRight),
            k(BindAction::PitchDown),
            k(BindAction::PitchUp),
            k(BindAction::RudderLeft),
            k(BindAction::RudderRight),
            k(BindAction::Airbrakes),
            k(BindAction::Release),
            k(BindAction::FlapsLanding),
            k(BindAction::FlapsSpeed),
            k(BindAction::Gear),
            k(BindAction::Dump),
            k(BindAction::Camera),
            k(BindAction::Thermals),
        );
        for mut t in &mut help_text {
            if t.0 != txt {
                t.0 = txt.clone();
            }
        }
    }
}

/// Calculateur simplifié : finesse instantanée, retour au terrain de départ (origine du repère) par plané final
/// (polaire, MacCready, vent sur la route, altitude du terrain d'ARRIVÉE ; air supposé calme, relief intermédiaire ignoré).
pub fn nav_summary(
    pos: fg_sim::fg_base::DVec3,
    vel: fg_sim::fg_base::DVec3,
    wind: (f64, f64),
    home_z: f64,
    mc: f64,
) -> (String, String, Color) {
    let vh = vel.truncate().length();
    let (val, col) = if vh < 8.0 {
        ("--".to_string(), Color::WHITE)
    } else if vel.z < -0.15 {
        let ld = (vh / -vel.z).clamp(1.0, 99.0);
        (format!("{ld:.0}:1"), Color::WHITE)
    } else {
        ("ASC.".to_string(), GREEN)
    };
    let dist_m = pos.truncate().length();
    let dist_km = dist_m / 1000.0;
    let (qdm, along) = if dist_m > 10.0 {
        let (ux, uy) = (-pos.x / dist_m, -pos.y / dist_m);
        (
            (90.0_f64 - uy.atan2(ux).to_degrees()).rem_euclid(360.0),
            wind.0 * ux + wind.1 * uy,
        )
    } else {
        (0.0, 0.0)
    };
    let margin_m = fg_avionique::final_glide(dist_m, pos.z - home_z, along, 0.0, mc).arrival_height;
    let wind_kmh = wind.0.hypot(wind.1) * 3.6;
    let margin = if margin_m < -20_000.0 {
        "hors d'atteinte".to_string()
    } else {
        let sign = if margin_m >= 0.0 { "+" } else { "−" };
        format!("marge {sign}{:.0} m", margin_m.abs())
    };
    let sub =
        format!("Terrain {dist_km:.1} km au {qdm:03.0}° · {margin} · vent {wind_kmh:.0} km/h");
    (val, sub, col)
}

/// Direction relative en français naturel selon l'écart de cap (`delta_deg` dans `[-180, 180]`).
pub fn relative_turn_fr(delta_deg: f64) -> &'static str {
    if delta_deg.abs() < 12.0 {
        "tout droit"
    } else if delta_deg > 0.0 {
        "à droite"
    } else {
        "à gauche"
    }
}

/// Guidage débutant en français irréprochable : conseils contextuels (train, spirale, approche)
/// et cap conseillé vers la prochaine ascendance ou le point de virage FAI actif.
pub fn beginner_guidance(
    s: &fg_sim::Snapshot,
    atmo: &fg_sim::fg_atmo::Atmosphere,
    fai: Option<&crate::fai_task::FaiTask>,
    keybinds: &crate::keybinds::Keybinds,
    train_rentrant: bool,
) -> Option<String> {
    use crate::keybinds::{BindAction, key_label};
    if s.agl < 1.5 && s.vel.truncate().length() < 8.0 {
        return None;
    }
    if let Some(tow) = s.tow
        && tow.status == fg_sim::TowStatus::Attached
    {
        if s.agl > 350.0 {
            let k = key_label(keybinds.key(BindAction::Release));
            return Some(format!(
                "CONSEIL · Altitude de largage atteinte ({:.0} m) : appuyez sur {k} pour larguer le câble.",
                s.agl
            ));
        }
        return Some(
            "CONSEIL · Maintenez les ailes à plat et suivez l'avion remorqueur.".to_string(),
        );
    }
    let gear_key = key_label(keybinds.key(BindAction::Gear));
    if train_rentrant && s.gear > 0.5 && s.agl > 60.0 {
        return Some(format!(
            "CONSEIL · Rentrez le train d'atterrissage ({gear_key}) pour améliorer votre finesse."
        ));
    }
    if s.gear < 0.5 && s.agl < 150.0 {
        return Some(format!(
            "APPROCHE · Sortez le train ({gear_key}) et préparez votre prise de terrain."
        ));
    }
    let hdg_deg = (90.0_f64 - s.vel.y.atan2(s.vel.x).to_degrees()).rem_euclid(360.0);
    if s.vel.z > 0.75 {
        return Some(format!(
            "ASCENDANCE (+{} m/s) · Inclinez à 30° pour centrer et spiraler dans le thermique.",
            fr(s.vel.z, 1)
        ));
    }
    if let Some(task) = fai
        && let Some(tp) = task.current_tp()
    {
        let dx = tp.x_m - s.pos.x;
        let dy = tp.y_m - s.pos.y;
        let dist_km = dx.hypot(dy) / 1000.0;
        let brg = (90.0_f64 - dy.atan2(dx).to_degrees()).rem_euclid(360.0);
        let delta = (brg - hdg_deg + 540.0).rem_euclid(360.0) - 180.0;
        return Some(format!(
            "NAVIGATION · Visez {} : tournez {} (cap {:03.0}°, à {:.1} km).",
            tp.name,
            relative_turn_fr(delta),
            brg,
            dist_km
        ));
    }
    let rect = (
        s.pos.x - 5_000.0,
        s.pos.y - 5_000.0,
        s.pos.x + 5_000.0,
        s.pos.y + 5_000.0,
    );
    if let Some(best) = atmo
        .thermal_views_in(rect, s.time)
        .into_iter()
        .filter(|th| th.core_w >= 0.6)
        .min_by(|a, b| {
            let da = (a.x - s.pos.x).hypot(a.y - s.pos.y);
            let db = (b.x - s.pos.x).hypot(b.y - s.pos.y);
            da.total_cmp(&db)
        })
    {
        // Le cœur à viser est sur l'axe, à la hauteur du planeur.
        let (ax, ay) = atmo.axe_thermique(best.force, s.agl.max(0.0));
        let dx = best.x + ax - s.pos.x;
        let dy = best.y + ay - s.pos.y;
        let dist_km = dx.hypot(dy) / 1000.0;
        let brg = (90.0_f64 - dy.atan2(dx).to_degrees()).rem_euclid(360.0);
        let delta = (brg - hdg_deg + 540.0).rem_euclid(360.0) - 180.0;
        return Some(format!(
            "GUIDAGE · Thermique (+{} m/s) à {:.1} km {} (cap {:03.0}°).",
            fr(best.core_w, 1),
            dist_km,
            relative_turn_fr(delta),
            brg
        ));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nav_summary_calcule_finesse_et_retour_terrain() {
        let (v, sub, _) = nav_summary(
            fg_sim::fg_base::DVec3::new(10_000.0, 0.0, 1000.0),
            fg_sim::fg_base::DVec3::new(30.0, 0.0, -1.0),
            (5.0, 0.0),
            200.0,
            0.0,
        );
        assert_eq!(v, "30:1");
        assert!(sub.contains("10.0 km au 270°"), "{sub}");
        // Vent d'ouest de 18 km/h face au retour : la marge doit être moindre que par air calme.
        let calme = nav_summary(
            fg_sim::fg_base::DVec3::new(10_000.0, 0.0, 1000.0),
            fg_sim::fg_base::DVec3::new(30.0, 0.0, -1.0),
            (0.0, 0.0),
            200.0,
            0.0,
        )
        .1;
        let marge = |t: &str| {
            let v = t
                .split("marge ")
                .nth(1)
                .unwrap()
                .split(" m")
                .next()
                .unwrap();
            v.replace('−', "-").parse::<f64>().unwrap()
        };
        assert!(marge(&sub) < marge(&calme), "{sub} / {calme}");
    }

    #[test]
    fn le_roulage_n_est_pas_un_decrochage() {
        use fg_sim::{Scenario, Sim};
        let mut s = Sim::new(Scenario::demo()).snapshot();
        s.agl = 0.0;
        s.airspeed = 1.0;
        assert!(
            au_roulage(&s),
            "à l'arrêt au sol : pas d'alerte de décrochage"
        );
        s.agl = 150.0;
        s.airspeed = 8.0;
        assert!(
            !au_roulage(&s),
            "en l'air, même lent : l'alerte reste permise"
        );
        s.agl = 0.5;
        s.airspeed = 25.0;
        assert!(
            !au_roulage(&s),
            "roulage rapide (décollage) : l'alerte reste permise"
        );
    }

    #[test]
    fn direction_relative_et_conjugaison_debutant() {
        assert_eq!(relative_turn_fr(0.0), "tout droit");
        assert_eq!(relative_turn_fr(35.0), "à droite");
        assert_eq!(relative_turn_fr(-45.0), "à gauche");
    }

    #[test]
    fn nombres_signes_a_la_francaise() {
        assert_eq!(signed(1.5, 1), "+1,5");
        assert_eq!(signed(-0.34, 1), "−0,3");
        assert_eq!(
            signed(-0.04, 1),
            "+0,0",
            "un zéro affiché n'a pas de signe moins"
        );
        assert_eq!(signed(0.0, 0), "+0");
        assert_eq!(signed(-12.0, 0), "−12");
    }

    #[test]
    fn cap_boussole() {
        // Cap du cœur 0 = est → boussole 090 ; π/2 (nord) → 000.
        assert!((compass_deg(0.0) - 90.0).abs() < 1e-9);
        assert!(compass_deg(std::f64::consts::FRAC_PI_2).abs() < 1e-9);
        // Toujours dans [0, 360).
        for k in -20..20 {
            let c = compass_deg(f64::from(k) * 0.7);
            assert!((0.0..360.0).contains(&c));
        }
    }
}
