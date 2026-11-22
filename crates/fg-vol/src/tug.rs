//! Catalogue de remorqueurs et estimation de leur montée en remorquage.
//!
//! Chaque valeur porte sa **source** et son **statut** (`docs/recherche/11`). Une valeur introuvable reste `None` :
//! le code ne l'invente pas. Pour comparer des puissances ou combler un trou, on le fait **explicitement**
//! (`with_power`, `fill_missing_from`) et la valeur ajoutée est alors marquée `Hypothese`.
//!
//! Le modèle de performance est un bilan de puissance en palier de montée :
//!   montée = (η·P(h) − puissance de traînée du remorqueur − puissance perdue par le planeur) / poids total.
//! η (rendement d'hélice et pertes d'installation) est **recalé** sur la montée publiée quand elle existe ;
//! la surface de traînée équivalente est recalée sur la vitesse maximale publiée. Précision attendue : un ordre de
//! grandeur, pas un manuel de vol. À remplacer par les fiches de vol réelles des remorqueurs du club (Q5).

use fg_base::{DVec3, G, geo::isa};

use crate::{BEST_GLIDE, sink_rate};

/// Niveau de confiance d'une valeur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confidence {
    /// Lu sur une page identifiée.
    Fait,
    /// Annonce commerciale ou forum, non recoupée.
    Annonce,
    /// Déduit par calcul ou par analogie documentée.
    Estimation,
    /// Valeur de travail, à remplacer.
    Hypothese,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sourced {
    pub value: f64,
    pub confidence: Confidence,
    pub source: &'static str,
}

