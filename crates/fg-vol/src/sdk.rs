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

/// Contenu brut d'un manifeste : paires clé/valeur non interprétées (valeurs encore entre guillemets).
struct Brut {
    root_kv: HashMap<String, String>,
    sections: HashMap<String, HashMap<String, String>>,
    arrays: HashMap<String, Vec<HashMap<String, String>>>,
}

/// Découpe un manifeste en racine, sections `[x]` et tableaux `[[x]]` (sous-ensemble TOML strict).
fn lire_brut(src: &str) -> Result<Brut, String> {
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
    Ok(Brut {
        root_kv,
        sections,
        arrays,
    })
}

/// Analyse un manifeste `aircraft.toml` (sous-ensemble TOML strict : tables simples + `[[array]]`).
pub fn parse_manifest_toml(src: &str) -> Result<AircraftManifest, String> {
    let Brut {
        root_kv,
        sections,
        arrays,
    } = lire_brut(src)?;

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

// ─────────────────────────────────────────────────────────────────────────────────────────────────
// Identité appareil : capacités et configurations (CA-04, CA-05, CA-38)
// ─────────────────────────────────────────────────────────────────────────────────────────────────
//
// Chaque valeur chiffrée ou booléenne porte son statut (`source`, `estime`, `inconnu`) et sa source.
// Dans le manifeste, une donnée s'écrit sur une ligne : `clé = "valeur unité | statut | source"`.
//   - `statut = source`  : publié noir sur blanc ; la source est une URL (TCDS EASA, constructeur, manuel).
//   - `statut = estime`  : déduit ou issu d'une source secondaire ; la source dit laquelle ou quel calcul.
//   - `statut = inconnu` : introuvable ; aucune valeur n'est inventée (`"| inconnu | raison"`).
// Une clé absente du manifeste vaut « inconnu ». Les unités publiées (km/h, mm, L, kt) sont conservées dans
// le fichier et converties en SI à la lecture.

use crate::Controls;
use std::sync::OnceLock;

/// Statut d'une donnée du manifeste.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatutDonnee {
    /// Publiée par une source identifiée (TCDS, constructeur, manuel de vol).
    Source,
    /// Déduite, calculée ou issue d'une source secondaire.
    Estime,
    /// Introuvable : aucune valeur.
    Inconnu,
}

impl StatutDonnee {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "source" => Some(Self::Source),
            "estime" | "estimé" => Some(Self::Estime),
            "inconnu" => Some(Self::Inconnu),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Source => "source",
            Self::Estime => "estimé",
            Self::Inconnu => "inconnu",
        }
    }
}

/// Une donnée du manifeste : sa valeur (SI), son statut et sa source.
#[derive(Clone, Debug, PartialEq)]
pub struct Donnee<T> {
    /// `None` si et seulement si le statut est `Inconnu`.
    pub valeur: Option<T>,
    pub statut: StatutDonnee,
    /// URL (statut `source`) ou description de l'estimation / de la raison de l'inconnu.
    pub source: String,
}

impl<T: Copy> Donnee<T> {
    pub fn inconnue(raison: &str) -> Self {
        Self {
            valeur: None,
            statut: StatutDonnee::Inconnu,
            source: raison.to_string(),
        }
    }

    /// Valeur utilisable : jamais une valeur inconnue.
    pub fn connue(&self) -> Option<T> {
        match self.statut {
            StatutDonnee::Inconnu => None,
            _ => self.valeur,
        }
    }
}

/// Grandeur attendue pour une donnée numérique (contrôle de l'unité écrite dans le manifeste).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Grandeur {
    Longueur,
    Masse,
    Vitesse,
    Surface,
    Sans,
}

/// Facteur vers le SI de l'unité `u` pour la grandeur `g`.
fn facteur_si(g: Grandeur, u: &str) -> Option<f64> {
    match (g, u) {
        (Grandeur::Longueur, "m") => Some(1.0),
        (Grandeur::Longueur, "cm") => Some(0.01),
        (Grandeur::Longueur, "mm") => Some(0.001),
        // 1 L d'eau = 1 kg, convention déjà utilisée par le ballast du cœur.
        (Grandeur::Masse, "kg") | (Grandeur::Masse, "L") => Some(1.0),
        (Grandeur::Vitesse, "m/s") => Some(1.0),
        (Grandeur::Vitesse, "km/h") => Some(1.0 / 3.6),
        (Grandeur::Vitesse, "kt") => Some(1852.0 / 3600.0),
        (Grandeur::Surface, "m2") | (Grandeur::Surface, "m²") => Some(1.0),
        (Grandeur::Sans, "") => Some(1.0),
        _ => None,
    }
}

fn parse_nombre(txt: &str, g: Grandeur) -> Result<f64, String> {
    let t = txt.trim();
    let (num, unite) = match t.split_once(char::is_whitespace) {
        Some((n, u)) => (n, u.trim()),
        None => (t, ""),
    };
    let f = facteur_si(g, unite)
        .ok_or_else(|| format!("unité « {unite} » invalide pour {g:?} dans « {t} »"))?;
    let v: f64 = num
        .parse()
        .map_err(|e| format!("nombre invalide « {num} » : {e}"))?;
    if !v.is_finite() {
        return Err(format!("valeur non finie : {t}"));
    }
    Ok(v * f)
}

