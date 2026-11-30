//! De l'instantané du cœur (`fg_sim::Snapshot`) à l'état réseau (`NetState`), et retour vers une pose affichable.
//!
//! **Précision du format** (`NetState`, voir `fg-net::protocol`) : positions en `f64` (aucune perte), vitesses et
//! quaternions en `f32` (erreur relative ≤ 6·10⁻⁸ : < 1 µm/s pour une vitesse de 30 m/s, < 1,2·10⁻⁷ rad pour
//! l'attitude), commandes en `f32` (quantifiées sur 16 bits dans le paquet, erreur ≤ 1/32 767).
//!
//! **Ce que `NetState` ne porte pas** (protocole v1) : la vitesse air, la hauteur sol, les 17 nœuds du câble, le facteur
//! de charge. Le client en tire la vitesse sol et le variomètre (`vel.z`), la hauteur sol se calcule avec le terrain
//! du client ([`BodyPose::agl`]) ; la vitesse air demande un champ de plus (protocole v2).

use fg_base::{DQuat, DVec3};
use fg_net::{AircraftState, CableState, CableStatus, NetControls, NetState, Role};
use fg_sim::{Controls, Snapshot, TowStatus};

use crate::controls::{GliderPart, PartialControls, TugPart, net_from_partial};

/// Tension (N) à partir de laquelle un câble attaché est dit tendu, sinon mou (`TowSnapshot::tension` vaut 0 pour un
/// câble mou ; ce seuil absorbe seulement le bruit numérique).
pub const TAUT_TENSION_N: f64 = 1.0;

/// Quaternion `f32` (x, y, z, w) d'un `DQuat`.
fn quat_f32(q: DQuat) -> [f32; 4] {
    [q.x as f32, q.y as f32, q.z as f32, q.w as f32]
}

fn vec_f32(v: DVec3) -> [f32; 3] {
    [v.x as f32, v.y as f32, v.z as f32]
}

/// Commandes d'affichage du planeur : sa part du `Controls` appliqué, avec les volets et le train réellement en place.
fn glider_display_controls(s: &Snapshot) -> NetControls {
    let mut g = GliderPart::from_controls(&s.controls);
    g.flap = s.flap.clamp(-1.0, 1.0);
    g.gear = s.gear.clamp(0.0, 1.0);
    net_from_partial(&PartialControls {
        glider: Some(g),
        tug: None,
    })
}

fn tug_display_controls(c: &Controls) -> NetControls {
    net_from_partial(&PartialControls {
        glider: None,
        tug: Some(TugPart::from_controls(c)),
    })
}

/// Situation du câble pour le réseau.
fn cable_of(s: &Snapshot) -> CableState {
    match s.tow {
        None => CableState::default(),
        Some(t) => {
            let status = match t.status {
                TowStatus::Released => CableStatus::Released,
                TowStatus::Broken => CableStatus::Broken,
                TowStatus::Attached if t.tension >= TAUT_TENSION_N => CableStatus::Taut,
                TowStatus::Attached => CableStatus::Slack,
            };
            let tension = if status == CableStatus::Taut {
                t.tension as f32
            } else {
                0.0
            };
            CableState {
                status,
                tension_n: tension,
            }
        }
    }
}

/// Instantané du cœur → état réseau : le planeur, le remorqueur s'il y en a un, le câble. `tick` est le pas de
/// simulation (en général `sim.tick`) ; `acked_input_tick` est laissé à 0 (l'hôte le renseigne pour chaque client).
pub fn state_from_snapshot(s: &Snapshot, tick: u64) -> NetState {
    let mut aircraft = Vec::with_capacity(2);
    aircraft.push(AircraftState {
        role: Role::Glider,
        pos: [s.pos.x, s.pos.y, s.pos.z],
        vel: vec_f32(s.vel),
        quat: quat_f32(s.quat),
        controls: glider_display_controls(s),
    });
    if let Some(t) = &s.tow {
        aircraft.push(AircraftState {
            role: Role::Tug,
            pos: [t.tug_pos.x, t.tug_pos.y, t.tug_pos.z],
            vel: vec_f32(t.tug_vel),
            quat: quat_f32(t.tug_quat),
            controls: tug_display_controls(&s.controls),
        });
    }
    NetState {
        tick,
        acked_input_tick: 0,
        aircraft,
        cable: cable_of(s),
    }
}

/// (cap, assiette, inclinaison) en radians d'un quaternion corps (avant, droite, bas) → monde (est, nord, haut) :
/// mêmes formules que `RigidState::euler`. Cap 0 = est, sens trigonométrique ; assiette positive cabrée ;
/// inclinaison positive à droite.
pub fn euler_of(q: DQuat) -> (f64, f64, f64) {
    let f = q * DVec3::X;
    let r = q * DVec3::Y;
    let d = q * DVec3::Z;
    (
        f.y.atan2(f.x),
        f.z.clamp(-1.0, 1.0).asin(),
        (-r.z).atan2(-d.z),
    )
}

