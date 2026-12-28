//! Logique du menu sans interface : modes de vol, arguments du simulateur, résumé météo tiré du climat ERA5, données présentes.
//! Rien ici ne dépend de Bevy : tout est testé sans carte graphique.

use std::path::Path;

use fg_sim::AirframeKind;

use fg_sim::fg_atmo::climate::{Climate, DayClass};

/// Façon de voler.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Tow,
    Training,
    Free,
    Motor,
}

/// (mode, libellé, description).
pub const MODES: [(Mode, &str, &str); 4] = [
    (
        Mode::Tow,
        "Remorqué",
        "Décollage derrière un remorqueur, largage à l'altitude de votre choix.",
    ),
    (
        Mode::Training,
        "Formation remorqueur",
        "Vous pilotez le remorqueur ; séance notée, avec incidents scriptés.",
    ),
    (
        Mode::Free,
        "Vol libre",
        "En l'air à 900 m au-dessus de la piste, sans remorqueur : on cherche les ascendances.",
    ),
    (
        Mode::Motor,
        "Moto-planeur",
        "Mât et moteur, départ en l'air à 700 m (modèle provisoire).",
    ),
];

/// Remorqueurs proposés : (argument de `--remorque`, libellé).
pub const TUGS: [(&str, &str); 9] = [
    ("commodore180", "Rallye Commodore 180 [PROTOTYPE 3D]"),
    ("commodore150", "Rallye Commodore 150 [PROTOTYPE 3D]"),
    ("dr400", "Robin DR400 180R [PROTOTYPE 3D]"),
    ("pawnee", "Piper Pawnee 235 [PROTOTYPE 3D]"),
    ("supercub", "Piper Super Cub 150 [PROTOTYPE 3D]"),
    ("wilga", "PZL Wilga 35A [PROTOTYPE 3D]"),
    ("husky", "Aviat Husky 180 [PROTOTYPE 3D]"),
    ("do27", "Dornier Do 27A [PROTOTYPE 3D]"),
    (
        "wt9",
        "Aerospool WT-9 Dynamic (maillage .ac réel · perf estimées)",
    ),
];

/// Scénarios de formation : (argument de `--formation`, libellé).
pub const TRAININGS: [(&str, &str); 6] = [
    ("standard", "Remorquage standard"),
    ("vent", "Vent de travers"),
    ("turbulence", "Turbulence"),
    ("rupture", "Rupture du faible maillon"),
    ("largage", "Largage prématuré du planeur"),
    ("cable", "Câble mou"),
];

pub const MONTHS: [&str; 12] = [
    "janvier",
    "février",
    "mars",
    "avril",
    "mai",
    "juin",
    "juillet",
    "août",
    "septembre",
    "octobre",
    "novembre",
    "décembre",
];

/// Journées : (argument de `--journee`, libellé).
pub const DAYS: [(&str, &str); 4] = [
    ("mediocre", "médiocre"),
    ("moyenne", "moyenne"),
    ("bonne", "bonne"),
    ("excellente", "excellente"),
];

/// Heures de vol proposées (heure légale locale).
pub const FIRST_HOUR: u32 = 7;
pub const LAST_HOUR: u32 = 19;

/// Planeurs du catalogue NG-03 : aucun faux alias silencieux (DG500 != DG101G, Discus/ASH31 != ASW20).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GliderKind {
    Ask21,
    Ask21Mi,
    Dg101g,
    Asw20,
    Asw20W,
    Asw20L,
    Ash31Mi,
    Ash31Mi18,
    Discus2c,
    Discus2c15,
    Dg500,
    Dg500M20,
    Dg500Trainer,
}

/// Tout ce qui distingue une version d'une autre, en un seul endroit.
pub struct Fiche {
    pub kind: GliderKind,
    /// Valeur de `--planeur`.
    pub code: &'static str,
    /// Versions d'un même planeur : le hangar les regroupe (identifiant de la première).
    pub famille: &'static str,
    /// Cellule qui fait voler cette version.
    pub cellule: AirframeKind,
    /// Libellé de la version dans sa famille.
    pub version: &'static str,
    /// Fichiers `assets/models/planeurs/<modele>.glb` et `<poste>_cockpit.glb`.
    pub modele: &'static str,
    pub poste: &'static str,
    pub couleur_derive: [f32; 3],
    /// Assise du cockpit générique (hauteur, avancée).
    pub assise: [f32; 2],
    pub categorie: &'static str,
}

