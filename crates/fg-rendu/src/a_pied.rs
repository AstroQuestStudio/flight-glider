//! À pied : on tourne autour de l'appareil posé, on ouvre la verrière, on s'assoit, puis le vol commence. Posé et arrêté, on
//! redescend de la même façon. Le cœur de simulation attend tant que le pilote n'est pas assis.

use bevy::{
    input::mouse::AccumulatedMouseMotion,
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};

use crate::{
    Args, Clock, RenderOrigin, TerrainSeed,
    cockpit_view::{CockpitSeat, Head, HeadLook, OeilCockpit},
    scene::{CamMode, GliderRoot, MainCamera},
};

/// Hauteur des yeux debout (m) et accroupi sous l'aile.
const DEBOUT: f32 = 1.70;
const SOUS_L_AILE: f32 = 0.80;
const MARCHE: f32 = 1.5;
const COURSE: f32 = 4.0;
/// Durées de la montée à bord (s) : ouvrir et approcher, enjamber et s'asseoir, refermer.
const T_APPROCHE: f32 = 1.1;
const T_ASSISE: f32 = 1.5;
const T_FERMETURE: f32 = 0.9;
const T_TOTAL: f32 = T_APPROCHE + T_ASSISE + T_FERMETURE;

/// Ouverture de la verrière, de 0 (fermée) à 1.
#[derive(Resource, Default)]
pub struct Verriere(pub f32);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Marche,
    /// Secondes écoulées depuis le début de la montée.
    Monte(f32),
    Vol,
    /// Secondes restantes avant d'être debout (la montée jouée à l'envers).
    Descend(f32),
}

#[derive(Resource)]
pub struct APied {
    pub phase: Phase,
    /// Position au sol dans le repère du planeur sans son inclinaison (x à droite, z vers la queue).
    pos: Vec2,
    /// Regard (rad) : lacet dans le repère du planeur, 0 = vers le nez.
    lacet: f32,
    tangage: f32,
    hauteur: f32,
    affichage_vol: bool,
}

impl APied {
    fn nouveau(affichage_vol: bool) -> Self {
        let pos = Vec2::new(-3.6, -3.4);
        // Face au poste de pilotage.
        let vers = Vec2::new(0.0, -1.2) - pos;
        Self {
            phase: Phase::Marche,
            pos,
            lacet: (-vers.x).atan2(-vers.y),
            tangage: -0.12,
            hauteur: DEBOUT,
            affichage_vol,
        }
    }

    pub fn au_sol(&self) -> bool {
        self.phase != Phase::Vol
    }
}

/// Condition d'exécution des systèmes de vol (commandes et simulation).
pub fn en_vol(a_pied: Option<Res<APied>>) -> bool {
    a_pied.is_none_or(|a| !a.au_sol())
}

/// Le vol commence-t-il à pied ? Toujours avec `--a-pied` ; sinon pour un départ au sol joué par quelqu'un.
fn voulu(args: &Args) -> bool {
    let automatique = args.capture.is_some() || args.bench.is_some();
    args.a_pied
        || (args.lancement.ground && !automatique && !args.lancement.tug_pilot && !args.sans_marche)
}

#[derive(Component)]
pub struct Consigne;

pub fn setup(
    mut commands: Commands,
    args: Res<Args>,
    mut hud: ResMut<crate::hud::HudState>,
    old: Query<Entity, With<Consigne>>,
) {
    for e in &old {
        commands.entity(e).despawn();
    }
    commands.insert_resource(Verriere::default());
    if !voulu(&args) {
        commands.remove_resource::<APied>();
        return;
    }
    commands.insert_resource(APied::nouveau(hud.visible));
    hud.visible = false;
    commands.spawn((
        Consigne,
        Text::default(),
        TextFont {
            font_size: 18.0.into(),
            ..default()
        },
        TextColor(Color::WHITE),
        TextShadow::default(),
        TextLayout::justify(Justify::Center),
        Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(28.0),
            width: Val::Percent(100.0),
            ..default()
        },
    ));
}

