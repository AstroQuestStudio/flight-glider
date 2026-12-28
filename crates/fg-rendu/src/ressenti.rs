//! Corps du pilote : la tête s'enfonce sous facteur de charge, cahote au roulage, tremble au décrochage et recule à
//! l'accélération. Effet **visuel** sur la caméra à la première personne ; il n'agit pas sur le vol.
//!
//! La tête est une masse sur un ressort amorti. La résonance verticale du corps assis est vers 5 Hz (Fairley et Griffin,
//! 1989, *J. Biomechanics* 22(2):81-94) : sous 1 g de plus elle descend alors de g/(2π·5)², soit environ 1 cm.
//!
//! **NON VÉRIFIÉ** : l'amortissement, le grossissement à l'écran et les excitations du roulage et du décrochage sont choisis
//! pour que l'effet se lise sans gêner, pas mesurés.

use std::f64::consts::TAU;

use bevy::{math::DVec3, prelude::*};
use fg_sim::{Snapshot, Status};

use crate::{
    Clock,
    scene::{CamMode, MainCamera},
    ui::reglages::PrefInterface,
};

const G: f64 = 9.81;
const PULSATION: f64 = TAU * 5.0;
const AMORTISSEMENT: f64 = 0.4;
/// Le mouvement réel, de l'ordre du centimètre, se voit à peine sur un écran : il est doublé.
const GROSSI: f32 = 2.0;
/// Course maximale de la tête avant grossissement (m), harnais serré.
const COURSE_M: f64 = 0.02;
/// Pas d'intégration (s).
const PAS_S: f64 = 1.0 / 240.0;

/// Ce que le corps subit entre deux pas de la simulation, pesanteur au repos exclue.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Efforts {
    /// Facteur de charge moins un.
    pub surcharge: f64,
    /// Accélération vers l'avant (m/s²).
    pub avant: f64,
    /// Vitesse au sol pendant le roulage (m/s), 0 en l'air.
    pub roulage: f64,
    /// Secousse du décrochage (0 à 1).
    pub buffet: f64,
}

pub fn efforts(prev: &Snapshot, cur: &Snapshot) -> Efforts {
    let dt = cur.time - prev.time;
    if dt <= 0.0 || cur.status == Status::Crashed {
        return Efforts::default();
    }
    // Même seuil que le bruit de roulement.
    let sol = cur.agl < 0.6;
    let vitesse = cur.vel.truncate().length();
    let acc = (cur.vel - prev.vel) / dt;
    let (s, c) = cur.heading.sin_cos();
    Efforts {
        // Au sol, la roue porte le poids que l'aile ne porte pas : seuls les chocs verticaux comptent.
        surcharge: if sol {
            (acc.z / G).clamp(-1.0, 2.0)
        } else {
            (cur.load_factor - 1.0).clamp(-3.0, 5.0)
        },
        avant: (acc.x * c + acc.y * s).clamp(-8.0, 8.0),
        roulage: if sol && vitesse > 1.0 { vitesse } else { 0.0 },
        buffet: if cur.status == Status::Flying && !sol {
            ((0.82 - cur.attached) / 0.5).clamp(0.0, 1.0)
        } else {
            0.0
        },
    }
}

/// Accélération appliquée à la tête (droite, haut, arrière), après `route` mètres roulés, à l'instant `t`.
fn excitation(e: &Efforts, route: f64, t: f64) -> DVec3 {
    let mut f = DVec3::new(0.0, -e.surcharge * G, e.avant);
    if e.roulage > 0.0 {
        // Bosses d'une piste en herbe : deux longueurs d'onde verticales, une de travers.
        let a = 1.5 * (e.roulage / 20.0).min(1.0);
        f.y += a * ((TAU * route / 4.0).sin() + 0.5 * (TAU * route / 1.8 + 2.0).sin());
        f.x += 0.4 * a * (TAU * route / 6.5 + 1.0).sin();
    }
    if e.buffet > 0.0 {
        let a = 5.0 * e.buffet;
        f.y += a * ((TAU * 9.0 * t).sin() + 0.5 * (TAU * 13.7 * t + 1.0).sin());
        f.x += 0.6 * a * (TAU * 11.3 * t + 4.0).sin();
    }
    f
}

#[derive(Resource, Default, Debug, Clone, Copy)]
pub struct Ressenti {
    pos: DVec3,
    vit: DVec3,
    route: f64,
    instant: Option<f64>,
}

impl Ressenti {
    /// Avance jusqu'à l'instant `t` de la simulation (arrêté en pause) ; renvoie le décalage de l'œil (droite, haut,
    /// arrière) en mètres.
    pub fn avancer(&mut self, e: &Efforts, t: f64) -> Vec3 {
        let dt = self.instant.map_or(0.0, |a| (t - a).clamp(0.0, 0.1));
        self.instant = Some(t);
        let pas = (dt / PAS_S).ceil() as u32;
        for k in 1..=pas {
            let h = dt / f64::from(pas);
            self.route += e.roulage * h;
            let acc = excitation(e, self.route, t - dt + f64::from(k) * h)
                - self.pos * (PULSATION * PULSATION)
                - self.vit * (2.0 * AMORTISSEMENT * PULSATION);
            self.vit += acc * h;
            self.pos =
                (self.pos + self.vit * h).clamp(DVec3::splat(-COURSE_M), DVec3::splat(COURSE_M));
        }
        self.pos.as_vec3() * GROSSI
    }
}

