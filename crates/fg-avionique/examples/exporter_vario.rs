//! Écrit des fichiers WAV des variomètres pour les **écouter** : `cargo run -p fg-avionique --example exporter_vario [dossier]`
//! (par défaut `_agents/vario-wav`). Un fichier par profil (montée progressive, thermique faible puis fort, descente, air
//! calme), et le son de vitesse à adopter (XCSoar et Borgelt : trop lent, bon, trop vite). Les fréquences et cadences sont
//! celles du simulateur ; celles qui ne viennent pas d'une source sont **NON VÉRIFIÉES** (voir docs/recherche/15).

use fg_avionique::audio::{StfStyle, StfVoice, VarioProfile, VarioVoice};
use fg_avionique::wav::wav_bytes;

const SR: u32 = 44_100;

/// Scénario de variomètre : (durée en s, vz de départ, vz d'arrivée), la vz variant linéairement.
const SCENARIO: [(f64, f64, f64); 7] = [
    (2.0, 0.2, -0.2), // air calme (jamais exactement 0 en vrai)
    (6.0, 0.0, 4.0),  // entrée dans un thermique, de 0 à +4 m/s
    (3.0, 4.0, 4.0),  // thermique fort
    (4.0, 4.0, 0.2),  // sortie
    (2.0, -0.2, 0.2), // air calme
    (5.0, 0.0, -5.0), // descente de plus en plus forte
    (3.0, -5.0, -5.0),
];

fn vario(profile: VarioProfile) -> Vec<f32> {
    let mut voice = VarioVoice::with_profile(profile);
    let mut out = Vec::new();
    for (dur, a, b) in SCENARIO {
        let n = (dur * f64::from(SR)) as usize;
        for i in 0..n {
            let vz = a + (b - a) * i as f64 / n as f64;
            out.push(voice.sample(vz, f64::from(SR)));
        }
    }
    out
}

/// Son de vitesse : 4 s trop lent (cible 30 m/s, vitesse 24), 4 s correct (30 / 30), 4 s trop vite (30 / 38).
fn stf(style: StfStyle) -> Vec<f32> {
    let mut voice = StfVoice::new(style);
    let mut out = Vec::new();
    for (target, air) in [(30.0, 24.0), (30.0, 30.0), (30.0, 38.0)] {
        for _ in 0..(4 * SR) {
            out.push(voice.sample(target, air, f64::from(SR)));
        }
    }
    out
}

fn main() -> std::io::Result<()> {
    let dir = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "_agents/vario-wav".into());
    std::fs::create_dir_all(&dir)?;
    for (name, profile) in [
        ("generique", VarioProfile::Generic),
        ("xcsoar", VarioProfile::XcSoar),
        ("lxnav", VarioProfile::Lxnav),
        ("borgelt", VarioProfile::Borgelt),
    ] {
        let path = format!("{dir}/vario-{name}.wav");
        let s = vario(profile);
        std::fs::write(&path, wav_bytes(&s, SR))?;
        println!("{path} : {:.0} s", s.len() as f64 / f64::from(SR));
    }
    for (name, style) in [("xcsoar", StfStyle::XcSoar), ("borgelt", StfStyle::Borgelt)] {
        let path = format!("{dir}/vitesse-{name}.wav");
        let s = stf(style);
        std::fs::write(&path, wav_bytes(&s, SR))?;
        println!("{path} : {:.0} s", s.len() as f64 / f64::from(SR));
    }
    Ok(())
}