/// Où l'on peut monter : de part et d'autre du poste.
fn pres_du_poste(pos: Vec2) -> bool {
    pos.distance(Vec2::new(-0.9, -1.2)) < 1.7 || pos.distance(Vec2::new(0.9, -1.2)) < 1.7
}

/// Le fuselage arrête le marcheur ; les ailes et l'empennage se franchissent en se baissant.
fn hors_du_fuselage(pos: Vec2) -> Vec2 {
    const DEMI_LARGEUR: f32 = 0.70;
    const NEZ: f32 = -2.9;
    const QUEUE: f32 = 6.2;
    if pos.x.abs() >= DEMI_LARGEUR || pos.y <= NEZ || pos.y >= QUEUE {
        return pos;
    }
    let cotes = [
        (
            DEMI_LARGEUR - pos.x.abs(),
            Vec2::new(DEMI_LARGEUR.copysign(pos.x), pos.y),
        ),
        (pos.y - NEZ, Vec2::new(pos.x, NEZ)),
        (QUEUE - pos.y, Vec2::new(pos.x, QUEUE)),
    ];
    cotes
        .into_iter()
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map_or(pos, |c| c.1)
}

fn hauteur_des_yeux(pos: Vec2) -> f32 {
    let sous_l_aile = pos.x.abs() > 0.7 && (-0.9..1.0).contains(&pos.y);
    if sous_l_aile { SOUS_L_AILE } else { DEBOUT }
}