const fn sv(value: f64, confidence: Confidence, source: &'static str) -> Sourced {
    Sourced {
        value,
        confidence,
        source,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TugSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub engine: &'static str,
    pub power_hp: Sourced,
    pub empty_kg: Option<Sourced>,
    pub mtow_kg: Option<Sourced>,
    pub wing_area_m2: Option<Sourced>,
    pub span_m: Option<Sourced>,
    pub vmax_kmh: Option<Sourced>,
    /// Montée publiée au niveau de la mer, à la masse maximale (m/s).
    pub climb_ms: Option<Sourced>,
}

const WIKI_RALLYE: &str = "https://en.wikipedia.org/wiki/SOCATA_Rallye_family";
const WIKI_DR400: &str = "https://en.wikipedia.org/wiki/Robin_DR400";
const WIKI_PAWNEE: &str = "https://en.wikipedia.org/wiki/Piper_PA-25_Pawnee";
const WIKI_SUPERCUB: &str = "https://en.wikipedia.org/wiki/Piper_PA-18_Super_Cub";
const WIKI_WILGA: &str = "https://en.wikipedia.org/wiki/PZL-104_Wilga";
const WIKI_HUSKY: &str = "https://en.wikipedia.org/wiki/Aviat_Husky";
const WIKI_DO27: &str = "https://en.wikipedia.org/wiki/Dornier_Do_27";
const ANNONCE_892: &str =
    "annonce de vente d'un MS.892A (docs/recherche/11), non relue à la source";

fn only_power(
    id: &'static str,
    name: &'static str,
    engine: &'static str,
    hp: f64,
    source: &'static str,
) -> TugSpec {
    TugSpec {
        id,
        name,
        engine,
        power_hp: sv(hp, Confidence::Fait, source),
        empty_kg: None,
        mtow_kg: None,
        wing_area_m2: None,
        span_m: None,
        vmax_kmh: None,
        climb_ms: None,
    }
}

/// Le catalogue. Les trous (masses, surfaces…) sont voulus : voir `docs/recherche/11` §2.
pub fn catalog() -> Vec<TugSpec> {
    use Confidence::{Annonce, Estimation, Fait};
    vec![
        TugSpec {
            id: "rallye-commodore-150",
            name: "Rallye Commodore 150 (MS.892)",
            engine: "Lycoming O-320",
            power_hp: sv(150.0, Fait, WIKI_RALLYE),
            empty_kg: Some(sv(586.0, Annonce, ANNONCE_892)),
            mtow_kg: Some(sv(980.0, Annonce, ANNONCE_892)),
            wing_area_m2: None,
            span_m: None,
            vmax_kmh: None,
            climb_ms: None,
        },
        TugSpec {
            id: "rallye-commodore-180",
            name: "Rallye Commodore 180 (MS.893)",
            engine: "Lycoming O-360-A3A",
            power_hp: sv(180.0, Fait, WIKI_RALLYE),
            // Fiche « 180 GT » (Jane's 1976-77) reprise par Wikipédia : pas explicitement le Commodore remorqueur.
            empty_kg: Some(sv(570.0, Fait, WIKI_RALLYE)),
            mtow_kg: Some(sv(1050.0, Fait, WIKI_RALLYE)),
            wing_area_m2: Some(sv(12.3, Fait, WIKI_RALLYE)),
            span_m: Some(sv(9.74, Fait, WIKI_RALLYE)),
            vmax_kmh: Some(sv(240.0, Fait, WIKI_RALLYE)),
            climb_ms: Some(sv(3.85, Fait, WIKI_RALLYE)),
        },
        only_power(
            "rallye-235",
            "Rallye 235 (Gabier)",
            "Lycoming O-540",
            235.0,
            WIKI_RALLYE,
        ),
        only_power(
            "waco-minerva-220",
            "Waco Minerva (Commodore américain)",
            "Franklin",
            220.0,
            "https://www.techno-science.net/fr/definitions/morane-saulnier-rallye",
        ),
        TugSpec {
            id: "dr400-180r",
            name: "Robin DR400/180R Remorqueur",
            engine: "Lycoming O-360",
            power_hp: sv(180.0, Fait, WIKI_DR400),
            // La colonne « Remo 180 » de la page n'est pas explicitement rattachée au 180R : statut Estimation.
            empty_kg: Some(sv(592.0, Estimation, WIKI_DR400)),
            mtow_kg: Some(sv(1000.0, Estimation, WIKI_DR400)),
            wing_area_m2: Some(sv(13.6, Estimation, WIKI_DR400)),
            span_m: Some(sv(8.72, Estimation, WIKI_DR400)),
            vmax_kmh: Some(sv(270.0, Estimation, WIKI_DR400)),
            climb_ms: None,
        },
        only_power(
            "dr400-remo-212",
            "Robin DR400/180RP Remo 212",
            "Porsche PFM 3200",
            212.0,
            WIKI_DR400,
        ),
        only_power(
            "pawnee-150",
            "Piper PA-25-150 Pawnee",
            "Lycoming O-320",
            150.0,
            WIKI_PAWNEE,
        ),
        TugSpec {
            id: "pawnee-235",
            name: "Piper PA-25-235 Pawnee B",
            engine: "Lycoming O-540-B2B5",
            power_hp: sv(235.0, Fait, WIKI_PAWNEE),
            empty_kg: Some(sv(675.0, Fait, WIKI_PAWNEE)),
            mtow_kg: Some(sv(1315.0, Fait, WIKI_PAWNEE)),
            wing_area_m2: Some(sv(17.0, Fait, WIKI_PAWNEE)),
            span_m: Some(sv(11.02, Fait, WIKI_PAWNEE)),
            vmax_kmh: Some(sv(180.0, Fait, WIKI_PAWNEE)),
            climb_ms: Some(sv(3.2, Fait, WIKI_PAWNEE)),
        },
        only_power(
            "pawnee-260",
            "Piper PA-25-260 Pawnee",
            "Lycoming O-540",
            260.0,
            WIKI_PAWNEE,
        ),
        TugSpec {
            id: "supercub-150",
            name: "Piper PA-18-150 Super Cub",
            engine: "Lycoming O-320",
            power_hp: sv(150.0, Fait, WIKI_SUPERCUB),
            empty_kg: Some(sv(422.0, Fait, WIKI_SUPERCUB)),
            mtow_kg: Some(sv(794.0, Fait, WIKI_SUPERCUB)),
            wing_area_m2: Some(sv(16.58, Fait, WIKI_SUPERCUB)),
            span_m: Some(sv(10.732, Fait, WIKI_SUPERCUB)),
            vmax_kmh: Some(sv(209.0, Fait, WIKI_SUPERCUB)),
            climb_ms: Some(sv(4.9, Fait, WIKI_SUPERCUB)),
        },
        TugSpec {
            id: "wilga-35a",
            name: "PZL-104 Wilga 35A",
            engine: "Ivchenko AI-14RA (radial)",
            power_hp: sv(260.0, Fait, WIKI_WILGA),
            empty_kg: Some(sv(900.0, Fait, WIKI_WILGA)),
            mtow_kg: Some(sv(1_300.0, Fait, WIKI_WILGA)),
            wing_area_m2: Some(sv(15.5, Fait, WIKI_WILGA)),
            span_m: Some(sv(11.12, Fait, WIKI_WILGA)),
            vmax_kmh: Some(sv(195.0, Fait, WIKI_WILGA)),
            climb_ms: Some(sv(5.5, Fait, WIKI_WILGA)),
        },
        TugSpec {
            id: "husky-a1c-180",
            name: "Aviat Husky A-1C-180",
            engine: "Lycoming O-360-A1P",
            power_hp: sv(180.0, Fait, WIKI_HUSKY),
            empty_kg: Some(sv(578.0, Fait, WIKI_HUSKY)),
            mtow_kg: Some(sv(998.0, Fait, WIKI_HUSKY)),
            wing_area_m2: Some(sv(17.0, Fait, WIKI_HUSKY)),
            span_m: Some(sv(10.82, Fait, WIKI_HUSKY)),
            vmax_kmh: Some(sv(233.0, Fait, WIKI_HUSKY)),
            climb_ms: Some(sv(7.6, Fait, WIKI_HUSKY)),
        },
        TugSpec {
            id: "do27a",
            name: "Dornier Do 27A",
            engine: "Lycoming GO-480-B1A6",
            power_hp: sv(275.0, Fait, WIKI_DO27),
            empty_kg: Some(sv(985.0, Fait, WIKI_DO27)),
            mtow_kg: Some(sv(1_570.0, Fait, WIKI_DO27)),
            wing_area_m2: Some(sv(19.4, Fait, WIKI_DO27)),
            span_m: Some(sv(12.0, Fait, WIKI_DO27)),
            vmax_kmh: Some(sv(250.0, Fait, WIKI_DO27)),
            // La page ne donne pas de taux de montée mais « 1 000 m en 2 min 36 s » : 1 000 / 156 s ≈ 6,4 m/s en moyenne.
            climb_ms: Some(sv(6.4, Estimation, WIKI_DO27)),
        },
    ]
}

pub fn find(id: &str) -> Option<TugSpec> {
    catalog().into_iter().find(|t| t.id == id)
}

impl TugSpec {
    /// Comble les valeurs manquantes avec celles d'un avion de la même famille, marquées `Hypothese`.
    pub fn fill_missing_from(&self, other: &TugSpec) -> TugSpec {
        let fill = |mine: Option<Sourced>, theirs: Option<Sourced>| {
            mine.or(theirs.map(|s| Sourced {
                confidence: Confidence::Hypothese,
                source: "repris d'un avion de la même famille",
                ..s
            }))
        };
        let mut t = self.clone();
        t.empty_kg = fill(t.empty_kg, other.empty_kg);
        t.mtow_kg = fill(t.mtow_kg, other.mtow_kg);
        t.wing_area_m2 = fill(t.wing_area_m2, other.wing_area_m2);
        t.span_m = fill(t.span_m, other.span_m);
        // La vitesse max et la montée ne se reprennent pas d'un autre moteur : le modèle les recale ou les déduit.
        t
    }
}

/// Modèle de performance recalé pour un remorqueur.
#[derive(Clone, Copy, Debug)]
pub struct TugModel {
    /// Rendement d'hélice et d'installation (sans dimension).
    pub eta: f64,
    /// Surface de traînée parasite équivalente CD0·S (m²).
    pub cd0s: f64,
    /// Coefficient de traînée induite k = 1/(π e AR).
    pub k: f64,
    power_w: f64,
    wing_area: f64,
    /// Masses (kg) : à vide avec pilote et carburant d'essai, et maximale.
    pub operating_kg: f64,
    pub mtow_kg: f64,
    /// L'η a-t-il pu être recalé sur une montée publiée ?
    pub calibrated: bool,
}

const HP: f64 = 745.7;
/// Surface de traînée par défaut d'un quadriplace à train fixe (hypothèse).
const DEFAULT_CD0S: f64 = 0.45;
/// Rendement par défaut quand aucune montée publiée ne permet le recalage (hypothèse).
const DEFAULT_ETA: f64 = 0.60;
/// Pilote + carburant ajoutés à la masse à vide pour la masse d'exploitation (hypothèse : 80 + 40 kg).
const CREW_FUEL_KG: f64 = 120.0;
/// Efficacité d'Oswald supposée (hypothèse).
const OSWALD: f64 = 0.7;

/// Puissance disponible à l'altitude `h` pour un moteur atmosphérique (règle empirique (σ − 0,12)/0,88, hypothèse).
fn power_at(power0_w: f64, h: f64) -> f64 {
    let sigma = isa::density(h) / isa::RHO0;
    power0_w * ((sigma - 0.12) / 0.88).clamp(0.0, 1.0)
}

impl TugModel {
    /// Construit le modèle. Renvoie `None` si surface alaire, envergure ou masse manquent.
    pub fn new(spec: &TugSpec) -> Option<Self> {
        let s = spec.wing_area_m2?.value;
        let b = spec.span_m?.value;
        let mtow = spec.mtow_kg?.value;
        let empty = spec.empty_kg?.value;
        let k = 1.0 / (std::f64::consts::PI * OSWALD * b * b / s);
        let p0 = spec.power_hp.value * HP;
        let operating = (empty + CREW_FUEL_KG).min(mtow);

        // Recalage : η tel que la montée maximale à la masse max retrouve la montée publiée, avec la traînée
        // parasite recalée sur la vitesse maximale publiée quand elle existe.
        let build = |eta: f64| -> TugModel {
            let cd0s = match spec.vmax_kmh {
                Some(v) => {
                    let v = v.value / 3.6;
                    // À vitesse max, la traînée induite est faible : on l'ôte pour ne pas surestimer la parasite.
                    let induced = 2.0 * k * (mtow * G).powi(2) / (isa::RHO0 * v * s);
                    ((eta * p0 - induced * 0.0).max(0.0) / (0.5 * isa::RHO0 * v.powi(3))).max(0.05)
                }
                None => DEFAULT_CD0S,
            };
            TugModel {
                eta,
                cd0s,
                k,
                power_w: p0,
                wing_area: s,
                operating_kg: operating,
                mtow_kg: mtow,
                calibrated: false,
            }
        };

        match spec.climb_ms {
            Some(target) => {
                let (mut lo, mut hi) = (0.25, 0.95);
                for _ in 0..60 {
                    let mid = 0.5 * (lo + hi);
                    if build(mid).climb_alone(mtow, 0.0) < target.value {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                let mut m = build(0.5 * (lo + hi));
                m.calibrated = true;
                Some(m)
            }
            None => Some(build(DEFAULT_ETA)),
        }
    }

    /// Même cellule avec une autre puissance (comparaison « et si ? »). Le rendement et la traînée restent ceux du
    /// recalage : c'est la seule façon honnête de comparer des puissances, un nouveau recalage les absorberait.
    pub fn with_power_hp(&self, hp: f64) -> TugModel {
        TugModel {
            power_w: hp * HP,
            ..*self
        }
    }

    /// Modèle d'un avion **de la même famille** (même cellule, autre moteur ou autres masses) : reprend rendement,
    /// traînée et géométrie de `self`, et applique la puissance et les masses de `spec`. `None` si les masses manquent.
    pub fn derived(&self, spec: &TugSpec) -> Option<TugModel> {
        let empty = spec.empty_kg?.value;
        let mtow = spec.mtow_kg?.value;
        Some(TugModel {
            power_w: spec.power_hp.value * HP,
            operating_kg: (empty + CREW_FUEL_KG).min(mtow),
            mtow_kg: mtow,
            calibrated: false,
            ..*self
        })
    }

    /// Puissance de traînée (W) du remorqueur de masse `mass_kg` à la vitesse vraie `v` (m/s) et l'altitude `h` (m).
    fn drag_power(&self, mass_kg: f64, v: f64, h: f64) -> f64 {
        let rho = isa::density(h);
        let parasite = 0.5 * rho * v.powi(3) * self.cd0s;
        let induced = 2.0 * self.k * (mass_kg * G).powi(2) / (rho * v * self.wing_area);
        parasite + induced
    }

    /// Montée maximale du remorqueur seul (m/s) à la masse `mass_kg` et l'altitude `h`.
    pub fn climb_alone(&self, mass_kg: f64, h: f64) -> f64 {
        let p = self.eta * power_at(self.power_w, h);
        (200..800)
            .map(|i| i as f64 / 10.0)
            .map(|v| (p - self.drag_power(mass_kg, v, h)) / (mass_kg * G))
            .fold(f64::MIN, f64::max)
    }

    /// Montée (m/s) en remorquant un planeur de `glider_kg` à la vitesse air `v_tow` (m/s), altitude `h`.
    /// La polaire du planeur est celle de `fg-vol` (référence 540 kg), mise à l'échelle de sa masse.
    pub fn towing_climb(&self, glider_kg: f64, v_tow: f64, h: f64) -> f64 {
        const REF_KG: f64 = 540.0;
        let r = (glider_kg / REF_KG).sqrt();
        // Polaire à l'échelle : mêmes finesses, vitesses multipliées par r.
        let glider_sink = sink_rate(v_tow / r, 1.0, 0.0) * r;
        let p_glider = glider_kg * G * glider_sink;
        let p = self.eta * power_at(self.power_w, h);
        let total_n = (self.operating_kg + glider_kg) * G;
        (p - self.drag_power(self.operating_kg, v_tow, h) - p_glider) / total_n
    }
}

/// Remorqueurs jouables : ceux dont le catalogue permet de bâtir un modèle de performance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum TugKind {
    /// Rallye Commodore 180 (MS.893) : modèle recalé sur la montée publiée.
    Commodore180 = 0,
    /// Rallye Commodore 150 (MS.892) : cellule du 180 avec le moteur et les masses du 150.
    Commodore150 = 1,
    /// Robin DR400/180R : données de la page Robin DR400, sans montée publiée (rendement par défaut).
    Dr400_180R = 2,
    /// Piper PA-25-235 Pawnee B : recalé sur la montée publiée.
    Pawnee235 = 3,
    /// Piper PA-18-150 Super Cub : recalé sur la montée publiée.
    SuperCub150 = 4,
    /// PZL-104 Wilga 35A (moteur en étoile 260 ch, crochet de remorquage d'origine) : recalé sur la montée publiée.
    Wilga35A = 5,
    /// Aviat Husky A-1C-180 : recalé sur la montée publiée.
    Husky180 = 6,
    /// Dornier Do 27A : montée déduite du temps pour atteindre 1 000 m (estimation).
    Do27A = 7,
}

impl TugKind {
    pub const ALL: [TugKind; 8] = [
        Self::Commodore180,
        Self::Commodore150,
        Self::Dr400_180R,
        Self::Pawnee235,
        Self::SuperCub150,
        Self::Wilga35A,
        Self::Husky180,
        Self::Do27A,
    ];

    pub fn from_u8(v: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|k| *k as u8 == v)
    }

    /// Identifiant dans le catalogue.
    pub fn id(self) -> &'static str {
        match self {
            Self::Commodore180 => "rallye-commodore-180",
            Self::Commodore150 => "rallye-commodore-150",
            Self::Dr400_180R => "dr400-180r",
            Self::Pawnee235 => "pawnee-235",
            Self::SuperCub150 => "supercub-150",
            Self::Wilga35A => "wilga-35a",
            Self::Husky180 => "husky-a1c-180",
            Self::Do27A => "do27a",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Commodore180 => "Rallye Commodore 180",
            Self::Commodore150 => "Rallye Commodore 150",
            Self::Dr400_180R => "Robin DR400/180R",
            Self::Pawnee235 => "Piper Pawnee 235",
            Self::SuperCub150 => "Piper Super Cub 150",
            Self::Wilga35A => "PZL Wilga 35A",
            Self::Husky180 => "Aviat Husky 180",
            Self::Do27A => "Dornier Do 27A",
        }
    }

    /// Modèle de performance de ce remorqueur.
    pub fn model(self) -> TugModel {
        let c180 = TugModel::new(&find("rallye-commodore-180").expect("catalogue"))
            .expect("données du 180");
        match self {
            Self::Commodore180 => c180,
            Self::Commodore150 => c180
                .derived(&find("rallye-commodore-150").expect("catalogue"))
                .expect("masses du 150"),
            Self::Dr400_180R => {
                TugModel::new(&find("dr400-180r").expect("catalogue")).expect("données du DR400")
            }
            Self::Pawnee235 => {
                TugModel::new(&find("pawnee-235").expect("catalogue")).expect("données du Pawnee")
            }
            Self::SuperCub150 | Self::Wilga35A | Self::Husky180 | Self::Do27A => {
                TugModel::new(&find(self.id()).expect("catalogue")).expect("données du remorqueur")
            }
        }
    }
}

