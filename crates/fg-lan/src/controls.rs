//! Des commandes reçues du réseau aux commandes du cœur.
//!
//! `fg_sim::Controls` mélange les commandes du planeur et celles du remorqueur. Un client ne peut piloter **que son
//! rôle** : [`controls_from_role`] ne garde de ses commandes que la part de son rôle, et [`merge_controls`] n'accepte
//! la part planeur que du côté « planeur » et la part remorqueur que du côté « remorqueur » (deux garde-fous
//! indépendants : même une [`PartialControls`] mal étiquetée ne passe pas).
//!
//! Assainissement : toute valeur non finie (NaN, ±∞) est **ignorée** (le champ retombe sur son défaut neutre), toute
//! valeur hors course est **bornée** à la course du champ.

use fg_net::{NetControls, Role};
use fg_sim::Controls;

/// Valeur finie bornée à `[lo, hi]`, sinon `defaut`.
fn propre(v: f64, defaut: f64, lo: f64, hi: f64) -> f64 {
    if v.is_finite() {
        v.clamp(lo, hi)
    } else {
        defaut
    }
}

/// Commandes du planeur (tout `fg_sim::Controls` sauf `tug_*`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GliderPart {
    pub roll: f64,
    pub pitch: f64,
    pub airbrake: f64,
    pub rudder: f64,
    pub release: f64,
    pub mast: f64,
    pub ignition: f64,
    pub throttle: f64,
    pub flap: f64,
    pub gear: f64,
    pub dump_water: f64,
}

impl GliderPart {
    /// Assainit la part planeur de `c` (non fini → défaut, hors course → borné).
    pub fn from_controls(c: &Controls) -> Self {
        let d = Controls::default();
        Self {
            roll: propre(c.roll, d.roll, -1.0, 1.0),
            pitch: propre(c.pitch, d.pitch, -1.0, 1.0),
            airbrake: propre(c.airbrake, d.airbrake, 0.0, 1.0),
            rudder: propre(c.rudder, d.rudder, -1.0, 1.0),
            release: propre(c.release, d.release, 0.0, 1.0),
            mast: propre(c.mast, d.mast, 0.0, 1.0),
            ignition: propre(c.ignition, d.ignition, 0.0, 1.0),
            throttle: propre(c.throttle, d.throttle, 0.0, 1.0),
            flap: propre(c.flap, d.flap, -1.0, 1.0),
            gear: propre(c.gear, d.gear, 0.0, 1.0),
            dump_water: propre(c.dump_water, d.dump_water, 0.0, 1.0),
        }
    }
}

impl Default for GliderPart {
    /// Commandes neutres du planeur (train sorti).
    fn default() -> Self {
        Self::from_controls(&Controls::default())
    }
}

/// Commandes du remorqueur (`tug_*`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TugPart {
    /// Virage : gauche (−1) … droite (+1).
    pub turn: f64,
    /// Gaz : 0 … 1 (1 = IA d'origine).
    pub throttle: f64,
    /// Tangage : −1 … +1 (0 = IA d'origine).
    pub pitch: f64,
}

impl TugPart {
    pub fn from_controls(c: &Controls) -> Self {
        let d = Controls::default();
        Self {
            turn: propre(c.tug_turn, d.tug_turn, -1.0, 1.0),
            throttle: propre(c.tug_throttle, d.tug_throttle, 0.0, 1.0),
            pitch: propre(c.tug_pitch, d.tug_pitch, -1.0, 1.0),
        }
    }
}

impl Default for TugPart {
    /// `tug_throttle = 1`, `tug_pitch = 0`, `tug_turn = 0` : le remorqueur de l'IA d'origine.
    fn default() -> Self {
        Self::from_controls(&Controls::default())
    }
}

/// Les commandes qu'un joueur a le droit de donner : la part planeur, la part remorqueur, ou aucune (observateur).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PartialControls {
    pub glider: Option<GliderPart>,
    pub tug: Option<TugPart>,
}

impl PartialControls {
    /// Aucune commande (un observateur).
    pub const NONE: Self = Self {
        glider: None,
        tug: None,
    };
}

/// Commandes natives du cœur d'un joueur qui tient `role`, réduites à ce rôle et assainies.
pub fn partial_from_controls(role: Role, c: &Controls) -> PartialControls {
    match role {
        Role::Glider => PartialControls {
            glider: Some(GliderPart::from_controls(c)),
            tug: None,
        },
        Role::Tug => PartialControls {
            glider: None,
            tug: Some(TugPart::from_controls(c)),
        },
        Role::Observer => PartialControls::NONE,
    }
}