fn parse_oui_non(txt: &str) -> Result<bool, String> {
    match txt.trim().to_ascii_lowercase().as_str() {
        "oui" | "true" => Ok(true),
        "non" | "false" => Ok(false),
        autre => Err(format!("« oui » ou « non » attendu : {autre}")),
    }
}

/// Lit `"valeur | statut | source"` ; `convertir` interprète la partie valeur.
fn lire_donnee<T>(
    brut: Option<&String>,
    convertir: impl Fn(&str) -> Result<T, String>,
) -> Result<Donnee<T>, String> {
    let Some(brut) = brut else {
        return Ok(Donnee {
            valeur: None,
            statut: StatutDonnee::Inconnu,
            source: "absent du manifeste".into(),
        });
    };
    let txt = unquote(brut);
    let mut it = txt.splitn(3, '|');
    let val = it.next().unwrap_or("").trim();
    let statut = StatutDonnee::parse(it.next().unwrap_or(""))
        .ok_or_else(|| format!("statut invalide (source, estime, inconnu) dans « {txt} »"))?;
    let source = it.next().unwrap_or("").trim().to_string();
    let valeur = match statut {
        StatutDonnee::Inconnu => None,
        _ => Some(convertir(val)?),
    };
    Ok(Donnee {
        valeur,
        statut,
        source,
    })
}

fn donnee_f64(m: &HashMap<String, String>, cle: &str, g: Grandeur) -> Result<Donnee<f64>, String> {
    lire_donnee(m.get(cle), |v| parse_nombre(v, g)).map_err(|e| format!("{cle} : {e}"))
}

fn donnee_bool(m: &HashMap<String, String>, cle: &str) -> Result<Donnee<bool>, String> {
    lire_donnee(m.get(cle), parse_oui_non).map_err(|e| format!("{cle} : {e}"))
}

/// Train d'atterrissage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Train {
    /// Train fixe : il ne se rentre pas, la commande de train n'existe pas.
    Fixe,
    /// Train rentrant : levier de train et conseils de rentrée / sortie.
    Rentrant,
}

/// Groupe motopropulseur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moteur {
    Aucun,
    /// Propulsion électrique de sustentation (FES).
    Fes,
    /// Turbo (sustainer à turbine ou moteur de prolongation de vol).
    Turbo,
    /// Moto-planeur autonome (décollage par ses propres moyens).
    Autonome,
    /// Moteur à pistons d'avion (remorqueur).
    Piston,
}

/// Capacités d'un appareil : ce que le pilote peut ou non commander.
#[derive(Clone, Debug, PartialEq)]
pub struct Capacites {
    pub train: Donnee<Train>,
    pub volets: Donnee<bool>,
    pub aerofreins: Donnee<bool>,
    pub ballast_eau: Donnee<bool>,
    /// Lest de queue (plomb ou eau), de quelque nature que ce soit ; seul le ballast d'eau des ailes se vidange.
    pub ballast_queue: Donnee<bool>,
    pub moteur: Donnee<Moteur>,
    pub crochet_nez: Donnee<bool>,
    pub crochet_cg: Donnee<bool>,
}

impl Capacites {
    fn depuis(m: &HashMap<String, String>) -> Result<Self, String> {
        let train = lire_donnee(m.get("gear"), |v| {
            match v.trim().to_ascii_lowercase().as_str() {
                "fixe" => Ok(Train::Fixe),
                "rentrant" => Ok(Train::Rentrant),
                autre => Err(format!("« fixe » ou « rentrant » attendu : {autre}")),
            }
        })
        .map_err(|e| format!("gear : {e}"))?;
        let moteur = lire_donnee(m.get("engine"), |v| {
            match v.trim().to_ascii_lowercase().as_str() {
                "aucun" => Ok(Moteur::Aucun),
                "fes" => Ok(Moteur::Fes),
                "turbo" => Ok(Moteur::Turbo),
                "autonome" => Ok(Moteur::Autonome),
                "piston" => Ok(Moteur::Piston),
                autre => Err(format!("moteur inconnu : {autre}")),
            }
        })
        .map_err(|e| format!("engine : {e}"))?;
        Ok(Self {
            train,
            volets: donnee_bool(m, "flaps")?,
            aerofreins: donnee_bool(m, "airbrakes")?,
            ballast_eau: donnee_bool(m, "water_ballast")?,
            ballast_queue: donnee_bool(m, "tail_ballast")?,
            moteur,
            crochet_nez: donnee_bool(m, "nose_hook")?,
            crochet_cg: donnee_bool(m, "cg_hook")?,
        })
    }

    /// Le train se rentre-t-il ? Fixe ou inconnu : non (le levier n'existe pas).
    pub fn train_rentrant(&self) -> bool {
        self.train.connue() == Some(Train::Rentrant)
    }

    /// L'appareil a-t-il des volets de courbure ? Inconnu : non.
    pub fn a_volets(&self) -> bool {
        self.volets.connue() == Some(true)
    }

    pub fn a_ballast_eau(&self) -> bool {
        self.ballast_eau.connue() == Some(true)
    }

    pub fn a_ballast_queue(&self) -> bool {
        self.ballast_queue.connue() == Some(true)
    }