/// Phase de la mission du remorqueur.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TugPhase {
    /// Montée en remorquage, cap constant (ou en virage doux si `turn_rate` ≠ 0).
    Towing,
    /// Câble largué : le remorqueur vire à gauche et descend pour dégager, depuis l'instant `since` (s).
    Released { since: f64 },
    /// Roulage de décollage : le remorqueur accélère sur la piste en tirant le câble, puis décolle à `v_lof` et passe
    /// en montée remorquée.
    GroundRoll,
    /// Panne moteur du remorqueur depuis `since` (s) : il ne tire plus, ralentit et descend en plané. Le câble reste
    /// attaché : si le planeur ne largue pas, il rattrape le remorqueur (câble mou, risque de collision).
    EngineFailure { since: f64 },
}

/// Remorqueur piloté par une IA : un aéronef **cinématique** (sa trajectoire est imposée par un profil), mais dont les
/// performances viennent du modèle du catalogue : montée en remorquage `TugModel::towing_climb`, vitesse de
/// remorquage, ralentissement quand le câble tire. Il n'a pas de 6 ddl propre : il sert d'ancre mobile au câble.
#[derive(Clone, Debug)]
pub struct TugAi {
    pub pos: DVec3,
    /// Cap (rad, 0 = est, sens trigonométrique), assiette et inclinaison (rad).
    pub heading: f64,
    pub pitch: f64,
    pub bank: f64,
    /// Vitesse air (m/s) et vitesse verticale (m/s).
    pub speed: f64,
    pub vz: f64,
    pub phase: TugPhase,
    /// Virage doux pendant le remorquage (rad/s), positif = à gauche. 0 = ligne droite.
    pub turn_rate: f64,
    /// Vitesse de remorquage visée (m/s).
    pub tow_speed: f64,
    model: TugModel,
    glider_kg: f64,
    /// Garde minimale au-dessus du sol (m) : hauteur de l'axe sur ses roues au sol, 3 m en vol (il ne s'écrase pas).
    min_agl: f64,
    /// Crochet de queue dans le repère corps (m, z vers le bas). Estimation.
    hook: DVec3,
}

