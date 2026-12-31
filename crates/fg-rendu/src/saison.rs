//! Ce que le mois fait à l'herbe et au sol végétalisé. La photo aérienne est prise à la belle saison : sans cela un pré de
//! janvier serait aussi vert qu'en juin. Teintes, paille et hauteurs réglées à l'œil : NON VÉRIFIÉES.

use bevy::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Saison {
    /// Multiplicateur (linéaire) de la couleur d'un sol végétalisé.
    pub teinte: Vec3,
    /// Part de l'herbe sèche (0 : tout est vert).
    pub paille: f32,
    /// Hauteur des brins, rapportée à celle de juin.
    pub hauteur: f32,
}

impl Saison {
    pub fn du_mois(mois: u32) -> Self {
        let (teinte, paille, hauteur) = match mois {
            12 | 1 | 2 => ([1.04, 0.83, 0.82], 0.55, 0.6),
            3 => ([1.02, 0.91, 0.85], 0.35, 0.7),
            4 => ([0.96, 1.05, 0.90], 0.05, 0.9),
            8 => ([1.14, 1.0, 0.85], 0.25, 0.85),
            7 | 9 => ([1.04, 0.99, 0.93], 0.1, 0.95),
            10 => ([1.03, 0.93, 0.87], 0.18, 0.85),
            11 => ([1.04, 0.88, 0.83], 0.35, 0.75),
            _ => ([1.0, 1.0, 1.0], 0.0, 1.0),
        };
        Self {
            teinte: Vec3::from(teinte),
            paille,
            hauteur,
        }
    }

    /// Pour les shaders : xyz teinte, w paille.
    pub fn uniforme(&self) -> Vec4 {
        self.teinte.extend(self.paille)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn juin_laisse_la_photo_telle_quelle_et_janvier_la_fane() {
        let juin = Saison::du_mois(6);
        assert_eq!(juin.uniforme(), Vec4::new(1.0, 1.0, 1.0, 0.0));
        assert_eq!(juin.hauteur, 1.0);
        let janvier = Saison::du_mois(1);
        assert!(janvier.teinte.y < juin.teinte.y && janvier.paille > 0.5);
        assert!(janvier.hauteur < juin.hauteur);
    }
}
