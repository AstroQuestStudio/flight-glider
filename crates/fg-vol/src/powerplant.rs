//! Groupe motopropulseur rétractable d'un planeur de moto-planeur (cas de référence : ASH 31 Mi).
//!
//! Le moteur reste dans le fuselage ; seul le mât portant l'hélice sort par un **vérin électrique**. Ce module modélise le
//! cycle complet et ses pannes : sortie du mât (interdite au-dessus de V_PO : au-delà, le vérin se coince), démarrage
//! (seulement mât sorti), puissance et poussée, consommation, échauffement, rétraction en deux temps avec pause de
//! refroidissement, panne sèche, grippage.
//!
//! ## Origine des valeurs (`docs/recherche/04` §7)
//! * **[Fait]** moteur Austro Engine IAE 50R-AA, Wankel mono-rotor : 37,3 kW au décollage (3 min) à 7 750 tr/min,
//!   35,8 kW en continu à 7 100 tr/min, ralenti mini 2 800 tr/min ; mât par vérin électrique, V_PO ≤ 120 km/h ;
//!   rétraction en 2 temps, arrêt automatique aux 2/3 pour le refroidissement (limite 6 min) ; V_y = 97 km/h ;
//!   montée moteur 3,6 m/s ; carburant 15,3 L utilisables au fuselage (≈ 1 h), ≈ 16 L/h ; chute de 1,0 m/s mât sorti, moteur
//!   au ralenti, à V_y et charge alaire maximale (FM p. 4.15).
//! * **Déduit** : rendement d'hélice (0,77) tel que la montée de 3,6 m/s soit retrouvée ; surface de traînée du mât sorti
//!   déduite de la chute de 1,0 m/s.
//! * **[Estimation], NON VÉRIFIÉ** : durée de sortie et de rétraction du mât, modèle thermique, perte de puissance avec
//!   l'altitude, poussée statique, démarreur, consommation au ralenti.

use fg_base::{G, geo::isa};

use crate::sink_rate;

/// Caractéristiques du groupe.
#[derive(Clone, Copy, Debug)]
pub struct PowerplantSpec {
    pub name: &'static str,
    /// Puissance au décollage (W) et en continu (W). [Fait]
    pub p_takeoff_w: f64,
    pub p_continuous_w: f64,
    /// Régimes (tr/min). [Fait]
    pub rpm_takeoff: f64,
    pub rpm_idle: f64,
    /// Vitesse de meilleure montée moteur (m/s) et vitesse maximale de sortie/rentrée du mât (m/s). [Fait]
    pub vy: f64,
    pub v_po: f64,
    /// Rendement d'hélice à V_y, déduit de la montée publiée.
    pub prop_efficiency: f64,
    /// Poussée maximale (N), limite statique de l'hélice. Estimation.
    pub max_thrust_n: f64,
    /// Durée de sortie et de rétraction du mât (s). NON VÉRIFIÉ.
    pub mast_extend_s: f64,
    pub mast_retract_s: f64,
    /// Durée maximale de la pause de refroidissement aux 2/3 de la rétraction (s). [Fait : 6 min]
    pub cooling_pause_max_s: f64,
    /// Carburant utilisable (L). [Fait]
    pub fuel_l: f64,
    /// Surface de traînée (CD·S, m²) du mât sorti. Déduite de la chute de 1,0 m/s.
    pub mast_drag_area: f64,
}

/// Vitesses à l'équilibre pour la déduction de la traînée du mât : masse maximale 700 kg (21 m, avec eau).
const REF_MASS_KG: f64 = 700.0;
/// Masse de la polaire de référence de `fg-vol` (540 kg).
const POLAR_MASS_KG: f64 = 540.0;

