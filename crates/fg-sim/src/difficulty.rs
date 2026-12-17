//! Niveaux de difficulté par axes (ADR 0005 §5). La physique ne ment jamais : la facilité vient d'**aides** qui
//! agissent sur les commandes avant qu'elles n'entrent dans le cœur, comme un instructeur virtuel, et d'un réglage de
//! sévérité de la météo. Une aide est une fonction pure : même entrée = même sortie, donc le rejeu reste exact.

use fg_atmo::Conditions;
use fg_vol::{Controls, V_MAX, V_STALL};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Difficulty {
    /// Empêche le décrochage : limite le cabré près de la vitesse de décrochage.
    pub stall_protection: bool,
    /// Empêche de dépasser la vitesse maximale : limite le piqué et sort les aérofreins.
    pub overspeed_protection: bool,
    /// Inclinaison maximale permise (degrés), `None` = sans limite.
    pub bank_limit_deg: Option<f64>,
    /// Multiplie la vitesse convective w* : 1 = météo du jour, < 1 = thermiques plus faibles et moins agités.
    pub thermal_scale: f64,
    /// Affiche les aides à l'information (trace des thermiques, conseils) : indication pour l'interface.
    pub show_hints: bool,
    /// Un atterrissage dur détruit-il la machine ? (Découverte : non, on rebondit sans conséquence.)
    pub hard_landing_is_fatal: bool,
    /// Palonnier automatique : annule le dérapage et le lacet inverse (virage coordonné assisté).
    /// Au niveau Pilote c'est le pilote qui coordonne avec les pédales.
    pub auto_rudder: bool,
}

impl Difficulty {
    /// Premier vol : toutes les aides, thermiques généreux.
    pub fn decouverte() -> Self {
        Self {
            stall_protection: true,
            overspeed_protection: true,
            bank_limit_deg: Some(45.0),
            thermal_scale: 1.0,
            show_hints: true,
            hard_landing_is_fatal: false,
            auto_rudder: true,
        }
    }
    /// Pilote : pas d'aide au pilotage, informations de bord habituelles.
    pub fn pilote() -> Self {
        Self {
            stall_protection: false,
            overspeed_protection: false,
            bank_limit_deg: None,
            thermal_scale: 1.0,
            show_hints: false,
            hard_landing_is_fatal: true,
            auto_rudder: false,
        }
    }
    /// Compétition : comme Pilote, météo identique pour tous (les classements ne se comparent qu'à niveau égal).
    pub fn competition() -> Self {
        Self::pilote()
    }
    /// Mode Expert (NG-19) : strictement aucune aide au pilotage, physique pure.
    pub fn expert() -> Self {
        Self::pilote()
    }
    /// Mode Salon (NG-20) : toutes les aides activées, thermiques généreux et tolérance atterrissage.
    pub fn salon() -> Self {
        Self {
            thermal_scale: 1.2,
            ..Self::decouverte()
        }
    }
    /// Instructeur : pas d'aide, conditions sévères (thermiques serrés et vifs).
    pub fn instructeur() -> Self {
        Self {
            thermal_scale: 1.25,
            ..Self::pilote()
        }
    }

    /// Applique la sévérité de la météo aux conditions du jour.
    pub fn apply_to_conditions(&self, c: Conditions) -> Conditions {
        Conditions {
            wstar: c.wstar * self.thermal_scale,
            ..c
        }
    }

    /// Filtre les commandes du pilote. Ne peut jamais en ajouter plus que demandé en amplitude de commande :
    /// une aide limite, elle ne pilote pas à la place du pilote.
    ///
    /// `airspeed` est la vitesse **équivalente** (celle que lit le pilote), pas la vitesse vraie : le décrochage et la
    /// vitesse à ne pas dépasser sont des vitesses indiquées, qui ne changent pas avec l'altitude.
    pub fn assist(&self, raw: Controls, airspeed: f64) -> Controls {
        // Sans mesure d'incidence (point-masse), on déduit le rapport portance / portance max de la vitesse : CL ∝ 1/V².
        let cl_ratio = (V_STALL / airspeed.max(1.0)).powi(2);
        self.assist_cl(raw, airspeed, cl_ratio)
    }