/// Dans l'ordre de l'énumération ; les versions d'une famille se suivent.
pub const FICHES: [Fiche; 13] = [
    Fiche {
        kind: GliderKind::Ask21,
        code: "ask21",
        famille: "ask21",
        cellule: AirframeKind::Ask21,
        version: "17 m",
        modele: "ask21",
        poste: "ask21",
        couleur_derive: [0.95, 0.45, 0.08],
        assise: [-0.45, 1.80],
        categorie: "Planeur biplace d'école",
    },
    Fiche {
        kind: GliderKind::Ask21Mi,
        code: "ask21mi",
        famille: "ask21",
        cellule: AirframeKind::Ask21Mi,
        version: "17 m, moteur",
        modele: "ask21_mi",
        poste: "ask21",
        couleur_derive: [0.95, 0.45, 0.08],
        assise: [-0.45, 1.80],
        categorie: "Motoplaneur biplace d'école",
    },
    Fiche {
        kind: GliderKind::Dg101g,
        code: "dg101g",
        famille: "dg101g",
        cellule: AirframeKind::Dg101,
        version: "15 m",
        modele: "dg101g",
        poste: "dg101g",
        couleur_derive: [0.12, 0.44, 0.85],
        assise: [-0.42, 1.83],
        categorie: "Planeur monoplace, classe standard",
    },
    Fiche {
        kind: GliderKind::Asw20,
        code: "asw20",
        famille: "asw20",
        cellule: AirframeKind::Asw20,
        version: "15 m",
        modele: "asw20",
        poste: "asw20",
        couleur_derive: [0.85, 0.14, 0.14],
        assise: [-0.39, 1.86],
        categorie: "Planeur monoplace, classe 15 m",
    },
    Fiche {
        kind: GliderKind::Asw20W,
        code: "asw20-w",
        famille: "asw20",
        cellule: AirframeKind::Asw20,
        version: "15 m, winglets",
        modele: "asw20_w",
        poste: "asw20",
        couleur_derive: [0.85, 0.14, 0.14],
        assise: [-0.39, 1.86],
        categorie: "Planeur monoplace, classe 15 m",
    },
    Fiche {
        kind: GliderKind::Asw20L,
        code: "asw20l",
        famille: "asw20",
        cellule: AirframeKind::Asw20L,
        version: "L 16,6 m",
        modele: "asw20_l",
        poste: "asw20",
        couleur_derive: [0.85, 0.14, 0.14],
        assise: [-0.39, 1.86],
        categorie: "Planeur monoplace, rallonges de 16,59 m",
    },
    Fiche {
        kind: GliderKind::Ash31Mi,
        code: "ash31",
        famille: "ash31",
        cellule: AirframeKind::Ash31Mi,
        version: "21 m",
        modele: "ash31mi",
        poste: "ash31mi",
        couleur_derive: [0.10, 0.36, 0.82],
        assise: [-0.35, 1.90],
        categorie: "Motoplaneur monoplace",
    },
    Fiche {
        kind: GliderKind::Ash31Mi18,
        code: "ash31-18",
        famille: "ash31",
        cellule: AirframeKind::Ash31Mi18,
        version: "18 m",
        modele: "ash31mi_18m",
        poste: "ash31mi",
        couleur_derive: [0.10, 0.36, 0.82],
        assise: [-0.35, 1.90],
        categorie: "Motoplaneur monoplace",
    },
    Fiche {
        kind: GliderKind::Discus2c,
        code: "discus2c",
        famille: "discus2c",
        cellule: AirframeKind::Discus2c,
        version: "18 m",
        modele: "discus2c",
        poste: "discus2c",
        couleur_derive: [0.10, 0.20, 0.62],
        assise: [-0.39, 1.86],
        categorie: "Planeur monoplace, classe 18 m",
    },
    Fiche {
        kind: GliderKind::Discus2c15,
        code: "discus2c-15",
        famille: "discus2c",
        cellule: AirframeKind::Discus2c15,
        version: "15 m",
        modele: "discus2c_15m",
        poste: "discus2c",
        couleur_derive: [0.10, 0.20, 0.62],
        assise: [-0.39, 1.86],
        categorie: "Planeur monoplace, classe standard",
    },
    Fiche {
        kind: GliderKind::Dg500,
        code: "dg500",
        famille: "dg500",
        cellule: AirframeKind::Dg500,
        version: "22 m",
        modele: "dg500",
        poste: "dg500",
        couleur_derive: [0.90, 0.42, 0.06],
        assise: [-0.45, 1.80],
        categorie: "Planeur biplace de performance",
    },
    Fiche {
        kind: GliderKind::Dg500M20,
        code: "dg500-20",
        famille: "dg500",
        cellule: AirframeKind::Dg500M20,
        version: "20 m, winglets",
        modele: "dg500_20",
        poste: "dg500_20",
        couleur_derive: [0.90, 0.42, 0.06],
        assise: [-0.45, 1.80],
        categorie: "Planeur biplace, classe 20 m",
    },
    Fiche {
        kind: GliderKind::Dg500Trainer,
        code: "dg500t",
        famille: "dg500",
        cellule: AirframeKind::Dg500Trainer,
        version: "Trainer 18 m",
        modele: "dg500_trainer",
        poste: "dg500_trainer",
        couleur_derive: [0.90, 0.42, 0.06],
        assise: [-0.45, 1.80],
        categorie: "Planeur biplace d'école",
    },
];

