//! Instructeur à bord : observe les [`Snapshot`] et dit, rarement et au bon moment, ce qu'un instructeur dirait en
//! place arrière : décrochage, vitesse près du sol, centrage de l'ascendance, retour vers le terrain, finale.
//!
//! Il ne touche ni à la physique ni aux commandes. Pour le centrage, il lit la vitesse verticale **de l'air**
//! ([`Snapshot::air_w`]), ce qu'un pilote sent sans la mesurer : c'est une aide de simulateur.
//!
//! **Les seuils ci-dessous sont des valeurs d'essai NON VÉRIFIÉES**, à valider avec des instructeurs vol à voile.
//! La vitesse d'approche suit la forme `1,3 Vs + la moitié du vent` (sans la marge de rafales), citée par le rapport
//! BEA2018-0220 (<https://bea.aero/uploads/tx_elydbrapports/BEA2018-0220_01.pdf>).

use std::collections::VecDeque;
use std::f64::consts::{PI, TAU};

use fg_base::DVec3;

use crate::Snapshot;
use crate::tow::TowStatus;

/// Hauteur (m) sous laquelle, près du terrain, il est temps d'entrer dans le circuit. **NON VÉRIFIÉ.**
const HAUTEUR_CIRCUIT_M: f64 = 300.0;
/// Écart de montée (m/s) entre les deux côtés d'un tour à partir duquel on conseille de décaler la spirale.
const ECART_UTILE: f64 = 0.8;
/// Silence minimal entre deux remarques qui ne pressent pas (s).
const SILENCE_S: f64 = 7.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sujet {
    Decrochage,
    VitesseBasse,
    Largage,
    Centrage,
    Buses,
    Poussiere,
    Circuit,
    Finale,
}

impl Sujet {
    /// Délai (s) avant de redire une remarque du même sujet.
    fn repos(self) -> f64 {
        match self {
            Sujet::Decrochage => 6.0,
            Sujet::VitesseBasse => 9.0,
            Sujet::Centrage => 25.0,
            Sujet::Buses | Sujet::Poussiere => 150.0,
            Sujet::Largage | Sujet::Circuit | Sujet::Finale => 180.0,
        }
    }

    pub fn presse(self) -> bool {
        matches!(self, Sujet::Decrochage | Sujet::VitesseBasse)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Parole {
    pub sujet: Sujet,
    pub texte: String,
}

/// Ce que l'instructeur sait de l'appareil et du terrain.
#[derive(Clone, Copy, Debug)]
pub struct Contexte {
    /// Vitesse de décrochage à 1 g (m/s).
    pub v_decrochage: f64,
    /// Point du terrain où l'on se pose (repère local).
    pub terrain: DVec3,
    /// Le groupe de buses le plus proche, s'il y en a un en vue (repère local).
    pub buses: Option<DVec3>,
    /// Le tourbillon de poussière le plus proche, s'il y en a un (repère local).
    pub poussiere: Option<DVec3>,
}

#[derive(Clone, Copy)]
struct Point {
    /// Position corrigée de la dérive du vent.
    x: f64,
    y: f64,
    air: f64,
    tourne: f64,
}

#[derive(Default)]
pub struct Instructeur {
    spirale: VecDeque<Point>,
    cap: Option<f64>,
    cumul: f64,
    accroche: bool,
    plus_haut: f64,
    dernier: Vec<(Sujet, f64)>,
    silence: f64,
}

/// Nom du point cardinal d'une direction (est, nord).
pub fn cardinal(est: f64, nord: f64) -> &'static str {
    const NOMS: [&str; 8] = [
        "l'est",
        "le nord-est",
        "le nord",
        "le nord-ouest",
        "l'ouest",
        "le sud-ouest",
        "le sud",
        "le sud-est",
    ];
    let k = (nord.atan2(est) / (PI / 4.0)).round() as i64;
    NOMS[k.rem_euclid(8) as usize]
}

/// Où regarder pour voir `(est, nord)` quand on suit le cap `cap` (rad, 0 = est, sens trigonométrique).
pub fn heure(est: f64, nord: f64, cap: f64) -> String {
    // Les heures tournent dans le sens des aiguilles, les angles en sens inverse.
    match ((cap - nord.atan2(est)) / (PI / 6.0)).round() as i64 % 12 {
        0 => "droit devant".into(),
        h => format!("à {} heures", h.rem_euclid(12)),
    }
}

/// « +1,8 m/s », à la française.
fn metres_par_seconde(v: f64) -> String {
    format!("{v:+.1} m/s").replace('.', ",")
}

impl Instructeur {
    /// À appeler à chaque image ; `None` quand il n'y a rien à dire.
    pub fn observe(&mut self, s: &Snapshot, ctx: &Contexte, dt: f64) -> Option<Parole> {
        self.silence -= dt;
        self.plus_haut = self.plus_haut.max(s.agl);
        let accroche = s.tow.is_some_and(|t| t.status == TowStatus::Attached);
        let largue = self.accroche && !accroche;
        self.accroche = accroche;
        self.suivre_la_spirale(s, dt);
        if s.agl < 3.0 {
            return None;
        }
        let propos = self.choisir(s, ctx, largue)?;
        let repos = propos.sujet.repos();
        let deja = self
            .dernier
            .iter()
            .any(|&(sujet, t)| sujet == propos.sujet && s.time - t < repos);
        if deja || (self.silence > 0.0 && !propos.sujet.presse()) {
            return None;
        }
        self.dernier.retain(|&(sujet, _)| sujet != propos.sujet);
        self.dernier.push((propos.sujet, s.time));
        self.silence = SILENCE_S;
        Some(propos)
    }