/// Pose d'un aéronef, en `f64` (repère local : x est, y nord, z haut), prête pour le rendu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyPose {
    pub pos: DVec3,
    pub vel: DVec3,
    /// Attitude, corps (avant, droite, bas) vers monde, unitaire.
    pub quat: DQuat,
    /// Commandes affichables (gouvernes, manettes), quantifiées par le réseau.
    pub controls: NetControls,
}

impl BodyPose {
    pub fn from_aircraft(a: &AircraftState) -> Self {
        let q = DQuat::from_xyzw(
            f64::from(a.quat[0]),
            f64::from(a.quat[1]),
            f64::from(a.quat[2]),
            f64::from(a.quat[3]),
        );
        // Le quaternion `f32` n'est unitaire qu'à 1e-7 près ; on le renormalise (un quaternion nul ou non fini, que le
        // décodage refuse déjà, retombe sur l'identité plutôt que de propager des NaN).
        let q = if q.is_finite() && q.length_squared() > 1e-12 {
            q.normalize()
        } else {
            DQuat::IDENTITY
        };
        Self {
            pos: DVec3::new(a.pos[0], a.pos[1], a.pos[2]),
            vel: DVec3::new(
                f64::from(a.vel[0]),
                f64::from(a.vel[1]),
                f64::from(a.vel[2]),
            ),
            quat: q,
            controls: a.controls,
        }
    }

    /// Vitesse sol (m/s). Ce n'est la vitesse air que sans vent : le réseau ne porte pas la vitesse air (protocole v1).
    pub fn ground_speed(&self) -> f64 {
        self.vel.length()
    }

    /// Variomètre brut (m/s) : vitesse verticale sol, la même que celle de `Snapshot::vario` du modèle à corps rigide.
    pub fn vario(&self) -> f64 {
        self.vel.z
    }

    /// (cap, assiette, inclinaison) en radians, voir [`euler_of`].
    pub fn euler(&self) -> (f64, f64, f64) {
        euler_of(self.quat)
    }

    /// Hauteur au-dessus du sol (m), d'après l'altitude du terrain du client sous l'aéronef.
    pub fn agl(&self, ground: impl Fn(f64, f64) -> f64) -> f64 {
        self.pos.z - ground(self.pos.x, self.pos.y)
    }
}

/// Ce que le client dessine à une image : les deux aéronefs et le câble.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// Pas de l'hôte représenté (fractionnaire quand la pose est interpolée entre deux instantanés).
    pub tick: f64,
    pub glider: Option<BodyPose>,
    pub tug: Option<BodyPose>,
    /// Statut et tension du câble (le réseau ne porte pas ses nœuds : le client tend un fil entre les crochets).
    pub cable: CableState,
}

impl Pose {
    pub fn body(&self, role: Role) -> Option<&BodyPose> {
        match role {
            Role::Glider => self.glider.as_ref(),
            Role::Tug => self.tug.as_ref(),
            Role::Observer => None,
        }
    }
}

/// État réseau → pose affichable.
pub fn pose_from_state(s: &NetState) -> Pose {
    Pose {
        tick: s.tick as f64,
        glider: s.aircraft(Role::Glider).map(BodyPose::from_aircraft),
        tug: s.aircraft(Role::Tug).map(BodyPose::from_aircraft),
        cable: s.cable,
    }
}

/// Angle (rad) de la rotation qui mène de `a` à `b` (0 si les attitudes sont identiques ; `q` et `-q` sont la même).
pub fn attitude_error(a: DQuat, b: DQuat) -> f64 {
    let d = a.conjugate() * b;
    2.0 * DVec3::new(d.x, d.y, d.z).length().atan2(d.w.abs())
}

#[cfg(test)]
mod tests {
    use super::*;
    use fg_net::protocol::{Header, Message, decode, encode};
    use fg_sim::{Scenario, Sim, tow};

    fn scenario_remorque() -> Scenario {
        Scenario {
            difficulty: fg_sim::Difficulty {
                auto_rudder: true,
                ..fg_sim::Difficulty::pilote()
            },
            ..Scenario::remorque()
        }
    }

    /// Fait voler `secondes` en remorquage (pilote automatique, remorqueur qui vire un peu) et rend la simulation.
    fn vol(secondes: f64) -> Sim {
        let mut sim = Sim::new(scenario_remorque());
        for i in 0..(secondes * 240.0) as usize {
            let mut c = tow::autopilot_with(&sim.snapshot(), false);
            c.tug_turn = if i > 240 * 3 { 0.4 } else { 0.0 };
            c.roll += 0.01;
            sim.set_controls(c);
            sim.step();
        }
        sim
    }