impl PowerplantSpec {
    pub fn ash31mi() -> Self {
        let vy = 97.0 / 3.6;
        // Chute en vol plané propre à V_y à 700 kg : polaire de référence mise à l'échelle de la masse.
        let r = (REF_MASS_KG / POLAR_MASS_KG).sqrt();
        let sink_clean = sink_rate(vy / r, 1.0, 0.0) * r;
        // Le mât sorti fait chuter l'ensemble de 1,0 m/s : la différence de puissance vient de sa traînée.
        let extra_power = (1.0 - sink_clean).max(0.0) * REF_MASS_KG * G;
        let q = 0.5 * isa::RHO0 * vy * vy;
        let mast_drag_area = extra_power / vy / q;
        Self {
            name: "Austro Engine IAE 50R-AA, mât électrique (ASH 31 Mi)",
            p_takeoff_w: 37_300.0,
            p_continuous_w: 35_800.0,
            rpm_takeoff: 7_750.0,
            rpm_idle: 2_800.0,
            vy,
            v_po: 120.0 / 3.6,
            prop_efficiency: 0.77,
            max_thrust_n: 1_100.0,
            mast_extend_s: 12.0,
            mast_retract_s: 12.0,
            cooling_pause_max_s: 360.0,
            fuel_l: 15.3,
            mast_drag_area,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MastState {
    Retracted,
    Extending,
    Extended,
    Retracting,
    /// Vérin coincé (sortie ou rentrée demandée au-delà de V_PO) : le mât reste où il est.
    Jammed,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EngineState {
    Off,
    /// Démarreur actionné depuis `t` secondes.
    Starting(f64),
    Running,
    /// Grippé par surchauffe : définitivement hors service.
    Seized,
}

/// Commandes du pilote : deux interrupteurs et la manette des gaz.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PowerCmd {
    /// Interrupteur du mât : vrai = sortir, faux = rentrer.
    pub mast_extend: bool,
    /// Contact moteur : vrai = marche, faux = arrêt.
    pub ignition: bool,
    /// Manette des gaz, 0 (ralenti) à 1 (plein gaz).
    pub throttle: f64,
}

/// Alertes à signaler au pilote.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Alerts {
    /// Le vérin s'est coincé : mât sorti ou rentré au-dessus de V_PO.
    pub mast_jammed: bool,
    /// Moteur trop chaud : puissance réduite.
    pub overheat: bool,
    /// Moteur grippé.
    pub seized: bool,
    /// Plus de carburant.
    pub fuel_out: bool,
}

/// Ce que le groupe fait à la cellule pendant un pas.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PowerOutput {
    /// Poussée (N) le long de l'axe de l'hélice.
    pub thrust_n: f64,
    /// Surface de traînée (CD·S, m²) ajoutée par le mât sorti.
    pub drag_area_m2: f64,
    /// Puissance fournie à l'hélice (W).
    pub power_w: f64,
}

#[derive(Clone, Debug)]
pub struct Powerplant {
    pub spec: PowerplantSpec,
    /// Position du mât : 0 = rentré, 1 = sorti.
    pub mast: f64,
    pub mast_state: MastState,
    pub engine: EngineState,
    pub rpm: f64,
    /// Gaz appliqués (suivent la manette avec un retard).
    pub throttle: f64,
    pub fuel_l: f64,
    /// Température du moteur (°C).
    pub temp_c: f64,
    pub alerts: Alerts,
    /// Temps passé à attendre le refroidissement aux 2/3 de la rétraction (s).
    cooling_wait_s: f64,
}

const T_AMBIENT: f64 = 15.0;
/// Seuils thermiques (°C). NON VÉRIFIÉ.
const T_DERATE: f64 = 115.0;
const T_SEIZE: f64 = 135.0;
/// Température sous laquelle la rétraction peut reprendre après la pause de refroidissement (°C).
const T_COOL_OK: f64 = 60.0;

impl Powerplant {
    pub fn new(spec: PowerplantSpec) -> Self {
        Self {
            spec,
            mast: 0.0,
            mast_state: MastState::Retracted,
            engine: EngineState::Off,
            rpm: 0.0,
            throttle: 0.0,
            fuel_l: spec.fuel_l,
            temp_c: T_AMBIENT,
            alerts: Alerts::default(),
            cooling_wait_s: 0.0,
        }
    }

    pub fn ash31mi() -> Self {
        Self::new(PowerplantSpec::ash31mi())
    }

    pub fn is_running(&self) -> bool {
        self.engine == EngineState::Running
    }

    /// Avance d'un pas. `tas` : vitesse vraie (m/s), `alt` : altitude pression (m).
    pub fn step(&mut self, dt: f64, cmd: PowerCmd, tas: f64, alt: f64) -> PowerOutput {
        self.step_mast(dt, cmd, tas);
        self.step_engine(dt, cmd, tas, alt)
    }

