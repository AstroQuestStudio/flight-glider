//! Aircraft SDK & validateur de fidélité (NG-04 & NG-10).
//!
//! Définit un manifeste normalisé (`aircraft.toml`) strictement en unités **SI** (m, kg, s, rad, m², N)
//! séparant explicitement le modèle 3D, le rig de gouvernes/commandes, les masses, le modèle de vol
//! et le niveau de fidélité documentaire (`Constructeur`, `Mesure`, `Estime`, `Inconnu`).
//!
//! **Outil non homologué :** aucune valeur ici ne certifie un comportement réel sans validation
//! documentaire et essais comparatifs avec instructeurs.

use std::collections::HashMap;

/// Catégorie d'aéronef dans le SDK.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AircraftCategory {
    Glider,
    Motorglider,
    Towplane,
}

impl AircraftCategory {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "glider" | "planeur" => Some(Self::Glider),
            "motorglider" | "motoplaneur" => Some(Self::Motorglider),
            "towplane" | "remorqueur" => Some(Self::Towplane),
            _ => None,
        }
    }
}

/// Niveau de fidélité documentaire explicite (NG-10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FidelityLevel {
    /// Valeur issue d'un manuel de vol / fiche de navigabilité / constructeur identifiée.
    Constructeur,
    /// Valeur issue de mesures terrain (traces IGC, relevés poids/balourd, photogrammétrie).
    Mesure,
    /// Ordre de grandeur déduit par calcul (Helmbold, CFD simple, modèle libre FlightGear).
    Estime,
    /// Donnée absente ou non encore renseignée.
    Inconnu,
}

impl FidelityLevel {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "constructeur" | "manufacturer" => Some(Self::Constructeur),
            "mesure" | "measured" => Some(Self::Mesure),
            "estime" | "estimated" => Some(Self::Estime),
            "inconnu" | "unknown" => Some(Self::Inconnu),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Constructeur => "Constructeur",
            Self::Mesure => "Mesure",
            Self::Estime => "Estime",
            Self::Inconnu => "Inconnu",
        }
    }
}

/// Provenance et licence d'un pack aéronef.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Provenance {
    pub source_url: String,
    pub upstream_commit: String,
    pub license_spdx: String,
    pub attribution: String,
    pub status: String,
}

/// Pivot articulé nommé dans le maillage / rig (axes corps : +X avant, +Y droite, +Z bas).
#[derive(Clone, Debug, PartialEq)]
pub struct PivotSpec {
    pub name: String,
    pub role: String,
    pub axis: [f64; 3],
    pub min_deg: f64,
    pub max_deg: f64,
}

/// Monture d'instrument nommé dans le cockpit.
#[derive(Clone, Debug, PartialEq)]
pub struct InstrumentSpec {
    pub name: String,
    pub kind: String,
    pub unit: String,
    pub scale_min: f64,
    pub scale_max: f64,
}

/// Niveau de détail 3D du pack.
#[derive(Clone, Debug, PartialEq)]
pub struct LodSpec {
    pub level: u8,
    pub max_dist_m: f64,
    pub source_mesh: String,
}

/// Manifeste complet SDK d'un aéronef (`aircraft.toml`).
#[derive(Clone, Debug, PartialEq)]
pub struct AircraftManifest {
    pub schema: u32,
    pub id: String,
    pub name: String,
    pub category: AircraftCategory,
    pub units: String,
    pub axis_convention: String,
    pub certified: bool,
    pub allow_validated_training: bool,
    pub fidelity: FidelityLevel,
    pub provenance: Provenance,
    pub exterior_mesh: String,
    pub cockpit_mesh: Option<String>,
    pub empty_kg: f64,
    pub pilot_min_kg: f64,
    pub pilot_max_kg: f64,
    pub mtow_kg: f64,
    pub water_ballast_max_kg: f64,
    pub wingspan_m: f64,
    pub wing_area_m2: f64,
    pub mac_m: f64,
    pub cg_ref_m: [f64; 3],
    pub nose_hook_m: Option<[f64; 3]>,
    pub cg_hook_m: Option<[f64; 3]>,
    pub wingtip_left_m: [f64; 3],
    pub wingtip_right_m: [f64; 3],
    pub best_glide_ratio: f64,
    pub best_glide_speed_ms: f64,
    pub min_sink_ms: f64,
    pub min_sink_speed_ms: f64,
    pub v_stall_ms: f64,
    pub v_ne_ms: f64,
    pub polar_source: String,
    pub polar_fidelity: FidelityLevel,
    pub pivots: Vec<PivotSpec>,
    pub instruments: Vec<InstrumentSpec>,
    pub lods: Vec<LodSpec>,
    pub unknowns: Vec<String>,
}

