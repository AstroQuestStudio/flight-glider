//! Veystralis (correctif vendor n° 16) : mode « shaders sur disque ».
//!
//! Avec la fonctionnalité `vey_shaders_disque`, [`embedded_asset!`](crate::embedded_asset) ne fait plus
//! `include_bytes!` : les fichiers (shaders `.wesl`/`.wgsl` du moteur surtout) sont lus sur le disque au
//! démarrage. rustc ne les inscrit donc plus dans ses fichiers de dépendances, et cargo ne recompile plus
//! rien quand on modifie un shader du moteur. Le surveillant `embedded` regarde `<racine>/vendor`, ce qui
//! donne le rechargement à chaud des shaders du moteur en visionneuse vivante.
//!
//! Réservé au développement (`vey_game/dyn`) : un build de distribution n'active pas la fonctionnalité et
//! embarque les octets comme Bevy d'origine.
//!
//! Racine des sources (les crates `path` du dépôt ont un `file!()` relatif à la racine de l'espace de
//! travail, par exemple `vendor\bevy_pbr\src\…`) : variable `VEY_SOURCES_RACINE`, sinon le premier ancêtre
//! de l'exécutable puis du dossier courant qui contient ce fichier source-ci.

use super::EmbeddedAssetRegistry;
use alloc::vec::Vec;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Chemin de ce fichier tel que rustc le voit (relatif à la racine du dépôt pour une crate `path`).
const SONDE: &str = file!();

static RACINE: OnceLock<Option<PathBuf>> = OnceLock::new();

fn chercher_racine() -> Option<PathBuf> {
    if let Some(r) = std::env::var_os("VEY_SOURCES_RACINE") {
        return Some(PathBuf::from(r));
    }
    let sonde = Path::new(SONDE);
    if sonde.is_absolute() {
        return None;
    }
    let mut departs = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        departs.push(exe);
    }
    if let Ok(cwd) = std::env::current_dir() {
        departs.push(cwd);
    }
    departs.iter().find_map(|depart| {
        depart
            .ancestors()
            .find(|a| a.join(sonde).is_file())
            .map(|a| crate::path::normalize_path(&std::path::absolute(a).unwrap_or(a.to_path_buf())))
    })
}

/// Racine des sources du dépôt (`None` si introuvable).
pub fn vey_racine_sources() -> Option<&'static Path> {
    RACINE.get_or_init(chercher_racine).as_deref()
}

/// Dossier surveillé pour le rechargement à chaud des shaders du moteur : `<racine>/vendor`.
pub fn vey_dossier_surveille() -> Option<PathBuf> {
    vey_racine_sources()
        .map(|r| r.join("vendor"))
        .filter(|v| v.is_dir())
}

fn chemin_disque(source_file: &str, asset: &str) -> PathBuf {
    let source = Path::new(source_file);
    let fichier = source.parent().unwrap_or(Path::new("")).join(asset);
    let absolu = if fichier.is_absolute() {
        fichier
    } else {
        match vey_racine_sources() {
            Some(r) => r.join(fichier),
            None => panic!(
                "vey_shaders_disque : racine des sources introuvable pour {} (définir VEY_SOURCES_RACINE \
                 ou lancer l'exécutable depuis le dépôt)",
                fichier.display()
            ),
        }
    };
    crate::path::normalize_path(&absolu)
}

/// Lit `asset` (relatif au fichier source `source_file`, valeur de `file!()`) sur le disque et l'inscrit
/// dans le registre `embedded` sous `asset_path`. Appelé par [`embedded_asset!`](crate::embedded_asset).
#[doc(hidden)]
pub fn vey_inserer_depuis_disque(
    registry: &EmbeddedAssetRegistry,
    source_file: &str,
    asset: &str,
    asset_path: &Path,
) {
    let chemin = chemin_disque(source_file, asset);
    let octets = std::fs::read(&chemin).unwrap_or_else(|e| {
        panic!(
            "vey_shaders_disque : lecture de {} impossible : {e}",
            chemin.display()
        )
    });
    registry.insert_asset(chemin, asset_path, octets);
}
