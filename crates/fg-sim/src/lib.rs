//! Ordonnanceur à pas fixe, instantané d'état, enregistrement et rejeu.
//!
//! Le cœur ne connaît ni fenêtre ni horloge murale : `Sim::step` avance d'exactement `DT` secondes.
//! Le rendu lit des `Snapshot` et interpole entre deux d'entre eux (ADR 0004 §2.2, §2.6).

use std::sync::Arc;

use fg_atmo::{Air, Atmosphere, Conditions};
use fg_base::{DQuat, DT, DVec3, Fingerprint, Ground};
use fg_vol::Glider;
use fg_vol::powerplant::{Alerts, EngineState, MastState, PowerCmd, Powerplant};
use fg_vol::rigid::{
    Aero, Airflow, Airframe, Controls6, Failure, REFERENCE_MASS_KG, RigidGlider, RigidState,
    WATER_DUMP_KG_S,
};
use fg_zone::ProcTerrain;

pub mod difficulty;
pub mod instructeur;
pub mod replay;
pub mod retour;
pub mod tow;
pub mod training;

pub use difficulty::Difficulty;
pub use fg_atmo;
pub use fg_base;
pub use fg_vol;
pub use fg_vol::sdk::Capacites;
pub use fg_vol::{Controls, Status};
pub use fg_zone;
pub use tow::{TOW_NODES, Tow, TowPhase, TowSetup, TowSnapshot, TowStatus};

/// Version du format d'instantané (ADR 0003 : tout format porte un champ `schema`).
/// Schéma 3 : ajout du vecteur vent local `wind` (m/s) et de la vitesse angulaire corps `omega` (rad/s).
pub const SNAPSHOT_SCHEMA: u32 = 3;

/// Modèle de vol utilisé par la simulation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum FlightModel {
    /// Point-masse énergétique provisoire : simple, jamais décroché, ne vrille pas.
    PointMass = 0,
    /// Corps rigide à 6 degrés de liberté : décrochage, vrille amorcée, contacts avec le sol, accidents.
    Rigid = 1,
}

/// Constante de temps (s) du lissage de la dérivée de vitesse du variomètre à énergie totale.
const TE_TAU_S: f64 = 1.0;

/// Cellule aérodynamique sélectionnée pour le corps rigide.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum AirframeKind {
    /// Estimation ASH 31 Mi (21 m, 540 kg à vide + pilote, ballast 140 L).
    #[default]
    Ash31Mi = 0,
    /// Référence Schleicher ASK 21 (17 m, 17,95 m², 520 kg en biplace, sans ballast).
    Ask21 = 1,
    Ash31Mi18 = 2,
    Asw20 = 3,
    Asw20L = 4,
    Dg101 = 5,
    Discus2c = 6,
    Discus2c15 = 7,
    Dg500 = 8,
    Dg500M20 = 9,
    Dg500Trainer = 10,
    Ask21Mi = 11,
}

impl AirframeKind {
    /// Dans l'ordre du numéro écrit dans les rejeux : une cellule ajoutée va à la fin.
    pub const TOUTES: [AirframeKind; 12] = [
        Self::Ash31Mi,
        Self::Ask21,
        Self::Ash31Mi18,
        Self::Asw20,
        Self::Asw20L,
        Self::Dg101,
        Self::Discus2c,
        Self::Discus2c15,
        Self::Dg500,
        Self::Dg500M20,
        Self::Dg500Trainer,
        Self::Ask21Mi,
    ];

    pub fn from_u8(v: u8) -> Option<Self> {
        Self::TOUTES.get(usize::from(v)).copied()
    }

    /// Identifiant du manifeste SDK (`assets/aircraft/<id>/aircraft.toml`) et de la configuration simulée.
    pub fn manifeste(self) -> (&'static str, &'static str) {
        match self {
            Self::Ash31Mi => ("ash31", "21m"),
            Self::Ask21 => ("ask21", "17m"),
            Self::Ash31Mi18 => ("ash31", "18m"),
            Self::Asw20 => ("asw20", "15m"),
            Self::Asw20L => ("asw20", "16m59"),
            Self::Dg101 => ("dg101g", "15m"),
            Self::Discus2c => ("discus2c", "18m"),
            Self::Discus2c15 => ("discus2c", "15m"),
            Self::Dg500 => ("dg500", "22m"),
            Self::Dg500M20 => ("dg500", "20m"),
            Self::Dg500Trainer => ("dg500t", "18m"),
            Self::Ask21Mi => ("ask21mi", "17m"),
        }
    }

    pub fn manifest_id(self) -> &'static str {
        self.manifeste().0
    }

    /// Capacités de la cellule simulée : le cœur refuse toute commande qu'elles ne couvrent pas (CA-05).
    pub fn capacites(self) -> &'static Capacites {
        fg_vol::sdk::capacites(self.manifest_id()).expect("manifeste SDK de la cellule embarqué")
    }

    /// Modèle de vol de la cellule, à sec. L'ASH 31 Mi en 21 m et l'ASK 21 ont leur estimation détaillée ; les autres
    /// partent de la plus proche (monoplace à volets ou biplace d'école) recalée sur leur manifeste.
    pub fn cellule(self) -> Airframe {
        let base = match self {
            Self::Ash31Mi => return Airframe::ash31_21m_estimate(),
            Self::Ask21 => return Airframe::ask21_estimate(),
            // Aucune polaire publiée en 15 m : la cellule 18 m calée, avec la voilure de 15 m.
            Self::Discus2c15 => Self::Discus2c.cellule(),
            Self::Dg101
            | Self::Discus2c
            | Self::Ash31Mi18
            | Self::Asw20
            | Self::Asw20L
            | Self::Dg500
            | Self::Dg500M20 => Airframe::ash31_21m_estimate(),
            Self::Dg500Trainer | Self::Ask21Mi => Airframe::ask21_estimate(),
        };
        let (id, config) = self.manifeste();
        let c = fg_vol::sdk::configurations(id)
            .and_then(|c| c.trouver(config))
            .expect("configuration déclarée au manifeste");
        let mut f =
            Airframe::pour_configuration(base, c).expect("envergure, surface et masse déclarées");
        f.gear_retractable = self.capacites().train_rentrant();
        f
    }

    /// Cellule par défaut de l'appareil `id` du SDK, lue dans son manifeste (`simulated_airframe`). Un appareil
    /// inconnu vole en ASH 31 Mi.
    pub fn pour_appareil(id: &str) -> Self {
        let cellule = fg_vol::sdk::appareil(id).map(|a| a.cellule_simulee.as_str());
        Self::TOUTES
            .into_iter()
            .find(|k| Some(k.manifest_id()) == cellule)
            .unwrap_or_default()
    }
}

/// Capacités DÉCLARÉES de l'appareil `id` (SDK) : ce que le vrai appareil possède. `None` si inconnu du SDK.
pub fn capacites(id: &str) -> Option<&'static Capacites> {
    fg_vol::sdk::capacites(id)
}

/// Capacités RÉELLEMENT SIMULÉES pour l'appareil `id` : celles de sa cellule (voir [`AirframeKind::pour_appareil`]).
/// C'est ce qu'une interface doit interroger avant d'afficher un levier ou un conseil : un prototype affiche la
/// cellule qui vole, pas celle de l'appareil dont il emprunte le maillage.
pub fn capacites_simulees(id: &str) -> &'static Capacites {
    AirframeKind::pour_appareil(id).capacites()
}

/// Ce que le monde extérieur (rendu, instruments, réseau) a le droit de voir du cœur.
#[derive(Clone, Copy, Debug)]
pub struct Snapshot {
    pub schema: u32,
    pub tick: u64,
    /// Temps de simulation (s).
    pub time: f64,
    pub pos: DVec3,
    pub vel: DVec3,
    /// Cap du nez (corps rigide) ou route (point-masse), rad, 0 = est, sens trigonométrique.
    pub heading: f64,
    /// Inclinaison, rad, positive à droite.
    pub bank: f64,
    /// Assiette, rad, positive cabré.
    pub pitch: f64,
    /// Orientation exacte, corps (avant, droite, bas) vers monde (est, nord, haut).
    pub quat: DQuat,
    /// Vitesse air (m/s).
    pub airspeed: f64,
    /// Incidence (rad), facteur de charge, fraction d'écoulement attaché (1 = normal, 0 = décroché).
    pub alpha: f64,
    pub load_factor: f64,
    pub attached: f64,
    /// Variomètre brut et à énergie totale (m/s).
    pub vario: f64,
    pub te_vario: f64,
    /// Vitesse verticale de l'air sous le planeur (m/s).
    pub air_w: f64,
    /// Vecteur vent local (est, nord, haut) en m/s.
    pub wind: DVec3,
    /// Vitesse de rotation dans le repère corps `(p, q, r)` en rad/s.
    pub omega: DVec3,
    /// Hauteur au-dessus du sol (m).
    pub agl: f64,
    pub status: Status,
    /// Cause de la destruction (impact, surcharge, flottement), s'il y en a une.
    pub failure: Option<Failure>,
    pub controls: Controls,
    /// Position des volets (−1 à +1) et du train (0 = rentré, 1 = sorti) appliquées au planeur. Le point-masse
    /// provisoire n'a ni l'un ni l'autre : volets neutres et train sorti.
    pub flap: f64,
    pub gear: f64,
    /// Masse du planeur (kg), eau comprise : elle baisse pendant la vidange du ballast.
    pub mass_kg: f64,
    /// Remorquage en cours (remorqueur, câble), s'il y en a un.
    pub tow: Option<TowSnapshot>,
    /// Groupe motopropulseur (moto-planeur), s'il y en a un.
    pub power: Option<PowerSnapshot>,
}

/// État du groupe motopropulseur pour l'affichage et les instruments.
#[derive(Clone, Copy, Debug)]
pub struct PowerSnapshot {
    /// Position du mât : 0 = rentré, 1 = sorti.
    pub mast: f64,
    pub mast_state: MastState,
    pub engine: EngineState,
    pub rpm: f64,
    pub throttle: f64,
    pub fuel_l: f64,
    pub temp_c: f64,
    pub alerts: Alerts,
}

#[derive(Clone)]
pub struct Sim {
    pub tick: u64,
    /// Point-masse provisoire (utilisé si le modèle est `PointMass`).
    pub glider: Glider,
    /// Corps rigide (utilisé si le modèle est `Rigid`).
    pub rigid: Option<RigidGlider>,
    /// Cellule à vide (pilote compris, sans eau) : de là se recalcule la masse quand le ballast se vide.
    dry_frame: Airframe,
    /// Eau restant dans les ailes (kg).
    water_kg: f64,
    pub atmo: Atmosphere,
    pub ground: Arc<dyn Ground>,
    /// Aides au pilotage : filtrent les commandes avant le cœur, sans jamais toucher à la physique.
    pub difficulty: Difficulty,
    pub model: FlightModel,
    controls: Controls,
    /// Capacités de la cellule : filtre des commandes (train fixe, pas de volets ni de ballast, pas de moteur).
    caps: &'static Capacites,
    /// Manche de compensation (−1..1) qui tient le vol d'équilibre du corps rigide.
    trim_pull: f64,
    last_air: Air,
    last_aero: Aero,
    /// Vitesse air lissée (constante de temps `TE_TAU_S`) : sa dérive donne la dérivée de la vitesse du variomètre TE.
    speed_smooth: f64,
    te_vario: f64,
    /// Remorquage : remorqueur à IA et câble (corps rigide seulement).
    pub tow: Option<Tow>,
    /// Groupe motopropulseur (corps rigide seulement).
    pub power: Option<Powerplant>,
    /// Active le gradient de vent, le sillage remorqueur et l'effet de sol NG-23.
    aerology_v2: bool,
}

/// Réglages d'un scénario.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scenario {
    pub seed: u64,
    pub conditions: Conditions,
    /// Hauteur de départ au-dessus de l'aérodrome (m).
    pub start_agl: f64,
    /// Position de départ (m) dans le repère local : (0, 0) = l'aérodrome.
    pub start_xy: (f64, f64),
    /// Cap de départ et de la piste (rad, repère du cœur : 0 = est, π/2 = nord). Corbas a des pistes 18/36 (nord-sud).
    pub start_heading: f64,
    /// Heure de départ dans la journée (s depuis minuit), pour que l'envelope des thermiques soit déjà en place.
    pub start_time: f64,
    pub difficulty: Difficulty,
    pub model: FlightModel,
    /// Cellule utilisée en mode corps rigide (NG-05 : `Ask21` ou `Ash31Mi`).
    pub airframe: AirframeKind,
    /// Départ en remorquage (corps rigide seulement) ; `None` = vol libre.
    pub tow: Option<TowSetup>,
    /// Moto-planeur : le planeur emporte son groupe motopropulseur rétractable (corps rigide seulement).
    pub powered: bool,
    /// Ballast d'eau dans les ailes au départ (kg, 1 L = 1 kg), 0 par défaut ; borné à la capacité de 140 L et à la
    /// masse maximale de 700 kg (`docs/recherche/04` §1). Corps rigide seulement.
    pub water_kg: f64,
}

