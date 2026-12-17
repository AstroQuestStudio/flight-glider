//! Formation au remorquage depuis le siège du pilote **remorqueur** : métriques, note, remarques, scénarios.
//!
//! Ce module ne touche pas au cœur : il **observe** des [`Snapshot`] (un par pas) et en tire des mesures
//! ([`TowMetrics`]), puis un [`TowReport`] (note de 0 à 100 et remarques triées par gravité). Il ne modifie ni la
//! physique, ni les commandes, ni les empreintes de rejeu. Les [`TrainingScenario`] ne font que composer des
//! réglages qui existent déjà (`Scenario::remorque()`, `Conditions`, `TowSetup`, `Difficulty`).
//!
//! # Avertissement
//!
//! **Outil d'entraînement, pas une évaluation officielle.** La note ne dit rien de la sécurité réelle d'un remorquage
//! et ne remplace ni un instructeur, ni un examen. **Tous les seuils de ce module ([`TrainingThresholds`]) sont des
//! valeurs d'essai NON VÉRIFIÉES**, à valider avec les instructeurs de Corbas (questions dans
//! `docs/recherche/17-formation-remorquage.md`). Les maxima de pénalité, eux, ne sont que des choix de pondération.
//!
//! # Limites connues
//!
//! - La vitesse du remorqueur mesurée est sa **vitesse sol** (`TowSnapshot::tug_vel`) : l'IA du remorqueur régule sa
//!   vitesse par rapport au sol et ne subit pas le vent. Sa vitesse air n'existe pas encore dans le cœur.
//!   La traction du câble la fait baisser de 1 à 2 m/s en remorquage normal : l'écart à la vitesse visée n'est donc
//!   jamais nul, même pour un remorquage parfait.
//! - La position du planeur est celle de son centre de gravité, pas de son crochet de nez, et l'axe de référence est la
//!   trajectoire du remorqueur (sa vitesse), pas son sillage réel (non modélisé).

use std::collections::VecDeque;

use fg_atmo::Conditions;
use fg_base::DVec3;

use crate::difficulty::Difficulty;
use crate::tow::{TOW_SPEED, TowSetup, TowSnapshot, TowStatus, autopilot};
use crate::{Controls, Scenario, Sim, Snapshot, Status};

/// Rappel à afficher avec toute note.
pub const AVERTISSEMENT: &str = "Outil d'entraînement, pas une évaluation officielle : cette note ne mesure pas la sécurité réelle d'un remorquage, et tous ses seuils sont des valeurs d'essai non vérifiées.";

/// Fenêtre (s) sur laquelle on cherche les à-coups de tension et les variations brusques du taux de virage.
const FENETRE_S: f64 = 0.5;
/// Au-dessous de cette distance (m) le planeur est trop près du remorqueur pour que les angles aient un sens.
const DISTANCE_MIN_ANGLE: f64 = 5.0;
/// Taux de virage (rad/s) au-delà duquel on dit que le remorqueur « est en virage » (≈ 7° d'inclinaison à 110 km/h).
const TAUX_VIRAGE_EN_COURS: f64 = 0.04;

/// Seuil à deux niveaux : au-dessus de `avert` on signale, au-dessus de `grave` c'est grave.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seuil {
    pub avert: f64,
    pub grave: f64,
}

impl Seuil {
    pub const fn new(avert: f64, grave: f64) -> Self {
        Self { avert, grave }
    }

    /// Gravité de la valeur `v` : `None` sous le seuil d'avertissement.
    pub fn gravite(&self, v: f64) -> Option<Gravite> {
        if v >= self.grave {
            Some(Gravite::Grave)
        } else if v > self.avert {
            Some(Gravite::Attention)
        } else {
            None
        }
    }

    /// Part du maximum de pénalité (0 sous `avert`, 1 à `grave` et au-delà, linéaire entre les deux).
    pub fn part(&self, v: f64) -> f64 {
        let etendue = (self.grave - self.avert).max(1e-12);
        ((v - self.avert) / etendue).clamp(0.0, 1.0)
    }
}

/// Seuils d'évaluation. **NON VÉRIFIÉS** : valeurs d'essai, à valider avec les instructeurs de Corbas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrainingThresholds {
    /// Fraction du faible maillon au-dessus de laquelle le câble est « très tendu » (60 %) et « presque rompu » (90 %).
    pub tension_haute_frac: f64,
    pub tension_critique_frac: f64,
    /// Durée (s) au-dessus de 60 % du faible maillon.
    pub duree_tension_haute_s: Seuil,
    /// Durée (s) au-dessus de 90 % du faible maillon.
    pub duree_tension_critique_s: Seuil,
    /// Nombre de passages en câble mou.
    pub mous: Seuil,
    /// Nombre d'à-coups de tension (montée de plus de `choc_frac` du faible maillon en 0,5 s).
    pub chocs: Seuil,
    /// Fraction du faible maillon dont la tension doit monter en 0,5 s pour compter un à-coup.
    pub choc_frac: f64,
    /// Écart-type (m/s) de la vitesse verticale du remorqueur.
    pub ecart_type_montee: Seuil,
    /// Écart quadratique moyen (m/s) à la vitesse de remorquage visée.
    pub ecart_vitesse: Seuil,
    /// Inclinaison maximale (°) du remorqueur.
    pub inclinaison_deg: Seuil,
    /// Taux de virage maximal (°/s).
    pub taux_virage_deg_s: Seuil,
    /// Brutalité : variation maximale du taux de virage (°/s²), mesurée sur 0,5 s.
    pub brutalite_deg_s2: Seuil,
    /// Angle vertical (°) du planeur vu du remorqueur au-delà duquel il est en position haute (positif).
    pub angle_haut_deg: f64,
    /// Angle vertical (°) au-dessous duquel il est en position basse (négatif).
    pub angle_bas_deg: f64,
    /// Angle latéral (°) au-delà duquel il est à gauche ou à droite de l'axe.
    pub angle_lateral_deg: f64,
    /// Durée (s) en position haute, en position basse, hors de l'axe latéral.
    pub duree_haute_s: Seuil,
    pub duree_basse_s: Seuil,
    pub duree_laterale_s: Seuil,
    /// Largage prématuré : sous cette fraction de la hauteur de largage prévue.
    pub largage_premature_frac: f64,
    /// Mise en place (s) : pour un départ en l'air, les premières secondes (le planeur se cale derrière le remorqueur)
    /// ne comptent ni pour les à-coups, ni pour la position, ni pour la régularité. Sans effet au départ au sol.
    pub mise_en_place_s: f64,
}