    #[test]
    fn aller_retour_snapshot_etat_pose_dans_la_precision_du_format() {
        let sim = vol(12.0);
        let s = sim.snapshot();
        let t = s.tow.unwrap();
        let net = state_from_snapshot(&s, sim.tick);
        // Par le vrai fil : encodage puis décodage du paquet.
        let paquet = encode(
            &Header {
                session: 7,
                seq: 1,
                tick: sim.tick,
            },
            &Message::State(net.clone()),
        )
        .unwrap();
        let Message::State(recu) = decode(&paquet).unwrap().message else {
            panic!("pas un State");
        };
        assert_eq!(recu.tick, sim.tick);
        let pose = pose_from_state(&recu);
        let (g, r) = (pose.glider.unwrap(), pose.tug.unwrap());

        let ecart_pos = (g.pos - s.pos).length().max((r.pos - t.tug_pos).length());
        assert!(ecart_pos < 1e-3, "position : {ecart_pos} m");
        // En fait nul : les positions voyagent en f64.
        assert_eq!(ecart_pos, 0.0);
        let ecart_vit = (g.vel - s.vel).length().max((r.vel - t.tug_vel).length());
        assert!(ecart_vit < 1e-5, "vitesse : {ecart_vit} m/s");
        let ecart_att = attitude_error(g.quat, s.quat).max(attitude_error(r.quat, t.tug_quat));
        assert!(ecart_att < 1e-4, "attitude : {ecart_att} rad");
        println!(
            "aller-retour : position {ecart_pos} m, vitesse {ecart_vit:.2e} m/s, attitude {ecart_att:.2e} rad"
        );
        // Câble et grandeurs de HUD.
        assert_eq!(pose.cable.status, CableStatus::Taut);
        assert!((f64::from(pose.cable.tension_n) - t.tension).abs() < 1e-2 * t.tension.max(1.0));
        assert!((g.vario() - s.vario).abs() < 1e-5);
        let sol = |_: f64, _: f64| s.pos.z - s.agl;
        assert!((g.agl(sol) - s.agl).abs() < 1e-9);
        // Angles d'Euler cohérents avec ceux du cœur.
        let (cap, assiette, incl) = g.euler();
        assert!((cap - s.heading).abs() < 1e-4, "{cap} / {}", s.heading);
        assert!((assiette - s.pitch).abs() < 1e-4);
        assert!((incl - s.bank).abs() < 1e-4);
        let (cap_r, _, _) = r.euler();
        assert!((cap_r - t.tug_heading).abs() < 1e-4);
    }

    #[test]
    fn sans_remorquage_le_cable_est_absent_et_le_remorqueur_aussi() {
        let mut sim = Sim::new(Scenario::rigid());
        for _ in 0..240 {
            sim.step();
        }
        let net = state_from_snapshot(&sim.snapshot(), sim.tick);
        assert_eq!(net.aircraft.len(), 1);
        assert_eq!(net.cable.status, CableStatus::Absent);
        let pose = pose_from_state(&net);
        assert!(pose.tug.is_none() && pose.glider.is_some());
    }

    #[test]
    fn le_cable_largue_et_le_cable_mou_se_distinguent() {
        let mut sim = Sim::new(scenario_remorque());
        for i in 0..(30.0 * 240.0) as usize {
            let mut c = tow::autopilot_with(&sim.snapshot(), false);
            c.release = if i > 20 * 240 { 1.0 } else { 0.0 };
            sim.set_controls(c);
            sim.step();
        }
        let net = state_from_snapshot(&sim.snapshot(), sim.tick);
        assert_eq!(net.cable.status, CableStatus::Released);
        assert_eq!(net.cable.tension_n, 0.0);
        // Remorqueur toujours présent, planeur libre.
        assert_eq!(net.aircraft.len(), 2);
    }

    #[test]
    fn un_quaternion_degenere_ne_donne_pas_de_nan() {
        let mut a = state_from_snapshot(&Sim::new(Scenario::rigid()).snapshot(), 0).aircraft[0];
        a.quat = [0.0; 4];
        let p = BodyPose::from_aircraft(&a);
        assert_eq!(p.quat, DQuat::IDENTITY);
        a.quat = [f32::NAN, 0.0, 0.0, 1.0];
        assert_eq!(BodyPose::from_aircraft(&a).quat, DQuat::IDENTITY);
    }

    #[test]
    fn erreur_d_attitude_insensible_au_signe_du_quaternion() {
        let q = DQuat::from_rotation_z(0.7);
        assert!(attitude_error(q, -q) < 1e-12);
        assert!((attitude_error(q, DQuat::from_rotation_z(0.8)) - 0.1).abs() < 1e-9);
    }
}
