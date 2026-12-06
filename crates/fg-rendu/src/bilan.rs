//! Bilan de vol : statistiques du vol en cours (durée, altitude, distance, variomètre, facteur de charge, largage,
//! atterrissage) et écran de fin quand le planeur est posé ou détruit : « Rejouer ce vol » ou « Retour au menu ».
//!
//! Tout vient des instantanés du cœur de simulation : rien n'est inventé. La distance est celle du trajet au sol (somme des
//! déplacements horizontaux), pas une distance de circuit FAI.

#![allow(deprecated)] // `Interaction` : voir menu.rs

use bevy::prelude::*;
use fg_sim::fg_base::DVec3;
use fg_sim::fg_vol::Status;
use fg_sim::{Snapshot, TowStatus};

use crate::menu_data::{fr, fr_int};
use crate::ui::{ACCENT, GREEN, ICE, UiFonts};
use crate::{AppState, Clock, TerrainSeed};

/// Au-delà de ce déplacement horizontal en une image (m), on suppose un saut (nouveau départ) et on ne le compte pas.
const MAX_STEP_M: f64 = 500.0;
/// Délai (s de temps réel) entre la fin du vol et l'apparition de l'écran de bilan.
pub const SHOW_DELAY: f32 = 1.4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touchdown {
    /// Vitesse verticale juste avant le contact (m/s, négative en descente) et vitesse sol (km/h).
    pub vz: f64,
    pub speed_kmh: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Release {
    pub time: f64,
    pub alt: f64,
}

#[derive(Resource, Clone, Debug, Default)]
pub struct FlightStats {
    start: Option<(f64, f64)>,
    last_pos: Option<DVec3>,
    pub duration_s: f64,
    pub max_alt_m: f64,
    pub distance_m: f64,
    pub max_vario: f64,
    pub min_vario: f64,
    pub max_g: f64,
    pub min_g: f64,
    pub release: Option<Release>,
    tow_attached: bool,
    last_vz: f64,
    last_speed: f64,
    /// Contact avec le sol (posé ou détruit), une fois.
    pub touchdown: Option<Touchdown>,
    /// `Some(true)` posé, `Some(false)` détruit.
    pub landed: Option<bool>,
    pub failure: Option<fg_sim::fg_vol::rigid::Failure>,
}

impl FlightStats {
    /// Prend en compte un instantané du cœur (appelé à chaque image).
    pub fn observe(&mut self, s: &Snapshot) {
        let (t0, alt0) = *self.start.get_or_insert((s.time, s.pos.z));
        if self.last_pos.is_none() {
            self.max_alt_m = s.pos.z;
            self.max_vario = s.vario;
            self.min_vario = s.vario;
            self.max_g = s.load_factor;
            self.min_g = s.load_factor;
        }
        self.duration_s = (s.time - t0).max(0.0);
        if let Some(p) = self.last_pos {
            let d = (s.pos - p).truncate().length();
            if d < MAX_STEP_M {
                self.distance_m += d;
            }
        }
        self.last_pos = Some(s.pos);
        if self.landed.is_some() {
            return;
        }
        self.max_alt_m = self.max_alt_m.max(s.pos.z);
        self.max_vario = self.max_vario.max(s.vario);
        self.min_vario = self.min_vario.min(s.vario);
        self.max_g = self.max_g.max(s.load_factor);
        self.min_g = self.min_g.min(s.load_factor);
        // Largage : le câble passe de « attaché » à « largué » ou « rompu ».
        let attached = s
            .tow
            .is_some_and(|t| matches!(t.status, TowStatus::Attached));
        if self.tow_attached && !attached && self.release.is_none() {
            self.release = Some(Release {
                time: s.time - t0,
                alt: s.pos.z,
            });
        }
        self.tow_attached = attached;
        match s.status {
            Status::Flying => {
                self.last_vz = s.vel.z;
                self.last_speed = s.vel.length();
            }
            Status::Landed | Status::Crashed => {
                self.landed = Some(s.status == Status::Landed);
                self.failure = s.failure;
                self.touchdown = Some(Touchdown {
                    vz: self.last_vz,
                    speed_kmh: self.last_speed * 3.6,
                });
            }
        }
        let _ = alt0;
    }

    /// Altitude gagnée : depuis le largage s'il y en a un, sinon depuis le départ.
    pub fn climb_m(&self) -> f64 {
        let base = self
            .release
            .map(|r| r.alt)
            .or_else(|| self.start.map(|s| s.1))
            .unwrap_or(0.0);
        (self.max_alt_m - base).max(0.0)
    }

    pub fn ended(&self) -> bool {
        self.landed.is_some()
    }

    /// Lignes (étiquette, valeur) du bilan.
    pub fn rows(&self) -> Vec<(String, String)> {
        let mut v = vec![
            ("Durée du vol".to_string(), duration_text(self.duration_s)),
            (
                "Altitude maximale".to_string(),
                format!("{} m", fr_int(self.max_alt_m.round() as i64)),
            ),
        ];
        if let Some(r) = self.release {
            v.push((
                "Largage".to_string(),
                format!(
                    "à {} m, {} après le départ",
                    fr_int(r.alt.round() as i64),
                    duration_text(r.time)
                ),
            ));
        }
        v.push((
            if self.release.is_some() {
                "Gain depuis le largage"
            } else {
                "Gain depuis le départ"
            }
            .to_string(),
            format!("{} m", fr_int(self.climb_m().round() as i64)),
        ));
        v.push((
            "Distance parcourue".to_string(),
            format!("{} km", fr(self.distance_m / 1000.0, 1)),
        ));
        v.push((
            "Variomètre".to_string(),
            format!(
                "de {} à {} m/s",
                fr(self.min_vario, 1),
                fr(self.max_vario, 1)
            ),
        ));
        v.push((
            "Facteur de charge".to_string(),
            format!("de {} à {} g", fr(self.min_g, 2), fr(self.max_g, 2)),
        ));
        if let Some(t) = self.touchdown {
            v.push((
                if self.landed == Some(true) {
                    "Contact avec le sol"
                } else {
                    "Impact"
                }
                .to_string(),
                format!(
                    "{} km/h, vitesse verticale {} m/s",
                    fr_int(t.speed_kmh.round() as i64),
                    fr(t.vz, 1)
                ),
            ));
        }
        v
    }
}

/// « 1 h 12 min 05 s », « 12 min 05 s » ou « 45 s ».
pub fn duration_text(s: f64) -> String {
    let t = s.max(0.0).round() as u64;
    let (h, m, sec) = (t / 3600, t / 60 % 60, t % 60);
    if h > 0 {
        format!("{h} h {m:02} min {sec:02} s")
    } else if m > 0 {
        format!("{m} min {sec:02} s")
    } else {
        format!("{sec} s")
    }
}

/// Titre et sous-titre de l'écran de fin.
pub fn headline(
    landed: bool,
    failure: Option<fg_sim::fg_vol::rigid::Failure>,
) -> (&'static str, &'static str) {
    use fg_sim::fg_vol::rigid::Failure;
    if landed {
        return ("POSÉ", "Atterrissage réussi");
    }
    match failure {
        Some(Failure::Overload) => ("ACCIDENT", "Rupture des ailes : surcharge"),
        Some(Failure::Flutter) => ("ACCIDENT", "Flottement : survitesse"),
        _ => ("ACCIDENT", "Impact avec le sol"),
    }
}

#[derive(Component)]
struct EndUi;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum EndButton {
    Replay,
    Menu,
}

/// Secondes de temps réel écoulées depuis la fin du vol (0 tant qu'il dure) ; l'écran de bilan apparaît après `SHOW_DELAY`.
#[derive(Resource, Default)]
pub struct EndTimer(pub f32);

pub fn plugin(app: &mut App) {
    app.init_resource::<EndTimer>().add_systems(
        Update,
        (observe, show, buttons)
            .chain()
            .run_if(in_state(AppState::Flight)),
    );
}

fn observe(clock: Res<Clock>, mut stats: ResMut<FlightStats>) {
    if !clock.paused {
        stats.observe(&clock.cur);
    }
}

/// Recommence le vol : cœur neuf **sur le sol réel du vol** (et non le terrain d'essai), statistiques remises à zéro.
pub fn restart(
    clock: &mut Clock,
    ground: std::sync::Arc<dyn fg_sim::fg_base::Ground>,
    stats: &mut FlightStats,
    training: &mut crate::TowTraining,
) {
    let sc = clock.scenario;
    *clock = Clock::from_sim(sc, fg_sim::Sim::with_ground(sc, ground));
    *stats = FlightStats::default();
    // Séance de formation : la notation repart de zéro avec le vol.
    if training.0.is_some() {
        training.0 = sc.tow.as_ref().map(fg_sim::training::TowTrainer::pour);
    }
}

fn show(
    mut commands: Commands,
    time: Res<Time>,
    stats: Res<FlightStats>,
    mut timer: ResMut<EndTimer>,
    fonts: Res<UiFonts>,
    existing: Query<Entity, With<EndUi>>,
) {
    if !stats.ended() {
        timer.0 = 0.0;
        for e in &existing {
            commands.entity(e).despawn();
        }
        return;
    }
    timer.0 += time.delta_secs();
    if timer.0 < SHOW_DELAY || !existing.is_empty() {
        return;
    }
    let landed = stats.landed == Some(true);
    let (title, sub) = headline(landed, stats.failure);
    let accent = if landed {
        GREEN
    } else {
        Color::srgb(1.0, 0.36, 0.30)
    };
    let head = commands
        .spawn((
            Text::new(title),
            fonts.text(&fonts.condensed, 58.0),
            TextColor(accent),
        ))
        .id();
    let subtitle = commands
        .spawn((
            Text::new(sub),
            fonts.text(&fonts.medium, 22.0),
            TextColor(ICE),
            Node {
                margin: UiRect::bottom(px(18)),
                ..default()
            },
        ))
        .id();
    let mut kids = vec![head, subtitle];
    for (k, v) in stats.rows() {
        let key = commands
            .spawn((
                Text::new(k.to_uppercase()),
                fonts.text(&fonts.regular, 13.0),
                TextColor(ICE),
            ))
            .id();
        let val = commands
            .spawn((
                Text::new(v),
                fonts.text(&fonts.semibold, 22.0),
                TextColor(Color::WHITE),
            ))
            .id();
        kids.push(
            commands
                .spawn(Node {
                    flex_direction: FlexDirection::Column,
                    margin: UiRect::bottom(px(9)),
                    ..default()
                })
                .add_children(&[key, val])
                .id(),
        );
    }
    let mut buttons = Vec::new();
    for (label, which, main) in [
        ("REJOUER CE VOL", EndButton::Replay, true),
        ("Retour au menu", EndButton::Menu, false),
    ] {
        let text = commands
            .spawn((
                Text::new(label),
                fonts.text(&fonts.semibold, 22.0),
                TextColor(if main {
                    Color::srgb(0.05, 0.07, 0.10)
                } else {
                    Color::WHITE
                }),
            ))
            .id();
        buttons.push(
            commands
                .spawn((
                    which,
                    Interaction::default(),
                    Node {
                        padding: UiRect::axes(px(26), px(14)),
                        margin: UiRect::right(px(12)),
                        ..default()
                    },
                    BackgroundColor(if main {
                        ACCENT
                    } else {
                        Color::srgba(1.0, 1.0, 1.0, 0.10)
                    }),
                ))
                .add_children(&[text])
                .id(),
        );
    }
    let row = commands
        .spawn(Node {
            margin: UiRect::top(px(16)),
            ..default()
        })
        .add_children(&buttons)
        .id();
    kids.push(row);
    let panel = commands
        .spawn((
            Node {
                width: px(620),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(36)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.05, 0.09, 0.90)),
        ))
        .add_children(&kids)
        .id();
    commands
        .spawn((
            EndUi,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.01, 0.02, 0.04, 0.45)),
            GlobalZIndex(400),
        ))
        .add_children(&[panel]);
}