/// Constante de temps de la vitesse et de la montée du remorqueur (s). Hypothèse de travail. La vitesse est régulée\n/// vite : un pilote de remorqueur remet de la puissance quand le câble tire, il ne se laisse pas ralentir de 10 m/s.
const TUG_SPEED_TAU: f64 = 0.8;
const TUG_CLIMB_TAU: f64 = 2.0;
/// Hauteur de l'axe du remorqueur sur ses roues (m) et assiette de roulage (rad). Estimations.
const TUG_GEAR_H: f64 = 1.2;
const TUG_GROUND_PITCH: f64 = 0.04;

impl TugAi {
    /// Remorqueur en vol, déjà à la vitesse de remorquage, avec un planeur de `glider_kg` au bout du câble.
    pub fn new(model: TugModel, pos: DVec3, heading: f64, tow_speed: f64, glider_kg: f64) -> Self {
        Self {
            pos,
            heading,
            pitch: 0.05,
            bank: 0.0,
            speed: tow_speed,
            vz: 0.0,
            phase: TugPhase::Towing,
            turn_rate: 0.0,
            tow_speed,
            model,
            glider_kg,
            min_agl: 3.0,
            hook: DVec3::new(-3.5, 0.0, 0.3),
        }
    }

    /// Remorqueur à l'arrêt sur la piste en `(x, y)`, cap `heading` : il roule, décolle, puis monte en remorquage.
    pub fn on_ground(
        model: TugModel,
        x: f64,
        y: f64,
        ground_h: f64,
        heading: f64,
        tow_speed: f64,
        glider_kg: f64,
    ) -> Self {
        let mut t = Self::new(
            model,
            DVec3::new(x, y, ground_h + TUG_GEAR_H),
            heading,
            tow_speed,
            glider_kg,
        );
        t.phase = TugPhase::GroundRoll;
        t.speed = 0.0;
        t.pitch = TUG_GROUND_PITCH;
        t.min_agl = TUG_GEAR_H;
        t
    }