impl Default for TrainingThresholds {
    /// **NON VÉRIFIÉ** : valeurs d'essai (`docs/recherche/17-formation-remorquage.md`).
    fn default() -> Self {
        Self {
            tension_haute_frac: 0.60,
            tension_critique_frac: 0.90,
            duree_tension_haute_s: Seuil::new(3.0, 10.0),
            duree_tension_critique_s: Seuil::new(0.5, 2.0),
            mous: Seuil::new(0.0, 3.0),
            chocs: Seuil::new(0.0, 3.0),
            choc_frac: 0.30,
            ecart_type_montee: Seuil::new(0.6, 1.2),
            ecart_vitesse: Seuil::new(3.0, 6.0),
            inclinaison_deg: Seuil::new(20.0, 30.0),
            taux_virage_deg_s: Seuil::new(6.0, 8.0),
            brutalite_deg_s2: Seuil::new(3.5, 9.0),
            angle_haut_deg: 5.0,
            angle_bas_deg: -3.0,
            angle_lateral_deg: 8.0,
            duree_haute_s: Seuil::new(3.0, 8.0),
            duree_basse_s: Seuil::new(1.0, 4.0),
            duree_laterale_s: Seuil::new(4.0, 10.0),
            largage_premature_frac: 0.5,
            mise_en_place_s: 5.0,
        }
    }
}

/// Réglages du formateur : ce qu'il faut connaître du remorquage observé.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrainerConfig {
    /// Tension de rupture du faible maillon (N).
    pub faible_maillon_n: f64,
    /// Vitesse de remorquage visée (m/s).
    pub vitesse_visee: f64,
    /// Hauteur de largage prévue au-dessus du sol (m).
    pub largage_prevu_agl: f64,
    pub seuils: TrainingThresholds,
}

impl TrainerConfig {
    /// Réglages déduits d'un `TowSetup` (faible maillon, hauteur de largage), à la vitesse de remorquage du cœur.
    pub fn pour(setup: &TowSetup) -> Self {
        Self {
            faible_maillon_n: setup.weak_link_n,
            vitesse_visee: TOW_SPEED,
            largage_prevu_agl: setup.release_agl,
            seuils: TrainingThresholds::default(),
        }
    }
}

/// Zone verticale du planeur vu du remorqueur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoneVerticale {
    Haute,
    DansLAxe,
    Basse,
}

/// Zone latérale du planeur vu du remorqueur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoneLaterale {
    Gauche,
    DansLAxe,
    Droite,
}

/// Comment le remorquage s'est terminé (ou non).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Largage {
    /// Câble encore en place à la fin de l'observation.
    EnCours,
    /// Largué par la commande de largage (le planeur).
    Propre,
    /// Largué sans commande : largage automatique du remorqueur trop haut.
    Automatique,
    /// Faible maillon rompu : la traction a dépassé sa résistance.
    RuptureFaibleMaillon,
}

/// Mesures brutes d'un remorquage. Aucune n'est un jugement : les jugements sont dans [`TowReport`].
#[derive(Clone, Debug, PartialEq)]
pub struct TowMetrics {
    /// Durée du remorquage câble en place (s) : du premier pas observé au largage, à la rupture ou à la fin.
    pub duree_s: f64,
    /// Durée totale observée (s), largage compris.
    pub observe_s: f64,
    /// Pas ignorés parce que l'instantané contenait une valeur non finie ou un `dt` invalide.
    pub pas_ignores: u32,
    // (a) Tension du câble.
    pub tension_max_n: f64,
    pub tension_max_frac: f64,
    pub s_tension_haute: f64,
    pub s_tension_critique: f64,
    pub passages_mous: u32,
    pub chocs: u32,
    // (b) Régularité de la montée.
    pub montee_moyenne_ms: f64,
    pub montee_ecart_type_ms: f64,
    // (c) Régularité de la vitesse.
    pub vitesse_moyenne_ms: f64,
    pub vitesse_ecart_quadratique_ms: f64,
    // (d) Virages.
    pub taux_virage_max_rad_s: f64,
    pub inclinaison_max_deg: f64,
    /// Variation maximale du taux de virage sur 0,5 s (rad/s²).
    pub brutalite_max_rad_s2: f64,
    /// Durée (s) passée en virage (taux > 0,04 rad/s).
    pub s_en_virage: f64,
    // (e) Position du planeur vu du remorqueur.
    pub s_haute: f64,
    pub s_basse: f64,
    pub s_axe_vertical: f64,
    pub s_gauche: f64,
    pub s_droite: f64,
    pub s_axe_lateral: f64,
    pub s_haute_en_virage: f64,
    pub s_basse_en_virage: f64,
    pub angle_haut_max_deg: f64,
    pub angle_bas_max_deg: f64,
    pub angle_lateral_max_deg: f64,
    // (f) Largage.
    pub largage: Largage,
    /// Hauteur au-dessus du sol (m) du planeur au largage ou à la rupture.
    pub largage_agl_m: Option<f64>,
    /// Instant (s depuis le début de l'observation) du largage ou de la rupture.
    pub largage_t_s: Option<f64>,
    pub collision: bool,
    pub panne_remorqueur_vue: bool,
}

impl TowMetrics {
    fn vide() -> Self {
        Self {
            duree_s: 0.0,
            observe_s: 0.0,
            pas_ignores: 0,
            tension_max_n: 0.0,
            tension_max_frac: 0.0,
            s_tension_haute: 0.0,
            s_tension_critique: 0.0,
            passages_mous: 0,
            chocs: 0,
            montee_moyenne_ms: 0.0,
            montee_ecart_type_ms: 0.0,
            vitesse_moyenne_ms: 0.0,
            vitesse_ecart_quadratique_ms: 0.0,
            taux_virage_max_rad_s: 0.0,
            inclinaison_max_deg: 0.0,
            brutalite_max_rad_s2: 0.0,
            s_en_virage: 0.0,
            s_haute: 0.0,
            s_basse: 0.0,
            s_axe_vertical: 0.0,
            s_gauche: 0.0,
            s_droite: 0.0,
            s_axe_lateral: 0.0,
            s_haute_en_virage: 0.0,
            s_basse_en_virage: 0.0,
            angle_haut_max_deg: 0.0,
            angle_bas_max_deg: 0.0,
            angle_lateral_max_deg: 0.0,
            largage: Largage::EnCours,
            largage_agl_m: None,
            largage_t_s: None,
            collision: false,
            panne_remorqueur_vue: false,
        }
    }
}

/// Angles du planeur vus du remorqueur, dans le repère de sa trajectoire : (vertical, latéral) en degrés.
/// Vertical positif = planeur au-dessus de la trajectoire du remorqueur (position haute) ; latéral positif = à gauche.
/// `None` si le planeur est à moins de 5 m derrière le remorqueur (angles sans signification) ou si les données sont
/// invalides.
pub fn angles_planeur_vu_du_remorqueur(glider_pos: DVec3, tow: &TowSnapshot) -> Option<(f64, f64)> {
    let v = tow.tug_vel;
    let vh = v.truncate().length();
    if !(v.is_finite() && glider_pos.is_finite() && tow.tug_pos.is_finite()) || vh < 1.0 {
        return None;
    }
    let psi = v.y.atan2(v.x);
    let gamma = v.z.atan2(vh);
    let f = DVec3::new(
        gamma.cos() * psi.cos(),
        gamma.cos() * psi.sin(),
        gamma.sin(),
    );
    let gauche = DVec3::new(-psi.sin(), psi.cos(), 0.0);
    let haut = f.cross(gauche);
    let rel = glider_pos - tow.tug_pos;
    let derriere = -rel.dot(f);
    if derriere < DISTANCE_MIN_ANGLE {
        return None;
    }
    let vertical = rel.dot(haut).atan2(derriere).to_degrees();
    let lateral = rel.dot(gauche).atan2(derriere).to_degrees();
    Some((vertical, lateral))
}

