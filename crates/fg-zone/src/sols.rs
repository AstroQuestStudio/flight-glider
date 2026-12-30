//! Sols revêtus autour d'un terrain (routes, chemins, pistes en dur, aires), d'après la BD TOPO de l'IGN
//! (`BDTOPO_V3:troncon_de_route` et `piste_d_aerodrome`) et les relevés des fiches d'aérodrome.
//!
//! Le résultat est une **carte de distances aux bords** : le shader du sol y lit où commence chaque revêtement et
//! trace un bord net à n'importe quelle distance, sans géométrie en plus. Une photo aérienne seule, à 25 cm, donne des
//! bords flous dès qu'on est à hauteur d'homme.
//!
//! **NON VÉRIFIÉ** : largeurs par défaut (quand la base n'en donne pas) et écart des ornières d'un chemin.

use std::path::Path;

use serde_json::Value;

use crate::bati::{number, open_dir};

/// Demi-largeur d'un chemin : ses deux ornières sont à [`ORNIERE_M`] de l'axe.
pub const DEMI_CHEMIN: f64 = 1.5;
pub const ORNIERE_M: f64 = 0.75;
const DEMI_SENTIER: f64 = 0.45;
const LARGEUR_ROUTE: f64 = 4.0;
const LARGEUR_GRAVIER: f64 = 3.5;
/// Distance (m) au-delà d'un bord que la carte sait encore coder.
const MARGE_M: f64 = 4.0;
/// Un mètre vaut 16 pas sur l'octet ; 128 est le bord.
const PAR_METRE: f64 = 16.0;

/// Nature d'un revêtement ; son rang est le canal de la carte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nature {
    Asphalte = 0,
    Gravier = 1,
    Chemin = 2,
    Sentier = 3,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Trace {
    /// Axe et demi-largeur (m).
    Ligne(Vec<[f64; 2]>, f64),
    /// Contour fermé (le dernier point ne répète pas le premier).
    Aire(Vec<[f64; 2]>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sol {
    pub nature: Nature,
    pub trace: Trace,
}

fn points(v: &Value, origin: (f64, f64)) -> Vec<[f64; 2]> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| Some([number(p.get(0))? - origin.0, number(p.get(1))? - origin.1]))
        .collect()
}

/// Les lignes et les anneaux extérieurs d'une géométrie GeoJSON, à plat.
fn parties(g: &Value, origin: (f64, f64)) -> Vec<Vec<[f64; 2]>> {
    let c = &g["coordinates"];
    let chacun = |v: &Value| v.as_array().cloned().unwrap_or_default();
    match g["type"].as_str() {
        Some("LineString") => vec![points(c, origin)],
        Some("MultiLineString") => chacun(c).iter().map(|l| points(l, origin)).collect(),
        // Seul l'anneau extérieur compte : une aire trouée reste pleine.
        Some("Polygon") => vec![points(&c[0], origin)],
        Some("MultiPolygon") => chacun(c).iter().map(|p| points(&p[0], origin)).collect(),
        _ => Vec::new(),
    }
}

/// Ce que devient un objet de la BD TOPO ; `None` s'il ne se voit pas au sol.
fn classer(p: &Value) -> Option<(Nature, Option<f64>)> {
    // Sous terre : rien à peindre. Sur un pont non plus, le tablier n'est pas le sol.
    if p["position_par_rapport_au_sol"]
        .as_str()
        .is_some_and(|s| s != "0")
    {
        return None;
    }
    let largeur = |defaut: f64| {
        Some(
            number(p.get("largeur_de_chaussee"))
                .unwrap_or(defaut)
                .clamp(2.0, 30.0)
                * 0.5,
        )
    };
    match p["nature"].as_str()? {
        "Route à 1 chaussée"
        | "Route à 2 chaussées"
        | "Type autoroutier"
        | "Bretelle"
        | "Rond-point" => Some((Nature::Asphalte, largeur(LARGEUR_ROUTE))),
        "Route empierrée" => Some((Nature::Gravier, largeur(LARGEUR_GRAVIER))),
        "Chemin" => Some((Nature::Chemin, Some(DEMI_CHEMIN))),
        "Sentier" => Some((Nature::Sentier, Some(DEMI_SENTIER))),
        "Piste en dur" => Some((Nature::Asphalte, None)),
        _ => None,
    }
}

