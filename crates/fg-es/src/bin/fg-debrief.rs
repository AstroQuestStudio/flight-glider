//! `fg-debrief vol.igc` : le débrief d'une trace IGC (ascendances, transitions, finesse), simulée ou réelle.

use std::process::ExitCode;

fn main() -> ExitCode {
    let Some(chemin) = std::env::args().nth(1) else {
        eprintln!("usage : fg-debrief <trace.igc>");
        return ExitCode::from(2);
    };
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
    print!(
        "{}",
        fg_es::analyse::rapport(&fg_es::analyse::analyser(&fixes))
    );
    ExitCode::SUCCESS
}
