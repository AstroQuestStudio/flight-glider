//! Voix du système pour les répliques de l'instructeur : aucune dépendance, aucun fichier audio. Sous Windows, un
//! PowerShell reste ouvert et lit les phrases sur son entrée ; ailleurs, `spd-say` (Linux) ou `say` (macOS), s'ils
//! sont installés. Sans voix disponible, rien ne se passe : le texte reste à l'écran.
//!
//! Limite : la voie Windows est vérifiée à la compilation seulement, **pas encore entendue sur un PC**.

use std::process::{Child, Command, Stdio};

/// Lit une phrase UTF-8 par ligne et la dit avec une voix française si Windows en a une. Script fixe : le texte ne
/// passe que par l'entrée standard.
#[cfg(windows)]
const SCRIPT: &str = "Add-Type -AssemblyName System.Speech; \
$v = New-Object System.Speech.Synthesis.SpeechSynthesizer; \
try { $v.SelectVoiceByHints('NotSet', 'NotSet', 0, [Globalization.CultureInfo]'fr-FR') } catch {}; \
$r = New-Object IO.StreamReader([Console]::OpenStandardInput(), [Text.Encoding]::UTF8); \
while (($l = $r.ReadLine()) -ne $null) { $v.Speak($l) }";

#[derive(Default)]
pub struct Voix {
    enfant: Option<Child>,
    muette: bool,
}

impl Voix {
    #[cfg(windows)]
    pub fn dire(&mut self, texte: &str) {
        use std::io::Write;
        use std::os::windows::process::CommandExt;

        if self.muette {
            return;
        }
        if self.enfant.is_none() {
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            self.enfant = Command::new("powershell")
                .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
                .creation_flags(CREATE_NO_WINDOW)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .ok();
        }
        let ecrit = self
            .enfant
            .as_mut()
            .and_then(|e| e.stdin.as_mut())
            .is_some_and(|entree| writeln!(entree, "{texte}").is_ok());
        self.muette = !ecrit;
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