impl GliderKind {
    pub const ALL: [GliderKind; 13] = [
        GliderKind::Ask21,
        GliderKind::Ask21Mi,
        GliderKind::Dg101g,
        GliderKind::Asw20,
        GliderKind::Asw20W,
        GliderKind::Asw20L,
        GliderKind::Ash31Mi,
        GliderKind::Ash31Mi18,
        GliderKind::Discus2c,
        GliderKind::Discus2c15,
        GliderKind::Dg500,
        GliderKind::Dg500M20,
        GliderKind::Dg500Trainer,
    ];

    pub fn fiche(self) -> &'static Fiche {
        &FICHES[self as usize]
    }

    pub fn code(self) -> &'static str {
        self.fiche().code
    }

    /// Les versions du même planeur, celle-ci comprise.
    pub fn versions(self) -> impl Iterator<Item = GliderKind> {
        let famille = self.fiche().famille;
        FICHES
            .iter()
            .filter(move |f| f.famille == famille)
            .map(|f| f.kind)
    }

    pub fn parse(s: &str) -> Self {
        let norm = s.trim().to_ascii_lowercase();
        let norm = match norm.as_str() {
            "ask-21" => "ask21",
            "dg101" | "dg-101g" => "dg101g",
            "asw-20" => "asw20",
            "ash31mi" | "ash-31" => "ash31",
            "discus-2c" => "discus2c",
            "dg-500" => "dg500",
            autre => autre,
        };
        FICHES
            .iter()
            .find(|f| f.code == norm)
            .map_or(GliderKind::Ask21, |f| f.kind)
    }

    /// Vrai si cet appareil est un prototype non validé (interdit en formation validée).
    pub fn is_prototype(self) -> bool {
        !matches!(self, GliderKind::Ask21)
    }

    /// Identité SDK de l'appareil (manifeste `assets/aircraft/<id>/aircraft.toml`).
    pub fn identite(self) -> &'static fg_sim::fg_vol::sdk::Appareil {
        fg_sim::fg_vol::sdk::appareil(self.fiche().cellule.manifest_id())
            .expect("manifeste SDK de l'appareil embarqué")
    }

    /// Configuration publiée de cette version.
    pub fn configuration(self) -> &'static fg_sim::fg_vol::sdk::Configuration {
        self.identite()
            .configurations
            .trouver(self.fiche().cellule.manifeste().1)
            .expect("configuration déclarée au manifeste")
    }

    /// Capacités de la cellule qui vole.
    pub fn capacites_simulees(self) -> &'static fg_sim::Capacites {
        self.fiche().cellule.capacites()
    }

    /// Capacité de ballast d'eau (kg) de cette version, 0 sans ballast.
    pub fn ballast_max_kg(self) -> u32 {
        if self.capacites_simulees().a_ballast_eau() {
            self.fiche().cellule.cellule().water_capacity as u32
        } else {
            0
        }
    }

    /// Envergure (m) publiée de cette version.
    pub fn envergure_m(self) -> Option<f64> {
        self.configuration().envergure_m.connue()
    }

    pub fn prototype_reason(self) -> Option<&'static str> {
        self.is_prototype()
            .then_some("PROTOTYPE : polaire estimée, maillage Blender, non validé en vol réel")
    }

    /// Libellé du menu : nom du manifeste et version.
    pub fn label(self) -> &'static str {
        static LIBELLES: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
        let libelles = LIBELLES.get_or_init(|| {
            GliderKind::ALL
                .iter()
                .map(|g| {
                    let nom = &g.identite().nom_court;
                    let version = g.fiche().version;
                    if g.is_prototype() {
                        format!("{nom} ({version}) [PROTOTYPE]")
                    } else {
                        format!("{nom} ({version} · Référence biplace école)")
                    }
                })
                .collect()
        });
        &libelles[self as usize]
    }

    /// Échelle d'envergure de l'aile de repli (dessinée pour 18 m) quand le maillage manque.
    pub fn span_scale(self) -> f32 {
        self.envergure_m().map_or(1.0, |e| e as f32 / 18.0)
    }

    pub fn fin_color(self) -> [f32; 3] {
        self.fiche().couleur_derive
    }
}