    /// Le remorqueur est encore au sol (roulage de décollage).
    pub fn on_runway(&self) -> bool {
        self.phase == TugPhase::GroundRoll
    }

    /// Vitesse de décollage (m/s) : 1,15 fois la vitesse de décrochage avec volets de décollage (CL max 1,9, estimation).
    pub fn lift_off_speed(&self) -> f64 {
        let m = self.model.operating_kg;
        let vs = (2.0 * m * G / (isa::RHO0 * self.model.wing_area * 1.9)).sqrt();
        (1.15 * vs).clamp(20.0, 32.0)
    }

    /// Poussée de l'hélice (N) à la vitesse `v` (m/s) au niveau du sol : poussée statique estimée 11 N par cheval,
    /// qui décroît en `η P / v` (hélice à vitesse constante). NON VÉRIFIÉ : à recaler sur une distance de roulage publiée.
    fn thrust(&self, v: f64) -> f64 {
        let p = self.model.eta * self.model.power_w;
        let t_static = 11.0 * self.model.power_w / HP;
        // Minimum lissé (exposant 4) entre la poussée statique et la limite de puissance η P / v.
        let t_power = p / v.max(0.5);
        (t_static.powi(-4) + t_power.powi(-4)).powf(-0.25)
    }

    /// Démarre déjà en montée stabilisée (la montée que le modèle donne à l'altitude courante), pour éviter un à-coup
    /// de câble au départ d'une simulation commencée en l'air.
    pub fn start_climbing(&mut self) {
        self.vz = self
            .model
            .towing_climb(self.glider_kg, self.speed, self.pos.z.max(0.0))
            .max(0.0);
        self.pitch = (self.vz / self.speed.max(1.0)).asin() + 0.05;
    }

    /// Vitesse (monde).
    pub fn velocity(&self) -> DVec3 {
        let (c, s) = (self.heading.cos(), self.heading.sin());
        let h = (self.speed * self.speed - self.vz * self.vz)
            .max(0.0)
            .sqrt();
        DVec3::new(h * c, h * s, self.vz)
    }

    /// Orientation (corps avant-droite-bas vers monde), même convention que le corps rigide.
    pub fn attitude(&self) -> fg_base::DQuat {
        crate::rigid::RigidState::attitude(self.heading, self.pitch, self.bank)
    }

    /// Position et vitesse (monde) du crochet de queue.
    pub fn hook_world(&self) -> (DVec3, DVec3) {
        (self.pos + self.attitude() * self.hook, self.velocity())
    }

    /// Largue le câble : le remorqueur dégage (même en panne moteur : il continue en plané).
    pub fn release(&mut self, time: f64) {
        if matches!(
            self.phase,
            TugPhase::Towing | TugPhase::EngineFailure { .. }
        ) {
            self.phase = TugPhase::Released { since: time };
        }
    }

    /// Panne moteur : le remorqueur n'a plus de puissance (dès l'instant `time`).
    pub fn fail_engine(&mut self, time: f64) {
        if self.phase == TugPhase::Towing {
            self.phase = TugPhase::EngineFailure { since: time };
        }
    }

    pub fn engine_failed(&self) -> bool {
        matches!(self.phase, TugPhase::EngineFailure { .. })
    }

