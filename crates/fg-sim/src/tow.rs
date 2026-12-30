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
use fg_vol::tug::{SeparationConfig, Tug6Dof, TugAi, TugKind, TugPhase};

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
    /// Tension de rupture du faible maillon (N). 6 kN ≈ 1,1 fois le poids du planeur. Ordre de grandeur cohérent avec le TCDS EASA A.221
    /// (ASK 21, 24/07/2024, page 5) qui cite des résistances à la rupture de 600 ± 60 daN et de 1 000 ± 100 daN ; la mise en page du PDF
    /// ne permet pas de lire laquelle correspond au remorquage par avion (la plus faible, 600 daN, est la lecture retenue : NON CONFIRMÉ).
    pub weak_link_n: f64,
    /// Panne moteur du remorqueur à cet instant (s depuis le début du remorquage) ; `None` = pas de panne.
    pub tug_failure_at_s: Option<f64>,
    /// Rupture du câble en plein brin à cet instant (s depuis le début du remorquage) ; `None` = pas de rupture programmée.
    /// Indépendante du faible maillon : elle reproduit un câble qui lâche (usure, nœud) sans dépendre de la tension.
    pub rope_break_at_s: Option<f64>,
    /// Départ au sol : les deux appareils sont arrêtés sur la piste, câble tendu, et décollent en remorquage.
    pub ground_start: bool,
    /// Cycle d'attelage complet au sol (NG-08) : parking, mise en place, câble libre, vérification crochet, reprise du mou, départ, séparation et retour.
    pub ground_cycle: bool,
    /// Active le modèle rigide 6 DDL du remorqueur (NG-14) en vol.
    pub tug_6dof: bool,
    /// Règles configurables de séparation et retour circuit (NG-17) ; `None` conserve l'ancien dégagement pour les empreintes d'origine.
    pub separation: Option<SeparationConfig>,
    /// Cap de la piste et du remorquage (rad, repère du cœur : 0 = est, π/2 = nord). Fixé par `Scenario::start_heading`.
    pub heading: f64,
}

impl TowSetup {
    /// Écarts de ce remorquage aux limites du certificat du remorqueur (masse du planeur en kg, vitesse de travail
    /// [`TOW_SPEED`]). Vide si tout est dans le certificat **ou** si le certificat n'en donne pas pour ce type
    /// (`TugKind::tow_limits` = `None`) : une liste vide ne prouve alors rien. Le cœur n'interdit rien, il signale.
    pub fn ecarts_au_certificat(&self, glider_kg: f64) -> Vec<String> {
        match self.tug.tow_limits() {
            Some(l) => l.violations(self.tug.model().operating_kg, glider_kg, TOW_SPEED * 3.6),
            None => Vec::new(),
        }
    }