    /// Groupe motopropulseur présent (hors « aucun » et inconnu).
    pub fn a_moteur(&self) -> bool {
        !matches!(self.moteur.connue(), None | Some(Moteur::Aucun))
    }

    /// Le cœur refuse les commandes non supportées : train fixe = train toujours sorti, pas de volets = volets
    /// neutres, pas de ballast = robinet fermé, pas de moteur = mât, contact et gaz au repos.
    pub fn filtrer_commandes(&self, mut c: Controls) -> Controls {
        if !self.train_rentrant() {
            c.gear = 1.0;
        }
        if !self.a_volets() {
            c.flap = 0.0;
        }
        // Seul le ballast d'eau se vidange : le lest de queue (plaques de plomb de vrille de l'ASK 21) est fixe.
        if !self.a_ballast_eau() {
            c.dump_water = 0.0;
        }
        if !self.a_moteur() {
            c.mast = 0.0;
            c.ignition = 0.0;
            c.throttle = 0.0;
        }
        c
    }
}

/// Une configuration possible de l'appareil (envergure, winglets, masses, centrage, vitesses, polaire).
/// Toutes les grandeurs sont en SI. Les vitesses sont des vitesses indiquées (IAS).
#[derive(Clone, Debug, PartialEq)]
pub struct Configuration {
    pub id: String,
    pub libelle: String,
    pub envergure_m: Donnee<f64>,
    pub surface_m2: Donnee<f64>,
    pub winglets: Donnee<bool>,
    /// Masse à vide typique (kg), instruments compris, sans pilote ni eau.
    pub masse_vide_kg: Donnee<f64>,
    /// Masse maximale au décollage (kg).
    pub masse_max_kg: Donnee<f64>,
    /// Charge utile du siège pilote (kg).
    pub pilote_min_kg: Donnee<f64>,
    pub pilote_max_kg: Donnee<f64>,
    /// Capacité maximale du ballast d'eau des ailes (kg ; 1 L = 1 kg) et de queue.
    pub ballast_eau_max_kg: Donnee<f64>,
    pub ballast_queue_max_kg: Donnee<f64>,
    /// Plage de centrage en vol (m derrière le repère de référence).
    pub centrage_avant_m: Donnee<f64>,
    pub centrage_arriere_m: Donnee<f64>,
    /// Repère de référence du centrage (texte du constructeur).
    pub centrage_repere: String,
    pub vne_ms: Donnee<f64>,
    /// Vitesse de manœuvre.
    pub va_ms: Donnee<f64>,
    /// Vitesse maximale en remorquage par avion et au treuil.
    pub vt_ms: Donnee<f64>,
    pub vw_ms: Donnee<f64>,
    pub finesse_max: Donnee<f64>,
    pub vitesse_finesse_ms: Donnee<f64>,
    pub chute_mini_ms: Donnee<f64>,
    pub vitesse_chute_mini_ms: Donnee<f64>,
    pub vitesse_decrochage_ms: Donnee<f64>,
    /// Masse (kg) à laquelle s'appliquent les valeurs de polaire ci-dessus.
    pub polaire_masse_kg: Donnee<f64>,
}

impl Configuration {
    fn depuis(m: &HashMap<String, String>) -> Result<Self, String> {
        use Grandeur::*;
        let id = m
            .get("id")
            .map(|v| unquote(v))
            .ok_or("configuration sans id")?;
        let ctx = |e: String| format!("configuration {id} : {e}");
        Ok(Self {
            libelle: m
                .get("label")
                .map(|v| unquote(v))
                .unwrap_or_else(|| id.clone()),
            envergure_m: donnee_f64(m, "wingspan", Longueur).map_err(ctx)?,
            surface_m2: donnee_f64(m, "wing_area", Surface).map_err(ctx)?,
            winglets: donnee_bool(m, "winglets").map_err(ctx)?,
            masse_vide_kg: donnee_f64(m, "empty_mass", Masse).map_err(ctx)?,
            masse_max_kg: donnee_f64(m, "max_mass", Masse).map_err(ctx)?,
            pilote_min_kg: donnee_f64(m, "pilot_min", Masse).map_err(ctx)?,
            pilote_max_kg: donnee_f64(m, "pilot_max", Masse).map_err(ctx)?,
            ballast_eau_max_kg: donnee_f64(m, "water_ballast_max", Masse).map_err(ctx)?,
            ballast_queue_max_kg: donnee_f64(m, "tail_ballast_max", Masse).map_err(ctx)?,
            centrage_avant_m: donnee_f64(m, "cg_front", Longueur).map_err(ctx)?,
            centrage_arriere_m: donnee_f64(m, "cg_rear", Longueur).map_err(ctx)?,
            centrage_repere: m
                .get("cg_datum")
                .map(|v| unquote(v))
                .unwrap_or_else(|| "inconnu".into()),
            vne_ms: donnee_f64(m, "v_ne", Vitesse).map_err(ctx)?,
            va_ms: donnee_f64(m, "v_a", Vitesse).map_err(ctx)?,
            vt_ms: donnee_f64(m, "v_t", Vitesse).map_err(ctx)?,
            vw_ms: donnee_f64(m, "v_w", Vitesse).map_err(ctx)?,
            finesse_max: donnee_f64(m, "best_glide_ratio", Sans).map_err(ctx)?,
            vitesse_finesse_ms: donnee_f64(m, "best_glide_speed", Vitesse).map_err(ctx)?,
            chute_mini_ms: donnee_f64(m, "min_sink", Vitesse).map_err(ctx)?,
            vitesse_chute_mini_ms: donnee_f64(m, "min_sink_speed", Vitesse).map_err(ctx)?,
            vitesse_decrochage_ms: donnee_f64(m, "v_stall", Vitesse).map_err(ctx)?,
            polaire_masse_kg: donnee_f64(m, "polar_mass", Masse).map_err(ctx)?,
            id,
        })
    }

