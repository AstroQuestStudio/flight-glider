//! Planeur en corps rigide à 6 degrés de liberté (marche M0 de l'ADR 0004 §2.8).
//!
//! Repères : monde = x est, y nord, z haut (celui du cœur) ; corps = x avant, y droite, z bas (convention de la
//! mécanique du vol). L'orientation est un quaternion corps → monde. Intégration RK4 au pas fixe `DT`.
//!
//! Ce que le modèle sait faire : stabilité statique et dynamique (phugoïde, courte période, roulis, spirale, lacet),
//! décrochage avec perte de portance et de commande, autorotation (début de vrille) par inversion de l'amortissement
//! en roulis, aérofreins, contacts avec le sol (roue, béquilles, bouts d'aile) et rupture sur impact.
//!
//! Ce qu'il ne sait pas encore (marche M1, « bandes ») : décrochage différentiel gauche/droite réel, flexion, effet de sol,
//! déformation de la polaire avec les volets, moteur. La vrille y est donc **approchée** par l'inversion de l'amortissement.
//!
//! ## Origine des valeurs (ASH 31 Mi, 21 m — `docs/recherche/04`)
//! * **[Fait]** surface 13,16 m², envergure 21,0 m, empennage horizontal 0,988 m² et vertical 1,064 m², aérofreins
//!   0,355 m² (paire), masse à vide ≈ 455 kg, masse max 700 kg.
//! * **Calé sur la polaire** : traînée de profil et coefficient induit sont **déduits** de la chute mini 0,47 m/s et de la
//!   finesse 56 à 540 kg (`polar_coeffs`), donc le vol plané reproduit ces deux chiffres par construction.
//! * **[Estimation], NON VÉRIFIÉ** : inerties, bras de levier, dérivées de stabilité et de commande, débattements,
//!   marge statique, points de contact, seuils de rupture. Ils viennent de formules classiques d'avant-projet
//!   (pente de portance de Helmbold, volumes d'empennage) et de l'ordre de grandeur de planeurs de classe comparable.
//!   Aucun pilote d'ASH 31 n'a encore jugé le comportement : le planeur reste « approché ».

use fg_base::{DMat3, DQuat, DT, DVec3, G, Ground, geo::isa, smoothstep};

use crate::{BEST_GLIDE, Controls, Status, polar_coeffs};

/// Commandes de pilotage, chacune entre −1 et +1 (aérofreins entre 0 et 1).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Controls6 {
    /// Manche à droite = +1 : inclinaison à droite.
    pub aileron: f64,
    /// Manche tiré = +1 : cabré.
    pub elevator: f64,
    /// Palonnier droit = +1 : lacet à droite.
    pub rudder: f64,
    pub airbrake: f64,
}

impl Controls6 {
    /// Conversion depuis les commandes simplifiées du clavier (roulis et tangage seulement).
    pub fn from_simple(c: &Controls, trim_pull: f64) -> Self {
        Self {
            aileron: c.roll,
            elevator: (trim_pull + c.pitch * 0.5).clamp(-1.0, 1.0),
            rudder: 0.0,
            airbrake: c.airbrake,
        }
    }
}

/// Écoulement d'air autour du planeur pendant un pas : vent au centre de gravité, plus les rotations apparentes de
/// l'air dues aux gradients de vent. Un thermique dont le bord traverse l'envergure soulève une aile plus que
/// l'autre : l'aile entrante voit une incidence plus forte, ce qui fait rouler le planeur (`p_gust`) ; une rafale qui
/// frappe l'aile avant la queue le fait tanguer (`q_gust`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Airflow {
    /// Vent au centre de gravité (m/s, monde).
    pub wind: DVec3,
    /// Vitesse de roulis apparente de l'air (rad/s) : 2·(w_haut_droite − w_haut_gauche)/envergure.
    pub p_gust: f64,
    /// Vitesse de tangage apparente de l'air (rad/s) : (w_haut_queue − w_haut_cg)/bras de levier de l'empennage.
    pub q_gust: f64,
}

impl Airflow {
    /// Vent uniforme : pas de gradient.
    pub fn uniform(wind: DVec3) -> Self {
        Self {
            wind,
            p_gust: 0.0,
            q_gust: 0.0,
        }
    }

    /// Écoulement déduit du vent en quatre points : centre de gravité, bouts de demi-ailes (±b/4) et queue.
    /// `wind_at` donne le vent (monde) en un point du monde. Les composantes « vers le haut du corps » servent
    /// aux gradients.
    pub fn sample(frame: &Airframe, s: &RigidState, wind_at: &dyn Fn(DVec3) -> DVec3) -> Self {
        let up_body = |w: DVec3| -(s.q.inverse() * w).z;
        let b4 = frame.span / 4.0;
        let cg = wind_at(s.pos);
        let right = wind_at(s.pos + s.q * DVec3::new(0.0, b4, 0.0));
        let left = wind_at(s.pos + s.q * DVec3::new(0.0, -b4, 0.0));
        let tail = wind_at(s.pos + s.q * DVec3::new(-frame.tail_arm, 0.0, 0.0));
        Self {
            wind: cg,
            p_gust: 2.0 * (up_body(right) - up_body(left)) / frame.span,
            q_gust: (up_body(tail) - up_body(cg)) / frame.tail_arm,
        }
    }
}

/// Limites structurelles : vitesses (vitesses équivalentes, m/s) et facteurs de charge limites.
/// Ce qui dépasse 1,5 fois la charge limite (charge ultime) ou la vitesse de flottement casse la cellule.
#[derive(Clone, Copy, Debug)]
pub struct StructuralLimits {
    /// Vitesse de manœuvre V_A et vitesse à ne jamais dépasser V_NE (m/s).
    pub v_a: f64,
    pub vne: f64,
    /// Facteurs de charge limites positif et négatif jusqu'à V_A, puis jusqu'à V_NE.
    pub n_pos_a: f64,
    pub n_neg_a: f64,
    pub n_pos_ne: f64,
    pub n_neg_ne: f64,
    /// Coefficient de sécurité entre la charge limite et la charge de rupture (estimation courante : 1,5).
    pub safety_factor: f64,
    /// La vitesse de flottement vaut V_NE divisée par cette marge (V_NE ≤ 0,9·V_D) : 1/0,9.
    pub flutter_margin: f64,
}

impl StructuralLimits {
    /// ASH 31 Mi (TCDS p. 6, `docs/recherche/04`) : V_NE 270 km/h, V_A 200 km/h, +5,3/−2,65 g jusqu'à V_A,
    /// +4,0/−1,5 g jusqu'à V_NE. [Fait] ; coefficient de sécurité 1,5 et marge de flottement : estimations.
    pub fn ash31mi() -> Self {
        Self {
            v_a: 200.0 / 3.6,
            vne: 270.0 / 3.6,
            n_pos_a: 5.3,
            n_neg_a: -2.65,
            n_pos_ne: 4.0,
            n_neg_ne: -1.5,
            safety_factor: 1.5,
            flutter_margin: 1.0 / 0.9,
        }
    }

    /// Facteurs de charge limites (positif, négatif) à la vitesse équivalente `eas` : constants jusqu'à V_A, puis
    /// décroissants linéairement jusqu'à V_NE.
    pub fn limit_loads(&self, eas: f64) -> (f64, f64) {
        let k = ((eas - self.v_a) / (self.vne - self.v_a)).clamp(0.0, 1.0);
        (
            self.n_pos_a + (self.n_pos_ne - self.n_pos_a) * k,
            self.n_neg_a + (self.n_neg_ne - self.n_neg_a) * k,
        )
    }
}

/// Cause d'une destruction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// Impact trop violent avec le sol.
    Impact,
    /// Facteur de charge au-delà de la charge de rupture : les ailes cassent.
    Overload,
    /// Vitesse au-delà de la vitesse de flottement : les gouvernes ou les ailes se désintègrent.
    Flutter,
    /// Collision avec un autre appareil (remorqueur).
    Collision,
}

