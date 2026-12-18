//! `fg-debrief vol.igc [--html rapport.html] [--comparer autre.igc]` : le débrief d'une trace IGC (ascendances, transitions,
//! finesse), simulée ou réelle ; avec `--html`, écrit aussi un rapport autonome (carte, profil d'altitude, tableaux) ; avec
//! `--comparer`, ajoute un tableau comparatif avec un second vol (écart de B par rapport à A).

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let sortie_html = args
        .iter()
        .position(|a| a == "--html")
        .and_then(|i| args.get(i + 1).cloned());
    let autre = args
        .iter()
        .position(|a| a == "--comparer")
        .and_then(|i| args.get(i + 1).cloned());
    let Some(chemin) = args
        .first()
        .filter(|a| *a != "--html" && *a != "--comparer")
        .cloned()
    else {
        eprintln!("usage : fg-debrief <trace.igc> [--html rapport.html] [--comparer autre.igc]");
        return ExitCode::from(2);
    };
    if args.iter().any(|a| a == "--html") && sortie_html.is_none() {
        eprintln!("--html demande un nom de fichier de sortie");
        return ExitCode::from(2);
    }
    if args.iter().any(|a| a == "--comparer") && autre.is_none() {
        eprintln!("--comparer demande une seconde trace IGC");
        return ExitCode::from(2);
    }
    let texte = match std::fs::read(&chemin) {
        // Les traces IGC sont en ASCII ; un octet isolé hors ASCII (commentaire accentué) ne doit pas faire échouer la lecture.
        Ok(octets) => String::from_utf8_lossy(&octets).into_owned(),
        Err(e) => {
            eprintln!("lecture de {chemin} impossible : {e}");
            return ExitCode::FAILURE;
        }
    };
    let fixes = fg_es::analyse::lire_igc(&texte);
    if fixes.is_empty() {
        eprintln!("{chemin} : aucun enregistrement B lu.");
        return ExitCode::FAILURE;
    }
    let analyse = fg_es::analyse::analyser(&fixes);
    print!("{}", fg_es::analyse::rapport(&analyse));
    if let Some(chemin_b) = autre {
        let fixes_b = match std::fs::read(&chemin_b) {
            Ok(octets) => fg_es::analyse::lire_igc(&String::from_utf8_lossy(&octets)),
            Err(e) => {
                eprintln!("lecture de {chemin_b} impossible : {e}");
                return ExitCode::FAILURE;
            }
        };
        if fixes_b.is_empty() {
            eprintln!("{chemin_b} : aucun enregistrement B lu.");
            return ExitCode::FAILURE;
        }
        println!();
        print!(
            "{}",
            fg_es::analyse::comparer(&analyse, &fg_es::analyse::analyser(&fixes_b))
        );
    }
    if let Some(sortie) = sortie_html {
        let nom = std::path::Path::new(&chemin)
            .file_name()
            .map_or_else(|| chemin.clone(), |n| n.to_string_lossy().into_owned());
        let html = fg_es::html::rapport_html(&nom, &fixes, &analyse);
        if let Err(e) = std::fs::write(&sortie, html) {
            eprintln!("écriture de {sortie} impossible : {e}");
            return ExitCode::FAILURE;
        }
        eprintln!("Rapport HTML écrit : {sortie}");
    }
    ExitCode::SUCCESS
}