/// Routes de tout le secteur, dessinées en volume autour de la caméra : dossier, couche et champs demandés à l'IGN.
pub const DOSSIER_ROUTES: &str = "routes-secteur";
pub const COUCHE_ROUTES: &str = "BDTOPO_V3:troncon_de_route";
pub const CHAMPS_ROUTES: &str = "cleabs,nature,largeur_de_chaussee,nombre_de_voies,importance,urbain,position_par_rapport_au_sol,geometrie";

/// Marquage d'une chaussée. Règles d'emploi simplifiées et modulations d'usage, **NON VÉRIFIÉES** sur l'instruction
/// interministérielle : axe à partir de 5,5 m de large pour deux voies ou une route d'importance 1 à 3 ; rives hors
/// agglomération sur ces dernières.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marquage {
    Aucun = 0,
    /// Axe en T1 (3 m peints, 10 m libres).
    Axe = 1,
    /// Axe en T'1 (1,5 m peint, 5 m libres), en agglomération.
    AxeVille = 2,
    /// Axe en T1 et rives en T2.
    AxeEtRives = 3,
}

/// Un tronçon de route du secteur, en repère local.
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub nature: Nature,
    pub demi: f64,
    pub marquage: Marquage,
    pub points: Vec<[f64; 2]>,
}

fn marquage(p: &Value, nature: Nature, demi: f64) -> Marquage {
    let importance = p["importance"]
        .as_str()
        .and_then(|s| s.parse::<u8>().ok())
        .unwrap_or(5);
    let voies = number(p.get("nombre_de_voies")).unwrap_or(1.0);
    if nature != Nature::Asphalte || demi < 2.75 || (voies < 2.0 && importance > 3) {
        Marquage::Aucun
    } else if p["urbain"].as_bool() == Some(true) {
        Marquage::AxeVille
    } else if importance <= 3 {
        Marquage::AxeEtRives
    } else {
        Marquage::Axe
    }
}

/// Les routes et chemins du dossier, sans les doublons des tuiles voisines. Les sentiers et les ponts sont laissés à la
/// photo.
pub fn routes(dir: &Path) -> Result<Vec<Route>, String> {
    let (origin, mut files) = open_dir(dir)?;
    files.sort();
    let mut vus = std::collections::HashSet::new();
    let mut routes = Vec::new();
    for f in files {
        let texte = std::fs::read_to_string(&f).map_err(|e| format!("{} : {e}", f.display()))?;
        let v: Value =
            serde_json::from_str(&texte).map_err(|e| format!("{} : {e}", f.display()))?;
        for o in v["features"].as_array().into_iter().flatten() {
            let p = &o["properties"];
            if p["cleabs"]
                .as_str()
                .is_some_and(|id| !vus.insert(id.to_owned()))
            {
                continue;
            }
            let Some((nature, Some(demi))) = classer(p) else {
                continue;
            };
            if nature == Nature::Sentier {
                continue;
            }
            let marquage = marquage(p, nature, demi);
            for points in parties(&o["geometry"], origin) {
                if points.len() >= 2 {
                    routes.push(Route {
                        nature,
                        demi,
                        marquage,
                        points,
                    });
                }
            }
        }
    }
    Ok(routes)
}

/// Lit tous les `.geojson` du dossier (avec `origine.txt`), en repère local.
pub fn lire(dir: &Path) -> Result<Vec<Sol>, String> {
    let (origin, files) = open_dir(dir)?;
    let mut sols = Vec::new();
    for f in files {
        let texte = std::fs::read_to_string(&f).map_err(|e| format!("{} : {e}", f.display()))?;
        let v: Value =
            serde_json::from_str(&texte).map_err(|e| format!("{} : {e}", f.display()))?;
        for o in v["features"].as_array().into_iter().flatten() {
            let Some((nature, demi)) = classer(&o["properties"]) else {
                continue;
            };
            for partie in parties(&o["geometry"], origin) {
                let trace = match demi {
                    Some(d) if partie.len() >= 2 => Trace::Ligne(partie, d),
                    None if partie.len() >= 3 => Trace::Aire(partie),
                    _ => continue,
                };
                sols.push(Sol { nature, trace });
            }
        }
    }
    Ok(sols)
}