fn buttons(
    q: Query<(&Interaction, &EndButton), Changed<Interaction>>,
    keys: Res<ButtonInput<KeyCode>>,
    stats: ResMut<FlightStats>,
    clock: ResMut<Clock>,
    ts: Res<TerrainSeed>,
    mut training: ResMut<crate::TowTraining>,
    mut next: ResMut<NextState<AppState>>,
) {
    let mut stats = stats;
    let mut clock = clock;
    let mut act = None;
    for (i, b) in &q {
        if *i == Interaction::Pressed {
            act = Some(*b);
        }
    }
    // Clavier : Entrée rejoue quand l'écran de bilan est affiché.
    if stats.ended() && keys.just_pressed(KeyCode::Enter) {
        act = Some(EndButton::Replay);
    }
    match act {
        Some(EndButton::Replay) => {
            restart(&mut clock, ts.ground.clone(), &mut stats, &mut training)
        }
        Some(EndButton::Menu) => next.set(AppState::Menu),
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fg_sim::{Scenario, Sim};

    fn snap() -> Snapshot {
        Sim::new(Scenario::demo()).snapshot()
    }

    fn step(mut s: Snapshot, dt: f64, dx: f64, dz: f64) -> Snapshot {
        s.time += dt;
        s.pos.x += dx;
        s.pos.z += dz;
        s.vel = DVec3::new(dx / dt, 0.0, dz / dt);
        s
    }

    #[test]
    fn le_bilan_accumule_duree_distance_et_extremes() {
        let mut st = FlightStats::default();
        let mut s = snap();
        st.observe(&s);
        let alt0 = s.pos.z;
        for _ in 0..10 {
            s = step(s, 1.0, 30.0, 5.0);
            s.vario = 2.0;
            s.load_factor = 1.5;
            st.observe(&s);
        }
        assert!((st.duration_s - 10.0).abs() < 1e-9);
        assert!((st.distance_m - 300.0).abs() < 1e-6);
        assert!((st.max_alt_m - (alt0 + 50.0)).abs() < 1e-6);
        assert_eq!(st.max_vario, 2.0);
        assert_eq!(st.max_g, 1.5);
        assert!(!st.ended());
        assert!((st.climb_m() - 50.0).abs() < 1e-6);
    }

    #[test]
    fn un_saut_de_position_n_est_pas_compte_dans_la_distance() {
        let mut st = FlightStats::default();
        let mut s = snap();
        st.observe(&s);
        s.pos.x += 10_000.0;
        st.observe(&s);
        assert_eq!(st.distance_m, 0.0);
    }

    #[test]
    fn le_contact_avec_le_sol_garde_la_derniere_vitesse_en_vol() {
        let mut st = FlightStats::default();
        let mut s = snap();
        s.status = Status::Flying;
        st.observe(&s);
        s = step(s, 1.0, 25.0, -2.0);
        st.observe(&s);
        let mut l = s;
        l.status = Status::Landed;
        l.vel = DVec3::ZERO;
        st.observe(&l);
        assert_eq!(st.landed, Some(true));
        let t = st.touchdown.expect("contact");
        assert!((t.vz + 2.0).abs() < 1e-9, "vz = {}", t.vz);
        assert!((t.speed_kmh - (25f64.hypot(2.0)) * 3.6).abs() < 1e-6);
        // Après la fin, les extrêmes ne bougent plus.
        let before = st.max_alt_m;
        let mut high = l;
        high.pos.z += 500.0;
        st.observe(&high);
        assert_eq!(st.max_alt_m, before);
    }

    #[test]
    fn le_largage_est_note_une_seule_fois() {
        let mut st = FlightStats::default();
        let sc = Scenario {
            tow: Some(fg_sim::TowSetup::commodore()),
            ..Scenario::rigid()
        };
        let mut s = Sim::new(sc).snapshot();
        s.tow.as_mut().expect("remorquage").status = TowStatus::Attached;
        st.observe(&s);
        s = step(s, 20.0, 600.0, 200.0);
        st.observe(&s);
        if let Some(t) = s.tow.as_mut() {
            t.status = TowStatus::Released;
        }
        s = step(s, 1.0, 25.0, 0.0);
        st.observe(&s);
        let r = st.release.expect("largage noté");
        assert!((r.time - 21.0).abs() < 1e-9);
        // Un second changement d'état ne remplace pas la note.
        s = step(s, 5.0, 100.0, 50.0);
        st.observe(&s);
        assert_eq!(st.release, Some(r));
    }

    #[test]
    fn les_textes_sont_en_francais() {
        assert_eq!(duration_text(45.0), "45 s");
        assert_eq!(duration_text(125.0), "2 min 05 s");
        assert_eq!(duration_text(4325.0), "1 h 12 min 05 s");
        assert_eq!(duration_text(-3.0), "0 s");
        assert_eq!(headline(true, None).0, "POSÉ");
        assert_eq!(headline(false, None).1, "Impact avec le sol");
        let mut st = FlightStats::default();
        let s = snap();
        st.observe(&s);
        let rows = st.rows();
        assert!(rows.iter().any(|r| r.0 == "Durée du vol"));
        assert!(rows.iter().any(|r| r.0.starts_with("Gain depuis")));
    }
}