#[allow(clippy::too_many_arguments)]
pub fn piloter(
    keys: Res<ButtonInput<KeyCode>>,
    souris: Res<ButtonInput<MouseButton>>,
    mouvement: Res<AccumulatedMouseMotion>,
    pads: Query<&Gamepad>,
    time: Res<Time>,
    clock: Res<Clock>,
    ts: Res<TerrainSeed>,
    a_pied: Option<ResMut<APied>>,
    verriere: Option<ResMut<Verriere>>,
    mut mode: ResMut<CamMode>,
    mut hud: ResMut<crate::hud::HudState>,
    mut look: ResMut<HeadLook>,
    mut curseur: Query<&mut CursorOptions, With<PrimaryWindow>>,
    mut consigne: Query<&mut Text, With<Consigne>>,
) {
    let (Some(mut a), Some(mut v)) = (a_pied, verriere) else {
        return;
    };
    let dt = time.delta_secs().min(0.1);
    let libre = a.phase == Phase::Marche && !clock.paused;
    if let Ok(mut c) = curseur.single_mut() {
        // Ne toucher au curseur que quand son état change.
        let prendre = libre
            && (souris.just_pressed(MouseButton::Left) || c.grab_mode == CursorGrabMode::Locked);
        let voulu = if prendre {
            CursorGrabMode::Locked
        } else {
            CursorGrabMode::None
        };
        if c.grab_mode != voulu {
            c.grab_mode = voulu;
            c.visible = voulu == CursorGrabMode::None;
        }
    }
    if clock.paused {
        return;
    }
    let pad = |b: GamepadButton| pads.iter().any(|p| p.just_pressed(b));
    let action = keys.just_pressed(KeyCode::KeyE) || pad(GamepadButton::South);
    let mut texte = String::new();
    match a.phase {
        Phase::Marche => {
            *mode = CamMode::Chase;
            let verrouille = curseur
                .single()
                .is_ok_and(|c| c.grab_mode == CursorGrabMode::Locked);
            if verrouille || souris.pressed(MouseButton::Right) {
                a.lacet -= 0.0022 * mouvement.delta.x;
                a.tangage = (a.tangage - 0.0022 * mouvement.delta.y).clamp(-1.4, 1.4);
            }
            let k = |c: KeyCode| f32::from(u8::from(keys.pressed(c)));
            let mut avance = Vec2::new(
                k(KeyCode::KeyD) + k(KeyCode::ArrowRight)
                    - k(KeyCode::KeyA)
                    - k(KeyCode::ArrowLeft),
                k(KeyCode::KeyW) + k(KeyCode::ArrowUp) - k(KeyCode::KeyS) - k(KeyCode::ArrowDown),
            );
            for p in &pads {
                let zone = |x: f32| if x.abs() > 0.15 { x } else { 0.0 };
                let axe = |g| zone(p.get(g).unwrap_or(0.0));
                avance += Vec2::new(axe(GamepadAxis::LeftStickX), axe(GamepadAxis::LeftStickY));
                a.lacet -= 2.2 * dt * axe(GamepadAxis::RightStickX);
                a.tangage = (a.tangage + 1.6 * dt * axe(GamepadAxis::RightStickY)).clamp(-1.4, 1.4);
            }
            let avance = avance.clamp_length_max(1.0);
            let vite = if keys.pressed(KeyCode::ShiftLeft) {
                COURSE
            } else {
                MARCHE
            };
            let (s, c) = a.lacet.sin_cos();
            // Avant = −z quand le lacet est nul ; la droite est alors +x.
            let pas = Vec2::new(c, -s) * avance.x + Vec2::new(-s, -c) * avance.y;
            a.pos = hors_du_fuselage(a.pos + pas * vite * dt);
            texte = "Marcher : ZQSD ou WASD (Maj pour courir)  |  regarder : cliquer puis bouger la souris".into();
            if pres_du_poste(a.pos) {
                texte = "E : monter à bord".into();
                if action {
                    a.phase = Phase::Monte(0.0);
                }
            }
        }
        Phase::Monte(t) => {
            let t = t + dt;
            v.0 = verriere_a(t);
            a.phase = if t >= T_TOTAL {
                *mode = CamMode::Cockpit;
                *look = HeadLook::default();
                hud.visible = a.affichage_vol;
                Phase::Vol
            } else {
                Phase::Monte(t)
            };
        }
        Phase::Vol => {
            let s = &clock.cur;
            let arrete = s.vel.length() < 0.5 && s.pos.z - ts.ground.height(s.pos.x, s.pos.y) < 2.5;
            if arrete && action {
                a.affichage_vol = hud.visible;
                hud.visible = false;
                a.pos = Vec2::new(-1.6, -1.2);
                a.lacet = -std::f32::consts::FRAC_PI_2;
                a.tangage = -0.2;
                a.phase = Phase::Descend(T_TOTAL);
            }
        }
        Phase::Descend(t) => {
            *mode = CamMode::Chase;
            let t = t - dt;
            v.0 = if t <= 0.0 {
                1.0
            } else {
                verriere_a(t).max(f32::from(u8::from(t < T_APPROCHE)))
            };
            a.phase = if t <= 0.0 {
                Phase::Marche
            } else {
                Phase::Descend(t)
            };
        }
        #[allow(unreachable_patterns)]
        _ => {}
    }
    if let Ok(mut c) = consigne.single_mut()
        && c.0 != texte
    {
        c.0 = texte;
    }
}