fn distance_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
}

fn dedans(p: [f64; 2], contour: &[[f64; 2]]) -> bool {
    let mut oui = false;
    for i in 0..contour.len() {
        let (a, b) = (contour[i], contour[(i + 1) % contour.len()]);
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            oui = !oui;
        }
    }
    oui
}

/// Carte carrée centrée sur l'origine, `n` texels de côté, quatre distances signées par texel (positif à l'intérieur),
/// une par [`Nature`]. La première ligne est au nord.
#[derive(Clone, Debug, PartialEq)]
pub struct CarteSols {
    pub n: usize,
    pub cote: f64,
    pub distances: Vec<u8>,
}

impl CarteSols {
    pub fn cuire(sols: &[Sol], cote: f64, n: usize) -> Self {
        let mut carte = Self {
            n,
            cote,
            distances: vec![0; n * n * 4],
        };
        for s in sols {
            match &s.trace {
                Trace::Ligne(pts, demi) => {
                    for w in pts.windows(2) {
                        carte.peindre(s.nature, &[w[0], w[1]], demi + MARGE_M, |p| {
                            demi - distance_segment(p, w[0], w[1])
                        });
                    }
                }
                Trace::Aire(c) => carte.peindre(s.nature, c, MARGE_M, |p| {
                    let d = (0..c.len())
                        .map(|i| distance_segment(p, c[i], c[(i + 1) % c.len()]))
                        .fold(f64::MAX, f64::min);
                    if dedans(p, c) { d } else { -d }
                }),
            }
        }
        carte
    }

    /// Applique `signee` aux texels à moins de `marge` de la boîte des points ; les objets d'une nature s'unissent.
    fn peindre(
        &mut self,
        nature: Nature,
        pts: &[[f64; 2]],
        marge: f64,
        signee: impl Fn([f64; 2]) -> f64,
    ) {
        let (n, pas, demi) = (self.n, self.cote / self.n as f64, self.cote * 0.5);
        let borne = |v: f64| (v / pas).floor().clamp(0.0, n as f64) as usize;
        let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for p in pts {
            (x0, x1) = (x0.min(p[0]), x1.max(p[0]));
            (y0, y1) = (y0.min(p[1]), y1.max(p[1]));
        }
        let colonnes = borne(x0 - marge + demi)..borne(x1 + marge + demi + pas);
        for j in borne(demi - y1 - marge)..borne(demi - y0 + marge + pas) {
            let y = demi - (j as f64 + 0.5) * pas;
            for i in colonnes.clone() {
                let x = (i as f64 + 0.5) * pas - demi;
                let v = (128.0 + signee([x, y]) * PAR_METRE)
                    .round()
                    .clamp(0.0, 255.0) as u8;
                let k = (j * n + i) * 4 + nature as usize;
                self.distances[k] = self.distances[k].max(v);
            }
        }
    }

    /// Distances signées (m) au point local, au texel le plus proche ; très négatives hors de la carte.
    pub fn distances_en(&self, x: f64, y: f64) -> [f64; 4] {
        let pas = self.cote / self.n as f64;
        let i = ((x + self.cote * 0.5) / pas).floor();
        let j = ((self.cote * 0.5 - y) / pas).floor();
        let n = self.n as f64;
        if !(0.0..n).contains(&i) || !(0.0..n).contains(&j) {
            return [-128.0 / PAR_METRE; 4];
        }
        let k = (j as usize * self.n + i as usize) * 4;
        std::array::from_fn(|c| (f64::from(self.distances[k + c]) - 128.0) / PAR_METRE)
    }

