//! Météo réelle en ligne (Open-Meteo) pour n'importe quel aérodrome de France :
//! vent à 10 m, direction, température, couverture nuageuse et hauteur de couche limite.

use fg_sim::fg_atmo::Conditions;

#[derive(Clone, Debug, PartialEq)]
pub struct LiveWeather {
    pub wind_ms: f64,
    pub wind_dir_deg: f64,
    pub temp_c: f64,
    pub cloud_cover_pct: f64,
    pub blh_m: f64,
}

impl LiveWeather {
    /// Convertit l'observation Open-Meteo en conditions aérologiques pour `fg-atmo`.
    pub fn to_conditions(&self) -> Conditions {
        // Direction météo (d'où vient le vent, 0° = nord) vers vecteur (est, nord) où va le vent.
        let to_rad = (self.wind_dir_deg + 180.0).to_radians();
        let wx = self.wind_ms * to_rad.sin();
        let wy = self.wind_ms * to_rad.cos();
        let sun_k = (1.0 - 0.65 * (self.cloud_cover_pct / 100.0).clamp(0.0, 1.0)).max(0.25);
        let wstar = (1.4 + 1.8 * sun_k + 0.04 * (self.temp_c - 12.0).max(0.0)).clamp(0.9, 3.6);
        let zi = self.blh_m.clamp(800.0, 3200.0);
        let lcl = (zi * 0.92).max(750.0);
        Conditions {
            wind: (wx, wy),
            wstar,
            zi,
            lcl,
            ..Conditions::belle_journee()
        }
    }

    pub fn summary(&self) -> String {
        format!(
            "Vent {:.0} km/h du {:03.0}° · {:.0} °C · Nébulosité {:.0} % · Plafond {:.0} m",
            self.wind_ms * 3.6,
            self.wind_dir_deg,
            self.temp_c,
            self.cloud_cover_pct,
            self.blh_m
        )
    }
}

fn extract_json_number(json: &str, key: &str) -> Option<f64> {
    let pat = format!("\"{key}\":");
    let idx = json.find(&pat)?;
    let rest = json[idx + pat.len()..].trim_start();
    let end = rest
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == 'e' || c == 'E'))
        .unwrap_or(rest.len());
    rest[..end].parse::<f64>().ok()
}

/// Analyse la réponse JSON d'Open-Meteo.
pub fn parse_open_meteo(json: &str) -> Option<LiveWeather> {
    let current_block = json.find("\"current\":").map(|i| &json[i..])?;
    let wind_kmh = extract_json_number(current_block, "wind_speed_10m")?;
    let wind_dir_deg = extract_json_number(current_block, "wind_direction_10m")?;
    let temp_c = extract_json_number(current_block, "temperature_2m").unwrap_or(18.0);
    let cloud_cover_pct = extract_json_number(current_block, "cloud_cover").unwrap_or(30.0);
    let blh_m = json
        .find("\"boundary_layer_height\":[")
        .and_then(|i| {
            let s = &json[i + "\"boundary_layer_height\":[".len()..];
            let end = s.find([',', ']']).unwrap_or(s.len());
            s[..end].trim().parse::<f64>().ok()
        })
        .unwrap_or(1800.0);
    Some(LiveWeather {
        wind_ms: (wind_kmh / 3.6).clamp(0.0, 28.0),
        wind_dir_deg: wind_dir_deg.rem_euclid(360.0),
        temp_c,
        cloud_cover_pct,
        blh_m,
    })
}

/// Télécharge la météo en direct Open-Meteo pour `(lat, lon)` via `curl` (sans clé API).
pub fn fetch_live_weather(lat: f64, lon: f64) -> Option<LiveWeather> {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat:.3}&longitude={lon:.3}&current=temperature_2m,cloud_cover,wind_speed_10m,wind_direction_10m&hourly=boundary_layer_height&forecast_days=1"
    );
    let out = std::process::Command::new("curl")
        .args(["-fsSL", "--max-time", "5", &url])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let body = String::from_utf8(out.stdout).ok()?;
    parse_open_meteo(&body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analyse_reponse_open_meteo_et_conversion_conditions() {
        let sample = r#"{"latitude":44.05,"current":{"temperature_2m":23.4,"cloud_cover":25,"wind_speed_10m":18.0,"wind_direction_10m":270},"hourly":{"boundary_layer_height":[2150.0,2200.0]}}"#;
        let lw = parse_open_meteo(sample).expect("JSON valide");
        assert!((lw.wind_ms - 5.0).abs() < 1e-6);
        assert!((lw.wind_dir_deg - 270.0).abs() < 1e-6);
        assert!((lw.blh_m - 2150.0).abs() < 1e-6);
        let cond = lw.to_conditions();
        // Vent d'ouest (270°) -> souffle vers l'est (+x).
        assert!(cond.wind.0 > 4.9 && cond.wind.1.abs() < 1e-4);
        assert!((cond.zi - 2150.0).abs() < 1e-6);
    }
}