    /// Toutes les données numériques et booléennes de la configuration, avec leur nom (contrôles et registre).
    fn donnees(&self) -> Vec<(&'static str, StatutDonnee, &str, Option<f64>)> {
        type Ligne<'a> = (&'static str, StatutDonnee, &'a str, Option<f64>);
        fn f<'a>(n: &'static str, d: &'a Donnee<f64>) -> Ligne<'a> {
            (n, d.statut, d.source.as_str(), d.valeur)
        }
        fn b<'a>(n: &'static str, d: &'a Donnee<bool>) -> Ligne<'a> {
            (
                n,
                d.statut,
                d.source.as_str(),
                d.valeur.map(|v| f64::from(u8::from(v))),
            )
        }
        vec![
            f("envergure", &self.envergure_m),
            f("surface", &self.surface_m2),
            b("winglets", &self.winglets),
            f("masse à vide", &self.masse_vide_kg),
            f("masse max", &self.masse_max_kg),
            f("pilote min", &self.pilote_min_kg),
            f("pilote max", &self.pilote_max_kg),
            f("ballast eau", &self.ballast_eau_max_kg),
            f("ballast queue", &self.ballast_queue_max_kg),
            f("centrage avant", &self.centrage_avant_m),
            f("centrage arrière", &self.centrage_arriere_m),
            f("VNE", &self.vne_ms),
            f("VA", &self.va_ms),
            f("VT", &self.vt_ms),
            f("VW", &self.vw_ms),
            f("finesse", &self.finesse_max),
            f("vitesse de finesse", &self.vitesse_finesse_ms),
            f("chute mini", &self.chute_mini_ms),
            f("vitesse de chute mini", &self.vitesse_chute_mini_ms),
            f("vitesse de décrochage", &self.vitesse_decrochage_ms),
            f("masse de la polaire", &self.polaire_masse_kg),
        ]
    }
}

/// Liste des configurations d'un appareil (envergures, winglets, masses…).
#[derive(Clone, Debug, PartialEq)]
pub struct Configurations {
    pub liste: Vec<Configuration>,
    /// Indice de la configuration proposée par défaut.
    pub defaut: usize,
}

impl Configurations {
    pub fn par_defaut(&self) -> &Configuration {
        &self.liste[self.defaut]
    }

    pub fn trouver(&self, id: &str) -> Option<&Configuration> {
        self.liste.iter().find(|c| c.id == id)
    }

    /// Plus grande capacité de ballast d'eau parmi les configurations connues (kg), 0 si aucune.
    pub fn ballast_eau_max_kg(&self) -> f64 {
        self.liste
            .iter()
            .filter_map(|c| c.ballast_eau_max_kg.connue())
            .fold(0.0, f64::max)
    }
}

/// Identité complète d'un appareil du SDK : nom, capacités et configurations.
#[derive(Clone, Debug, PartialEq)]
pub struct Appareil {
    pub id: String,
    pub nom: String,
    /// Nom d'affichage court (menus, fiches).
    pub nom_court: String,
    pub categorie: AircraftCategory,
    pub source_url: String,
    pub licence: String,
    /// Identifiant du manifeste de la cellule dont la physique fait voler l'appareil (`simulated_airframe`) :
    /// lui-même s'il a la sienne, sinon celle dont il emprunte la physique (prototype). `remorqueur` : modèle IA.
    pub cellule_simulee: String,
    pub capacites: Capacites,
    pub configurations: Configurations,
}

