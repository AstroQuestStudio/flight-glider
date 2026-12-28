//! Orages : quand l'air du jour permet une convection profonde ([`Ciel`](crate::ciel::Ciel)), des cellules naissent,
//! grandissent à la vitesse de leur courant ascendant, pleuvent, étalent une enclume sous le vent puis meurent. Elles
//! agissent sur le vol (aspiration sous la base, rabattant sous la pluie, front de rafales) et, les jours où l'indice de
//! tornade le permet, l'une d'elles peut produire un tourbillon.
//!
//! **Hypothèses** (non calées) : une cellule pour 16 km de côté au plus, vie de 70 min, développement à la moitié de la
//! vitesse de la parcelle, forces des courants et des rafales tirées du sommet de la colonne.

use fg_base::{DVec3, hash_cell, splitmix64, unit};

use crate::ciel::{Colonne, G, vent};
use crate::{Atmosphere, Cloud};

const MAILLE: f64 = 16_000.0;
const CRENEAU: f64 = 1_800.0;
pub const VIE: f64 = 4_200.0;

/// Une tornade (ou un tuba) sous une cellule : tourbillon de Rankine.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tornade {
    pub x: f64,
    pub y: f64,
    /// Vitesse tangentielle maximale (m/s), intensité de vie comprise, et rayon du cœur (m).
    pub vitesse: f64,
    pub coeur: f64,
}

impl Tornade {
    /// Rayon du tube de condensation à la hauteur `z` sous une base à `base` mètres : l'air s'y refroidit par la chute
    /// de pression autant qu'en montant jusqu'à la base. `None` là où la dépression ne suffit pas : un tourbillon faible
    /// ne montre qu'un tuba pendu au nuage, un fort touche le sol. La forme sort de la vitesse et de l'humidité du jour.
    pub fn rayon_condense(&self, z: f64, base: f64) -> Option<f64> {
        let v2 = self.vitesse * self.vitesse;
        let manque = G * (base - z).max(1.0);
        if manque <= 0.5 * v2 {
            Some(self.vitesse * self.coeur / (2.0 * manque).sqrt())
        } else if manque <= v2 {
            Some(self.coeur * (2.0 * (1.0 - manque / v2)).max(0.0).sqrt())
        } else {
            None
        }
    }

    /// Vent ajouté par le tourbillon au point donné (hauteur sol `agl`).
    pub fn vent(&self, x: f64, y: f64, agl: f64) -> DVec3 {
        let (dx, dy) = (x - self.x, y - self.y);
        let r = dx.hypot(dy).max(1.0);
        if r > 40.0 * self.coeur || agl > 3_000.0 {
            return DVec3::ZERO;
        }
        let u = r / self.coeur;
        let tangent = self.vitesse * if u < 1.0 { u } else { 1.0 / u };
        // Afflux près du sol (frottement) et ascendance au cœur.
        let afflux = 0.5 * tangent * libm::exp(-agl / 100.0);
        let montee = 0.6 * self.vitesse * libm::exp(-u * u / 4.0) * (agl / 50.0).min(1.0);
        DVec3::new(
            -dy / r * tangent - dx / r * afflux,
            dx / r * tangent - dy / r * afflux,
            montee,
        )
    }
}

/// État d'une cellule à un instant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cellule {
    pub id: u64,
    pub x: f64,
    pub y: f64,
    pub age: f64,
    /// Sommet atteint (m au-dessus du sol).
    pub sommet: f64,
    /// Intensité de la pluie (0..1) et vie restante du nuage (0..1).
    pub pluie: f64,
    pub vie: f64,
    /// Rayon de l'enclume (m, 0 tant que le sommet n'a pas buté).
    pub enclume: f64,
    /// Rayon de la tour à la base (m).
    pub rayon: f64,
    pub tornade: Option<Tornade>,
}

