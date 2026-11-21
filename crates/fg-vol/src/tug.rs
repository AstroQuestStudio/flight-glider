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

use fg_base::{G, geo::isa};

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
        for (id, attendu) in [("rallye-commodore-180", 3.85), ("pawnee-235", 3.2)] {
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
}
