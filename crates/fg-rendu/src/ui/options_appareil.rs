//! Options de configuration d'un appareil, telles que le hangar les propose : seules celles que l'appareil possède
//! existent (`Option` ou liste vide = l'option n'est pas affichée).
//!
//! Point de branchement du lot L3 (SDK d'appareils) : `Capacites` (train, volets, aérofreins, ballast d'eau et de queue,
//! moteur, crochets) et `Configurations` (envergures, winglets, masses, plage de centrage, vitesses) alimentent cette
//! structure. Tant que L3 n'est pas fusionné, `pour` la remplit avec ce que les manifestes `aircraft.toml` du dépôt
//! donnent (masse maximale, ballast d'eau, envergure, finesse) ; winglets, envergures multiples, centrage, masse du pilote,
//! immatriculation et tableau de bord restent absents plutôt qu'inventés.
//! Le jour où L3 est là, seul le corps de `pour` change : le hangar lit uniquement `OptionsAppareil`.

use crate::menu_data::{GliderKind, GliderLivery};
use fg_sim::fg_vol::sdk::{AircraftManifest, parse_manifest_toml};

#[derive(Clone, Debug, PartialEq)]
pub struct Plage {
    pub min: f32,
    pub max: f32,
    pub pas: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Choix {
    pub id: String,
    pub libelle: String,
}

/// Tout ce que le hangar peut afficher pour un appareil.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OptionsAppareil {
    pub nom: String,
    pub type_appareil: Option<String>,
    /// Fiche : envergure, masse maximale, finesse maximale.
    pub envergure_m: Option<f64>,
    pub masse_max_kg: Option<f64>,
    pub finesse_max: Option<f64>,
    /// Envergures disponibles (affiché seulement s'il y en a plusieurs).
    pub envergures: Vec<Choix>,
    /// L'appareil existe avec ou sans winglets.
    pub winglets: bool,
    /// Capacité maximale du ballast d'eau (kg) : absent si l'appareil n'en a pas.
    pub ballast_eau_max_kg: Option<f32>,
    /// Plage de masse du pilote (kg).
    pub masse_pilote: Option<Plage>,
    /// Plage de centrage (m derrière le repère de référence).
    pub centrage: Option<Plage>,
    /// Immatriculation modifiable.
    pub immatriculation: bool,
    /// Variantes de tableau de bord.
    pub tableaux_de_bord: Vec<Choix>,
    pub liverees: Vec<GliderLivery>,
    /// Le modèle 3D et la polaire sont provisoires (à dire sans détour).
    pub provisoire: bool,
    /// Provenance des données de la fiche.
    pub source: String,
}

impl OptionsAppareil {
    /// Gradins de ballast proposés (kg) : vide, moitié, plein.
    pub fn gradins_ballast(&self) -> Vec<u32> {
        match self.ballast_eau_max_kg {
            Some(m) if m > 0.0 => {
                let m = m.round() as u32;
                vec![0, (m / 2 / 5) * 5, m]
            }
            _ => Vec::new(),
        }
    }
}

fn manifeste(kind: GliderKind) -> Option<AircraftManifest> {
    let src = match kind {
        GliderKind::Ask21 => include_str!("../../../../assets/aircraft/ask21/aircraft.toml"),
        GliderKind::Dg101g => include_str!("../../../../assets/aircraft/dg101g/aircraft.toml"),
        GliderKind::Asw20 => include_str!("../../../../assets/aircraft/asw20/aircraft.toml"),
        GliderKind::Ash31Mi => include_str!("../../../../assets/aircraft/ash31/aircraft.toml"),
    };
    parse_manifest_toml(src).ok()
}

fn type_de(kind: GliderKind) -> &'static str {
    match kind {
        GliderKind::Ask21 => "Planeur biplace d'école",
        GliderKind::Dg101g => "Planeur monoplace, classe standard",
        GliderKind::Asw20 => "Planeur monoplace, classe 15 m",
        GliderKind::Ash31Mi => "Motoplaneur monoplace, 21 m",
    }
}

/// Options de l'appareil. C'est ici que L3 se branche (`Capacites`, `Configurations`).
pub fn pour(kind: GliderKind) -> OptionsAppareil {
    let mut o = OptionsAppareil {
        nom: kind
            .label()
            .split(" (")
            .next()
            .unwrap_or("")
            .replace(" [PROTOTYPE]", ""),
        type_appareil: Some(type_de(kind).to_string()),
        liverees: GliderLivery::ALL.to_vec(),
        provisoire: kind.is_prototype(),
        ..Default::default()
    };
    if let Some(m) = manifeste(kind) {
        o.nom = m
            .name
            .strip_prefix("Schleicher ")
            .or_else(|| m.name.strip_prefix("Glaser-Dirks "))
            .unwrap_or(&m.name)
            .to_string();
        o.envergure_m = Some(m.wingspan_m);
        o.masse_max_kg = Some(m.mtow_kg);
        o.finesse_max = (m.best_glide_ratio > 0.0).then_some(m.best_glide_ratio);
        o.ballast_eau_max_kg =
            (m.water_ballast_max_kg > 0.0).then_some(m.water_ballast_max_kg as f32);
        o.source = format!(
            "Manifeste d'appareil du dépôt ({:?}) · {}",
            m.fidelity, m.polar_source
        );
    } else {
        o.source = "inconnu".into();
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn l_ask21_n_a_pas_de_ballast_d_eau_et_l_ash31_en_a() {
        let a = pour(GliderKind::Ask21);
        assert!(a.ballast_eau_max_kg.is_none());
        assert!(a.gradins_ballast().is_empty());
        let b = pour(GliderKind::Ash31Mi);
        assert_eq!(b.ballast_eau_max_kg, Some(140.0));
        assert_eq!(b.gradins_ballast(), vec![0, 70, 140]);
    }

    #[test]
    fn les_options_absentes_ne_sont_pas_inventees() {
        for k in GliderKind::ALL {
            let o = pour(k);
            assert!(!o.nom.is_empty());
            assert!(o.envergure_m.is_some());
            assert!(o.winglets == false && o.envergures.is_empty());
            assert!(o.centrage.is_none() && o.masse_pilote.is_none());
            assert!(!o.immatriculation && o.tableaux_de_bord.is_empty());
        }
    }

    #[test]
    fn la_fiche_donne_la_masse_et_l_envergure_des_manifestes() {
        let o = pour(GliderKind::Ask21);
        assert_eq!(o.envergure_m, Some(17.0));
        assert_eq!(o.masse_max_kg, Some(600.0));
        assert!(o.provisoire == false);
        assert!(pour(GliderKind::Asw20).provisoire);
    }
}