impl Appareil {
    /// Charge l'identité depuis un manifeste `aircraft.toml` (sections `[capabilities]` et `[[configurations]]`).
    pub fn depuis_toml(src: &str) -> Result<Self, String> {
        let Brut {
            root_kv,
            sections,
            arrays,
        } = lire_brut(src)?;
        let id = root_kv.get("id").map(|v| unquote(v)).ok_or("id manquant")?;
        let nom = root_kv
            .get("name")
            .map(|v| unquote(v))
            .ok_or_else(|| format!("{id} : name manquant"))?;
        let nom_court = root_kv
            .get("short_name")
            .map(|v| unquote(v))
            .unwrap_or_else(|| nom.clone());
        let categorie = AircraftCategory::parse(
            &root_kv
                .get("category")
                .map(|v| unquote(v))
                .ok_or_else(|| format!("{id} : category manquante"))?,
        )
        .ok_or_else(|| format!("{id} : category invalide"))?;
        let prov = sections.get("provenance");
        let source_url = prov
            .and_then(|p| p.get("source_url"))
            .map(|v| unquote(v))
            .unwrap_or_default();
        let licence = prov
            .and_then(|p| p.get("license_spdx"))
            .map(|v| unquote(v))
            .unwrap_or_default();
        let cellule_simulee = root_kv
            .get("simulated_airframe")
            .map(|v| unquote(v))
            .ok_or_else(|| format!("{id} : simulated_airframe manquant"))?;
        let caps = sections
            .get("capabilities")
            .ok_or_else(|| format!("{id} : section [capabilities] manquante"))?;
        let capacites = Capacites::depuis(caps).map_err(|e| format!("{id} : {e}"))?;
        let mut liste = Vec::new();
        let mut defaut = None;
        for item in arrays.get("configurations").into_iter().flatten() {
            if item.get("default").is_some_and(|v| v.trim() == "true") {
                defaut = Some(liste.len());
            }
            liste.push(Configuration::depuis(item).map_err(|e| format!("{id} : {e}"))?);
        }
        if liste.is_empty() {
            return Err(format!("{id} : au moins une [[configurations]] requise"));
        }
        Ok(Self {
            id,
            nom,
            nom_court,
            categorie,
            source_url,
            licence,
            cellule_simulee,
            capacites,
            configurations: Configurations {
                liste,
                defaut: defaut.unwrap_or(0),
            },
        })
    }

    /// Contrôles de cohérence : sources, statuts, masses, vitesses, capacités contre configurations.
    /// Renvoie la liste des erreurs (vide = cohérent).
    pub fn verifier(&self) -> Vec<String> {
        let mut errs = Vec::new();
        let id = &self.id;
        let cap_donnees: [(&str, StatutDonnee, &str, bool); 8] = [
            (
                "gear",
                self.capacites.train.statut,
                &self.capacites.train.source,
                self.capacites.train.valeur.is_some(),
            ),
            (
                "flaps",
                self.capacites.volets.statut,
                &self.capacites.volets.source,
                self.capacites.volets.valeur.is_some(),
            ),
            (
                "airbrakes",
                self.capacites.aerofreins.statut,
                &self.capacites.aerofreins.source,
                self.capacites.aerofreins.valeur.is_some(),
            ),
            (
                "water_ballast",
                self.capacites.ballast_eau.statut,
                &self.capacites.ballast_eau.source,
                self.capacites.ballast_eau.valeur.is_some(),
            ),
            (
                "tail_ballast",
                self.capacites.ballast_queue.statut,
                &self.capacites.ballast_queue.source,
                self.capacites.ballast_queue.valeur.is_some(),
            ),
            (
                "engine",
                self.capacites.moteur.statut,
                &self.capacites.moteur.source,
                self.capacites.moteur.valeur.is_some(),
            ),
            (
                "nose_hook",
                self.capacites.crochet_nez.statut,
                &self.capacites.crochet_nez.source,
                self.capacites.crochet_nez.valeur.is_some(),
            ),
            (
                "cg_hook",
                self.capacites.crochet_cg.statut,
                &self.capacites.crochet_cg.source,
                self.capacites.crochet_cg.valeur.is_some(),
            ),
        ];
        for (nom, statut, source, a_valeur) in cap_donnees {
            controle_donnee(
                &mut errs,
                &format!("{id} capacité {nom}"),
                statut,
                source,
                a_valeur,
            );
        }
        let mut ids = Vec::new();
        for c in &self.configurations.liste {
            let ctx = format!("{id} configuration {}", c.id);
            if ids.contains(&&c.id) {
                errs.push(format!("{ctx} : id en double"));
            }
            ids.push(&c.id);
            for (nom, statut, source, valeur) in c.donnees() {
                controle_donnee(
                    &mut errs,
                    &format!("{ctx} {nom}"),
                    statut,
                    source,
                    valeur.is_some(),
                );
            }
            let k = |d: &Donnee<f64>| d.connue();
            if let (Some(v), Some(p), Some(m)) =
                (k(&c.masse_vide_kg), k(&c.pilote_min_kg), k(&c.masse_max_kg))
                && v + p > m
            {
                errs.push(format!(
                    "{ctx} : masse à vide + pilote min ({}) > masse max ({m})",
                    v + p
                ));
            }
            if let (Some(a), Some(b)) = (k(&c.pilote_min_kg), k(&c.pilote_max_kg))
                && a > b
            {
                errs.push(format!("{ctx} : pilote min > pilote max"));
            }
            if let (Some(a), Some(b)) = (k(&c.centrage_avant_m), k(&c.centrage_arriere_m))
                && a >= b
            {
                errs.push(format!("{ctx} : centrage avant >= centrage arrière"));
            }
            if let (Some(a), Some(n)) = (k(&c.va_ms), k(&c.vne_ms))
                && a > n
            {
                errs.push(format!("{ctx} : VA > VNE"));
            }
            if let (Some(t), Some(n)) = (k(&c.vt_ms), k(&c.vne_ms))
                && t > n
            {
                errs.push(format!("{ctx} : VT > VNE"));
            }
            if let (Some(v), Some(m)) = (k(&c.masse_vide_kg), k(&c.masse_max_kg)) {
                let eau = k(&c.ballast_eau_max_kg).unwrap_or(0.0);
                if eau > m - v + 1.0 {
                    errs.push(format!(
                        "{ctx} : ballast d'eau ({eau}) supérieur à la charge disponible ({})",
                        m - v
                    ));
                }
            }
            let eau = k(&c.ballast_eau_max_kg);
            if self.capacites.ballast_eau.connue() == Some(false) && eau.is_some_and(|e| e > 0.0) {
                errs.push(format!(
                    "{ctx} : capacité de ballast d'eau > 0 alors que la capacité est « non »"
                ));
            }
            let queue = k(&c.ballast_queue_max_kg);
            if self.capacites.ballast_queue.connue() == Some(false)
                && queue.is_some_and(|e| e > 0.0)
            {
                errs.push(format!(
                    "{ctx} : capacité de ballast de queue > 0 alors que la capacité est « non »"
                ));
            }
        }
        // Une configuration sans eau (ASW 20 L en 16,59 m) est possible ; toutes, non.
        let capacites_eau: Vec<f64> = self
            .configurations
            .liste
            .iter()
            .filter_map(|c| c.ballast_eau_max_kg.connue())
            .collect();
        if self.capacites.ballast_eau.connue() == Some(true)
            && !capacites_eau.is_empty()
            && capacites_eau.iter().all(|e| *e == 0.0)
        {
            errs.push(format!(
                "{id} : ballast d'eau « oui » mais capacité nulle dans toutes les configurations"
            ));
        }
        errs
    }
}