/// Valeur finie, ou zéro : le rapport ne contient jamais de NaN.
fn fini(v: f64) -> f64 {
    if v.is_finite() { v } else { 0.0 }
}

/// Différence d'angles ramenée dans ]−π, π].
fn ecart_angle(a: f64, b: f64) -> f64 {
    (a - b + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI
}

/// Moyenne et variance en une passe (Welford), déterministe.
#[derive(Clone, Copy, Debug, Default)]
struct Welford {
    n: u64,
    moyenne: f64,
    m2: f64,
}

impl Welford {
    fn ajoute(&mut self, x: f64) {
        self.n += 1;
        let d = x - self.moyenne;
        self.moyenne += d / self.n as f64;
        self.m2 += d * (x - self.moyenne);
    }
    fn ecart_type(&self) -> f64 {
        if self.n < 2 {
            0.0
        } else {
            (self.m2 / self.n as f64).max(0.0).sqrt()
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EtatCable {
    Inconnu,
    Tendu,
    Mou,
}

/// Observe un remorquage pas à pas et calcule les métriques de la prestation du pilote remorqueur.
#[derive(Clone, Debug)]
pub struct TowTrainer {
    cfg: TrainerConfig,
    m: TowMetrics,
    horloge: f64,
    montee: Welford,
    somme_carre_vitesse: f64,
    vitesse: Welford,
    etat_cable: EtatCable,
    choc_en_cours: bool,
    tensions: VecDeque<(f64, f64)>,
    taux: VecDeque<(f64, f64)>,
    cap_prec: Option<f64>,
    echantillons_air: u64,
    /// Départ en l'air : les premières secondes sont une mise en place (décidé au premier pas observé).
    mise_en_place: Option<bool>,
}

impl TowTrainer {
    pub fn new(cfg: TrainerConfig) -> Self {
        Self {
            cfg,
            m: TowMetrics::vide(),
            horloge: 0.0,
            montee: Welford::default(),
            somme_carre_vitesse: 0.0,
            vitesse: Welford::default(),
            etat_cable: EtatCable::Inconnu,
            choc_en_cours: false,
            tensions: VecDeque::new(),
            taux: VecDeque::new(),
            cap_prec: None,
            echantillons_air: 0,
            mise_en_place: None,
        }
    }

    /// Formateur réglé d'après un `TowSetup`.
    pub fn pour(setup: &TowSetup) -> Self {
        Self::new(TrainerConfig::pour(setup))
    }

    pub fn config(&self) -> &TrainerConfig {
        &self.cfg
    }

    /// Mesures accumulées jusqu'ici.
    pub fn metriques(&self) -> &TowMetrics {
        &self.m
    }

    /// Zone verticale d'un angle (°), d'après les seuils.
    pub fn zone_verticale(&self, angle_deg: f64) -> ZoneVerticale {
        if angle_deg > self.cfg.seuils.angle_haut_deg {
            ZoneVerticale::Haute
        } else if angle_deg < self.cfg.seuils.angle_bas_deg {
            ZoneVerticale::Basse
        } else {
            ZoneVerticale::DansLAxe
        }
    }

    /// Zone latérale d'un angle (°), d'après les seuils.
    pub fn zone_laterale(&self, angle_deg: f64) -> ZoneLaterale {
        if angle_deg > self.cfg.seuils.angle_lateral_deg {
            ZoneLaterale::Gauche
        } else if angle_deg < -self.cfg.seuils.angle_lateral_deg {
            ZoneLaterale::Droite
        } else {
            ZoneLaterale::DansLAxe
        }
    }

    /// Observe un pas. `dt` : durée du pas (s). Les instantanés sans remorquage sont ignorés ; ceux qui contiennent une
    /// valeur non finie sont comptés dans `pas_ignores` et n'entrent dans aucune statistique.
    pub fn observe(&mut self, snap: &Snapshot, dt: f64) {
        let Some(tow) = snap.tow else { return };
        let sain = dt.is_finite()
            && dt > 0.0
            && snap.pos.is_finite()
            && snap.vel.is_finite()
            && snap.airspeed.is_finite()
            && snap.agl.is_finite()
            && tow.tug_pos.is_finite()
            && tow.tug_vel.is_finite()
            && tow.tug_heading.is_finite()
            && tow.tug_bank.is_finite()
            && tow.tension.is_finite();
        if !sain {
            self.m.pas_ignores += 1;
            return;
        }
        self.horloge += dt;
        self.m.observe_s += dt;
        if snap.status == Status::Crashed && snap.failure == Some(fg_vol::rigid::Failure::Collision)
        {
            self.m.collision = true;
        }
        self.m.panne_remorqueur_vue |= tow.tug_failed;

        if self.m.largage == Largage::EnCours {
            match tow.status {
                TowStatus::Attached => {}
                TowStatus::Released => {
                    self.m.largage = if snap.controls.release > 0.5 {
                        Largage::Propre
                    } else {
                        Largage::Automatique
                    };
                    self.m.largage_agl_m = Some(snap.agl);
                    self.m.largage_t_s = Some(self.horloge);
                }
                TowStatus::Broken => {
                    self.m.largage = Largage::RuptureFaibleMaillon;
                    self.m.largage_agl_m = Some(snap.agl);
                    self.m.largage_t_s = Some(self.horloge);
                }
            }
        }
        if tow.status != TowStatus::Attached {
            return;
        }
        let en_l_air = *self.mise_en_place.get_or_insert(!tow.tug_on_runway);
        let en_grace = en_l_air && self.m.duree_s < self.cfg.seuils.mise_en_place_s;
        self.m.duree_s += dt;
        self.observe_cable(&tow, dt, en_grace);
        if !tow.tug_on_runway {
            self.observe_vol(snap, &tow, dt, en_grace);
        } else {
            self.cap_prec = None;
            self.taux.clear();
        }
    }

    fn observe_cable(&mut self, tow: &TowSnapshot, dt: f64, en_grace: bool) {
        let s = self.cfg.seuils;
        let wl = self.cfg.faible_maillon_n.max(1.0);
        let t = tow.tension.max(0.0);
        let frac = t / wl;
        self.m.tension_max_n = self.m.tension_max_n.max(t);
        self.m.tension_max_frac = self.m.tension_max_frac.max(frac);
        if frac > s.tension_haute_frac {
            self.m.s_tension_haute += dt;
        }
        if frac > s.tension_critique_frac {
            self.m.s_tension_critique += dt;
        }
        // Mou : la tension retombe presque à zéro après avoir été établie ; on se réarme dès qu'elle revient.
        if frac > 0.12 {
            self.etat_cable = EtatCable::Tendu;
        } else if frac < 0.03 && self.etat_cable == EtatCable::Tendu {
            self.etat_cable = EtatCable::Mou;
            if !en_grace {
                self.m.passages_mous += 1;
            }
        }
        // À-coup : montée rapide de la tension dans la fenêtre glissante, comptée une fois par à-coup.
        self.tensions.push_back((self.horloge, t));
        while self
            .tensions
            .front()
            .is_some_and(|&(h, _)| self.horloge - h > FENETRE_S)
        {
            self.tensions.pop_front();
        }
        let mini = self
            .tensions
            .iter()
            .map(|&(_, v)| v)
            .fold(f64::INFINITY, f64::min);
        let montee = t - mini;
        if montee > s.choc_frac * wl {
            if !self.choc_en_cours {
                self.choc_en_cours = true;
                if !en_grace {
                    self.m.chocs += 1;
                }
            }
        } else if montee < 0.5 * s.choc_frac * wl {
            self.choc_en_cours = false;
        }
    }

    fn observe_vol(&mut self, snap: &Snapshot, tow: &TowSnapshot, dt: f64, en_grace: bool) {
        // (b) montée et (c) vitesse : vitesse sol du remorqueur (son IA régule sa vitesse sol, pas sa vitesse air).
        let vitesse = tow.tug_vel.length();
        if !en_grace {
            self.montee.ajoute(tow.tug_vel.z);
            self.vitesse.ajoute(vitesse);
            let ecart = vitesse - self.cfg.vitesse_visee;
            self.somme_carre_vitesse += ecart * ecart;
            self.echantillons_air += 1;
        }

        // (d) virages : taux déduit du cap du remorqueur, brutalité sur la fenêtre glissante.
        let taux = match self.cap_prec {
            Some(prec) => ecart_angle(tow.tug_heading, prec) / dt,
            None => 0.0,
        };
        self.cap_prec = Some(tow.tug_heading);
        self.m.taux_virage_max_rad_s = self.m.taux_virage_max_rad_s.max(taux.abs());
        self.m.inclinaison_max_deg = self
            .m
            .inclinaison_max_deg
            .max(tow.tug_bank.abs().to_degrees());
        self.taux.push_back((self.horloge, taux));
        while self
            .taux
            .front()
            .is_some_and(|&(h, _)| self.horloge - h > FENETRE_S)
        {
            self.taux.pop_front();
        }
        if let Some(&(h0, r0)) = self.taux.front() {
            let span = self.horloge - h0;
            if span >= 0.8 * FENETRE_S {
                self.m.brutalite_max_rad_s2 =
                    self.m.brutalite_max_rad_s2.max((taux - r0).abs() / span);
            }
        }
        let en_virage = taux.abs() > TAUX_VIRAGE_EN_COURS;
        if en_virage {
            self.m.s_en_virage += dt;
        }

        // (e) position du planeur vu du remorqueur.
        let angles = if en_grace {
            None
        } else {
            angles_planeur_vu_du_remorqueur(snap.pos, tow)
        };
        if let Some((vert, lat)) = angles {
            match self.zone_verticale(vert) {
                ZoneVerticale::Haute => {
                    self.m.s_haute += dt;
                    if en_virage {
                        self.m.s_haute_en_virage += dt;
                    }
                }
                ZoneVerticale::Basse => {
                    self.m.s_basse += dt;
                    if en_virage {
                        self.m.s_basse_en_virage += dt;
                    }
                }
                ZoneVerticale::DansLAxe => self.m.s_axe_vertical += dt,
            }
            match self.zone_laterale(lat) {
                ZoneLaterale::Gauche => self.m.s_gauche += dt,
                ZoneLaterale::Droite => self.m.s_droite += dt,
                ZoneLaterale::DansLAxe => self.m.s_axe_lateral += dt,
            }
            self.m.angle_haut_max_deg = self.m.angle_haut_max_deg.max(vert);
            self.m.angle_bas_max_deg = self.m.angle_bas_max_deg.max(-vert);
            self.m.angle_lateral_max_deg = self.m.angle_lateral_max_deg.max(lat.abs());
        }
    }

    /// Métriques à l'instant présent, avec les statistiques finales (écarts-types) calculées.
    pub fn metriques_finales(&self) -> TowMetrics {
        let mut m = self.m.clone();
        m.montee_moyenne_ms = fini(self.montee.moyenne);
        m.montee_ecart_type_ms = fini(self.montee.ecart_type());
        m.vitesse_moyenne_ms = fini(self.vitesse.moyenne);
        m.vitesse_ecart_quadratique_ms = if self.echantillons_air > 0 {
            fini((self.somme_carre_vitesse / self.echantillons_air as f64).sqrt())
        } else {
            0.0
        };
        m
    }

    /// Note et remarques, d'après ce qui a été observé jusqu'ici.
    pub fn rapport(&self) -> TowReport {
        TowReport::depuis(self.metriques_finales(), &self.cfg)
    }
}

/// Gravité d'une remarque, de la moins grave à la plus grave.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Gravite {
    /// Information ou satisfecit.
    Info,
    Attention,
    Grave,
    Critique,
}

/// Une remarque en français clair, avec la pénalité qu'elle a coûtée à la note.
#[derive(Clone, Debug, PartialEq)]
pub struct Remarque {
    pub gravite: Gravite,
    pub texte: String,
    /// Points retirés à la note (0 pour une information).
    pub penalite: f64,
}

/// Résultat d'une séance : note de 0 à 100, remarques triées de la plus grave à la moins grave, mesures.
#[derive(Clone, Debug, PartialEq)]
pub struct TowReport {
    /// Note globale, de 0 à 100 (arrondie au dixième).
    pub note: f64,
    pub remarques: Vec<Remarque>,
    pub metriques: TowMetrics,
    pub avertissement: &'static str,
}

impl TowReport {
    /// Construit la note et les remarques d'après les mesures et les seuils de `cfg`.
    pub fn depuis(m: TowMetrics, cfg: &TrainerConfig) -> Self {
        let s = cfg.seuils;
        let mut r: Vec<Remarque> = Vec::new();
        let alerte = std::cell::Cell::new(false);
        let mut ajoute = |gravite: Gravite, texte: String, penalite: f64| {
            if gravite > Gravite::Info {
                alerte.set(true);
            }
            r.push(Remarque {
                gravite,
                texte,
                penalite: fini(penalite).max(0.0),
            });
        };

        if m.observe_s <= 0.0 {
            ajoute(
                Gravite::Grave,
                "Aucun remorquage observé : pas de note.".to_string(),
                100.0,
            );
        }

        // (a) Câble.
        if let Some(g) = s.duree_tension_haute_s.gravite(m.s_tension_haute) {
            ajoute(
                g,
                format!(
                    "Câble trop tendu {:.0} s (au-dessus de {:.0} % du faible maillon)",
                    m.s_tension_haute,
                    100.0 * s.tension_haute_frac
                ),
                12.0 * s.duree_tension_haute_s.part(m.s_tension_haute),
            );
        }
        if let Some(g) = s.duree_tension_critique_s.gravite(m.s_tension_critique) {
            ajoute(
                g,
                format!(
                    "Câble presque à la rupture {:.1} s (au-dessus de {:.0} % du faible maillon, pic à {:.0} N)",
                    m.s_tension_critique,
                    100.0 * s.tension_critique_frac,
                    m.tension_max_n
                ),
                15.0 * s.duree_tension_critique_s.part(m.s_tension_critique),
            );
        }
        if let Some(g) = s.mous.gravite(f64::from(m.passages_mous)) {
            ajoute(
                g,
                format!(
                    "Câble mou {} fois : le planeur risque de rattraper le remorqueur",
                    m.passages_mous
                ),
                8.0 * s.mous.part(f64::from(m.passages_mous)),
            );
        }
        if let Some(g) = s.chocs.gravite(f64::from(m.chocs)) {
            ajoute(
                g,
                format!(
                    "{} {} de câble (tension qui monte d'un coup)",
                    m.chocs,
                    if m.chocs > 1 { "à-coups" } else { "à-coup" }
                ),
                8.0 * s.chocs.part(f64::from(m.chocs)),
            );
        }
        // (b) et (c) Régularité.
        if let Some(g) = s.ecart_type_montee.gravite(m.montee_ecart_type_ms) {
            ajoute(
                g,
                format!(
                    "Montée irrégulière : la vitesse verticale varie de {:.1} m/s (écart-type)",
                    m.montee_ecart_type_ms
                ),
                8.0 * s.ecart_type_montee.part(m.montee_ecart_type_ms),
            );
        }
        if let Some(g) = s.ecart_vitesse.gravite(m.vitesse_ecart_quadratique_ms) {
            ajoute(
                g,
                format!(
                    "Vitesse irrégulière : {:.0} km/h d'écart moyen à la vitesse visée de {:.0} km/h",
                    m.vitesse_ecart_quadratique_ms * 3.6,
                    cfg.vitesse_visee * 3.6
                ),
                8.0 * s.ecart_vitesse.part(m.vitesse_ecart_quadratique_ms),
            );
        }
        // (d) Virages.
        let incl = m.inclinaison_max_deg;
        let taux = m.taux_virage_max_rad_s.to_degrees();
        let part_serre = s
            .inclinaison_deg
            .part(incl)
            .max(s.taux_virage_deg_s.part(taux));
        let grav_serre = [
            s.inclinaison_deg.gravite(incl),
            s.taux_virage_deg_s.gravite(taux),
        ]
        .into_iter()
        .flatten()
        .max();
        if let Some(g) = grav_serre {
            let mut t = format!("Virage trop serré ({incl:.0}° d'inclinaison, {taux:.1}°/s)");
            let mut positions = Vec::new();
            if m.s_haute_en_virage >= 0.5 {
                positions.push(format!(
                    "en position haute {:.0} s",
                    m.s_haute_en_virage.max(1.0)
                ));
            }
            if m.s_basse_en_virage >= 0.5 {
                positions.push(format!(
                    "en position basse {:.0} s",
                    m.s_basse_en_virage.max(1.0)
                ));
            }
            if !positions.is_empty() {
                t.push_str(&format!(
                    " : le planeur est passé {}",
                    positions.join(" et ")
                ));
            }
            ajoute(g, t, 10.0 * part_serre);
        }
        let brut = m.brutalite_max_rad_s2.to_degrees();
        if let Some(g) = s.brutalite_deg_s2.gravite(brut) {
            ajoute(
                g,
                format!(
                    "Virage brutal : le taux de virage a varié de {brut:.0}°/s par seconde (entrer et sortir des virages progressivement)"
                ),
                12.0 * s.brutalite_deg_s2.part(brut),
            );
        }
        // (e) Position du planeur.
        if let Some(g) = s.duree_haute_s.gravite(m.s_haute) {
            ajoute(
                g,
                format!(
                    "Planeur en position haute {:.0} s (jusqu'à {:.0}° au-dessus de votre trajectoire) : risque de relever votre queue",
                    m.s_haute, m.angle_haut_max_deg
                ),
                10.0 * s.duree_haute_s.part(m.s_haute),
            );
        }
        if let Some(g) = s.duree_basse_s.gravite(m.s_basse) {
            ajoute(
                g,
                format!(
                    "Planeur en position basse {:.0} s (jusqu'à {:.0}° sous votre trajectoire) : risque de faire piquer votre queue",
                    m.s_basse, m.angle_bas_max_deg
                ),
                12.0 * s.duree_basse_s.part(m.s_basse),
            );
        }
        let lateral = m.s_gauche + m.s_droite;
        if let Some(g) = s.duree_laterale_s.gravite(lateral) {
            ajoute(
                g,
                format!(
                    "Planeur hors de l'axe à {} {:.0} s (jusqu'à {:.0}°)",
                    if m.s_gauche >= m.s_droite {
                        "gauche"
                    } else {
                        "droite"
                    },
                    lateral,
                    m.angle_lateral_max_deg
                ),
                6.0 * s.duree_laterale_s.part(lateral),
            );
        }
        // (f) Largage et accidents.
        if m.collision {
            ajoute(
                Gravite::Critique,
                "Collision entre le planeur et le remorqueur".to_string(),
                60.0,
            );
        }
        let h = m.largage_agl_m.unwrap_or(0.0);
        match m.largage {
            Largage::Propre => {
                if h < s.largage_premature_frac * cfg.largage_prevu_agl {
                    ajoute(
                        Gravite::Attention,
                        format!(
                            "Largage propre à {h:.0} m, avant la hauteur prévue de {:.0} m : remorquage interrompu, note partielle",
                            cfg.largage_prevu_agl
                        ),
                        0.0,
                    );
                } else {
                    ajoute(Gravite::Info, format!("Largage propre à {h:.0} m"), 0.0);
                }
            }
            Largage::Automatique => ajoute(
                Gravite::Info,
                format!("Largage automatique du remorqueur à {h:.0} m"),
                0.0,
            ),
            Largage::RuptureFaibleMaillon => ajoute(
                Gravite::Grave,
                format!(
                    "Rupture du faible maillon à {h:.0} m (traction de {:.0} N pour {:.0} N)",
                    m.tension_max_n, cfg.faible_maillon_n
                ),
                35.0,
            ),
            Largage::EnCours => {
                if m.observe_s > 0.0 {
                    ajoute(
                        Gravite::Info,
                        format!(
                            "Remorquage en cours à la fin de l'observation ({:.0} s)",
                            m.duree_s
                        ),
                        0.0,
                    );
                }
            }
        }
        if m.panne_remorqueur_vue {
            ajoute(
                Gravite::Info,
                "Panne moteur du remorqueur simulée pendant la séance".to_string(),
                0.0,
            );
        }
        if m.pas_ignores > 0 {
            ajoute(
                Gravite::Info,
                format!("{} pas ignorés (données invalides)", m.pas_ignores),
                0.0,
            );
        }
        if !alerte.get() && m.observe_s > 0.0 {
            ajoute(
                Gravite::Info,
                "Remorquage régulier : aucune alerte".to_string(),
                0.0,
            );
        }

        // Tri stable : plus grave d'abord, puis plus coûteux d'abord.
        r.sort_by(|a, b| {
            b.gravite
                .cmp(&a.gravite)
                .then(b.penalite.total_cmp(&a.penalite))
        });
        let total: f64 = r.iter().map(|x| x.penalite).sum();
        let note = ((100.0 - total).clamp(0.0, 100.0) * 10.0).round() / 10.0;
        Self {
            note,
            remarques: r,
            metriques: m,
            avertissement: AVERTISSEMENT,
        }
    }

    /// Texte prêt à afficher : note, remarques, avertissement.
    pub fn texte(&self) -> String {
        let mut t = format!("Note : {:.0} / 100\n", self.note);
        for x in &self.remarques {
            t.push_str(&format!("- [{:?}] {}\n", x.gravite, x.texte));
        }
        t.push_str(self.avertissement);
        t
    }
}

/// Scénarios de formation. Chacun est un `Scenario` du cœur plus, éventuellement, des événements scriptés sur les
/// commandes (largage du planeur, baisse de gaz du remorqueur) : le cœur n'est pas modifié.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrainingScenario {
    /// Belle journée, remorquage normal.
    Standard,
    /// Vent de 8 m/s (≈ 15 kt) perpendiculaire à la piste.
    VentDeTravers,
    /// Air agité (turbulence ×1,5, w* de 2,5 m/s au lieu de 2).
    Turbulence,
    /// Faible maillon réduit à 4 kN dans une forte turbulence : le câble casse vers 29 s.
    RuptureDuFaibleMaillon,
    /// Le planeur largue tout seul, trop bas (à 25 s).
    LargagePrematureDuPlaneur,
    /// Le remorqueur perd brièvement de la puissance (gaz à 70 % pendant 4 s à partir de 20 s) : le câble se détend.
    CableMou,
}

/// Événements scriptés d'un scénario, en secondes depuis le début du remorquage.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ScriptedEvents {
    /// Le planeur tire la poignée de largage à cet instant.
    pub glider_release_at_s: Option<f64>,
    /// Baisse de gaz du remorqueur : (début, durée, gaz entre 0 et 1). Passe par la commande `tug_throttle` existante.
    pub tug_throttle_dip: Option<(f64, f64, f64)>,
}

impl ScriptedEvents {
    /// Applique les événements aux commandes de l'instant `t` (s depuis le début du remorquage).
    pub fn apply(&self, t: f64, c: &mut Controls) {
        if self.glider_release_at_s.is_some_and(|at| t >= at) {
            c.release = 1.0;
        }
        if let Some((debut, duree, gaz)) = self.tug_throttle_dip
            && t >= debut
            && t < debut + duree
        {
            c.tug_throttle = gaz;
        }
    }
}

impl TrainingScenario {
    pub const TOUS: [TrainingScenario; 6] = [
        Self::Standard,
        Self::VentDeTravers,
        Self::Turbulence,
        Self::RuptureDuFaibleMaillon,
        Self::LargagePrematureDuPlaneur,
        Self::CableMou,
    ];

    pub fn nom(&self) -> &'static str {
        match self {
            Self::Standard => "Remorquage standard",
            Self::VentDeTravers => "Vent de travers",
            Self::Turbulence => "Turbulence",
            Self::RuptureDuFaibleMaillon => "Rupture du faible maillon",
            Self::LargagePrematureDuPlaneur => "Largage prématuré du planeur",
            Self::CableMou => "Câble mou",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            Self::Standard => {
                "Belle journée, Commodore 180, câble de 60 m : tenir la vitesse et la montée."
            }
            Self::VentDeTravers => {
                "Vent de 8 m/s perpendiculaire à la piste : garder l'axe et ne pas déporter le planeur."
            }
            Self::Turbulence => "Air très agité : rester régulier malgré les rafales.",
            Self::RuptureDuFaibleMaillon => {
                "Faible maillon à 4 000 N dans une forte turbulence : le câble casse vers 29 s ; que faire ensuite ?"
            }
            Self::LargagePrematureDuPlaneur => {
                "Le planeur largue à 25 s, bien trop bas : le remorqueur doit dégager proprement."
            }
            Self::CableMou => {
                "Baisse de puissance du remorqueur : le câble se détend, puis se retend."
            }
        }
    }

    /// Panne ou événement demandé qui n'existe pas dans le cœur, et comment ce scénario le remplace. Rien n'est inventé
    /// dans `fg-vol` : voir `docs/PLAN-ULTIME.md` §7.2.
    pub fn a_faire(&self) -> Option<&'static str> {
        match self {
            Self::RuptureDuFaibleMaillon => Some(
                "À faire : basculer cette leçon sur `TowSetup::rope_break_at_s` (rupture à un instant donné, disponible dans le cœur) ; changer le scénario change son empreinte et ses mentions. Pour l'instant : faible maillon réduit à 4 kN dans une forte turbulence, qui casse à la première rafale assez forte.",
            ),
            Self::LargagePrematureDuPlaneur => Some(
                "À faire : un vrai pilote de planeur à IA qui largue par erreur (raisons, hésitation). Remplacé par une commande de largage scriptée.",
            ),
            Self::CableMou => Some(
                "À faire : panne de câble mou propre au cœur (rupture partielle, nœud, vent arrière). Remplacée par une baisse de gaz scriptée du remorqueur.",
            ),
            _ => None,
        }
    }

    /// Durée conseillée (s) de la séance.
    pub fn duree_s(&self) -> f64 {
        match self {
            Self::Standard | Self::VentDeTravers | Self::Turbulence => 90.0,
            Self::RuptureDuFaibleMaillon | Self::LargagePrematureDuPlaneur => 60.0,
            Self::CableMou => 75.0,
        }
    }

    /// Le `Scenario` du cœur : remorquage de base (`Scenario::remorque()`), planeur à IA avec coordination automatique du
    /// palonnier (le pilote automatique ne commande pas les pédales), réglages propres au scénario.
    pub fn scenario(&self) -> Scenario {
        let base = Scenario {
            difficulty: Difficulty {
                auto_rudder: true,
                ..Difficulty::pilote()
            },
            ..Scenario::remorque()
        };
        match self {
            Self::Standard | Self::LargagePrematureDuPlaneur | Self::CableMou => base,
            Self::VentDeTravers => {
                // Perpendiculaire à la piste, quel que soit son cap (0 = est, π/2 = nord).
                let (s, c) = base.start_heading.sin_cos();
                Scenario {
                    conditions: Conditions {
                        wind: (-8.0 * s, 8.0 * c),
                        ..base.conditions
                    },
                    ..base
                }
            }
            Self::Turbulence => Scenario {
                conditions: Conditions {
                    turbulence: 1.5,
                    wstar: 2.5,
                    ..base.conditions
                },
                ..base
            },
            // Le faible maillon n'a pas de panne propre dans le cœur : on le réduit à 4 kN (au lieu de 6) dans une forte
            // turbulence ; la rafale qui le casse arrive vers 29 s (valeur mesurée, graine du scénario de base).
            // Mesuré : à 2,5 kN le câble casse dès le premier pas (à-coup de mise en tension), à 3 kN il tient.
            Self::RuptureDuFaibleMaillon => Scenario {
                conditions: Conditions {
                    turbulence: 2.0,
                    wstar: 3.0,
                    ..base.conditions
                },
                tow: Some(TowSetup {
                    weak_link_n: 4_000.0,
                    ..TowSetup::commodore()
                }),
                ..base
            },
        }
    }

    pub fn evenements(&self) -> ScriptedEvents {
        match self {
            Self::LargagePrematureDuPlaneur => ScriptedEvents {
                glider_release_at_s: Some(25.0),
                ..ScriptedEvents::default()
            },
            Self::CableMou => ScriptedEvents {
                tug_throttle_dip: Some((20.0, 4.0, 0.7)),
                ..ScriptedEvents::default()
            },
            _ => ScriptedEvents::default(),
        }
    }

    /// Formateur réglé pour ce scénario.
    pub fn formateur(&self) -> TowTrainer {
        match self.scenario().tow {
            Some(setup) => TowTrainer::pour(&setup),
            None => TowTrainer::pour(&TowSetup::commodore()),
        }
    }

    /// Fait voler le scénario `secondes` : planeur à IA ([`autopilot`]), événements scriptés, puis les commandes du
    /// remorqueur données par `remorqueur(t, snapshot, commandes)` (`t` en secondes depuis le début). Renvoie le rapport.
    pub fn vole(
        &self,
        secondes: f64,
        mut remorqueur: impl FnMut(f64, &Snapshot, &mut Controls),
    ) -> TowReport {
        let mut sim = Sim::new(self.scenario());
        let mut formateur = self.formateur();
        let evenements = self.evenements();
        let pas = (secondes * fg_base::DT.recip()).max(0.0) as usize;
        let t0 = sim.time();
        for _ in 0..pas {
            let t = sim.time() - t0;
            let snap = sim.snapshot();
            let mut c = autopilot(&snap);
            evenements.apply(t, &mut c);
            remorqueur(t, &snap, &mut c);
            sim.set_controls(c);
            sim.step();
            formateur.observe(&sim.snapshot(), fg_base::DT);
            if sim.snapshot().status != Status::Flying {
                break;
            }
        }
        formateur.rapport()
    }
}

