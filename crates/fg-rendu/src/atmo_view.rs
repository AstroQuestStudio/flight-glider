//! Touche **O** : affiche l'activité atmosphérique réelle autour du planeur, c'est-à-dire les ascendances du modèle
//! (`fg_atmo::Atmosphere::thermal_views_in`), pas un décor. Chaque thermique est une colonne colorée par la force de
//! sa montée au centre (vert faible, jaune, rouge fort), avec des cercles à son rayon à trois hauteurs, la base du nuage
//! qui le surmonte, penchée par le vent comme dans le modèle, des chevrons qui montent à la vitesse de l'air, et un anneau bleu clair à deux rayons où l'air descend (compensation).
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

/// Nombre de segments de l'axe dessiné.
const SEGMENTS: usize = 10;
/// Chevrons qui montent le long de chaque colonne.
const CHEVRONS: usize = 4;

/// Hauteur (fraction de la colonne) du chevron `rang` à l'instant `t` : ils montent à la vitesse de l'air et repartent
/// d'en bas.
fn chevron(t: f64, w: f64, hauteur: f64, rang: usize) -> f64 {
    (t * w / hauteur.max(1.0) + rang as f64 / CHEVRONS as f64).rem_euclid(1.0)
}

pub fn draw(o: Res<AtmoOverlay>, clock: Res<Clock>, origin: Res<RenderOrigin>, mut gizmos: Gizmos) {
    if !o.on {
        return;
    }
    let _prof = crate::prof::scope("atmo_view::draw");
    let g = clock.cur.pos;
    let atmo = &clock.sim.atmo;
    let rect = (g.x - RANGE_M, g.y - RANGE_M, g.x + RANGE_M, g.y + RANGE_M);
    // Les cercles sont dans le plan horizontal : la normale par défaut des gizmos est +Z, on la couche sur +Y (haut).
    let flat = Quat::from_rotation_arc(Vec3::Z, Vec3::Y);
    for th in atmo.thermal_views_in(rect, clock.cur.time) {
        if th.core_w < MIN_W || (th.x - g.x).hypot(th.y - g.y) > RANGE_M {
            continue;
        }
        let ground = clock.sim.ground.height(th.x, th.y);
        // Le sommet du dessin : la base du nuage s'il y en a un, sinon 90 % de la couche.
        let haut = th.cloud_base_agl.unwrap_or(0.9 * th.top_agl);
        // Point de l'axe à la fraction `f` de la hauteur, penché par le vent comme dans le modèle d'air.
        let axe = |f: f64| {
            let agl = f * haut;
            let (ax, ay) = atmo.axe_thermique(th.force, agl);
            to_render(DVec3::new(th.x + ax, th.y + ay, ground + agl), origin.0)
        };
        let points: [Vec3; SEGMENTS + 1] = std::array::from_fn(|i| axe(i as f64 / SEGMENTS as f64));
        gizmos.linestrip(points, thermal_color(th.core_w, 0.55));
        for frac in [0.30, 0.60, 0.85] {
            gizmos.circle(
                Isometry3d::new(axe(frac), flat),
                th.radius_mid as f32,
                thermal_color(th.core_w, 0.34),
            );
        }
        // Chevrons montants : sens et force de l'ascendance d'un coup d'œil.
        let taille = 0.3 * th.radius_mid as f32;
        for rang in 0..CHEVRONS {
            let f = chevron(clock.cur.time, th.core_w, haut, rang);
            let pointe = axe(f);
            let dos = (pointe - axe((f - 0.04).max(0.0))).normalize_or(Vec3::Y);
            let cote = dos.cross(Vec3::X).normalize_or(Vec3::Z) * taille;
            let base = pointe - dos * taille;
            let couleur = thermal_color(th.core_w, 0.8);
            for bord in [cote, -cote, dos.cross(cote), -dos.cross(cote)] {
                gizmos.line(base + bord, pointe, couleur);
            }
        }
        // Anneau de compensation (l'air descend autour du noyau), à mi-hauteur.
        gizmos.circle(
            Isometry3d::new(axe(0.55), flat),
            2.0 * th.radius_mid as f32,
            Color::srgba(0.35, 0.65, 1.0, 0.18),
        );
        // Sommet de la couche (trait court) : jusqu'où le thermique monte, nuage ou non.
        if th.top_agl > haut {
            gizmos.line(
                axe(1.0),
                axe(th.top_agl / haut),
                thermal_color(th.core_w, 0.25),
            );
        }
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
    fn les_chevrons_montent_et_repartent_d_en_bas() {
        let h = 1_000.0;
        assert_eq!(chevron(0.0, 2.0, h, 0), 0.0);
        assert!((chevron(100.0, 2.0, h, 0) - 0.2).abs() < 1e-9);
        assert!((chevron(600.0, 2.0, h, 0) - 0.2).abs() < 1e-9);
        assert!((chevron(0.0, 2.0, h, 1) - 0.25).abs() < 1e-9);
    }

    #[test]
    fn l_affichage_est_eteint_par_defaut() {
        assert!(!AtmoOverlay::default().on);
    }
}