fn controle_donnee(
    errs: &mut Vec<String>,
    nom: &str,
    statut: StatutDonnee,
    source: &str,
    a_valeur: bool,
) {
    match statut {
        StatutDonnee::Inconnu => {
            if a_valeur {
                errs.push(format!("{nom} : statut inconnu mais valeur présente"));
            }
        }
        StatutDonnee::Source => {
            if !(source.starts_with("https://") || source.starts_with("http://")) {
                errs.push(format!("{nom} : statut source sans URL ({source:?})"));
            }
        }
        StatutDonnee::Estime => {
            if source.trim().is_empty() {
                errs.push(format!("{nom} : estimation sans explication"));
            }
        }
    }
}

/// Manifestes de la flotte, embarqués dans le binaire : le cœur n'a ni fichier ni chemin à retrouver.
const MANIFESTES: [(&str, &str); 9] = [
    (
        "ask21",
        include_str!("../../../assets/aircraft/ask21/aircraft.toml"),
    ),
    (
        "ash31",
        include_str!("../../../assets/aircraft/ash31/aircraft.toml"),
    ),
    (
        "asw20",
        include_str!("../../../assets/aircraft/asw20/aircraft.toml"),
    ),
    (
        "dg101g",
        include_str!("../../../assets/aircraft/dg101g/aircraft.toml"),
    ),
    (
        "discus2c",
        include_str!("../../../assets/aircraft/discus2c/aircraft.toml"),
    ),
    (
        "ask21mi",
        include_str!("../../../assets/aircraft/ask21mi/aircraft.toml"),
    ),
    (
        "dg500",
        include_str!("../../../assets/aircraft/dg500/aircraft.toml"),
    ),
    (
        "dg500t",
        include_str!("../../../assets/aircraft/dg500t/aircraft.toml"),
    ),
    (
        "dr400_180r",
        include_str!("../../../assets/aircraft/dr400_180r/aircraft.toml"),
    ),
];

/// Toute la flotte du SDK (identités chargées une fois depuis les manifestes embarqués).
pub fn flotte() -> &'static [Appareil] {
    static FLOTTE: OnceLock<Vec<Appareil>> = OnceLock::new();
    FLOTTE.get_or_init(|| {
        MANIFESTES
            .iter()
            .map(|(id, src)| {
                Appareil::depuis_toml(src)
                    .unwrap_or_else(|e| panic!("manifeste embarqué « {id} » invalide : {e}"))
            })
            .collect()
    })
}

/// Identité d'un appareil d'après son identifiant (`ask21`, `ash31`…), sans tenir compte de la casse.
pub fn appareil(id: &str) -> Option<&'static Appareil> {
    let id = id.trim().to_ascii_lowercase();
    flotte().iter().find(|a| a.id == id)
}

/// Capacités d'un appareil : ce que ses commandes peuvent faire. `None` si l'appareil n'est pas dans le SDK.
pub fn capacites(id: &str) -> Option<&'static Capacites> {
    appareil(id).map(|a| &a.capacites)
}

/// Configurations d'un appareil (envergures, winglets, masses, centrage, vitesses).
pub fn configurations(id: &str) -> Option<&'static Configurations> {
    appareil(id).map(|a| &a.configurations)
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

#[cfg(test)]
mod identite_tests {
    use super::*;

    const URL: &str = "https://example.org/tcds.pdf";

    fn manifeste_minimal(caps: &str, conf: &str) -> String {
        format!(
            "id = \"x\"\nsimulated_airframe = \"x\"\nname = \"Test X\"\ncategory = \"Glider\"\n[provenance]\nsource_url = \"{URL}\"\nlicense_spdx = \"CC0-1.0\"\n[capabilities]\n{caps}\n[[configurations]]\nid = \"c1\"\n{conf}\n"
        )
    }

