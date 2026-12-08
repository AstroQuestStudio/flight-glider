//! Données factuelles de l'Atlas VAC, réservées à la simulation.

use std::collections::BTreeMap;
use std::sync::LazyLock;

const TERRAINS: &str = include_str!("../../../assets/carte/terrains_fr.csv");
const PISTES: &str = include_str!("../../../assets/carte/pistes_sia_fr.csv");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Service {
    AutoInformation,
    Afis,
    Tour,
}

impl Service {
    pub fn label(self) -> &'static str {
        match self {
            Self::AutoInformation => "auto-information",
            Self::Afis => "AFIS",
            Self::Tour => "TWR",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "A/A" => Some(Self::AutoInformation),
            "AFIS" => Some(Self::Afis),
            "TWR" => Some(Self::Tour),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Canal {
    pub service: Service,
    /// Désignateur affiché, en millièmes de MHz.
    pub khz: u32,
}

impl Canal {
    pub fn valide(self) -> bool {
        // OACI Doc 9718, vol. II, tableau 2-4 : désignateurs 8,33 kHz et canaux à 25 kHz.
        (118_000..137_000).contains(&self.khz) && matches!(self.khz % 25, 0 | 5 | 10 | 15)
    }
}

#[derive(Clone, Debug)]
pub struct Piste {
    pub designation: &'static str,
    /// QFU magnétiques publiés, dans l'ordre des désignations.
    pub qfu: [Option<u16>; 2],
    /// La longueur peut être inconnue pour une bande mentionnée sans dimensions.
    pub longueur_m: Option<f64>,
    pub largeur_m: Option<f64>,
    pub revetement: &'static str,
    pub planeur: bool,
    pub bande: bool,
}

#[derive(Clone, Debug)]
pub struct Terrain {
    pub ident: &'static str,
    pub nom: &'static str,
    pub altitude_ft: Option<i32>,
    /// Point de référence publié, en (latitude, longitude) WGS84.
    pub reference: Option<(f64, f64)>,
    pub airac: &'static str,
    pub source: &'static str,
    pub canaux: Vec<Canal>,
    pub pistes: Vec<Piste>,
}

impl Terrain {
    pub fn altitude_m(&self) -> Option<f64> {
        self.altitude_ft.map(|ft| f64::from(ft) * 0.3048)
    }
}

fn lignes(source: &'static str) -> impl Iterator<Item = &'static str> {
    source
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .skip(1)
}

fn nombre<T: std::str::FromStr>(champ: &str) -> Option<T> {
    (!champ.is_empty()).then(|| {
        champ
            .parse()
            .unwrap_or_else(|_| panic!("valeur invalide dans les données VAC : {champ}"))
    })
}

fn catalogue() -> BTreeMap<&'static str, Terrain> {
    let mut terrains = BTreeMap::new();
    for ligne in lignes(TERRAINS) {
        let champs: Vec<_> = ligne.split(';').collect();
        let &[ident, nom, altitude, lat, lon, canaux, airac, source] = champs.as_slice() else {
            panic!("fiche terrain mal formée : {ligne}");
        };
        let canaux = canaux
            .split('|')
            .filter(|champ| !champ.is_empty())
            .map(|champ| {
                let (service, khz) = champ.split_once(':').expect("canal et service VAC");
                Canal {
                    service: Service::parse(service).expect("type de service VAC"),
                    khz: nombre(khz).expect("désignateur de canal VAC"),
                }
            })
            .collect();
        let latitude = nombre(lat);
        let longitude = nombre(lon);
        assert_eq!(latitude.is_some(), longitude.is_some(), "{ident}");
        let terrain = Terrain {
            ident,
            nom,
            altitude_ft: nombre(altitude),
            reference: latitude.zip(longitude),
            airac,
            source,
            canaux,
            pistes: Vec::new(),
        };
        assert!(
            terrains.insert(ident, terrain).is_none(),
            "{ident} en double"
        );
    }
    for ligne in lignes(PISTES) {
        let champs: Vec<_> = ligne.split(';').collect();
        let &[
            ident,
            designation,
            qfu1,
            qfu2,
            longueur,
            largeur,
            revetement,
            usage,
            nature,
        ] = champs.as_slice()
        else {
            panic!("fiche piste mal formée : {ligne}");
        };
        let piste = Piste {
            designation,
            qfu: [nombre(qfu1), nombre(qfu2)],
            longueur_m: nombre(longueur),
            largeur_m: nombre(largeur),
            revetement,
            planeur: usage == "planeur",
            bande: nature == "bande",
        };
        terrains
            .get_mut(ident)
            .expect("piste d'un terrain du catalogue")
            .pistes
            .push(piste);
    }
    terrains
}

static CATALOGUE: LazyLock<BTreeMap<&'static str, Terrain>> = LazyLock::new(catalogue);

pub fn terrain(ident: &str) -> Option<&'static Terrain> {
    CATALOGUE.get(ident)
}

pub fn station(nom_ou_ident: &str, khz: u32) -> Option<(&'static Terrain, Canal)> {
    let fiche = terrain(nom_ou_ident).or_else(|| {
        CATALOGUE
            .values()
            .find(|terrain| terrain.nom == nom_ou_ident)
    })?;
    let canal = fiche.canaux.iter().find(|canal| canal.khz == khz)?;
    Some((fiche, *canal))
}

#[cfg(test)]
mod tests {
    use super::*;
    use fg_base::{Ground, geo::Lambert93};
    use fg_zone::real::{NoDataGround, load_mosaic_lazy};
    use std::{collections::BTreeSet, path::PathBuf, sync::Arc};

