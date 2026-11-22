//! Remorquage : un remorqueur à IA, un câble élastique, le planeur à 6 degrés de liberté au bout.
//!
//! Boucle d'un pas : le câble reçoit la position et la vitesse des deux crochets, rend la force sur chacun ; la force
//! sur le planeur s'applique à son crochet de nez (avec son bras de levier : la traction cabre ou pique le planeur) ;
//! la force sur le remorqueur le ralentit. Le faible maillon casse au-delà de sa tension de rupture, le pilote peut
//! larguer, et le remorqueur largue lui-même s'il monte trop haut. Après le largage ou la rupture, le câble reste
//! accroché au remorqueur et pend librement.
//!
//! Tous les paramètres du câble et du crochet sont des **hypothèses** tant qu'aucun relevé de remorquage réel n'existe
//! (BIBLE Q4, Q5) ; les performances du remorqueur viennent du catalogue (`fg_vol::tug`).

use fg_base::{DQuat, DT, DVec3, Ground};
use fg_vol::cable::{Cable, CableLoad, CableParams};
use fg_vol::rigid::{Airframe, RigidGlider, RigidState};
use fg_vol::tug::{TugAi, TugKind};

/// Nombre de nœuds du câble (16 segments + 1).
pub const TOW_NODES: usize = 17;
/// Vitesse de remorquage de travail (m/s) : 110 km/h. Hypothèse, à relever auprès du club (Q5).
pub const TOW_SPEED: f64 = 110.0 / 3.6;

/// Réglages d'un remorquage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TowSetup {
    pub tug: TugKind,
    /// Longueur du câble (m) : 40 à 60 m en pratique (`docs/recherche/11`).
    pub rope_m: f64,
    /// Hauteur (m au-dessus du sol) au-delà de laquelle le remorqueur largue lui-même, après 150 m de grâce.
    pub release_agl: f64,
    /// Tension de rupture du faible maillon (N). Hypothèse : 6 kN ≈ 1,1 fois le poids du planeur.
    pub weak_link_n: f64,
    /// Panne moteur du remorqueur à cet instant (s depuis le début du remorquage) ; `None` = pas de panne.
    pub tug_failure_at_s: Option<f64>,
    /// Départ au sol : les deux appareils sont arrêtés sur la piste, câble tendu, et décollent en remorquage.
    pub ground_start: bool,
    /// Cap de la piste et du remorquage (rad, repère du cœur : 0 = est, π/2 = nord). Fixé par `Scenario::start_heading`.
    pub heading: f64,
}