    /// Commodore 180, câble de 60 m, largage automatique vers 600 m.
    pub fn commodore() -> Self {
        Self {
            tug: TugKind::Commodore180,
            rope_m: 60.0,
            release_agl: 600.0,
            weak_link_n: 6_000.0,
            tug_failure_at_s: None,
            rope_break_at_s: None,
            ground_start: false,
            ground_cycle: false,
            tug_6dof: false,
            separation: None,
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

/// Phase détaillée du cycle d'attelage et de remorquage (NG-08).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum TowPhase {
    Parking = 0,
    TugTaxi = 1,
    CableFree = 2,
    HookCheck = 3,
    SlackTakeup = 4,
    ReadyForTakeoff = 5,
    TakeoffRoll = 6,
    Climb = 7,
    Released = 8,
    Broken = 9,
    Separation = 10,
    TugReturn = 11,
    Aborted = 12,
}

impl TowPhase {
    pub fn label_fr(self) -> &'static str {
        match self {
            Self::Parking => "Parqué en bout de piste",
            Self::TugTaxi => "Mise en place du remorqueur",
            Self::CableFree => "Câble libre au sol (en attente d'attelage)",
            Self::HookCheck => "Attache et vérification du crochet",
            Self::SlackTakeup => "Reprise du mou",
            Self::ReadyForTakeoff => "Câble tendu · prêt au départ",
            Self::TakeoffRoll => "Roulage de décollage",
            Self::Climb => "Montée en remorquage",
            Self::Released => "Câble largué",
            Self::Broken => "Rupture câble / faible maillon",
            Self::Separation => "Séparation planeur / remorqueur",
            Self::TugReturn => "Retour du remorqueur vers le terrain",
            Self::Aborted => "Départ interrompu · freinage sécurité",
        }
    }

    pub fn is_ground(self) -> bool {
        matches!(
            self,
            Self::Parking
                | Self::TugTaxi
                | Self::CableFree
                | Self::HookCheck
                | Self::SlackTakeup
                | Self::ReadyForTakeoff
                | Self::TakeoffRoll
                | Self::Aborted
        )
    }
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
    pub phase: TowPhase,
    /// Indice du segment où la rupture localisée du câble s'est produite.
    pub break_segment: Option<usize>,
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
    let v_tug = (tow.tug_vel - s.wind).truncate().length();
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
    // Hauteur : on amortit la vitesse verticale relative et, en l'air, la vitesse de tangage (sans elle l'assiette
    // oscille d'une douzaine de degrés). Le pilote distrait (`reacts` faux), qui ne largue pas, n'amortit pas non plus.
    let amorti = if tow.tug_on_runway || !reacts {
        0.0
    } else {
        1.2
    };
    let pitch = if tow.tug_on_runway && s.airspeed < 15.0 {
        // Pas de portance suffisante : manche au neutre, le planeur roule.
        0.0
    } else {
        -(k_z * (rel.z - target_z) + 0.2 * (s.vel.z - tow.tug_vel.z) + amorti * s.omega.y)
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

#[derive(Clone)]
pub struct Tow {
    pub setup: TowSetup,
    pub tug: TugAi,
    /// Dynamique rigide 6 DDL optionnelle du remorqueur (NG-14).
    pub tug_6dof: Option<Tug6Dof>,
    pub cable: Cable,
    pub status: TowStatus,
    pub phase: TowPhase,
    load: CableLoad,
    /// Instant du premier pas de remorquage (s), pour dater la panne.
    first_t: Option<f64>,
    home_xy: (f64, f64),
    glider_hook0: DVec3,
    phase_timer: f64,
    prev_ready: bool,
    six_dof_synced_air: bool,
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
        let tug_6dof = setup.tug_6dof.then(|| {
            let mut d6 = Tug6Dof::airborne(setup.tug, start, setup.heading);
            d6.pos = tug.pos;
            d6.vel = tug.velocity();
            d6.q = tug.attitude();
            d6
        });
        let tow = Self {
            setup,
            tug,
            tug_6dof,
            cable,
            status: TowStatus::Attached,
            phase: TowPhase::Climb,
            load: CableLoad::default(),
            first_t: None,
            home_xy: (start.x, start.y),
            glider_hook0: hg,
            phase_timer: 0.0,
            prev_ready: false,
            six_dof_synced_air: true,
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
        let tug_6dof = setup.tug_6dof.then(|| {
            let mut d6 = Tug6Dof::airborne(setup.tug, tug.pos, setup.heading);
            d6.vel = DVec3::ZERO;
            d6.q = tug.attitude();
            d6
        });
        let tow = Self {
            setup,
            tug,
            tug_6dof,
            cable,
            status: TowStatus::Attached,
            phase: TowPhase::TakeoffRoll,
            load: CableLoad::default(),
            first_t: None,
            home_xy: (x, y),
            glider_hook0: hg,
            phase_timer: 0.0,
            prev_ready: false,
            six_dof_synced_air: false,
        };
        (tow, g, pull)
    }

    /// Cycle d'attelage complet au sol (NG-08) : planeur parqué, remorqueur décalé devant en mise en place,
    /// câble libre posé au sol (`Cable::free_on_ground`).
    pub fn start_ground_cycle(
        setup: TowSetup,
        x: f64,
        y: f64,
        ground: &dyn Ground,
        frame: Airframe,
    ) -> (Self, RigidGlider, f64) {
        let h_g = ground.height(x, y);
        let (c, s) = (setup.heading.cos(), setup.heading.sin());
        let left = (-s, c);
        // Planeur placé sur la piste en `(gx, gy)`, exactement `setup.rope_m` derrière le futur point d'arrêt.
        let model = setup.tug.model();
        let ref_tug = TugAi::parked(model, x, y, h_g, setup.heading, TOW_SPEED, frame.mass);
        let (ht_ref, _) = ref_tug.hook_world();
        let back = setup.rope_m + frame.hook.x;
        let (gx, gy) = (ht_ref.x - back * c, ht_ref.y - back * s);
        let mut g = RigidGlider::on_ground(frame.clone(), gx, gy, setup.heading, ground);
        g.keep_active = true;
        let (hg, _) = g.hook_world();
        let pull =
            RigidGlider::trimmed(frame.clone(), DVec3::new(0.0, 0.0, 1_000.0), 0.0, TOW_SPEED).1;

        // Le remorqueur part parqué devant et légèrement décalé à gauche (roulage d'alignement avant piste).
        let start_dist = (setup.rope_m * 0.68).max(20.0);
        let tx = hg.x + c * start_dist + left.0 * 4.5;
        let ty = hg.y + s * start_dist + left.1 * 4.5;
        let th = ground.height(tx, ty);
        let tug = TugAi::parked(
            model,
            tx,
            ty,
            th,
            setup.heading - 0.18,
            TOW_SPEED,
            frame.mass,
        );
        let (ht, _) = tug.hook_world();

        let params = CableParams {
            length: setup.rope_m,
            weak_link: setup.weak_link_n,
            ..CableParams::default()
        };
        let cable = Cable::free_on_ground(ht, hg, params, ground);
        let mut setup = setup;
        setup.ground_start = true;
        setup.ground_cycle = true;
        let tug_6dof = setup.tug_6dof.then(|| {
            let mut d6 = Tug6Dof::airborne(setup.tug, tug.pos, setup.heading);
            d6.vel = DVec3::ZERO;
            d6.q = tug.attitude();
            d6
        });
        let tow = Self {
            setup,
            tug,
            tug_6dof,
            cable,
            status: TowStatus::Released,
            phase: TowPhase::Parking,
            load: CableLoad::default(),
            first_t: None,
            home_xy: (x, y),
            glider_hook0: hg,
            phase_timer: 0.0,
            prev_ready: false,
            six_dof_synced_air: false,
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
        if !matches!(self.phase, TowPhase::Aborted | TowPhase::Broken) {
            self.phase = TowPhase::Released;
            self.phase_timer = 0.0;
        }
    }

    fn set_phase(&mut self, next: TowPhase) {
        if self.phase != next {
            self.phase = next;
            self.phase_timer = 0.0;
        }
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
        self.step_with_commands(rg, release, false, false, ground, wind, t);
    }

    /// Avance d'un pas avec les commandes du cycle d'attelage (`tow_ready`, `tow_abort`).
    #[allow(clippy::too_many_arguments)]
    pub fn step_with_commands(
        &mut self,
        rg: &mut RigidGlider,
        release: bool,
        tow_ready: bool,
        tow_abort: bool,
        ground: &dyn Ground,
        wind: DVec3,
        t: f64,
    ) {
        let t0 = *self.first_t.get_or_insert(t);
        let ready_edge = tow_ready && !self.prev_ready;
        self.prev_ready = tow_ready;
        self.phase_timer += DT;

        if self.setup.ground_cycle {
            let abort_now = tow_abort || (release && self.phase.is_ground());
            if abort_now && self.phase.is_ground() && self.phase != TowPhase::Aborted {
                if self.cable.is_attached() {
                    self.cable.release();
                } else {
                    self.cable.release_both();
                }
                self.status = TowStatus::Released;
                self.tug.phase = TugPhase::Idle;
                self.tug.turn_rate = 0.0;
                self.set_phase(TowPhase::Aborted);
            }
            match self.phase {
                TowPhase::Parking => {
                    if self.phase_timer >= 0.4 || ready_edge {
                        self.tug.phase = TugPhase::Taxi { target_speed: 3.5 };
                        self.set_phase(TowPhase::TugTaxi);
                    }
                }
                TowPhase::TugTaxi => {
                    let (c, s) = (self.setup.heading.cos(), self.setup.heading.sin());
                    let target_hook = self.glider_hook0
                        + DVec3::new(
                            c * self.setup.rope_m * 0.90,
                            s * self.setup.rope_m * 0.90,
                            0.0,
                        );
                    let target_tug_xy =
                        target_hook.truncate() + DVec3::new(c * 3.5, s * 3.5, 0.0).truncate();
                    let to_tgt = target_tug_xy - self.tug.pos.truncate();
                    let dist = to_tgt.length();
                    let err = if dist > 1.5 {
                        let desired = to_tgt.y.atan2(to_tgt.x);
                        (desired - self.tug.heading + std::f64::consts::PI)
                            .rem_euclid(std::f64::consts::TAU)
                            - std::f64::consts::PI
                    } else {
                        (self.setup.heading - self.tug.heading + std::f64::consts::PI)
                            .rem_euclid(std::f64::consts::TAU)
                            - std::f64::consts::PI
                    };
                    self.tug.turn_rate = (1.8 * err).clamp(-0.65, 0.65);
                    if dist < 1.5 && err.abs() < 0.08 {
                        self.tug.phase = TugPhase::Idle;
                        self.tug.turn_rate = 0.0;
                        self.tug.heading = self.setup.heading;
                        self.set_phase(TowPhase::CableFree);
                    }
                }
                TowPhase::CableFree => {
                    self.tug.turn_rate = 0.0;
                    if tow_ready {
                        let (hg, _) = rg.hook_world();
                        let (ht, _) = self.tug.hook_world();
                        self.cable = Cable::free_on_ground(ht, hg, *self.cable.params(), ground);
                        self.cable.set_attachments(true, true);
                        self.status = TowStatus::Attached;
                        self.set_phase(TowPhase::HookCheck);
                    }
                }
                TowPhase::HookCheck => {
                    if self.phase_timer >= 0.8 && !self.cable.is_broken() {
                        self.tug.phase = TugPhase::Taxi { target_speed: 1.5 };
                        self.set_phase(TowPhase::SlackTakeup);
                    }
                }
                TowPhase::SlackTakeup => {
                    if self.tension() >= 45.0 {
                        self.tug.phase = TugPhase::Idle;
                        self.set_phase(TowPhase::ReadyForTakeoff);
                    }
                }
                TowPhase::ReadyForTakeoff if ready_edge => {
                    self.tug.phase = TugPhase::GroundRoll;
                    self.set_phase(TowPhase::TakeoffRoll);
                }
                _ => {}
            }
        }

        // Panne moteur du remorqueur programmée.
        if let Some(at) = self.setup.tug_failure_at_s
            && t - t0 >= at
        {
            self.tug.fail_engine(t);
        }
        if let Some(at) = self.setup.rope_break_at_s
            && t - t0 >= at
            && self.status == TowStatus::Attached
            && !self.cable.is_broken()
        {
            self.cable.decouple_at(self.cable.params().segments / 2);
        }
        if release && self.status == TowStatus::Attached {
            self.release(t);
        }
        let (hg, vg) = rg.hook_world();
        let (ht, vt) = if !self.phase.is_ground()
            && let Some(d6) = &self.tug_6dof
        {
            d6.hook_world()
        } else {
            self.tug.hook_world()
        };
        let load = self
            .cable
            .step_on_ground(DT, (ht, vt), (hg, vg), wind, ground);
        self.load = load;
        if self.status == TowStatus::Attached && self.cable.is_broken() {
            self.status = TowStatus::Broken;
            self.tug.release(t);
            self.set_phase(TowPhase::Broken);
        }
        let live = self.cable.is_attached();
        rg.keep_active = self.setup.ground_start
            && (self.status == TowStatus::Attached
                || (self.setup.ground_cycle
                    && self.phase.is_ground()
                    && self.phase != TowPhase::Aborted));
        rg.hook_force = if live { load.on_b } else { DVec3::ZERO };

        let tug_pos_ref = self
            .tug_6dof
            .as_ref()
            .filter(|_| !self.phase.is_ground())
            .map_or(self.tug.pos, |d6| d6.pos);
        let tug_ground = ground.height(tug_pos_ref.x, tug_pos_ref.y);
        // Le remorqueur largue lui-même s'il est monté bien au-delà de la hauteur prévue.
        if self.status == TowStatus::Attached
            && tug_pos_ref.z - tug_ground > self.setup.release_agl + 150.0
        {
            self.release(t);
        }
        let on_tug = load.on_a;
        if let Some(sep) = self.setup.separation {
            let ahead_x = self.tug.pos.x + 150.0 * self.tug.heading.cos();
            let ahead_y = self.tug.pos.y + 150.0 * self.tug.heading.sin();
            let ahead_ground = ground.height(ahead_x, ahead_y);
            match self.tug.phase {
                TugPhase::Released { .. } => {
                    self.tug
                        .step_separation_safe(DT, sep, tug_ground, ahead_ground, rg.state.pos);
                }
                TugPhase::Return { target, altitude_m } => {
                    self.tug.step_return_safe(
                        DT,
                        sep,
                        target,
                        altitude_m,
                        tug_ground,
                        ahead_ground,
                        self.setup.heading,
                    );
                }
                _ => self.tug.step(DT, on_tug, tug_ground, t),
            }
        } else {
            self.tug.step(DT, on_tug, tug_ground, t);
        }
        // En l'air le remorqueur tient sa vitesse par rapport à l'air : le vent l'emporte, comme le planeur.
        self.tug.vent_sol = DVec3::new(wind.x, wind.y, 0.0);
        self.tug.set_wind(if self.tug.on_runway() {
            DVec3::ZERO
        } else {
            wind
        });
        if let Some(d6) = &mut self.tug_6dof {
            if self.phase.is_ground() || self.tug.on_runway() {
                d6.pos = self.tug.pos;
                d6.vel = self.tug.velocity();
                d6.q = self.tug.attitude();
                d6.omega = DVec3::ZERO;
                self.six_dof_synced_air = false;
            } else {
                if !self.six_dof_synced_air {
                    d6.pos = self.tug.pos;
                    d6.vel = self.tug.velocity();
                    d6.q = self.tug.attitude();
                    self.six_dof_synced_air = true;
                }
                d6.throttle = if self.tug.engine_failed() {
                    0.0
                } else {
                    self.tug.throttle
                };
                d6.step(
                    DT,
                    wind,
                    on_tug,
                    tug_ground,
                    self.tug.heading,
                    self.tug.pitch + (0.03 * (d6.airspeed_ms - TOW_SPEED)).clamp(-0.2, 0.2),
                );
            }
        }

        // Mise à jour sémantique des phases de vol, largage, séparation et retour.
        match self.phase {
            TowPhase::TakeoffRoll if !self.tug.on_runway() => {
                self.set_phase(TowPhase::Climb);
            }
            TowPhase::Released => {
                if self.phase_timer >= 2.0
                    && (self.tug.pos - rg.state.pos).length() > self.setup.rope_m * 0.8
                {
                    self.set_phase(TowPhase::Separation);
                }
            }
            TowPhase::Separation if self.phase_timer >= 8.0 => {
                if self.setup.ground_cycle {
                    let h = ground.height(self.home_xy.0, self.home_xy.1);
                    self.tug.phase = TugPhase::Return {
                        target: DVec3::new(self.home_xy.0, self.home_xy.1, h),
                        altitude_m: 80.0,
                    };
                }
                self.set_phase(TowPhase::TugReturn);
            }
            _ => {}
        }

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
        let (tug_pos, tug_vel, tug_quat, tug_heading, tug_bank) = if !self.phase.is_ground()
            && let Some(d6) = &self.tug_6dof
        {
            let (h, _p, b) = RigidState {
                pos: d6.pos,
                vel: d6.vel,
                q: d6.q,
                omega: d6.omega,
            }
            .euler();
            (d6.pos, d6.vel, d6.q, h, b)
        } else {
            (
                self.tug.pos,
                self.tug.velocity(),
                self.tug.attitude(),
                self.tug.heading,
                self.tug.bank,
            )
        };
        TowSnapshot {
            tug_pos,
            tug_vel,
            tug_quat,
            tug_failed: self.tug.engine_failed(),
            tug_on_runway: self.tug.on_runway(),
            heading0: self.setup.heading,
            tug_heading,
            tug_bank,
            tug_kind: self.setup.tug,
            tension: self.tension(),
            status: self.status,
            phase: self.phase,
            break_segment: self.cable.break_segment(),
            nodes,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Flat100;
    impl Ground for Flat100 {
        fn height(&self, _x: f64, _y: f64) -> f64 {
            100.0
        }
    }

    #[test]
    fn ng14_tow_avec_remorqueur_6ddl_grimpe_et_expose_couple_crochet() {
        let setup = TowSetup {
            tug: TugKind::Wt9Dynamic,
            tug_6dof: true,
            ..TowSetup::commodore()
        };
        let (mut tow, mut glider, pull) = Tow::start(
            setup,
            DVec3::new(0.0, 0.0, 600.0),
            Airframe::ask21_estimate(),
        );
        let z0 = tow.snapshot().tug_pos.z;
        let mut max_hook_moment: f64 = 0.0;
        for i in 0..480 {
            let t = i as f64 * DT;
            let ctrl = fg_vol::rigid::Controls6 {
                elevator: pull,
                gear: 1.0,
                ..fg_vol::rigid::Controls6::default()
            };
            tow.step(&mut glider, false, &Flat100, DVec3::new(0.0, 5.0, 0.0), t);
            glider.step(&ctrl, DVec3::new(0.0, 5.0, 0.0), &Flat100);
            if let Some(d6) = tow.tug_6dof.as_ref() {
                max_hook_moment = max_hook_moment.max(d6.hook_moment_body.length());
            }
        }
        assert!(max_hook_moment > 1.0, "moment crochet={max_hook_moment}");
        assert!(tow.snapshot().tug_pos.z > z0);
    }

    #[test]
    fn ng15_snapshot_expose_le_segment_rompu() {
        let setup = TowSetup {
            weak_link_n: 500.0,
            ..TowSetup::commodore()
        };
        let (mut tow, mut glider, pull) = Tow::start(
            setup,
            DVec3::new(0.0, 0.0, 600.0),
            Airframe::ask21_estimate(),
        );
        for i in 0..240 {
            let t = i as f64 * DT;
            let ctrl = fg_vol::rigid::Controls6 {
                elevator: pull - 0.5,
                airbrake: 1.0,
                gear: 1.0,
                ..fg_vol::rigid::Controls6::default()
            };
            tow.step(&mut glider, false, &Flat100, DVec3::ZERO, t);
            glider.step(&ctrl, DVec3::ZERO, &Flat100);
            if tow.status == TowStatus::Broken {
                break;
            }
        }
        assert_eq!(tow.status, TowStatus::Broken);
        assert!(tow.snapshot().break_segment.is_some());
    }

    #[test]
    fn les_masses_et_la_vitesse_de_remorquage_respectent_le_certificat_des_commodore() {
        // Le planeur à la masse maximale du 180 (ASK 21, 600 kg) : dans le certificat ; la vitesse de travail aussi.
        let c180 = TowSetup::commodore();
        assert_eq!(c180.ecarts_au_certificat(600.0), Vec::<String>::new());
        // Le même planeur derrière le Commodore 150 (500 kg au plus) dépasse : un seul écart, qui nomme la limite et la source.
        let c150 = TowSetup {
            tug: TugKind::Commodore150,
            ..TowSetup::commodore()
        };
        let ecarts = c150.ecarts_au_certificat(600.0);
        assert_eq!(ecarts.len(), 1, "{ecarts:?}");
        assert!(
            ecarts[0].contains("500 kg") && ecarts[0].contains("EASA.A.379"),
            "{ecarts:?}"
        );
        assert!(c150.ecarts_au_certificat(500.0).is_empty());
        // Au-delà de 600 kg même le 180 est dépassé.
        assert_eq!(c180.ecarts_au_certificat(650.0).len(), 1);
        // Le remorqueur lui-même reste sous sa masse maximale en remorquage (780 / 760 kg) : masse d'exploitation du modèle.
        for k in [TugKind::Commodore180, TugKind::Commodore150] {
            let limites = k.tow_limits().expect("limites du certificat");
            let m = k.model().operating_kg;
            assert!(m <= limites.tug_max_kg.value, "{} : {m} kg", k.name());
        }
        // Un type sans chiffre dans le certificat n'en reçoit pas : on ne l'invente pas.
        assert!(TugKind::Dr400_180R.tow_limits().is_none());
        assert!(TugKind::Wt9Dynamic.tow_limits().is_none());
    }
}