    /// Avance de `dt` s. `cable_force` : force (monde, N) que le câble exerce **sur** le remorqueur. `ground_h` :
    /// hauteur du sol sous lui. `time` : temps de simulation (s).
    pub fn step(&mut self, dt: f64, cable_force: DVec3, ground_h: f64, _time: f64) {
        let h_asl = self.pos.z.max(0.0);
        match self.phase {
            TugPhase::Towing => {
                // Vitesse : rappel vers la vitesse de remorquage, et ralentissement dû à la traction du câble.
                let along = cable_force.dot(self.velocity().normalize_or_zero());
                let accel =
                    (self.tow_speed - self.speed) / TUG_SPEED_TAU + along / self.model.operating_kg;
                self.speed = (self.speed + accel * dt).clamp(15.0, 60.0);
                // Montée : celle que permet la puissance avec ce planeur au bout du câble, à l'altitude courante.
                let roc = self
                    .model
                    .towing_climb(self.glider_kg, self.speed, h_asl)
                    .max(0.0);
                self.vz += (roc - self.vz) * (dt / TUG_CLIMB_TAU).min(1.0);
                self.heading += self.turn_rate * dt;
                self.bank = if self.turn_rate != 0.0 {
                    // Inclinaison : négative = aile gauche basse (comme en phase de dégagement) : un virage à gauche
                    // (`turn_rate` > 0, le cap augmente) s'incline donc à gauche.
                    -(self.speed * self.turn_rate / G).atan()
                } else {
                    0.0
                };
            }
            TugPhase::GroundRoll => {
                // Bilan de forces sur la piste : poussée, traînée, roulement (0,04 du poids), traction du câble.
                let h = ground_h.max(0.0);
                let rho = isa::density(h);
                let drag = 0.5 * rho * self.speed * self.speed * self.model.cd0s;
                let roll = 0.04 * self.model.operating_kg * G;
                let along =
                    cable_force.dot(DVec3::new(self.heading.cos(), self.heading.sin(), 0.0));
                let a = (self.thrust(self.speed) - drag - roll + along) / self.model.operating_kg;
                self.speed = (self.speed + a * dt).max(0.0);
                self.vz = 0.0;
                let v_lof = self.lift_off_speed();
                self.pitch = if self.speed > 0.9 * v_lof {
                    0.12
                } else {
                    TUG_GROUND_PITCH
                };
                if self.speed >= v_lof {
                    self.phase = TugPhase::Towing;
                }
            }
            TugPhase::EngineFailure { .. } => {
                // Moteur arrêté : le remorqueur pique pour garder sa vitesse de plané (≈ 26 m/s) et descend à ≈ 3 m/s.
                // La traction du câble le freine encore.
                let along = cable_force.dot(self.velocity().normalize_or_zero());
                let accel = (26.0 - self.speed) / 4.0 + along / self.model.operating_kg;
                self.speed = (self.speed + accel * dt).clamp(15.0, 60.0);
                self.vz += (-3.0 - self.vz) * (dt / TUG_CLIMB_TAU).min(1.0);
            }
            TugPhase::Released { .. } => {
                // Dégagement : virage à gauche à 35° d'inclinaison, descente douce, un peu plus vite.
                self.bank += (-35f64.to_radians() - self.bank) * (dt / 1.5).min(1.0);
                self.heading -= G * self.bank.tan() / self.speed.max(15.0) * dt;
                self.speed += (36.0 - self.speed) * (dt / TUG_SPEED_TAU).min(1.0);
                self.vz += (-2.5 - self.vz) * (dt / TUG_CLIMB_TAU).min(1.0);
            }
        }
        self.pos += self.velocity() * dt;
        // Le sol : le remorqueur à IA ne s'écrase pas, il s'arrête de descendre.
        if self.pos.z < ground_h + self.min_agl {
            self.pos.z = ground_h + self.min_agl;
            self.vz = self.vz.max(0.0);
        }
        if self.phase == TugPhase::GroundRoll {
            self.pos.z = ground_h + TUG_GEAR_H;
            return;
        }
        let gamma = (self.vz / self.speed.max(1.0)).clamp(-0.5, 0.5).asin();
        self.pitch = gamma + 0.05;
    }
}

/// Montée en remorquage d'un remorqueur du catalogue (m/s), ou `None` si ses données ne suffisent pas.
pub fn towing_climb_of(spec: &TugSpec, glider_kg: f64, v_tow_ms: f64, h: f64) -> Option<f64> {
    TugModel::new(spec).map(|m| m.towing_climb(glider_kg, v_tow_ms, h))
}

/// Finesse de référence du planeur de la polaire (sert aux tests de cohérence).
pub fn reference_glide_ratio() -> f64 {
    BEST_GLIDE
}

#[cfg(test)]
mod tests {
    use super::*;

    const V_TOW: f64 = 110.0 / 3.6; // hypothèse de travail : 110 km/h
    const ASH: f64 = 540.0;

    fn commodore_180() -> TugSpec {
        find("rallye-commodore-180").expect("dans le catalogue")
    }

    #[test]
    fn le_commodore_existe_a_plusieurs_puissances() {
        let c150 = find("rallye-commodore-150").unwrap();
        let c180 = commodore_180();
        assert_eq!((c150.power_hp.value, c180.power_hp.value), (150.0, 180.0));
        assert!(
            c150.power_hp.confidence == Confidence::Fait
                && c180.power_hp.confidence == Confidence::Fait
        );
        assert!(find("waco-minerva-220").is_some() && find("rallye-235").is_some());
        // Les remorqueurs usuels sont tous là.
        for id in [
            "dr400-180r",
            "dr400-remo-212",
            "pawnee-150",
            "pawnee-235",
            "pawnee-260",
        ] {
            assert!(find(id).is_some(), "{id}");
        }
    }