/// Moment piqueur supplémentaire en plein décrochage et efficacité résiduelle de la gouverne décrochée (0..1).
/// NON VÉRIFIÉ : choisis pour que le planeur reste en décrochage entretenu manche à fond au lieu de basculer.
const STALL_PITCH_EXTRA: f64 = 0.6;
const STALL_ELEVATOR_FLOOR: f64 = 0.5;

/// Type de point de contact avec le sol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContactKind {
    Wheel,
    /// Roulette de queue : roule comme la roue principale (frottement de roulement faible), moins guidée latéralement.
    TailWheel,
    Skid,
    WingTip,
    /// Arrière du fuselage (patin de queue, dérive) : un contact ici est une faute de pilotage.
    Tail,
}

#[derive(Clone, Copy, Debug)]
pub struct ContactPoint {
    /// Position dans le repère corps (m), z vers le bas.
    pub pos: DVec3,
    pub kind: ContactKind,
}

/// Données du planeur.
#[derive(Clone, Debug)]
pub struct Airframe {
    pub mass: f64,
    pub wing_area: f64,
    pub span: f64,
    /// Corde moyenne (m).
    pub chord: f64,
    /// Bras de levier de l'empennage par rapport au centre de gravité (m). Estimation.
    pub tail_arm: f64,
    /// Crochet de remorquage (déclencheur de nez) dans le repère corps (m, z vers le bas). Estimation.
    pub hook: DVec3,
    /// Point d'application de la poussée de l'hélice dans le repère corps (m, z vers le bas). Estimation : l'hélice du
    /// mât sort au-dessus du fuselage derrière la verrière, donc au-dessus du centre de gravité (la puissance fait piquer).
    pub thrust_point: DVec3,
    /// Moments d'inertie Ixx, Iyy, Izz (kg·m²). Estimation.
    pub inertia: DVec3,
    pub cl_alpha: f64,
    /// Incidence de portance nulle (rad).
    pub alpha0: f64,
    pub cl_max: f64,
    pub cd0: f64,
    pub k_induced: f64,
    pub cm0: f64,
    pub cm_alpha: f64,
    pub cm_q: f64,
    /// Moment de tangage par unité de manche tiré (par radian de braquage × débattement).
    pub cm_pull: f64,
    pub cy_beta: f64,
    pub cl_beta: f64,
    pub cl_p: f64,
    /// Amortissement en roulis une fois décroché (positif = autorotation).
    pub cl_p_stalled: f64,
    pub cl_r: f64,
    /// Roulis par unité de manche latéral.
    pub cl_aileron: f64,
    pub cn_beta: f64,
    pub cn_p: f64,
    pub cn_r: f64,
    /// Lacet inverse par unité de manche latéral (négatif).
    pub cn_aileron: f64,
    /// Lacet par unité de palonnier.
    pub cn_rudder: f64,
    /// Surcroît de traînée et perte de portance des aérofreins à fond.
    pub cd_brake: f64,
    pub cl_brake: f64,
    pub contacts: Vec<ContactPoint>,
    /// Vitesse d'impact verticale (m/s) au-delà de laquelle la roue ou la béquille casse (hypothèse).
    pub gear_limit: f64,
    /// Vitesse d'impact (m/s) au-delà de laquelle un bout d'aile ou la queue casse (hypothèse).
    pub structure_limit: f64,
    /// Limites de vitesse et de charge de la cellule.
    pub limits: StructuralLimits,
}

impl Airframe {
    /// ASH 31 Mi 21 m à 540 kg, estimation d'avant-projet. Voir l'entête du module pour ce qui est fait ou estimé.
    pub fn ash31_21m_estimate() -> Self {
        let (mass, s, b) = (540.0, 13.16, 21.0);
        let chord = s / b;
        let w = mass * G;
        // Polaire de référence : w = a/V + b·V³ avec W/S ; cd0 = 2·b·W/(ρ S), k = a·ρ·S/(2 W).
        let (pa, pb) = polar_coeffs();
        let rho = isa::RHO0;
        let cd0 = 2.0 * pb * w / (rho * s);
        let k = pa * rho * s / (2.0 * w);

        // Empennages : bras de levier estimé 4,2 m (NON VÉRIFIÉ).
        let (st, sv, arm) = (0.988, 1.064, 4.2);
        let (vh, vv) = (st * arm / (s * chord), sv * arm / (s * b));
        let (cla_t, cla_v, eta) = (4.0, 3.0, 0.9);
        // Pente de portance de l'aile (Helmbold) puis de l'ensemble.
        let ar = b * b / s;
        let cl_alpha_wing = 2.0 * std::f64::consts::PI * ar / (2.0 + (4.0 + ar * ar).sqrt());
        let cl_alpha = 0.96 * cl_alpha_wing; // aile + fuselage + empennage, ordre de grandeur
        let alpha0 = -0.05;
        let static_margin = 0.10;
        let cm_alpha = -cl_alpha * static_margin;
        // Amortissement en tangage de l'empennage, majoré de 70 % pour tenir compte du retard de déflexion (Cmα̇), que
        // ce modèle ne représente pas séparément. Valeur CALÉE (diag_sensibilite) : avec le terme seul, la phugoïde
        // diverge (×9 en 160 s) ; avec ×1,7 elle est stable comme celle d'un vrai planeur laissé mains libres.
        // NON VÉRIFIÉ : à remplacer par des valeurs identifiées sur le vrai planeur (marche M3).
        let cm_q = -2.0 * cla_t * vh * (arm / chord) * eta * 1.7;
        // Braquage maximal de la gouverne de profondeur 0,35 rad, efficacité τ = 0,5.
        let cm_de = -cla_t * vh * 0.5 * eta;
        let cm_pull = -cm_de * 0.35;
        // Portance max déduite d'un décrochage à 73 km/h (milieu de 69–77, estimation `04` §3) à 540 kg.
        let vs = 73.0 / 3.6;
        let cl_max = 2.0 * w / (rho * s * vs * vs);
        // Moment nul à la portance de finesse max, manche au neutre : le planeur vole « compensé » à ≈ 100 km/h.
        // Le moment de tangage se mesure depuis l'incidence de portance nulle : Cm = cm0 + cmα·(α − α0).
        let cl_bg = (cd0 / k).sqrt();
        let cm0 = -cm_alpha * (cl_bg / cl_alpha);

        Self {
            mass,
            wing_area: s,
            span: b,
            chord,
            tail_arm: arm,
            // Crochet de nez : 1,9 m en avant du centre de gravité, 0,35 m sous lui (NON VÉRIFIÉ, relevé à faire).
            hook: DVec3::new(1.9, 0.0, 0.35),
            // Hélice à 0,8 m derrière le centre de gravité et 0,6 m au-dessus (NON VÉRIFIÉ, relevé à faire).
            thrust_point: DVec3::new(-0.8, 0.0, -0.6),
            // Rayons de giration estimés : kx = 0,145 b, ky = 1,4 m, kz = √(kx²+ky²).
            inertia: DVec3::new(
                mass * (0.145 * b) * (0.145 * b),
                mass * 1.4 * 1.4,
                mass * ((0.145 * b).powi(2) + 1.4 * 1.4),
            ),
            cl_alpha,
            alpha0,
            cl_max,
            cd0,
            k_induced: k,
            cm0,
            cm_alpha,
            cm_q,
            cm_pull,
            cy_beta: -0.30,
            cl_beta: -0.08,
            cl_p: -0.55,
            cl_p_stalled: 0.15,
            cl_r: 0.10,
            // p̂ = Clδa·δ/|Clp| ; 0,07 de Cl à pleine manche donne ≈ 20 °/s à 30 m/s (ordre de grandeur de classe).
            cl_aileron: 0.07,
            cn_beta: 0.05,
            cn_p: -0.02,
            cn_r: -0.06,
            cn_aileron: -0.012,
            cn_rudder: cla_v * vv * eta * 0.5 * 0.45,
            // Aérofreins : 0,355 m² de plaque à CD ≈ 1,1 → ΔCD ≈ 0,030 (estimation `04` §6).
            cd_brake: 0.355 * 1.1 / s,
            cl_brake: -0.06,
            contacts: vec![
                ContactPoint {
                    pos: DVec3::new(0.15, 0.0, 0.55),
                    kind: ContactKind::Wheel,
                },
                ContactPoint {
                    pos: DVec3::new(2.0, 0.0, 0.35),
                    kind: ContactKind::Skid,
                },
                ContactPoint {
                    // Roulette de queue haute : assiette de roulage ≈ 8° cabré, d'où une portance suffisante pour décoller
                    // vers 90 km/h sans volets (NON VÉRIFIÉ : relevé de la géométrie du train à faire).
                    pos: DVec3::new(-3.6, 0.0, 0.0),
                    kind: ContactKind::TailWheel,
                },
                ContactPoint {
                    pos: DVec3::new(-4.4, 0.0, -0.3),
                    kind: ContactKind::Tail,
                },
                ContactPoint {
                    pos: DVec3::new(-0.3, 10.5, 0.15),
                    kind: ContactKind::WingTip,
                },
                ContactPoint {
                    pos: DVec3::new(-0.3, -10.5, 0.15),
                    kind: ContactKind::WingTip,
                },
            ],
            gear_limit: 4.5,
            structure_limit: 2.5,
            limits: StructuralLimits::ash31mi(),
        }
    }

