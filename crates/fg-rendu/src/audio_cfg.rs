//! Volume général du simulateur : `config/audio.txt` (une ligne `volume=75`, en pour cent), lu au démarrage, réglable depuis
//! le menu (réglages) et le menu de pause. Bevy ne change pas le volume des sons déjà lancés : `apply_to_sinks` met à jour ceux
//! qui jouent (variomètre, vent, câble).

use bevy::audio::{AudioSink, AudioSinkPlayback, GlobalVolume, Volume};
use bevy::prelude::*;

pub const CONFIG_FILE: &str = "config/audio.txt";

/// Crans proposés (pour cent).
pub const STEPS: [u32; 5] = [0, 25, 50, 75, 100];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Resource)]
pub struct AudioCfg {
    /// Volume général en pour cent (0 à 100).
    pub percent: u32,
    /// Volume du variomètre sonore (0 à 100).
    pub vario: u32,
    /// Volume du vent relatif (0 à 100).
    pub wind: u32,
    /// Volume du câble de remorquage (0 à 100).
    pub cable: u32,
    /// Volume du moteur et de l'ambiance (roulement, chocs, buffet, oiseaux).
    pub ambiance: u32,
}

impl Default for AudioCfg {
    fn default() -> Self {
        Self {
            percent: 100,
            vario: 100,
            wind: 100,
            cable: 100,
            ambiance: 100,
        }
    }
}

fn next_step(cur: u32) -> u32 {
    STEPS.iter().copied().find(|s| *s > cur).unwrap_or(STEPS[0])
}

fn pct_label(p: u32) -> String {
    if p == 0 {
        "coupé".to_string()
    } else {
        format!("{p} %")
    }
}

impl AudioCfg {
    /// Lit `volume=NN`, `vario=NN`, `wind=NN`, `cable=NN`, `ambiance=NN`.
    pub fn parse(text: &str) -> Self {
        let mut c = Self::default();
        for line in text.lines() {
            let line = line.trim();
            if let Some(v) = line.strip_prefix("volume=")
                && let Ok(n) = v.trim().parse::<u32>()
            {
                c.percent = n.min(100);
            } else if let Some(v) = line.strip_prefix("vario=")
                && let Ok(n) = v.trim().parse::<u32>()
            {
                c.vario = n.min(100);
            } else if let Some(v) = line.strip_prefix("wind=")
                && let Ok(n) = v.trim().parse::<u32>()
            {
                c.wind = n.min(100);
            } else if let Some(v) = line.strip_prefix("cable=")
                && let Ok(n) = v.trim().parse::<u32>()
            {
                c.cable = n.min(100);
            } else if let Some(v) = line.strip_prefix("ambiance=")
                && let Ok(n) = v.trim().parse::<u32>()
            {
                c.ambiance = n.min(100);
            }
        }
        c
    }

    pub fn to_text(self) -> String {
        format!(
            "# Volumes audio (écrit par le menu) : pour cent, de 0 à 100.\nvolume={}\nvario={}\nwind={}\ncable={}\nambiance={}\n",
            self.percent, self.vario, self.wind, self.cable, self.ambiance
        )
    }

    pub fn load() -> Self {
        std::fs::read_to_string(CONFIG_FILE)
            .map(|t| Self::parse(&t))
            .unwrap_or_default()
    }

    pub fn save(self) {
        let _ = std::fs::create_dir_all("config");
        if let Err(e) = std::fs::write(CONFIG_FILE, self.to_text()) {
            eprintln!("volume : enregistrement impossible ({e})");
        }
    }

    /// Cran suivant, en revenant à 0 après 100 ; une valeur hors des crans passe au cran supérieur le plus proche.
    pub fn next(self) -> Self {
        Self {
            percent: next_step(self.percent),
            ..self
        }
    }

    pub fn next_vario(self) -> Self {
        Self {
            vario: next_step(self.vario),
            ..self
        }
    }

    pub fn next_wind(self) -> Self {
        Self {
            wind: next_step(self.wind),
            ..self
        }
    }

    pub fn next_cable(self) -> Self {
        Self {
            cable: next_step(self.cable),
            ..self
        }
    }

    pub fn volume(self) -> Volume {
        Volume::Linear(self.percent as f32 / 100.0)
    }

    pub fn label(self) -> String {
        pct_label(self.percent)
    }

    pub fn vario_label(self) -> String {
        pct_label(self.vario)
    }

    pub fn wind_label(self) -> String {
        pct_label(self.wind)
    }

    pub fn cable_label(self) -> String {
        pct_label(self.cable)
    }
}

pub fn plugin(app: &mut App) {
    let cfg = AudioCfg::load();
    app.insert_resource(GlobalVolume::new(cfg.volume()))
        .insert_resource(cfg);
}

/// Applique le volume aux sons qui jouent déjà (Bevy ne le fait pas pour `GlobalVolume`).
pub fn apply_to_sinks(cfg: AudioCfg, sinks: &mut Query<&mut AudioSink>) {
    for mut s in sinks.iter_mut() {
        s.set_volume(cfg.volume());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lecture_du_fichier() {
        assert_eq!(AudioCfg::parse("volume=40\n").percent, 40);
        assert_eq!(
            AudioCfg::parse("# commentaire\nvolume = 7\n").percent,
            100,
            "espaces autour de = non admis"
        );
        assert_eq!(AudioCfg::parse("volume=250").percent, 100, "plafonné");
        assert_eq!(
            AudioCfg::parse("volume=abc").percent,
            100,
            "illisible : défaut"
        );
        assert_eq!(AudioCfg::parse("").percent, 100);
    }

    #[test]
    fn ecriture_puis_lecture_redonnent_la_meme_valeur() {
        for p in STEPS {
            let c = AudioCfg {
                percent: p,
                vario: p,
                wind: p,
                cable: p,
                ambiance: p,
            };
            assert_eq!(AudioCfg::parse(&c.to_text()), c);
        }
    }

    #[test]
    fn les_crans_se_suivent_et_bouclent() {
        let mut c = AudioCfg {
            percent: 0,
            ..AudioCfg::default()
        };
        let mut seen = vec![c.percent];
        for _ in 0..STEPS.len() {
            c = c.next();
            seen.push(c.percent);
        }
        assert_eq!(seen, vec![0, 25, 50, 75, 100, 0]);
        // Valeur hors des crans : cran supérieur le plus proche.
        assert_eq!(
            AudioCfg {
                percent: 30,
                ..AudioCfg::default()
            }
            .next()
            .percent,
            50
        );
        assert_eq!(
            AudioCfg {
                percent: 90,
                ..AudioCfg::default()
            }
            .next()
            .percent,
            100
        );
    }

    #[test]
    fn libelles() {
        assert_eq!(
            AudioCfg {
                percent: 0,
                ..AudioCfg::default()
            }
            .label(),
            "coupé"
        );
        assert_eq!(
            AudioCfg {
                percent: 75,
                ..AudioCfg::default()
            }
            .label(),
            "75 %"
        );
    }
}
