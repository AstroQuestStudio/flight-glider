//! Entrées et sorties : traces IGC (écriture et relecture) et phrases NMEA pour XCSoar.
//!
//! Un IGC produit ici est une trace de SIMULATION : il n'est jamais présenté comme homologué FAI (`docs/recherche/10`).
//! La relecture sert à comparer le simulateur à de vraies traces (avec consentement écrit, `CONTRIBUTING.md` §5).

use fg_base::geo::Lambert93;

pub mod analyse;
pub mod distance;
pub mod html;

/// Point d'ancrage entre le plan local du cœur et le Lambert-93 (le plan local a son origine ici).
#[derive(Clone, Copy, Debug)]
pub struct GeoAnchor {
    pub x93: f64,
    pub y93: f64,
    /// Hors de France : repère azimutal du site ; `x93` et `y93` sont alors ignorés.
    pub monde: Option<fg_zone::monde::Repere>,
}

impl GeoAnchor {
    /// Aérodrome de Lyon-Corbas, d'après des coordonnées de mémoire (≈ 45,656° N, 4,910° E). NON VÉRIFIÉ.
    pub fn corbas() -> Self {
        let (x93, y93) = Lambert93::new().forward(4.910, 45.656);
        Self {
            x93,
            y93,
            monde: None,
        }
    }
    /// Plan local (x est, y nord, en mètres) → (longitude°, latitude°).
    pub fn to_lonlat(&self, x: f64, y: f64) -> (f64, f64) {
        if let Some(r) = self.monde {
            let (lat, lon) = r.vers_geo(x, y);
            return (lon, lat);
        }
        Lambert93::new().inverse(self.x93 + x, self.y93 + y)
    }
    pub fn from_lonlat(&self, lon: f64, lat: f64) -> (f64, f64) {
        if let Some(r) = self.monde {
            return r.vers_local(lat, lon);
        }
        let (x, y) = Lambert93::new().forward(lon, lat);
        (x - self.x93, y - self.y93)
    }
}

/// Une fixation de la trace.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fix {
    /// Secondes depuis minuit UTC.
    pub time_s: u32,
    pub lat: f64,
    pub lon: f64,
    pub press_alt: i32,
    pub gnss_alt: i32,
}

/// Degrés décimaux → (degrés, minutes en millièmes) arrondis sans retenue erronée.
fn deg_min(v: f64) -> (u32, u32) {
    let total = (v.abs() * 60_000.0).round() as u64;
    ((total / 60_000) as u32, (total % 60_000) as u32)
}

fn alt5(a: i32) -> String {
    if a < 0 {
        format!("-{:04}", -a.max(-9_999))
    } else {
        format!("{:05}", a.min(99_999))
    }
}

/// Enregistrement B de l'IGC (FAI, annexe A). Extensions : FXA (précision) et SIU (satellites), déclarées par `I023638FXA3940SIU`.
pub fn format_b(f: &Fix) -> String {
    let (h, m, s) = (f.time_s / 3600 % 24, f.time_s / 60 % 60, f.time_s % 60);
    let (ld, lm) = deg_min(f.lat);
    let (od, om) = deg_min(f.lon);
    format!(
        "B{h:02}{m:02}{s:02}{ld:02}{lm:05}{ns}{od:03}{om:05}{ew}A{p}{g}005{sat:02}",
        ns = if f.lat >= 0.0 { 'N' } else { 'S' },
        ew = if f.lon >= 0.0 { 'E' } else { 'W' },
        p = alt5(f.press_alt),
        g = alt5(f.gnss_alt),
        sat = 12,
    )
}