    /// Même cellule à une autre masse (l'eau, les passagers). Les inerties suivent la masse.
    pub fn with_mass(&self, mass: f64) -> Self {
        let r = mass / self.mass;
        // La polaire est celle de 540 kg : à une autre masse, la charge alaire change donc `cl_max` mais pas cd0 ni k.
        let w0 = self.mass * G;
        let cl_max = self.cl_max * w0 / (mass * G) * (mass / self.mass); // cl_max est une propriété de l'aile
        let _ = cl_max;
        Self {
            mass,
            inertia: self.inertia * r,
            ..self.clone()
        }
    }

    /// Vitesse de décrochage en vol rectiligne en air standard au niveau de la mer (m/s).
    pub fn stall_speed(&self, load_factor: f64) -> f64 {
        self.stall_speed_at(load_factor, 0.0)
    }

    /// Vitesse (vraie, m/s) de décrochage à l'altitude pression `h` : elle croît quand la densité baisse.
    pub fn stall_speed_at(&self, load_factor: f64, h: f64) -> f64 {
        (2.0 * self.mass * G * load_factor / (isa::density(h) * self.wing_area * self.cl_max))
            .sqrt()
    }
}

/// État du corps rigide.
#[derive(Clone, Copy, Debug)]
pub struct RigidState {
    pub pos: DVec3,
    pub vel: DVec3,
    /// Orientation corps → monde.
    pub q: DQuat,
    /// Vitesse de rotation dans le repère corps (p, q, r) en rad/s.
    pub omega: DVec3,
}

impl RigidState {
    /// Orientation à partir du cap (0 = est, sens trigonométrique), de l'assiette et de l'inclinaison (positive à droite).
    pub fn attitude(heading: f64, pitch: f64, bank: f64) -> DQuat {
        let f = DVec3::new(
            heading.cos() * pitch.cos(),
            heading.sin() * pitch.cos(),
            pitch.sin(),
        );
        let r0 = f.cross(DVec3::Z).normalize();
        let d0 = f.cross(r0);
        let (sb, cb) = bank.sin_cos();
        let right = r0 * cb + d0 * sb;
        let down = d0 * cb - r0 * sb;
        DQuat::from_mat3(&DMat3::from_cols(f, right, down)).normalize()
    }

    /// (cap, assiette, inclinaison) en radians.
    pub fn euler(&self) -> (f64, f64, f64) {
        let f = self.q * DVec3::X;
        let r = self.q * DVec3::Y;
        let d = self.q * DVec3::Z;
        (
            f.y.atan2(f.x),
            f.z.clamp(-1.0, 1.0).asin(),
            (-r.z).atan2(-d.z),
        )
    }
}

/// Mesures déduites de l'état et de l'air, pour les instruments et les tests.
#[derive(Clone, Copy, Debug, Default)]
pub struct Aero {
    pub airspeed: f64,
    pub alpha: f64,
    pub beta: f64,
    /// Facteur de charge (portance / poids), positif quand le pilote est pressé dans son siège.
    pub load_factor: f64,
    /// Fraction d'écoulement attaché, 1 = vol normal, 0 = décroché.
    pub attached: f64,
}

#[derive(Clone, Debug)]
pub struct RigidGlider {
    pub frame: Airframe,
    pub state: RigidState,
    pub status: Status,
    /// Dernières grandeurs aérodynamiques, mises à jour à chaque pas.
    pub aero: Aero,
    /// Effort maximal ressenti sur le dernier contact (m/s d'impact), pour le compte rendu d'accident.
    pub last_impact: f64,
    /// Force (monde, N) appliquée au crochet de remorquage par le câble ; remise à jour à chaque pas par l'appelant.
    pub hook_force: DVec3,
    /// Cause de la destruction, s'il y en a une.
    pub failure: Option<Failure>,
    /// Vrai pendant un roulage tracté : le planeur arrêté sur ses roues ne passe pas en « posé » (immobile) tant que
    /// le câble le retient.
    pub keep_active: bool,
    /// Poussée de l'hélice (N, le long de l'axe avant du corps) et surface de traînée ajoutée par le mât sorti (m²),
    /// remises à jour à chaque pas par l'appelant.
    pub thrust_n: f64,
    pub extra_drag_area: f64,
}

struct Deriv {
    pos: DVec3,
    vel: DVec3,
    q: [f64; 4],
    omega: DVec3,
}

impl RigidGlider {
    pub fn new(frame: Airframe, state: RigidState) -> Self {
        Self {
            frame,
            state,
            status: Status::Flying,
            aero: Aero::default(),
            last_impact: 0.0,
            hook_force: DVec3::ZERO,
            failure: None,
            keep_active: false,
            thrust_n: 0.0,
            extra_drag_area: 0.0,
        }
    }

    /// Planeur posé sur ses roues en `(x, y)`, cap `heading`, à l'arrêt : on le lâche de 0,3 m puis on le laisse se
    /// poser deux secondes (ressorts et amortisseurs) pour qu'il prenne son assiette de roulage.
    pub fn on_ground(frame: Airframe, x: f64, y: f64, heading: f64, ground: &dyn Ground) -> Self {
        let mut g = Self::new(
            frame,
            RigidState {
                pos: DVec3::new(x, y, ground.height(x, y) + 2.0),
                vel: DVec3::ZERO,
                q: RigidState::attitude(heading, 0.0, 0.0),
                omega: DVec3::ZERO,
            },
        );
        // Monter ou descendre jusqu'à 0,3 m de garde au point le plus bas.
        g.state.pos.z -= g.clearance(ground) - 0.3;
        g.keep_active = true;
        let c = Controls6::default();
        for _ in 0..(2.0 / DT) as usize {
            g.step(&c, DVec3::ZERO, ground);
        }
        g.state.vel = DVec3::ZERO;
        g.state.omega = DVec3::ZERO;
        g.last_impact = 0.0;
        g.status = Status::Flying;
        g.keep_active = false;
        g
    }

    /// Position (monde) et vitesse (monde) du crochet de remorquage.
    pub fn hook_world(&self) -> (DVec3, DVec3) {
        let rw = self.state.q * self.frame.hook;
        (
            self.state.pos + rw,
            self.state.vel + self.state.q * self.state.omega.cross(self.frame.hook),
        )
    }