    fn suivre_la_spirale(&mut self, s: &Snapshot, dt: f64) {
        // Route dans la masse d'air : le vent ne déforme pas la spirale.
        let route = (s.vel.y - s.wind.y).atan2(s.vel.x - s.wind.x);
        let tourne = self
            .cap
            .map_or(0.0, |c| (route - c + PI).rem_euclid(TAU) - PI);
        self.cap = Some(route);
        // On n'est en spirale qu'incliné, en vol libre, et toujours du même côté.
        let taux = if dt > 0.0 { tourne / dt } else { 0.0 };
        if self.accroche || s.agl < 80.0 || taux.abs() < 0.12 || taux * self.cumul < 0.0 {
            self.spirale.clear();
            self.cumul = 0.0;
            if self.accroche || taux.abs() < 0.12 {
                return;
            }
        }
        self.cumul += tourne;
        self.spirale.push_back(Point {
            x: s.pos.x - s.wind.x * s.time,
            y: s.pos.y - s.wind.y * s.time,
            air: s.air_w,
            tourne,
        });
        // Garder un tour, pas plus.
        let mut total: f64 = self.cumul.abs();
        while let Some(p) = self.spirale.front() {
            if total - p.tourne.abs() < TAU {
                break;
            }
            total -= p.tourne.abs();
            self.cumul -= p.tourne;
            self.spirale.pop_front();
        }
    }

