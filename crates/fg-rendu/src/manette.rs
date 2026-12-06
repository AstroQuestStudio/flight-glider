//! Boutons de la manette en vol : palonnier (gâchettes hautes), largage (B), volets (croix haut et bas), gaz (croix gauche et
//! droite), train (Y), vidange du ballast (X), caméra (Select). Le stick gauche (inclinaison, tangage) et la gâchette basse droite
//! (aérofreins) sont lus dans `scene::input`. **Non essayé avec une vraie manette** (aucun matériel sur la machine de
//! développement) : seule la traduction boutons → intentions est testée.

use bevy::prelude::*;

/// État des boutons utiles, lu sur une manette (ou construit à la main dans les tests).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PadButtons {
    pub bumper_left: bool,
    pub bumper_right: bool,
    pub release: bool,
    pub dpad_up_pressed: bool,
    pub dpad_down_pressed: bool,
    pub dpad_left: bool,
    pub dpad_right: bool,
    pub gear_pressed: bool,
    pub dump_pressed: bool,
    pub camera_pressed: bool,
}

/// Ce que les boutons demandent au cœur.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PadIntent {
    /// −1 à gauche, +1 à droite.
    pub rudder: f64,
    pub release: bool,
    /// +1 : un cran vers l'atterrissage, −1 : un cran vers la vitesse.
    pub flap_step: i8,
    /// Variation des gaz en fraction par seconde (−1, 0, +1).
    pub throttle_rate: f64,
    pub toggle_gear: bool,
    pub toggle_dump: bool,
    pub next_camera: bool,
}

pub fn intent(b: &PadButtons) -> PadIntent {
    PadIntent {
        rudder: f64::from(i8::from(b.bumper_right) - i8::from(b.bumper_left)),
        release: b.release,
        flap_step: i8::from(b.dpad_up_pressed) - i8::from(b.dpad_down_pressed),
        throttle_rate: f64::from(i8::from(b.dpad_right) - i8::from(b.dpad_left)),
        toggle_gear: b.gear_pressed,
        toggle_dump: b.dump_pressed,
        next_camera: b.camera_pressed,
    }
}

/// Lit les boutons d'une manette.
pub fn read(pad: &Gamepad) -> PadButtons {
    PadButtons {
        bumper_left: pad.pressed(GamepadButton::LeftTrigger),
        bumper_right: pad.pressed(GamepadButton::RightTrigger),
        release: pad.pressed(GamepadButton::East),
        dpad_up_pressed: pad.just_pressed(GamepadButton::DPadUp),
        dpad_down_pressed: pad.just_pressed(GamepadButton::DPadDown),
        dpad_left: pad.pressed(GamepadButton::DPadLeft),
        dpad_right: pad.pressed(GamepadButton::DPadRight),
        gear_pressed: pad.just_pressed(GamepadButton::North),
        dump_pressed: pad.just_pressed(GamepadButton::West),
        camera_pressed: pad.just_pressed(GamepadButton::Select),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rien_d_appuye_ne_demande_rien() {
        assert_eq!(intent(&PadButtons::default()), PadIntent::default());
    }

    #[test]
    fn les_gachettes_hautes_font_le_palonnier_et_s_annulent() {
        let b = |l, r| PadButtons {
            bumper_left: l,
            bumper_right: r,
            ..Default::default()
        };
        assert_eq!(intent(&b(true, false)).rudder, -1.0);
        assert_eq!(intent(&b(false, true)).rudder, 1.0);
        assert_eq!(intent(&b(true, true)).rudder, 0.0);
    }

    #[test]
    fn la_croix_regle_volets_et_gaz() {
        let up = intent(&PadButtons {
            dpad_up_pressed: true,
            ..Default::default()
        });
        assert_eq!(up.flap_step, 1);
        let both = intent(&PadButtons {
            dpad_up_pressed: true,
            dpad_down_pressed: true,
            ..Default::default()
        });
        assert_eq!(both.flap_step, 0);
        let t = |l, r| {
            intent(&PadButtons {
                dpad_left: l,
                dpad_right: r,
                ..Default::default()
            })
            .throttle_rate
        };
        assert_eq!(
            (t(true, false), t(false, true), t(true, true)),
            (-1.0, 1.0, 0.0)
        );
    }

    #[test]
    fn largage_train_vidange_et_camera() {
        let i = intent(&PadButtons {
            release: true,
            gear_pressed: true,
            dump_pressed: true,
            camera_pressed: true,
            ..Default::default()
        });
        assert!(i.release && i.toggle_gear && i.toggle_dump && i.next_camera);
    }
}