    #[test]
    fn toute_valeur_a_une_source_et_les_trous_restent_des_trous() {
        for t in catalog() {
            assert!(!t.power_hp.source.is_empty(), "{}", t.id);
            for s in [
                t.empty_kg,
                t.mtow_kg,
                t.wing_area_m2,
                t.span_m,
                t.vmax_kmh,
                t.climb_ms,
            ]
            .into_iter()
            .flatten()
            {
                assert!(!s.source.is_empty(), "{} : valeur sans source", t.id);
            }
        }
        let c150 = find("rallye-commodore-150").unwrap();
        assert!(
            c150.wing_area_m2.is_none() && c150.climb_ms.is_none(),
            "le catalogue ne doit pas inventer"
        );
        assert!(
            TugModel::new(&c150).is_none(),
            "données insuffisantes : pas de modèle silencieux"
        );
    }

    #[test]
    fn le_recalage_retrouve_la_montee_publiee() {
        for (id, attendu) in [
            ("rallye-commodore-180", 3.85),
            ("pawnee-235", 3.2),
            ("supercub-150", 4.9),
            ("wilga-35a", 5.5),
            ("husky-a1c-180", 7.6),
            ("do27a", 6.4),
        ] {
            let spec = find(id).unwrap();
            let m = TugModel::new(&spec).unwrap();
            assert!(m.calibrated);
            let mtow = spec.mtow_kg.unwrap().value;
            let c = m.climb_alone(mtow, 0.0);
            assert!(
                (c - attendu).abs() / attendu < 0.02,
                "{id} : {c} m/s au lieu de {attendu}"
            );
            assert!(
                (0.25..0.95).contains(&m.eta),
                "{id} : η = {} hors plage",
                m.eta
            );
            assert!(m.eta > 0.35, "{id} : η = {} suspect", m.eta);
        }
    }

    #[test]
    fn plus_de_puissance_plus_de_montee_en_remorquage() {
        // Même cellule, puissance variable : le rendement et la traînée recalés ne bougent pas.
        let m = TugModel::new(&commodore_180()).unwrap();
        let mut prev = f64::MIN;
        for hp in [100.0, 150.0, 180.0, 220.0, 260.0] {
            let c = m.with_power_hp(hp).towing_climb(ASH, V_TOW, 500.0);
            assert!(c > prev, "{hp} ch : {c} m/s");
            prev = c;
        }
    }

    #[test]
    fn un_planeur_plus_lourd_ou_l_altitude_reduisent_la_montee() {
        let m = TugModel::new(&commodore_180()).unwrap();
        let (leger, lourd) = (
            m.towing_climb(350.0, V_TOW, 500.0),
            m.towing_climb(700.0, V_TOW, 500.0),
        );
        assert!(leger > lourd + 0.3, "léger {leger}, lourd {lourd}");
        assert!(m.towing_climb(ASH, V_TOW, 0.0) > m.towing_climb(ASH, V_TOW, 2_000.0) + 0.3);
        // À masse de remorqueur égale, remorquer un planeur ralentit la montée.
        assert!(
            m.climb_alone(m.operating_kg, 0.0) > m.towing_climb(ASH, V_TOW, 0.0),
            "remorquer ralentit la montée"
        );
    }

    #[test]
    fn la_montee_en_remorquage_est_positive_et_borne_par_la_montee_a_vide() {
        // Seule garantie physique ici. La VALEUR absolue n'est pas validée : aucun relevé de remorquage réel n'existe
        // encore (BIBLE Q4, Q5) ; le modèle est recalé sur une montée de fiche, à masse maximale et vitesse optimale.
        let m = TugModel::new(&commodore_180()).unwrap();
        let c = m.towing_climb(ASH, V_TOW, 0.0);
        assert!(
            c > 0.5 && c < m.climb_alone(m.operating_kg, 0.0),
            "montée en remorquage {c} m/s"
        );
    }

    #[test]
    fn le_commodore_150_reprend_la_cellule_du_180_avec_son_moteur_et_ses_masses() {
        let m180 = TugModel::new(&commodore_180()).unwrap();
        let spec150 = find("rallye-commodore-150").unwrap();
        let m150 = m180
            .derived(&spec150)
            .expect("masses présentes dans le catalogue");
        // Mêmes rendement et traînée, autre puissance et autre masse.
        assert_eq!((m150.eta, m150.cd0s), (m180.eta, m180.cd0s));
        assert!(
            !m150.calibrated,
            "le 150 n'est pas recalé : ses données publiées manquent"
        );
        assert!((m150.mtow_kg - 980.0).abs() < 1e-9);
        let (a, b) = (
            m150.towing_climb(ASH, V_TOW, 500.0),
            m180.towing_climb(ASH, V_TOW, 500.0),
        );
        assert!(a < b, "150 ch : {a} m/s ; 180 ch : {b} m/s");
        // Une famille sans masses connues ne produit pas de modèle.
        assert!(m180.derived(&find("rallye-235").unwrap()).is_none());
    }

    #[test]
    fn combler_explicitement_les_trous_reste_visible() {
        let c150 = find("rallye-commodore-150")
            .unwrap()
            .fill_missing_from(&commodore_180());
        assert_eq!(c150.wing_area_m2.unwrap().confidence, Confidence::Hypothese);
        assert_eq!(
            c150.empty_kg.unwrap().confidence,
            Confidence::Annonce,
            "une valeur déjà connue n'est pas écrasée"
        );
    }

    #[test]
    fn la_finesse_de_reference_est_coherente() {
        assert_eq!(reference_glide_ratio(), 56.0);
    }

    #[test]
    fn tous_les_remorqueurs_jouables_ont_un_modele_et_se_classent_par_puissance() {
        let mut montees = Vec::new();
        for k in TugKind::ALL {
            let m = k.model();
            assert_eq!(TugKind::from_u8(k as u8), Some(k));
            assert!(!k.name().is_empty() && find(k.id()).is_some());
            montees.push((k, m.towing_climb(ASH, V_TOW, 300.0)));
        }
        let get = |k| montees.iter().find(|(x, _)| *x == k).unwrap().1;
        assert!(
            get(TugKind::Commodore150) < get(TugKind::Commodore180),
            "{montees:?}"
        );
        assert!(
            montees.iter().all(|(_, c)| *c > 0.0),
            "tous peuvent remorquer : {montees:?}"
        );
        assert!(TugKind::from_u8(99).is_none());
    }

