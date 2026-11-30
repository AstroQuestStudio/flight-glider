//! Position du soleil (hauteur, azimut) d'après la latitude, la longitude, le jour de l'année et l'heure UTC.
//!
//! Formules astronomiques usuelles à basse précision (déclinaison de Cooper, équation du temps de Spencer simplifiée) :
//! erreur de l'ordre du degré, **largement suffisante pour l'éclairage et les ombres d'un simulateur** ; ce n'est pas un
//! almanach. Aucune réfraction atmosphérique. **NON VÉRIFIÉ** contre un almanach : les tests contrôlent les cas connus
//! (midi solaire, solstices, est le matin, ouest le soir).

use std::f64::consts::PI;

/// Jour de l'année du milieu de chaque mois (1 = janvier).
pub fn mid_month_day_of_year(month: u32) -> f64 {
    const D: [f64; 12] = [
        15.0, 46.0, 74.0, 105.0, 135.0, 166.0, 196.0, 227.0, 258.0, 288.0, 319.0, 349.0,
    ];
    D[(month.clamp(1, 12) - 1) as usize]
}

/// Hauteur du soleil au-dessus de l'horizon et azimut (degrés, depuis le nord vers l'est : 90 = est, 180 = sud).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SolarPosition {
    pub elevation_deg: f64,
    pub azimuth_deg: f64,
}

/// Position du soleil. `day_of_year` : 1 à 366 (valeur réelle admise) ; `utc_hours` : heure UTC en heures décimales
/// (hors de [0, 24[ elle est ramenée dans la journée). Entrées non finies : soleil au zénith de midi (aucune panique).
pub fn solar_position(
    lat_deg: f64,
    lon_deg: f64,
    day_of_year: f64,
    utc_hours: f64,
) -> SolarPosition {
    if ![lat_deg, lon_deg, day_of_year, utc_hours]
        .iter()
        .all(|v| v.is_finite())
    {
        return SolarPosition {
            elevation_deg: 90.0,
            azimuth_deg: 180.0,
        };
    }
    let lat = lat_deg.clamp(-89.9, 89.9).to_radians();
    // Déclinaison (Cooper) : 23,44° · sin(2π (284 + n) / 365).
    let decl = 23.44f64.to_radians() * (2.0 * PI * (284.0 + day_of_year) / 365.0).sin();
    // Équation du temps (minutes), approximation de Spencer simplifiée.
    let b = 2.0 * PI * (day_of_year - 81.0) / 364.0;
    let eot_min = 9.87 * (2.0 * b).sin() - 7.53 * b.cos() - 1.5 * b.sin();
    let solar_time = utc_hours.rem_euclid(24.0) + lon_deg / 15.0 + eot_min / 60.0;
    let hour_angle = (15.0 * (solar_time - 12.0)).to_radians();

    let sin_el = lat.sin() * decl.sin() + lat.cos() * decl.cos() * hour_angle.cos();
    let el = sin_el.clamp(-1.0, 1.0).asin();
    // Azimut depuis le nord, vers l'est : A = atan2(−sin H, tan δ cos φ − sin φ cos H).
    let az = (-hour_angle.sin())
        .atan2(decl.tan() * lat.cos() - lat.sin() * hour_angle.cos())
        .to_degrees()
        .rem_euclid(360.0);
    SolarPosition {
        elevation_deg: el.to_degrees(),
        azimuth_deg: az,
    }
}

/// Vecteur unitaire vers le soleil dans le repère local du simulateur (x est, y nord, z haut).
pub fn sun_direction_enu(p: SolarPosition) -> [f64; 3] {
    let (el, az) = (p.elevation_deg.to_radians(), p.azimuth_deg.to_radians());
    [el.cos() * az.sin(), el.cos() * az.cos(), el.sin()]
}

#[cfg(test)]
mod tests {
    use super::*;

    const LYON: (f64, f64) = (45.7, 4.85);