/// État d'un point de checklist d'avant-vol (NG-21).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChecklistItemState {
    Pending,
    Checked,
    Fault,
}

/// Checklist réelle d'avant-vol / pré-décollage pilotée par l'état du simulateur (NG-21).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreFlightChecklist {
    /// Gouvernes libres : validé seulement quand le pilote a vraiment déplacé chacun des trois axes. Le harnais n'est
    /// pas mesurable par le simulateur : il reste une case à cocher soi-même dans le briefing (CA-07).
    pub controls_free: ChecklistItemState,
    /// Aérofreins **fermés** (position lue) : le simulateur ne modélise pas le verrou, il ne peut donc pas dire « verrouillés ».
    pub airbrakes_closed: ChecklistItemState,
    pub altimeter_qnh_checked: ChecklistItemState,
    pub radio_master_on: ChecklistItemState,
    pub tow_hook_checked: ChecklistItemState,
    pub roll_moved: bool,
    pub pitch_moved: bool,
    pub rudder_moved: bool,
    pub qnh_adjusted: bool,
}

impl Default for PreFlightChecklist {
    fn default() -> Self {
        Self {
            controls_free: ChecklistItemState::Pending,
            airbrakes_closed: ChecklistItemState::Pending,
            altimeter_qnh_checked: ChecklistItemState::Pending,
            radio_master_on: ChecklistItemState::Pending,
            tow_hook_checked: ChecklistItemState::Pending,
            roll_moved: false,
            pitch_moved: false,
            rudder_moved: false,
            qnh_adjusted: false,
        }
    }
}