impl TowSetup {
    /// Commodore 180, câble de 60 m, largage automatique vers 600 m.
    pub fn commodore() -> Self {
        Self {
            tug: TugKind::Commodore180,
            rope_m: 60.0,
            release_agl: 600.0,
            weak_link_n: 6_000.0,
            tug_failure_at_s: None,
            ground_start: false,
            heading: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TowStatus {
    /// Câble en place : il peut tirer (ou être mou).
    Attached,
    /// Largué volontairement par le pilote ou par le remorqueur.
    Released,
    /// Faible maillon cassé.
    Broken,
}

/// Ce que le rendu doit savoir du remorquage.
#[derive(Clone, Copy, Debug)]
pub struct TowSnapshot {
    pub tug_pos: DVec3,
    pub tug_vel: DVec3,
    pub tug_quat: DQuat,
    /// Le remorqueur a perdu son moteur.
    pub tug_failed: bool,
    /// Le remorqueur roule encore sur la piste.
    pub tug_on_runway: bool,
    /// Cap de la piste (rad) : le pilote de test garde le planeur dans cet axe.
    pub heading0: f64,
    /// Cap (rad, repère du cœur) et inclinaison (rad) du remorqueur : le pilote de test les suit.
    pub tug_heading: f64,
    pub tug_bank: f64,
    pub tug_kind: TugKind,
    /// Tension au crochet du planeur (N), 0 si largué, rompu ou mou.
    pub tension: f64,
    pub status: TowStatus,
    pub nodes: [DVec3; TOW_NODES],
}

/// Pilote automatique de remorquage : garde le planeur derrière le remorqueur, un peu au-dessus de son sillage
/// (remorquage « haut »). Sert aux tests, aux captures d'écran et au banc de performances ; le joueur, lui, pilote.
///
/// Dès que le câble est largué ou rompu, il lâche les commandes : le planeur vole libre, il ne suit pas le
/// remorqueur qui dégage.
pub fn autopilot(s: &crate::Snapshot) -> fg_vol::Controls {
    autopilot_with(s, true)
}

/// Comme [`autopilot`]. Si `reacts` est vrai, le pilote largue dès que le remorqueur ralentit ou descend anormalement
/// (panne moteur) ; sinon il continue à le suivre : c'est ce qui mène au câble mou, puis à la collision.
pub fn autopilot_with(s: &crate::Snapshot, reacts: bool) -> fg_vol::Controls {
    let Some(tow) = s.tow.filter(|t| t.status == TowStatus::Attached) else {
        return fg_vol::Controls::default();
    };
    let v_tug = tow.tug_vel.truncate().length();
    // Au roulage le remorqueur est lent par construction : ce n'est pas une panne.
    let anomaly = !tow.tug_on_runway && (v_tug < 25.0 || tow.tug_vel.z < -1.0);
    let rel = s.pos - tow.tug_pos;
    // Écart latéral (positif à gauche de l'axe de piste) et écart de cap, dans le repère de la piste.
    // Au roulage on tient l'axe de la piste ; en l'air on suit le CAP DU REMORQUEUR (il peut virer, piloté par le joueur).
    let psi = if tow.tug_on_runway {
        tow.heading0
    } else {
        tow.tug_heading
    };
    let lateral = -rel.x * psi.sin() + rel.y * psi.cos();
    let d_heading = (s.heading - psi + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)
        - std::f64::consts::PI;
    // En l'air : 1,5 m au-dessus du centre du remorqueur. Au roulage : 0,8 m plus haut que lui (le planeur décolle le premier mais
    // reste bas, à ≈ 1 m, jusqu'à ce que lui-même décolle).
    let (target_z, k_z) = if tow.tug_on_runway {
        (0.8, 0.3)
    } else {
        (1.5, 0.02)
    };
    // Hauteur : on amortit la vitesse verticale relative.
    let pitch = if tow.tug_on_runway && s.airspeed < 15.0 {
        // Pas de portance suffisante : manche au neutre, le planeur roule.
        0.0
    } else {
        -(k_z * (rel.z - target_z) + 0.2 * (s.vel.z - tow.tug_vel.z))
    };
    // Latéral : le remorqueur vole plein est. Un écart au nord (y > 0) ou un cap trop au nord se corrigent en virant
    // à droite (inclinaison positive), qui fait tourner le cap vers le sud.
    // Anticipation : on prend l'inclinaison du remorqueur (même convention : négatif = aile gauche basse) pour
    // suivre ses virages sans retard ; au roulage il n'y en a pas.
    let ff = if tow.tug_on_runway { 0.0 } else { tow.tug_bank };
    let bank_cible = (0.012 * lateral + 0.8 * d_heading + ff).clamp(-0.5, 0.5);
    let roll = (2.5 * (bank_cible - s.bank)).clamp(-1.0, 1.0);
    // Au sol, le palonnier garde le planeur dans l'axe du remorqueur (la roue ne fait que résister latéralement).
    let rudder = if tow.tug_on_runway || s.agl < 3.0 {
        (0.15 * lateral + 1.5 * d_heading).clamp(-1.0, 1.0)
    } else {
        0.0
    };
    fg_vol::Controls {
        roll,
        pitch: pitch.clamp(-0.6, 0.6),
        rudder,
        release: if reacts && anomaly { 1.0 } else { 0.0 },
        ..Default::default()
    }
}

pub struct Tow {
    pub setup: TowSetup,
    pub tug: TugAi,
    pub cable: Cable,
    pub status: TowStatus,
    load: CableLoad,
    /// Instant du premier pas de remorquage (s), pour dater la panne.
    first_t: Option<f64>,
}

impl Tow {
    /// Place le remorqueur en vol à la vitesse de remorquage en `start`, et le planeur 60 m derrière, un mètre plus haut
    /// (remorquage « haut »), à l'incidence d'équilibre, câble tendu. Renvoie le remorquage, le planeur et la manche de
    /// compensation de vol libre.
    pub fn start(setup: TowSetup, start: DVec3, frame: Airframe) -> (Self, RigidGlider, f64) {
        let mut tug = TugAi::new(
            setup.tug.model(),
            start,
            setup.heading,
            TOW_SPEED,
            frame.mass,
        );
        // Les deux appareils partent déjà en montée stabilisée : pas d'à-coup de câble au départ.
        tug.start_climbing();
        let (ht, _) = tug.hook_world();

        let (mut g, pull) = RigidGlider::trimmed(frame, start, setup.heading, TOW_SPEED);
        // Incidence d'équilibre déduite du vol plané calé : assiette moins pente de la trajectoire.
        let horiz = g.state.vel.truncate().length();
        let path = g.state.vel.z.atan2(horiz);
        let alpha = g.state.euler().1 - path;
        // Le planeur monte avec le remorqueur : son assiette = pente de montée + incidence.
        let tug_v = tug.velocity();
        let climb_path = tug_v.z.atan2(tug_v.truncate().length());
        let q = RigidState::attitude(setup.heading, climb_path + alpha, 0.0);
        let hook_target = ht
            + DVec3::new(
                -setup.rope_m * setup.heading.cos(),
                -setup.rope_m * setup.heading.sin(),
                1.0,
            );
        g.state = RigidState {
            pos: hook_target - q * g.frame.hook,
            vel: tug.velocity(),
            q,
            omega: DVec3::ZERO,
        };

        let params = CableParams {
            length: setup.rope_m,
            weak_link: setup.weak_link_n,
            ..CableParams::default()
        };
        let (hg, _) = g.hook_world();
        let cable = Cable::between(ht, hg, params);
        let tow = Self {
            setup,
            tug,
            cable,
            status: TowStatus::Attached,
            load: CableLoad::default(),
            first_t: None,
        };
        (tow, g, pull)
    }

    /// Départ au sol : le planeur et le remorqueur sont arrêtés sur la piste en `(x, y)`, cap est, le remorqueur devant,
    /// câble tendu entre les deux crochets (aucun mou à reprendre : le remorqueur démarre doucement, poussée statique
    /// puis décroissante). Renvoie le remorquage, le planeur et la manche de compensation de vol libre.
    pub fn start_on_ground(
        setup: TowSetup,
        x: f64,
        y: f64,
        ground: &dyn Ground,
        frame: Airframe,
    ) -> (Self, RigidGlider, f64) {
        let h_g = ground.height(x, y);
        let model = setup.tug.model();
        // Le planeur est placé `rope_m` derrière le crochet du remorqueur.
        let tug = TugAi::on_ground(model, x, y, h_g, setup.heading, TOW_SPEED, frame.mass);
        let (ht, _) = tug.hook_world();
        let back = setup.rope_m + frame.hook.x;
        let (gx, gy) = (
            ht.x - back * setup.heading.cos(),
            ht.y - back * setup.heading.sin(),
        );
        let mut g = RigidGlider::on_ground(frame.clone(), gx, gy, setup.heading, ground);
        g.keep_active = true;
        let pull = RigidGlider::trimmed(frame, DVec3::new(0.0, 0.0, 1_000.0), 0.0, TOW_SPEED).1;
        let params = CableParams {
            length: setup.rope_m,
            weak_link: setup.weak_link_n,
            ..CableParams::default()
        };
        let (hg, _) = g.hook_world();
        let cable = Cable::between(ht, hg, params);
        let tow = Self {
            setup,
            tug,
            cable,
            status: TowStatus::Attached,
            load: CableLoad::default(),
            first_t: None,
        };
        (tow, g, pull)
    }

    /// Tension au crochet du planeur (N).
    pub fn tension(&self) -> f64 {
        if self.cable.is_attached() {
            self.load.on_b.length()
        } else {
            0.0
        }
    }

    fn release(&mut self, t: f64) {
        self.cable.release();
        self.tug.release(t);
        self.status = TowStatus::Released;
    }

    /// Avance d'un pas. `release` : la poignée de largage est tirée. `wind` : vent moyen pour la traînée du câble.
    pub fn step(
        &mut self,
        rg: &mut RigidGlider,
        release: bool,
        ground: &dyn Ground,
        wind: DVec3,
        t: f64,
    ) {
        let t0 = *self.first_t.get_or_insert(t);
        // Panne moteur du remorqueur programmée.
        if let Some(at) = self.setup.tug_failure_at_s
            && t - t0 >= at
        {
            self.tug.fail_engine(t);
        }
        if release && self.status == TowStatus::Attached {
            self.release(t);
        }
        let (hg, vg) = rg.hook_world();
        let (ht, vt) = self.tug.hook_world();
        let load = self.cable.step(DT, (ht, vt), (hg, vg), wind);
        self.load = load;
        if self.status == TowStatus::Attached && self.cable.is_broken() {
            self.status = TowStatus::Broken;
            self.tug.release(t);
        }
        let live = self.cable.is_attached();
        rg.keep_active = self.setup.ground_start && self.status == TowStatus::Attached;
        rg.hook_force = if live { load.on_b } else { DVec3::ZERO };

        let tug_ground = ground.height(self.tug.pos.x, self.tug.pos.y);
        // Le remorqueur largue lui-même s'il est monté bien au-delà de la hauteur prévue.
        if self.status == TowStatus::Attached
            && self.tug.pos.z - tug_ground > self.setup.release_agl + 150.0
        {
            self.release(t);
        }
        let on_tug = if live { load.on_a } else { DVec3::ZERO };
        self.tug.step(DT, on_tug, tug_ground, t);

        // Collision : le planeur qui rattrape un remorqueur ralenti le percute (câble mou, 7 m de l'un à l'autre).
        if rg.status == fg_vol::Status::Flying && (rg.state.pos - self.tug.pos).length() < 7.0 {
            rg.status = fg_vol::Status::Crashed;
            rg.failure = Some(fg_vol::rigid::Failure::Collision);
        }
    }

    pub fn snapshot(&self) -> TowSnapshot {
        let mut nodes = [DVec3::ZERO; TOW_NODES];
        for (slot, p) in nodes.iter_mut().zip(self.cable.node_positions()) {
            *slot = p;
        }
        TowSnapshot {
            tug_pos: self.tug.pos,
            tug_vel: self.tug.velocity(),
            tug_quat: self.tug.attitude(),
            tug_failed: self.tug.engine_failed(),
            tug_on_runway: self.tug.on_runway(),
            heading0: self.setup.heading,
            tug_heading: self.tug.heading,
            tug_bank: self.tug.bank,
            tug_kind: self.setup.tug,
            tension: self.tension(),
            status: self.status,
            nodes,
        }
    }
}