    fn choisir(&mut self, s: &Snapshot, ctx: &Contexte, largue: bool) -> Option<Parole> {
        let dire = |sujet, texte: String| Some(Parole { sujet, texte });
        let vs = ctx.v_decrochage * s.load_factor.max(1.0).sqrt();
        if s.attached < 0.85 {
            return dire(Sujet::Decrochage, "Décrochage : rendez la main !".into());
        }
        if s.agl < 120.0 && s.bank.abs() > 0.35 && s.airspeed < 1.3 * vs && s.airspeed > 0.6 * vs {
            return dire(
                Sujet::VitesseBasse,
                "Lent et incliné près du sol : de la vitesse, inclinaison modérée.".into(),
            );
        }
        if largue && s.agl > 80.0 {
            return dire(
                Sujet::Largage,
                "Largué. Regardez dehors, puis cherchez l'ascendance.".into(),
            );
        }
        let au_terrain = (ctx.terrain.x - s.pos.x).hypot(ctx.terrain.y - s.pos.y);
        let descend = s.vel.z < -0.3;
        if s.agl < 150.0 && descend && au_terrain < 1_500.0 && self.plus_haut > 200.0 {
            let vent = s.wind.x.hypot(s.wind.y);
            let voa = (1.3 * ctx.v_decrochage + 0.5 * vent) * 3.6;
            return dire(
                Sujet::Finale,
                format!(
                    "Finale : tenez {:.0} km/h, dosez avec les aérofreins.",
                    (voa / 5.0).ceil() * 5.0
                ),
            );
        }
        if s.agl < HAUTEUR_CIRCUIT_M
            && s.agl > 180.0
            && descend
            && au_terrain < 2_500.0
            && self.plus_haut > HAUTEUR_CIRCUIT_M + 100.0
        {
            return dire(
                Sujet::Circuit,
                format!("{HAUTEUR_CIRCUIT_M:.0} m : entrez dans le circuit, on se pose."),
            );
        }
        if self.cumul.abs() >= TAU - 0.05 && self.spirale.len() > 8 {
            return self.centrage();
        }
        // En transition, des oiseaux qui spiralent valent un variomètre.
        // Un tourbillon de poussière au sol : l'air y part vers le haut.
        if let Some(b) = ctx.poussiere
            && !self.accroche
            && (150.0..1_200.0).contains(&s.agl)
            && self.cumul.abs() < PI
        {
            let (est, nord) = (b.x - s.pos.x, b.y - s.pos.y);
            if (150.0..2_000.0).contains(&est.hypot(nord)) {
                return dire(
                    Sujet::Poussiere,
                    format!(
                        "Un tourbillon de poussière {} : une ascendance part du sol.",
                        heure(est, nord, s.heading)
                    ),
                );
            }
        }
        if let Some(b) = ctx.buses
            && !self.accroche
            && s.agl > 150.0
            && self.cumul.abs() < PI
        {
            let (est, nord) = (b.x - s.pos.x, b.y - s.pos.y);
            if (150.0..1_200.0).contains(&est.hypot(nord)) {
                return dire(
                    Sujet::Buses,
                    format!(
                        "Des buses spiralent {} : il y a une ascendance.",
                        heure(est, nord, s.heading)
                    ),
                );
            }
        }
        None
    }