fn unquote(v: &str) -> String {
    let t = v.trim();
    if let Some(s) = t.strip_prefix('"').and_then(|r| r.strip_suffix('"')) {
        s.to_string()
    } else {
        t.to_string()
    }
}

fn parse_vec3(v: &str) -> Result<[f64; 3], String> {
    let inner = v
        .trim()
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .ok_or_else(|| format!("vecteur [x, y, z] attendu : {v}"))?;
    let parts: Vec<f64> = inner
        .split(',')
        .map(|p| p.trim().parse::<f64>().map_err(|e| e.to_string()))
        .collect::<Result<_, _>>()?;
    if parts.len() != 3 {
        return Err(format!("3 composantes attendues : {v}"));
    }
    Ok([parts[0], parts[1], parts[2]])
}

fn parse_string_list(v: &str) -> Result<Vec<String>, String> {
    let inner = v
        .trim()
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .ok_or_else(|| format!("liste [...] attendue : {v}"))?;
    if inner.trim().is_empty() {
        return Ok(Vec::new());
    }
    Ok(inner.split(',').map(unquote).collect())
}

fn parse_bool(v: &str) -> Result<bool, String> {
    match v.trim() {
        "true" => Ok(true),
        "false" => Ok(false),
        other => Err(format!("booléen attendu : {other}")),
    }
}

fn strip_inline_comment(line: &str) -> &str {
    let mut in_quotes = false;
    for (idx, ch) in line.char_indices() {
        match ch {
            '"' => in_quotes = !in_quotes,
            '#' if !in_quotes => return &line[..idx],
            _ => {}
        }
    }
    line
}