/// Relit un enregistrement B. Renvoie `None` si la ligne n'en est pas un ou est mal formée.
pub fn parse_b(line: &str) -> Option<Fix> {
    let b = line.trim_end();
    if !b.starts_with('B') || b.len() < 35 || !b.is_ascii() {
        return None;
    }
    let num = |a: usize, z: usize| b[a..z].parse::<u32>().ok();
    let (h, m, s) = (num(1, 3)?, num(3, 5)?, num(5, 7)?);
    let (ld, lm) = (num(7, 9)?, num(9, 14)?);
    let ns = b.as_bytes()[14];
    let (od, om) = (num(15, 18)?, num(18, 23)?);
    let ew = b.as_bytes()[23];
    if b.as_bytes()[24] != b'A' && b.as_bytes()[24] != b'V' {
        return None;
    }
    let alt = |a: usize, z: usize| b[a..z].parse::<i32>().ok();
    let lat = (ld as f64 + lm as f64 / 60_000.0) * if ns == b'S' { -1.0 } else { 1.0 };
    let lon = (od as f64 + om as f64 / 60_000.0) * if ew == b'W' { -1.0 } else { 1.0 };
    if !matches!(ns, b'N' | b'S') || !matches!(ew, b'E' | b'W') || h > 23 || m > 59 || s > 59 {
        return None;
    }
    Some(Fix {
        time_s: h * 3600 + m * 60 + s,
        lat,
        lon,
        press_alt: alt(25, 30)?,
        gnss_alt: alt(30, 35)?,
    })
}

/// Entête et enregistrements d'une trace de simulation.
#[derive(Clone, Debug)]
pub struct IgcWriter {
    pub date: (u32, u32, u32), // jour, mois, année sur deux chiffres
    pub pilot: String,
    pub glider_type: String,
    pub glider_id: String,
    fixes: Vec<Fix>,
}

impl IgcWriter {
    pub fn new(date: (u32, u32, u32), pilot: &str, glider_type: &str, glider_id: &str) -> Self {
        Self {
            date,
            pilot: pilot.into(),
            glider_type: glider_type.into(),
            glider_id: glider_id.into(),
            fixes: Vec::new(),
        }
    }
    pub fn push(&mut self, f: Fix) {
        self.fixes.push(f);
    }
    pub fn len(&self) -> usize {
        self.fixes.len()
    }
    pub fn is_empty(&self) -> bool {
        self.fixes.is_empty()
    }
    /// Texte complet, fins de ligne CR LF comme l'exige le format.
    pub fn render(&self) -> String {
        let (d, m, y) = self.date;
        let mut lines = vec![
            "AXXX001 FLIGHT-GLIDER SIMULATEUR".to_string(),
            format!("HFDTEDATE:{d:02}{m:02}{y:02},01"),
            "HFFXA005".to_string(),
            format!("HFPLTPILOTINCHARGE:{}", self.pilot),
            format!("HFGTYGLIDERTYPE:{}", self.glider_type),
            format!("HFGIDGLIDERID:{}", self.glider_id),
            "HFDTM100GPSDATUM:WGS-1984".to_string(),
            "HFFTYFRTYPE:flight-glider,simulation".to_string(),
            "HFRFWFIRMWAREVERSION:0.1".to_string(),
            "I023638FXA3940SIU".to_string(),
            "LXXXTRACE DE SIMULATION - NON HOMOLOGUEE FAI".to_string(),
        ];
        lines.extend(self.fixes.iter().map(format_b));
        let mut out = lines.join("\r\n");
        out.push_str("\r\n");
        out
    }
}

/// Somme de contrôle NMEA : XOR des octets entre `$` et `*`, en deux chiffres hexadécimaux.
pub fn nmea_checksum(body: &str) -> String {
    format!("{:02X}", body.bytes().fold(0u8, |a, b| a ^ b))
}

fn nmea(body: String) -> String {
    format!("${body}*{}\r\n", nmea_checksum(&body))
}

fn nmea_lat(v: f64) -> String {
    let t = (v.abs() * 600_000.0).round() as u64; // dix-millièmes de minute
    format!(
        "{:02}{:07.4},{}",
        t / 600_000,
        (t % 600_000) as f64 / 10_000.0,
        if v >= 0.0 { 'N' } else { 'S' }
    )
}
fn nmea_lon(v: f64) -> String {
    let t = (v.abs() * 600_000.0).round() as u64;
    format!(
        "{:03}{:07.4},{}",
        t / 600_000,
        (t % 600_000) as f64 / 10_000.0,
        if v >= 0.0 { 'E' } else { 'W' }
    )
}

fn nmea_time(s: f64) -> String {
    let t = s.rem_euclid(86_400.0);
    format!(
        "{:02}{:02}{:05.2}",
        (t / 3600.0) as u32,
        (t / 60.0) as u32 % 60,
        t % 60.0
    )
}