/// Livrées du hangar 3D.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GliderLivery {
    CompetitionRed,
    AlpineBlue,
    SchoolOrange,
    CarbonSilver,
}

impl GliderLivery {
    pub const ALL: [GliderLivery; 4] = [
        GliderLivery::CompetitionRed,
        GliderLivery::AlpineBlue,
        GliderLivery::SchoolOrange,
        GliderLivery::CarbonSilver,
    ];

    pub fn code(self) -> &'static str {
        match self {
            GliderLivery::CompetitionRed => "rouge",
            GliderLivery::AlpineBlue => "bleu",
            GliderLivery::SchoolOrange => "orange",
            GliderLivery::CarbonSilver => "carbone",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "bleu" | "blue" => GliderLivery::AlpineBlue,
            "orange" | "ecole" => GliderLivery::SchoolOrange,
            "carbone" | "silver" => GliderLivery::CarbonSilver,
            _ => GliderLivery::CompetitionRed,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            GliderLivery::CompetitionRed => "Compétition Rouge",
            GliderLivery::AlpineBlue => "Alpin Bleu",
            GliderLivery::SchoolOrange => "École Orange",
            GliderLivery::CarbonSilver => "Carbone & Argent",
        }
    }

    pub fn trim_color(self) -> [f32; 3] {
        match self {
            GliderLivery::CompetitionRed => [0.86, 0.12, 0.14],
            GliderLivery::AlpineBlue => [0.10, 0.42, 0.88],
            GliderLivery::SchoolOrange => [0.95, 0.44, 0.06],
            GliderLivery::CarbonSilver => [0.18, 0.22, 0.28],
        }
    }

    pub fn body_color(self) -> [f32; 3] {
        match self {
            GliderLivery::CarbonSilver => [0.84, 0.86, 0.89],
            _ => [0.97, 0.97, 0.95],
        }
    }
}

pub const BALLAST_OPTIONS_KG: [u32; 3] = [0, 80, 160];

/// Préparation du vol.
#[derive(Clone, Debug, PartialEq)]
pub struct Loadout {
    pub mode: usize,
    pub tug: usize,
    pub training: usize,
    /// Décollage au sol (`--sol`) plutôt qu'en l'air derrière le remorqueur.
    pub ground: bool,
    pub month: u32,
    pub hour: u32,
    pub day: usize,
    pub assist: bool,
    pub task: usize,
    pub glider: usize,
    pub livery: usize,
    pub ballast_idx: usize,
    pub live_weather: bool,
}

impl Default for Loadout {
    fn default() -> Self {
        Self {
            mode: 0,
            tug: 0,
            training: 0,
            ground: false,
            month: 7,
            hour: 14,
            day: 2,
            assist: false,
            task: 0,
            glider: 0,
            livery: 1,
            ballast_idx: 0,
            live_weather: false,
        }
    }
}

impl Loadout {
    pub fn mode(&self) -> Mode {
        MODES[self.mode % MODES.len()].0
    }

    pub fn day_class(&self) -> DayClass {
        DayClass::ALL[self.day % DayClass::ALL.len()]
    }

    pub fn glider_kind(&self) -> GliderKind {
        GliderKind::ALL[self.glider % GliderKind::ALL.len()]
    }

    pub fn livery_kind(&self) -> GliderLivery {
        GliderLivery::ALL[self.livery % GliderLivery::ALL.len()]
    }