/// Les commandes du réseau (`f32`) en commandes du cœur (`f64`), telles quelles (avant tout assainissement).
pub fn controls_from_net(n: &NetControls) -> Controls {
    Controls {
        roll: f64::from(n.roll),
        pitch: f64::from(n.pitch),
        airbrake: f64::from(n.airbrake),
        rudder: f64::from(n.rudder),
        release: f64::from(n.release),
        mast: f64::from(n.mast),
        ignition: f64::from(n.ignition),
        throttle: f64::from(n.throttle),
        flap: f64::from(n.flap),
        gear: f64::from(n.gear),
        dump_water: f64::from(n.dump_water),
        tug_turn: f64::from(n.tug_turn),
        tug_throttle: f64::from(n.tug_throttle),
        tug_pitch: f64::from(n.tug_pitch),
        ..Default::default()
    }
}

/// Commandes reçues d'un client qui tient `role` : seule la part de son rôle est gardée, assainie. Le planeur ne
/// commande pas le remorqueur, le remorqueur ne commande ni le largage ni rien du planeur, un observateur rien.
pub fn controls_from_role(role: Role, n: &NetControls) -> PartialControls {
    partial_from_controls(role, &controls_from_net(n))
}

/// Les commandes du réseau (`f32`) d'une part, pour l'envoi : l'autre rôle reste à ses défauts neutres.
pub fn net_from_partial(p: &PartialControls) -> NetControls {
    let mut n = NetControls::default();
    if let Some(g) = &p.glider {
        n.roll = g.roll as f32;
        n.pitch = g.pitch as f32;
        n.airbrake = g.airbrake as f32;
        n.rudder = g.rudder as f32;
        n.release = g.release as f32;
        n.mast = g.mast as f32;
        n.ignition = g.ignition as f32;
        n.throttle = g.throttle as f32;
        n.flap = g.flap as f32;
        n.gear = g.gear as f32;
        n.dump_water = g.dump_water as f32;
    }
    if let Some(t) = &p.tug {
        n.tug_turn = t.turn as f32;
        n.tug_throttle = t.throttle as f32;
        n.tug_pitch = t.pitch as f32;
    }
    n
}

/// Vrai si `n` contient des commandes qui ne sont pas celles de `role` (un champ de l'autre rôle différent de son défaut
/// neutre). Sert à compter les tentatives de piloter l'autre rôle ; ces commandes sont de toute façon ignorées.
pub fn has_foreign_commands(role: Role, n: &NetControls) -> bool {
    let d = NetControls::default();
    let (a, b) = (n.to_array(), d.to_array());
    // Indices des champs dans l'ordre de sérialisation : 0..=10 planeur, 11..=13 remorqueur.
    let range = match role {
        Role::Tug => 0..11,
        Role::Glider => 11..14,
        Role::Observer => 0..14,
    };
    range.into_iter().any(|i| a[i] != b[i])
    // (une valeur NaN est différente de son défaut : elle compte comme étrangère)
}