/// GGA : position et altitude.
pub fn gga(time_s: f64, lat: f64, lon: f64, alt: f64) -> String {
    nmea(format!(
        "GPGGA,{},{},{},1,12,0.8,{:.1},M,0.0,M,,",
        nmea_time(time_s),
        nmea_lat(lat),
        nmea_lon(lon),
        alt
    ))
}

/// RMC : vitesse sol (m/s), route vraie (°), date (jj, mm, aa).
pub fn rmc(
    time_s: f64,
    lat: f64,
    lon: f64,
    ground_speed: f64,
    track_deg: f64,
    date: (u32, u32, u32),
) -> String {
    nmea(format!(
        "GPRMC,{},A,{},{},{:.1},{:.1},{:02}{:02}{:02},,,A",
        nmea_time(time_s),
        nmea_lat(lat),
        nmea_lon(lon),
        ground_speed * 1.943_844_5,
        track_deg.rem_euclid(360.0),
        date.0,
        date.1,
        date.2
    ))
}

/// LXWP0 (variomètre LXNAV) : format connu par le code du pilote de XCSoar, sans spécification officielle publiée.
/// Vitesses en km/h, altitude en m, variomètre en m/s, cap en degrés.
pub fn lxwp0(
    ias_ms: f64,
    alt: f64,
    vario: f64,
    heading_deg: f64,
    wind_dir_deg: f64,
    wind_ms: f64,
) -> String {
    nmea(format!(
        "LXWP0,N,{:.1},{:.1},{:.2},,,,,,{:.0},{:.0},{:.1}",
        ias_ms * 3.6,
        alt,
        vario,
        heading_deg.rem_euclid(360.0),
        wind_dir_deg.rem_euclid(360.0),
        wind_ms * 3.6
    ))
}

impl GeoAnchor {
    /// Ancre à partir de l'origine Lambert-93 du relief réel (`origine.txt`, voir `fg_zone::real`).
    pub fn from_l93(x93: f64, y93: f64) -> Self {
        Self {
            x93,
            y93,
            monde: None,
        }
    }

    /// Ancre d'un terrain hors de France, centrée sur (lat, lon).
    pub fn monde(lat: f64, lon: f64) -> Self {
        Self {
            x93: 0.0,
            y93: 0.0,
            monde: Some(fg_zone::monde::Repere::new(lat, lon)),
        }
    }
}

/// Ce que la simulation donne aux sorties (NMEA vers XCSoar, trace IGC) à un instant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FeedSample {
    /// Secondes depuis minuit (heure de la partie).
    pub time_s: f64,
    /// Position dans le plan local (m) et altitude (m).
    pub x: f64,
    pub y: f64,
    pub alt_m: f64,
    /// Vitesse sol dans le plan local (m/s, est, nord).
    pub vx: f64,
    pub vy: f64,
    /// Variomètre (m/s) et vitesse indiquée (m/s).
    pub vario: f64,
    pub ias_ms: f64,
    /// Cap du nez, degrés boussole (0 = nord).
    pub heading_deg: f64,
}

impl FeedSample {
    pub fn ground_speed(&self) -> f64 {
        self.vx.hypot(self.vy)
    }
    /// Route sol, degrés boussole (0 = nord, 90 = est).
    pub fn track_deg(&self) -> f64 {
        self.vx.atan2(self.vy).to_degrees().rem_euclid(360.0)
    }
}

/// Les trois phrases envoyées à XCSoar : RMC (position, vitesse sol, route), GGA (altitude), LXWP0 (variomètre, vitesse
/// air, cap ; vent à zéro car non connu du pilote).
pub fn feed_sentences(anchor: &GeoAnchor, s: &FeedSample, date: (u32, u32, u32)) -> [String; 3] {
    let (lon, lat) = anchor.to_lonlat(s.x, s.y);
    [
        rmc(s.time_s, lat, lon, s.ground_speed(), s.track_deg(), date),
        gga(s.time_s, lat, lon, s.alt_m),
        lxwp0(s.ias_ms, s.alt_m, s.vario, s.heading_deg, 0.0, 0.0),
    ]
}

/// Enregistrement de trace IGC correspondant (altitude pression = altitude GNSS : pas de modèle de pression ici).
pub fn feed_fix(anchor: &GeoAnchor, s: &FeedSample) -> Fix {
    let (lon, lat) = anchor.to_lonlat(s.x, s.y);
    let alt = s.alt_m.round() as i32;
    Fix {
        time_s: s.time_s.rem_euclid(86_400.0) as u32,
        lat,
        lon,
        press_alt: alt,
        gnss_alt: alt,
    }
}