/// Analyse un manifeste `aircraft.toml` (sous-ensemble TOML strict : tables simples + `[[array]]`).
pub fn parse_manifest_toml(src: &str) -> Result<AircraftManifest, String> {
    let mut root_kv: HashMap<String, String> = HashMap::new();
    let mut sections: HashMap<String, HashMap<String, String>> = HashMap::new();
    let mut arrays: HashMap<String, Vec<HashMap<String, String>>> = HashMap::new();

    #[derive(Clone, Debug)]
    enum Target {
        Root,
        Section(String),
        ArrayItem(String, usize),
    }
    let mut cur = Target::Root;

    for (line_no, raw) in src.lines().enumerate() {
        let line = strip_inline_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if let Some(arr) = line.strip_prefix("[[").and_then(|s| s.strip_suffix("]]")) {
            let name = arr.trim().to_string();
            let list = arrays.entry(name.clone()).or_default();
            list.push(HashMap::new());
            cur = Target::ArrayItem(name, list.len() - 1);
            continue;
        }
        if let Some(sec) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let name = sec.trim().to_string();
            sections.entry(name.clone()).or_default();
            cur = Target::Section(name);
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            return Err(format!("ligne {} invalide : {line}", line_no + 1));
        };
        let key = k.trim().to_string();
        let val = v.trim().to_string();
        match &cur {
            Target::Root => {
                root_kv.insert(key, val);
            }
            Target::Section(sec) => {
                sections.get_mut(sec).unwrap().insert(key, val);
            }
            Target::ArrayItem(arr, idx) => {
                arrays.get_mut(arr).unwrap()[*idx].insert(key, val);
            }
        }
    }

    let get_s = |map: Option<&HashMap<String, String>>, k: &str| -> Result<String, String> {
        map.and_then(|m| m.get(k))
            .map(|v| unquote(v))
            .ok_or_else(|| format!("champ manquant : {k}"))
    };
    let get_f = |map: Option<&HashMap<String, String>>, k: &str| -> Result<f64, String> {
        let s = map
            .and_then(|m| m.get(k))
            .ok_or_else(|| format!("champ numérique manquant : {k}"))?;
        s.trim()
            .parse::<f64>()
            .map_err(|e| format!("nombre invalide pour {k} ({s}): {e}"))
    };

    let meta = Some(&root_kv);
    let prov_m = sections.get("provenance");
    let mass_m = sections.get("masses");
    let geom_m = sections.get("geometry");
    let polar_m = sections.get("polars");
    let mesh_m = sections.get("meshes");

    let mut pivots = Vec::new();
    for item in arrays.get("pivots").into_iter().flatten() {
        let m = Some(item);
        pivots.push(PivotSpec {
            name: get_s(m, "name")?,
            role: get_s(m, "role")?,
            axis: parse_vec3(
                item.get("axis")
                    .ok_or_else(|| "axis manquant dans [[pivots]]".to_string())?,
            )?,
            min_deg: get_f(m, "min_deg")?,
            max_deg: get_f(m, "max_deg")?,
        });
    }

    let mut instruments = Vec::new();
    for item in arrays.get("instruments").into_iter().flatten() {
        let m = Some(item);
        instruments.push(InstrumentSpec {
            name: get_s(m, "name")?,
            kind: get_s(m, "kind")?,
            unit: get_s(m, "unit")?,
            scale_min: get_f(m, "scale_min")?,
            scale_max: get_f(m, "scale_max")?,
        });
    }

    let mut lods = Vec::new();
    for item in arrays.get("lods").into_iter().flatten() {
        let m = Some(item);
        let level = get_f(m, "level")? as u8;
        lods.push(LodSpec {
            level,
            max_dist_m: get_f(m, "max_dist_m")?,
            source_mesh: get_s(m, "source_mesh")?,
        });
    }

    let nose_hook_m = geom_m
        .and_then(|g| g.get("nose_hook_m"))
        .map(|v| parse_vec3(v))
        .transpose()?;
    let cg_hook_m = geom_m
        .and_then(|g| g.get("cg_hook_m"))
        .map(|v| parse_vec3(v))
        .transpose()?;
    let unknowns = match root_kv.get("unknowns") {
        Some(v) => parse_string_list(v)?,
        None => Vec::new(),
    };

    Ok(AircraftManifest {
        schema: get_f(meta, "schema")? as u32,
        id: get_s(meta, "id")?,
        name: get_s(meta, "name")?,
        category: AircraftCategory::parse(&get_s(meta, "category")?)
            .ok_or_else(|| "category invalide".to_string())?,
        units: get_s(meta, "units")?,
        axis_convention: get_s(meta, "axis_convention")?,
        certified: parse_bool(
            root_kv
                .get("certified")
                .ok_or_else(|| "champ certified manquant".to_string())?,
        )?,
        allow_validated_training: parse_bool(
            root_kv
                .get("allow_validated_training")
                .ok_or_else(|| "champ allow_validated_training manquant".to_string())?,
        )?,
        fidelity: FidelityLevel::parse(&get_s(meta, "fidelity")?)
            .ok_or_else(|| "fidelity invalide".to_string())?,
        provenance: Provenance {
            source_url: get_s(prov_m, "source_url")?,
            upstream_commit: get_s(prov_m, "upstream_commit")?,
            license_spdx: get_s(prov_m, "license_spdx")?,
            attribution: get_s(prov_m, "attribution")?,
            status: get_s(prov_m, "status")?,
        },
        exterior_mesh: get_s(mesh_m, "exterior")?,
        cockpit_mesh: mesh_m.and_then(|m| m.get("cockpit")).map(|s| unquote(s)),
        empty_kg: get_f(mass_m, "empty_kg")?,
        pilot_min_kg: get_f(mass_m, "pilot_min_kg")?,
        pilot_max_kg: get_f(mass_m, "pilot_max_kg")?,
        mtow_kg: get_f(mass_m, "mtow_kg")?,
        water_ballast_max_kg: get_f(mass_m, "water_ballast_max_kg")?,
        wingspan_m: get_f(geom_m, "wingspan_m")?,
        wing_area_m2: get_f(geom_m, "wing_area_m2")?,
        mac_m: get_f(geom_m, "mac_m")?,
        cg_ref_m: parse_vec3(
            geom_m
                .and_then(|g| g.get("cg_ref_m"))
                .ok_or_else(|| "cg_ref_m manquant".to_string())?,
        )?,
        nose_hook_m,
        cg_hook_m,
        wingtip_left_m: parse_vec3(
            geom_m
                .and_then(|g| g.get("wingtip_left_m"))
                .ok_or_else(|| "wingtip_left_m manquant".to_string())?,
        )?,
        wingtip_right_m: parse_vec3(
            geom_m
                .and_then(|g| g.get("wingtip_right_m"))
                .ok_or_else(|| "wingtip_right_m manquant".to_string())?,
        )?,
        best_glide_ratio: get_f(polar_m, "best_glide_ratio")?,
        best_glide_speed_ms: get_f(polar_m, "best_glide_speed_ms")?,
        min_sink_ms: get_f(polar_m, "min_sink_ms")?,
        min_sink_speed_ms: get_f(polar_m, "min_sink_speed_ms")?,
        v_stall_ms: get_f(polar_m, "v_stall_ms")?,
        v_ne_ms: get_f(polar_m, "v_ne_ms")?,
        polar_source: get_s(polar_m, "source")?,
        polar_fidelity: FidelityLevel::parse(&get_s(polar_m, "fidelity")?)
            .ok_or_else(|| "polar fidelity invalide".to_string())?,
        pivots,
        instruments,
        lods,
        unknowns,
    })
}