    #[test]
    fn les_unites_publiees_sont_converties_en_si() {
        assert!((parse_nombre("270 km/h", Grandeur::Vitesse).unwrap() - 75.0).abs() < 1e-9);
        assert!((parse_nombre("108 kt", Grandeur::Vitesse).unwrap() - 55.5600).abs() < 1e-3);
        assert!((parse_nombre("290 mm", Grandeur::Longueur).unwrap() - 0.29).abs() < 1e-9);
        assert_eq!(parse_nombre("140 L", Grandeur::Masse).unwrap(), 140.0);
        assert_eq!(parse_nombre("56", Grandeur::Sans).unwrap(), 56.0);
        assert!(
            parse_nombre("56 km/h", Grandeur::Masse).is_err(),
            "unité incompatible refusée"
        );
        assert!(parse_nombre("abc kg", Grandeur::Masse).is_err());
    }

    #[test]
    fn une_donnee_porte_son_statut_et_sa_source() {
        let mut m = HashMap::new();
        m.insert("a".to_string(), format!("\"21 m | source | {URL}\""));
        m.insert("b".to_string(), "\"| inconnu | non publié\"".to_string());
        m.insert(
            "c".to_string(),
            "\"540 kg | estime | calcul interne\"".to_string(),
        );
        let a = donnee_f64(&m, "a", Grandeur::Longueur).unwrap();
        assert_eq!(
            (a.valeur, a.statut, a.source.as_str()),
            (Some(21.0), StatutDonnee::Source, URL)
        );
        let b = donnee_f64(&m, "b", Grandeur::Masse).unwrap();
        assert_eq!(
            (b.valeur, b.connue(), b.statut),
            (None, None, StatutDonnee::Inconnu)
        );
        assert_eq!(
            donnee_f64(&m, "c", Grandeur::Masse).unwrap().statut,
            StatutDonnee::Estime
        );
        // Une clé absente est inconnue : jamais de valeur par défaut inventée.
        assert_eq!(
            donnee_f64(&m, "absente", Grandeur::Masse).unwrap().statut,
            StatutDonnee::Inconnu
        );
        m.insert("d".to_string(), "\"3 m | peut-etre | x\"".to_string());
        assert!(donnee_f64(&m, "d", Grandeur::Longueur).is_err());
    }

    #[test]
    fn le_filtre_refuse_ce_que_l_appareil_n_a_pas() {
        let caps = format!(
            "gear = \"fixe | source | {URL}\"\nflaps = \"non | source | {URL}\"\nwater_ballast = \"non | source | {URL}\"\nengine = \"aucun | source | {URL}\""
        );
        let a = Appareil::depuis_toml(&manifeste_minimal(&caps, "")).unwrap();
        let c = Controls {
            gear: 0.0,
            flap: 1.0,
            dump_water: 1.0,
            mast: 1.0,
            ignition: 1.0,
            throttle: 1.0,
            ..Controls::default()
        };
        let f = a.capacites.filtrer_commandes(c);
        assert_eq!(
            (f.gear, f.flap, f.dump_water, f.mast, f.ignition, f.throttle),
            (1.0, 0.0, 0.0, 0.0, 0.0, 0.0)
        );
        // Les commandes de vol ne sont jamais touchées.
        let g = a.capacites.filtrer_commandes(Controls {
            roll: 0.4,
            pitch: -0.2,
            airbrake: 0.7,
            ..c
        });
        assert_eq!((g.roll, g.pitch, g.airbrake), (0.4, -0.2, 0.7));
    }

    #[test]
    fn une_capacite_inconnue_est_refusee_par_prudence() {
        let a = Appareil::depuis_toml(&manifeste_minimal("", "")).unwrap();
        assert!(
            !a.capacites.train_rentrant()
                && !a.capacites.a_volets()
                && !a.capacites.a_ballast_eau()
        );
        assert_eq!(a.capacites.train.statut, StatutDonnee::Inconnu);
    }

    #[test]
    fn verifier_detecte_les_incoherences() {
        let caps = format!(
            "gear = \"rentrant | source | {URL}\"\nwater_ballast = \"non | source | {URL}\""
        );
        let mauvais = format!(
            "empty_mass = \"400 kg | source | {URL}\"\nmax_mass = \"420 kg | source | {URL}\"\npilot_min = \"70 kg | source | {URL}\"\nwater_ballast_max = \"100 kg | source | {URL}\"\nv_ne = \"200 km/h | source | {URL}\"\nv_a = \"250 km/h | source | {URL}\"\nbest_glide_ratio = \"30 | source | sans url\""
        );
        let a = Appareil::depuis_toml(&manifeste_minimal(&caps, &mauvais)).unwrap();
        let errs = a.verifier().join("\n");
        assert!(errs.contains("masse à vide + pilote min"), "{errs}");
        assert!(errs.contains("VA > VNE"), "{errs}");
        assert!(errs.contains("ballast d'eau"), "{errs}");
        assert!(errs.contains("statut source sans URL"), "{errs}");
    }

    #[test]
    fn toute_la_flotte_est_coherente_et_sourcee() {
        assert_eq!(flotte().len(), MANIFESTES.len());
        for a in flotte() {
            let errs = a.verifier();
            assert!(errs.is_empty(), "{} : {errs:#?}", a.id);
            // Source unique : la cellule désignée existe et se simule elle-même (ou c'est un remorqueur).
            if a.cellule_simulee != "remorqueur" {
                let cellule = appareil(&a.cellule_simulee)
                    .unwrap_or_else(|| panic!("{} : cellule {} absente", a.id, a.cellule_simulee));
                assert_eq!(cellule.cellule_simulee, cellule.id, "{}", a.id);
            }
        }
    }

