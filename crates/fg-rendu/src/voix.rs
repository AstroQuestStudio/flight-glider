//! Voix du système pour les répliques de l'instructeur : aucun fichier audio. Sous Windows, la synthèse vocale (SAPI)
//! est appelée directement depuis un fil à part, sans lancer de programme ; ailleurs, `spd-say` (Linux) ou `say`
//! (macOS), s'ils sont installés. Sans voix disponible, rien ne se passe : le texte reste à l'écran.

#[cfg(not(windows))]
use std::process::{Child, Command, Stdio};
#[cfg(windows)]
use std::sync::mpsc::{self, Receiver, Sender};

#[derive(Default)]
pub struct Voix {
    #[cfg(windows)]
    fil: Option<Sender<String>>,
    #[cfg(not(windows))]
    enfant: Option<Child>,
    muette: bool,
}

/// La phrase en XML SAPI, marquée française (langid 40C) pour que Windows prenne une voix française s'il en a une.
#[cfg(windows)]
fn en_francais(texte: &str) -> String {
    let texte = texte
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!("<lang langid=\"40C\">{texte}</lang>")
}

/// Fil de la voix : COM y est initialisé, les phrases sont dites l'une après l'autre. Rend une erreur si Windows n'a
/// pas de synthèse vocale utilisable ; le canal se ferme alors et la voix se tait.
#[cfg(windows)]
fn parler(phrases: Receiver<String>) -> windows::core::Result<()> {
    use windows::Win32::Media::Speech::{ISpVoice, SPF_DEFAULT, SPF_IS_XML, SpVoice};
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
    };
    use windows::core::HSTRING;

    // SAFETY: COM est initialisé sur ce fil, qui ne sert qu'à la voix ; l'objet vocal ne le quitte pas.
    let voix: ISpVoice = unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        CoCreateInstance(&SpVoice, None, CLSCTX_ALL)?
    };
    for phrase in phrases {
        let xml = HSTRING::from(en_francais(&phrase));
        // SAFETY: les chaînes UTF-16 vivent jusqu'au retour de `Speak`, qui est synchrone.
        unsafe {
            if voix.Speak(&xml, SPF_IS_XML.0 as u32, None).is_err() {
                // Pas de voix française installée : la voix par défaut vaut mieux que le silence.
                voix.Speak(&HSTRING::from(phrase.as_str()), SPF_DEFAULT.0 as u32, None)?;
            }
        }
    }
    Ok(())
}

impl Voix {
    #[cfg(windows)]
    pub fn dire(&mut self, texte: &str) {
        if self.muette {
            return;
        }
        if self.fil.is_none() {
            let (envoi, reception) = mpsc::channel();
            self.fil = std::thread::Builder::new()
                .name("voix".into())
                .spawn(move || {
                    if let Err(e) = parler(reception) {
                        eprintln!("voix : synthèse vocale indisponible ({e})");
                    }
                })
                .ok()
                .map(|_| envoi);
        }
        let envoye = self
            .fil
            .as_ref()
            .is_some_and(|fil| fil.send(texte.to_owned()).is_ok());
        self.muette = !envoye;
    }

    #[cfg(not(windows))]
    pub fn dire(&mut self, texte: &str) {
        if self.muette {
            return;
        }
        // Une phrase à la fois : on coupe la précédente, puis on la ramasse.
        if let Some(mut avant) = self.enfant.take() {
            let _ = avant.kill();
            let _ = avant.wait();
        }
        let (programme, options): (&str, &[&str]) = if cfg!(target_os = "macos") {
            ("say", &["-v", "Thomas", "--"])
        } else {
            ("spd-say", &["--language", "fr", "--wait", "--"])
        };
        self.enfant = Command::new(programme)
            .args(options)
            .arg(texte)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok();
        self.muette = self.enfant.is_none();
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn la_phrase_ne_peut_pas_ajouter_de_balise() {
        assert_eq!(
            en_francais("a < b & <silence/>"),
            "<lang langid=\"40C\">a &lt; b &amp; &lt;silence/&gt;</lang>"
        );
    }

    /// Parle vraiment : `cargo test -p fg-rendu --release -- --ignored la_synthese_vocale`.
    #[test]
    #[ignore = "émet du son sur la machine"]
    fn la_synthese_vocale_repond() {
        let (envoi, reception) = mpsc::channel();
        envoi.send("Essai de la voix.".to_owned()).unwrap();
        drop(envoi);
        parler(reception).unwrap();
    }
}