    /// Ballast d'eau demandé (L), borné à la capacité de l'appareil choisi d'après le SDK (0 sans ballast : ASK 21).
    pub fn ballast_kg(&self) -> u32 {
        BALLAST_OPTIONS_KG[self.ballast_idx % BALLAST_OPTIONS_KG.len()]
            .min(self.glider_kind().ballast_max_kg())
    }

    /// Refuse un appareil prototype en mode Formation validée (NG-03).
    pub fn validated_training_allowed(&self) -> Result<(), &'static str> {
        if self.mode() == Mode::Training && self.glider_kind().is_prototype() {
            return Err(
                "Appareil [PROTOTYPE] interdit en formation validée : choisissez l'ASK 21.",
            );
        }
        Ok(())
    }

    /// Arguments du simulateur pour ce vol (`data` : les données IGN sont présentes, on demande `--lyon`).
    pub fn args(&self, data: bool) -> Vec<String> {
        let mut v: Vec<String> = Vec::new();
        if data {
            v.push("--lyon".into());
        }
        match self.mode() {
            Mode::Tow => {
                v.extend(["--remorque", TUGS[self.tug % TUGS.len()].0].map(String::from));
                if self.ground {
                    v.push("--sol".into());
                }
            }
            Mode::Training => {
                v.extend(
                    ["--formation", TRAININGS[self.training % TRAININGS.len()].0].map(String::from),
                );
            }
            Mode::Free => v.extend(["--agl", "900"].map(String::from)),
            Mode::Motor => v.extend(["--moto", "--agl", "700"].map(String::from)),
        }
        v.extend(
            [
                "--cap",
                "0",
                "--mois",
                &self.month.to_string(),
                "--heure",
                &self.hour.to_string(),
                "--journee",
                DAYS[self.day % DAYS.len()].0,
            ]
            .map(String::from),
        );
        if self.assist {
            v.push("--aide".into());
        }
        let tasks = crate::fai_task::TaskPreset::ALL;
        let t = tasks[self.task % tasks.len()];
        if t != crate::fai_task::TaskPreset::Libre {
            v.push("--circuit".into());
            v.push(t.code().into());
        }
        let g = self.glider_kind();
        if g != GliderKind::Ask21 {
            v.push("--planeur".into());
            v.push(g.code().into());
        }
        let liv = self.livery_kind();
        if liv != GliderLivery::AlpineBlue {
            v.push("--livree".into());
            v.push(liv.code().into());
        }
        let water = self.ballast_kg();
        if water > 0 {
            v.push("--eau".into());
            v.push(water.to_string());
        }
        if self.live_weather {
            v.push("--meteo-live".into());
        }
        v
    }

    /// Passe à l'heure suivante en restant dans la journée de vol.
    pub fn next_hour(&mut self) {
        self.hour = if self.hour >= LAST_HOUR {
            FIRST_HOUR
        } else {
            self.hour + 1
        };
    }

    pub fn prev_hour(&mut self) {
        self.hour = if self.hour <= FIRST_HOUR {
            LAST_HOUR
        } else {
            self.hour - 1
        };
    }
}

/// Nombre décimal à la française : virgule décimale, pas de point (`1,9`).
pub fn fr(x: f64, decimals: usize) -> String {
    format!("{x:.decimals$}").replace('.', ",")
}

/// Entier avec une espace entre les milliers (`10 776`).
pub fn fr_int(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(ch);
    }
    if n < 0 {
        out.insert(0, '-');
    }
    out
}

/// Provenance du vent (degrés, 0 = nord) d'après ses composantes vers l'est et vers le nord.
pub fn wind_from_deg(east: f64, north: f64) -> f64 {
    let to = east.atan2(north).to_degrees();
    (to + 180.0).rem_euclid(360.0)
}

/// Point cardinal à 8 secteurs pour une provenance en degrés.
pub fn compass(deg: f64) -> &'static str {
    const P: [&str; 8] = ["N", "NE", "E", "SE", "S", "SO", "O", "NO"];
    P[((deg.rem_euclid(360.0) + 22.5) / 45.0) as usize % 8]
}