    /// Comme [`assist`](Self::assist), avec le rapport portance / portance maximale mesuré (1 = au décrochage).
    /// La protection de décrochage agit sur ce rapport, pas sur la vitesse : elle tient aussi en virage serré et en
    /// ressource, où le décrochage arrive à une vitesse plus élevée.
    pub fn assist_cl(&self, raw: Controls, airspeed: f64, cl_ratio: f64) -> Controls {
        let mut c = raw;
        if let Some(limit) = self.bank_limit_deg {
            // Consigne de roulis ±1 = ±60° dans le modèle ; on borne la consigne.
            let max = (limit / 60.0).clamp(0.0, 1.0);
            c.roll = c.roll.clamp(-max, max);
        }
        if self.stall_protection {
            // À partir de 70 % de la portance maximale, la limite de cabré décroît jusqu'à devenir un léger piqué
            // à 95 % : le pilote peut tirer, pas décrocher.
            let s = ((cl_ratio - 0.70) / 0.25).clamp(0.0, 1.0);
            if s > 0.0 {
                c.pitch = c.pitch.min(1.0 - 1.2 * s);
            }
        }
        if self.overspeed_protection {
            let marge = V_MAX * 0.9;
            if airspeed > marge {
                c.pitch = c.pitch.max(0.0);
                c.airbrake = c
                    .airbrake
                    .max(((airspeed - marge) / (V_MAX - marge)).clamp(0.0, 1.0));
            }
        }
        c
    }

    /// Coordination automatique : ajoute au palonnier de quoi annuler le dérapage `beta` (rad) et le lacet inverse
    /// dû à la commande de roulis. Sans effet quand `auto_rudder` est faux. Ne remplace pas le pilote : sa propre
    /// consigne de palonnier est conservée et la correction s'y ajoute, bornée.
    pub fn coordinate(&self, c: Controls, beta: f64) -> Controls {
        if !self.auto_rudder {
            return c;
        }
        // Un dérapage à droite (beta > 0 : le vent relatif vient de la droite du nez) demande du palonnier à droite ;
        // le lacet inverse d'un roulis à droite (nez qui part à gauche) aussi. Gain de 6 par radian de dérapage
        // (≈ 0,1 de pédale pour 1°) et 0,25 de pédale par unité de manche latéral.
        let correction = (6.0 * beta + 0.25 * c.roll).clamp(-0.6, 0.6);
        Controls {
            rudder: (c.rudder + correction).clamp(-1.0, 1.0),
            ..c
        }
    }
}

impl Default for Difficulty {
    fn default() -> Self {
        Self::pilote()
    }
}

/// Aides modulaires optionnelles appliquées sans modifier les lois physiques de base (NG-19).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModularAssists {
    /// Conjugaison douce ailerons/palonnier.
    pub coordinated_rudder: bool,
    /// Stabilité et rappel doux du compensateur longitudinal.
    pub pitch_stability_trim: bool,
    /// Assistance de maintien dans l'axe derrière le remorqueur.
    pub tow_follow_assist: bool,
    /// Affichage des marqueurs visuels de trajectoire et d'ascendances.
    pub show_trajectory_thermals: bool,
}

impl Default for ModularAssists {
    fn default() -> Self {
        Self::expert()
    }
}

impl ModularAssists {
    pub const fn expert() -> Self {
        Self {
            coordinated_rudder: false,
            pitch_stability_trim: false,
            tow_follow_assist: false,
            show_trajectory_thermals: false,
        }
    }

    pub const fn salon() -> Self {
        Self {
            coordinated_rudder: true,
            pitch_stability_trim: true,
            tow_follow_assist: true,
            show_trajectory_thermals: true,
        }
    }

    pub const fn decouverte() -> Self {
        Self {
            coordinated_rudder: true,
            pitch_stability_trim: true,
            tow_follow_assist: false,
            show_trajectory_thermals: true,
        }
    }

    /// Applique les aides actives de façon bornée, sans toucher en mode Expert.
    pub fn apply_runtime(
        &self,
        raw: Controls,
        pitch_rad: f64,
        tow: Option<crate::TowSnapshot>,
        glider_pos: fg_base::DVec3,
    ) -> Controls {
        let mut c = raw;
        if self.coordinated_rudder {
            c.rudder = (c.rudder + 0.22 * c.roll).clamp(-1.0, 1.0);
        }
        if self.pitch_stability_trim {
            let trim_assist = (-0.28 * (pitch_rad - 0.02)).clamp(-0.20, 0.20);
            c.pitch = (c.pitch + trim_assist * (1.0 - c.pitch.abs())).clamp(-1.0, 1.0);
        }
        if self.tow_follow_assist
            && let Some(t) = tow
            && t.status == crate::TowStatus::Attached
            && !t.phase.is_ground()
        {
            let rel = t.tug_pos - glider_pos;
            let right = fg_base::DVec3::new(t.tug_heading.sin(), -t.tug_heading.cos(), 0.0);
            let lat_err = rel.dot(right);
            let vert_err = rel.z - 1.0;
            c.roll = (c.roll + (lat_err * 0.025).clamp(-0.25, 0.25)).clamp(-1.0, 1.0);
            c.pitch = (c.pitch + (vert_err * 0.03).clamp(-0.20, 0.20)).clamp(-1.0, 1.0);
        }
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Scenario, Sim};