/// Fusionne les commandes des deux rôles en un seul `Controls` pour `Sim` (un planeur et un remorqueur).
///
/// - La part **planeur** vient uniquement de `planeur` (champ `glider`), la part **remorqueur** uniquement de
///   `remorqueur` (champ `tug`) : `release` ne peut venir que du planeur.
/// - Un rôle sans joueur (`None`, ou part absente) garde son défaut : planeur aux commandes neutres, remorqueur à
///   `tug_throttle = 1`, `tug_pitch = 0`, `tug_turn = 0` (l'IA d'origine).
pub fn merge_controls(
    planeur: Option<PartialControls>,
    remorqueur: Option<PartialControls>,
) -> Controls {
    let mut c = Controls::default();
    if let Some(g) = planeur.and_then(|p| p.glider) {
        c.roll = g.roll;
        c.pitch = g.pitch;
        c.airbrake = g.airbrake;
        c.rudder = g.rudder;
        c.release = g.release;
        c.mast = g.mast;
        c.ignition = g.ignition;
        c.throttle = g.throttle;
        c.flap = g.flap;
        c.gear = g.gear;
        c.dump_water = g.dump_water;
    }
    if let Some(t) = remorqueur.and_then(|p| p.tug) {
        c.tug_turn = t.turn;
        c.tug_throttle = t.throttle;
        c.tug_pitch = t.pitch;
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tout_a_fond() -> NetControls {
        NetControls {
            roll: 1.0,
            pitch: -1.0,
            airbrake: 1.0,
            rudder: 1.0,
            release: 1.0,
            mast: 1.0,
            ignition: 1.0,
            throttle: 1.0,
            flap: 1.0,
            gear: 0.0,
            dump_water: 1.0,
            tug_turn: 1.0,
            tug_throttle: 0.25,
            tug_pitch: 0.5,
        }
    }

    #[test]
    fn un_remorqueur_ne_pilote_que_le_remorqueur() {
        let p = controls_from_role(Role::Tug, &tout_a_fond());
        assert!(p.glider.is_none());
        let t = p.tug.unwrap();
        assert_eq!((t.turn, t.throttle, t.pitch), (1.0, 0.25, 0.5));
        // Même si on tente de passer sa part du côté planeur, la fusion la refuse.
        let c = merge_controls(Some(p), Some(p));
        let d = Controls::default();
        assert_eq!(c.release, 0.0, "le remorqueur ne largue pas");
        assert_eq!((c.roll, c.pitch, c.gear), (d.roll, d.pitch, d.gear));
        assert_eq!((c.tug_turn, c.tug_throttle, c.tug_pitch), (1.0, 0.25, 0.5));
    }

    #[test]
    fn un_planeur_ne_pilote_pas_le_remorqueur() {
        let p = controls_from_role(Role::Glider, &tout_a_fond());
        assert!(p.tug.is_none());
        let g = p.glider.unwrap();
        assert_eq!((g.release, g.roll, g.gear), (1.0, 1.0, 0.0));
        let c = merge_controls(Some(p), Some(p));
        assert_eq!(c.release, 1.0);
        assert_eq!((c.tug_turn, c.tug_throttle, c.tug_pitch), (0.0, 1.0, 0.0));
    }

    #[test]
    fn un_observateur_ne_pilote_rien() {
        let p = controls_from_role(Role::Observer, &tout_a_fond());
        assert_eq!(p, PartialControls::NONE);
        assert_eq!(
            merge_controls(Some(p), Some(p)),
            Controls::default(),
            "rien ne passe"
        );
    }

    #[test]
    fn sans_joueur_chaque_role_garde_son_defaut() {
        let c = merge_controls(None, None);
        assert_eq!(c, Controls::default());
        assert_eq!(
            (c.tug_throttle, c.tug_pitch, c.tug_turn),
            (1.0, 0.0, 0.0),
            "l'IA d'origine du remorqueur"
        );
        // Un seul rôle présent ne touche pas à l'autre.
        let t = controls_from_role(Role::Tug, &tout_a_fond());
        let c = merge_controls(None, Some(t));
        assert_eq!((c.roll, c.release), (0.0, 0.0));
        assert_eq!(c.tug_turn, 1.0);
    }

    #[test]
    fn les_valeurs_non_finies_sont_ignorees_et_les_autres_bornees() {
        let n = NetControls {
            roll: f32::NAN,
            pitch: 7.0,
            airbrake: -3.0,
            rudder: f32::INFINITY,
            release: f32::NEG_INFINITY,
            gear: f32::NAN,
            flap: -9.0,
            tug_turn: f32::NAN,
            tug_throttle: f32::INFINITY,
            tug_pitch: -50.0,
            ..NetControls::default()
        };
        let g = controls_from_role(Role::Glider, &n).glider.unwrap();
        assert_eq!(g.roll, 0.0, "NaN ignoré : défaut");
        assert_eq!(g.pitch, 1.0, "borné");
        assert_eq!(g.airbrake, 0.0, "borné");
        assert_eq!(g.rudder, 0.0);
        assert_eq!(g.release, 0.0);
        assert_eq!(g.gear, 1.0, "le défaut du train est sorti");
        assert_eq!(g.flap, -1.0);
        let t = controls_from_role(Role::Tug, &n).tug.unwrap();
        assert_eq!(t.turn, 0.0);
        assert_eq!(t.throttle, 1.0, "gaz non fini : défaut (IA)");
        assert_eq!(t.pitch, -1.0);
        // La fusion ne produit jamais de valeur non finie, même si on lui en glisse dans une part.
        let sale = PartialControls {
            glider: Some(GliderPart::from_controls(&Controls {
                roll: f64::NAN,
                ..Controls::default()
            })),
            tug: Some(TugPart::from_controls(&Controls {
                tug_throttle: f64::NAN,
                ..Controls::default()
            })),
        };
        let c = merge_controls(Some(sale), Some(sale));
        assert_eq!((c.roll, c.tug_throttle), (0.0, 1.0));
    }

    #[test]
    fn les_commandes_etrangeres_sont_reperees() {
        let n = tout_a_fond();
        assert!(has_foreign_commands(Role::Tug, &n));
        assert!(has_foreign_commands(Role::Glider, &n));
        assert!(has_foreign_commands(Role::Observer, &n));
        assert!(!has_foreign_commands(Role::Tug, &NetControls::default()));
        let propre_ = net_from_partial(&controls_from_role(Role::Tug, &n));
        assert!(!has_foreign_commands(Role::Tug, &propre_));
        let propre_ = net_from_partial(&controls_from_role(Role::Glider, &n));
        assert!(!has_foreign_commands(Role::Glider, &propre_));
    }

    #[test]
    fn aller_retour_net_partie_net() {
        let n = tout_a_fond();
        let g = net_from_partial(&controls_from_role(Role::Glider, &n));
        assert_eq!(
            (g.roll, g.release, g.gear, g.tug_turn),
            (1.0, 1.0, 0.0, 0.0)
        );
        let t = net_from_partial(&controls_from_role(Role::Tug, &n));
        assert_eq!((t.tug_turn, t.tug_throttle, t.release), (1.0, 0.25, 0.0));
    }
}