    fn step_mast(&mut self, dt: f64, cmd: PowerCmd, tas: f64) {
        let s = self.spec;
        // Une manœuvre du mât au-dessus de V_PO coince le vérin là où il se trouve.
        let moving = matches!(
            self.mast_state,
            MastState::Extending | MastState::Retracting
        );
        let wants_motion = match self.mast_state {
            MastState::Retracted | MastState::Retracting => cmd.mast_extend,
            MastState::Extended | MastState::Extending => {
                !cmd.mast_extend && !self.running_or_starting()
            }
            MastState::Jammed => false,
        };
        if (moving || wants_motion) && tas > s.v_po && self.mast_state != MastState::Jammed {
            self.mast_state = MastState::Jammed;
            self.alerts.mast_jammed = true;
        }

        match self.mast_state {
            MastState::Retracted | MastState::Retracting if cmd.mast_extend => {
                self.mast_state = MastState::Extending;
            }
            MastState::Extended | MastState::Extending
                if !cmd.mast_extend && !self.running_or_starting() =>
            {
                self.mast_state = MastState::Retracting;
                self.cooling_wait_s = 0.0;
            }
            _ => {}
        }

        match self.mast_state {
            MastState::Extending => {
                self.mast = (self.mast + dt / s.mast_extend_s).min(1.0);
                if self.mast >= 1.0 {
                    self.mast_state = MastState::Extended;
                }
            }
            MastState::Retracting => {
                // Rétraction en deux temps : on s'arrête aux 2/3 tant que le moteur est trop chaud (6 min au plus).
                let hold = self.mast <= 2.0 / 3.0 + 1e-9
                    && self.temp_c > T_COOL_OK
                    && self.cooling_wait_s < s.cooling_pause_max_s;
                if hold {
                    self.mast = 2.0 / 3.0;
                    self.cooling_wait_s += dt;
                } else {
                    self.mast = (self.mast - dt / s.mast_retract_s).max(0.0);
                    if self.mast <= 0.0 {
                        self.mast_state = MastState::Retracted;
                    }
                }
            }
            _ => {}
        }
    }

    fn running_or_starting(&self) -> bool {
        matches!(self.engine, EngineState::Running | EngineState::Starting(_))
    }