impl PreFlightChecklist {
    pub const DISCLAIMER: &'static str =
        "Académie non certifiante : outil de formation simulée ne remplaçant pas un instructeur.";

    pub fn update_from_state(
        &mut self,
        snap: &Snapshot,
        ctrl: &Controls,
        master_on: bool,
        qnh_touched: bool,
    ) {
        self.roll_moved |= ctrl.roll.abs() > 0.12;
        self.pitch_moved |= ctrl.pitch.abs() > 0.12;
        self.rudder_moved |= ctrl.rudder.abs() > 0.12;
        if qnh_touched {
            self.qnh_adjusted = true;
        }
        self.controls_free = if self.roll_moved && self.pitch_moved && self.rudder_moved {
            ChecklistItemState::Checked
        } else {
            ChecklistItemState::Pending
        };
        self.airbrakes_closed = if snap.controls.airbrake <= 0.05 && ctrl.airbrake <= 0.05 {
            ChecklistItemState::Checked
        } else {
            ChecklistItemState::Fault
        };
        // Être en l'air ne valide pas le calage : seul un réglage du QNH par le pilote le fait.
        self.altimeter_qnh_checked = if self.qnh_adjusted {
            ChecklistItemState::Checked
        } else {
            ChecklistItemState::Pending
        };
        self.radio_master_on = if master_on {
            ChecklistItemState::Checked
        } else {
            ChecklistItemState::Fault
        };
        self.tow_hook_checked = match snap.tow {
            Some(t) => match t.phase {
                crate::TowPhase::Broken | crate::TowPhase::Aborted => ChecklistItemState::Fault,
                crate::TowPhase::HookCheck
                | crate::TowPhase::SlackTakeup
                | crate::TowPhase::ReadyForTakeoff
                | crate::TowPhase::TakeoffRoll
                | crate::TowPhase::Climb => ChecklistItemState::Checked,
                _ => ChecklistItemState::Pending,
            },
            None => ChecklistItemState::Checked,
        };
    }