    #[test]
    fn pilote_ne_touche_a_rien() {
        let c = Controls {
            roll: 1.0,
            pitch: 1.0,
            airbrake: 0.3,
            rudder: 0.0,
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
        };
        assert_eq!(Difficulty::pilote().assist(c, 18.0), c);
    }

    #[test]
    fn decouverte_limite_l_inclinaison() {
        let c = Controls {
            roll: 1.0,
            pitch: 0.0,
            airbrake: 0.0,
            rudder: 0.0,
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
        };
        let a = Difficulty::decouverte().assist(c, 30.0);
        assert!(
            (a.roll - 0.75).abs() < 1e-12,
            "45° sur 60° = 0,75 : {}",
            a.roll
        );
        assert_eq!(
            Difficulty::decouverte()
                .assist(Controls { roll: -1.0, ..c }, 30.0)
                .roll,
            -0.75
        );
    }

    #[test]
    fn decouverte_interdit_de_cabrer_au_dessus_du_decrochage() {
        let d = Difficulty::decouverte();
        let plein_cabre = Controls {
            pitch: 1.0,
            ..Default::default()
        };
        // Vitesse confortable : la commande passe.
        assert_eq!(d.assist(plein_cabre, 30.0).pitch, 1.0);
        // À la limite du décrochage : on ne peut plus cabrer.
        assert!(d.assist(plein_cabre, V_STALL).pitch <= 0.0);
        // Dans la marge : on cabre moins.
        let p = d.assist(plein_cabre, V_STALL * 1.05).pitch;
        assert!(p < 0.5, "p={p}");
    }

    #[test]
    fn decouverte_protege_de_la_survitesse() {
        let d = Difficulty::decouverte();
        let a = d.assist(
            Controls {
                pitch: -1.0,
                ..Default::default()
            },
            V_MAX,
        );
        assert_eq!(a.pitch, 0.0);
        assert!(a.airbrake > 0.99);
        assert_eq!(
            d.assist(
                Controls {
                    pitch: -1.0,
                    ..Default::default()
                },
                40.0
            )
            .pitch,
            -1.0
        );
    }

    #[test]
    fn une_aide_ne_commande_jamais_plus_que_le_pilote() {
        let d = Difficulty::decouverte();
        for roll in [-1.0, -0.4, 0.0, 0.4, 1.0] {
            for pitch in [-1.0, -0.4, 0.0, 0.4, 1.0] {
                for v in [V_STALL, 25.0, 40.0, V_MAX] {
                    let a = d.assist(
                        Controls {
                            roll,
                            pitch,
                            airbrake: 0.0,
                            rudder: 0.0,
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
                        },
                        v,
                    );
                    assert!(a.roll.abs() <= roll.abs() + 1e-12);
                    assert!((-1.0..=1.0).contains(&a.pitch) && (0.0..=1.0).contains(&a.airbrake));
                }
            }
        }
    }

    #[test]
    fn la_meteo_suit_le_niveau() {
        let base = Conditions::belle_journee();
        assert_eq!(
            Difficulty::pilote().apply_to_conditions(base).wstar,
            base.wstar
        );
        assert!(Difficulty::instructeur().apply_to_conditions(base).wstar > base.wstar);
    }

    #[test]
    fn decouverte_empeche_vraiment_le_decrochage_en_vol() {
        // Un pilote qui tire à fond sur le manche ne passe jamais sous la vitesse de décrochage.
        let mut sim = Sim::new(Scenario::demo());
        sim.difficulty = Difficulty::decouverte();
        sim.set_controls(Controls {
            pitch: 1.0,
            ..Default::default()
        });
        let mut vmin = f64::MAX;
        for _ in 0..(120.0 * fg_base::SIM_HZ) as usize {
            sim.step();
            vmin = vmin.min(sim.snapshot().airspeed);
        }
        assert!(vmin >= V_STALL - 1e-9, "vmin={vmin}");
    }

    #[test]
    fn ng19_aides_modulaires_expert_nul_et_salon_borne() {
        let raw = Controls {
            roll: 0.4,
            pitch: 0.1,
            rudder: -0.05,
            ..Default::default()
        };
        let exp = ModularAssists::expert().apply_runtime(raw, 0.25, None, fg_base::DVec3::ZERO);
        assert_eq!(exp, raw, "mode expert ne modifie aucune commande");

        let sal = ModularAssists::salon().apply_runtime(raw, 0.25, None, fg_base::DVec3::ZERO);
        assert!(sal.rudder > raw.rudder, "conjugaison active en salon");
        assert!(
            sal.pitch < raw.pitch,
            "rappel longitudinal doux quand nez haut"
        );
        assert_eq!(Difficulty::expert(), Difficulty::pilote());
    }
}
