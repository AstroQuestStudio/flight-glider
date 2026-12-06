//! Modèles d'arbres (`assets/models/arbres/<espèce>_lod<0|1|2>.glb`, voir `tools/blender/arbres.py`) lus une fois en mémoire,
//! pour être fusionnés dans les maillages de cellules de forêt par `trees_view`.
//!
//! Convention des fichiers : hauteur nominale 1 en Y, pied en y = 0, axe du tronc en x = z = 0, couleurs de sommets (COLOR_0).
//! Le code multiplie par la hauteur réelle de l'arbre. Un fichier manquant ou illisible est signalé et l'espèce retombe sur les
//! formes simples d'avant (`None`).

use std::path::Path;

/// Un modèle : sommets en repère glTF (x est, y haut, z sud), hauteur nominale 1.
#[derive(Clone, Debug, Default)]
pub struct TreeTemplate {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub colors: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
}

impl TreeTemplate {
    #[cfg(test)]
    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    /// Hauteur (y max) du modèle ; 1,0 pour un fichier conforme.
    #[cfg(test)]
    pub fn height(&self) -> f32 {
        self.positions.iter().map(|p| p[1]).fold(0.0, f32::max)
    }
}

/// Feuillus et conifères disponibles (noms de fichiers sans `_lod<n>.glb`).
pub const BROADLEAF: [&str; 4] = ["chene", "hetre", "peuplier", "erable"];
pub const CONIFER: [&str; 3] = ["epicea", "pin_sylvestre", "sapin"];

/// Lit un fichier `.glb` (premier maillage, première primitive). Erreur lisible sinon.
pub fn parse_glb(bytes: &[u8]) -> Result<TreeTemplate, String> {
    let gltf = gltf::Gltf::from_slice(bytes).map_err(|e| format!("glb illisible : {e}"))?;
    let blob = gltf.blob.as_deref();
    let mesh = gltf
        .document
        .meshes()
        .next()
        .ok_or("aucun maillage dans le fichier")?;
    let prim = mesh
        .primitives()
        .next()
        .ok_or("aucune primitive dans le maillage")?;
    let reader = prim.reader(|b| match b.source() {
        gltf::buffer::Source::Bin => blob,
        gltf::buffer::Source::Uri(_) => None,
    });
    let positions: Vec<[f32; 3]> = reader
        .read_positions()
        .ok_or("positions absentes")?
        .collect();
    let normals: Vec<[f32; 3]> = reader
        .read_normals()
        .map(|n| n.collect())
        .unwrap_or_else(|| vec![[0.0, 1.0, 0.0]; positions.len()]);
    let colors: Vec<[f32; 4]> = reader
        .read_colors(0)
        .map(|c| c.into_rgba_f32().collect())
        .ok_or("couleurs de sommets (COLOR_0) absentes")?;
    let indices: Vec<u32> = reader
        .read_indices()
        .ok_or("indices absents")?
        .into_u32()
        .collect();
    if normals.len() != positions.len() || colors.len() != positions.len() {
        return Err("attributs de tailles différentes".into());
    }
    if !indices.len().is_multiple_of(3) || indices.iter().any(|i| *i as usize >= positions.len()) {
        return Err("indices invalides".into());
    }
    Ok(TreeTemplate {
        positions,
        normals,
        colors,
        indices,
    })
}

/// Tous les modèles : `models[espèce][lod]`, dans l'ordre `BROADLEAF` puis `CONIFER`.
#[derive(Clone, Debug, Default)]
pub struct TreeModels {
    pub broadleaf: Vec<[TreeTemplate; 3]>,
    pub conifer: Vec<[TreeTemplate; 3]>,
}

