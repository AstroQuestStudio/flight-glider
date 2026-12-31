//! Le vent près du sol tel que le rendu le montre : il couche l'herbe, pousse les vagues et étire les fumées. C'est le
//! repère d'un pilote qui doit se poser dans un champ, il vient donc de la météo simulée, pas d'une animation au hasard.

use std::f32::consts::TAU;

use bevy::prelude::*;

use crate::Clock;

/// Période (m) du chemin parcouru par les rafales : un multiple des longueurs d'onde des shaders qui le lisent.
const BOUCLE_M: f32 = 1_200.0;
/// Vent (m/s) au-delà duquel l'herbe ne se couche pas davantage.
const PLEIN_MS: f32 = 8.0;
/// Hauteur (m) où le vent est lu : celle des toits.
const HAUTEUR_M: f64 = 5.0;

#[derive(Resource, Clone, Copy, Debug)]
pub struct Brise {
    /// Direction vers où souffle le vent, dans le repère de rendu (x est, z sud).
    pub dir: Vec2,
    /// Vitesse (m/s).
    pub ms: f32,
    /// Chemin parcouru par l'air depuis le lancement, ramené dans `[0, BOUCLE_M[` : la phase des rafales et des bouffées.
    pub avance: f32,
}

impl Default for Brise {
    fn default() -> Self {
        Self {
            dir: Vec2::X,
            ms: 0.0,
            avance: 0.0,
        }
    }
}

impl Brise {
    fn suivre(&mut self, (est, nord): (f64, f64), dt: f32) {
        let v = Vec2::new(est as f32, -nord as f32);
        self.ms = v.length();
        if self.ms > 0.05 {
            self.dir = v / self.ms;
        }
        self.avance = (self.avance + self.ms * dt).rem_euclid(BOUCLE_M);
    }

    /// Pour les shaders d'herbe : xy direction, z chemin parcouru, w force de 0 à 1.
    pub fn uniforme(&self) -> Vec4 {
        Vec4::new(
            self.dir.x,
            self.dir.y,
            self.avance,
            (self.ms / PLEIN_MS).clamp(0.0, 1.0),
        )
    }

    /// Angle (rad) du vent dans le plan (est, nord), par pas de 10° : une vague qui tournerait en continu scintillerait.
    pub fn angle_plan(&self) -> f32 {
        let pas = TAU / 36.0;
        ((-self.dir.y).atan2(self.dir.x) / pas).round() * pas
    }
}

pub fn update(time: Res<Time>, clock: Res<Clock>, mut brise: ResMut<Brise>) {
    brise.suivre(clock.sim.atmo.mean_wind(HAUTEUR_M), time.delta_secs());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_vent_d_ouest_pousse_vers_l_est_et_les_rafales_avancent() {
        let mut b = Brise::default();
        b.suivre((4.0, 0.0), 1.0);
        assert_eq!(b.uniforme(), Vec4::new(1.0, 0.0, 4.0, 0.5));
        assert_eq!(b.angle_plan(), 0.0);
        // Vent du sud (il souffle vers le nord) : vers -z au rendu, angle +90° dans le plan.
        b.suivre((0.0, 3.0), 500.0);
        assert!((b.dir - Vec2::new(0.0, -1.0)).length() < 1e-6);
        assert!((b.angle_plan() - TAU / 4.0).abs() < 1e-5);
        assert!((b.avance - 304.0).abs() < 1e-3, "{}", b.avance);
    }

    #[test]
    fn par_calme_plat_la_direction_reste_la_derniere_connue() {
        let mut b = Brise::default();
        b.suivre((0.0, -2.0), 1.0);
        b.suivre((0.0, 0.0), 1.0);
        assert_eq!((b.ms, b.dir), (0.0, Vec2::new(0.0, 1.0)));
    }
}