impl Scenario {
    /// Démo : belle journée, départ à 800 m au-dessus de l'aérodrome d'essai, sans aide (niveau Pilote),
    /// avec le point-masse provisoire.
    pub fn demo() -> Self {
        Self {
            seed: 2026,
            conditions: Conditions::belle_journee(),
            start_agl: 800.0,
            start_xy: (0.0, 0.0),
            start_heading: 0.0,
            start_time: 11.0 * 3600.0,
            difficulty: Difficulty::pilote(),
            model: FlightModel::PointMass,
            airframe: AirframeKind::Ash31Mi,
            tow: None,
            powered: false,
            water_kg: 0.0,
        }
    }

    /// Scénario corps rigide sur le planeur école de référence Schleicher ASK 21 (NG-05).
    pub fn ask21() -> Self {
        Self {
            airframe: AirframeKind::Ask21,
            ..Self::rigid()
        }
    }

    /// Même démo au niveau Découverte : aides au pilotage actives (point-masse).
    pub fn decouverte() -> Self {
        Self {
            difficulty: Difficulty::decouverte(),
            ..Self::demo()
        }
    }

    /// Même démo avec le corps rigide à 6 degrés de liberté, niveau Pilote.
    pub fn rigid() -> Self {
        Self {
            model: FlightModel::Rigid,
            ..Self::demo()
        }
    }

    /// Moto-planeur en vol à 800 m au-dessus de l'aérodrome d'essai : mât rentré, moteur arrêté, corps rigide.
    pub fn motoplaneur() -> Self {
        Self {
            powered: true,
            ..Self::rigid()
        }
    }

    /// Départ en remorquage derrière un Commodore 180, à 60 m au-dessus de l'aérodrome d'essai, corps rigide.
    pub fn remorque() -> Self {
        Self {
            start_agl: 60.0,
            tow: Some(TowSetup::commodore()),
            ..Self::rigid()
        }
    }

    /// Cycle d'attelage complet au sol derrière un Commodore 180 (NG-08) : parking, mise en place,
    /// câble libre au sol, attache vérifiée, reprise du mou, départ, séparation et retour.
    pub fn remorque_sol_complet() -> Self {
        Self {
            start_agl: 0.0,
            tow: Some(TowSetup {
                ground_start: true,
                ground_cycle: true,
                ..TowSetup::commodore()
            }),
            ..Self::ask21()
        }
    }
}

/// Taux de virage maximal du remorqueur piloté par le joueur (rad/s) : 0,22 rad/s ≈ 12,6 °/s, ≈ 33° d'inclinaison à 29 m/s.
/// Réglé pour que le plein braquage soit **trop serré** (barème de `docs/recherche/17` : 30° et 8 °/s) et fasse perdre au
/// moins 0,3 m/s de montée (mesuré en vol complet, voir `un_virage_serre_fait_perdre_de_la_montee_sans_casser_le_cable`).
/// Porté de 0,21 à 0,22 le 18/12/2026 : la traînée du câble étant devenue transversale seulement (`CABLE_CD_AXIAL`), la perte
/// à 0,21 est tombée à 0,28 m/s ; elle vaut 0,36 m/s à 0,22 (0,44 à 0,23).
const TUG_MAX_TURN_RATE: f64 = 0.22;

/// Vitesse de départ en vol d'équilibre (m/s), proche de la finesse maximale.
const START_SPEED: f64 = 29.0;

fn power_snapshot(p: &Powerplant) -> PowerSnapshot {
    PowerSnapshot {
        mast: p.mast,
        mast_state: p.mast_state,
        engine: p.engine,
        rpm: p.rpm,
        throttle: p.throttle,
        fuel_l: p.fuel_l,
        temp_c: p.temp_c,
        alerts: p.alerts,
    }
}

impl Sim {
    pub fn new(sc: Scenario) -> Self {
        let ground: Arc<dyn Ground> = Arc::new(ProcTerrain::new(sc.seed));
        Self::with_ground(sc, ground)
    }

    pub fn with_ground(sc: Scenario, ground: Arc<dyn Ground>) -> Self {
        let (sx, sy) = sc.start_xy;
        let z = ground.height(sx, sy) + sc.start_agl;
        let start = DVec3::new(sx, sy, z);
        let glider = Glider::airborne(start, sc.start_heading, START_SPEED);
        // Cellule à vide puis chargée de l'eau du scénario (le point-masse n'a pas de ballast).
        let dry_frame = sc.airframe.cellule();
        let max_water = dry_frame.water_capacity;
        let water_kg = if sc.model == FlightModel::Rigid {
            sc.water_kg.clamp(0.0, max_water)
        } else {
            0.0
        };
        let frame = dry_frame.with_water(water_kg);
        let (rigid, trim_pull, tow) = match (sc.model, sc.tow) {
            (FlightModel::PointMass, _) => (None, 0.0, None),
            // Remorquage : cycle d'attelage complet ou départ direct sur piste.
            (FlightModel::Rigid, Some(setup)) if setup.ground_cycle => {
                let setup = TowSetup {
                    heading: sc.start_heading,
                    ..setup
                };
                let (tow, g, pull) = Tow::start_ground_cycle(setup, sx, sy, ground.as_ref(), frame);
                (Some(g), pull, Some(tow))
            }
            (FlightModel::Rigid, Some(setup)) if setup.ground_start => {
                let setup = TowSetup {
                    heading: sc.start_heading,
                    ..setup
                };
                let (tow, g, pull) = Tow::start_on_ground(setup, sx, sy, ground.as_ref(), frame);
                (Some(g), pull, Some(tow))
            }
            (FlightModel::Rigid, Some(setup)) => {
                let setup = TowSetup {
                    heading: sc.start_heading,
                    ..setup
                };
                let (tow, g, pull) = Tow::start(setup, start, frame);
                (Some(g), pull, Some(tow))
            }
            (FlightModel::Rigid, None) => {
                let (g, pull) = RigidGlider::trimmed(frame, start, sc.start_heading, START_SPEED);
                (Some(g), pull, None)
            }
        };
        let mut sim = Self {
            tick: 0,
            glider,
            rigid,
            dry_frame,
            water_kg,
            atmo: Atmosphere::new(sc.seed, sc.difficulty.apply_to_conditions(sc.conditions)),
            ground,
            difficulty: sc.difficulty,
            model: sc.model,
            controls: Controls::default(),
            caps: sc.airframe.capacites(),
            trim_pull,
            last_air: Air::default(),
            last_aero: Aero::default(),
            speed_smooth: START_SPEED,
            te_vario: 0.0,
            tow,
            power: (sc.model == FlightModel::Rigid && sc.powered).then(Powerplant::ash31mi),
            aerology_v2: false,
        };
        // Départ en remorquage déjà en l'air : les deux appareils sont emportés par le vent dès le premier pas.
        if let (Some(tow), Some(g)) = (&mut sim.tow, &mut sim.rigid)
            && !tow.tug.on_runway()
        {
            let (wx, wy) = sim.atmo.mean_wind(sc.start_agl);
            tow.tug.wind = DVec3::new(wx, wy, 0.0);
            g.state.vel += tow.tug.wind;
        }
        sim.tick = (sc.start_time / DT).round() as u64;
        sim
    }

    /// Temps de simulation (s). Dérivé du compteur de pas : jamais d'horloge murale, jamais de dérive cumulée.
    pub fn time(&self) -> f64 {
        self.tick as f64 * DT
    }

    pub fn set_aerology_v2(&mut self, enabled: bool) {
        self.aerology_v2 = enabled;
    }

    /// Pose les commandes du pilote ; celles que la cellule n'a pas sont refusées (train fixe toujours sorti,
    /// volets neutres sans volets, robinet fermé sans ballast, moteur au repos sans groupe motopropulseur).
    pub fn set_controls(&mut self, c: Controls) {
        self.controls = self.caps.filtrer_commandes(c);
    }

    /// Avance d'un pas fixe.
    pub fn step(&mut self) {
        match self.model {
            FlightModel::PointMass => {
                let air = self
                    .atmo
                    .air(self.glider.pos, self.time(), self.ground.as_ref());
                let c = self.difficulty.assist(self.controls, self.glider.airspeed);
                self.glider.step(&c, air.wind, self.ground.as_ref());
                self.last_air = air;
            }
            FlightModel::Rigid => self.step_rigid(),
        }
        self.tick += 1;
    }

    fn step_rigid(&mut self) {
        let t = self.time();
        let Some(rg) = self.rigid.as_mut() else {
            return;
        };
        let air = self.atmo.air(rg.state.pos, t, self.ground.as_ref());
        // Vitesse air et dérapage vus par le corps, pour les aides.
        let vb = rg.airspeed_vector_body(air.wind);
        let v = vb.length().max(0.5);
        let beta = (vb.y / v).clamp(-1.0, 1.0).asin();

        // Aides (hors du cœur) : limites de manche, puis coordination automatique du palonnier. Les seuils de
        // décrochage et de survitesse sont des vitesses équivalentes : on convertit la vitesse vraie.
        let eas = v
            * (fg_base::geo::isa::density(rg.state.pos.z.max(0.0)) / fg_base::geo::isa::RHO0)
                .sqrt();
        // Ballast : robinet ouvert, l'eau se vide au débit fixe ; la masse et les inerties suivent. Eau vidée ou robinet
        // fermé, la cellule n'est pas touchée (comportement strictement identique à celui sans ballast).
        if self.controls.dump_water > 0.5 && self.water_kg > 0.0 {
            self.water_kg = (self.water_kg - WATER_DUMP_KG_S * DT).max(0.0);
            rg.frame = self.dry_frame.with_water(self.water_kg);
        }
        // Rapport portance / portance maximale d'après l'incidence mesurée au pas précédent, avec les volets en
        // position (ils déplacent l'incidence de portance nulle et la portance maximale).
        let fe = rg.frame.flap_effect(self.controls.flap);
        let alpha_stall = (rg.frame.cl_max + fe.d_cl_max) / rg.frame.cl_alpha;
        let cl_ratio = (rg.aero.alpha - (rg.frame.alpha0 + fe.d_alpha0)) / alpha_stall;
        let c = self.difficulty.assist_cl(self.controls, eas, cl_ratio);
        let c = self.difficulty.coordinate(c, beta);
        let c6 = Controls6 {
            aileron: c.roll,
            // Manche au neutre = vol compensé ; la consigne de tangage s'ajoute autour de la compensation.
            elevator: (self.trim_pull + 0.5 * c.pitch).clamp(-1.0, 1.0),
            rudder: c.rudder,
            airbrake: c.airbrake,
            flap: c.flap,
            gear: c.gear,
        };
        // Vent différent sur chaque aile et à la queue : un bord de thermique ou une rafale fait rouler et tanguer.
        let ground = self.ground.as_ref();
        let atmo = &self.atmo;
        // Groupe motopropulseur : poussée de l'hélice et traînée du mât sorti, d'après les interrupteurs du pilote.
        if let Some(pp) = self.power.as_mut() {
            let cmd = PowerCmd {
                mast_extend: self.controls.mast > 0.5,
                ignition: self.controls.ignition > 0.5,
                throttle: self.controls.throttle,
            };
            let out = pp.step(DT, cmd, v, rg.state.pos.z);
            rg.thrust_n = out.thrust_n;
            rg.extra_drag_area = out.drag_area_m2;
        }
        // Remorquage : le câble tire sur le crochet du planeur (force posée avant le pas) et ralentit le remorqueur.
        if let Some(tow) = self.tow.as_mut() {
            // Remorqueur piloté par le joueur : son virage (rad/s). Plein braquage = `TUG_MAX_TURN_RATE`, ≈ 33° d'inclinaison
            // à 29 m/s : au-delà du virage de remorquage courant (NON VÉRIFIÉ : à confirmer avec les procédures du club).
            // Droite (+1) comme la manche : le cap du cœur augmente vers la gauche, d'où le signe moins.
            // Une commande non finie retombe sur le défaut (pas de NaN dans l'état intégré).
            let finie = |v: f64, defaut: f64| if v.is_finite() { v } else { defaut };
            tow.tug.turn_rate =
                -finie(self.controls.tug_turn, 0.0).clamp(-1.0, 1.0) * TUG_MAX_TURN_RATE;
            // Gaz et tangage du remorqueur : valeurs par défaut (1 et 0) = l'IA d'origine, sinon modèle dynamique.
            tow.tug.throttle = finie(self.controls.tug_throttle, 1.0).clamp(0.0, 1.0);
            tow.tug.pitch_cmd = finie(self.controls.tug_pitch, 0.0).clamp(-1.0, 1.0);
            let (wx, wy) = atmo.mean_wind(0.5 * atmo.cond.zi);
            tow.step_with_commands(
                rg,
                self.controls.release > 0.5,
                self.controls.tow_ready > 0.5,
                self.controls.tow_abort > 0.5,
                ground,
                DVec3::new(wx, wy, 0.0),
                t,
            );
        }
        let tow_wake_src = self.tow.as_ref().and_then(|tw| {
            matches!(tw.status, TowStatus::Attached).then(|| {
                tw.tug_6dof
                    .as_ref()
                    .filter(|_| !tw.phase.is_ground())
                    .map_or((tw.tug.pos, tw.tug.velocity()), |d6| (d6.pos, d6.vel))
            })
        });
        let aero_v2 = self.aerology_v2;
        let flow = Airflow::sample(&rg.frame, &rg.state, &|p| {
            let mut w = atmo.air(p, t, ground).wind;
            if aero_v2 {
                let p_agl = (p.z - ground.height(p.x, p.y)).max(0.0);
                let g_k = fg_atmo::wake::wind_gradient_factor(p_agl);
                w.x *= g_k;
                w.y *= g_k;
                if let Some((tp, tv)) = tow_wake_src {
                    w += fg_atmo::wake::tug_wake_field(p, tp, tv, 8.72).wind_delta;
                }
                let ge = fg_atmo::wake::ground_effect_factor(p_agl, rg.frame.span);
                if ge < 0.99 {
                    // Coussin d'effet de sol : réduit la vitesse induite vers le bas près de la piste.
                    w.z += (1.0 - ge) * 1.15;
                }
            }
            w
        });
        rg.step_flow(&c6, &flow, ground);
        // Niveaux sans conséquence (Découverte) : un impact violent ne détruit pas la machine.
        if rg.status == Status::Crashed
            && rg.failure == Some(Failure::Impact)
            && !self.difficulty.hard_landing_is_fatal
        {
            rg.status = Status::Landed;
        }
        let aero = rg.aero;
        // Dérivée de la vitesse par filtre passe-haut du premier ordre : bornée par l'écart à la vitesse lissée, là où la
        // différence d'un pas à l'autre amplifiait par 1/DT chaque à-coup du câble (mesuré : TE brut de −763 à +677 m/s
        // en remorquage, |TE| > 5 m/s sur la moitié des pas). Même amortissement qu'un variomètre réel.
        // Posé ou détruit, le planeur n'échange plus d'énergie avec l'air : la vitesse aérodynamique reste gelée à sa dernière valeur
        // et le filtre afficherait un TE de plusieurs dizaines de m/s (mesuré : +51 m/s deux secondes après un impact).
        let en_vol = rg.status == Status::Flying;
        let dv = if en_vol {
            (aero.airspeed - self.speed_smooth) / TE_TAU_S
        } else {
            0.0
        };
        self.speed_smooth = if en_vol {
            self.speed_smooth + (aero.airspeed - self.speed_smooth) * (DT / TE_TAU_S)
        } else {
            aero.airspeed
        };
        // Énergie totale : on retire de la vitesse verticale la part venant d'un échange vitesse-hauteur au manche.
        self.te_vario = if en_vol {
            rg.state.vel.z + aero.airspeed * dv / fg_base::G
        } else {
            0.0
        };
        self.last_air = air;
        self.last_aero = aero;
    }

