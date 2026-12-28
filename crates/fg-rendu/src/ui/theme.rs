//! Jetons de l'interface : couleurs, typographie, rayons, espacements.
//!
//! Direction : verre sombre, un seul accent bleu ciel, deux graisses (normal et semi-gras), beaucoup d'air. Toutes les
//! tailles sont en pixels logiques pour une fenêtre de 1080 px de haut : `echelle_ecran` adapte à 720p, 1440p et
//! aux fenêtres ultra larges.

use bevy::prelude::*;

/// Accent unique : bleu ciel.
pub const ACCENT: Color = Color::srgb(0.36, 0.78, 1.0);
/// Accent atténué (fonds de sélection, remplissages).
pub const ACCENT_FOND: Color = Color::srgba(0.36, 0.78, 1.0, 0.16);
pub const ACCENT_FORT: Color = Color::srgba(0.36, 0.78, 1.0, 0.30);

/// Verre : panneau principal et surface secondaire (champs, lignes, pastilles).
// Le mélange se fait en espace linéaire : sous 0,97 un marqueur blanc du globe reste lisible À TRAVERS le panneau.
pub const VERRE: Color = Color::srgba(0.045, 0.06, 0.085, 0.975);
pub const VERRE_PROFOND: Color = Color::srgba(0.03, 0.04, 0.06, 0.99);
/// Élément choisi posé sur un décor clair : verre teinté d'accent.
pub const VERRE_CHOISI: Color = Color::srgba(0.07, 0.20, 0.31, 0.975);
pub const SURFACE: Color = Color::srgba(1.0, 1.0, 1.0, 0.06);
pub const SURFACE_SURVOL: Color = Color::srgba(1.0, 1.0, 1.0, 0.12);
pub const BORDURE: Color = Color::srgba(1.0, 1.0, 1.0, 0.13);
pub const BORDURE_FORTE: Color = Color::srgba(1.0, 1.0, 1.0, 0.26);
pub const SEPARATEUR: Color = Color::srgba(1.0, 1.0, 1.0, 0.09);

pub const TEXTE: Color = Color::srgb(0.95, 0.96, 0.98);
pub const TEXTE_2: Color = Color::srgb(0.70, 0.74, 0.80);
pub const TEXTE_3: Color = Color::srgb(0.48, 0.52, 0.58);
/// Texte sur fond d'accent.
pub const TEXTE_SUR_ACCENT: Color = Color::srgb(0.02, 0.07, 0.11);
pub const ALERTE: Color = Color::srgb(1.0, 0.72, 0.36);

/// Rayons des coins.
pub const R_PANNEAU: f32 = 16.0;
pub const R_CONTROLE: f32 = 10.0;
pub const R_PASTILLE: f32 = 999.0;

/// Tailles de texte.
pub const T_TITRE: f32 = 34.0;
pub const T_SOUS_TITRE: f32 = 22.0;
pub const T_CORPS: f32 = 17.0;
pub const T_PETIT: f32 = 14.0;

/// Hauteur des contrôles.
pub const HAUTEUR_CONTROLE: f32 = 40.0;

/// Les deux graisses de l'interface.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Graisse {
    Normal,
    Gras,
}

/// Police Barlow à la graisse demandée (police intégrée de Bevy avant le chargement des polices).
pub fn police(taille: f32, graisse: Graisse) -> TextFont {
    match super::FONTS.get() {
        Some(f) => {
            let h = match graisse {
                Graisse::Normal => &f.regular,
                Graisse::Gras => &f.semibold,
            };
            f.text(h, taille)
        }
        None => TextFont {
            font_size: FontSize::Px(taille),
            ..default()
        },
    }
}

/// Échelle d'interface : l'écran est dessiné pour 1080 px de haut. Les fenêtres très larges ne grossissent pas
/// l'interface (elle reste ancrée à gauche et à droite).
pub fn echelle_ecran(hauteur: f32) -> f32 {
    (hauteur / 1080.0).clamp(0.6, 2.0)
}

/// Éclaircit ou assombrit une couleur en conservant sa teinte (`k` > 1 éclaircit).
pub fn nuance(c: Color, k: f32) -> Color {
    let s = c.to_srgba();
    Color::srgba(
        (s.red * k).min(1.0),
        (s.green * k).min(1.0),
        (s.blue * k).min(1.0),
        s.alpha,
    )
}

/// Même couleur avec une autre opacité.
pub fn alpha(c: Color, a: f32) -> Color {
    let s = c.to_srgba();
    Color::srgba(s.red, s.green, s.blue, a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn l_echelle_suit_la_hauteur_sans_deborder() {
        assert!((echelle_ecran(1080.0) - 1.0).abs() < 1e-6);
        assert!(echelle_ecran(720.0) < 0.7);
        assert!(echelle_ecran(1440.0) > 1.3);
        assert_eq!(echelle_ecran(100.0), 0.6);
        assert_eq!(echelle_ecran(9000.0), 2.0);
    }

    #[test]
    fn nuance_et_alpha_gardent_la_teinte() {
        let c = nuance(Color::srgb(0.2, 0.4, 0.6), 1.5).to_srgba();
        assert!((c.red - 0.3).abs() < 1e-4 && (c.blue - 0.9).abs() < 1e-4);
        assert!((alpha(ACCENT, 0.3).to_srgba().alpha - 0.3).abs() < 1e-6);
    }
}