fn doux(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Ouverture de la verrière à l'instant `t` de la montée.
fn verriere_a(t: f32) -> f32 {
    doux(t / (T_APPROCHE * 0.8)) * (1.0 - doux((t - T_APPROCHE - T_ASSISE) / T_FERMETURE))
}

/// Place la caméra tant que le pilote n'est pas assis. Passe après la caméra de vol.
#[allow(clippy::too_many_arguments)]
pub fn camera(
    a_pied: Option<Res<APied>>,
    ts: Res<TerrainSeed>,
    origin: Res<RenderOrigin>,
    head: Res<Head>,
    oeil: Option<Res<OeilCockpit>>,
    seat: Option<Res<CockpitSeat>>,
    planeur: Query<&Transform, (With<GliderRoot>, Without<MainCamera>)>,
    mut cam: Query<(&mut Transform, &mut Projection), With<MainCamera>>,
) {
    let (Some(a), Ok(g), Ok((mut t, mut projection))) =
        (a_pied, planeur.single(), cam.single_mut())
    else {
        return;
    };
    if a.phase == Phase::Vol {
        return;
    }
    // Repère de marche : celui du planeur, redressé (seul son cap compte).
    let avant = g.rotation * Vec3::NEG_Z;
    let cap = Quat::from_rotation_y((-avant.x).atan2(-avant.z));
    let au_sol = |p: Vec2, hauteur: f32| {
        let mut m = g.translation + cap * Vec3::new(p.x, 0.0, p.y);
        let est = origin.0.x + f64::from(m.x);
        let nord = origin.0.y - f64::from(m.z);
        m.y = (ts.ground.height(est, nord) - origin.0.z) as f32 + hauteur;
        m
    };
    let debout = au_sol(a.pos, a.hauteur);
    let regard = cap * Quat::from_euler(EulerRot::YXZ, a.lacet, a.tangage, 0.0);

    let siege = seat.as_deref().copied().unwrap_or_default();
    let assis_local = oeil.map_or_else(|| head.eye() + siege.offset(), |o| o.pour(siege) + head.0);
    let assis = g.translation + g.rotation * assis_local;
    let cote = if a.pos.x > 0.0 { 1.0 } else { -1.0 };
    let au_bord = au_sol(Vec2::new(0.85 * cote, assis_local.z + 0.15), 1.45);
    let dedans = g.rotation * Quat::from_rotation_x(-0.55);

    let temps = match a.phase {
        Phase::Monte(x) | Phase::Descend(x) => Some(x),
        _ => None,
    };
    let (pos, rot) = match temps {
        None => (debout, regard),
        Some(x) if x < T_APPROCHE => {
            let k = doux(x / T_APPROCHE);
            let vise = Transform::from_translation(au_bord)
                .looking_at(assis - Vec3::Y * 0.35, Vec3::Y)
                .rotation;
            (debout.lerp(au_bord, k), regard.slerp(vise, k))
        }
        Some(x) => {
            let k = doux((x - T_APPROCHE) / T_ASSISE);
            let vise = Transform::from_translation(au_bord)
                .looking_at(assis - Vec3::Y * 0.35, Vec3::Y)
                .rotation;
            // On enjambe le bord (arc vers le haut) avant de se laisser descendre dans le baquet.
            let haut = Vec3::Y * 0.22 * (std::f32::consts::PI * k).sin();
            let fin = g.rotation;
            let rot = if k < 0.6 {
                vise.slerp(dedans, doux(k / 0.6))
            } else {
                dedans.slerp(fin, doux((k - 0.6) / 0.4))
            };
            (au_bord.lerp(assis, k) + haut, rot)
        }
    };
    t.translation = pos;
    t.rotation = rot;
    if let Projection::Perspective(p) = &mut *projection {
        p.near = 0.05;
    }
}

/// La hauteur des yeux suit le terrain et les ailes sans à-coup.
pub fn se_baisser(a_pied: Option<ResMut<APied>>, time: Res<Time>) {
    if let Some(mut a) = a_pied {
        let cible = hauteur_des_yeux(a.pos);
        a.hauteur += (cible - a.hauteur) * (1.0 - (-time.delta_secs() * 8.0).exp());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_fuselage_arrete_le_marcheur_et_les_ailes_le_font_se_baisser() {
        let dedans = Vec2::new(-0.2, 1.0);
        assert!(hors_du_fuselage(dedans).x <= -0.70);
        assert_eq!(hors_du_fuselage(Vec2::new(-3.0, 1.0)), Vec2::new(-3.0, 1.0));
        assert_eq!(hauteur_des_yeux(Vec2::new(-4.0, 0.0)), SOUS_L_AILE);
        assert_eq!(hauteur_des_yeux(Vec2::new(-4.0, -3.0)), DEBOUT);
    }

    #[test]
    fn la_verriere_s_ouvre_puis_se_referme_une_fois_assis() {
        assert_eq!(verriere_a(0.0), 0.0);
        assert_eq!(verriere_a(T_APPROCHE + 0.5), 1.0);
        assert_eq!(verriere_a(T_TOTAL), 0.0);
    }

    #[test]
    fn on_part_a_quelques_pas_du_poste() {
        let a = APied::nouveau(true);
        assert!(!pres_du_poste(a.pos) && a.au_sol());
        assert!(pres_du_poste(Vec2::new(-1.0, -1.2)));
    }
}