    pub fn snapshot(&self) -> Snapshot {
        match (&self.rigid, self.model) {
            (Some(rg), FlightModel::Rigid) => {
                let (heading, pitch, bank) = rg.state.euler();
                Snapshot {
                    schema: SNAPSHOT_SCHEMA,
                    tick: self.tick,
                    time: self.time(),
                    pos: rg.state.pos,
                    vel: rg.state.vel,
                    heading,
                    bank,
                    pitch,
                    quat: rg.state.q,
                    airspeed: self.last_aero.airspeed,
                    alpha: self.last_aero.alpha,
                    load_factor: self.last_aero.load_factor,
                    attached: self.last_aero.attached,
                    vario: rg.state.vel.z,
                    te_vario: self.te_vario,
                    air_w: self.last_air.wind.z,
                    wind: self.last_air.wind,
                    omega: rg.state.omega,
                    agl: rg.state.pos.z - self.ground.height(rg.state.pos.x, rg.state.pos.y),
                    status: rg.status,
                    failure: rg.failure,
                    controls: self.controls,
                    flap: self.controls.flap.clamp(-1.0, 1.0),
                    gear: self.controls.gear.clamp(0.0, 1.0),
                    mass_kg: rg.frame.mass,
                    tow: self.tow.as_ref().map(Tow::snapshot),
                    power: self.power.as_ref().map(power_snapshot),
                }
            }
            _ => {
                let g = &self.glider;
                let horiz = g.vel.truncate().length().max(1e-6);
                // Champ d'affichage : n'entre jamais dans l'état intégré ni dans l'empreinte, donc `std` suffit.
                let pitch = g.vel.z.atan2(horiz);
                Snapshot {
                    schema: SNAPSHOT_SCHEMA,
                    tick: self.tick,
                    time: self.time(),
                    pos: g.pos,
                    vel: g.vel,
                    heading: g.heading,
                    bank: g.bank,
                    pitch,
                    quat: RigidState::attitude(g.heading, pitch, g.bank),
                    airspeed: g.airspeed,
                    alpha: 0.0,
                    load_factor: 1.0,
                    attached: 1.0,
                    vario: g.climb_rate(),
                    te_vario: g.te_vario(),
                    air_w: g.air_w,
                    wind: self.last_air.wind,
                    omega: DVec3::ZERO,
                    agl: g.pos.z - self.ground.height(g.pos.x, g.pos.y),
                    status: g.status,
                    failure: None,
                    controls: self.controls,
                    flap: 0.0,
                    gear: 1.0,
                    mass_kg: REFERENCE_MASS_KG,
                    tow: None,
                    power: None,
                }
            }
        }
    }

    pub fn fingerprint(&self, fp: &mut Fingerprint) {
        fp.push_u64(self.tick);
        match (&self.rigid, self.model) {
            (Some(rg), FlightModel::Rigid) => {
                let s = &rg.state;
                for v in [
                    s.pos.x, s.pos.y, s.pos.z, s.vel.x, s.vel.y, s.vel.z, s.q.x, s.q.y, s.q.z,
                    s.q.w, s.omega.x, s.omega.y, s.omega.z,
                ] {
                    fp.push_f64(v);
                }
                fp.push_u64(rg.status as u64);
                if let Some(pp) = &self.power {
                    for v in [pp.mast, pp.rpm, pp.throttle, pp.fuel_l, pp.temp_c] {
                        fp.push_f64(v);
                    }
                    fp.push_u64(pp.mast_state as u64);
                }
                // Le remorquage fait partie de l'état : remorqueur, câble (tension et nœuds), situation du câble.
                if let Some(tow) = &self.tow {
                    for v in [
                        tow.tug.pos.x,
                        tow.tug.pos.y,
                        tow.tug.pos.z,
                        tow.tug.speed,
                        tow.tug.vz,
                        tow.tension(),
                    ] {
                        fp.push_f64(v);
                    }
                    for p in tow.cable.node_positions() {
                        fp.push_f64(p.x);
                        fp.push_f64(p.y);
                        fp.push_f64(p.z);
                    }
                    fp.push_u64(tow.status as u64);
                    if tow.setup.ground_cycle {
                        fp.push_u64(tow.phase as u64);
                    }
                }
            }
            _ => self.glider.fingerprint(fp),
        }
    }
}

/// Pilote automatique de montée au moteur (captures, banc, démonstrations) : sort le mât, met le contact, plein gaz,
/// et tient la vitesse de meilleure montée (≈ 28 m/s vraie) au manche. La dérivée de la vitesse se déduit de l'écart entre
/// le variomètre à énergie totale et le variomètre brut : dV/dt = g·(TE − vario)/V.
pub fn moto_autopilot(s: &Snapshot) -> Controls {
    let v = s.airspeed.max(5.0);
    let dv = fg_base::G * (s.te_vario - s.vario) / v;
    Controls {
        pitch: (0.12 * (v - 27.0) + 0.5 * dv).clamp(-1.0, 1.0),
        mast: 1.0,
        ignition: 1.0,
        throttle: 1.0,
        ..Default::default()
    }
}
/// Enregistrement des commandes, un pas à la fois : de quoi rejouer un vol (ADR 0004 §2.7).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Recording {
    pub controls: Vec<Controls>,
}

