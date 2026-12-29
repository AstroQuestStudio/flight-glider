//! Un shader mal écrit n'échoue qu'au lancement du jeu (et l'objet disparaît sans bruit) : on les analyse tous ici.

#[test]
fn tous_les_shaders_s_analysent() {
    let dossier = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut lus = 0;
    for entree in std::fs::read_dir(dossier).expect("dossier des sources") {
        let chemin = entree.expect("entrée").path();
        if chemin.extension().is_none_or(|e| e != "wesl") {
            continue;
        }
        let source = std::fs::read_to_string(&chemin).expect("shader lisible");
        if let Err(e) = source.parse::<wesl::syntax::TranslationUnit>() {
            panic!("{} : {e}", chemin.display());
        }
        lus += 1;
    }
    assert!(lus >= 10, "{lus} shaders seulement");
}
