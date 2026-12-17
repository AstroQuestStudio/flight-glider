//! Circuits FAI et tâches chronométrées : points de virage, cylindres de validation, vitesse moyenne et bilan.

use bevy::prelude::*;
use fg_sim::Status;

use crate::{Args, Clock};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TaskPreset {
    #[default]
    Libre,
    AllerRetour40,
    Triangle60,
    Triangle100,
}

impl TaskPreset {
    pub const ALL: [TaskPreset; 4] = [
        TaskPreset::Libre,
        TaskPreset::AllerRetour40,
        TaskPreset::Triangle60,
        TaskPreset::Triangle100,
    ];

    pub fn code(self) -> &'static str {
        match self {
            TaskPreset::Libre => "libre",
            TaskPreset::AllerRetour40 => "ar40",
            TaskPreset::Triangle60 => "tri60",
            TaskPreset::Triangle100 => "tri100",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            TaskPreset::Libre => "Vol libre (sans circuit)",
            TaskPreset::AllerRetour40 => "Aller-Retour 40 km",
            TaskPreset::Triangle60 => "Triangle FAI 60 km",
            TaskPreset::Triangle100 => "Triangle Alpin 100 km",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "libre" => Some(TaskPreset::Libre),
            "ar40" | "40" => Some(TaskPreset::AllerRetour40),
            "tri60" | "60" => Some(TaskPreset::Triangle60),
            "tri100" | "100" => Some(TaskPreset::Triangle100),
            _ => None,
        }
    }

    pub fn turnpoints(self) -> Vec<Turnpoint> {
        match self {
            TaskPreset::Libre => Vec::new(),
            TaskPreset::AllerRetour40 => vec![
                Turnpoint {
                    name: "TP1 Nord 20 km",
                    x_m: 0.0,
                    y_m: 20_000.0,
                    radius_m: 500.0,
                },
                Turnpoint {
                    name: "Arrivée Terrain",
                    x_m: 0.0,
                    y_m: 0.0,
                    radius_m: 800.0,
                },
            ],
            TaskPreset::Triangle60 => vec![
                Turnpoint {
                    name: "TP1 Nord-Est",
                    x_m: 15_000.0,
                    y_m: 15_000.0,
                    radius_m: 500.0,
                },
                Turnpoint {
                    name: "TP2 Sud-Est",
                    x_m: 15_000.0,
                    y_m: -5_000.0,
                    radius_m: 500.0,
                },
                Turnpoint {
                    name: "Arrivée Terrain",
                    x_m: 0.0,
                    y_m: 0.0,
                    radius_m: 800.0,
                },
            ],
            TaskPreset::Triangle100 => vec![
                Turnpoint {
                    name: "TP1 Est 35 km",
                    x_m: 30_000.0,
                    y_m: 18_000.0,
                    radius_m: 1_000.0,
                },
                Turnpoint {
                    name: "TP2 Sud 35 km",
                    x_m: 12_000.0,
                    y_m: -16_000.0,
                    radius_m: 1_000.0,
                },
                Turnpoint {
                    name: "Arrivée Terrain",
                    x_m: 0.0,
                    y_m: 0.0,
                    radius_m: 1_000.0,
                },
            ],
        }
    }
}

#[derive(Clone, Debug)]
pub struct Turnpoint {
    pub name: &'static str,
    pub x_m: f64,
    pub y_m: f64,
    pub radius_m: f64,
}

#[derive(Resource, Clone, Debug)]
pub struct FaiTask {
    #[allow(dead_code)] // préréglage conservé pour le briefing
    pub preset: TaskPreset,
    pub turnpoints: Vec<Turnpoint>,
    pub next_tp: usize,
    pub started_at: Option<f64>,
    pub finished_at: Option<f64>,
}

impl Default for FaiTask {
    fn default() -> Self {
        Self::new(TaskPreset::Libre)
    }
}

impl FaiTask {
    pub fn new(preset: TaskPreset) -> Self {
        Self {
            preset,
            turnpoints: preset.turnpoints(),
            next_tp: 0,
            started_at: None,
            finished_at: None,
        }
    }

    pub fn active(&self) -> bool {
        !self.turnpoints.is_empty()
    }

    pub fn total_km(&self) -> f64 {
        if self.turnpoints.is_empty() {
            return 0.0;
        }
        let mut sum = 0.0;
        let (mut px, mut py) = (0.0, 0.0);
        for tp in &self.turnpoints {
            sum += (tp.x_m - px).hypot(tp.y_m - py);
            px = tp.x_m;
            py = tp.y_m;
        }
        sum / 1000.0
    }

    pub fn current_tp(&self) -> Option<&Turnpoint> {
        self.turnpoints.get(self.next_tp)
    }

    pub fn observe(&mut self, x_m: f64, y_m: f64, t_s: f64, flying: bool) {
        if self.turnpoints.is_empty() || self.finished_at.is_some() || !flying {
            return;
        }
        if self.started_at.is_none() {
            self.started_at = Some(t_s);
        }
        if let Some(tp) = self.turnpoints.get(self.next_tp) {
            let d = (x_m - tp.x_m).hypot(y_m - tp.y_m);
            if d <= tp.radius_m {
                self.next_tp += 1;
                if self.next_tp >= self.turnpoints.len() {
                    self.finished_at = Some(t_s);
                }
            }
        }
    }

    pub fn speed_kmh(&self, now_s: f64) -> Option<f64> {
        let t0 = self.started_at?;
        let dt = (self.finished_at.unwrap_or(now_s) - t0).max(1.0);
        if self.finished_at.is_some() {
            Some(self.total_km() / (dt / 3600.0))
        } else {
            None
        }
    }

    pub fn hud_summary(&self, x_m: f64, y_m: f64, now_s: f64) -> Option<String> {
        if !self.active() {
            return None;
        }
        if let Some(spd) = self.speed_kmh(now_s) {
            return Some(format!(
                "Circuit terminé ({:.0} km) · {spd:.1} km/h",
                self.total_km()
            ));
        }
        let tp = self.current_tp()?;
        let dist_km = (x_m - tp.x_m).hypot(y_m - tp.y_m) / 1000.0;
        Some(format!(
            "FAI {}/{} · {} ({dist_km:.1} km)",
            self.next_tp + 1,
            self.turnpoints.len(),
            tp.name
        ))
    }
}

pub fn setup(mut commands: Commands, args: Res<Args>) {
    let preset = args
        .lancement
        .circuit
        .as_deref()
        .and_then(TaskPreset::parse)
        .unwrap_or(TaskPreset::Libre);
    commands.insert_resource(FaiTask::new(preset));
}

pub fn update(clock: Res<Clock>, mut task: ResMut<FaiTask>) {
    let s = &clock.cur;
    task.observe(s.pos.x, s.pos.y, s.time, s.status == Status::Flying);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validation_cylindres_et_vitesse_fai() {
        let mut t = FaiTask::new(TaskPreset::AllerRetour40);
        assert!(t.active());
        assert!((t.total_km() - 40.0).abs() < 0.1);
        t.observe(0.0, 10_000.0, 100.0, true);
        assert_eq!(t.next_tp, 0);
        t.observe(0.0, 19_800.0, 900.0, true);
        assert_eq!(t.next_tp, 1);
        t.observe(100.0, 0.0, 1900.0, true);
        assert!(t.finished_at.is_some());
        let spd = t.speed_kmh(1900.0).unwrap();
        assert!((spd - 80.0).abs() < 0.2, "spd={spd}");
    }
}
