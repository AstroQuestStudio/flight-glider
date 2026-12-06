//! Mode de fenêtre : plein écran sans bordure, fenêtre sans bordure placée à la main (pour étaler la fenêtre sur plusieurs
//! écrans ou projecteurs d'un bureau étendu, voir `--vues`), position. Réglages dans `config/fenetre.txt`, options
//! `--plein-ecran`, `--fenetre`, `--sans-bordure`, `--position X Y` et touche F11 (bascule plein écran / fenêtre).
//!
//! **Vérifié** : lecture et écriture du fichier, valeurs folles ignorées. **Non vérifié** : le plein écran réel sur le
//! portable (lancé en capture seulement) et sur un bureau à plusieurs écrans.

use bevy::{
    prelude::*,
    window::{MonitorSelection, PrimaryWindow, WindowMode, WindowPosition},
};

pub const CONFIG_FILE: &str = "config/fenetre.txt";

#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct WindowCfg {
    pub fullscreen: bool,
    pub borderless: bool,
    pub position: Option<(i32, i32)>,
    pub resolution: Option<(u32, u32)>,
}

pub const RESOLUTIONS: [Option<(u32, u32)>; 5] = [
    None,
    Some((1280, 720)),
    Some((1920, 1080)),
    Some((2560, 1440)),
    Some((3840, 2160)),
];

fn yes(v: &str) -> bool {
    matches!(v, "oui" | "1" | "vrai" | "true")
}

impl WindowCfg {
    pub fn from_text(text: &str) -> Self {
        let mut c = Self::default();
        for raw in text.lines() {
            let line = raw.split('#').next().unwrap_or("").trim();
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let (k, v) = (k.trim(), v.trim());
            match k {
                "plein-ecran" => c.fullscreen = yes(v),
                "sans-bordure" => c.borderless = yes(v),
                "position" => {
                    if let Some((x, y)) = v.split_once(',')
                        && let (Ok(x), Ok(y)) = (x.trim().parse::<i32>(), y.trim().parse::<i32>())
                    {
                        // Bornes larges d'un bureau étendu ; au-delà, c'est une faute de frappe.
                        if x.abs() <= 30_000 && y.abs() <= 30_000 {
                            c.position = Some((x, y));
                        }
                    }
                }
                "resolution" => {
                    if let Some((w, h)) = v.split_once('x')
                        && let (Ok(w), Ok(h)) = (w.trim().parse::<u32>(), h.trim().parse::<u32>())
                        && (640..=7680).contains(&w)
                        && (480..=4320).contains(&h)
                    {
                        c.resolution = Some((w, h));
                    }
                }
                _ => {}
            }
        }
        c
    }

    pub fn to_text(self) -> String {
        let mut s = format!(
            "# Fenêtre (écrit par le menu ; modifiable à la main).\nplein-ecran={}\nsans-bordure={}\n",
            if self.fullscreen { "oui" } else { "non" },
            if self.borderless { "oui" } else { "non" },
        );
        if let Some((x, y)) = self.position {
            s.push_str(&format!("position={x},{y}\n"));
        }
        if let Some((w, h)) = self.resolution {
            s.push_str(&format!("resolution={w}x{h}\n"));
        }
        s
    }

    pub fn next_resolution(self) -> Self {
        let i = RESOLUTIONS
            .iter()
            .position(|r| *r == self.resolution)
            .unwrap_or(0);
        Self {
            resolution: RESOLUTIONS[(i + 1) % RESOLUTIONS.len()],
            ..self
        }
    }

    pub fn resolution_label(self) -> String {
        match self.resolution {
            None => "Auto".to_string(),
            Some((w, h)) => format!("{w} × {h}"),
        }
    }

    pub fn cycle_mode(self) -> Self {
        match (self.fullscreen, self.borderless) {
            (false, false) => Self {
                fullscreen: false,
                borderless: true,
                ..self
            },
            (false, true) => Self {
                fullscreen: true,
                borderless: false,
                ..self
            },
            (true, _) => Self {
                fullscreen: false,
                borderless: false,
                ..self
            },
        }
    }

    pub fn mode_label(self) -> &'static str {
        if self.fullscreen {
            "Plein écran"
        } else if self.borderless {
            "Sans bordure"
        } else {
            "Fenêtré"
        }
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

    /// Mode de fenêtre Bevy correspondant.
    pub fn mode(&self) -> WindowMode {
        if self.fullscreen {
            WindowMode::BorderlessFullscreen(MonitorSelection::Current)
        } else {
            WindowMode::Windowed
        }
    }

    pub fn window_position(&self) -> WindowPosition {
        match self.position {
            Some((x, y)) => WindowPosition::At(IVec2::new(x, y)),
            None => WindowPosition::Automatic,
        }
    }
}

/// F11 : bascule entre plein écran sans bordure et fenêtre.
pub fn toggle_fullscreen(
    keys: Res<ButtonInput<KeyCode>>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    if !keys.just_pressed(KeyCode::F11) {
        return;
    }
    if let Ok(mut w) = windows.single_mut() {
        w.mode = match w.mode {
            WindowMode::Windowed => WindowMode::BorderlessFullscreen(MonitorSelection::Current),
            _ => WindowMode::Windowed,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_fenetre_se_lit_s_ecrit_et_ignore_les_valeurs_folles() {
        let c = WindowCfg::from_text(
            "plein-ecran=oui\nsans-bordure=non\nposition=-1920, 0\n# x\nbidule=1",
        );
        assert_eq!(
            c,
            WindowCfg {
                fullscreen: true,
                borderless: false,
                position: Some((-1920, 0)),
                resolution: None,
            }
        );
        let r = WindowCfg::from_text("resolution=1920x1080\n");
        assert_eq!(r.resolution, Some((1920, 1080)));
        assert_eq!(WindowCfg::from_text(&r.to_text()), r);
        assert_eq!(WindowCfg::from_text(&c.to_text()), c);
        // Position absurde ou illisible : ignorée.
        assert_eq!(WindowCfg::from_text("position=99999,0").position, None);
        assert_eq!(WindowCfg::from_text("position=a,b").position, None);
        assert_eq!(WindowCfg::from_text(""), WindowCfg::default());
    }

    #[test]
    fn le_mode_suit_le_plein_ecran() {
        let mut c = WindowCfg::default();
        assert!(matches!(c.mode(), WindowMode::Windowed));
        c.fullscreen = true;
        assert!(matches!(c.mode(), WindowMode::BorderlessFullscreen(_)));
        assert!(matches!(c.window_position(), WindowPosition::Automatic));
        c.position = Some((10, 20));
        assert!(matches!(
            c.window_position(),
            WindowPosition::At(p) if p == IVec2::new(10, 20)
        ));
    }
}