/// Date civile (jour, mois, année sur deux chiffres) d'un horodatage Unix en secondes (UTC).
pub fn date_from_unix(secs: u64) -> (u32, u32, u32) {
    // Algorithme de Howard Hinnant (jours depuis 1970 → date civile du calendrier grégorien).
    let z = (secs / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = if m <= 2 { y + 1 } else { y };
    (d, m, (y % 100) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn somme_de_controle_nmea_canonique() {
        // Exemple de référence de la documentation NMEA (Wikipédia, « NMEA 0183 ») : somme 47.
        let body = "GPGGA,123519,4807.038,N,01131.000,E,1,08,0.9,545.4,M,46.9,M,,";
        assert_eq!(nmea_checksum(body), "47");
    }

    #[test]
    fn enregistrement_b_connu() {
        let f = Fix {
            time_s: 12 * 3600 + 5 * 60 + 9,
            lat: 45.656,
            lon: 4.910,
            press_alt: 1234,
            gnss_alt: 1250,
        };
        let b = format_b(&f);
        assert_eq!(&b[..24], "B1205094539360N00454600E", "{b}");
        assert_eq!(&b[24..35], "A0123401250", "{b}");
        assert_eq!(b.len(), 35 + 5, "35 caractères de base + FXA + SIU");
    }

    #[test]
    fn aller_retour_b() {
        let f = Fix {
            time_s: 3_599,
            lat: -33.8688,
            lon: -70.6693,
            press_alt: -50,
            gnss_alt: 2_345,
        };
        let g = parse_b(&format_b(&f)).expect("relisible");
        assert_eq!(g.time_s, f.time_s);
        assert!(
            (g.lat - f.lat).abs() < 1e-5 && (g.lon - f.lon).abs() < 1e-5,
            "{g:?}"
        );
        assert_eq!((g.press_alt, g.gnss_alt), (-50, 2_345));
    }

    #[test]
    fn pas_de_retenue_erronee_aux_minutes() {
        // 45,99999° = 45°59,999' (pas d'arrondi abusif) ; 45,9999999° s'arrondit à 46°00,000', jamais 45°60,000'.
        let b = format_b(&Fix {
            time_s: 0,
            lat: 45.999_99,
            lon: 0.0,
            press_alt: 0,
            gnss_alt: 0,
        });
        assert_eq!(&b[7..15], "4559999N", "{b}");
        let b = format_b(&Fix {
            time_s: 0,
            lat: 45.999_999_9,
            lon: 0.0,
            press_alt: 0,
            gnss_alt: 0,
        });
        assert_eq!(&b[7..15], "4600000N", "{b}");
    }

    #[test]
    fn lignes_invalides_refusees() {
        assert!(parse_b("HFDTEDATE:010126,01").is_none());
        assert!(parse_b("B1205094539360N00454600E").is_none());
        assert!(parse_b("B9905094539360N00454600EA0123401250").is_none());
    }

    #[test]
    fn trace_complete() {
        let mut w = IgcWriter::new((21, 11, 26), "Pilote d'essai", "ASH 31 (substitut)", "SIM");
        for i in 0..5 {
            w.push(Fix {
                time_s: 40_000 + i,
                lat: 45.656,
                lon: 4.910 + i as f64 * 1e-4,
                press_alt: 1000,
                gnss_alt: 1010,
            });
        }
        let t = w.render();
        assert!(t.starts_with("AXXX001"));
        assert!(t.contains("\r\nI023638FXA3940SIU\r\n"));
        assert_eq!(t.lines().filter(|l| l.starts_with('B')).count(), 5);
        assert!(t.contains("NON HOMOLOGUEE FAI"));
        let relus: Vec<Fix> = t.lines().filter_map(parse_b).collect();
        assert_eq!(relus.len(), 5);
    }

    #[test]
    fn nmea_gga_et_rmc_bien_formes() {
        let g = gga(43_200.0, 45.656, 4.910, 1_000.0);
        assert!(
            g.starts_with("$GPGGA,120000.00,4539.3600,N,00454.6000,E,1,"),
            "{g}"
        );
        let (corps, reste) = g[1..].split_once('*').unwrap();
        assert_eq!(reste.trim_end(), nmea_checksum(corps));
        let r = rmc(43_200.0, 45.656, 4.910, 25.0, 270.0, (21, 11, 26));
        assert!(r.contains(",48.6,270.0,211126,"), "{r}"); // 25 m/s = 48,6 nœuds
    }

    #[test]
    fn ancrage_aller_retour() {
        let a = GeoAnchor::corbas();
        let (lon, lat) = a.to_lonlat(0.0, 0.0);
        assert!((lon - 4.910).abs() < 1e-9 && (lat - 45.656).abs() < 1e-9);
        let (x, y) = a.from_lonlat(lon, lat);
        assert!(x.abs() < 1e-6 && y.abs() < 1e-6);
        // 10 km vers l'est ≈ 0,128° de longitude à cette latitude.
        let (lon2, _) = a.to_lonlat(10_000.0, 0.0);
        assert!((lon2 - lon - 0.128).abs() < 0.004, "{}", lon2 - lon);
    }

    #[test]
    fn lxwp0_forme() {
        let l = lxwp0(27.8, 1_000.0, 1.5, 90.0, 270.0, 5.0);
        assert!(l.starts_with("$LXWP0,N,100.1,1000.0,1.50,"), "{l}");
    }

    #[test]
    fn les_phrases_de_sortie_ont_une_somme_valide_et_la_bonne_position() {
        let a = GeoAnchor::from_l93(GeoAnchor::corbas().x93, GeoAnchor::corbas().y93);
        let s = FeedSample {
            time_s: 12.0 * 3600.0 + 34.0 * 60.0 + 56.0,
            x: 0.0,
            y: 1000.0,
            alt_m: 1234.4,
            vx: 0.0,
            vy: 25.0,
            vario: 1.5,
            ias_ms: 27.78,
            heading_deg: 0.0,
        };
        let [rmc, gga, lx] = feed_sentences(&a, &s, (30, 11, 26));
        for sentence in [&rmc, &gga, &lx] {
            assert!(
                sentence.starts_with('$')
                    && sentence.ends_with(
                        "
"
                    )
            );
            let (body, sum) = sentence[1..sentence.len() - 2].split_once('*').unwrap();
            assert_eq!(nmea_checksum(body), sum, "{sentence}");
        }
        // Route plein nord, vitesse sol 25 m/s = 48,6 nœuds, date 30/11/26, heure 12:34:56.
        assert!(rmc.starts_with("$GPRMC,123456.00,A,45"), "{rmc}");
        assert!(rmc.contains(",48.6,0.0,301126,"), "{rmc}");
        // 1 km au nord de Corbas : latitude 45° 39,5' environ (45,656° + 0,009°).
        assert!(
            gga.contains("GPGGA,123456.00,4539.") || gga.contains("GPGGA,123456.00,4540."),
            "{gga}"
        );
        assert!(gga.contains(",1234.4,M"), "{gga}");
        assert!(lx.starts_with("$LXWP0,N,100.0,1234.4,1.50,"), "{lx}");
        let f = feed_fix(&a, &s);
        assert_eq!((f.time_s, f.gnss_alt, f.press_alt), (45_296, 1234, 1234));
        assert!(
            (f.lat - 45.665).abs() < 0.002 && (f.lon - 4.910).abs() < 0.01,
            "{f:?}"
        );
    }

    #[test]
    fn route_sol_et_dates() {
        let mut s = FeedSample {
            time_s: 0.0,
            x: 0.0,
            y: 0.0,
            alt_m: 0.0,
            vx: 10.0,
            vy: 0.0,
            vario: 0.0,
            ias_ms: 0.0,
            heading_deg: 0.0,
        };
        assert!((s.track_deg() - 90.0).abs() < 1e-9);
        s.vx = -10.0;
        assert!((s.track_deg() - 270.0).abs() < 1e-9);
        assert_eq!(date_from_unix(0), (1, 1, 70));
        assert_eq!(date_from_unix(1_000_000_000), (9, 9, 1));
        // 29 février 2024 12:00 UTC.
        assert_eq!(date_from_unix(1_709_208_000), (29, 2, 24));
        // 31 décembre 1999 23:59:59.
        assert_eq!(date_from_unix(946_684_799), (31, 12, 99));
    }
}