    pub fn counts(&self) -> (usize, usize) {
        let items = [
            self.controls_free,
            self.airbrakes_closed,
            self.altimeter_qnh_checked,
            self.radio_master_on,
            self.tow_hook_checked,
        ];
        let done = items
            .iter()
            .filter(|s| **s == ChecklistItemState::Checked)
            .count();
        (done, items.len())
    }

    pub fn is_complete(&self) -> bool {
        let (done, total) = self.counts();
        done == total
    }

    pub fn next_item_label(&self) -> &'static str {
        if self.controls_free != ChecklistItemState::Checked {
            "C · Débattement des 3 axes : manche à droite/gauche, avant/arrière, palonnier"
        } else if self.airbrakes_closed != ChecklistItemState::Checked {
            "A · Rentrer les aérofreins"
        } else if self.altimeter_qnh_checked != ChecklistItemState::Checked {
            "B · Régler altimètre / QNH"
        } else if self.radio_master_on != ChecklistItemState::Checked {
            "R · Allumer maître avionique & VHF"
        } else if self.tow_hook_checked != ChecklistItemState::Checked {
            "L · Attelage et essai crochet"
        } else {
            "Checklist avant-vol complète"
        }
    }
}

/// Leçon structurée de l'Académie avec panne reproductible éventuelle (NG-21).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AcademyLesson {
    PreFlightAndTow,
    CableBreakLow,
    StallRecovery,
    OutlandingCircuit,
}

