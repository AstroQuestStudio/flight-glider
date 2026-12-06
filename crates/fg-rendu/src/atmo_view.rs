//! Touche **O** : affiche l'activité atmosphérique réelle autour du planeur, c'est-à-dire les ascendances du modèle
//! (`fg_atmo::Atmosphere::thermal_views_in`), pas un décor. Chaque thermique est une colonne verticale colorée par la force de
//! sa montée au centre (vert faible, jaune, rouge fort), avec des cercles à son rayon à trois hauteurs, la base du nuage
//! qui le surmonte, et un anneau bleu clair à deux rayons où l'air descend (compensation).
//!
//! C'est une aide à la lecture de la masse d'air, utile pour apprendre et pour mettre au point le modèle ; en vol réel on ne
//! voit pas les thermiques. Les lignes sont dessinées par les « gizmos » de Bevy : coût négligeable (quelques dizaines
//! de colonnes), et rien n'est calculé quand l'affichage est éteint.

use bevy::prelude::*;
use fg_sim::fg_base::DVec3;

use crate::{Clock, RenderOrigin, to_render};

/// Rayon (m) autour du planeur dans lequel on cherche les thermiques à dessiner.
const RANGE_M: f64 = 6_000.0;
/// Montée (m/s) en dessous de laquelle un thermique n'est pas dessiné (trop faible pour être utile).
const MIN_W: f64 = 0.4;
/// Montée (m/s) à laquelle la couleur est rouge.
const STRONG_W: f64 = 3.5;

#[derive(Resource, Default)]
pub struct AtmoOverlay {
    pub on: bool,
}

pub fn toggle(
    keys: Res<ButtonInput<KeyCode>>,
    keybinds: Res<crate::keybinds::Keybinds>,
    mut o: ResMut<AtmoOverlay>,
) {
    if keys.just_pressed(keybinds.key(crate::keybinds::BindAction::Thermals)) {
        o.on = !o.on;
        eprintln!(
            "ascendances : {}",
            if o.on { "affichées" } else { "masquées" }
        );
    }
}

/// Couleur d'un thermique selon sa montée au centre : vert (faible), jaune, rouge (fort).
pub fn thermal_color(core_w: f64, alpha: f32) -> Color {
    let k = ((core_w - MIN_W) / (STRONG_W - MIN_W)).clamp(0.0, 1.0) as f32;
    let (r, g) = if k < 0.5 {
        (2.0 * k, 0.85)
    } else {
        (1.0, 0.85 * (2.0 - 2.0 * k))
    };
    Color::srgba(r, g, 0.15, alpha)
}

pub fn draw(o: Res<AtmoOverlay>, clock: Res<Clock>, origin: Res<RenderOrigin>, mut gizmos: Gizmos) {
    if !o.on {
        return;
    }
    let _prof = crate::prof::scope("atmo_view::draw");
    let g = clock.cur.pos;
    let rect = (g.x - RANGE_M, g.y - RANGE_M, g.x + RANGE_M, g.y + RANGE_M);
    // Les cercles sont dans le plan horizontal : la normale par défaut des gizmos est +Z, on la couche sur +Y (haut).
    let flat = Quat::from_rotation_arc(Vec3::Z, Vec3::Y);
    for th in clock.sim.atmo.thermal_views_in(rect, clock.cur.time) {
        if th.core_w < MIN_W || (th.x - g.x).hypot(th.y - g.y) > RANGE_M {
            continue;
        }
        let ground = clock.sim.ground.height(th.x, th.y);
        let top = ground + th.top_agl;
        // Le sommet du dessin : la base du nuage s'il y en a un, sinon 90 % de la couche.
        let draw_top = ground + th.cloud_base_agl.unwrap_or(0.9 * th.top_agl);
        let color = thermal_color(th.core_w, 0.55);
        let at = |z: f64| to_render(DVec3::new(th.x, th.y, z), origin.0);
        gizmos.line(at(ground), at(draw_top), color);
        for frac in [0.30, 0.60, 0.85] {
            let z = ground + frac * (draw_top - ground);
            gizmos.circle(
                Isometry3d::new(at(z), flat),
                th.radius_mid as f32,
                thermal_color(th.core_w, 0.34),
            );
        }
        // Anneau de compensation (l'air descend autour du noyau), à mi-hauteur.
        let z_mid = ground + 0.55 * (draw_top - ground);
        gizmos.circle(
            Isometry3d::new(at(z_mid), flat),
            2.0 * th.radius_mid as f32,
            Color::srgba(0.35, 0.65, 1.0, 0.18),
        );
        // Sommet de la couche (trait court) : jusqu'où le thermique monte, nuage ou non.
        gizmos.line(
            at(draw_top),
            at(top.max(draw_top)),
            thermal_color(th.core_w, 0.25),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_couleur_va_du_vert_au_rouge_avec_la_montee() {
        let c = |w: f64| thermal_color(w, 1.0).to_srgba();
        let faible = c(MIN_W);
        let moyen = c(0.5 * (MIN_W + STRONG_W));
        let fort = c(STRONG_W);
        assert!(faible.green > faible.red, "faible : vert");
        assert!(moyen.red > 0.9 && moyen.green > 0.7, "moyen : jaune");
        assert!(fort.red > 0.9 && fort.green < 0.1, "fort : rouge");
        // Hors bornes : saturé, sans panique ni NaN.
        for w in [-5.0, 0.0, 100.0] {
            let s = c(w);
            assert!(s.red.is_finite() && s.green.is_finite());
        }
    }

    #[test]
    fn l_affichage_est_eteint_par_defaut() {
        assert!(!AtmoOverlay::default().on);
    }
}