    #[test]
    fn couverture_du_catalogue_et_coherence_des_donnees() {
        let identifiants: BTreeSet<_> = include_str!("../../../assets/carte/aerodromes.csv")
            .lines()
            .skip(1)
            .map(|ligne| ligne.split(',').nth(1).unwrap())
            .collect();
        assert_eq!(
            CATALOGUE.keys().copied().collect::<BTreeSet<_>>(),
            identifiants
        );
        for fiche in CATALOGUE.values() {
            let date: Vec<_> = fiche.airac.split('-').collect();
            assert!(
                matches!(date.as_slice(), [an, mois, jour]
                if an.len() == 4 && an.parse::<u16>().is_ok()
                && mois.len() == 2 && mois.parse::<u8>().is_ok_and(|m| (1..=12).contains(&m))
                && jour.len() == 2 && jour.parse::<u8>().is_ok_and(|j| (1..=31).contains(&j))),
                "date AIRAC absente ou invalide pour {}",
                fiche.ident
            );
            assert!(fiche.source.starts_with("https://"), "{}", fiche.ident);
            if fiche.source.ends_with(".pdf") {
                assert!(
                    fiche.altitude_ft.is_some() && fiche.reference.is_some(),
                    "{}",
                    fiche.ident
                );
                assert!(
                    !fiche.canaux.is_empty() && !fiche.pistes.is_empty(),
                    "{}",
                    fiche.ident
                );
            }
            assert!(
                fiche.canaux.iter().all(|canal| canal.valide()),
                "{}",
                fiche.ident
            );
            if let Some((lat, lon)) = fiche.reference {
                assert!(
                    (42. ..=52.).contains(&lat) && (-6. ..=10.).contains(&lon),
                    "{}",
                    fiche.ident
                );
            }
            for piste in &fiche.pistes {
                assert!(
                    piste
                        .longueur_m
                        .map_or(piste.bande, |m| m.is_finite() && m > 0.),
                    "{} {}",
                    fiche.ident,
                    piste.designation
                );
                assert!(
                    piste.largeur_m.is_none_or(|m| m.is_finite() && m > 0.),
                    "{}",
                    fiche.ident
                );
                assert!(
                    piste.qfu.into_iter().flatten().all(|qfu| qfu <= 360),
                    "{}",
                    fiche.ident
                );
            }
        }
    }

    #[test]
    fn terrains_vitrines_et_canal_partage() {
        for (ident, ft, khz) in [("LFMX", 1507, 122_305), ("LFHJ", 652, 119_055)] {
            let (fiche, canal) = station(ident, khz).unwrap();
            assert_eq!(fiche.altitude_ft, Some(ft));
            assert_eq!(canal.service, Service::AutoInformation);
            assert!(fiche.pistes.iter().any(|piste| piste.planeur));
        }
        assert!(station("LFHJ", 121_250).is_none());
        assert!(station("LFMX", 118_150).is_none());
        assert_eq!(terrain("LFHJ").unwrap().pistes.len(), 2);
        assert_eq!(terrain("LFMX").unwrap().pistes.len(), 6);
        assert_eq!(station("LFCB", 123_500).unwrap().0.ident, "LFCB");
        assert_eq!(station("LFHT", 123_500).unwrap().0.ident, "LFHT");
        assert_eq!(station("LFCH", 119_080).unwrap().1.service, Service::Afis);
        assert_eq!(station("LFLG", 121_000).unwrap().1.service, Service::Tour);
        assert!(terrain("LFHZ").unwrap().altitude_ft.is_none());
        assert!(terrain("FR-1254").unwrap().altitude_ft.is_none());
    }

    #[test]
    fn designateurs_vhf() {
        let valide = |khz| {
            Canal {
                service: Service::AutoInformation,
                khz,
            }
            .valide()
        };
        assert!(
            [118_000, 118_005, 118_010, 118_015, 136_990]
                .into_iter()
                .all(valide)
        );
        assert!(
            [117_990, 118_001, 118_020, 136_995, 137_000]
                .into_iter()
                .all(|khz| !valide(khz))
        );
    }

    #[test]
    fn altitude_vac_et_mnt_ign_au_point_de_reference() {
        let dossier = std::env::var_os("FG_MNT_IGN")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/mnt"));
        if !dossier.join("origine.txt").is_file() {
            assert!(
                std::env::var_os("FG_MNT_IGN").is_none(),
                "MNT introuvable : {dossier:?}"
            );
            eprintln!("Contrôle MNT ignoré : dossier de tuiles absent ({dossier:?})");
            return;
        }
        let (mnt, info) = load_mosaic_lazy(&dossier, Arc::new(NoDataGround), 16).unwrap();
        let projection = Lambert93::new();
        let etendue = info.cell * info.tile_cells as f64;
        let mut mesures = 0;
        for terrain in CATALOGUE.values() {
            let (Some((lat, lon)), Some(altitude)) = (terrain.reference, terrain.altitude_m())
            else {
                continue;
            };
            let (x, y) = projection.forward(lon, lat);
            let (x, y) = (x - info.origin_l93.0, y - info.origin_l93.1);
            let (i, j) = ((x / etendue).floor() as i64, (y / etendue).floor() as i64);
            if !["bil", "fgt"]
                .iter()
                .any(|ext| dossier.join(format!("{i}_{j}.{ext}")).is_file())
            {
                continue;
            }
            let hauteur = mnt.height(x, y);
            let ecart = (hauteur - altitude).abs();
            eprintln!(
                "{} : VAC {altitude:.1} m, IGN {hauteur:.1} m, écart {ecart:.1} m",
                terrain.ident
            );
            assert!(
                ecart <= 50.0,
                "{} : écart VAC/MNT de {ecart:.1} m",
                terrain.ident
            );
            mesures += 1;
        }
        eprintln!("{mesures} point(s) de référence couverts par le MNT local");
    }
}
