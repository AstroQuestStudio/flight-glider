//! Carte de France du menu : contour et aérodromes (sans fenêtre, testable).
//!
//! Sources : contour = tracés IGN Admin Express 2018 simplifiés (dépôt `gregoiredavid/france-geojson`, Licence ouverte
//! Etalab), repris dans `assets/carte/france_contour.txt` ; aérodromes = OurAirports (domaine public), repris dans
//! `assets/carte/aerodromes.csv`. La liste des sites est un choix de l'équipe, **NON VÉRIFIÉ** par la FFVP.

pub const CONTOUR: &str = include_str!("../../../assets/carte/france_contour.txt");
pub const AERODROMES: &str = include_str!("../../../assets/carte/aerodromes.csv");

/// Un anneau du contour : points (longitude, latitude) en degrés.
#[allow(dead_code)] // le nom est lu par les tests
pub struct Ring {
    pub name: String,
    pub pts: Vec<(f64, f64)>,
}

/// Région vélivole française pour le filtrage et les packs de cache locaux (jusqu'à 80 Go).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Region {
    Toutes,
    AlpesNord,
    AlpesSud,
    Pyrenees,
    MassifCentral,
    JuraVosges,
    OuestNord,
    Corse,
}

impl Region {
    pub const FILTERS: [Region; 8] = [
        Region::Toutes,
        Region::AlpesNord,
        Region::AlpesSud,
        Region::Pyrenees,
        Region::MassifCentral,
        Region::JuraVosges,
        Region::OuestNord,
        Region::Corse,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Region::Toutes => "Toute la France",
            Region::AlpesNord => "Alpes du Nord",
            Region::AlpesSud => "Alpes du Sud",
            Region::Pyrenees => "Pyrénées & S-O",
            Region::MassifCentral => "Massif Central",
            Region::JuraVosges => "Jura & Vosges",
            Region::OuestNord => "Ouest & Nord",
            Region::Corse => "Corse",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Region::Toutes => "Toutes",
            Region::AlpesNord => "Alpes N",
            Region::AlpesSud => "Alpes S",
            Region::Pyrenees => "Pyrénées",
            Region::MassifCentral => "M. Central",
            Region::JuraVosges => "Jura/Vosges",
            Region::OuestNord => "Ouest/Nord",
            Region::Corse => "Corse",
        }
    }

    pub fn from_lat_lon(lat: f64, lon: f64) -> Self {
        if lon > 8.2 && lat < 43.2 {
            return Region::Corse;
        }
        if lat < 44.8 && lon < 2.8 {
            return Region::Pyrenees;
        }
        if lon >= 5.2 && (45.0..46.15).contains(&lat) {
            return Region::AlpesNord;
        }
        if lon >= 5.2 && lat < 45.0 {
            return Region::AlpesSud;
        }
        if lon >= 5.1 && lat >= 46.15 {
            return Region::JuraVosges;
        }
        if (2.2..5.2).contains(&lon) && (44.3..46.8).contains(&lat) {
            return Region::MassifCentral;
        }
        Region::OuestNord
    }
}

/// Un aérodrome de la carte.
#[derive(Clone, Debug)]
pub struct Site {
    pub name: String,
    pub ident: String,
    pub lat: f64,
    pub lon: f64,
}

impl Site {
    pub fn region(&self) -> Region {
        Region::from_lat_lon(self.lat, self.lon)
    }

    /// Nom court, sans les mots anglais de la source (« Airfield »…).
    pub fn short_name(&self) -> String {
        let mut n = self.name.as_str();
        for p in ["Aérodrome de la ", "Aérodrome de ", "Aérodrome d'"] {
            if let Some(r) = n.strip_prefix(p) {
                n = r;
            }
        }
        for s in [" Airfield", " Airport", " Airbase"] {
            if let Some(r) = n.strip_suffix(s) {
                n = r;
            }
        }
        n.to_string()
    }

    /// Tous les aérodromes de la carte de France sont jouables : Corbas via `data/mnt` local,
    /// les autres via streaming IGN en direct + cache local `data/cache/<ident>/`.
    pub fn playable(&self) -> bool {
        true
    }
}

/// Sites écartés de la carte : fermés dans la source (Angers-Avrillé) ou base militaire sans vol à voile connu (Romorantin).
const EXCLUS: [&str; 2] = ["FR-1254", "LFYR"];

pub fn parse_rings(text: &str) -> Vec<Ring> {
    let mut rings: Vec<Ring> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(name) = line.strip_prefix("ANNEAU ") {
            rings.push(Ring {
                name: name.trim().to_string(),
                pts: Vec::new(),
            });
        } else if let Some(r) = rings.last_mut() {
            let mut it = line.split_whitespace().map(|v| v.parse::<f64>());
            if let (Some(Ok(lon)), Some(Ok(lat))) = (it.next(), it.next()) {
                r.pts.push((lon, lat));
            }
        }
    }
    rings
}

/// Lit `nom,ident,lat,lon,source_ligne` (le nom peut contenir une virgule : on lit les champs depuis la droite).
pub fn parse_sites(text: &str) -> Vec<Site> {
    let mut out = Vec::new();
    for line in text.lines().skip(1) {
        let mut f = line.rsplitn(4, ',');
        let (_src, lon, lat, rest) = (f.next(), f.next(), f.next(), f.next());
        let (Some(lon), Some(lat), Some(rest)) = (lon, lat, rest) else {
            continue;
        };
        let Some((name, ident)) = rest.rsplit_once(',') else {
            continue;
        };
        let (Ok(lat), Ok(lon)) = (lat.trim().parse::<f64>(), lon.trim().parse::<f64>()) else {
            continue;
        };
        if EXCLUS.contains(&ident.trim()) {
            continue;
        }
        out.push(Site {
            name: name.trim().to_string(),
            ident: ident.trim().to_string(),
            lat,
            lon,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_aerodromes_sont_lus_et_jouables() {
        let sites = parse_sites(AERODROMES);
        assert!(sites.len() >= 15, "{}", sites.len());
        let corbas = sites.iter().find(|s| s.ident == "LFHJ").unwrap();
        assert_eq!(corbas.short_name(), "Lyon Corbas");
        assert!((corbas.lat - 45.65).abs() < 0.05 && (corbas.lon - 4.91).abs() < 0.05);
        assert!(sites.iter().all(|s| s.playable()));
        assert!(
            sites
                .iter()
                .all(|s| s.ident != "FR-1254" && s.ident != "LFYR")
        );
        // Tous les sites sont dans la boîte de la France métropolitaine.
        for s in &sites {
            assert!(
                (41.0..51.5).contains(&s.lat) && (-5.5..10.0).contains(&s.lon),
                "{s:?}"
            );
        }
        let nm = sites.iter().find(|s| s.ident == "LFMG").unwrap();
        assert_eq!(nm.short_name(), "Montagne Noire");
    }
}
