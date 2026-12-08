//! Emplacement des données modifiables et repli pour les anciennes copies du jeu.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub fn root() -> &'static Path {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        if let Some(path) = std::env::var_os("FG_DATA_DIR").filter(|p| !p.is_empty()) {
            return path.into();
        }
        if let Some(path) = std::env::var_os("LOCALAPPDATA").filter(|p| !p.is_empty()) {
            let path = PathBuf::from(path).join("FlightGlider");
            match fs::create_dir_all(&path) {
                Ok(()) => return path,
                Err(err) => eprintln!("Dossier utilisateur indisponible : {err}"),
            }
        }
        PathBuf::from("data")
    })
}

pub fn legacy(relative: &Path) -> Option<PathBuf> {
    let old = Path::new("data").join(relative);
    (root() != Path::new("data") && std::env::var_os("FG_DATA_DIR").is_none() && old.exists())
        .then_some(old)
}

pub fn existing(relative: &str) -> PathBuf {
    let local = root().join(relative);
    if local.exists() {
        return local;
    }
    legacy(Path::new(relative)).unwrap_or(local)
}

pub fn config_path(name: &str) -> PathBuf {
    // Sans LOCALAPPDATA, conserver le dossier historique config/ à côté des actifs.
    let base = if root() == Path::new("data") {
        Path::new("")
    } else {
        root()
    };
    base.join(name)
}

pub fn config_read(name: &str) -> io::Result<String> {
    let path = config_path(name);
    if path == Path::new(name) || std::env::var_os("FG_DATA_DIR").is_some() {
        return fs::read_to_string(&path);
    }
    read_or_migrate(&path, Path::new(name))
}

/// Lit `path` ; s'il manque, reprend l'ancien fichier `old` et le recopie à la nouvelle place.
fn read_or_migrate(path: &Path, old: &Path) -> io::Result<String> {
    match fs::read_to_string(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let contents = fs::read_to_string(old)?;
            if let Err(e) = write_file(path, &contents) {
                eprintln!("Migration de {} : {e}", old.display());
            }
            Ok(contents)
        }
        result => result,
    }
}

fn write_file(path: &Path, contents: &str) -> io::Result<()> {
    use std::io::Write;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    crate::telechargement::write_atomic(path, |f| f.write_all(contents.as_bytes()))
}

pub fn config_write(name: &str, contents: &str) -> io::Result<()> {
    write_file(&config_path(name), contents)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migre_l_ancien_fichier_sans_le_modifier() {
        let dir = crate::telechargement::test_dir("migration");
        let (old, new) = (dir.join("ancien.cfg"), dir.join("nouveau").join("a.cfg"));
        fs::write(&old, "reglage=1").unwrap();
        assert_eq!(read_or_migrate(&new, &old).unwrap(), "reglage=1");
        assert_eq!(fs::read_to_string(&new).unwrap(), "reglage=1");
        assert_eq!(fs::read_to_string(&old).unwrap(), "reglage=1");
        // Une fois migré, la nouvelle copie prime sur l'ancienne.
        fs::write(&old, "reglage=2").unwrap();
        assert_eq!(read_or_migrate(&new, &old).unwrap(), "reglage=1");
    }

    #[test]
    fn rien_a_migrer_renvoie_introuvable() {
        let dir = crate::telechargement::test_dir("migration-vide");
        let err = read_or_migrate(&dir.join("n.cfg"), &dir.join("o.cfg")).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::NotFound);
        assert!(!dir.join("n.cfg").exists());
    }

    #[test]
    fn l_ecriture_remplace_sans_laisser_de_temporaire() {
        let dir = crate::telechargement::test_dir("ecriture");
        let path = dir.join("c.cfg");
        write_file(&path, "a").unwrap();
        write_file(&path, "b").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "b");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    }
}