    /// Bilan du dernier tour : de quel côté l'air monte le mieux.
    fn centrage(&self) -> Option<Parole> {
        let n = self.spirale.len() as f64;
        let cx = self.spirale.iter().map(|p| p.x).sum::<f64>() / n;
        let cy = self.spirale.iter().map(|p| p.y).sum::<f64>() / n;
        let moyenne = self.spirale.iter().map(|p| p.air).sum::<f64>() / n;
        // Moment du premier ordre de la montée autour du centre : sa direction est le meilleur côté.
        let (mut mx, mut my) = (0.0, 0.0);
        for p in &self.spirale {
            let (dx, dy) = (p.x - cx, p.y - cy);
            let r = dx.hypot(dy).max(1.0);
            mx += (p.air - moyenne) * dx / r;
            my += (p.air - moyenne) * dy / r;
        }
        // Pour une montée en cosinus d'amplitude A, le moment vaut A/2 : l'écart entre les deux côtés est 2A.
        let ecart = 4.0 * mx.hypot(my) / n;
        let texte = if ecart > ECART_UTILE && moyenne > -0.5 {
            format!(
                "Ça monte mieux vers {} : décalez la spirale.",
                cardinal(mx, my)
            )
        } else if moyenne > 1.2 {
            format!(
                "Bien centré, {} d'air montant.",
                metres_par_seconde(moyenne)
            )
        } else if moyenne < 0.2 {
            "Plus rien ici : sortez et allez chercher ailleurs.".into()
        } else {
            return None;
        };
        Some(Parole {
            sujet: Sujet::Centrage,
            texte,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Scenario, Sim};

    fn vol() -> Snapshot {
        let mut s = Sim::new(Scenario::demo()).snapshot();
        s.tow = None;
        s.attached = 1.0;
        s.load_factor = 1.0;
        s.bank = 0.0;
        s.airspeed = 28.0;
        s.agl = 800.0;
        s.wind = DVec3::ZERO;
        s
    }

    fn ctx() -> Contexte {
        Contexte {
            v_decrochage: 18.0,
            terrain: DVec3::ZERO,
            buses: None,
            poussiere: None,
        }
    }

    /// Un tour et demi à gauche autour d'une ascendance décalée vers le nord-est.
    fn tourner(ascendance: impl Fn(f64, f64) -> f64) -> Vec<Parole> {
        let mut i = Instructeur::default();
        let mut s = vol();
        let (rayon, periode, dt) = (100.0, 25.0, 0.1);
        let mut dites = Vec::new();
        for k in 0..400 {
            let t = k as f64 * dt;
            let a = TAU * t / periode;
            s.time = t;
            s.pos = DVec3::new(5_000.0 + rayon * a.cos(), rayon * a.sin(), 900.0);
            s.vel = DVec3::new(-a.sin(), a.cos(), 0.0) * 25.0;
            s.air_w = ascendance(a.cos(), a.sin());
            dites.extend(i.observe(&s, &ctx(), dt));
        }
        dites
    }

    #[test]
    fn le_bon_cote_de_l_ascendance_est_designe() {
        let dites = tourner(|c, s| 1.0 + (c + s) * 0.9);
        assert_eq!(dites.len(), 1, "{dites:?}");
        assert!(dites[0].texte.contains("nord-est"), "{dites:?}");
    }

    #[test]
    fn centre_ou_vide() {
        assert!(
            tourner(|_, _| 2.0)[0]
                .texte
                .contains("Bien centré, +2,0 m/s")
        );
        assert!(tourner(|_, _| -1.0)[0].texte.contains("Plus rien"));
    }

    #[test]
    fn le_decrochage_passe_avant_tout_et_ne_se_repete_pas() {
        let mut i = Instructeur::default();
        let mut s = vol();
        s.attached = 0.4;
        s.time = 10.0;
        let p = i.observe(&s, &ctx(), 0.1).expect("il parle");
        assert_eq!(p.sujet, Sujet::Decrochage);
        s.time = 11.0;
        assert!(i.observe(&s, &ctx(), 0.1).is_none());
        s.time = 20.0;
        assert!(i.observe(&s, &ctx(), 0.1).is_some());
    }

    #[test]
    fn retour_au_terrain_circuit_puis_finale() {
        let mut i = Instructeur::default();
        let mut s = vol();
        s.pos = DVec3::new(800.0, 0.0, 800.0);
        s.vel = DVec3::new(25.0, 0.0, -1.5);
        assert!(i.observe(&s, &ctx(), 0.1).is_none());
        (s.agl, s.time) = (280.0, 100.0);
        assert_eq!(i.observe(&s, &ctx(), 0.1).unwrap().sujet, Sujet::Circuit);
        (s.agl, s.time) = (100.0, 160.0);
        let p = i.observe(&s, &ctx(), 10.0).unwrap();
        // 1,3 × 18 m/s = 84,2 km/h, arrondi au-dessus.
        assert!(p.texte.contains("85 km/h"), "{p:?}");
    }

    #[test]
    fn les_buses_sont_signalees_a_leur_heure() {
        let mut i = Instructeur::default();
        let mut s = vol();
        s.pos = DVec3::new(5_000.0, 0.0, 800.0);
        s.heading = 0.0;
        s.time = 10.0;
        // Cap à l'est, oiseaux au sud : ils sont à droite.
        let c = Contexte {
            buses: Some(DVec3::new(5_000.0, -600.0, 0.0)),
            ..ctx()
        };
        let p = i.observe(&s, &c, 0.1).expect("il parle");
        assert!(p.texte.contains("à 3 heures"), "{p:?}");
        // Un tourbillon de poussière devant.
        s.time = 500.0;
        let c = Contexte {
            poussiere: Some(DVec3::new(5_800.0, 0.0, 0.0)),
            ..ctx()
        };
        let p = i.observe(&s, &c, 100.0).expect("il parle");
        assert!(p.texte.contains("droit devant"), "{p:?}");
        assert_eq!(heure(0.0, 1.0, 0.0), "à 9 heures");
        assert_eq!(heure(1.0, 0.0, 0.0), "droit devant");
    }

    #[test]
    fn les_points_cardinaux() {
        assert_eq!(cardinal(0.0, 1.0), "le nord");
        assert_eq!(cardinal(-1.0, -1.0), "le sud-ouest");
        assert_eq!(cardinal(1.0, -0.1), "l'est");
    }
}