/// Lignes (étiquette, valeur) du résumé météo : valeurs du climat ERA5 de Lyon pour ce mois, cette heure légale et ce type de
/// journée. Sans fichier climatique, une seule ligne le dit.
pub fn weather_rows(
    climate: Option<&Climate>,
    month: u32,
    local_hour: u32,
    class: DayClass,
) -> Vec<(String, String)> {
    let Some(c) = climate else {
        return vec![(
            "Climat".into(),
            "données absentes (tools\\telecharger-climat.ps1) : conditions par défaut".into(),
        )];
    };
    let Some(cond) = c.conditions(month, f64::from(local_hour), class) else {
        return vec![(
            "Journée".into(),
            format!(
                "aucune journée {} en {} dans l'échantillon ERA5",
                class.name(),
                MONTHS[(month as usize + 11) % 12]
            ),
        )];
    };
    let speed = cond.wind.0.hypot(cond.wind.1);
    let from = wind_from_deg(cond.wind.0, cond.wind.1);
    let clouds = if cond.zi > cond.lcl {
        format!(
            "cumulus, base vers {} m au-dessus du sol",
            fr_int(cond.lcl.round() as i64)
        )
    } else {
        "pas de cumulus : thermiques en ciel bleu".to_string()
    };
    vec![
        (
            "Fréquence".into(),
            format!(
                "{:.0} % des journées de {} sont classées « {} » ({} jours observés)",
                100.0 * c.probability(month, class),
                MONTHS[(month as usize + 11) % 12],
                class.name(),
                fr_int(c.days_in(month, class) as i64)
            ),
        ),
        (
            "Couche convective".into(),
            format!("{} m au-dessus du sol", fr_int(cond.zi.round() as i64)),
        ),
        (
            "Ascendances".into(),
            format!("{} m/s en moyenne (estimation)", fr(cond.wstar, 1)),
        ),
        ("Ciel".into(), clouds),
        (
            "Vent à 10 m".into(),
            format!(
                "{} m/s ({:.0} km/h) du {} ({from:.0}°)",
                fr(speed, 1),
                speed * 3.6,
                compass(from)
            ),
        ),
        (
            "Source".into(),
            format!(
                "ERA5 Lyon {}–{}, {} jours ; ascendances estimées, NON VÉRIFIÉ",
                c.years.0,
                c.years.1,
                fr_int(c.days as i64)
            ),
        ),
    ]
}

/// Commandes du simulateur (touche, action), par section : ce que le code lit réellement (`scene::input` et voisins).
#[allow(dead_code)] // table d'aide des commandes de l'ancien menu
pub const CONTROLS: [(&str, &[(&str, &str)]); 3] = [
    (
        "CLAVIER : VOL",
        &[
            ("A / D ou flèches gauche, droite", "inclinaison (ailerons)"),
            ("W / S ou flèches haut, bas", "piquer, cabrer"),
            ("Q / E", "palonnier"),
            ("Espace", "aérofreins"),
            ("L (maintenir)", "larguer le câble de remorquage"),
            ("F / G", "volets vers l'atterrissage, vers la vitesse"),
            ("T", "rentrer ou sortir le train"),
            ("Y", "ouvrir ou fermer la vidange du ballast"),
            ("M  ·  I  ·  U / J", "moto-planeur : mât, contact, gaz"),
        ],
    ),
    (
        "CLAVIER : VUE ET MOTEUR DE JEU",
        &[
            ("C", "changer de caméra"),
            ("Souris", "regarder autour (cockpit)"),
            ("P", "pause"),
            ("+ / −", "vitesse du temps"),
            ("R", "recommencer"),
            ("H", "masquer l'affichage"),
            ("O", "afficher les ascendances"),
            ("V  ·  K", "son du variomètre : profil, mode"),
            ("F5 / F6 / F7", "qualité, anticrénelage, netteté"),
            ("F11", "plein écran"),
            ("Échap", "menu de pause"),
        ],
    ),
    (
        "MANETTE",
        &[
            ("Stick gauche", "inclinaison et tangage"),
            ("Gâchette basse droite", "aérofreins"),
            ("Gâchettes hautes", "palonnier (gauche, droite)"),
            ("B (maintenir)", "larguer le câble"),
            (
                "Croix haut, bas",
                "volets : vers l'atterrissage, vers la vitesse",
            ),
            ("Croix gauche, droite", "gaz moins, gaz plus"),
            ("Y  ·  X  ·  Select", "train, vidange du ballast, caméra"),
            ("Start", "menu de pause"),
            ("Menus : croix, A, B", "choisir, valider, revenir"),
        ],
    ),
];