/// Déplace l'œil du pilote dans les vues de l'habitacle. Coupé par « Réduire les animations » ou « Mouvements de la tête ».
pub fn apply(
    clock: Res<Clock>,
    mode: Res<CamMode>,
    pref: Option<Res<PrefInterface>>,
    mut lue: Local<Option<PrefInterface>>,
    mut corps: ResMut<Ressenti>,
    mut cam: Query<&mut Transform, With<MainCamera>>,
) {
    // Sans le menu (lancement direct), la préférence vient du fichier, lu une fois.
    let pref = match &pref {
        Some(p) => &**p,
        None => lue.get_or_insert_with(PrefInterface::charger),
    };
    let t = clock.prev.time + (clock.cur.time - clock.prev.time) * clock.alpha();
    let decalage = corps.avancer(&efforts(&clock.prev, &clock.cur), t);
    if !pref.mouvements_tete
        || pref.animations_reduites
        || !matches!(*mode, CamMode::Cockpit | CamMode::Wool)
    {
        return;
    }
    if let Ok(mut t) = cam.single_mut() {
        let monde = t.rotation * decalage;
        t.translation += monde;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn suivre(e: Efforts, duree: f64) -> (Ressenti, Vec<Vec3>) {
        let mut r = Ressenti::default();
        let vus = (0..=(duree * 60.0) as u32)
            .map(|k| r.avancer(&e, f64::from(k) / 60.0))
            .collect();
        (r, vus)
    }

    #[test]
    fn au_repos_la_tete_ne_bouge_pas() {
        let (_, vus) = suivre(Efforts::default(), 1.0);
        assert!(vus.iter().all(|v| *v == Vec3::ZERO));
    }

    #[test]
    fn sous_deux_g_elle_s_enfonce_de_la_fleche_du_ressort() {
        let e = Efforts {
            surcharge: 1.0,
            ..Efforts::default()
        };
        let (_, vus) = suivre(e, 2.0);
        let attendu = -(G / (PULSATION * PULSATION)) as f32 * GROSSI;
        let fin = vus.last().unwrap();
        assert!((fin.y - attendu).abs() < 2e-4, "{fin} pour {attendu}");
        // Un ressort peu amorti dépasse sa position d'équilibre avant d'y revenir.
        assert!(vus.iter().any(|v| v.y < attendu * 1.1));
    }

    #[test]
    fn elle_recule_a_l_acceleration_et_reste_dans_sa_course() {
        let e = Efforts {
            avant: 3.0,
            surcharge: 40.0,
            ..Efforts::default()
        };
        let (_, vus) = suivre(e, 1.0);
        assert!(vus.last().unwrap().z > 0.0);
        let course = COURSE_M as f32 * GROSSI + 1e-6;
        assert!(vus.iter().all(|v| v.abs().max_element() <= course));
    }

    #[test]
    fn le_buffet_et_le_roulage_secouent_de_quelques_millimetres() {
        for e in [
            Efforts {
                buffet: 1.0,
                ..Efforts::default()
            },
            Efforts {
                roulage: 20.0,
                ..Efforts::default()
            },
        ] {
            let (_, vus) = suivre(e, 3.0);
            let haut = vus.iter().skip(60).map(|v| v.y).fold(f32::MIN, f32::max);
            let bas = vus.iter().skip(60).map(|v| v.y).fold(f32::MAX, f32::min);
            assert!(
                (0.003..0.03).contains(&(haut - bas)),
                "{e:?} : {}",
                haut - bas
            );
        }
    }

    #[test]
    fn en_pause_rien_ne_bouge() {
        let e = Efforts {
            buffet: 1.0,
            ..Efforts::default()
        };
        let (mut r, vus) = suivre(e, 0.5);
        let a = r.avancer(&e, 0.5);
        assert_eq!(a, *vus.last().unwrap());
        assert_eq!(r.avancer(&e, 0.5), a);
    }

    #[test]
    fn a_l_arret_sur_la_piste_la_tete_ne_flotte_pas() {
        // L'aile ne porte rien à l'arrêt (facteur de charge nul) : c'est la roue qui porte.
        let mut s = fg_sim::Sim::new(fg_sim::Scenario::demo()).snapshot();
        s.agl = 0.3;
        s.load_factor = 0.0;
        s.vel = fg_sim::fg_base::DVec3::ZERO;
        let mut suivant = s;
        suivant.time += 0.01;
        assert_eq!(efforts(&s, &suivant), Efforts::default());
    }
}