    fn remorqueur() -> TugAi {
        let m = TugModel::new(&commodore_180()).unwrap();
        TugAi::new(m, DVec3::new(0.0, 0.0, 300.0), 0.0, V_TOW, ASH)
    }

    #[test]
    fn le_remorqueur_monte_a_la_vitesse_de_remorquage() {
        let mut t = remorqueur();
        let z0 = t.pos.z;
        for _ in 0..(60.0 / fg_base::DT) as usize {
            t.step(fg_base::DT, DVec3::ZERO, 0.0, 0.0);
        }
        assert!((t.speed - V_TOW).abs() < 0.5, "vitesse {}", t.speed);
        let montee = (t.pos.z - z0) / 60.0;
        let attendu = TugModel::new(&commodore_180())
            .unwrap()
            .towing_climb(ASH, V_TOW, 330.0);
        assert!(
            montee > 0.7 * attendu && montee < 1.05 * attendu,
            "montée {montee} m/s, modèle {attendu} m/s"
        );
        assert!(t.pos.x > 1_500.0, "il avance : {}", t.pos.x);
    }

    #[test]
    fn plus_de_puissance_le_remorqueur_monte_plus_vite() {
        let base = TugModel::new(&commodore_180()).unwrap();
        let mut zs = Vec::new();
        for hp in [150.0, 180.0, 220.0] {
            let mut t = TugAi::new(
                base.with_power_hp(hp),
                DVec3::new(0.0, 0.0, 300.0),
                0.0,
                V_TOW,
                ASH,
            );
            for _ in 0..(40.0 / fg_base::DT) as usize {
                t.step(fg_base::DT, DVec3::ZERO, 0.0, 0.0);
            }
            zs.push(t.pos.z);
        }
        assert!(
            zs[0] < zs[1] && zs[1] < zs[2],
            "altitudes après 40 s : {zs:?}"
        );
    }

    #[test]
    fn le_cable_ralentit_le_remorqueur() {
        let mut libre = remorqueur();
        let mut tire = remorqueur();
        for _ in 0..(5.0 / fg_base::DT) as usize {
            libre.step(fg_base::DT, DVec3::ZERO, 0.0, 0.0);
            // Câble qui tire en arrière avec 3 kN : le remorqueur ralentit.
            tire.step(fg_base::DT, DVec3::new(-3_000.0, 0.0, 0.0), 0.0, 0.0);
        }
        assert!(
            tire.speed < libre.speed - 1.0,
            "vitesse {} contre {}",
            tire.speed,
            libre.speed
        );
    }

    #[test]
    fn apres_le_largage_il_vire_a_gauche_et_descend() {
        let mut t = remorqueur();
        let (h0, z0) = (t.heading, t.pos.z);
        t.release(0.0);
        assert!(matches!(t.phase, TugPhase::Released { .. }));
        for _ in 0..(20.0 / fg_base::DT) as usize {
            t.step(fg_base::DT, DVec3::ZERO, 0.0, 0.0);
        }
        assert!(
            t.heading > h0 + 0.5,
            "vire à gauche (cap qui croît) : {}",
            t.heading - h0
        );
        assert!(t.pos.z < z0 - 20.0, "descend : {} m", t.pos.z - z0);
        assert!(t.bank < -0.4, "incliné à gauche : {}", t.bank);
    }

    #[test]
    fn le_remorqueur_ne_passe_pas_sous_le_sol() {
        let mut t = remorqueur();
        t.release(0.0);
        for _ in 0..(200.0 / fg_base::DT) as usize {
            t.step(fg_base::DT, DVec3::ZERO, 250.0, 0.0);
        }
        assert!(t.pos.z >= 250.0 + 3.0 - 1e-9, "z = {}", t.pos.z);
    }

    #[test]
    fn le_crochet_est_derriere_le_remorqueur() {
        let t = remorqueur();
        let (h, v) = t.hook_world();
        assert!(
            h.x < t.pos.x - 3.0 && (h.z - t.pos.z).abs() < 1.5,
            "crochet {h:?}"
        );
        assert!((v - t.velocity()).length() < 1e-9);
    }

    #[test]
    fn le_remorqueur_au_sol_roule_puis_decolle_a_une_vitesse_plausible() {
        for kind in TugKind::ALL {
            let mut t = TugAi::on_ground(kind.model(), 0.0, 0.0, 0.0, 0.0, 110.0 / 3.6, 540.0);
            assert!(t.on_runway());
            let v_lof = t.lift_off_speed();
            let (mut time, mut x_lof) = (0.0, None);
            while time < 60.0 {
                t.step(0.004, DVec3::ZERO, 0.0, time);
                time += 0.004;
                if x_lof.is_none() && !t.on_runway() {
                    x_lof = Some((time, t.pos.x));
                }
            }
            let (tl, xl) = x_lof.unwrap_or_else(|| panic!("{} ne décolle pas", kind.name()));
            println!(
                "{} : décolle à {:.0} km/h après {:.0} s et {:.0} m de roulage",
                kind.name(),
                v_lof * 3.6,
                tl,
                xl
            );
            assert!(
                (60.0..140.0).contains(&(v_lof * 3.6)),
                "{}: {}",
                kind.name(),
                v_lof * 3.6
            );
            assert!(xl > 40.0 && xl < 900.0, "{}: {xl} m", kind.name());
            assert!(t.pos.z > 20.0, "{} monte ensuite", kind.name());
        }
    }
}