    /// Heure UTC du midi solaire à Lyon : 12 h moins la longitude (en heures) moins l'équation du temps.
    fn midi_solaire_utc(doy: f64) -> f64 {
        let b = 2.0 * PI * (doy - 81.0) / 364.0;
        let eot = 9.87 * (2.0 * b).sin() - 7.53 * b.cos() - 1.5 * b.sin();
        12.0 - LYON.1 / 15.0 - eot / 60.0
    }

    #[test]
    fn a_midi_solaire_le_soleil_est_au_sud_a_la_hauteur_attendue() {
        // Solstice d'été (jour 172) : hauteur = 90 − latitude + 23,44° ; solstice d'hiver (jour 355) : 90 − lat − 23,44°.
        for (doy, attendu) in [(172.0, 90.0 - 45.7 + 23.44), (355.0, 90.0 - 45.7 - 23.44)] {
            let p = solar_position(LYON.0, LYON.1, doy, midi_solaire_utc(doy));
            assert!(
                (p.elevation_deg - attendu).abs() < 1.5,
                "jour {doy} : {} contre {attendu}",
                p.elevation_deg
            );
            assert!(
                (p.azimuth_deg - 180.0).abs() < 3.0,
                "azimut {}",
                p.azimuth_deg
            );
        }
    }

    #[test]
    fn le_matin_a_l_est_le_soir_a_l_ouest() {
        let matin = solar_position(LYON.0, LYON.1, 172.0, 6.0);
        let soir = solar_position(LYON.0, LYON.1, 172.0, 17.0);
        assert!(
            matin.azimuth_deg > 45.0 && matin.azimuth_deg < 135.0,
            "{matin:?}"
        );
        assert!(
            soir.azimuth_deg > 225.0 && soir.azimuth_deg < 315.0,
            "{soir:?}"
        );
        assert!(matin.elevation_deg > 0.0 && soir.elevation_deg > 0.0);
    }

    #[test]
    fn la_nuit_le_soleil_est_sous_l_horizon() {
        let p = solar_position(LYON.0, LYON.1, 355.0, 0.5);
        assert!(p.elevation_deg < -10.0, "{p:?}");
    }

    #[test]
    fn la_hauteur_monte_jusqu_a_midi_puis_redescend() {
        let h = |t: f64| solar_position(LYON.0, LYON.1, 196.0, t).elevation_deg;
        assert!(h(8.0) < h(10.0) && h(10.0) < h(11.5));
        assert!(h(14.0) > h(16.0) && h(16.0) > h(18.0));
    }

    #[test]
    fn le_vecteur_est_unitaire_et_oriente() {
        for (el, az) in [(60.0, 180.0), (30.0, 90.0), (10.0, 270.0), (45.0, 0.0)] {
            let v = sun_direction_enu(SolarPosition {
                elevation_deg: el,
                azimuth_deg: az,
            });
            let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            assert!((n - 1.0).abs() < 1e-12);
            assert!((v[2] - f64::to_radians(el).sin()).abs() < 1e-12);
        }
        // Sud : y négatif ; est : x positif ; ouest : x négatif.
        let sud = sun_direction_enu(SolarPosition {
            elevation_deg: 45.0,
            azimuth_deg: 180.0,
        });
        assert!(sud[1] < -0.5 && sud[0].abs() < 1e-9);
        let est = sun_direction_enu(SolarPosition {
            elevation_deg: 45.0,
            azimuth_deg: 90.0,
        });
        assert!(est[0] > 0.5);
    }

    #[test]
    fn heures_hors_plage_et_entrees_non_finies_ne_paniquent_pas() {
        let a = solar_position(LYON.0, LYON.1, 172.0, 12.0);
        let b = solar_position(LYON.0, LYON.1, 172.0, 36.0);
        assert!((a.elevation_deg - b.elevation_deg).abs() < 1e-9);
        let n = solar_position(f64::NAN, LYON.1, 172.0, 12.0);
        assert!(n.elevation_deg.is_finite() && n.azimuth_deg.is_finite());
        assert_eq!(mid_month_day_of_year(0), mid_month_day_of_year(1));
        assert_eq!(mid_month_day_of_year(99), mid_month_day_of_year(12));
    }
}