    /// Planeur en vol d'équilibre à la vitesse air `v` (m/s) en air calme : incidence, assiette et manche de compensation
    /// sont calculés pour que forces et moments s'annulent. Renvoie le planeur et la manche de compensation (−1..1).
    pub fn trimmed(frame: Airframe, pos: DVec3, heading: f64, v: f64) -> (Self, f64) {
        let rho = isa::density(pos.z.max(0.0));
        let q_dyn = 0.5 * rho * v * v;
        let w = frame.mass * G;
        let mut gamma: f64 = 0.02; // angle de descente (rad)
        let (mut cl, mut alpha): (f64, f64) = (0.8, 0.0);
        for _ in 0..80 {
            cl = w * gamma.cos() / (q_dyn * frame.wing_area);
            alpha = frame.alpha0 + cl / frame.cl_alpha;
            let cd = frame.cd0 + frame.k_induced * cl * cl;
            gamma = (cd / cl).atan();
        }
        let _ = cl;
        let pull = -(frame.cm0 + frame.cm_alpha * (alpha - frame.alpha0)) / frame.cm_pull;
        let pitch = -gamma + alpha;
        let vel = DVec3::new(
            v * gamma.cos() * heading.cos(),
            v * gamma.cos() * heading.sin(),
            -v * gamma.sin(),
        );
        let state = RigidState {
            pos,
            vel,
            q: RigidState::attitude(heading, pitch, 0.0),
            omega: DVec3::ZERO,
        };
        (Self::new(frame, state), pull.clamp(-1.0, 1.0))
    }

    pub fn airspeed_vector_body(&self, wind: DVec3) -> DVec3 {
        self.state.q.inverse() * (self.state.vel - wind)
    }

    /// Fraction d'écoulement attaché en fonction de l'incidence (transition douce autour du décrochage).
    fn attached_fraction(&self, alpha: f64) -> f64 {
        let a_stall = self.frame.cl_max / self.frame.cl_alpha;
        0.5 * (1.0 + (25.0 * (a_stall - (alpha - self.frame.alpha0).abs())).tanh())
    }