    #[test]
    fn l_ask21_a_un_train_fixe_sans_volets_ni_eau_ni_moteur() {
        let c = capacites("ask21").expect("ASK 21 du SDK");
        assert!(!c.train_rentrant() && !c.a_volets() && !c.a_ballast_eau() && !c.a_moteur());
        assert_eq!(c.train.connue(), Some(Train::Fixe));
        assert_eq!(c.train.statut, StatutDonnee::Source);
        assert!(c.a_ballast_queue(), "plaques de vrille de la dérive");
    }

    #[test]
    fn l_ash31_a_deux_envergures_avec_masses_et_centrage_differents() {
        let cfg = configurations("ash31").expect("ASH 31 Mi du SDK");
        let (c21, c18) = (cfg.trouver("21m").unwrap(), cfg.trouver("18m").unwrap());
        assert_eq!(cfg.par_defaut().id, "21m");
        assert_eq!(c21.envergure_m.connue(), Some(21.0));
        assert_eq!(c18.envergure_m.connue(), Some(18.0));
        assert_eq!(c21.masse_max_kg.connue(), Some(700.0));
        assert_eq!(c18.masse_max_kg.connue(), Some(630.0));
        assert!((c21.centrage_arriere_m.connue().unwrap() - 0.38).abs() < 1e-9);
        assert!((c18.centrage_arriere_m.connue().unwrap() - 0.41).abs() < 1e-9);
        // VNE 270 km/h publiée, convertie en SI.
        assert!((c21.vne_ms.connue().unwrap() - 75.0).abs() < 1e-9);
        let c = capacites("ash31").unwrap();
        assert!(c.train_rentrant() && c.a_volets() && c.a_ballast_eau() && c.a_moteur());
    }

    /// Meilleure finesse (rapport, km/h) d'une polaire de trois points (km/h, m/s) ajustée par un polynôme du second
    /// degré, comme le fait XCSoar.
    fn finesse_max_de(pts: [(f64, f64); 3]) -> (f64, f64) {
        let [(v1, w1), (v2, w2), (v3, w3)] = pts.map(|(v, w)| (v / 3.6, w));
        let a = ((w1 - w2) / (v1 - v2) - (w2 - w3) / (v2 - v3)) / (v1 - v3);
        let b = (w1 - w2) / (v1 - v2) - a * (v1 + v2);
        let c = w1 - a * v1 * v1 - b * v1;
        (60..260)
            .map(|kmh| {
                let v = f64::from(kmh) / 3.6;
                (-v / (a * v * v + b * v + c), f64::from(kmh))
            })
            .fold((0.0, 0.0), |m, x| if x.0 > m.0 { x } else { m })
    }

    #[test]
    fn la_polaire_de_l_ask21_donne_une_finesse_de_32_a_36_a_la_vitesse_de_la_source() {
        // Polaire communautaire XCSoar « ASK-21 » (PolarStore.cpp, GPL-2.0-or-later) : 468 kg, 17,95 m2.
        let (ld, kmh) = finesse_max_de([(74.1, -0.67), (101.9, -0.90), (166.7, -2.68)]);
        assert!((32.0..=36.0).contains(&ld), "finesse XCSoar {ld:.1}");
        let cfg = configurations("ask21").unwrap().par_defaut();
        let finesse = cfg.finesse_max.connue().unwrap();
        let vitesse = cfg.vitesse_finesse_ms.connue().unwrap() * 3.6;
        assert!(
            (32.0..=36.0).contains(&finesse),
            "finesse du manifeste {finesse}"
        );
        assert!(
            (vitesse - kmh).abs() <= 6.0,
            "vitesse du manifeste {vitesse:.1} km/h contre {kmh} km/h pour XCSoar"
        );
        // Les valeurs de [polars] (modèle de vol) disent la même chose que la configuration publiée.
        let src = include_str!("../../../assets/aircraft/ask21/aircraft.toml");
        let m = parse_manifest_toml(src).unwrap();
        assert!((32.0..=36.0).contains(&m.best_glide_ratio));
        assert!((m.best_glide_speed_ms * 3.6 - vitesse).abs() <= 3.0);
    }

    #[test]
    fn une_donnee_introuvable_reste_inconnue_sans_valeur_inventee() {
        let disc = configurations("discus2c").expect("Discus-2c du SDK");
        // Le Discus-2c en 15 m n'a aucune polaire publiée (XCSoar ne donne que l'18 m) : aucune valeur inventée.
        let c = disc.trouver("15m").expect("configuration 15 m");
        assert_eq!(c.finesse_max.statut, StatutDonnee::Inconnu);
        assert_eq!(c.finesse_max.connue(), None);
        assert_eq!(c.masse_max_kg.connue(), Some(525.0));
        let c18 = disc.par_defaut();
        assert_eq!(c18.masse_max_kg.connue(), Some(565.0));
        assert_eq!(c18.finesse_max.statut, StatutDonnee::Estime);
    }
}
