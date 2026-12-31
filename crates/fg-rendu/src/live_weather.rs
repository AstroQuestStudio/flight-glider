//! Météo réelle en ligne (Open-Meteo) pour n'importe quel aérodrome de France :
//! vent à 10 m, direction, température, couverture nuageuse et hauteur de couche limite.

use fg_sim::fg_atmo::{Conditions, ciel::Ciel};

#[derive(Clone, Debug, PartialEq)]
pub struct LiveWeather {
    pub wind_ms: f64,
    pub wind_dir_deg: f64,
    pub temp_c: f64,
    pub cloud_cover_pct: f64,
    pub blh_m: f64,
    /// Point de rosée à 2 m (°C), s'il est fourni.
    pub rosee_c: Option<f64>,
    /// L'air d'altitude : température à 850 et 500 hPa, humidité à 700 hPa, vent (m/s, direction) à 900, 700, 300 hPa.
    pub altitude: Option<Altitude>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Altitude {
    pub t850: f64,
    pub t500: f64,
    pub humidite700: f64,
    pub vents: [(f64, f64); 3],
}

/// Vecteur (est, nord) où va un vent de force `ms` venant de `dir_deg` (0° = nord).
fn vecteur(ms: f64, dir_deg: f64) -> (f64, f64) {
    let vers = (dir_deg + 180.0).to_radians();
    (ms * vers.sin(), ms * vers.cos())
}

impl LiveWeather {
    /// Convertit l'observation Open-Meteo en conditions aérologiques pour `fg-atmo`.
    pub fn to_conditions(&self) -> Conditions {
        let wind = vecteur(self.wind_ms, self.wind_dir_deg);
        let sun_k = (1.0 - 0.65 * (self.cloud_cover_pct / 100.0).clamp(0.0, 1.0)).max(0.25);
        let wstar = (1.4 + 1.8 * sun_k + 0.04 * (self.temp_c - 12.0).max(0.0)).clamp(0.9, 3.6);
        let zi = self.blh_m.clamp(800.0, 3200.0);
        // Base des nuages : 125 m par degré d'écart entre température et point de rosée.
        let lcl = self.rosee_c.map_or((zi * 0.92).max(750.0), |td| {
            (125.0 * (self.temp_c - td)).clamp(150.0, 5_000.0)
        });
        let mut ciel = Ciel {
            t_sol: self.temp_c,
            ..Ciel::default()
        };
        if let Some(h) = self.altitude {
            // Décroissance entre 850 hPa (≈ 1,5 km) et 500 hPa (≈ 5,6 km) ; couvercle = écart à 850 hPa avec l'air
            // qui serait monté du sol sans mélange (estimations).
            ciel.gradient = ((h.t850 - h.t500) / 4.1).clamp(3.0, 9.5);
            ciel.inversion = (h.t850 - (self.temp_c - 9.8 * 1.5)).clamp(0.0, 6.0);
            ciel.humidite = (h.humidite700 / 100.0).clamp(0.05, 0.95);
            ciel.vent_haut = Some(h.vents);
        }
        Conditions {
            wind,
            wstar,
            zi,
            lcl,
            ciel,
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
    // Première valeur d'une série horaire (l'heure en cours).
    let serie = |cle: &str| {
        let motif = format!("\"{cle}\":[");
        let s = &json[json.find(&motif)? + motif.len()..];
        let fin = s.find([',', ']']).unwrap_or(s.len());
        s[..fin].trim().parse::<f64>().ok()
    };
    let blh_m = serie("boundary_layer_height").unwrap_or(1800.0);
    let vent_a = |niveau: &str| {
        let ms = serie(&format!("wind_speed_{niveau}"))? / 3.6;
        Some(vecteur(
            ms.clamp(0.0, 100.0),
            serie(&format!("wind_direction_{niveau}"))?,
        ))
    };
    let altitude = (|| {
        Some(Altitude {
            t850: serie("temperature_850hPa")?,
            t500: serie("temperature_500hPa")?,
            humidite700: serie("relative_humidity_700hPa")?,
            vents: [vent_a("900hPa")?, vent_a("700hPa")?, vent_a("300hPa")?],
        })
    })();
    Some(LiveWeather {
        wind_ms: (wind_kmh / 3.6).clamp(0.0, 28.0),
        wind_dir_deg: wind_dir_deg.rem_euclid(360.0),
        temp_c,
        cloud_cover_pct,
        blh_m,
        rosee_c: extract_json_number(current_block, "dew_point_2m"),
        altitude,
    })
}

/// Télécharge la météo en direct Open-Meteo pour `(lat, lon)` (sans clé API).
pub fn fetch_live_weather(lat: f64, lon: f64) -> Option<LiveWeather> {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat:.3}&longitude={lon:.3}&current=temperature_2m,dew_point_2m,cloud_cover,wind_speed_10m,wind_direction_10m&hourly=boundary_layer_height,temperature_850hPa,temperature_500hPa,relative_humidity_700hPa,wind_speed_900hPa,wind_direction_900hPa,wind_speed_700hPa,wind_direction_700hPa,wind_speed_300hPa,wind_direction_300hPa&forecast_hours=1"
    );
    let mut reponse = crate::telechargement::agent()
        .get(&url)
        .config()
        .timeout_global(Some(std::time::Duration::from_secs(5)))
        .build()
        .call()
        .ok()?;
    if !reponse.status().is_success() {
        return None;
    }
    let body = reponse.body_mut().read_to_string().ok()?;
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
        assert_eq!(cond.ciel.vent_haut, None);
    }

    #[test]
    fn l_air_d_altitude_faconne_le_ciel() {
        let sample = r#"{"current":{"temperature_2m":30.0,"dew_point_2m":22.0,"cloud_cover":40,"wind_speed_10m":20.0,"wind_direction_10m":180},"hourly":{"boundary_layer_height":[2000.0],"temperature_850hPa":[18.0],"temperature_500hPa":[-13.0],"relative_humidity_700hPa":[70],"wind_speed_900hPa":[54.0],"wind_direction_900hPa":[200],"wind_speed_700hPa":[72.0],"wind_direction_700hPa":[240],"wind_speed_300hPa":[126.0],"wind_direction_300hPa":[270]}}"#;
        let cond = parse_open_meteo(sample)
            .expect("JSON valide")
            .to_conditions();
        assert!((cond.lcl - 1_000.0).abs() < 1e-6);
        assert!(cond.ciel.gradient > 7.0 && (cond.ciel.humidite - 0.7).abs() < 1e-6);
        let haut = cond.ciel.vent_haut.expect("vent d'altitude");
        assert!((haut[2].0 - 35.0).abs() < 1e-6 && haut[2].1.abs() < 1e-6);
    }
}