    /// Forces (monde) et moments (corps) pour un état donné, avec les commandes et le vent figés pendant le pas.
    fn loads(
        &self,
        s: &RigidState,
        c: &Controls6,
        flow: &Airflow,
        ground: &dyn Ground,
    ) -> (DVec3, DVec3, Aero, f64) {
        let f = &self.frame;
        let vb = s.q.inverse() * (s.vel - flow.wind);
        let v = vb.length().max(0.5);
        let alpha = vb.z.atan2(vb.x);
        let beta = (vb.y / v).clamp(-1.0, 1.0).asin();
        let rho = isa::density(s.pos.z.max(0.0));
        let qd = 0.5 * rho * v * v;
        let sref = f.wing_area;
        let att = self.attached_fraction(alpha);

        // Portance et traînée : écoulement attaché mélangé à une plaque plane post-décrochage.
        let cl_att = f.cl_alpha * (alpha - f.alpha0);
        let cd_att = f.cd0 + f.k_induced * cl_att * cl_att;
        let cl_fp = 2.0 * alpha.sin() * alpha.cos();
        let cd_fp = f.cd0 + 2.0 * alpha.sin().powi(2);
        let brake = c.airbrake.clamp(0.0, 1.0);
        let cl = att * cl_att + (1.0 - att) * cl_fp + f.cl_brake * brake;
        let cd = att * cd_att + (1.0 - att) * cd_fp + f.cd_brake * brake;

        let (ail, ele, rud) = (
            c.aileron.clamp(-1.0, 1.0),
            c.elevator.clamp(-1.0, 1.0),
            c.rudder.clamp(-1.0, 1.0),
        );
        let (p, q, r) = (s.omega.x, s.omega.y, s.omega.z);
        // Les gradients de vent sur l'envergure et le long du fuselage agissent comme une rotation de l'air :
        // vitesses de rotation RELATIVES à l'air, utilisées pour les termes d'amortissement aérodynamique.
        let (ph, qh, rh) = (
            (p + flow.p_gust) * f.span / (2.0 * v),
            (q + flow.q_gust) * f.chord / (2.0 * v),
            r * f.span / (2.0 * v),
        );

        let cy = f.cy_beta * beta;
        let cl_roll = f.cl_beta * beta
            + (att * f.cl_p + (1.0 - att) * f.cl_p_stalled) * ph
            + f.cl_r * rh
            + f.cl_aileron * ail * (0.3 + 0.7 * att);
        // Décrochée, la queue pique : le moment de tangage ne croît plus avec l'incidence (nez qui tombe). Le terme
        // en (1 − att) est l'ancien (0,25) ; le terme en (1 − att)² n'apparaît qu'en plein décrochage (nul à 1e-4
        // près en vol normal, donc sans effet sur le calage) : il porte le moment piqueur à 0,25 + STALL_PITCH_EXTRA, assez
        // pour que le nez ne bascule pas manche à fond, et la gouverne, noyée dans le sillage, perd de son efficacité.
        // Le surcroît n'agit qu'à grande incidence (de 25° à 45°) : le début du décrochage reste doux, c'est le
        // retournement au-delà de la verticale que l'on empêche.
        let stalled = 1.0 - att;
        let deep = stalled * stalled * smoothstep(((alpha.abs() - 0.45) / 0.35).clamp(0.0, 1.0));
        let cm = f.cm0
            + f.cm_alpha * (alpha - f.alpha0) * att
            + f.cm_q * qh
            + f.cm_pull * ele * (1.0 - (1.0 - STALL_ELEVATOR_FLOOR) * deep)
            - (0.25 * stalled + STALL_PITCH_EXTRA * deep) * alpha.signum();
        let cn = f.cn_beta * beta
            + f.cn_p * ph
            + f.cn_r * rh
            + f.cn_aileron * ail * att
            + f.cn_rudder * rud;

        // Forces dans le repère corps : traînée opposée à la vitesse air, portance dans le plan de symétrie.
        let vhat = vb / v;
        let lift_dir = DVec3::new(alpha.sin(), 0.0, -alpha.cos());
        // Le mât sorti ajoute de la traînée (surface équivalente CD·S), dans le sens opposé à la vitesse air.
        let aero_force_b = -vhat * (qd * (sref * cd + self.extra_drag_area))
            + lift_dir * (qd * sref * cl)
            + DVec3::new(0.0, qd * sref * cy, 0.0);
        let moment_b = DVec3::new(
            qd * sref * f.span * cl_roll,
            qd * sref * f.chord * cm,
            qd * sref * f.span * cn,
        );

        let mut force_w = s.q * aero_force_b + DVec3::new(0.0, 0.0, -f.mass * G);
        let mut moment = moment_b;
        let mut worst_impact: f64 = 0.0;

        // Sol : ressort-amortisseur par point de contact, frottement de Coulomb lissé.
        for cp in &f.contacts {
            let rw = s.q * cp.pos;
            let pw = s.pos + rw;
            let gh = ground.height(pw.x, pw.y);
            let depth = gh - pw.z;
            if depth <= 0.0 {
                continue;
            }
            let (gx, gy) = ground.gradient(pw.x, pw.y, 1.0);
            let n = DVec3::new(-gx, -gy, 1.0).normalize();
            let vp = s.vel + s.q * s.omega.cross(cp.pos);
            let vn = vp.dot(n);
            let (k, cdamp, mu) = match cp.kind {
                ContactKind::Wheel => (6.0e4, 4.0e3, 0.03),
                ContactKind::TailWheel => (3.0e4, 2.5e3, 0.03),
                ContactKind::Skid => (4.0e4, 3.0e3, 0.35),
                ContactKind::Tail => (3.0e4, 2.5e3, 0.35),
                ContactKind::WingTip => (2.0e4, 2.0e3, 0.5),
            };
            let fnorm = (k * depth - cdamp * vn).max(0.0);
            let vt = vp - n * vn;
            let vt_len = vt.length();
            let friction = if matches!(cp.kind, ContactKind::Wheel | ContactKind::TailWheel) {
                // La roue roule librement le long du corps et résiste fortement latéralement : c'est ce qui donne à un
                // planeur au sol sa stabilité de route. Frottement de roulement 0,03, frottement latéral 0,8.
                let fwd = s.q * DVec3::X;
                let roll_dir = (fwd - n * fwd.dot(n)).normalize_or_zero();
                let v_long = vt.dot(roll_dir);
                let lateral = vt - roll_dir * v_long;
                let l_len = lateral.length();
                // Frein de roue sur la manette d'aérofreins : actif en fin de course (au-delà de 85 %), jusqu'à 0,4.
                let brake = if cp.kind == ContactKind::Wheel {
                    0.4 * ((c.airbrake - 0.85) / 0.15).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let along = -roll_dir * ((mu + brake) * fnorm * (v_long / 0.2).tanh());
                let side = if cp.kind == ContactKind::Wheel {
                    0.8
                } else {
                    0.5
                };
                let across = if l_len > 1e-9 {
                    -lateral / l_len * (side * fnorm * (l_len / 0.2).tanh())
                } else {
                    DVec3::ZERO
                };
                along + across
            } else if vt_len > 1e-9 {
                -vt / vt_len * (mu * fnorm * (vt_len / 0.2).tanh())
            } else {
                DVec3::ZERO
            };
            let fc = n * fnorm + friction;
            force_w += fc;
            moment += s.q.inverse() * rw.cross(fc);
            worst_impact = worst_impact.max(-vn);
            // Rotation du corps due aux forces de contact : déjà dans `moment` ci-dessus.
        }

        // Poussée de l'hélice : force le long de l'axe avant, appliquée au-dessus du centre de gravité.
        if self.thrust_n != 0.0 {
            let thrust_b = DVec3::new(self.thrust_n, 0.0, 0.0);
            force_w += s.q * thrust_b;
            moment += f.thrust_point.cross(thrust_b);
        }

        // Câble de remorquage : force au crochet de nez, avec son bras de levier (la traction du câble tire le nez et
        // peut cabrer ou piquer le planeur selon sa direction).
        if self.hook_force != DVec3::ZERO {
            force_w += self.hook_force;
            moment += f.hook.cross(s.q.inverse() * self.hook_force);
        }

        // Facteur de charge : portance aérodynamique projetée sur l'axe vertical du corps, divisée par le poids.
        let n_load = -(aero_force_b.z) / (f.mass * G);
        let aero = Aero {
            airspeed: v,
            alpha,
            beta,
            load_factor: n_load,
            attached: att,
        };
        (force_w, moment, aero, worst_impact)
    }

    fn deriv(
        &self,
        s: &RigidState,
        c: &Controls6,
        flow: &Airflow,
        ground: &dyn Ground,
    ) -> (Deriv, Aero, f64) {
        let (force_w, moment, aero, impact) = self.loads(s, c, flow, ground);
        let i = self.frame.inertia;
        let w = s.omega;
        // Équations d'Euler (inertie diagonale) : I ω̇ = M − ω × (I ω).
        let iw = DVec3::new(i.x * w.x, i.y * w.y, i.z * w.z);
        let rhs = moment - w.cross(iw);
        let omega_dot = DVec3::new(rhs.x / i.x, rhs.y / i.y, rhs.z / i.z);
        let dq = s.q * DQuat::from_xyzw(w.x, w.y, w.z, 0.0);
        (
            Deriv {
                pos: s.vel,
                vel: force_w / self.frame.mass,
                q: [0.5 * dq.x, 0.5 * dq.y, 0.5 * dq.z, 0.5 * dq.w],
                omega: omega_dot,
            },
            aero,
            impact,
        )
    }

    fn advanced(s: &RigidState, d: &Deriv, h: f64) -> RigidState {
        RigidState {
            pos: s.pos + d.pos * h,
            vel: s.vel + d.vel * h,
            q: DQuat::from_xyzw(
                s.q.x + d.q[0] * h,
                s.q.y + d.q[1] * h,
                s.q.z + d.q[2] * h,
                s.q.w + d.q[3] * h,
            ),
            omega: s.omega + d.omega * h,
        }
    }

    /// Avance d'un pas fixe `DT` (RK4) dans un vent uniforme `wind` (monde), figé pendant le pas.
    pub fn step(&mut self, c: &Controls6, wind: DVec3, ground: &dyn Ground) {
        self.step_flow(c, &Airflow::uniform(wind), ground);
    }

    /// Avance d'un pas fixe dans un écoulement non uniforme : vent au centre de gravité et gradients sur l'envergure
    /// et le long du fuselage (rafales, bords de thermique).
    pub fn step_flow(&mut self, c: &Controls6, flow: &Airflow, ground: &dyn Ground) {
        if self.status != Status::Flying {
            // Une machine posée ou détruite ne bouge plus : l'arrêt et le roulage fin viendront avec M1.
            self.state.vel = DVec3::ZERO;
            self.state.omega = DVec3::ZERO;
            return;
        }
        let s0 = self.state;
        let (k1, aero, impact) = self.deriv(&s0, c, flow, ground);
        let (k2, _, i2) = self.deriv(&Self::advanced(&s0, &k1, DT / 2.0), c, flow, ground);
        let (k3, _, i3) = self.deriv(&Self::advanced(&s0, &k2, DT / 2.0), c, flow, ground);
        let (k4, _, i4) = self.deriv(&Self::advanced(&s0, &k3, DT), c, flow, ground);
        let comb = |a: DVec3, b: DVec3, c3: DVec3, d: DVec3| (a + 2.0 * b + 2.0 * c3 + d) / 6.0;
        let d = Deriv {
            pos: comb(k1.pos, k2.pos, k3.pos, k4.pos),
            vel: comb(k1.vel, k2.vel, k3.vel, k4.vel),
            omega: comb(k1.omega, k2.omega, k3.omega, k4.omega),
            q: std::array::from_fn(|i| (k1.q[i] + 2.0 * k2.q[i] + 2.0 * k3.q[i] + k4.q[i]) / 6.0),
        };
        let mut next = Self::advanced(&s0, &d, DT);
        next.q = next.q.normalize();
        self.state = next;
        self.aero = aero;
        self.last_impact = self.last_impact.max(impact.max(i2).max(i3).max(i4));
        self.judge_structure();
        self.judge_contacts(ground);
    }

    /// Rupture de la cellule : charge au-delà de 1,5 fois la limite, ou vitesse au-delà du flottement.
    fn judge_structure(&mut self) {
        if self.status != Status::Flying {
            return;
        }
        let l = self.frame.limits;
        let sigma = isa::density(self.state.pos.z.max(0.0)) / isa::RHO0;
        let eas = self.aero.airspeed * sigma.sqrt();
        let (n_pos, n_neg) = l.limit_loads(eas);
        let n = self.aero.load_factor;
        if eas > l.vne * l.flutter_margin {
            self.status = Status::Crashed;
            self.failure = Some(Failure::Flutter);
        } else if n > n_pos * l.safety_factor || n < n_neg * l.safety_factor {
            self.status = Status::Crashed;
            self.failure = Some(Failure::Overload);
        }
    }

    /// Décide si un contact est une pose normale, une pose dure ou un accident.
    fn judge_contacts(&mut self, ground: &dyn Ground) {
        let mut touching_gear = false;
        let mut hit_structure = false;
        for cp in &self.frame.contacts {
            let pw = self.state.pos + self.state.q * cp.pos;
            if pw.z <= ground.height(pw.x, pw.y) + 0.02 {
                match cp.kind {
                    ContactKind::Wheel | ContactKind::TailWheel | ContactKind::Skid => {
                        touching_gear = true
                    }
                    ContactKind::WingTip | ContactKind::Tail => hit_structure = true,
                }
            }
        }
        if !(touching_gear || hit_structure) {
            self.last_impact = 0.0;
            return;
        }
        let horizontal = self.state.vel.truncate().length();
        if (hit_structure && self.last_impact > self.frame.structure_limit)
            || self.last_impact > self.frame.gear_limit
            || self.state.vel.z < -self.frame.gear_limit
        {
            self.status = Status::Crashed;
            self.failure = Some(Failure::Impact);
        } else if touching_gear && horizontal < 0.5 && !self.keep_active {
            self.status = Status::Landed;
        }
    }

    /// Hauteur au-dessus du sol du point le plus bas (m), négative en cas d'enfoncement.
    pub fn clearance(&self, ground: &dyn Ground) -> f64 {
        self.frame
            .contacts
            .iter()
            .map(|cp| {
                let pw = self.state.pos + self.state.q * cp.pos;
                pw.z - ground.height(pw.x, pw.y)
            })
            .fold(f64::MAX, f64::min)
    }

    pub fn best_glide_ratio_reference() -> f64 {
        BEST_GLIDE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Plat;
    impl Ground for Plat {
        fn height(&self, _x: f64, _y: f64) -> f64 {
            0.0
        }
    }

    fn en_vol(v: f64) -> (RigidGlider, Controls6) {
        let (g, pull) = RigidGlider::trimmed(
            Airframe::ash31_21m_estimate(),
            DVec3::new(0.0, 0.0, 3_000.0),
            0.0,
            v,
        );
        (
            g,
            Controls6 {
                elevator: pull,
                ..Default::default()
            },
        )
    }

    fn vol(g: &mut RigidGlider, c: &Controls6, secondes: f64) {
        for _ in 0..(secondes / DT) as usize {
            g.step(c, DVec3::ZERO, &Plat);
        }
    }

    #[test]
    #[ignore = "diagnostic : cargo test -p fg-vol diag_trace -- --ignored --nocapture"]
    fn diag_trace() {
        let (mut g, c) = en_vol(29.0);
        println!("manche de compensation {:.3}", c.elevator);
        for k in 0..=24 {
            let (h, th, ph) = g.state.euler();
            println!(
                "t={:>5.1}s V={:>5.1} α={:>6.2}° θ={:>6.2}° q={:>7.4} vz={:>6.2} att={:.2} n={:.2} x={:.0} z={:.0}",
                k as f64 * 5.0,
                g.aero.airspeed,
                g.aero.alpha.to_degrees(),
                th.to_degrees(),
                g.state.omega.y,
                g.state.vel.z,
                g.aero.attached,
                g.aero.load_factor,
                g.state.pos.x,
                g.state.pos.z
            );
            let _ = (h, ph);
            vol(&mut g, &c, 5.0);
        }
    }

    /// Amplitude de l'oscillation de vitesse (m/s) au début puis à la fin de 160 s de vol libre, et période (s).
    fn phugoide(frame: Airframe) -> (f64, f64, f64) {
        let (mut g, pull) =
            RigidGlider::trimmed(frame, DVec3::new(0.0, 0.0, 1_000.0), 0.0, 100.0 / 3.6);
        let ctl = Controls6 {
            elevator: pull,
            ..Default::default()
        };
        let v = g.aero_after_one_step(&ctl);
        g.state.vel *= (v + 1.5) / v;
        let mut serie = Vec::new();
        for i in 0..(160.0 / DT) as usize {
            g.step(&ctl, DVec3::ZERO, &Plat);
            if i % 12 == 0 {
                serie.push(g.aero.airspeed);
            }
        }
        let moy = serie.iter().sum::<f64>() / serie.len() as f64;
        let amp = |s: &[f64]| s.iter().map(|v| (v - moy).abs()).fold(0.0, f64::max);
        let n = serie.len();
        // Période : intervalle moyen entre franchissements ascendants de la moyenne.
        let mut montees = Vec::new();
        for k in 1..n {
            if serie[k - 1] < moy && serie[k] >= moy {
                montees.push(k as f64 * 12.0 * DT);
            }
        }
        let periode = if montees.len() >= 2 {
            (montees[montees.len() - 1] - montees[0]) / (montees.len() - 1) as f64
        } else {
            f64::NAN
        };
        (amp(&serie[..n / 4]), amp(&serie[3 * n / 4..]), periode)
    }

    #[test]
    #[ignore = "diagnostic : cargo test -p fg-vol diag_sensibilite -- --ignored --nocapture"]
    fn diag_sensibilite() {
        let base = Airframe::ash31_21m_estimate();
        let variantes: Vec<(&str, Airframe)> = vec![
            ("base", base.clone()),
            (
                "cm_q ×1,4",
                Airframe {
                    cm_q: base.cm_q * 1.4,
                    ..base.clone()
                },
            ),
            (
                "cm_q ×1,4 + marge 15 %",
                Airframe {
                    cm_q: base.cm_q * 1.4,
                    cm_alpha: base.cm_alpha * 1.5,
                    cm0: base.cm0 * 1.5,
                    ..base.clone()
                },
            ),
            (
                "cm_q ×1,4 + Iyy ×0,75",
                Airframe {
                    cm_q: base.cm_q * 1.4,
                    inertia: DVec3::new(base.inertia.x, base.inertia.y * 0.75, base.inertia.z),
                    ..base.clone()
                },
            ),
            (
                "cm_q ×1,4 + marge 15 % + Iyy ×0,75",
                Airframe {
                    cm_q: base.cm_q * 1.4,
                    cm_alpha: base.cm_alpha * 1.5,
                    cm0: base.cm0 * 1.5,
                    inertia: DVec3::new(base.inertia.x, base.inertia.y * 0.75, base.inertia.z),
                    ..base.clone()
                },
            ),
            (
                "cm_q ×1,7",
                Airframe {
                    cm_q: base.cm_q * 1.7,
                    ..base.clone()
                },
            ),
            (
                "cm_q ×1,7 + marge 15 %",
                Airframe {
                    cm_q: base.cm_q * 1.7,
                    cm_alpha: base.cm_alpha * 1.5,
                    cm0: base.cm0 * 1.5,
                    ..base.clone()
                },
            ),
        ];
        for (nom, f) in variantes {
            let (a0, a1, t) = phugoide(f);
            println!(
                "{nom:<28} amplitude début {a0:.3} → fin {a1:.3} m/s (×{:.2}) | période {t:.1} s",
                a1 / a0
            );
        }
    }

    #[test]
    fn la_polaire_est_celle_de_la_bible_par_construction() {
        let f = Airframe::ash31_21m_estimate();
        let finesse = 1.0 / (2.0 * (f.cd0 * f.k_induced).sqrt());
        assert!((finesse - BEST_GLIDE).abs() < 1.5, "finesse max {finesse}");
        // Décrochage vers 73 km/h à 540 kg (milieu de 69–77, estimation), +13 % de masse → +6 % de vitesse.
        assert!((f.stall_speed(1.0) * 3.6 - 73.0).abs() < 0.5);
        let lourd = f.with_mass(700.0);
        let r = lourd.stall_speed(1.0) / f.stall_speed(1.0);
        assert!(
            (r - (700.0f64 / 540.0).sqrt()).abs() < 1e-9,
            "les vitesses varient comme √masse : {r}"
        );
    }

    #[test]
    fn l_equilibre_calcule_reste_en_equilibre() {
        // Au vol compensé à 100 km/h, vitesse et assiette ne dérivent presque pas pendant 20 s.
        let (mut g, c) = en_vol(100.0 / 3.6);
        let v0 = g.aero_after_one_step(&c);
        vol(&mut g, &c, 20.0);
        let v1 = g.aero.airspeed;
        assert!((v1 - v0).abs() / v0 < 0.05, "vitesse {v0} → {v1}");
        assert!(
            g.state.vel.z < 0.0 && g.state.vel.z > -1.2,
            "chute {} m/s",
            g.state.vel.z
        );
    }

    impl RigidGlider {
        fn aero_after_one_step(&mut self, c: &Controls6) -> f64 {
            self.step(c, DVec3::ZERO, &Plat);
            self.aero.airspeed
        }
    }

    #[test]
    fn finesse_mesuree_en_vol_libre() {
        // Vol libre à la vitesse de finesse max : le rapport distance/hauteur mesuré sur 400 m de dénivelé.
        let (mut g, c) = en_vol(29.0);
        vol(&mut g, &c, 15.0); // laisse se calmer la phugoïde d'entrée
        let (p0, z0) = (g.state.pos, g.state.pos.z);
        let mut tours = 0;
        while g.state.pos.z > z0 - 400.0 && tours < 600 * 240 {
            g.step(&c, DVec3::ZERO, &Plat);
            tours += 1;
        }
        let d = (g.state.pos - p0).truncate().length();
        let finesse = d / (z0 - g.state.pos.z);
        assert!(
            (finesse - BEST_GLIDE).abs() < 4.0,
            "finesse mesurée {finesse}"
        );
    }

    #[test]
    fn la_phugoide_est_stable_et_de_periode_realiste() {
        // La formule de Lanchester T = π√2·V/g (12,6 s à 100 km/h, ADR 0004 §2.8, « estimation ») suppose une portance
        // constante, donc une courte période infiniment rapide. Le couplage réel l'ALLONGE : on la prend comme limite
        // basse (−15 %) et on accepte jusqu'à 2,5 fois. Ce qui compte : l'oscillation décroît mains libres.
        let v = 100.0 / 3.6;
        let lanchester = std::f64::consts::PI * 2f64.sqrt() * v / G;
        let (debut, fin, periode) = phugoide(Airframe::ash31_21m_estimate());
        assert!(
            fin < debut,
            "la phugoïde ne doit pas diverger : {debut} → {fin} m/s"
        );
        assert!(
            periode > 0.85 * lanchester && periode < 2.5 * lanchester,
            "période {periode} s, Lanchester {lanchester} s"
        );
    }

    #[test]
    fn la_courte_periode_est_bien_amortie() {
        let (mut g, mut c) = en_vol(29.0);
        c.elevator += 0.5; // coup de manche bref
        vol(&mut g, &c, 0.3);
        c.elevator -= 0.5;
        vol(&mut g, &c, 6.0);
        // 6 s plus tard la vitesse de tangage est quasi nulle : amortissement suffisant (pas d'oscillation entretenue).
        assert!(
            g.state.omega.y.abs() < 0.05,
            "q = {} rad/s",
            g.state.omega.y
        );
    }

    #[test]
    fn inversion_de_virage_en_moins_de_sept_secondes() {
        // CS-22.147 (cité en 08 §5) : de 45° d'inclinaison à −45° en au plus b/3 = 7 s à 1,4 Vs.
        let (mut g, c) = en_vol(1.4 * Airframe::ash31_21m_estimate().stall_speed(1.0));
        g.state.q = RigidState::attitude(0.0, g.state.euler().1, 45f64.to_radians());
        let c = Controls6 {
            aileron: -1.0,
            rudder: 0.3,
            ..c
        };
        let mut t = 0.0;
        loop {
            g.step(&c, DVec3::ZERO, &Plat);
            t += DT;
            if g.state.euler().2 < -45f64.to_radians() || t > 20.0 {
                break;
            }
        }
        assert!(t <= 7.0, "inversion en {t} s");
        assert!(t > 1.5, "inversion trop brutale pour un 21 m : {t} s");
    }

    #[test]
    fn le_decrochage_arrive_pres_de_la_vitesse_theorique() {
        // On ralentit lentement en tirant : la portance cesse de croître près de Vs.
        let f = Airframe::ash31_21m_estimate();
        // À 1 000 m la densité est plus faible qu'au niveau de la mer : la vitesse de décrochage vraie est plus haute.
        let vs = f.stall_speed_at(1.0, 1_000.0);
        let (mut g, pull) = RigidGlider::trimmed(f, DVec3::new(0.0, 0.0, 1_000.0), 0.0, 1.3 * vs);
        let mut c = Controls6 {
            elevator: pull,
            ..Default::default()
        };
        let mut v_decrochage = None;
        for i in 0..(180.0 / DT) as usize {
            c.elevator = (c.elevator + 0.0003).min(1.0);
            g.step(&c, DVec3::ZERO, &Plat);
            if g.aero.attached < 0.5 {
                v_decrochage = Some(g.aero.airspeed);
                break;
            }
            if i > 0 && g.state.pos.z < 200.0 {
                break;
            }
        }
        let v = v_decrochage.expect("le décrochage doit se produire");
        assert!(
            (v - vs).abs() / vs < 0.15,
            "décrochage à {v} m/s, théorie {vs} m/s"
        );
    }

    /// Décrochage forcé (manche tiré progressivement) puis palonnier à fond : renvoie
    /// (vitesse de lacet moyenne, vitesse de roulis moyenne, taux de chute moyen, fraction attachée moyenne) sur 8 s.
    fn essai_de_vrille(rudder: f64, aileron: f64) -> (f64, f64, f64, f64) {
        let frame = Airframe::ash31_21m_estimate();
        let vs = frame.stall_speed_at(1.0, 2_000.0);
        let (mut g, pull) =
            RigidGlider::trimmed(frame, DVec3::new(0.0, 0.0, 2_000.0), 0.0, 1.3 * vs);
        let mut c = Controls6 {
            elevator: pull,
            ..Default::default()
        };
        // 1) on tire jusqu'au décrochage ; 2) manche à fond arrière et palonnier à fond.
        let mut decroche = false;
        for _ in 0..(120.0 / DT) as usize {
            if !decroche {
                c.elevator = (c.elevator + 0.0004).min(1.0);
                g.step(&c, DVec3::ZERO, &Plat);
                decroche = g.aero.attached < 0.5;
            } else {
                break;
            }
        }
        c.elevator = 1.0;
        c.rudder = rudder;
        c.aileron = aileron;
        let z0 = g.state.pos.z;
        let (mut r, mut p, mut att, mut n) = (0.0, 0.0, 0.0, 0.0);
        let t = 8.0;
        for _ in 0..(t / DT) as usize {
            g.step(&c, DVec3::ZERO, &Plat);
            r += g.state.omega.z.abs();
            p += g.state.omega.x.abs();
            att += g.aero.attached;
            n += 1.0;
            if g.status != Status::Flying {
                break;
            }
        }
        (r / n, p / n, (z0 - g.state.pos.z) / t, att / n)
    }

    #[test]
    fn decrochage_avec_palonnier_a_fond_donne_un_mouvement_de_lacet_et_de_roulis_marque() {
        let (lacet_pal, roulis_pal, chute, att) = essai_de_vrille(1.0, 0.0);
        let (lacet_neutre, roulis_neutre, _, _) = essai_de_vrille(0.0, 0.0);
        println!(
            "vrille (palonnier à fond) : lacet {lacet_pal:.2} rad/s, roulis {roulis_pal:.2} rad/s, chute {chute:.1} m/s, attaché {att:.2} | neutre : lacet {lacet_neutre:.2}, roulis {roulis_neutre:.2}"
        );
        // Décroché : la chute est franche (bien au-delà du vol plané à 0,5 m/s).
        assert!(att < 0.5, "l'écoulement reste décroché : {att}");
        assert!(chute > 5.0, "chute {chute} m/s");
        // Le palonnier à fond fait tourner et rouler le planeur nettement plus que le palonnier neutre.
        assert!(
            lacet_pal > lacet_neutre + 0.1,
            "lacet {lacet_pal} contre {lacet_neutre}"
        );
        assert!(
            roulis_pal > roulis_neutre,
            "roulis {roulis_pal} contre {roulis_neutre}"
        );
    }

    #[test]
    fn le_planeur_pose_reste_sur_ses_roues_sans_s_enfoncer_ni_rebondir() {
        let mut g = RigidGlider::on_ground(Airframe::ash31_21m_estimate(), 0.0, 0.0, 0.0, &Plat);
        let (_, pitch, bank) = g.state.euler();
        println!(
            "au repos : z {:.3} m, assiette {:.1}°, inclinaison {:.1}°, garde {:.3} m",
            g.state.pos.z,
            pitch.to_degrees(),
            bank.to_degrees(),
            g.clearance(&Plat)
        );
        assert_eq!(g.status, Status::Flying);
        assert!(
            g.clearance(&Plat).abs() < 0.1,
            "garde {}",
            g.clearance(&Plat)
        );
        assert!(
            bank.abs() < 0.05,
            "il ne penche pas : {}",
            bank.to_degrees()
        );
        // Sans câble ni commande, il reste immobile pendant 10 s (« posé » ne gèle pas ici : on vérifie la position).
        g.keep_active = true;
        let p0 = g.state.pos;
        for _ in 0..(10.0 / DT) as usize {
            g.step(&Controls6::default(), DVec3::ZERO, &Plat);
        }
        assert!(
            (g.state.pos - p0).length() < 0.05,
            "dérive {}",
            (g.state.pos - p0).length()
        );
        assert_eq!(g.status, Status::Flying);
    }

    /// Décrochage puis manche tiré à fond 20 s, palonnier neutre : renvoie (incidence max, assiette min, assiette max) en degrés.
    fn manche_a_fond_apres_decrochage() -> (f64, f64, f64) {
        let frame = Airframe::ash31_21m_estimate();
        let vs = frame.stall_speed_at(1.0, 2_000.0);
        let (mut g, pull) =
            RigidGlider::trimmed(frame, DVec3::new(0.0, 0.0, 2_000.0), 0.0, 1.3 * vs);
        let mut c = Controls6 {
            elevator: pull,
            ..Default::default()
        };
        let (mut a_max, mut p_min, mut p_max) = (0.0f64, 90.0f64, -90.0f64);
        let mut decroche = false;
        for i in 0..(40.0 / DT) as usize {
            if !decroche {
                c.elevator = (c.elevator + 0.0004).min(1.0);
                decroche = g.aero.attached < 0.5 && i > 10;
            } else {
                c.elevator = 1.0;
            }
            g.step(&c, DVec3::ZERO, &Plat);
            if decroche {
                let (_, pitch, _) = g.state.euler();
                a_max = a_max.max(g.aero.alpha.to_degrees());
                p_min = p_min.min(pitch.to_degrees());
                p_max = p_max.max(pitch.to_degrees());
            }
        }
        (a_max, p_min, p_max)
    }

    #[test]
    fn le_nez_ne_bascule_pas_au_dela_de_la_verticale_manche_a_fond() {
        let (a_max, p_min, p_max) = manche_a_fond_apres_decrochage();
        println!(
            "manche à fond : incidence max {a_max:.0}°, assiette de {p_min:.0}° à {p_max:.0}°"
        );
        // Un planeur décroché manche à fond arrière reste en « décrochage entretenu » (nez haut, incidence élevée) ou
        // tangue : il ne fait pas de looping et le nez ne passe pas la verticale.
        assert!(a_max < 70.0, "incidence max {a_max}°");
        assert!(
            p_max < 60.0 && p_min > -75.0,
            "assiette de {p_min}° à {p_max}°"
        );
    }

    #[test]
    fn les_limites_de_charge_suivent_le_certificat() {
        let l = StructuralLimits::ash31mi();
        // TCDS p. 6 : +5,3/−2,65 g jusqu'à V_A (200 km/h), +4,0/−1,5 g jusqu'à V_NE (270 km/h).
        assert_eq!(l.limit_loads(30.0), (5.3, -2.65));
        assert_eq!(l.limit_loads(200.0 / 3.6), (5.3, -2.65));
        let (p, n) = l.limit_loads(270.0 / 3.6);
        assert!((p - 4.0).abs() < 1e-9 && (n + 1.5).abs() < 1e-9);
        let (pm, _) = l.limit_loads(235.0 / 3.6);
        assert!((pm - 4.65).abs() < 0.01, "milieu : {pm}");
        assert!((l.vne * 3.6 - 270.0).abs() < 1e-9);
    }

    #[test]
    fn une_ressource_brutale_a_grande_vitesse_casse_les_ailes() {
        // 72 m/s vrais à 800 m ≈ 68 m/s équivalents (au-dessus de V_A) : plein cabré, la portance dépasse 1,5 × la limite (≈ 6,9 g).
        let (mut g, _) = RigidGlider::trimmed(
            Airframe::ash31_21m_estimate(),
            DVec3::new(0.0, 0.0, 800.0),
            0.0,
            72.0,
        );
        let c = Controls6 {
            elevator: 1.0,
            ..Default::default()
        };
        let mut nmax: f64 = 0.0;
        for _ in 0..(8.0 / DT) as usize {
            g.step(&c, DVec3::ZERO, &Plat);
            nmax = nmax.max(g.aero.load_factor);
            if g.status != Status::Flying {
                break;
            }
        }
        assert_eq!(g.status, Status::Crashed, "n max {nmax:.1} g");
        assert_eq!(g.failure, Some(Failure::Overload), "cause {:?}", g.failure);
        assert!(nmax > 6.0, "n max {nmax}");
    }

    #[test]
    fn une_ressource_moderee_a_vitesse_de_croisiere_ne_casse_rien() {
        let (mut g, _) = RigidGlider::trimmed(
            Airframe::ash31_21m_estimate(),
            DVec3::new(0.0, 0.0, 3_000.0),
            0.0,
            40.0,
        );
        let c = Controls6 {
            elevator: 1.0,
            ..Default::default()
        };
        for _ in 0..(10.0 / DT) as usize {
            g.step(&c, DVec3::ZERO, &Plat);
        }
        assert_eq!(g.status, Status::Flying, "cause {:?}", g.failure);
        assert_eq!(g.failure, None);
    }

    #[test]
    fn au_dela_de_la_vitesse_de_flottement_la_cellule_se_desintegre() {
        // V_NE/0,9 = 83,3 m/s équivalents ; à 800 m, 92 m/s vrais ≈ 87 m/s équivalents dépasse.
        let (mut g, pull) = RigidGlider::trimmed(
            Airframe::ash31_21m_estimate(),
            DVec3::new(0.0, 0.0, 800.0),
            0.0,
            92.0,
        );
        let c = Controls6 {
            elevator: pull,
            ..Default::default()
        };
        g.step(&c, DVec3::ZERO, &Plat);
        assert_eq!(g.status, Status::Crashed);
        assert_eq!(g.failure, Some(Failure::Flutter));
        // À V_NE (75 m/s) : on est dans le domaine interdit mais la cellule tient.
        let (mut h, p2) = RigidGlider::trimmed(
            Airframe::ash31_21m_estimate(),
            DVec3::new(0.0, 0.0, 800.0),
            0.0,
            75.0,
        );
        h.step(
            &Controls6 {
                elevator: p2,
                ..Default::default()
            },
            DVec3::ZERO,
            &Plat,
        );
        assert_eq!(h.status, Status::Flying);
    }

    #[test]
    fn determinisme_bit_a_bit() {
        let run = || {
            let (mut g, mut c) = en_vol(29.0);
            c.aileron = 0.4;
            vol(&mut g, &c, 30.0);
            (
                g.state.pos.x.to_bits(),
                g.state.pos.z.to_bits(),
                g.state.q.w.to_bits(),
            )
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn pose_douce_sur_roues_puis_arret() {
        let f = Airframe::ash31_21m_estimate();
        let mut g = RigidGlider::new(
            f,
            RigidState {
                pos: DVec3::new(0.0, 0.0, 0.7),
                vel: DVec3::new(24.0, 0.0, -0.4),
                q: RigidState::attitude(0.0, 0.0, 0.0),
                omega: DVec3::ZERO,
            },
        );
        let c = Controls6 {
            elevator: 0.1,
            airbrake: 1.0,
            ..Default::default()
        };
        vol(&mut g, &c, 60.0);
        assert_eq!(
            g.status,
            Status::Landed,
            "pose douce : {:?}, impact {}",
            g.status,
            g.last_impact
        );
    }

    #[test]
    fn impact_violent_du_bout_d_aile_est_un_accident() {
        let f = Airframe::ash31_21m_estimate();
        // Incliné à 40° à 20 m/s, 2 m au-dessus du sol : le bout d'aile touche en premier.
        let mut g = RigidGlider::new(
            f,
            RigidState {
                pos: DVec3::new(0.0, 0.0, 6.0),
                vel: DVec3::new(20.0, 0.0, -6.0),
                q: RigidState::attitude(0.0, -0.2, 40f64.to_radians()),
                omega: DVec3::ZERO,
            },
        );
        vol(&mut g, &Controls6::default(), 10.0);
        assert_eq!(
            g.status,
            Status::Crashed,
            "{:?} impact {}",
            g.status,
            g.last_impact
        );
    }
}