impl AcademyLesson {
    pub const ALL: [AcademyLesson; 4] = [
        Self::PreFlightAndTow,
        Self::CableBreakLow,
        Self::StallRecovery,
        Self::OutlandingCircuit,
    ];

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "prevol" | "remorquage" => Some(Self::PreFlightAndTow),
            "rupture" | "panne-basse" => Some(Self::CableBreakLow),
            "decrochage" => Some(Self::StallRecovery),
            "vache" | "circuit" => Some(Self::OutlandingCircuit),
            _ => None,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::PreFlightAndTow => "Leçon 1 · Visite prévol et remorquage",
            Self::CableBreakLow => "Leçon 2 · Rupture câble basse altitude (panne reproductible)",
            Self::StallRecovery => "Leçon 3 · Décèlement et sortie du décrochage",
            Self::OutlandingCircuit => "Leçon 4 · Prise de terrain et circuit",
        }
    }

    pub fn scenario(self) -> Scenario {
        match self {
            Self::PreFlightAndTow => Scenario {
                difficulty: Difficulty::decouverte(),
                ..Scenario::remorque()
            },
            Self::CableBreakLow => Scenario {
                start_agl: 0.0,
                tow: Some(TowSetup {
                    ground_start: true,
                    weak_link_n: 3_500.0,
                    tug_failure_at_s: Some(18.0),
                    ..TowSetup::commodore()
                }),
                ..Scenario::remorque()
            },
            Self::StallRecovery => Scenario {
                start_agl: 900.0,
                ..Scenario::ask21()
            },
            Self::OutlandingCircuit => Scenario {
                start_agl: 450.0,
                ..Scenario::ask21()
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seuil_gravite_et_part() {
        let s = Seuil::new(2.0, 6.0);
        assert_eq!(s.gravite(2.0), None);
        assert_eq!(s.gravite(3.0), Some(Gravite::Attention));
        assert_eq!(s.gravite(6.0), Some(Gravite::Grave));
        assert_eq!(s.part(1.0), 0.0);
        assert!((s.part(4.0) - 0.5).abs() < 1e-12);
        assert_eq!(s.part(60.0), 1.0);
    }

    #[test]
    fn ecart_d_angle_dans_le_bon_intervalle() {
        let pi = std::f64::consts::PI;
        assert!((ecart_angle(0.1, -0.1) - 0.2).abs() < 1e-12);
        assert!((ecart_angle(-pi + 0.1, pi - 0.1) - 0.2).abs() < 1e-12);
    }

    #[test]
    fn welford_donne_l_ecart_type() {
        let mut w = Welford::default();
        for x in [2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0] {
            w.ajoute(x);
        }
        assert!((w.moyenne - 5.0).abs() < 1e-12);
        assert!((w.ecart_type() - 2.0).abs() < 1e-12);
    }

    #[test]
    fn rapport_vide_note_zero_sans_nan() {
        let t = TowTrainer::pour(&TowSetup::commodore());
        let r = t.rapport();
        assert_eq!(r.note, 0.0);
        assert!(r.remarques.iter().any(|x| x.gravite == Gravite::Grave));
    }

    #[test]
    fn toutes_les_remarques_sont_triees_par_gravite() {
        let cfg = TrainerConfig::pour(&TowSetup::commodore());
        let m = TowMetrics {
            observe_s: 60.0,
            duree_s: 60.0,
            s_tension_haute: 12.0,
            s_haute: 6.0,
            s_haute_en_virage: 6.0,
            inclinaison_max_deg: 40.0,
            largage: Largage::Propre,
            largage_agl_m: Some(410.0),
            ..TowMetrics::vide()
        };
        let r = TowReport::depuis(m, &cfg);
        let g: Vec<Gravite> = r.remarques.iter().map(|x| x.gravite).collect();
        assert!(g.windows(2).all(|w| w[0] >= w[1]), "{g:?}");
        let texte = r.texte();
        assert!(texte.contains("Câble trop tendu 12 s"), "{texte}");
        assert!(
            texte.contains("Virage trop serré") && texte.contains("position haute 6 s"),
            "{texte}"
        );
        assert!(texte.contains("Largage propre à 410 m"), "{texte}");
        assert!(texte.contains("pas une évaluation officielle"));
        assert!((0.0..=100.0).contains(&r.note));
    }

    #[test]
    fn ng21_checklist_progression_reelle_par_etat() {
        let sc = Scenario::remorque();
        let sim = Sim::new(sc);
        let snap = sim.snapshot();
        let mut chk = PreFlightChecklist::default();
        let mut ctrl = Controls::default();
        chk.update_from_state(&snap, &ctrl, false, false);
        assert!(!chk.is_complete());
        assert_eq!(chk.radio_master_on, ChecklistItemState::Fault);

        ctrl.roll = 0.4;
        chk.update_from_state(&snap, &ctrl, true, true);
        assert_eq!(
            chk.controls_free,
            ChecklistItemState::Pending,
            "un seul axe bougé ne valide pas les gouvernes (CA-07)"
        );
        ctrl.pitch = -0.4;
        ctrl.rudder = 0.5;
        chk.update_from_state(&snap, &ctrl, true, true);
        assert_eq!(chk.controls_free, ChecklistItemState::Checked);
        assert_eq!(chk.airbrakes_closed, ChecklistItemState::Checked);
        assert_eq!(chk.radio_master_on, ChecklistItemState::Checked);
    }

    #[test]
    fn ca07_etre_en_l_air_ne_valide_pas_le_qnh() {
        let mut snap = Sim::new(Scenario::remorque()).snapshot();
        snap.agl = 200.0;
        let mut chk = PreFlightChecklist::default();
        chk.update_from_state(&snap, &Controls::default(), true, false);
        assert_eq!(chk.altimeter_qnh_checked, ChecklistItemState::Pending);
        chk.update_from_state(&snap, &Controls::default(), true, true);
        assert_eq!(chk.altimeter_qnh_checked, ChecklistItemState::Checked);
    }

    #[test]
    fn ng21_lecon_rupture_cable_reproductible_et_mention_non_certifiante() {
        assert!(PreFlightChecklist::DISCLAIMER.contains("non certifiante"));
        let sc1 = AcademyLesson::CableBreakLow.scenario();
        let sc2 = AcademyLesson::CableBreakLow.scenario();
        assert_eq!(sc1.seed, sc2.seed);
        assert_eq!(
            sc1.tow.unwrap().tug_failure_at_s,
            sc2.tow.unwrap().tug_failure_at_s
        );
    }
}