/// Une donnée du simulateur : (nom, présente, détail).
pub fn data_rows(root: &Path) -> Vec<(String, bool, String)> {
    let check = |name: &str, rel: &str, detail: &str| -> (String, bool, String) {
        let p = root.join(rel);
        let present = if p.is_dir() {
            std::fs::read_dir(&p).is_ok_and(|mut d| d.next().is_some())
        } else {
            p.is_file()
        };
        (name.to_string(), present, detail.to_string())
    };
    vec![
        check("Relief 25 m (BD ALTI)", "data/mnt", "IGN, tout le corridor"),
        check("Relief 5 m (RGE ALTI)", "data/mnt-5m", "IGN, Lyon–Pilat"),
        check("Photographies aériennes", "data/ortho", "IGN, BD ORTHO"),
        check("Bâtiments en 3D", "data/bati", "IGN, BD TOPO"),
        check("Forêts", "data/vegetation", "IGN, BD TOPO"),
        check("Plans d'eau et rivières", "data/eau", "IGN, BD TOPO"),
        check("Climat", "data/climat/era5-lyon.csv", "ERA5, 30 ans"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_arguments_d_un_vol_remorque() {
        let l = Loadout {
            tug: 2,
            month: 9,
            hour: 11,
            day: 3,
            assist: true,
            ..Loadout::default()
        };
        assert_eq!(
            l.args(true).join(" "),
            "--lyon --remorque dr400 --cap 0 --mois 9 --heure 11 --journee excellente --aide"
        );
        let mut g = l.clone();
        g.ground = true;
        assert!(g.args(false).join(" ").contains("--remorque dr400 --sol"));
        assert!(!g.args(false).contains(&"--lyon".to_string()));
    }

    #[test]
    fn chaque_mode_a_ses_options() {
        let mut l = Loadout {
            mode: 1,
            training: 3,
            ..Loadout::default()
        };
        assert!(l.args(true).join(" ").contains("--formation rupture"));
        assert!(!l.args(true).contains(&"--remorque".to_string()));
        l.mode = 2;
        assert!(l.args(true).join(" ").contains("--agl 900"));
        l.mode = 3;
        let a = l.args(true);
        assert!(a.contains(&"--moto".to_string()) && a.join(" ").contains("--agl 700"));
    }

    #[test]
    fn heure_et_mois_restent_dans_leurs_plages() {
        let mut l = Loadout::default();
        for _ in 0..50 {
            l.next_hour();
            assert!((FIRST_HOUR..=LAST_HOUR).contains(&l.hour));
        }
        for _ in 0..50 {
            l.prev_hour();
            assert!((FIRST_HOUR..=LAST_HOUR).contains(&l.hour));
        }
        l.hour = LAST_HOUR;
        l.next_hour();
        assert_eq!(l.hour, FIRST_HOUR);
        l.prev_hour();
        assert_eq!(l.hour, LAST_HOUR);
    }

    #[test]
    fn nombres_a_la_francaise() {
        assert_eq!(fr(1.94, 1), "1,9");
        assert_eq!(fr(3.0, 1), "3,0");
        assert_eq!(fr_int(5000), "5 000");
        assert_eq!(fr_int(10776), "10 776");
        assert_eq!(fr_int(999), "999");
        assert_eq!(fr_int(-1234567), "-1 234 567");
        assert_eq!(fr_int(0), "0");
    }

    #[test]
    fn provenance_du_vent() {
        // Vent qui souffle vers l'est : il vient de l'ouest.
        assert!((wind_from_deg(5.0, 0.0) - 270.0).abs() < 1e-9);
        // Vers le nord : vient du sud.
        assert!((wind_from_deg(0.0, 3.0) - 180.0).abs() < 1e-9);
        // Vers le sud-ouest : vient du nord-est.
        assert!((wind_from_deg(-1.0, -1.0) - 45.0).abs() < 1e-9);
        assert_eq!(compass(0.0), "N");
        assert_eq!(compass(359.0), "N");
        assert_eq!(compass(225.0), "SO");
        assert_eq!(compass(90.0), "E");
    }

    #[test]
    fn sans_climat_une_ligne_le_dit() {
        let rows = weather_rows(None, 7, 14, DayClass::Bonne);
        assert_eq!(rows.len(), 1);
        assert!(rows[0].1.contains("absentes"));
    }

    #[test]
    fn le_resume_meteo_utilise_le_climat_reel_quand_il_est_la() {
        let path = Path::new("data/climat/era5-lyon.csv");
        let Ok(c) = Climate::load(path) else {
            // Fichier non téléchargé (hors du dépôt) : rien à vérifier.
            return;
        };
        let rows = weather_rows(Some(&c), 7, 14, DayClass::Bonne);
        let get = |k: &str| rows.iter().find(|r| r.0 == k).map(|r| r.1.clone());
        assert!(
            get("Couche convective")
                .unwrap()
                .contains("m au-dessus du sol")
        );
        assert!(get("Vent à 10 m").unwrap().contains("km/h"));
        assert!(get("Source").unwrap().contains("ERA5"));
    }

    #[test]
    fn les_libelles_ont_leurs_accents() {
        assert!(MONTHS.contains(&"février") && MONTHS.contains(&"décembre"));
        assert!(MODES[0].1.contains("Remorqué"));
        assert!(DAYS[0].1.contains("médiocre"));
        // Les arguments de la ligne de commande restent sans accent.
        for (arg, _) in DAYS {
            assert!(arg.is_ascii());
        }
    }

    #[test]
    fn la_liste_des_commandes_est_remplie_et_sans_doublon() {
        let mut keys = std::collections::HashSet::new();
        for (section, rows) in CONTROLS {
            assert!(!section.is_empty() && !rows.is_empty());
            for (k, action) in rows {
                assert!(!k.is_empty() && !action.is_empty());
                assert!(keys.insert(*k), "touche en double : {k}");
            }
        }
    }

    #[test]
    fn la_liste_des_donnees_est_complete() {
        let rows = data_rows(Path::new("."));
        assert_eq!(rows.len(), 7);
        assert!(rows.iter().any(|r| r.0.contains("Climat")));
        // Un dossier inexistant : tout est absent.
        assert!(data_rows(Path::new("inexistant-xyz")).iter().all(|r| !r.1));
    }

    #[test]
    fn ng03_aucune_substitution_silencieuse_et_interdiction_en_formation() {
        // Chaque code désigne son propre modèle : aucun appareil n'en emprunte un autre.
        for g in GliderKind::ALL {
            assert_eq!(GliderKind::parse(g.code()), g);
            assert_eq!(FICHES[g as usize].kind, g);
            assert_eq!(g.is_prototype(), g != GliderKind::Ask21);
        }

        let mut l = Loadout {
            mode: 1,   // Mode::Training
            glider: 0, // Ask21
            ..Default::default()
        };
        assert_eq!(l.glider_kind(), GliderKind::Ask21);
        assert!(l.validated_training_allowed().is_ok());

        l.glider = 1; // ASK 21 Mi [PROTOTYPE]
        assert!(l.validated_training_allowed().is_err());
    }

    /// CA-04 / CA-05 : le menu lit le SDK ; l'ASK 21 n'a ni ballast ni train rentrant, un prototype affiche la cellule
    /// réellement simulée.
    #[test]
    fn le_menu_lit_l_identite_du_sdk() {
        let l = Loadout {
            ballast_idx: BALLAST_OPTIONS_KG.len() - 1,
            glider: 0, // Ask21
            ..Default::default()
        };
        assert_eq!(l.glider_kind(), GliderKind::Ask21);
        assert_eq!(l.ballast_kg(), 0, "pas de ballast d'eau sur l'ASK 21");
        assert!(!GliderKind::Ask21.capacites_simulees().train_rentrant());
        assert_eq!(GliderKind::Ask21.envergure_m(), Some(17.0));

        for g in GliderKind::ALL {
            // La cellule qui vole est celle de l'appareil, à l'envergure de la version choisie.
            let cellule = g.fiche().cellule.cellule();
            assert!(
                (cellule.span - g.envergure_m().unwrap()).abs() < 1e-9,
                "{g:?}"
            );
            assert_eq!(g.versions().filter(|v| *v == g).count(), 1, "{g:?}");
        }
        assert_eq!(GliderKind::Ash31Mi18.versions().count(), 2);
        assert_eq!(GliderKind::Dg500.versions().count(), 3);
        // Le ballast proposé n'excède jamais la capacité de l'appareil publiée.
        let l = Loadout {
            ballast_idx: BALLAST_OPTIONS_KG.len() - 1,
            glider: GliderKind::ALL
                .iter()
                .position(|g| *g == GliderKind::Ash31Mi)
                .unwrap(),
            ..Default::default()
        };
        assert!(l.ballast_kg() <= 140, "ASH 31 Mi : {} L", l.ballast_kg());
    }
}