    fn step_engine(&mut self, dt: f64, cmd: PowerCmd, tas: f64, alt: f64) -> PowerOutput {
        let s = self.spec;
        // Machine d'états du moteur.
        match self.engine {
            EngineState::Off => {
                if cmd.ignition && self.mast >= 0.99 && self.fuel_l > 0.0 {
                    self.engine = EngineState::Starting(0.0);
                }
            }
            EngineState::Starting(t) => {
                if !cmd.ignition || self.mast < 0.99 || self.fuel_l <= 0.0 {
                    self.engine = EngineState::Off;
                } else if t + dt >= 3.0 {
                    self.engine = EngineState::Running;
                    self.rpm = s.rpm_idle;
                } else {
                    self.engine = EngineState::Starting(t + dt);
                    self.rpm = s.rpm_idle * ((t + dt) / 3.0);
                }
            }
            EngineState::Running => {
                if !cmd.ignition || self.mast < 0.99 {
                    self.engine = EngineState::Off;
                } else if self.fuel_l <= 0.0 {
                    self.engine = EngineState::Off;
                    self.alerts.fuel_out = true;
                }
            }
            EngineState::Seized => {}
        }

        let mut power = 0.0;
        // Chaleur dégagée par la combustion : suit les gaz, même quand la puissance est réduite par protection.
        let mut heat_frac = 0.0;
        if self.engine == EngineState::Running {
            // Gaz : suivent la manette avec un retard de 0,5 s.
            let target = cmd.throttle.clamp(0.0, 1.0);
            self.throttle += (target - self.throttle) * (dt / 0.5).min(1.0);
            let rpm_target = s.rpm_idle + (s.rpm_takeoff - s.rpm_idle) * self.throttle;
            self.rpm += (rpm_target - self.rpm) * (dt / 0.4).min(1.0);
            // Puissance : proportionnelle aux gaz, une petite part au ralenti ; l'injection compense en partie l'altitude
            // (σ^0,3, NON VÉRIFIÉ).
            let sigma = isa::density(alt.max(0.0)) / isa::RHO0;
            power = s.p_takeoff_w * (0.02 + 0.98 * self.throttle) * sigma.powf(0.3);
            heat_frac = power / s.p_takeoff_w;
            // Surchauffe : puissance réduite de moitié au-dessus de 115 °C, grippage au-dessus de 135 °C.
            self.alerts.overheat = self.temp_c > T_DERATE;
            if self.alerts.overheat {
                power *= 0.5;
            }
            if self.temp_c > T_SEIZE {
                self.engine = EngineState::Seized;
                self.alerts.seized = true;
                power = 0.0;
            }
            // Consommation : ≈ 1,5 L/h au ralenti, 16 L/h à la puissance continue (≈ 1 h pour 15,3 L).
            let lph = 1.5 + 14.5 * (power / s.p_continuous_w);
            self.fuel_l = (self.fuel_l - lph / 3600.0 * dt).max(0.0);
        } else {
            self.throttle += (0.0 - self.throttle) * (dt / 0.5).min(1.0);
            if !matches!(self.engine, EngineState::Starting(_)) {
                self.rpm = (self.rpm - 3_000.0 * dt).max(0.0);
            }
            self.alerts.overheat = self.temp_c > T_DERATE;
        }

        // Température : chauffe proportionnelle à la puissance, refroidissement par l'air relatif (NON VÉRIFIÉ).
        let cooling = 0.0043 * (1.0 + 0.05 * tas);
        self.temp_c += (0.91 * heat_frac - cooling * (self.temp_c - T_AMBIENT)) * dt;

        // Poussée : rendement d'hélice qui croît avec la vitesse jusqu'à sa valeur de V_y, limite de poussée statique.
        let eta = s.prop_efficiency * (0.45 + 0.55 * (tas / s.vy)).min(1.0);
        let thrust = (eta * power / tas.max(10.0)).min(s.max_thrust_n);

        PowerOutput {
            thrust_n: if power > 0.0 { thrust } else { 0.0 },
            drag_area_m2: self.mast.clamp(0.0, 1.0) * s.mast_drag_area,
            power_w: power,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fg_base::DT;

    const VY: f64 = 97.0 / 3.6;

    fn en_vol(
        pp: &mut Powerplant,
        cmd: PowerCmd,
        secondes: f64,
        tas: f64,
        alt: f64,
    ) -> PowerOutput {
        let mut out = PowerOutput::default();
        for _ in 0..(secondes / DT) as usize {
            out = pp.step(DT, cmd, tas, alt);
        }
        out
    }

    fn pret_a_voler() -> Powerplant {
        // Mât sorti, moteur tournant, plein gaz, à V_y.
        let mut pp = Powerplant::ash31mi();
        let cmd = PowerCmd {
            mast_extend: true,
            ignition: true,
            throttle: 1.0,
        };
        en_vol(&mut pp, cmd, 25.0, VY, 500.0);
        pp
    }

    #[test]
    fn la_surface_de_trainee_du_mat_donne_une_chute_de_1_m_s_a_vy() {
        // Identité d'étalonnage : mât sorti, moteur arrêté, 700 kg, 97 km/h → chute de 1,0 m/s (FM p. 4.15).
        let s = PowerplantSpec::ash31mi();
        assert!(
            s.mast_drag_area > 0.01 && s.mast_drag_area < 0.6,
            "CD·S = {} m²",
            s.mast_drag_area
        );
        let r = (REF_MASS_KG / POLAR_MASS_KG).sqrt();
        let propre = sink_rate(VY / r, 1.0, 0.0) * r;
        let q = 0.5 * isa::RHO0 * VY * VY;
        let avec_mat = propre + q * s.mast_drag_area * VY / (REF_MASS_KG * G);
        assert!(
            (avec_mat - 1.0).abs() < 0.02,
            "chute mât sorti {avec_mat} m/s"
        );
    }

    #[test]
    fn la_montee_publiee_de_3_6_m_s_est_retrouvee() {
        // À V_y, plein gaz, mât sorti, 700 kg : montée = (P·η − traînée du planeur et du mât) / poids.
        let pp = pret_a_voler();
        assert!(pp.is_running());
        let mut pp = pp;
        let out = pp.step(
            DT,
            PowerCmd {
                mast_extend: true,
                ignition: true,
                throttle: 1.0,
            },
            VY,
            0.0,
        );
        let r = (REF_MASS_KG / POLAR_MASS_KG).sqrt();
        let q = 0.5 * isa::RHO0 * VY * VY;
        let puissance_trainee =
            (sink_rate(VY / r, 1.0, 0.0) * r) * REF_MASS_KG * G + q * out.drag_area_m2 * VY;
        let montee = (out.thrust_n * VY - puissance_trainee) / (REF_MASS_KG * G);
        assert!(
            (montee - 3.6).abs() / 3.6 < 0.15,
            "montée {montee} m/s au lieu de 3,6"
        );
    }

    #[test]
    fn le_mat_sort_en_la_duree_prevue_et_le_moteur_ne_demarre_qu_apres() {
        let mut pp = Powerplant::ash31mi();
        let cmd = PowerCmd {
            mast_extend: true,
            ignition: true,
            throttle: 0.0,
        };
        // Mât à moitié sorti : le contact est mis mais le moteur ne démarre pas.
        en_vol(&mut pp, cmd, 6.0, 25.0, 500.0);
        assert!(pp.mast > 0.4 && pp.mast < 0.6, "mât {}", pp.mast);
        assert_eq!(pp.engine, EngineState::Off);
        // Mât sorti : le démarreur tourne 3 s puis le moteur est au ralenti.
        en_vol(&mut pp, cmd, 10.0, 25.0, 500.0);
        assert_eq!(pp.mast_state, MastState::Extended);
        assert!(pp.is_running(), "{:?}", pp.engine);
        assert!(
            (pp.rpm - 2_800.0).abs() < 200.0,
            "ralenti {} tr/min",
            pp.rpm
        );
    }

    #[test]
    fn sortir_le_mat_au_dessus_de_v_po_coince_le_verin() {
        let mut pp = Powerplant::ash31mi();
        let cmd = PowerCmd {
            mast_extend: true,
            ignition: false,
            throttle: 0.0,
        };
        // 150 km/h > V_PO (120 km/h).
        en_vol(&mut pp, cmd, 3.0, 150.0 / 3.6, 800.0);
        assert_eq!(pp.mast_state, MastState::Jammed);
        assert!(pp.alerts.mast_jammed);
        let position = pp.mast;
        // Ralentir ne le décoince pas : il reste coincé, sans bouger.
        en_vol(&mut pp, cmd, 30.0, 25.0, 800.0);
        assert_eq!(pp.mast_state, MastState::Jammed);
        assert_eq!(pp.mast, position);
    }

    #[test]
    fn un_mat_coince_en_sortie_interdit_la_retractation_et_laisse_trainer() {
        // Sortie normale, puis coincé en sortie par une rentrée trop rapide : traînée permanente.
        let mut pp = Powerplant::ash31mi();
        en_vol(
            &mut pp,
            PowerCmd {
                mast_extend: true,
                ..Default::default()
            },
            14.0,
            25.0,
            500.0,
        );
        assert_eq!(pp.mast_state, MastState::Extended);
        en_vol(
            &mut pp,
            PowerCmd {
                mast_extend: false,
                ..Default::default()
            },
            1.0,
            160.0 / 3.6,
            500.0,
        );
        assert_eq!(pp.mast_state, MastState::Jammed);
        en_vol(
            &mut pp,
            PowerCmd {
                mast_extend: false,
                ..Default::default()
            },
            60.0,
            25.0,
            500.0,
        );
        let out = pp.step(DT, PowerCmd::default(), 25.0, 500.0);
        assert!(
            pp.mast > 0.9 && out.drag_area_m2 > 0.9 * pp.spec.mast_drag_area,
            "mât {} ; traînée {}",
            pp.mast,
            out.drag_area_m2
        );
    }

    #[test]
    fn pas_de_retractation_moteur_tournant() {
        let mut pp = pret_a_voler();
        // L'interrupteur de mât est mis sur « rentrer » mais le moteur tourne : le mât reste sorti.
        let cmd = PowerCmd {
            mast_extend: false,
            ignition: true,
            throttle: 0.5,
        };
        en_vol(&mut pp, cmd, 20.0, VY, 500.0);
        assert_eq!(pp.mast_state, MastState::Extended);
        assert!(pp.is_running());
    }

    #[test]
    fn la_retractation_s_arrete_aux_deux_tiers_tant_que_le_moteur_est_chaud() {
        let mut pp = pret_a_voler();
        // Moteur chaud après un long plein gaz.
        en_vol(
            &mut pp,
            PowerCmd {
                mast_extend: true,
                ignition: true,
                throttle: 1.0,
            },
            120.0,
            VY,
            500.0,
        );
        assert!(pp.temp_c > 70.0, "température {}", pp.temp_c);
        // On coupe et on rentre : le mât s'arrête aux 2/3.
        en_vol(
            &mut pp,
            PowerCmd {
                mast_extend: false,
                ignition: false,
                throttle: 0.0,
            },
            25.0,
            VY,
            500.0,
        );
        assert!(
            (pp.mast - 2.0 / 3.0).abs() < 0.02,
            "mât à {} (attendu 2/3)",
            pp.mast
        );
        assert_eq!(pp.mast_state, MastState::Retracting);
        // Après refroidissement (ou 6 min), il finit de rentrer.
        en_vol(
            &mut pp,
            PowerCmd {
                mast_extend: false,
                ignition: false,
                throttle: 0.0,
            },
            400.0,
            VY,
            500.0,
        );
        assert_eq!(pp.mast_state, MastState::Retracted);
        assert_eq!(pp.mast, 0.0);
    }

    #[test]
    fn autonomie_d_environ_une_heure_a_puissance_continue() {
        let mut pp = pret_a_voler();
        let cmd = PowerCmd {
            mast_extend: true,
            ignition: true,
            throttle: 0.96,
        };
        // À 96 % des gaz, la puissance est proche de la puissance continue (35,8 / 37,3 = 0,96).
        let mut t = 0.0;
        while pp.fuel_l > 0.0 && t < 7_200.0 {
            pp.step(1.0, cmd, VY, 500.0);
            // Température maintenue basse pour isoler la consommation.
            pp.temp_c = 90.0;
            t += 1.0;
        }
        pp.step(1.0, cmd, VY, 500.0); // la panne sèche est constatée au pas suivant
        let minutes = t / 60.0;
        assert!(
            (45.0..75.0).contains(&minutes),
            "autonomie {minutes} min (source : ≈ 1 h)"
        );
        assert!(pp.alerts.fuel_out && !pp.is_running(), "panne sèche");
    }

    #[test]
    fn la_surchauffe_reduit_la_puissance_puis_gripe_le_moteur() {
        let mut pp = pret_a_voler();
        // Plein gaz à très basse vitesse : refroidissement insuffisant.
        let cmd = PowerCmd {
            mast_extend: true,
            ignition: true,
            throttle: 1.0,
        };
        let mut vu_surchauffe = false;
        for _ in 0..(1_500.0 / DT) as usize {
            pp.step(DT, cmd, 12.0, 500.0);
            vu_surchauffe |= pp.alerts.overheat;
            if pp.engine == EngineState::Seized {
                break;
            }
        }
        assert!(
            vu_surchauffe,
            "l'alerte de surchauffe doit précéder le grippage"
        );
        assert_eq!(pp.engine, EngineState::Seized);
        assert!(pp.alerts.seized);
        let out = pp.step(DT, cmd, 12.0, 500.0);
        assert_eq!(out.thrust_n, 0.0, "un moteur grippé ne pousse plus");
    }

    #[test]
    fn la_puissance_baisse_avec_l_altitude() {
        let mut p0 = pret_a_voler();
        let mut p3 = pret_a_voler();
        let cmd = PowerCmd {
            mast_extend: true,
            ignition: true,
            throttle: 1.0,
        };
        let a = en_vol(&mut p0, cmd, 2.0, VY, 0.0).power_w;
        let b = en_vol(&mut p3, cmd, 2.0, VY, 3_000.0).power_w;
        assert!(b < a && b > 0.8 * a, "0 m : {a} W ; 3 000 m : {b} W");
    }

    #[test]
    fn la_poussee_est_bornee_et_croit_avec_la_vitesse() {
        let mut pp = pret_a_voler();
        let cmd = PowerCmd {
            mast_extend: true,
            ignition: true,
            throttle: 1.0,
        };
        let lent = en_vol(&mut pp, cmd, 1.0, 12.0, 0.0).thrust_n;
        let vite = en_vol(&mut pp, cmd, 1.0, 45.0, 0.0).thrust_n;
        assert!(
            lent <= pp.spec.max_thrust_n + 1e-9 && lent > 800.0,
            "poussée à 12 m/s : {lent} N"
        );
        assert!(
            vite < lent,
            "à grande vitesse la poussée décroît : {vite} < {lent}"
        );
    }
}