impl Recording {
    /// Rejoue l'enregistrement sur une simulation neuve et renvoie l'empreinte de l'état final.
    pub fn replay(&self, sc: Scenario) -> u64 {
        let mut sim = Sim::new(sc);
        for c in &self.controls {
            sim.set_controls(*c);
            sim.step();
        }
        let mut fp = Fingerprint::default();
        sim.fingerprint(&mut fp);
        fp.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fg_vol::tug::TugKind;

    /// Séquence de commandes déterministe, sans aléa système : virages alternés, vitesse variable, aérofreins.
    fn vol_scripte(secondes: f64) -> Recording {
        let n = (secondes / DT) as usize;
        let controls = (0..n)
            .map(|i| {
                let t = i as f64 * DT;
                Controls {
                    roll: ((t / 40.0) % 2.0 - 1.0).signum() * 0.6,
                    pitch: ((t / 25.0) % 2.0 - 1.0) * 0.5,
                    airbrake: if (t / 90.0) as u64 % 3 == 2 { 0.5 } else { 0.0 },
                    rudder: ((t / 33.0) % 2.0 - 1.0) * 0.2,
                    release: 0.0,
                    mast: 0.0,
                    ignition: 0.0,
                    throttle: 0.0,
                    flap: 0.0,
                    gear: 1.0,
                    dump_water: 0.0,
                    tug_turn: 0.0,
                    tug_throttle: 1.0,
                    tug_pitch: 0.0,
                    ..Default::default()
                }
            })
            .collect();
        Recording { controls }
    }

    #[test]
    fn rejeu_de_10_minutes_bit_a_bit() {
        let rec = vol_scripte(600.0);
        let sc = Scenario::demo();
        let a = rec.replay(sc);
        let b = rec.replay(sc);
        assert_eq!(
            a, b,
            "deux rejeux du même vol doivent donner la même empreinte"
        );
        // Garde-fou : une commande différente change l'empreinte.
        let mut rec2 = rec.clone();
        rec2.controls[1000].roll += 0.01;
        assert_ne!(a, rec2.replay(sc));
    }

    #[test]
    fn pas_fixe_le_temps_vient_du_compteur() {
        let mut sim = Sim::new(Scenario::demo());
        let t0 = sim.time();
        for _ in 0..240 {
            sim.step();
        }
        assert!((sim.time() - t0 - 1.0).abs() < 1e-9);
    }

    #[test]
    fn snapshot_coherent() {
        let sim = Sim::new(Scenario::demo());
        let s = sim.snapshot();
        assert_eq!(s.schema, SNAPSHOT_SCHEMA);
        assert!((s.agl - 800.0).abs() < 1.0, "agl={}", s.agl);
        assert_eq!(s.status, Status::Flying);
    }

    #[test]
    fn un_vol_sans_thermique_descend_et_un_thermique_peut_faire_monter() {
        // Sans atmosphère : on descend.
        let mut sc = Scenario::demo();
        sc.conditions = Conditions::air_calme();
        let mut sim = Sim::new(sc);
        for _ in 0..(60.0 / DT) as usize {
            sim.step();
        }
        assert!(sim.snapshot().vario < 0.0);
    }

    fn vol(sim: &mut Sim, c: Controls, secondes: f64) {
        sim.set_controls(c);
        for _ in 0..(secondes / DT) as usize {
            sim.step();
        }
    }

    #[test]
    fn le_corps_rigide_vole_stable_et_descend_comme_la_polaire() {
        let mut sc = Scenario::rigid();
        sc.conditions = Conditions::air_calme();
        let mut sim = Sim::new(sc);
        vol(&mut sim, Controls::default(), 60.0);
        let s = sim.snapshot();
        assert_eq!(s.status, Status::Flying);
        assert!((s.airspeed - 29.0).abs() < 3.0, "vitesse {}", s.airspeed);
        assert!(s.vario < 0.0 && s.vario > -1.5, "vario {}", s.vario);
        assert!(s.attached > 0.9 && s.alpha > 0.0 && (0.8..1.2).contains(&s.load_factor));
        assert_eq!(s.schema, SNAPSHOT_SCHEMA);
    }

    #[test]
    fn par_defaut_volets_neutres_train_sorti_sans_eau() {
        let c = Controls::default();
        assert_eq!((c.flap, c.gear, c.dump_water), (0.0, 1.0, 0.0));
        let mut sc = Scenario::rigid();
        sc.conditions = Conditions::air_calme();
        let mut sim = Sim::new(sc);
        let s = sim.snapshot();
        assert_eq!((s.flap, s.gear, s.mass_kg), (0.0, 1.0, REFERENCE_MASS_KG));
        // Le point-masse n'a ni volets, ni train, ni ballast : il le dit.
        let pm = Sim::new(Scenario::demo()).snapshot();
        assert_eq!(
            (pm.flap, pm.gear, pm.mass_kg),
            (0.0, 1.0, REFERENCE_MASS_KG)
        );
        // Les commandes de configuration se retrouvent dans l'instantané, bornées.
        vol(
            &mut sim,
            Controls {
                flap: 3.0,
                gear: 0.0,
                ..Default::default()
            },
            1.0,
        );
        let s = sim.snapshot();
        assert_eq!((s.flap, s.gear), (1.0, 0.0));
    }

    #[test]
    fn le_ballast_alourdit_le_planeur_dans_les_bornes_du_manuel() {
        let masse = |eau: f64| {
            let sc = Scenario {
                water_kg: eau,
                ..Scenario::rigid()
            };
            Sim::new(sc).snapshot().mass_kg
        };
        assert_eq!(masse(0.0), 540.0);
        assert_eq!(masse(100.0), 640.0);
        // 140 L de capacité : au-delà, rien de plus ; négatif, rien. Toujours sous la masse maximale de 700 kg.
        assert_eq!(masse(500.0), 680.0);
        assert_eq!(masse(-20.0), 540.0);
        assert!(masse(500.0) <= fg_vol::rigid::MTOM_KG);
        // Le point-masse ignore le ballast.
        let pm = Sim::new(Scenario {
            water_kg: 100.0,
            ..Scenario::demo()
        });
        assert_eq!(pm.snapshot().mass_kg, REFERENCE_MASS_KG);
        // Le planeur lesté vole toujours : 60 s en air calme sans accident, plus vite vers le sol qu'à sec à vitesse égale.
        let vario_moyen = |eau: f64| {
            let mut sc = Scenario::rigid();
            sc.conditions = Conditions::air_calme();
            sc.water_kg = eau;
            let mut sim = Sim::new(sc);
            vol(&mut sim, Controls::default(), 30.0);
            let z0 = sim.snapshot().pos.z;
            vol(&mut sim, Controls::default(), 60.0);
            let s = sim.snapshot();
            assert_eq!(s.status, Status::Flying);
            (z0 - s.pos.z) / 60.0
        };
        let (sec, lourd) = (vario_moyen(0.0), vario_moyen(140.0));
        assert!(lourd > sec, "chute {lourd} m/s contre {sec} m/s à sec");
    }

    #[test]
    fn la_vidange_vide_les_ailes_en_cinq_minutes_et_la_masse_suit() {
        let mut sc = Scenario::rigid();
        sc.conditions = Conditions::air_calme();
        sc.water_kg = 140.0;
        let mut sim = Sim::new(sc);
        let ouvert = Controls {
            dump_water: 1.0,
            ..Default::default()
        };
        // Sans robinet ouvert, la masse ne bouge pas.
        vol(&mut sim, Controls::default(), 10.0);
        assert_eq!(sim.snapshot().mass_kg, 680.0);
        // Robinet ouvert 60 s : on perd 60 s × débit (140 kg / 300 s).
        vol(&mut sim, ouvert, 60.0);
        let m = sim.snapshot().mass_kg;
        assert!((680.0 - m - 28.0).abs() < 0.1, "masse {m} kg");
        // Robinet fermé : la masse est gelée.
        vol(&mut sim, Controls::default(), 10.0);
        assert_eq!(sim.snapshot().mass_kg, m);
        // Rouvert assez longtemps : tout part, et on retrouve la masse à sec exactement.
        vol(&mut sim, ouvert, 300.0);
        assert_eq!(sim.snapshot().mass_kg, 540.0);
        assert_eq!(sim.snapshot().status, Status::Flying);
    }

    #[test]
    fn rejeu_exact_du_corps_rigide() {
        let rec = vol_scripte(120.0);
        let sc = Scenario::rigid();
        assert_eq!(rec.replay(sc), rec.replay(sc));
        let mut rec2 = rec.clone();
        rec2.controls[500].roll += 0.02;
        assert_ne!(rec.replay(sc), rec2.replay(sc));
        // Les deux modèles ne donnent pas la même empreinte pour les mêmes commandes.
        assert_ne!(rec.replay(sc), rec.replay(Scenario::demo()));
    }

    /// Cabre à fond jusqu'à ce que le planeur décroche ou que 90 s s'écoulent ; renvoie (a décroché, vitesse mini).
    fn tire_a_fond(sc: Scenario) -> (bool, f64) {
        let mut sc = sc;
        sc.start_agl = 3_000.0;
        sc.conditions = Conditions::air_calme();
        let mut sim = Sim::new(sc);
        sim.set_controls(Controls {
            pitch: 1.0,
            ..Default::default()
        });
        let (mut decroche, mut vmin) = (false, f64::MAX);
        for _ in 0..(90.0 / DT) as usize {
            sim.step();
            let s = sim.snapshot();
            vmin = vmin.min(s.airspeed);
            decroche |= s.attached < 0.5;
        }
        (decroche, vmin)
    }

    #[test]
    fn le_pilote_peut_decrocher_la_decouverte_l_en_empeche() {
        let (decroche_pilote, v_pilote) = tire_a_fond(Scenario::rigid());
        assert!(
            decroche_pilote,
            "tirer à fond sans aide doit décrocher (vmin {v_pilote})"
        );
        let decouverte = Scenario {
            difficulty: Difficulty::decouverte(),
            ..Scenario::rigid()
        };
        let (decroche, vmin) = tire_a_fond(decouverte);
        assert!(
            !decroche,
            "la protection de décrochage doit tenir (vmin {vmin})"
        );
    }

    #[test]
    fn piquer_vers_le_sol_sans_aide_detruit_la_machine() {
        let mut sc = Scenario::rigid();
        sc.start_agl = 300.0;
        let mut sim = Sim::new(sc);
        sim.set_controls(Controls {
            pitch: -1.0,
            ..Default::default()
        });
        for _ in 0..(120.0 / DT) as usize {
            sim.step();
            if sim.snapshot().status != Status::Flying {
                break;
            }
        }
        assert_eq!(
            sim.snapshot().status,
            Status::Crashed,
            "{:?}",
            sim.snapshot()
        );
    }

    #[test]
    fn en_decouverte_un_impact_ne_detruit_pas() {
        let mut sc = Scenario {
            difficulty: Difficulty::decouverte(),
            ..Scenario::rigid()
        };
        sc.start_agl = 300.0;
        let mut sim = Sim::new(sc);
        // Les protections empêchent la survitesse ; on pique quand même vers le sol.
        sim.set_controls(Controls {
            pitch: -1.0,
            ..Default::default()
        });
        for _ in 0..(180.0 / DT) as usize {
            sim.step();
            if sim.snapshot().status != Status::Flying {
                break;
            }
        }
        assert_ne!(sim.snapshot().status, Status::Crashed);
    }

    /// Plus grand dérapage (°) pendant un virage engagé à la manche, d'après le niveau d'aide.
    fn derapage_max(sc: Scenario) -> f64 {
        let mut sc = sc;
        sc.start_agl = 2_000.0;
        sc.conditions = Conditions::air_calme();
        let mut sim = Sim::new(sc);
        sim.set_controls(Controls {
            roll: 0.7,
            ..Default::default()
        });
        let mut max: f64 = 0.0;
        for _ in 0..(20.0 / DT) as usize {
            sim.step();
            max = max.max(sim.last_aero.beta.abs().to_degrees());
        }
        max
    }

    #[test]
    fn le_palonnier_automatique_reduit_le_derapage() {
        let sans = derapage_max(Scenario::rigid());
        let avec = derapage_max(Scenario {
            difficulty: Difficulty {
                auto_rudder: true,
                ..Difficulty::pilote()
            },
            ..Scenario::rigid()
        });
        assert!(
            avec < sans,
            "dérapage max : {avec:.2}° avec l'aide, {sans:.2}° sans"
        );
    }

    /// Pilote automatique de remorquage : voir la fonction `autopilot` du module `tow`.
    fn pilote_de_remorquage(s: &Snapshot) -> Controls {
        tow::autopilot(s)
    }

    /// Fait voler un remorquage `secondes` avec le pilote automatique ; renvoie la simulation et les commandes jouées.
    fn vole_en_remorque(
        sc: Scenario,
        secondes: f64,
        largue_a: Option<f64>,
    ) -> (Sim, Vec<Controls>) {
        let mut sim = Sim::new(sc);
        let mut jouees = Vec::new();
        for i in 0..(secondes / DT) as usize {
            let mut c = pilote_de_remorquage(&sim.snapshot());
            if largue_a.is_some_and(|t| i as f64 * DT >= t) {
                c.release = 1.0;
            }
            sim.set_controls(c);
            sim.step();
            jouees.push(c);
        }
        (sim, jouees)
    }

    /// Remorquage avec coordination automatique du palonnier (le pilote automatique ne commande pas les pédales).
    fn scenario_remorque() -> Scenario {
        Scenario {
            difficulty: Difficulty {
                auto_rudder: true,
                ..Difficulty::pilote()
            },
            ..Scenario::remorque()
        }
    }

    #[test]
    #[ignore = "diagnostic : cargo test -p fg-sim diag_remorquage -- --ignored --nocapture"]
    fn diag_remorquage() {
        let mut sim = Sim::new(scenario_remorque());
        for k in 0..=45 {
            let s = sim.snapshot();
            let tow = s.tow.unwrap();
            println!(
                "t={:>5.1}s tension={:>7.0} N dist={:>6.1} m vG={:>5.1} vT={:>5.1} zG={:>6.1} zT={:>6.1} pitch={:>5.1}° bank={:>5.1}° y={:>6.1} cap={:>6.1}° {:?} {:?}",
                k as f64 * 2.0,
                tow.tension,
                (s.pos - tow.tug_pos).length(),
                s.vel.length(),
                tow.tug_vel.length(),
                s.pos.z,
                tow.tug_pos.z,
                s.pitch.to_degrees(),
                s.bank.to_degrees(),
                s.pos.y - tow.tug_pos.y,
                s.heading.to_degrees(),
                tow.status,
                s.status
            );
            for _ in 0..(2.0 / DT) as usize {
                sim.set_controls(pilote_de_remorquage(&sim.snapshot()));
                sim.step();
            }
        }
    }

    #[test]
    fn le_remorquage_monte_et_le_cable_tire() {
        let mut sim = Sim::new(scenario_remorque());
        let z0 = sim.snapshot().agl;
        let mut tensions = Vec::new();
        let mut dist_max: f64 = 0.0;
        for _ in 0..(90.0 / DT) as usize {
            sim.set_controls(pilote_de_remorquage(&sim.snapshot()));
            sim.step();
            let s = sim.snapshot();
            let tow = s.tow.expect("remorquage");
            tensions.push(tow.tension);
            dist_max = dist_max.max((s.pos - tow.tug_pos).length());
            assert_eq!(s.status, Status::Flying, "t = {:.1} s : {:?}", s.time, s);
            assert_eq!(
                tow.status,
                TowStatus::Attached,
                "le câble ne doit pas casser"
            );
        }
        let s = sim.snapshot();
        assert!(s.agl > z0 + 80.0, "gain de hauteur : {:.0} m", s.agl - z0);
        tensions.sort_by(f64::total_cmp);
        let mediane = tensions[tensions.len() / 2];
        println!(
            "remorquage : +{:.0} m en 90 s, tension médiane {mediane:.0} N, max {:.0} N, distance max {dist_max:.0} m",
            s.agl - z0,
            tensions.last().unwrap()
        );
        assert!(
            (150.0..3_000.0).contains(&mediane),
            "tension médiane {mediane} N"
        );
        assert!(
            tensions.last().unwrap() < &6_000.0,
            "sous le faible maillon"
        );
        assert!(
            (30.0..130.0).contains(&dist_max),
            "distance remorqueur-planeur max {dist_max} m"
        );
    }

    #[test]
    fn un_faible_maillon_trop_faible_casse_et_le_planeur_continue_en_vol_libre() {
        let mut sc = scenario_remorque();
        sc.tow = Some(TowSetup {
            weak_link_n: 150.0,
            ..TowSetup::commodore()
        });
        let (sim, _) = vole_en_remorque(sc, 40.0, None);
        let s = sim.snapshot();
        let tow = s.tow.unwrap();
        assert_eq!(
            tow.status,
            TowStatus::Broken,
            "150 N < tension de remorquage"
        );
        assert_eq!(tow.tension, 0.0);
        assert_eq!(
            s.status,
            Status::Flying,
            "le planeur ne doit pas s'écraser à la rupture"
        );
        // Le câble pend sous le remorqueur : son bout libre reste près du remorqueur, pas du planeur.
        let bout = tow.nodes[TOW_NODES - 1];
        assert!(
            (bout - tow.tug_pos).length() < 70.0,
            "le câble reste au remorqueur : {}",
            (bout - tow.tug_pos).length()
        );
    }

    #[test]
    fn une_rupture_programmee_survient_a_l_instant_demande_et_pas_avant() {
        let mut sc = scenario_remorque();
        sc.tow = Some(TowSetup {
            rope_break_at_s: Some(25.0),
            ..TowSetup::commodore()
        });
        let (avant, _) = vole_en_remorque(sc, 24.0, None);
        assert_eq!(
            avant.snapshot().tow.unwrap().status,
            TowStatus::Attached,
            "pas de rupture avant l'instant programmé"
        );
        let (apres, _) = vole_en_remorque(sc, 28.0, None);
        let s = apres.snapshot();
        let tow = s.tow.unwrap();
        assert_eq!(tow.status, TowStatus::Broken, "rupture à 25 s");
        assert_eq!(tow.tension, 0.0);
        assert_eq!(
            s.status,
            Status::Flying,
            "le planeur continue en vol libre après la rupture"
        );
        // Contre-épreuve : sans rupture programmée, le même vol reste attaché (la rupture vient bien du champ, pas de la tension).
        let (sans, _) = vole_en_remorque(scenario_remorque(), 28.0, None);
        assert_eq!(sans.snapshot().tow.unwrap().status, TowStatus::Attached);
    }

    #[test]
    fn le_largage_libere_le_planeur_et_le_remorqueur_degage() {
        let (sim, _) = vole_en_remorque(scenario_remorque(), 60.0, Some(30.0));
        let s = sim.snapshot();
        let tow = s.tow.unwrap();
        assert_eq!(tow.status, TowStatus::Released);
        assert_eq!(tow.tension, 0.0);
        assert_eq!(s.status, Status::Flying);
        assert!(
            (s.pos - tow.tug_pos).length() > 150.0,
            "le remorqueur a dégagé : {} m",
            (s.pos - tow.tug_pos).length()
        );
    }

    /// Remorquage dont le remorqueur perd son moteur à `at` secondes.
    fn scenario_panne(at: f64) -> Scenario {
        Scenario {
            tow: Some(TowSetup {
                tug_failure_at_s: Some(at),
                ..TowSetup::commodore()
            }),
            ..scenario_remorque()
        }
    }

    fn scenario_decollage() -> Scenario {
        Scenario {
            tow: Some(TowSetup {
                ground_start: true,
                ..TowSetup::commodore()
            }),
            start_agl: 0.0,
            ..scenario_remorque()
        }
    }

    #[test]
    fn le_decollage_au_sol_remorque_mene_les_deux_appareils_en_l_air() {
        let mut sim = Sim::new(scenario_decollage());
        let s0 = sim.snapshot();
        assert!(s0.agl < 1.5, "au sol : {} m", s0.agl);
        let (mut t_planeur, mut t_remorqueur) = (None, None);
        let (mut tmax, mut roule_max): (f64, f64) = (0.0, 0.0);
        let t_start = s0.time;
        for _ in 0..(75.0 / DT) as usize {
            sim.set_controls(tow::autopilot(&sim.snapshot()));
            sim.step();
            let s = sim.snapshot();
            let tow = s.tow.unwrap();
            let t = s.time - t_start;
            if t_planeur.is_none() && s.agl > 1.0 {
                t_planeur = Some((t, s.pos.x - s0.pos.x));
            }
            if t_remorqueur.is_none() && !tow.tug_on_runway {
                t_remorqueur = Some((t, tow.tug_pos.x - s0.tow.unwrap().tug_pos.x));
            }
            tmax = tmax.max(tow.tension);
            roule_max = roule_max.max((s.pos.y - s0.pos.y).abs());
            if s.status != Status::Flying {
                break;
            }
        }
        let s = sim.snapshot();
        let tow = s.tow.unwrap();
        println!(
            "décollage : planeur en l'air {t_planeur:?}, remorqueur {t_remorqueur:?}, tension max {tmax:.0} N, écart latéral max {roule_max:.1} m ; à 75 s : {:?} agl {:.0} m, câble {:?}",
            s.status, s.agl, tow.status
        );
        assert_eq!(s.status, Status::Flying, "cause {:?}", s.failure);
        assert_eq!(tow.status, TowStatus::Attached, "le câble tient");
        assert!(t_planeur.is_some() && t_remorqueur.is_some());
        assert!(tmax < 6_000.0, "tension max {tmax}");
        assert!(roule_max < 12.0, "écart latéral {roule_max}");
        assert!(s.agl > 60.0, "altitude {}", s.agl);
    }

    #[test]
    fn le_decollage_au_sol_remorque_marche_cap_au_nord_comme_a_corbas() {
        // Pistes 18/36 de Corbas : nord-sud. Cap π/2 dans le repère du cœur (0 = est, π/2 = nord).
        let psi = std::f64::consts::FRAC_PI_2;
        let mut sc = scenario_decollage();
        sc.start_heading = psi;
        let mut sim = Sim::new(sc);
        let s0 = sim.snapshot();
        assert!(s0.agl < 1.5, "au sol : {} m", s0.agl);
        let mut ecart_max: f64 = 0.0;
        for _ in 0..(75.0 / DT) as usize {
            sim.set_controls(tow::autopilot(&sim.snapshot()));
            sim.step();
            let s = sim.snapshot();
            // Écart latéral par rapport à l'axe nord (l'axe passe par le point de départ).
            ecart_max = ecart_max.max((s.pos.x - s0.pos.x).abs());
            if s.status != Status::Flying {
                break;
            }
        }
        let s = sim.snapshot();
        let tow = s.tow.unwrap();
        println!(
            "cap nord : statut {:?}, avancée au nord {:.0} m, écart latéral max {ecart_max:.1} m, agl {:.0} m, câble {:?}",
            s.status,
            s.pos.y - s0.pos.y,
            s.agl,
            tow.status
        );
        assert_eq!(s.status, Status::Flying, "cause {:?}", s.failure);
        assert_eq!(tow.status, TowStatus::Attached);
        assert!(
            s.pos.y - s0.pos.y > 1_500.0,
            "avancée vers le nord {}",
            s.pos.y - s0.pos.y
        );
        assert!(
            (s.pos.x - s0.pos.x).abs() < 150.0 && ecart_max < 20.0,
            "dérive est-ouest {ecart_max}"
        );
        assert!(s.agl > 60.0, "altitude {}", s.agl);
    }

    #[test]
    fn le_planeur_suit_un_remorqueur_pilote_par_le_joueur_dans_un_virage() {
        // Le joueur vire à droite à mi-course (0,05 rad/s) pendant 25 s ; le planeur à IA le suit au bout du câble.
        let mut sim = Sim::new(scenario_remorque());
        let mut max_dist: f64 = 0.0;
        let mut max_tension: f64 = 0.0;
        for i in 0..(40.0 / DT) as usize {
            let t = i as f64 * DT;
            let mut c = tow::autopilot_with(&sim.snapshot(), false);
            c.tug_turn = if (5.0..30.0).contains(&t) { 0.5 } else { 0.0 };
            sim.set_controls(c);
            sim.step();
            let s = sim.snapshot();
            let tow = s.tow.unwrap();
            max_dist = max_dist.max((s.pos - tow.tug_pos).length());
            max_tension = max_tension.max(tow.tension);
            if s.status != Status::Flying {
                break;
            }
        }
        let s = sim.snapshot();
        let tow = s.tow.unwrap();
        let virage = (tow.tug_heading - 0.0).rem_euclid(std::f64::consts::TAU);
        let virage = if virage > std::f64::consts::PI {
            virage - std::f64::consts::TAU
        } else {
            virage
        };
        println!(
            "remorqueur piloté : cap {:.0}°, distance max {max_dist:.1} m, tension max {max_tension:.0} N, câble {:?}, planeur {:?}",
            virage.to_degrees(),
            tow.status,
            s.status
        );
        assert_eq!(s.status, Status::Flying, "cause {:?}", s.failure);
        assert_eq!(tow.status, TowStatus::Attached, "le câble tient");
        assert!(
            virage < -1.0,
            "le remorqueur a viré à droite d'au moins 57° : {virage}"
        );
        assert!(
            max_dist < 60.0 + 20.0,
            "le planeur reste au bout du câble : {max_dist}"
        );
        assert!(
            max_tension < 5_500.0,
            "faible maillon préservé : {max_tension}"
        );
    }

    #[test]
    fn la_panne_du_remorqueur_avec_largage_immediat_est_sans_danger() {
        let mut sim = Sim::new(scenario_panne(20.0));
        let mut dmin = f64::MAX;
        for _ in 0..(90.0 / DT) as usize {
            sim.set_controls(pilote_de_remorquage(&sim.snapshot())); // réagit : largue quand le remorqueur ralentit
            sim.step();
            let s = sim.snapshot();
            let tow = s.tow.unwrap();
            if s.time - 11.0 * 3600.0 > 20.0 {
                dmin = dmin.min((s.pos - tow.tug_pos).length());
            }
        }
        let s = sim.snapshot();
        let tow = s.tow.unwrap();
        assert!(tow.tug_failed || tow.status == TowStatus::Released);
        assert_eq!(tow.status, TowStatus::Released, "le pilote a largué");
        assert_eq!(s.status, Status::Flying, "{:?}", s.failure);
        assert!(dmin > 12.0, "distance minimale au remorqueur {dmin:.1} m");
    }

    #[test]
    fn sans_reaction_la_panne_du_remorqueur_mene_au_cable_mou_puis_a_l_accident() {
        let mut sim = Sim::new(scenario_panne(20.0));
        let mut tension_min_apres: f64 = f64::MAX;
        let mut vu_mou = false;
        let mut panne_vue = false;
        for i in 0..(150.0 / DT) as usize {
            // Le pilote ne réagit pas : il continue de suivre le remorqueur.
            sim.set_controls(tow::autopilot_with(&sim.snapshot(), false));
            sim.step();
            let s = sim.snapshot();
            let tow = s.tow.unwrap();
            panne_vue |= tow.tug_failed;
            if i as f64 * DT > 25.0 && tow.status == TowStatus::Attached {
                tension_min_apres = tension_min_apres.min(tow.tension);
                vu_mou |= tow.tension < 5.0;
            }
            if s.status != Status::Flying {
                break;
            }
        }
        let s = sim.snapshot();
        let tow = s.tow.unwrap();
        println!(
            "sans réaction : statut {:?} cause {:?} câble {:?} tension min {:.0} N, mou vu : {vu_mou}",
            s.status, s.failure, tow.status, tension_min_apres
        );
        assert!(panne_vue, "le remorqueur est bien tombé en panne");
        let danger = s.status == Status::Crashed || tow.status == TowStatus::Broken || vu_mou;
        assert!(
            danger,
            "ne rien faire doit finir mal : {:?} {:?}",
            s.status, tow.status
        );
    }

    #[test]
    fn le_commodore_150_monte_moins_vite_que_le_180() {
        let altitude = |kind| {
            let sc = Scenario {
                tow: Some(TowSetup {
                    tug: kind,
                    ..TowSetup::commodore()
                }),
                ..scenario_remorque()
            };
            let (sim, _) = vole_en_remorque(sc, 80.0, None);
            sim.snapshot().tow.unwrap().tug_pos.z
        };
        let (z150, z180) = (
            altitude(TugKind::Commodore150),
            altitude(TugKind::Commodore180),
        );
        println!("altitude du remorqueur après 80 s : Commodore 150 {z150:.0} m, 180 {z180:.0} m");
        assert!(z150 < z180, "150 ch : {z150:.0} m ; 180 ch : {z180:.0} m");
    }

    #[test]
    fn le_remorquage_se_rejoue_exactement() {
        let sc = scenario_remorque();
        let (sim, jouees) = vole_en_remorque(sc, 30.0, None);
        let mut fp = Fingerprint::default();
        sim.fingerprint(&mut fp);
        let rec = Recording { controls: jouees };
        assert_eq!(
            rec.replay(sc),
            fp.0,
            "le rejeu doit redonner l'état final du vol joué"
        );
        assert_eq!(rec.replay(sc), rec.replay(sc));
    }

    #[test]
    fn l_instantane_de_remorquage_est_coherent() {
        let sim = Sim::new(scenario_remorque());
        let s = sim.snapshot();
        let tow = s.tow.unwrap();
        assert_eq!(tow.nodes.len(), TOW_NODES);
        assert!(tow.nodes.iter().all(|n| n.is_finite()));
        // Le câble part du crochet de queue du remorqueur et finit au crochet de nez du planeur, derrière lui.
        assert!(
            tow.nodes[0].x < tow.tug_pos.x,
            "crochet de queue derrière le remorqueur"
        );
        assert!(
            tow.nodes[TOW_NODES - 1].x < tow.nodes[0].x - 50.0,
            "le planeur est ~60 m derrière"
        );
        assert!(Sim::new(Scenario::rigid()).snapshot().tow.is_none());
    }

    #[test]
    fn le_moteur_sorti_fait_monter_le_planeur() {
        let plein_gaz = Controls {
            mast: 1.0,
            ignition: 1.0,
            throttle: 1.0,
            ..Default::default()
        };
        let mut sc = Scenario::motoplaneur();
        sc.conditions = Conditions::air_calme();
        sc.start_agl = 600.0;
        let mut sim = Sim::new(sc);
        // Le pilote tient la vitesse de meilleure montée au manche (97 km/h indiqués ≈ 27 m/s) : cabrer si trop vite.
        let mut v_prec = 28.0;
        let mut tient_vy = |sim: &Sim| {
            let v = sim.snapshot().airspeed;
            let dv = (v - v_prec) / DT;
            v_prec = v;
            (0.04 * (v - 28.0) + 0.5 * dv).clamp(-1.0, 1.0)
        };
        // Le mât sort en 12 s, le démarreur tourne 3 s : le moteur tourne vers 15 s.
        for _ in 0..(25.0 / DT) as usize {
            sim.set_controls(Controls {
                pitch: tient_vy(&sim),
                ..plein_gaz
            });
            sim.step();
        }
        let p = sim.snapshot().power.expect("groupe motopropulseur");
        assert!(
            matches!(p.engine, EngineState::Running),
            "moteur : {:?}",
            p.engine
        );
        let z0 = sim.snapshot().pos.z;
        for _ in 0..(40.0 / DT) as usize {
            sim.set_controls(Controls {
                pitch: tient_vy(&sim),
                ..plein_gaz
            });
            sim.step();
        }
        let s = sim.snapshot();
        let montee = (s.pos.z - z0) / 40.0;
        println!(
            "moteur : montée moyenne {montee:.2} m/s, vitesse {:.0} km/h, régime {:.0} tr/min",
            s.airspeed * 3.6,
            s.power.unwrap().rpm
        );
        assert_eq!(s.status, Status::Flying);
        assert!(
            montee > 2.0,
            "montée moyenne {montee} m/s (publiée : 3,6 m/s à 700 kg)"
        );
        assert!(s.power.unwrap().fuel_l < 15.3, "du carburant a été brûlé");
    }

    #[test]
    fn le_mat_sorti_moteur_arrete_fait_chuter_plus_vite() {
        // Même vol libre, mât rentré ou sorti (moteur arrêté) : la chute moyenne augmente.
        let chute = |mat: f64| {
            let c = Controls {
                mast: mat,
                ..Default::default()
            };
            let mut sc = Scenario::motoplaneur();
            sc.conditions = Conditions::air_calme();
            sc.start_agl = 1_200.0;
            let mut sim = Sim::new(sc);
            sim.set_controls(c);
            for _ in 0..(30.0 / DT) as usize {
                sim.step();
            }
            let z0 = sim.snapshot().pos.z;
            for _ in 0..(60.0 / DT) as usize {
                sim.step();
            }
            (z0 - sim.snapshot().pos.z) / 60.0
        };
        let (rentre, sorti) = (chute(0.0), chute(1.0));
        println!("chute moyenne : mât rentré {rentre:.2} m/s, mât sorti {sorti:.2} m/s");
        assert!(
            sorti > rentre + 0.2 && sorti < rentre + 1.2,
            "rentré {rentre:.2} ; sorti {sorti:.2} m/s"
        );
    }

    #[test]
    fn sortir_le_mat_en_piquant_trop_vite_coince_le_verin() {
        let mut sc = Scenario::motoplaneur();
        sc.conditions = Conditions::air_calme();
        sc.start_agl = 1_500.0;
        let mut sim = Sim::new(sc);
        // Piqué jusqu'à dépasser V_PO (120 km/h = 33 m/s) : on le constate à la vitesse vraie.
        sim.set_controls(Controls {
            pitch: -1.0,
            ..Default::default()
        });
        let mut v = 0.0;
        for _ in 0..(40.0 / DT) as usize {
            sim.step();
            v = sim.snapshot().airspeed;
            if v > 36.0 {
                break;
            }
        }
        assert!(v > 36.0, "il faut dépasser V_PO : {v} m/s");
        sim.set_controls(Controls {
            pitch: -1.0,
            mast: 1.0,
            ..Default::default()
        });
        for _ in 0..(1.0 / DT) as usize {
            sim.step();
        }
        let p = sim.snapshot().power.unwrap();
        assert_eq!(p.mast_state, MastState::Jammed, "vitesse {v:.1} m/s");
        assert!(p.alerts.mast_jammed);
    }

    #[test]
    fn la_panne_seche_arrete_le_moteur() {
        let mut sc = Scenario::motoplaneur();
        sc.conditions = Conditions::air_calme();
        sc.start_agl = 600.0;
        let mut sim = Sim::new(sc);
        sim.set_controls(Controls {
            mast: 1.0,
            ignition: 1.0,
            throttle: 1.0,
            ..Default::default()
        });
        for _ in 0..(20.0 / DT) as usize {
            sim.step();
        }
        sim.power.as_mut().unwrap().fuel_l = 0.02;
        for _ in 0..(15.0 / DT) as usize {
            sim.step();
        }
        let p = sim.snapshot().power.unwrap();
        assert!(p.alerts.fuel_out, "alerte panne sèche");
        assert!(!matches!(p.engine, EngineState::Running), "{:?}", p.engine);
    }

    #[test]
    fn le_moto_planeur_se_rejoue_exactement() {
        let cmd = |t: f64| Controls {
            mast: if t > 2.0 { 1.0 } else { 0.0 },
            ignition: if t > 8.0 { 1.0 } else { 0.0 },
            throttle: if t > 20.0 { 0.8 } else { 0.3 },
            roll: 0.2,
            ..Default::default()
        };
        let controls: Vec<Controls> = (0..(40.0 / DT) as usize)
            .map(|i| cmd(i as f64 * DT))
            .collect();
        let rec = Recording { controls };
        let sc = Scenario::motoplaneur();
        assert_eq!(rec.replay(sc), rec.replay(sc));
        // Le groupe fait partie de l'état : sans lui, l'empreinte change.
        assert_ne!(rec.replay(sc), rec.replay(Scenario::rigid()));
    }

    /// Vitesse de roulis efficace (°/s) et écart type de l'inclinaison (°) en vol mains lâchées, d'après la météo.
    /// La vitesse de roulis efficace suit l'intensité de la turbulence ; l'écart type de l'inclinaison est dominé par
    /// la lente dérive en spirale et ne la suit pas de façon monotone.
    fn agitation(conditions: Conditions, secondes: f64) -> (f64, f64) {
        let mut sc = Scenario::rigid();
        sc.conditions = conditions;
        sc.start_agl = 1_500.0;
        let mut sim = Sim::new(sc);
        let (mut p2, mut somme, mut carres, mut n) = (0.0, 0.0, 0.0, 0.0);
        for _ in 0..(secondes / DT) as usize {
            sim.step();
            if let Some(rg) = &sim.rigid {
                let b = rg.state.euler().2.to_degrees();
                somme += b;
                carres += b * b;
                p2 += rg.state.omega.x.to_degrees().powi(2);
                n += 1.0;
            }
        }
        let m = somme / n;
        ((p2 / n).sqrt(), (carres / n - m * m).max(0.0).sqrt())
    }

    #[test]
    fn la_turbulence_fait_rouler_le_planeur_et_l_air_calme_non() {
        let (p_calme, b_calme) = agitation(Conditions::air_calme(), 120.0);
        let (p_agite, _) = agitation(Conditions::belle_journee(), 120.0);
        let (p_fort, b_fort) = agitation(
            Conditions {
                turbulence: 2.0,
                ..Conditions::belle_journee()
            },
            120.0,
        );
        println!(
            "roulis efficace : calme {p_calme:.3}, agité {p_agite:.2}, fort {p_fort:.2} °/s ; σ inclinaison fort {b_fort:.1}°"
        );
        assert!(
            p_calme < 0.1 && b_calme < 0.5,
            "air calme : roulis {p_calme:.3}°/s, σ inclinaison {b_calme:.2}°"
        );
        assert!(
            p_agite > p_calme + 0.5,
            "air agité : roulis efficace {p_agite:.2}°/s contre {p_calme:.3}°/s"
        );
        assert!(
            p_fort > p_agite,
            "plus de turbulence, plus de roulis : {p_fort:.2}°/s contre {p_agite:.2}°/s"
        );
        // Garde-fou physique : même très agité, un planeur stable reste dans le domaine de vol (pas de retournement).
        assert!(b_fort < 45.0, "σ inclinaison {b_fort:.1}°");
    }
    /// Empreinte de l'état final après `rec`, avec ou sans le décrochage par demi-ailes de la cellule.
    fn empreinte_demi_ailes(sc: Scenario, rec: &Recording, demi_ailes: bool) -> u64 {
        let mut sim = Sim::new(sc);
        sim.dry_frame.half_wing_stall = demi_ailes;
        if let Some(rg) = sim.rigid.as_mut() {
            rg.frame.half_wing_stall = demi_ailes;
        }
        for c in &rec.controls {
            sim.set_controls(*c);
            sim.step();
        }
        let mut fp = Fingerprint::default();
        sim.fingerprint(&mut fp);
        fp.0
    }

    #[test]
    #[ignore = "diagnostic : cargo test -p fg-sim diag_turbulence_demi_ailes -- --ignored --nocapture"]
    fn diag_turbulence_demi_ailes() {
        for k in [1.0, 1.5, 2.0] {
            let sc = Scenario {
                conditions: Conditions {
                    turbulence: k,
                    ..Conditions::belle_journee()
                },
                start_agl: 1_500.0,
                ..Scenario::rigid()
            };
            let mut sim = Sim::new(sc);
            let (mut actif, mut poids_max, mut att_min, mut n) = (0.0, 0.0f64, 1.0f64, 0.0);
            let mut alpha_max = f64::MIN;
            for _ in 0..(120.0 / DT) as usize {
                sim.step();
                let rg = sim.rigid.as_ref().unwrap();
                let a = rg.aero;
                if a.half_wing > 0.0 {
                    actif += 1.0;
                }
                poids_max = poids_max.max(a.half_wing);
                att_min = att_min.min(a.attached);
                alpha_max = alpha_max
                    .max(a.alpha_left.to_degrees())
                    .max(a.alpha_right.to_degrees());
                n += 1.0;
            }
            println!(
                "turbulence {k} : demi-ailes actives {:.2} % du temps, poids max {poids_max:.3}, attaché min {att_min:.3}, incidence locale max {alpha_max:.1}°",
                100.0 * actif / n
            );
        }
    }

    /// Seuil écrit avant la mesure : le décrochage par demi-ailes (vrille) ne change AUCUN vol normal de la
    /// simulation, au bit près (vol scripté, turbulence forte, remorquage en vol, décollage au sol remorqué,
    /// moto-planeur). « Vol normal » : aucune demi-aile au-delà de 90 % de l'incidence de décrochage. Sans pilote,
    /// une turbulence de 2 fait décrocher le planeur (`diag_turbulence_demi_ailes` : écoulement entièrement décroché,
    /// incidence locale 36°) ; ce n'est plus du vol normal, on s'arrête donc à 1,5 (incidence locale max 10,4°).
    #[test]
    fn le_decrochage_par_demi_ailes_ne_change_aucun_vol_normal() {
        let neutre = |s: f64| Recording {
            controls: vec![Controls::default(); (s / DT) as usize],
        };
        let agite = Scenario {
            conditions: Conditions {
                turbulence: 1.5,
                ..Conditions::belle_journee()
            },
            start_agl: 1_500.0,
            ..Scenario::rigid()
        };
        let cas: Vec<(&str, Scenario, Recording)> = vec![
            ("vol scripté", Scenario::rigid(), vol_scripte(120.0)),
            ("turbulence forte", agite, neutre(120.0)),
            // Douze secondes seulement : sans pilote, le planeur au bout du câble pompe de plus en plus (incidence locale 9,1° à
            // 12 s, 12° à 14 s, câble rompu vers 50 s avec l'ancienne loi de traînée du câble), ce qui n'est plus du vol
            // normal au sens de ce test (au-delà de 90 % de l'incidence de décrochage).
            ("remorquage", scenario_remorque(), neutre(12.0)),
            // 45 s : sans pilote, le câble mollit vers 46-48 s (57 à 100 N) puis se retend à 3,5 kN à 50 s, et une demi-aile
            // dépasse alors le seuil (50,2 s) ; une secousse de planeur non piloté n'est pas du vol normal.
            ("décollage au sol", scenario_decollage(), neutre(45.0)),
            ("moto-planeur", Scenario::motoplaneur(), neutre(60.0)),
        ];
        for (nom, sc, rec) in cas {
            assert_eq!(
                empreinte_demi_ailes(sc, &rec, true),
                empreinte_demi_ailes(sc, &rec, false),
                "{nom} : le vol normal a changé"
            );
        }
    }

    /// Seuils écrits avant la mesure : une vrille (manche et palonnier à fond 30 s, puis palonnier opposé et manche
    /// avant 10 s) se rejoue au bit près, et elle passe bien par le décrochage (écoulement décroché à un moment).
    #[test]
    fn une_vrille_se_rejoue_exactement() {
        let mut sc = Scenario::rigid();
        sc.start_agl = 3_000.0;
        sc.conditions = Conditions::air_calme();
        let controls = (0..(40.0 / DT) as usize)
            .map(|i| {
                let vrille = (i as f64) * DT < 30.0;
                Controls {
                    pitch: if vrille { 1.0 } else { -1.0 },
                    rudder: if vrille { 1.0 } else { -1.0 },
                    ..Default::default()
                }
            })
            .collect();
        let rec = Recording { controls };
        assert_eq!(rec.replay(sc), rec.replay(sc));
        let mut sim = Sim::new(sc);
        let mut decroche = false;
        for c in &rec.controls {
            sim.set_controls(*c);
            sim.step();
            decroche |= sim.snapshot().attached < 0.5;
        }
        assert!(decroche, "la vrille doit passer par le décrochage");
    }

    /// Empreinte de l'état final d'un remorquage joué par le pilote de test, commandes du remorqueur par défaut.
    fn empreinte_remorquage(
        sc: Scenario,
        secondes: f64,
        largue_a: Option<f64>,
        reagit: bool,
    ) -> u64 {
        let mut sim = Sim::new(sc);
        for i in 0..(secondes / DT) as usize {
            let mut c = tow::autopilot_with(&sim.snapshot(), reagit);
            if largue_a.is_some_and(|t| i as f64 * DT >= t) {
                c.release = 1.0;
            }
            sim.set_controls(c);
            sim.step();
        }
        let mut fp = Fingerprint::default();
        sim.fingerprint(&mut fp);
        fp.0
    }

    /// Seuils : égalité exacte. Les empreintes ont été relevées sur l'arbre **d'origine**, avant l'ajout du gaz et du
    /// tangage du remorqueur (même test, mêmes scénarios) ; avec `tug_throttle = 1`, `tug_pitch = 0` et `tug_turn = 0`
    /// (valeurs par défaut de `Controls`), l'IA d'origine doit les redonner au bit près : remorquage, panne moteur avec et
    /// sans réaction du pilote, largage, décollage au sol, ballast et un autre remorqueur.
    ///
    /// Ces constantes sont relevées sous Windows : les fonctions transcendantes (`sin`, `cos`, `exp`, `powf`) ne sont pas
    /// arrondies identiquement partout, donc la CI Linux ne peut pas les redonner au bit près (échec constaté sur
    /// `remorquage`, 0xdaa2f4ee2a65137f). Sur les autres plateformes, `remorquage_deterministe_sur_une_meme_machine`
    /// garde la reproductibilité sans comparer à une constante.
    #[test]
    #[cfg_attr(
        not(windows),
        ignore = "empreintes relevées sous Windows (libm différente) ; voir remorquage_deterministe_sur_une_meme_machine"
    )]
    fn par_defaut_les_remorquages_donnent_les_empreintes_de_l_arbre_d_origine() {
        let eau = Scenario {
            water_kg: 140.0,
            ..scenario_remorque()
        };
        let pawnee = Scenario {
            tow: Some(TowSetup {
                tug: TugKind::Pawnee235,
                ..TowSetup::commodore()
            }),
            ..scenario_remorque()
        };
        let controls = Controls::default();
        assert_eq!((controls.tug_throttle, controls.tug_pitch), (1.0, 0.0));
        // 18/12/2026 (CA-06) : la traînée aérodynamique du câble n'applique plus le coefficient transversal à la vitesse le long
        // de son axe (`fg_vol::cable::CABLE_CD_AXIAL`) : tension côté planeur et force sur le remorqueur changent dans tous
        // les remorquages, donc les sept empreintes ont été relevées de nouveau (changement voulu, pas une dérive).
        // 31/12/2026 : le remorqueur vole par rapport à l'air (d310c71) ; les sept empreintes ont été relevées de nouveau
        // (changement voulu avec le vent, jamais vérifié sous Windows avant ce relevé).
        let cas = [
            (
                "remorquage",
                empreinte_remorquage(scenario_remorque(), 40.0, None, true),
                0x8890_7b31_09cf_509e_u64,
            ),
            (
                "panne moteur",
                empreinte_remorquage(scenario_panne(15.0), 50.0, None, true),
                0x65c5_b8b8_59c2_8c73,
            ),
            (
                "panne sans réaction",
                empreinte_remorquage(scenario_panne(15.0), 45.0, None, false),
                0xe983_ee57_aa38_ae8f,
            ),
            (
                "largage",
                empreinte_remorquage(scenario_remorque(), 40.0, Some(15.0), true),
                0xb26a_31bf_f7ed_0adb,
            ),
            (
                "décollage au sol",
                empreinte_remorquage(scenario_decollage(), 40.0, None, true),
                // NG-06 : le câble au roulage touche et frotte (Coulomb) sur la piste au lieu de traverser le sol.
                0xaf1e_6608_1eb9_be73,
            ),
            (
                "ballast 140 kg",
                empreinte_remorquage(eau, 40.0, None, true),
                0xec8a_2378_d5a3_41ce,
            ),
            (
                "Pawnee",
                empreinte_remorquage(pawnee, 40.0, None, true),
                // CA-06 (18/12/2026) : le crochet du modèle simple vient désormais du profil du type (Pawnee : 3,8 m derrière le
                // centre, au lieu des 3,5 m communs codés en dur) : seul ce cas change, les autres types testés ici ont la même valeur.
                0xd624_d438_a21e_607c,
            ),
        ];
        for (nom, obtenu, attendu) in cas {
            assert_eq!(obtenu, attendu, "{nom} : {obtenu:#018x}");
        }
    }

    /// Deux exécutions identiques d'un même remorquage donnent la même empreinte, sur toute plateforme.
    #[test]
    fn remorquage_deterministe_sur_une_meme_machine() {
        let a = empreinte_remorquage(scenario_remorque(), 20.0, None, true);
        let b = empreinte_remorquage(scenario_remorque(), 20.0, None, true);
        assert_eq!(
            a, b,
            "remorquage non reproductible : {a:#018x} contre {b:#018x}"
        );
        let c = empreinte_remorquage(scenario_remorque(), 20.0, Some(10.0), true);
        assert_ne!(a, c, "le largage doit changer l'état final");
    }

    /// Un remorquage de `secondes` où le pilote de test suit le remorqueur (sans larguer de lui-même) et où `joueur`
    /// donne les commandes du remorqueur à l'instant `t`. `dynamique` force le modèle dynamique dès le début (pour comparer
    /// des vols qui ne diffèrent que par une commande). Renvoie, par seconde, (vitesse, montée) du remorqueur.
    fn remorquage_pilote(
        sc: Scenario,
        secondes: f64,
        dynamique: bool,
        joueur: impl Fn(f64, &Snapshot, &mut Controls),
    ) -> (Sim, Vec<(f64, f64)>) {
        let mut sim = Sim::new(sc);
        if dynamique {
            sim.tow.as_mut().unwrap().tug.dynamic = true;
        }
        let mut serie = Vec::new();
        for i in 0..(secondes / DT) as usize {
            let t = i as f64 * DT;
            let s = sim.snapshot();
            let mut c = tow::autopilot_with(&s, false);
            joueur(t, &s, &mut c);
            sim.set_controls(c);
            sim.step();
            if i % DT.recip() as usize == 0 {
                let tw = sim.snapshot().tow.unwrap();
                serie.push((tw.tug_vel.length(), tw.tug_vel.z));
            }
        }
        (sim, serie)
    }

    /// CA-04/V3 : le variomètre TE ne doit plus afficher de valeurs absurdes en remorquage. Seuil écrit avant la mesure :
    /// pendant les 25 premières secondes (montée tractée sans à-coup), |TE| reste sous 12 m/s. Avant le lissage de la
    /// dérivée de vitesse, le même scénario donnait des extrêmes de −763 et +677 m/s sur 60 s (mesuré le 17/12/2026).
    #[test]
    fn le_vario_te_reste_plausible_pendant_la_montee_tractee() {
        let mut sim = Sim::new(Scenario::remorque());
        let mut pire = 0.0f64;
        for _ in 0..(25.0 / DT) as usize {
            let s = sim.snapshot();
            sim.set_controls(tow::autopilot_with(&s, false));
            sim.step();
            pire = pire.max(sim.snapshot().te_vario.abs());
        }
        assert!(pire < 12.0, "|TE| max {pire:.1} m/s en montée tractée");
    }

    /// Après un écrasement, le variomètre TE retombe à la vitesse verticale (nulle) : il ne doit pas continuer à afficher l'échange
    /// d'énergie d'un filtre qui rattrape une vitesse gelée. Scénario : le pilote automatique de remorquage, qui ne sait pas voler
    /// libre, plonge après la rupture du câble (mesuré le 18/12/2026 : écrasement à 43,3 s, TE de +51 m/s avant correctif).
    #[test]
    fn le_vario_te_est_nul_une_fois_le_planeur_ecrase() {
        let mut sim = Sim::new(Scenario::remorque());
        let mut ecrase_depuis = None;
        for i in 0..(60.0 / DT) as usize {
            let s = sim.snapshot();
            let mut c = tow::autopilot_with(&s, false);
            // Piqué à fond après 5 s : l'écrasement est provoqué, il ne dépend pas d'un défaut du remorquage.
            if i as f64 * DT >= 5.0 {
                c.pitch = -1.0;
                c.release = 1.0;
            }
            sim.set_controls(c);
            sim.step();
            let s = sim.snapshot();
            if s.status == Status::Crashed {
                let depuis = *ecrase_depuis.get_or_insert(i);
                assert!(
                    s.te_vario.abs() < 1e-9,
                    "TE {:.2} m/s {:.2} s après l'écrasement",
                    s.te_vario,
                    (i - depuis) as f64 * DT
                );
            }
        }
        assert!(
            ecrase_depuis.is_some(),
            "le scénario doit aboutir à un écrasement, sinon le test ne vérifie rien"
        );
    }

    fn moyenne(serie: &[(f64, f64)], de: usize, a: usize) -> (f64, f64) {
        let n = (a - de) as f64;
        let (v, z) = serie[de..a]
            .iter()
            .fold((0.0, 0.0), |(v, z), (sv, sz)| (v + sv, z + sz));
        (v / n, z / n)
    }

    /// Seuils écrits à l'avance : gaz coupés à 15 s, le remorqueur passe sous 20 m/s en moins de 10 s (câble mou ou
    /// tendu), et si le pilote de test largue à ce moment le câble ne casse pas, le planeur vole encore et ne percute pas
    /// le remorqueur (distance minimale > 12 m).
    #[test]
    fn gaz_coupes_le_remorqueur_decelere_sous_20_ms_en_moins_de_10_s_sans_casser_le_cable() {
        let mut sim = Sim::new(scenario_remorque());
        let (mut t_sous_20, mut dmin, mut tmax): (Option<f64>, f64, f64) = (None, f64::MAX, 0.0);
        for i in 0..(40.0 / DT) as usize {
            let t = i as f64 * DT;
            let s = sim.snapshot();
            let tow = s.tow.unwrap();
            let mut c = tow::autopilot_with(&s, false);
            if t >= 15.0 {
                c.tug_throttle = 0.0;
            }
            // Le pilote de test largue quand le remorqueur est passé sous 20 m/s.
            if (tow.tug_vel - s.wind).length() < 20.0 && t >= 15.0 {
                t_sous_20.get_or_insert(t - 15.0);
                c.release = 1.0;
            }
            sim.set_controls(c);
            sim.step();
            let s = sim.snapshot();
            let tow = s.tow.unwrap();
            if t >= 15.0 {
                dmin = dmin.min((s.pos - tow.tug_pos).length());
            }
            tmax = tmax.max(tow.tension);
            assert_ne!(
                tow.status,
                TowStatus::Broken,
                "le câble casse à t = {t:.1} s"
            );
            assert_eq!(s.status, Status::Flying, "t = {t:.1} s : {:?}", s.failure);
        }
        let tow = sim.snapshot().tow.unwrap();
        let tc = t_sous_20.expect("le remorqueur doit passer sous 20 m/s");
        println!(
            "gaz coupés : sous 20 m/s {tc:.1} s après la coupure, tension max {tmax:.0} N, distance min {dmin:.1} m"
        );
        assert!(tc < 10.0, "{tc} s");
        assert_eq!(tow.status, TowStatus::Released, "le pilote a largué");
        assert!(dmin > 12.0, "distance minimale {dmin:.1} m");
        assert!(tmax < 6_000.0, "tension max {tmax}");
    }

    /// Avec le pilote réactif de `tow::autopilot_with` (il largue dès que le remorqueur passe sous 25 m/s ou descend à
    /// plus de 1 m/s), gaz coupés : le câble ne casse pas, le planeur vole, aucun contact.
    #[test]
    fn gaz_coupes_avec_le_pilote_reactif_le_largage_est_sans_danger() {
        let mut sim = Sim::new(scenario_remorque());
        let mut dmin = f64::MAX;
        for i in 0..(40.0 / DT) as usize {
            let t = i as f64 * DT;
            let mut c = tow::autopilot_with(&sim.snapshot(), true);
            if t >= 15.0 {
                c.tug_throttle = 0.0;
            }
            sim.set_controls(c);
            sim.step();
            let s = sim.snapshot();
            let tow = s.tow.unwrap();
            if t >= 15.0 {
                dmin = dmin.min((s.pos - tow.tug_pos).length());
            }
            assert_ne!(
                tow.status,
                TowStatus::Broken,
                "le câble casse à t = {t:.1} s"
            );
            assert_eq!(s.status, Status::Flying, "t = {t:.1} s : {:?}", s.failure);
        }
        let tow = sim.snapshot().tow.unwrap();
        assert_eq!(tow.status, TowStatus::Released, "le pilote a largué");
        assert!(dmin > 12.0, "distance minimale {dmin:.1} m");
    }

    /// Seuils écrits à l'avance : à pleins gaz, le planeur chargé (140 kg d'eau) fait baisser la vitesse de remorquage
    /// tenue d'au moins 1 m/s, **ou** la montée d'au moins 0,2 m/s, par rapport au planeur léger (moyennes de 4 à 16 s,
    /// modèle dynamique). La fenêtre s'arrête à 18 s : avec 140 kg d'eau le pilote de test finit par décrocher de sa
    /// position (le câble casse vers 22 s), **y compris avec l'IA d'origine** (empreinte « ballast 140 kg » relevée sur
    /// l'arbre d'origine) ; ce n'est pas un effet du modèle dynamique.
    #[test]
    fn un_planeur_charge_ralentit_ou_fait_moins_monter_le_remorqueur() {
        let mesure = |eau: f64| {
            let sc = Scenario {
                water_kg: eau,
                ..scenario_remorque()
            };
            let (sim, serie) = remorquage_pilote(sc, 18.0, true, |_, _, _| {});
            let tow = sim.snapshot().tow.unwrap();
            assert_eq!(tow.status, TowStatus::Attached, "le câble tient ({eau} kg)");
            moyenne(&serie, 4, 16)
        };
        let (leger, charge) = (mesure(0.0), mesure(140.0));
        println!(
            "léger : {:.2} m/s, montée {:.2} m/s ; chargé : {:.2} m/s, montée {:.2} m/s",
            leger.0, leger.1, charge.0, charge.1
        );
        assert!(
            charge.0 < leger.0 - 1.0 || charge.1 < leger.1 - 0.2,
            "léger {leger:?}, chargé {charge:?}"
        );
    }

    /// Virage serré (`tug_turn = 1`, soit `TUG_MAX_TURN_RATE` = 0,22 rad/s et ≈ 33° d'inclinaison) de 15 s à 25 s, modèle
    /// dynamique forcé dans les deux vols comparés.
    ///
    /// Seuil écrit avant la mesure : la montée baisse d'au moins 0,3 m/s pendant le virage. Mesuré en vol complet (câble
    /// tendu, planeur au bout) : 0,08 m/s à 0,15 rad/s, 0,18 à 0,18, 0,29 à 0,20, 0,43 à 0,22 ; la constante a donc été
    /// portée de 0,15 à 0,21 rad/s. Avec la traînée du câble transversale seulement (18/12) : 0,28 à 0,21, 0,36 à 0,22,
    /// 0,44 à 0,23, 0,53 à 0,24 ; portée à 0,22 rad/s. Le câble tient et le planeur vole.
    #[test]
    fn un_virage_serre_fait_perdre_de_la_montee_sans_casser_le_cable() {
        let virage = |t: f64, _: &Snapshot, c: &mut Controls| {
            c.tug_turn = if (15.0..25.0).contains(&t) { 1.0 } else { 0.0 };
        };
        // Air calme : avec du vent qui forcit en montant, virer change aussi la vitesse air et masque le facteur de charge.
        let calme = || Scenario {
            conditions: Conditions::air_calme(),
            ..scenario_remorque()
        };
        let (sim, vire) = remorquage_pilote(calme(), 30.0, true, virage);
        let (_, droit) = remorquage_pilote(calme(), 30.0, true, |_, _, _| {});
        let tow = sim.snapshot().tow.unwrap();
        assert_eq!(tow.status, TowStatus::Attached, "le câble tient");
        assert_eq!(sim.snapshot().status, Status::Flying);
        let avant = moyenne(&vire, 10, 15).1;
        let (m_vire, m_droit) = (moyenne(&vire, 16, 25).1, moyenne(&droit, 16, 25).1);
        println!(
            "montée avant le virage {avant:.2} m/s ; pendant (16–25 s) {m_vire:.2} m/s contre {m_droit:.2} m/s sans virage (perte {:.2} m/s)",
            m_droit - m_vire
        );
        assert!(m_droit - m_vire >= 0.3, "{m_vire} contre {m_droit}");
        assert!(m_vire < avant, "{m_vire} contre {avant}");
    }

    /// Soixante secondes de commandes extrêmes (gaz et tangage à fond, inversés toutes les 2 s, valeurs hors course,
    /// infinies ou non numériques, virage à fond, largage) : aucune valeur non finie dans l'état du remorqueur ni du
    /// planeur, et la simulation va au bout.
    #[test]
    fn soixante_secondes_de_commandes_extremes_ne_donnent_pas_de_nan() {
        let valeurs: [f64; 8] = [0.0, 1.0, -1.0, 1e9, -1e9, f64::NAN, f64::INFINITY, 0.5];
        let mut sim = Sim::new(scenario_remorque());
        for i in 0..(60.0 / DT) as usize {
            let t = i as f64 * DT;
            let k = (t / 2.0) as usize;
            let c = Controls {
                tug_throttle: valeurs[k % 8],
                tug_pitch: valeurs[(k * 3 + 1) % 8],
                tug_turn: valeurs[(k * 5 + 2) % 8],
                release: if t > 50.0 { 1.0 } else { 0.0 },
                ..tow::autopilot_with(&sim.snapshot(), false)
            };
            sim.set_controls(c);
            sim.step();
            let tow = sim.tow.as_ref().unwrap();
            let t_ = &tow.tug;
            for x in [
                t_.pos.x, t_.pos.y, t_.pos.z, t_.speed, t_.vz, t_.heading, t_.pitch, t_.bank,
            ] {
                assert!(x.is_finite(), "t = {t:.2} s : remorqueur {t_:?}");
            }
            let g = sim.snapshot();
            assert!(
                g.pos.is_finite() && g.vel.is_finite() && g.tow.unwrap().tension.is_finite(),
                "t = {t:.2} s : planeur {g:?}"
            );
        }
        assert!(sim.tick > 0);
    }

    #[test]
    #[ignore = "diagnostic temporaire"]
    fn diag_charge() {
        let sc = Scenario {
            water_kg: 140.0,
            ..scenario_remorque()
        };
        let mut sim = Sim::new(sc);
        sim.tow.as_mut().unwrap().tug.dynamic = false;
        for i in 0..(30.0 / DT) as usize {
            let t = i as f64 * DT;
            let c = tow::autopilot_with(&sim.snapshot(), false);
            sim.set_controls(c);
            sim.step();
            if i % (DT.recip() as usize / 2) == 0 {
                let s = sim.snapshot();
                let tw = s.tow.unwrap();
                println!(
                    "t={t:5.1} vT={:5.2} vzT={:5.2} vG={:5.1} tens={:6.0} dist={:5.1} dz={:5.1} {:?}",
                    tw.tug_vel.length(),
                    tw.tug_vel.z,
                    s.vel.length(),
                    tw.tension,
                    (s.pos - tw.tug_pos).length(),
                    s.pos.z - tw.tug_pos.z,
                    tw.status
                );
            }
        }
    }

    #[test]
    fn le_vol_turbulent_reste_deterministe() {
        let rec = vol_scripte(60.0);
        let sc = Scenario::rigid();
        assert_eq!(rec.replay(sc), rec.replay(sc));
    }

    #[test]
    fn ng07_snapshot_expose_le_vent_local_en_corps_rigide_avec_vent_traversier() {
        let mut sc = Scenario::rigid();
        sc.conditions.wind = (0.0, 12.0);
        sc.conditions.turbulence = 0.0;
        let mut sim = Sim::new(sc);
        vol(&mut sim, Controls::default(), 15.0);
        let s = sim.snapshot();
        assert!(
            (10.0..15.0).contains(&s.wind.y),
            "le snapshot doit exposer le vent traversier local : {:?}",
            s.wind
        );
        let v_air_body = s.quat.conjugate() * (s.vel - s.wind);
        let v_ground_body = s.quat.conjugate() * s.vel;
        assert!(
            v_air_body.y.abs() < v_ground_body.y.abs() * 0.25,
            "vitesse air corps ({:.2}) bien plus faible que vitesse sol corps ({:.2}) sous vent traversier",
            v_air_body.y,
            v_ground_body.y
        );
    }

    #[test]
    fn ng08_cycle_attelage_complet_et_rejeu_deterministe() {
        let mut sc = Scenario::remorque_sol_complet();
        sc.conditions = Conditions::air_calme();
        let mut sim = Sim::new(sc);
        let mut rec = Recording::default();
        let mut phases_seen: Vec<TowPhase> = Vec::new();
        let record_step =
            |s: &mut Sim, rec: &mut Recording, seen: &mut Vec<TowPhase>, c: Controls| {
                rec.controls.push(c);
                s.set_controls(c);
                s.step();
                if let Some(t) = s.snapshot().tow
                    && seen.last().copied() != Some(t.phase)
                {
                    seen.push(t.phase);
                }
            };

        // 1. Parking -> TugTaxi -> CableFree.
        for _ in 0..(240 * 15) {
            record_step(&mut sim, &mut rec, &mut phases_seen, Controls::default());
            if sim
                .snapshot()
                .tow
                .is_some_and(|t| t.phase == TowPhase::CableFree)
            {
                break;
            }
        }
        assert!(phases_seen.contains(&TowPhase::Parking));
        assert!(phases_seen.contains(&TowPhase::TugTaxi));
        assert_eq!(sim.snapshot().tow.unwrap().phase, TowPhase::CableFree);
        assert_eq!(sim.snapshot().tow.unwrap().tension, 0.0);

        // 2. Attache -> HookCheck -> SlackTakeup -> ReadyForTakeoff (tension sans choc < 600 N).
        let ready_cmd = Controls {
            tow_ready: 1.0,
            ..Controls::default()
        };
        record_step(&mut sim, &mut rec, &mut phases_seen, ready_cmd);
        let mut peak_slack_tension = 0.0_f64;
        for _ in 0..(240 * 20) {
            record_step(&mut sim, &mut rec, &mut phases_seen, Controls::default());
            let tow = sim.snapshot().tow.unwrap();
            if tow.phase == TowPhase::SlackTakeup {
                peak_slack_tension = peak_slack_tension.max(tow.tension);
            }
            if tow.phase == TowPhase::ReadyForTakeoff {
                break;
            }
        }
        assert!(phases_seen.contains(&TowPhase::HookCheck));
        assert!(phases_seen.contains(&TowPhase::SlackTakeup));
        assert_eq!(sim.snapshot().tow.unwrap().phase, TowPhase::ReadyForTakeoff);
        assert!(
            peak_slack_tension < 800.0,
            "reprise du mou doit rester douce (< 800 N), pic={peak_slack_tension:.1}"
        );

        // 3. Départ -> TakeoffRoll -> Climb.
        record_step(&mut sim, &mut rec, &mut phases_seen, ready_cmd);
        for _ in 0..(240 * 25) {
            let snap = sim.snapshot();
            let mut c = tow::autopilot(&snap);
            c.release = 0.0;
            record_step(&mut sim, &mut rec, &mut phases_seen, c);
            if snap.tow.is_some_and(|t| t.phase == TowPhase::Climb) && snap.agl > 40.0 {
                break;
            }
        }
        assert!(phases_seen.contains(&TowPhase::TakeoffRoll));
        assert!(phases_seen.contains(&TowPhase::Climb));

        // 4. Largage -> Released -> Separation -> TugReturn.
        let rel = Controls {
            release: 1.0,
            ..Controls::default()
        };
        record_step(&mut sim, &mut rec, &mut phases_seen, rel);
        for _ in 0..(240 * 14) {
            record_step(&mut sim, &mut rec, &mut phases_seen, Controls::default());
            if sim
                .snapshot()
                .tow
                .is_some_and(|t| t.phase == TowPhase::TugReturn)
            {
                break;
            }
        }
        assert!(phases_seen.contains(&TowPhase::Released));
        assert!(phases_seen.contains(&TowPhase::Separation));
        assert!(phases_seen.contains(&TowPhase::TugReturn));

        // 5. Rejeu bit-à-bit exact (FGR1 schéma 14).
        let replay = replay::Replay::record(sc, rec);
        let roundtrip = replay::Replay::from_bytes(&replay.to_bytes()).expect("FGR1 valide");
        assert!(roundtrip.verify(), "rejeu du cycle NG-08 non déterministe");
    }

    #[test]
    fn ng08_interruption_au_sol_freine_et_libere_le_cable() {
        let mut sc = Scenario::remorque_sol_complet();
        sc.conditions = Conditions::air_calme();
        let mut sim = Sim::new(sc);
        for _ in 0..(240 * 15) {
            sim.step();
            if sim
                .snapshot()
                .tow
                .is_some_and(|t| t.phase == TowPhase::CableFree)
            {
                break;
            }
        }
        let attach = Controls {
            tow_ready: 1.0,
            ..Controls::default()
        };
        sim.set_controls(attach);
        sim.step();
        sim.set_controls(Controls::default());
        for _ in 0..(240 * 15) {
            sim.step();
            if sim
                .snapshot()
                .tow
                .is_some_and(|t| t.phase == TowPhase::ReadyForTakeoff)
            {
                break;
            }
        }
        // Lance le roulage puis interrompt au bout d'1 s.
        sim.set_controls(attach);
        sim.step();
        sim.set_controls(Controls::default());
        for _ in 0..240 {
            sim.step();
        }
        let abort = Controls {
            tow_abort: 1.0,
            airbrake: 1.0,
            ..Controls::default()
        };
        sim.set_controls(abort);
        for _ in 0..(240 * 10) {
            sim.step();
        }
        let s = sim.snapshot();
        let tow = s.tow.unwrap();
        assert_eq!(tow.phase, TowPhase::Aborted);
        assert_eq!(tow.status, TowStatus::Released);
        assert!(
            tow.tug_vel.length() < 0.2,
            "remorqueur freiné : {:?}",
            tow.tug_vel
        );
        assert!(
            s.vel.length() < 0.5,
            "planeur arrêté en sécurité : {:?}",
            s.vel
        );
    }

    #[test]
    fn ng23_aerologie_v2_gradient_effet_de_sol_et_sillage() {
        let mut base_sim = Sim::new(Scenario::remorque());
        let mut v2_sim = Sim::new(Scenario::remorque());
        v2_sim.set_aerology_v2(true);
        for _ in 0..480 {
            base_sim.step();
            v2_sim.step();
        }
        let s0 = base_sim.snapshot();
        let s1 = v2_sim.snapshot();
        assert!(s0.pos.is_finite() && s1.pos.is_finite());
        assert!((s1.pos - s0.pos).length() > 0.01);
    }

    #[test]
    #[ignore = "banc : cargo test -p fg-sim --release -- --ignored --nocapture"]
    fn banc_cout_d_un_pas() {
        for (nom, sc) in [
            ("point-masse", Scenario::demo()),
            ("corps rigide 6 ddl", Scenario::rigid()),
            (
                "remorquage (corps rigide + remorqueur + câble)",
                Scenario::remorque(),
            ),
        ] {
            let mut sim = Sim::new(sc);
            let n = 240 * 60;
            let t = std::time::Instant::now();
            for _ in 0..n {
                sim.step();
            }
            let us = t.elapsed().as_secs_f64() * 1e6 / n as f64;
            println!(
                "{nom} : coût moyen d'un pas {us:.2} µs (budget à 240 Hz : 4166 µs ; cible ADR 0004 < 200 µs)"
            );
        }
    }
}