fn rampe(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Atmosphere {
    /// Cellules orageuses vivantes dont le centre est dans le rectangle.
    pub fn cellules_in(
        &self,
        (xmin, ymin, xmax, ymax): (f64, f64, f64, f64),
        t: f64,
    ) -> Vec<Cellule> {
        let mut out = Vec::new();
        let Some(col) = self.orage.as_ref() else {
            return out;
        };
        let c = &self.cond;
        let (wx, wy) = vent(c.wind, &c.ciel, 3_000.0);
        let (dx, dy) = (wx * VIE, wy * VIE);
        let (ox0, ox1) = (xmin - dx.max(0.0), xmax - dx.min(0.0));
        let (oy0, oy1) = (ymin - dy.max(0.0), ymax - dy.min(0.0));
        let creneau = (t / CRENEAU).floor() as i64;
        let arriere = (VIE / CRENEAU).ceil() as i64;
        for cy in (oy0 / MAILLE).floor() as i64..=(oy1 / MAILLE).floor() as i64 {
            for cx in (ox0 / MAILLE).floor() as i64..=(ox1 / MAILLE).floor() as i64 {
                for slot in creneau - arriere..=creneau {
                    let h = hash_cell(self.seed ^ 0x0_4A6E, cx, cy, slot);
                    if unit(h) > 0.22 * c.trigger {
                        continue;
                    }
                    let mut graine = h;
                    let mut tirer = || {
                        graine = splitmix64(graine);
                        unit(graine)
                    };
                    let age = t - (slot as f64 + tirer()) * CRENEAU;
                    if !(0.0..VIE).contains(&age) {
                        continue;
                    }
                    let x = (cx as f64 + tirer()) * MAILLE + wx * age;
                    let y = (cy as f64 + tirer()) * MAILLE + wy * age;
                    if x < xmin || x > xmax || y < ymin || y > ymax {
                        continue;
                    }
                    let a = age / VIE;
                    let force = 0.8 + 0.4 * tirer();
                    let sommet = col.sommet_a(0.5 * age + 60.0);
                    let bute = col.sommet() - 500.0;
                    let t_bute = col
                        .niveaux
                        .iter()
                        .find(|n| n.z >= bute)
                        .map_or(VIE, |n| 2.0 * n.t);
                    let enclume = if age > t_bute {
                        let (hx, hy) = vent(c.wind, &c.ciel, col.sommet());
                        (800.0 + (age - t_bute) * (6.0 + 0.3 * (hx - wx).hypot(hy - wy)))
                            .min(18_000.0)
                    } else {
                        0.0
                    };
                    let pluie = (col.pluie / 5.0).min(1.0)
                        * force
                        * rampe(0.2, 0.4, a)
                        * (1.0 - rampe(0.65, 0.95, a));
                    let tornade = self.tornade(col, x, y, a, &mut tirer);
                    out.push(Cellule {
                        id: h,
                        x,
                        y,
                        age,
                        sommet,
                        pluie: pluie.clamp(0.0, 1.0),
                        vie: 1.0 - rampe(0.75, 1.0, a),
                        enclume,
                        rayon: 1_600.0 * force * rampe(0.0, 0.15, a).max(0.2),
                        tornade,
                    });
                }
            }
        }
        out
    }

    fn tornade(
        &self,
        col: &Colonne,
        x: f64,
        y: f64,
        a: f64,
        tirer: &mut impl FnMut() -> f64,
    ) -> Option<Tornade> {
        if self.stp < 1.0 || tirer() > (self.stp / 4.0).min(0.75) {
            return None;
        }
        let force = rampe(0.38, 0.44, a) * (1.0 - rampe(0.55, 0.62, a));
        if force <= 0.0 {
            return None;
        }
        let vitesse = 40.0 + (12.0 * self.stp.min(3.0) + 20.0) * tirer();
        let coeur = 40.0 + 90.0 * tirer();
        // À droite et en arrière du déplacement de la cellule, au bord du courant ascendant.
        let (wx, wy) = vent(self.cond.wind, &self.cond.ciel, col.base() + 2_000.0);
        let n = wx.hypot(wy).max(0.1);
        Some(Tornade {
            x: x + (wy - wx) / n * 900.0,
            y: y + (-wx - wy) / n * 900.0,
            vitesse: vitesse * force.sqrt(),
            coeur,
        })
    }

    /// Vent ajouté par les orages au point `(x, y, agl)` à l'instant `t`.
    pub(crate) fn vent_orages(&self, x: f64, y: f64, agl: f64, t: f64) -> DVec3 {
        let Some(col) = self.orage.as_ref() else {
            return DVec3::ZERO;
        };
        let mut out = DVec3::ZERO;
        let (wx, wy) = vent(self.cond.wind, &self.cond.ciel, 3_000.0);
        let n = wx.hypot(wy).max(0.1);
        let base = col.base();
        const PORTEE: f64 = 9_000.0;
        for c in self.cellules_in((x - PORTEE, y - PORTEE, x + PORTEE, y + PORTEE), t) {
            let (dx, dy) = (x - c.x, y - c.y);
            // Aspiration sous (et dans) la tour : la montée croît vers la base.
            let q = (dx * dx + dy * dy) / (c.rayon * c.rayon);
            let h = if agl < base {
                (agl / base).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let croissance = c.vie * (1.0 - c.pluie);
            out.z += col.a(base.max(agl)).w.min(20.0) * 0.45 * h * croissance * libm::exp(-q);
            // Rideau de pluie juste sous le vent : rabattant, qui s'étale au sol en front de rafales.
            let (px, py) = (x - c.x - wx / n * c.rayon, y - c.y - wy / n * c.rayon);
            let r = px.hypot(py);
            let qp = r * r / (c.rayon * c.rayon);
            out.z -= 9.0 * c.pluie * libm::exp(-qp) * (agl / 300.0).clamp(0.0, 1.0);
            if agl < 900.0 && c.pluie > 0.0 {
                let front = c.rayon + 1_500.0 + 3_000.0 * (c.age / VIE);
                let dans = 1.0 - rampe(front - 300.0, front + 300.0, r);
                let sortie = 18.0 * c.pluie * dans * (r / c.rayon).min(1.0) * (1.0 - agl / 900.0);
                if r > 1.0 {
                    out.x += px / r * sortie;
                    out.y += py / r * sortie;
                }
            }
            if let Some(tornade) = c.tornade {
                out += tornade.vent(x, y, agl);
            }
        }
        out
    }

    /// Les nuages d'orage d'un rectangle, pour l'affichage.
    pub(crate) fn nuages_d_orage(&self, rect: (f64, f64, f64, f64), t: f64, out: &mut Vec<Cloud>) {
        let Some(col) = self.orage.as_ref() else {
            return;
        };
        let base = col.base();
        for c in self.cellules_in(rect, t) {
            let epaisseur = (c.sommet - base).max(100.0);
            out.push(Cloud::depuis(
                c.id,
                (c.x, c.y),
                base,
                epaisseur,
                c.rayon,
                col,
                c.rayon / col.niveaux[0].rayon,
            ));
            if let Some(n) = out.last_mut() {
                n.pluie = c.pluie;
                n.vie = c.vie;
                n.enclume = c.enclume;
                n.tornade = c.tornade;
                let (hx, hy) = vent(self.cond.wind, &self.cond.ciel, col.sommet());
                let norme = hx.hypot(hy).max(0.1);
                n.sens = (hx / norme, hy / norme);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Conditions;
    use crate::ciel::Ciel;

    fn jour_d_orage(vent_haut: Option<[(f64, f64); 3]>) -> Atmosphere {
        Atmosphere::new(
            11,
            Conditions {
                zi: 2_000.0,
                lcl: 900.0,
                wstar: 2.5,
                trigger: 0.9,
                wind: (0.0, 8.0),
                ciel: Ciel {
                    t_sol: 30.0,
                    inversion: 0.3,
                    gradient: 7.5,
                    humidite: 0.7,
                    vent_haut,
                    ..Ciel::default()
                },
                ..Conditions::belle_journee()
            },
        )
    }

    #[test]
    fn les_ciels_predefinis_tiennent_leurs_promesses() {
        let jour = Atmosphere::new(1, Conditions::orageuse());
        assert!(jour.orage.is_some() && jour.stp < 1.0);
        assert!(Atmosphere::new(1, Conditions::tornadique()).stp >= 1.0);
    }

    const GRAND: (f64, f64, f64, f64) = (-60_000.0, -60_000.0, 60_000.0, 60_000.0);

    #[test]
    fn pas_d_orage_par_beau_temps() {
        let a = Atmosphere::new(3, Conditions::belle_journee());
        assert!(a.cellules_in(GRAND, 3_600.0).is_empty());
    }

    #[test]
    fn les_cellules_grandissent_pleuvent_et_agissent_sur_le_vol() {
        let a = jour_d_orage(None);
        let cellules = a.cellules_in(GRAND, 7_200.0);
        assert!(!cellules.is_empty());
        assert!(cellules.iter().any(|c| c.pluie > 0.2 && c.sommet > 6_000.0));
        let c = cellules
            .iter()
            .max_by(|a, b| a.pluie.total_cmp(&b.pluie))
            .expect("une cellule");
        // Rabattant sous la pluie, sous le vent (ici au nord) de la tour.
        let w = a.vent_orages(c.x, c.y + c.rayon, 600.0, 7_200.0);
        assert!(w.z < -2.0, "{w:?}");
        assert!(a.cumulus_in(GRAND, 7_200.0).iter().any(|n| n.pluie > 0.2));
    }

    #[test]
    fn la_tornade_exige_un_vent_qui_tourne_et_sa_forme_suit_sa_force() {
        let calme = jour_d_orage(None);
        assert!(calme.stp < 1.0);
        let tournant = jour_d_orage(Some([(12.0, 12.0), (20.0, 5.0), (32.0, 0.0)]));
        assert!(tournant.stp >= 1.0, "{}", tournant.stp);
        let vue = (0..200).any(|k| {
            tournant
                .cellules_in(GRAND, 3_600.0 + 120.0 * f64::from(k))
                .iter()
                .any(|c| c.tornade.is_some())
        });
        assert!(vue);
        let faible = Tornade {
            x: 0.0,
            y: 0.0,
            vitesse: 45.0,
            coeur: 80.0,
        };
        let forte = Tornade {
            vitesse: 100.0,
            ..faible
        };
        // Base à 900 m : la faible ne touche pas le sol, la forte oui ; le tube s'évase vers le nuage.
        assert!(faible.rayon_condense(0.0, 900.0).is_none());
        assert!(faible.rayon_condense(880.0, 900.0).is_some());
        let (bas, haut) = (
            forte.rayon_condense(0.0, 900.0),
            forte.rayon_condense(800.0, 900.0),
        );
        assert!(bas.is_some() && haut > bas);
        // Vent tangentiel maximal au bord du cœur.
        let v = forte.vent(80.0, 0.0, 500.0);
        assert!((v.y - 100.0).abs() < 1.0, "{v:?}");
    }
}
