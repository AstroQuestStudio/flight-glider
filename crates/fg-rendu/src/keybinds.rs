//! Configuration des commandes clavier et des axes analogiques (`config/commandes.txt`).
//!
//! Trois profils : **AZERTY** (défaut français : `Z/S`, `Q/D`, `A/E`), **QWERTY** (`W/S`, `A/D`, `Q/E`) et
//! **Personnalisé** (réaffectation touche par touche depuis le menu Commandes). Les axes analogiques (manette, joystick,
//! palonnier) passent par une zone morte et une courbe exponentielle paramétrables.

use std::collections::HashMap;

use bevy::prelude::*;

pub const CONFIG_FILE: &str = "config/commandes.txt";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Azerty,
    Qwerty,
    Custom,
}

impl Preset {
    pub fn name(self) -> &'static str {
        match self {
            Preset::Azerty => "azerty",
            Preset::Qwerty => "qwerty",
            Preset::Custom => "perso",
        }
    }

    pub fn display(self) -> &'static str {
        match self {
            Preset::Azerty => "AZERTY (FR)",
            Preset::Qwerty => "QWERTY (EN)",
            Preset::Custom => "Personnalisé",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim() {
            "azerty" => Some(Preset::Azerty),
            "qwerty" => Some(Preset::Qwerty),
            "perso" => Some(Preset::Custom),
            _ => None,
        }
    }

    pub fn next_standard(self) -> Self {
        match self {
            Preset::Azerty => Preset::Qwerty,
            Preset::Qwerty | Preset::Custom => Preset::Azerty,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BindAction {
    RollLeft,
    RollRight,
    PitchDown,
    PitchUp,
    RudderLeft,
    RudderRight,
    Airbrakes,
    Release,
    TowReady,
    TowAbort,
    FlapsLanding,
    FlapsSpeed,
    Gear,
    Dump,
    Mast,
    Ignition,
    ThrottleUp,
    ThrottleDown,
    Camera,
    Pause,
    TimeFaster,
    TimeSlower,
    Restart,
    Hud,
    Thermals,
    VarioProfile,
    VarioMode,
    QuickHelp,
    /// Radio VHF : émettre (PTT). Séparée de la pause (CA-03).
    Radio,
    /// Revenir une dizaine de secondes en arrière (vol en solo).
    Rewind,
}

impl BindAction {
    pub const ALL: [BindAction; 30] = [
        BindAction::RollLeft,
        BindAction::RollRight,
        BindAction::PitchDown,
        BindAction::PitchUp,
        BindAction::RudderLeft,
        BindAction::RudderRight,
        BindAction::Airbrakes,
        BindAction::Release,
        BindAction::TowReady,
        BindAction::TowAbort,
        BindAction::FlapsLanding,
        BindAction::FlapsSpeed,
        BindAction::Gear,
        BindAction::Dump,
        BindAction::Mast,
        BindAction::Ignition,
        BindAction::ThrottleUp,
        BindAction::ThrottleDown,
        BindAction::Camera,
        BindAction::Pause,
        BindAction::TimeFaster,
        BindAction::TimeSlower,
        BindAction::Restart,
        BindAction::Hud,
        BindAction::Thermals,
        BindAction::VarioProfile,
        BindAction::VarioMode,
        BindAction::QuickHelp,
        BindAction::Radio,
        BindAction::Rewind,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::RollLeft => "roll_left",
            Self::RollRight => "roll_right",
            Self::PitchDown => "pitch_down",
            Self::PitchUp => "pitch_up",
            Self::RudderLeft => "rudder_left",
            Self::RudderRight => "rudder_right",
            Self::Airbrakes => "airbrakes",
            Self::Release => "release",
            Self::TowReady => "tow_ready",
            Self::TowAbort => "tow_abort",
            Self::FlapsLanding => "flaps_landing",
            Self::FlapsSpeed => "flaps_speed",
            Self::Gear => "gear",
            Self::Dump => "dump",
            Self::Mast => "mast",
            Self::Ignition => "ignition",
            Self::ThrottleUp => "throttle_up",
            Self::ThrottleDown => "throttle_down",
            Self::Camera => "camera",
            Self::Pause => "pause",
            Self::TimeFaster => "time_faster",
            Self::TimeSlower => "time_slower",
            Self::Restart => "restart",
            Self::Hud => "hud",
            Self::Thermals => "thermals",
            Self::VarioProfile => "vario_profile",
            Self::VarioMode => "vario_mode",
            Self::QuickHelp => "quick_help",
            Self::Radio => "radio",
            Self::Rewind => "rewind",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::RollLeft => "Inclinaison gauche (ailerons)",
            Self::RollRight => "Inclinaison droite (ailerons)",
            Self::PitchDown => "Piquer (manche avant)",
            Self::PitchUp => "Cabrer (manche arrière)",
            Self::RudderLeft => "Palonnier gauche",
            Self::RudderRight => "Palonnier droite",
            Self::Airbrakes => "Aérofreins (maintenir)",
            Self::Release => "Larguer le câble (maintenir)",
            Self::TowReady => "Attelage : attacher / prêt départ",
            Self::TowAbort => "Attelage : interrompre / freiner",
            Self::FlapsLanding => "Volets : vers l'atterrissage",
            Self::FlapsSpeed => "Volets : vers la vitesse",
            Self::Gear => "Train d'atterrissage",
            Self::Dump => "Vidange du ballast",
            Self::Mast => "Moto-planeur : sortir/rentrer mât",
            Self::Ignition => "Moto-planeur : contact",
            Self::ThrottleUp => "Gaz +",
            Self::ThrottleDown => "Gaz −",
            Self::Camera => "Changer de caméra",
            Self::Pause => "Pause simulation",
            Self::TimeFaster => "Vitesse du temps ×2",
            Self::TimeSlower => "Vitesse du temps ÷2",
            Self::Restart => "Recommencer le vol",
            Self::Hud => "Masquer / afficher le HUD",
            Self::Thermals => "Afficher les ascendances",
            Self::VarioProfile => "Son vario : profil",
            Self::VarioMode => "Son vario : mode vitesse",
            Self::QuickHelp => "Aide rapide commandes",
            Self::Radio => "Radio VHF : émettre (PTT)",
            Self::Rewind => "Revenir 10 s en arrière",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AxisSettings {
    pub deadzone: f32,
    pub expo: f32,
    pub invert_roll: bool,
    pub invert_pitch: bool,
    pub invert_rudder: bool,
}

impl Default for AxisSettings {
    fn default() -> Self {
        Self {
            deadzone: 0.06,
            expo: 0.35,
            invert_roll: false,
            invert_pitch: false,
            invert_rudder: false,
        }
    }
}

impl AxisSettings {
    /// Met en forme une entrée analogique brute dans [-1, 1] avec zone morte et courbe exponentielle cubique.
    pub fn shape(raw: f32, deadzone: f32, expo: f32, invert: bool) -> f64 {
        if !raw.is_finite() {
            return 0.0;
        }
        let dz = deadzone.clamp(0.0, 0.45);
        let mag = raw.abs().min(1.0);
        if mag <= dz {
            return 0.0;
        }
        let u = ((mag - dz) / (1.0 - dz)) as f64;
        let e = expo.clamp(0.0, 0.9) as f64;
        let curved = (1.0 - e) * u + e * u * u * u;
        let sign = if raw < 0.0 { -1.0 } else { 1.0 };
        let signed = sign * curved;
        if invert { -signed } else { signed }
    }
}

#[derive(Resource, Clone, Debug, PartialEq)]
pub struct Keybinds {
    pub preset: Preset,
    pub keys: HashMap<BindAction, KeyCode>,
    pub axis: AxisSettings,
}

impl Default for Keybinds {
    fn default() -> Self {
        Self::azerty()
    }
}

impl Keybinds {
    fn base_map(preset: Preset) -> HashMap<BindAction, KeyCode> {
        let mut m = HashMap::new();
        // Commandes communes aux deux dispositions.
        m.insert(BindAction::Airbrakes, KeyCode::Space);
        m.insert(BindAction::Release, KeyCode::KeyL);
        m.insert(BindAction::TowReady, KeyCode::KeyB);
        m.insert(BindAction::TowAbort, KeyCode::KeyN);
        m.insert(BindAction::FlapsLanding, KeyCode::KeyF);
        m.insert(BindAction::FlapsSpeed, KeyCode::KeyG);
        m.insert(BindAction::Gear, KeyCode::KeyT);
        m.insert(BindAction::Dump, KeyCode::KeyY);
        m.insert(BindAction::Mast, KeyCode::KeyM);
        m.insert(BindAction::Ignition, KeyCode::KeyI);
        m.insert(BindAction::ThrottleUp, KeyCode::KeyU);
        m.insert(BindAction::ThrottleDown, KeyCode::KeyJ);
        m.insert(BindAction::Camera, KeyCode::KeyC);
        m.insert(BindAction::Pause, KeyCode::KeyP);
        m.insert(BindAction::TimeFaster, KeyCode::Equal);
        m.insert(BindAction::TimeSlower, KeyCode::Minus);
        m.insert(BindAction::Rewind, KeyCode::Backspace);
        m.insert(BindAction::Restart, KeyCode::KeyR);
        m.insert(BindAction::Hud, KeyCode::KeyH);
        m.insert(BindAction::Thermals, KeyCode::KeyO);
        m.insert(BindAction::VarioProfile, KeyCode::KeyV);
        m.insert(BindAction::VarioMode, KeyCode::KeyK);
        m.insert(BindAction::QuickHelp, KeyCode::F1);
        m.insert(BindAction::Radio, KeyCode::KeyX);

        match preset {
            Preset::Azerty | Preset::Custom => {
                // Bevy lit les KeyCode par position physique (US) ou logique selon l'OS ; sous Windows Bevy 0.20,
                // KeyCode::KeyQ correspond à la touche A physique (gauche de Z), mais sur clavier AZERTY FR les joueurs
                // utilisent Z/S/Q/D (ou les flèches) pour inclinaison/tangage et A/E pour le palonnier.
                m.insert(BindAction::RollLeft, KeyCode::KeyQ);
                m.insert(BindAction::RollRight, KeyCode::KeyD);
                m.insert(BindAction::PitchDown, KeyCode::KeyZ);
                m.insert(BindAction::PitchUp, KeyCode::KeyS);
                m.insert(BindAction::RudderLeft, KeyCode::KeyA);
                m.insert(BindAction::RudderRight, KeyCode::KeyE);
            }
            Preset::Qwerty => {
                m.insert(BindAction::RollLeft, KeyCode::KeyA);
                m.insert(BindAction::RollRight, KeyCode::KeyD);
                m.insert(BindAction::PitchDown, KeyCode::KeyW);
                m.insert(BindAction::PitchUp, KeyCode::KeyS);
                m.insert(BindAction::RudderLeft, KeyCode::KeyQ);
                m.insert(BindAction::RudderRight, KeyCode::KeyE);
            }
        }
        m
    }

    pub fn azerty() -> Self {
        Self {
            preset: Preset::Azerty,
            keys: Self::base_map(Preset::Azerty),
            axis: AxisSettings::default(),
        }
    }

    #[allow(dead_code)] // disposition QWERTY choisie par réglage futur
    pub fn qwerty() -> Self {
        Self {
            preset: Preset::Qwerty,
            keys: Self::base_map(Preset::Qwerty),
            axis: AxisSettings::default(),
        }
    }

    pub fn set_preset(&mut self, p: Preset) {
        self.preset = p;
        if p != Preset::Custom {
            self.keys = Self::base_map(p);
        }
        self.save();
    }

    pub fn key(&self, a: BindAction) -> KeyCode {
        self.keys.get(&a).copied().unwrap_or(KeyCode::Unidentified(
            bevy::input::keyboard::NativeKeyCode::Unidentified,
        ))
    }

    pub fn set_key(&mut self, a: BindAction, k: KeyCode) {
        self.keys.insert(a, k);
        self.preset = Preset::Custom;
        self.save();
    }

    pub fn from_text(text: &str) -> Self {
        let mut kb = Self::azerty();
        for raw in text.lines() {
            let line = raw.split('#').next().unwrap_or("").trim();
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let k = k.trim();
            let v = v.trim();
            match k {
                "preset" => {
                    if let Some(p) = Preset::parse(v) {
                        kb.preset = p;
                        if p != Preset::Custom {
                            kb.keys = Self::base_map(p);
                        }
                    }
                }
                "deadzone" => {
                    if let Ok(x) = v.parse::<f32>()
                        && x.is_finite()
                    {
                        kb.axis.deadzone = x.clamp(0.0, 0.35);
                    }
                }
                "expo" => {
                    if let Ok(x) = v.parse::<f32>()
                        && x.is_finite()
                    {
                        kb.axis.expo = x.clamp(0.0, 0.85);
                    }
                }
                "invert_roll" => kb.axis.invert_roll = v == "1" || v == "true",
                "invert_pitch" => kb.axis.invert_pitch = v == "1" || v == "true",
                "invert_rudder" => kb.axis.invert_rudder = v == "1" || v == "true",
                _ => {
                    if let Some(action) = BindAction::ALL.into_iter().find(|a| a.id() == k)
                        && let Some(code) = parse_key(v)
                    {
                        kb.keys.insert(action, code);
                    }
                }
            }
        }
        kb
    }

    pub fn to_text(&self) -> String {
        let mut out = String::from("# Commandes clavier et axes de Flight Glider\n");
        out.push_str(&format!("preset={}\n", self.preset.name()));
        out.push_str(&format!("deadzone={:.2}\n", self.axis.deadzone));
        out.push_str(&format!("expo={:.2}\n", self.axis.expo));
        out.push_str(&format!(
            "invert_roll={}\n",
            u8::from(self.axis.invert_roll)
        ));
        out.push_str(&format!(
            "invert_pitch={}\n",
            u8::from(self.axis.invert_pitch)
        ));
        out.push_str(&format!(
            "invert_rudder={}\n",
            u8::from(self.axis.invert_rudder)
        ));
        for a in BindAction::ALL {
            if let Some(code) = self.keys.get(&a)
                && let Some(name) = serialize_key(*code)
            {
                out.push_str(&format!("{}={}\n", a.id(), name));
            }
        }
        out
    }

    pub fn load() -> Self {
        std::fs::read_to_string(CONFIG_FILE)
            .map(|t| Self::from_text(&t))
            .unwrap_or_default()
    }

    pub fn save(&self) {
        if std::fs::create_dir_all("config").is_ok() {
            let _ = std::fs::write(CONFIG_FILE, self.to_text());
        }
    }
}

pub fn key_label(k: KeyCode) -> &'static str {
    match k {
        KeyCode::KeyA => "A",
        KeyCode::KeyB => "B",
        KeyCode::KeyC => "C",
        KeyCode::KeyD => "D",
        KeyCode::KeyE => "E",
        KeyCode::KeyF => "F",
        KeyCode::KeyG => "G",
        KeyCode::KeyH => "H",
        KeyCode::KeyI => "I",
        KeyCode::KeyJ => "J",
        KeyCode::KeyK => "K",
        KeyCode::KeyL => "L",
        KeyCode::KeyM => "M",
        KeyCode::KeyN => "N",
        KeyCode::KeyO => "O",
        KeyCode::KeyP => "P",
        KeyCode::KeyQ => "Q",
        KeyCode::KeyR => "R",
        KeyCode::KeyS => "S",
        KeyCode::KeyT => "T",
        KeyCode::KeyU => "U",
        KeyCode::KeyV => "V",
        KeyCode::KeyW => "W",
        KeyCode::KeyX => "X",
        KeyCode::KeyY => "Y",
        KeyCode::KeyZ => "Z",
        KeyCode::Digit0 => "0",
        KeyCode::Digit1 => "1",
        KeyCode::Digit2 => "2",
        KeyCode::Digit3 => "3",
        KeyCode::Digit4 => "4",
        KeyCode::Digit5 => "5",
        KeyCode::Digit6 => "6",
        KeyCode::Digit7 => "7",
        KeyCode::Digit8 => "8",
        KeyCode::Digit9 => "9",
        KeyCode::Space => "Espace",
        KeyCode::Enter => "Entrée",
        KeyCode::Tab => "Tab",
        KeyCode::ShiftLeft => "Shift G",
        KeyCode::ShiftRight => "Shift D",
        KeyCode::ControlLeft => "Ctrl G",
        KeyCode::ControlRight => "Ctrl D",
        KeyCode::AltLeft => "Alt",
        KeyCode::ArrowUp => "Flèche ↑",
        KeyCode::ArrowDown => "Flèche ↓",
        KeyCode::ArrowLeft => "Flèche ←",
        KeyCode::ArrowRight => "Flèche →",
        KeyCode::Equal => "+",
        KeyCode::Minus => "−",
        KeyCode::NumpadAdd => "Pavé +",
        KeyCode::NumpadSubtract => "Pavé −",
        KeyCode::F1 => "F1",
        KeyCode::F2 => "F2",
        KeyCode::F3 => "F3",
        KeyCode::F4 => "F4",
        KeyCode::F8 => "F8",
        KeyCode::F9 => "F9",
        KeyCode::F10 => "F10",
        KeyCode::F12 => "F12",
        _ => "Touche",
    }
}

pub fn serialize_key(k: KeyCode) -> Option<&'static str> {
    let s = match k {
        KeyCode::KeyA => "KeyA",
        KeyCode::KeyB => "KeyB",
        KeyCode::KeyC => "KeyC",
        KeyCode::KeyD => "KeyD",
        KeyCode::KeyE => "KeyE",
        KeyCode::KeyF => "KeyF",
        KeyCode::KeyG => "KeyG",
        KeyCode::KeyH => "KeyH",
        KeyCode::KeyI => "KeyI",
        KeyCode::KeyJ => "KeyJ",
        KeyCode::KeyK => "KeyK",
        KeyCode::KeyL => "KeyL",
        KeyCode::KeyM => "KeyM",
        KeyCode::KeyN => "KeyN",
        KeyCode::KeyO => "KeyO",
        KeyCode::KeyP => "KeyP",
        KeyCode::KeyQ => "KeyQ",
        KeyCode::KeyR => "KeyR",
        KeyCode::KeyS => "KeyS",
        KeyCode::KeyT => "KeyT",
        KeyCode::KeyU => "KeyU",
        KeyCode::KeyV => "KeyV",
        KeyCode::KeyW => "KeyW",
        KeyCode::KeyX => "KeyX",
        KeyCode::KeyY => "KeyY",
        KeyCode::KeyZ => "KeyZ",
        KeyCode::Digit0 => "Digit0",
        KeyCode::Digit1 => "Digit1",
        KeyCode::Digit2 => "Digit2",
        KeyCode::Digit3 => "Digit3",
        KeyCode::Digit4 => "Digit4",
        KeyCode::Digit5 => "Digit5",
        KeyCode::Digit6 => "Digit6",
        KeyCode::Digit7 => "Digit7",
        KeyCode::Digit8 => "Digit8",
        KeyCode::Digit9 => "Digit9",
        KeyCode::Space => "Space",
        KeyCode::Enter => "Enter",
        KeyCode::Tab => "Tab",
        KeyCode::ShiftLeft => "ShiftLeft",
        KeyCode::ShiftRight => "ShiftRight",
        KeyCode::ControlLeft => "ControlLeft",
        KeyCode::ControlRight => "ControlRight",
        KeyCode::AltLeft => "AltLeft",
        KeyCode::ArrowUp => "ArrowUp",
        KeyCode::ArrowDown => "ArrowDown",
        KeyCode::ArrowLeft => "ArrowLeft",
        KeyCode::ArrowRight => "ArrowRight",
        KeyCode::Equal => "Equal",
        KeyCode::Minus => "Minus",
        KeyCode::NumpadAdd => "NumpadAdd",
        KeyCode::NumpadSubtract => "NumpadSubtract",
        KeyCode::F1 => "F1",
        KeyCode::F2 => "F2",
        KeyCode::F3 => "F3",
        KeyCode::F4 => "F4",
        KeyCode::F8 => "F8",
        KeyCode::F9 => "F9",
        KeyCode::F10 => "F10",
        KeyCode::F12 => "F12",
        _ => return None,
    };
    Some(s)
}

pub fn parse_key(s: &str) -> Option<KeyCode> {
    match s.trim() {
        "KeyA" => Some(KeyCode::KeyA),
        "KeyB" => Some(KeyCode::KeyB),
        "KeyC" => Some(KeyCode::KeyC),
        "KeyD" => Some(KeyCode::KeyD),
        "KeyE" => Some(KeyCode::KeyE),
        "KeyF" => Some(KeyCode::KeyF),
        "KeyG" => Some(KeyCode::KeyG),
        "KeyH" => Some(KeyCode::KeyH),
        "KeyI" => Some(KeyCode::KeyI),
        "KeyJ" => Some(KeyCode::KeyJ),
        "KeyK" => Some(KeyCode::KeyK),
        "KeyL" => Some(KeyCode::KeyL),
        "KeyM" => Some(KeyCode::KeyM),
        "KeyN" => Some(KeyCode::KeyN),
        "KeyO" => Some(KeyCode::KeyO),
        "KeyP" => Some(KeyCode::KeyP),
        "KeyQ" => Some(KeyCode::KeyQ),
        "KeyR" => Some(KeyCode::KeyR),
        "KeyS" => Some(KeyCode::KeyS),
        "KeyT" => Some(KeyCode::KeyT),
        "KeyU" => Some(KeyCode::KeyU),
        "KeyV" => Some(KeyCode::KeyV),
        "KeyW" => Some(KeyCode::KeyW),
        "KeyX" => Some(KeyCode::KeyX),
        "KeyY" => Some(KeyCode::KeyY),
        "KeyZ" => Some(KeyCode::KeyZ),
        "Digit0" => Some(KeyCode::Digit0),
        "Digit1" => Some(KeyCode::Digit1),
        "Digit2" => Some(KeyCode::Digit2),
        "Digit3" => Some(KeyCode::Digit3),
        "Digit4" => Some(KeyCode::Digit4),
        "Digit5" => Some(KeyCode::Digit5),
        "Digit6" => Some(KeyCode::Digit6),
        "Digit7" => Some(KeyCode::Digit7),
        "Digit8" => Some(KeyCode::Digit8),
        "Digit9" => Some(KeyCode::Digit9),
        "Space" => Some(KeyCode::Space),
        "Enter" => Some(KeyCode::Enter),
        "Tab" => Some(KeyCode::Tab),
        "ShiftLeft" => Some(KeyCode::ShiftLeft),
        "ShiftRight" => Some(KeyCode::ShiftRight),
        "ControlLeft" => Some(KeyCode::ControlLeft),
        "ControlRight" => Some(KeyCode::ControlRight),
        "AltLeft" => Some(KeyCode::AltLeft),
        "ArrowUp" => Some(KeyCode::ArrowUp),
        "ArrowDown" => Some(KeyCode::ArrowDown),
        "ArrowLeft" => Some(KeyCode::ArrowLeft),
        "ArrowRight" => Some(KeyCode::ArrowRight),
        "Equal" => Some(KeyCode::Equal),
        "Minus" => Some(KeyCode::Minus),
        "NumpadAdd" => Some(KeyCode::NumpadAdd),
        "NumpadSubtract" => Some(KeyCode::NumpadSubtract),
        "F1" => Some(KeyCode::F1),
        "F2" => Some(KeyCode::F2),
        "F3" => Some(KeyCode::F3),
        "F4" => Some(KeyCode::F4),
        "F8" => Some(KeyCode::F8),
        "F9" => Some(KeyCode::F9),
        "F10" => Some(KeyCode::F10),
        "F12" => Some(KeyCode::F12),
        _ => None,
    }
}

pub fn plugin(app: &mut App) {
    app.insert_resource(Keybinds::load());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aucune_touche_n_est_partagee_entre_deux_actions() {
        // CA-03 : la radio et la pause partageaient `P`. Chaque préréglage doit avoir une touche par action.
        for kb in [Keybinds::azerty(), Keybinds::qwerty()] {
            let mut vues: HashMap<KeyCode, BindAction> = HashMap::new();
            for a in BindAction::ALL {
                let k = kb.key(a);
                if let Some(autre) = vues.insert(k, a) {
                    panic!(
                        "{:?} : {a:?} et {autre:?} partagent la touche {k:?}",
                        kb.preset
                    );
                }
            }
        }
    }

    #[test]
    fn azerty_et_qwerty_se_distinguent() {
        let az = Keybinds::azerty();
        let qw = Keybinds::qwerty();
        assert_eq!(az.key(BindAction::PitchDown), KeyCode::KeyZ);
        assert_eq!(az.key(BindAction::RollLeft), KeyCode::KeyQ);
        assert_eq!(qw.key(BindAction::PitchDown), KeyCode::KeyW);
        assert_eq!(qw.key(BindAction::RollLeft), KeyCode::KeyA);
    }

    #[test]
    fn aller_retour_fichier_commandes() {
        let mut kb = Keybinds::qwerty();
        kb.set_key(BindAction::Airbrakes, KeyCode::KeyB);
        kb.axis.deadzone = 0.12;
        kb.axis.expo = 0.50;
        kb.axis.invert_pitch = true;
        let parsed = Keybinds::from_text(&kb.to_text());
        assert_eq!(parsed.preset, Preset::Custom);
        assert_eq!(parsed.key(BindAction::Airbrakes), KeyCode::KeyB);
        assert!((parsed.axis.deadzone - 0.12).abs() < 1e-5);
        assert!((parsed.axis.expo - 0.50).abs() < 1e-5);
        assert!(parsed.axis.invert_pitch);
    }

    #[test]
    fn courbe_axe_zone_morte_et_expo() {
        assert_eq!(AxisSettings::shape(0.05, 0.06, 0.35, false), 0.0);
        let mid = AxisSettings::shape(0.53, 0.06, 0.5, false);
        assert!(mid > 0.0 && mid < 0.5);
        assert!((AxisSettings::shape(1.0, 0.06, 0.35, true) + 1.0).abs() < 1e-6);
        assert_eq!(AxisSettings::shape(f32::NAN, 0.06, 0.35, false), 0.0);
    }
}