/// Valide les invariants physiques, géométriques, SI et de licence d'un manifeste SDK.
pub fn validate_manifest(m: &AircraftManifest) -> Result<(), Vec<String>> {
    let mut errs = Vec::new();
    if m.schema < 1 {
        errs.push("schema doit être >= 1".into());
    }
    if m.id.trim().is_empty() || m.name.trim().is_empty() {
        errs.push("id et name obligatoires".into());
    }
    if m.units != "SI" {
        errs.push(format!("units doit être 'SI' (reçu '{}')", m.units));
    }
    if m.certified {
        errs.push("outil non homologué : certified doit rester false".into());
    }
    if m.provenance.license_spdx.trim().is_empty() || m.provenance.source_url.trim().is_empty() {
        errs.push("provenance.license_spdx et provenance.source_url obligatoires".into());
    }
    if m.empty_kg <= 0.0 || m.empty_kg + m.pilot_min_kg > m.mtow_kg {
        errs.push("masses incohérentes (empty_kg + pilot_min_kg > mtow_kg)".into());
    }
    if m.pilot_min_kg <= 0.0 || m.pilot_max_kg < m.pilot_min_kg {
        errs.push("bornes pilot_min_kg / pilot_max_kg invalides".into());
    }
    if m.water_ballast_max_kg < 0.0 {
        errs.push("water_ballast_max_kg négatif".into());
    }
    if m.wingspan_m <= 2.0 || m.wing_area_m2 <= 1.0 || m.mac_m <= 0.1 {
        errs.push("géométrie alaire SI invalide".into());
    }
    let tip_span = (m.wingtip_right_m[1] - m.wingtip_left_m[1]).abs();
    if (tip_span - m.wingspan_m).abs() > 1.5 {
        errs.push(format!(
            "écart entre bouts d'aile ({tip_span:.2} m) et wingspan_m ({:.2} m) > 1,5 m",
            m.wingspan_m
        ));
    }
    if m.nose_hook_m.is_none() && m.cg_hook_m.is_none() && m.category != AircraftCategory::Towplane
    {
        errs.push("au moins un crochet (nez ou CG) requis pour un planeur".into());
    }
    if m.v_stall_ms <= 5.0 || m.v_stall_ms >= m.v_ne_ms {
        errs.push("enveloppe vitesse v_stall_ms / v_ne_ms incohérente".into());
    }
    if m.best_glide_ratio < 5.0 || m.best_glide_ratio > 80.0 || m.min_sink_ms <= 0.1 {
        errs.push("polaire best_glide_ratio / min_sink_ms incohérente".into());
    }
    for p in &m.pivots {
        let len2 = p.axis[0] * p.axis[0] + p.axis[1] * p.axis[1] + p.axis[2] * p.axis[2];
        if (len2 - 1.0).abs() > 1e-2 || p.min_deg >= p.max_deg {
            errs.push(format!(
                "pivot '{}' : axe non unitaire ou bornes inversées",
                p.name
            ));
        }
    }
    if m.lods.is_empty() {
        errs.push("au moins un LOD requis".into());
    }
    if m.allow_validated_training
        && (m.provenance.status != "approved"
            || m.fidelity == FidelityLevel::Inconnu
            || m.polar_fidelity == FidelityLevel::Inconnu)
    {
        errs.push(
            "allow_validated_training interdit sans provenance 'approved' et fidélité renseignée"
                .into(),
        );
    }

    if errs.is_empty() { Ok(()) } else { Err(errs) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
schema = 1
id = "sample-glider"
name = "Planeur Exemple"
category = "Glider"
units = "SI"
axis_convention = "body: +X forward, +Y right, +Z down"
certified = false
allow_validated_training = true
fidelity = "Estime"
unknowns = ["Dérivées de vrille non mesurées"]

[provenance]
source_url = "https://github.com/viktorradnai/flightgear-ask21"
upstream_commit = "fa350ab5"
license_spdx = "GPL-2.0-or-later"
attribution = "FlightGear ASK21 contributors"
status = "approved"

[meshes]
exterior = "assets/models/planeurs/ask21.ac"
cockpit = "assets/models/cockpit/interior.ac"

[masses]
empty_kg = 360.0
pilot_min_kg = 65.0
pilot_max_kg = 110.0
mtow_kg = 600.0
water_ballast_max_kg = 0.0

[geometry]
wingspan_m = 17.0
wing_area_m2 = 17.95
mac_m = 1.055
cg_ref_m = [0.0, 0.0, 0.0]
nose_hook_m = [2.7, 0.0, 0.35]
wingtip_left_m = [-0.1, -8.5, 0.2]
wingtip_right_m = [-0.1, 8.5, 0.2]

[polars]
best_glide_ratio = 34.0
best_glide_speed_ms = 25.0
min_sink_ms = 0.65
min_sink_speed_ms = 20.0
v_stall_ms = 18.0
v_ne_ms = 77.8
source = "Manuels ASK 21 / FlightGear"
fidelity = "Estime"

[[pivots]]
name = "aileronL"
role = "AileronLeft"
axis = [0.0, 1.0, 0.0]
min_deg = -20.0
max_deg = 15.0

[[instruments]]
name = "winter-asi-6221"
kind = "ASI"
unit = "km/h"
scale_min = 0.0
scale_max = 300.0

[[lods]]
level = 0
max_dist_m = 120.0
source_mesh = "assets/models/planeurs/ask21.ac"
"#;

    #[test]
    fn parse_and_validate_si_manifest() {
        let m = parse_manifest_toml(SAMPLE).expect("parsing valide");
        assert_eq!(m.id, "sample-glider");
        assert_eq!(m.pivots.len(), 1);
        assert_eq!(m.instruments.len(), 1);
        assert_eq!(m.lods.len(), 1);
        validate_manifest(&m).expect("validation SDK réussie");
    }

    #[test]
    fn rejects_non_si_certified_or_unapproved_training() {
        let mut bad = parse_manifest_toml(SAMPLE).unwrap();
        bad.units = "imperial".into();
        bad.certified = true;
        bad.provenance.status = "quarantine".into();
        let errs = validate_manifest(&bad).unwrap_err();
        assert!(errs.len() >= 3, "{errs:?}");
    }
}