    /// Vrai là où aucune herbe ne pousse : bitume, gravier, ornières et sentiers. L'entre-deux d'un chemin reste en herbe.
    pub fn nu(&self, x: f64, y: f64) -> bool {
        let [asphalte, gravier, chemin, sentier] = self.distances_en(x, y);
        let axe = DEMI_CHEMIN - chemin;
        asphalte > -0.1 || gravier > -0.1 || (axe - ORNIERE_M).abs() < 0.35 || sentier > 0.0
    }

    /// Couleur propre de chaque revêtement, au texel près de la photo réduite `photo` (`m` × `m`, même emprise,
    /// linéaire) : moyenne des seuls pixels revêtus alentour, pour qu'une route beige reste beige et un parking noir,
    /// sans que l'herbe voisine déteigne. L'alpha vaut 0 loin de tout revêtement.
    pub fn teintes(&self, photo: &[[f32; 3]], m: usize) -> Vec<[f32; 4]> {
        const R: usize = 6;
        let pas = self.cote / m as f64;
        let mut somme = vec![[0.0f32; 4]; m * m];
        for j in 0..m {
            let y = self.cote * 0.5 - (j as f64 + 0.5) * pas;
            for i in 0..m {
                let x = (i as f64 + 0.5) * pas - self.cote * 0.5;
                if self.nu(x, y) {
                    let c = photo[j * m + i];
                    somme[j * m + i] = [c[0], c[1], c[2], 1.0];
                }
            }
        }
        // Flou en boîte séparable, des sommes et des poids ensemble.
        for axe in [1, m] {
            let source = somme.clone();
            for j in 0..m {
                for i in 0..m {
                    let mut s = [0.0f32; 4];
                    let rang = if axe == 1 { i } else { j };
                    for r in rang.saturating_sub(R)..(rang + R + 1).min(m) {
                        let k = if axe == 1 { j * m + r } else { r * m + i };
                        for c in 0..4 {
                            s[c] += source[k][c];
                        }
                    }
                    somme[j * m + i] = s;
                }
            }
        }
        somme
            .iter()
            .map(|s| {
                if s[3] > 0.0 {
                    [s[0] / s[3], s[1] / s[3], s[2] / s[3], 1.0]
                } else {
                    [0.0; 4]
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn route(demi: f64) -> Sol {
        Sol {
            nature: Nature::Asphalte,
            trace: Trace::Ligne(vec![[-20.0, 0.0], [20.0, 0.0]], demi),
        }
    }

    #[test]
    fn la_distance_au_bord_d_une_route_est_signee() {
        let c = CarteSols::cuire(&[route(2.0)], 64.0, 128);
        // Sur l'axe, à 2 m du bord (au texel près) ; à 4 m de l'axe, à 2 m dehors.
        assert!((c.distances_en(0.0, 0.0)[0] - 2.0).abs() <= 0.3);
        assert!((c.distances_en(0.0, 4.0)[0] + 2.0).abs() <= 0.3);
        // Loin, et hors de la carte : très dehors.
        assert!(c.distances_en(0.0, 25.0)[0] < -7.0);
        assert!(c.distances_en(500.0, 0.0)[0] < -7.0);
        assert!(c.nu(0.0, 1.0) && !c.nu(0.0, 3.0));
        // Les autres natures restent vides.
        assert!(c.distances_en(0.0, 0.0)[1] < -7.0);
    }

    #[test]
    fn une_aire_est_pleine_et_le_nord_est_en_haut() {
        let aire = Sol {
            nature: Nature::Asphalte,
            trace: Trace::Aire(vec![[2.0, 10.0], [12.0, 10.0], [12.0, 20.0], [2.0, 20.0]]),
        };
        let c = CarteSols::cuire(&[aire], 64.0, 64);
        assert!(c.distances_en(7.0, 15.0)[0] > 3.0);
        assert!(c.distances_en(7.0, -15.0)[0] < -7.0);
        // Ligne 16 = 16 m au sud du bord nord (y = 32), soit y ≈ 15,5 ; colonne 39 = x ≈ 7,5.
        assert!(c.distances[(16 * 64 + 39) * 4] > 128);
    }

    #[test]
    fn un_chemin_garde_son_herbe_au_milieu() {
        let chemin = Sol {
            nature: Nature::Chemin,
            trace: Trace::Ligne(vec![[-20.0, 0.0], [20.0, 0.0]], DEMI_CHEMIN),
        };
        let c = CarteSols::cuire(&[chemin], 64.0, 256);
        assert!(c.nu(0.0, ORNIERE_M) && c.nu(0.0, -ORNIERE_M));
        assert!(!c.nu(0.0, 0.0) && !c.nu(0.0, 2.5));
    }

    #[test]
    fn la_teinte_ne_prend_que_les_pixels_revetus() {
        let c = CarteSols::cuire(&[route(2.0)], 64.0, 128);
        let mut photo = vec![[0.0, 1.0, 0.0]; 64 * 64];
        for j in 29..35 {
            for i in 0..64 {
                photo[j * 64 + i] = [0.5, 0.4, 0.3];
            }
        }
        let t = c.teintes(&photo, 64);
        // Sur la route et juste à côté : la couleur de la route, pas un mélange avec l'herbe.
        for j in [32, 36] {
            let v = t[j * 64 + 32];
            assert!(
                (v[0] - 0.5).abs() < 0.02 && (v[1] - 0.4).abs() < 0.02,
                "{v:?}"
            );
        }
        assert_eq!(t[5 * 64 + 32], [0.0; 4]);
    }

    #[test]
    fn la_base_topo_est_classee_en_revetements() {
        let dir = std::env::temp_dir().join(format!("fg_sols_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("origine.txt"), "origine_x=1000\norigine_y=2000\n").unwrap();
        let o = |nature: &str, sol: &str, geom: &str| {
            format!(
                r#"{{"properties":{{"nature":"{nature}","position_par_rapport_au_sol":"{sol}"}},"geometry":{geom}}}"#
            )
        };
        let ligne = r#"{"type":"LineString","coordinates":[[1000,2000,5],[1010,2000,5]]}"#;
        let aire = r#"{"type":"MultiPolygon","coordinates":[[[[1000,2000],[1010,2000],[1010,2010],[1000,2000]]]]}"#;
        let objets = [
            o("Chemin", "0", ligne),
            o("Route à 1 chaussée", "-1", ligne),
            o("Piste en dur", "0", aire),
            o("Piste en herbe", "0", aire),
        ];
        std::fs::write(
            dir.join("a.geojson"),
            format!(r#"{{"features":[{}]}}"#, objets.join(",")),
        )
        .unwrap();
        let sols = lire(&dir).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(sols.len(), 2);
        assert_eq!(
            sols[0].trace,
            Trace::Ligne(vec![[0.0, 0.0], [10.0, 0.0]], DEMI_CHEMIN)
        );
        assert_eq!(sols[1].nature, Nature::Asphalte);
        assert!(matches!(&sols[1].trace, Trace::Aire(p) if p.len() == 4));
    }
    #[test]
    fn le_marquage_suit_la_largeur_l_importance_et_la_ville() {
        let p = |json: &str| serde_json::from_str::<Value>(json).unwrap();
        let departementale = p(r#"{"importance":"3","nombre_de_voies":2,"urbain":false}"#);
        assert_eq!(
            marquage(&departementale, Nature::Asphalte, 3.0),
            Marquage::AxeEtRives
        );
        let rue = p(r#"{"importance":"4","nombre_de_voies":2,"urbain":true}"#);
        assert_eq!(marquage(&rue, Nature::Asphalte, 2.75), Marquage::AxeVille);
        assert_eq!(marquage(&rue, Nature::Asphalte, 2.0), Marquage::Aucun);
        let locale = p(r#"{"importance":"5","nombre_de_voies":1,"urbain":false}"#);
        assert_eq!(marquage(&locale, Nature::Asphalte, 3.0), Marquage::Aucun);
        assert_eq!(
            marquage(&departementale, Nature::Chemin, 3.0),
            Marquage::Aucun
        );
    }
}