impl TreeModels {
    /// Charge les 21 fichiers du dossier ; si l'un manque, renvoie `None` (on garde alors les formes simples).
    pub fn load(dir: &Path) -> Option<Self> {
        let one = |name: &str| -> Result<[TreeTemplate; 3], String> {
            let mut out: [TreeTemplate; 3] = Default::default();
            for (lod, slot) in out.iter_mut().enumerate() {
                let path = dir.join(format!("{name}_lod{lod}.glb"));
                let bytes =
                    std::fs::read(&path).map_err(|e| format!("{} : {e}", path.display()))?;
                *slot = parse_glb(&bytes).map_err(|e| format!("{} : {e}", path.display()))?;
            }
            Ok(out)
        };
        let mut models = Self::default();
        for name in BROADLEAF {
            match one(name) {
                Ok(m) => models.broadleaf.push(m),
                Err(e) => {
                    eprintln!("arbres : modèle indisponible ({e}) ; formes simples.");
                    return None;
                }
            }
        }
        for name in CONIFER {
            match one(name) {
                Ok(m) => models.conifer.push(m),
                Err(e) => {
                    eprintln!("arbres : modèle indisponible ({e}) ; formes simples.");
                    return None;
                }
            }
        }
        Some(models)
    }

    /// Modèle d'une espèce (`kind` 1 = conifère) pour un niveau de détail, la variante étant choisie par `pick` (hachage).
    pub fn get(&self, conifer: bool, pick: u64, lod: usize) -> &TreeTemplate {
        let list = if conifer {
            &self.conifer
        } else {
            &self.broadleaf
        };
        &list[(pick % list.len() as u64) as usize][lod.min(2)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir() -> std::path::PathBuf {
        // `cargo test` s'exécute dans le dossier du crate : les assets sont à deux niveaux au-dessus.
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/models/arbres")
    }

    #[test]
    fn les_vingt_et_un_modeles_se_lisent_et_respectent_les_budgets() {
        let models = TreeModels::load(&dir()).expect("modèles d'arbres du dépôt");
        assert_eq!(models.broadleaf.len(), BROADLEAF.len());
        assert_eq!(models.conifer.len(), CONIFER.len());
        for set in models.broadleaf.iter().chain(&models.conifer) {
            let [l0, l1, l2] = set;
            assert!(l0.triangles() <= 1_500 && l0.triangles() > l1.triangles());
            assert!(l1.triangles() <= 300 && l1.triangles() > l2.triangles());
            assert!(l2.triangles() <= 40 && l2.triangles() > 0);
            for t in set {
                // Hauteur nominale 1, pied au sol.
                assert!((t.height() - 1.0).abs() < 0.02, "hauteur {}", t.height());
                let ymin = t.positions.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
                assert!(ymin.abs() < 0.01, "pied à {ymin}");
                assert!(t.colors.iter().all(|c| c[3] > 0.99));
            }
        }
    }

    #[test]
    fn un_fichier_corrompu_donne_une_erreur_pas_une_panique() {
        assert!(parse_glb(b"pas un glb").is_err());
        assert!(parse_glb(&[]).is_err());
        // Un en-tête valide mais tronqué.
        let mut b = b"glTF".to_vec();
        b.extend_from_slice(&[2, 0, 0, 0, 12, 0, 0, 0]);
        assert!(parse_glb(&b).is_err());
    }

    #[test]
    fn un_dossier_absent_donne_none() {
        assert!(TreeModels::load(Path::new("dossier/inexistant")).is_none());
    }

    #[test]
    fn le_choix_de_variante_boucle_et_borne_le_lod() {
        let models = TreeModels::load(&dir()).expect("modèles");
        for pick in 0..20u64 {
            let a = models.get(false, pick, 5);
            assert!(a.triangles() <= 40, "le LOD est borné à 2");
            let b = models.get(true, pick, 0);
            assert!(b.triangles() > 200);
        }
        // Deux variantes différentes existent (pas toutes identiques).
        assert_ne!(
            models.get(false, 0, 0).triangles(),
            models.get(false, 1, 0).triangles()
        );
    }
}
