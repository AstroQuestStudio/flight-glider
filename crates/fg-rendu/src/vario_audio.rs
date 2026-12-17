//! Variomètre sonore : le générateur (`fg_avionique::audio`) branché sur la sortie audio de Bevy.
//!
//! Le son est calculé échantillon par échantillon dans le fil audio (source `Decodable` infinie) à partir de la vitesse
//! verticale d'énergie totale, partagée par un entier atomique. `V` coupe ou rétablit le son. Désactivé en capture et en
//! banc (pas de périphérique audio nécessaire).

use std::num::NonZero;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use bevy::audio::{AddAudioSource, AudioPlayer, Decodable};
use bevy::prelude::*;
use fg_avionique::audio::{StfStyle, StfVoice, VarioProfile, VarioSpec, VarioVoice, WindVoice};
use fg_avionique::cable::CableVoice;
use fg_sim::Status;

use crate::{Args, Clock};

const SAMPLE_RATE: u32 = 44_100;

/// Nom du seul planeur simulé aujourd'hui (clé du fichier `config/vario-par-planeur.txt`).
const GLIDER_NAME: &str = "ASH 31 Mi";

/// Variomètre du planeur d'après `config/vario-par-planeur.txt`, s'il existe et s'il cite ce planeur. Une ligne illisible
/// est signalée et ignorée (rien n'est deviné).
fn fleet_spec() -> Option<VarioSpec> {
    let text = std::fs::read_to_string("config/vario-par-planeur.txt").ok()?;
    match fg_avionique::fleet::parse_vario_config(&text) {
        Ok(entries) => {
            let spec = fg_avionique::fleet::spec_for(&entries, GLIDER_NAME).copied();
            if spec.is_none() {
                eprintln!(
                    "config/vario-par-planeur.txt : pas de ligne pour « {GLIDER_NAME} » (profil par défaut)"
                );
            }
            spec
        }
        Err(e) => {
            eprintln!("config/vario-par-planeur.txt illisible, ignoré : {e}");
            None
        }
    }
}

/// Source audio infinie : le variomètre.
#[derive(Asset, TypePath, Clone)]
pub struct VarioTone {
    vz: Arc<AtomicU64>,
    spec: VarioSpec,
    /// Vitesse à voler (m/s), vitesse air (m/s) et mode du son : 0 variomètre, 1 vitesse (style XCSoar), 2 vitesse (style Borgelt).
    target: Arc<AtomicU64>,
    airspeed: Arc<AtomicU64>,
    mode: Arc<AtomicU64>,
}

pub struct VarioDecoder {
    vz: Arc<AtomicU64>,
    voice: VarioVoice,
    target: Arc<AtomicU64>,
    airspeed: Arc<AtomicU64>,
    mode: Arc<AtomicU64>,
    stf_xcsoar: StfVoice,
    stf_borgelt: StfVoice,
}

impl Iterator for VarioDecoder {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let sr = SAMPLE_RATE as f64;
        Some(match self.mode.load(Ordering::Relaxed) {
            1 | 2 => {
                let target = f64::from_bits(self.target.load(Ordering::Relaxed));
                let air = f64::from_bits(self.airspeed.load(Ordering::Relaxed));
                if self.mode.load(Ordering::Relaxed) == 1 {
                    self.stf_xcsoar.sample(target, air, sr)
                } else {
                    self.stf_borgelt.sample(target, air, sr)
                }
            }
            _ => {
                let vz = f64::from_bits(self.vz.load(Ordering::Relaxed));
                self.voice.sample(vz, sr)
            }
        })
    }
}

impl rodio::Source for VarioDecoder {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> rodio::ChannelCount {
        NonZero::new(1).expect("un canal")
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        NonZero::new(SAMPLE_RATE).expect("fréquence non nulle")
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

impl Decodable for VarioTone {
    type Decoder = VarioDecoder;

    fn decoder(&self) -> VarioDecoder {
        VarioDecoder {
            vz: self.vz.clone(),
            voice: VarioVoice::with_spec(self.spec),
            target: self.target.clone(),
            airspeed: self.airspeed.clone(),
            mode: self.mode.clone(),
            stf_xcsoar: StfVoice::new(StfStyle::XcSoar),
            stf_borgelt: StfVoice::new(StfStyle::Borgelt),
        }
    }
}

/// Source audio infinie : le bruit de l'air (vitesse air partagée comme pour le variomètre).
#[derive(Asset, TypePath, Clone)]
pub struct WindTone {
    airspeed: Arc<AtomicU64>,
    airbrake: Arc<AtomicU64>,
    buffet: Arc<AtomicU64>,
    rumble: Arc<AtomicU64>,
}

pub struct WindDecoder {
    airspeed: Arc<AtomicU64>,
    airbrake: Arc<AtomicU64>,
    buffet: Arc<AtomicU64>,
    rumble: Arc<AtomicU64>,
    voice: WindVoice,
    phase: f64,
}

impl Iterator for WindDecoder {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let v = f64::from_bits(self.airspeed.load(Ordering::Relaxed));
        let ab = f64::from_bits(self.airbrake.load(Ordering::Relaxed)).clamp(0.0, 1.0);
        let bf = f64::from_bits(self.buffet.load(Ordering::Relaxed)).clamp(0.0, 1.0);
        let rb = f64::from_bits(self.rumble.load(Ordering::Relaxed)).clamp(0.0, 1.0);
        // Aérofreins : augmente le souffle et module une turbulence haute fréquence sans allocation.
        let base = self.voice.sample(v * (1.0 + 0.32 * ab), SAMPLE_RATE as f64);
        self.phase += 1.0 / SAMPLE_RATE as f64;
        if self.phase > 10.0 {
            self.phase -= 10.0;
        }
        let stall_mod =
            (self.phase * std::f64::consts::TAU * 22.0).sin() as f32 * (bf as f32) * 0.085;
        let wheel_roll = ((self.phase * std::f64::consts::TAU * 15.0).sin()
            + 0.5 * (self.phase * std::f64::consts::TAU * 31.0).sin())
            as f32
            * (rb as f32)
            * 0.065;
        Some((base + stall_mod + wheel_roll).clamp(-1.0, 1.0))
    }
}

impl rodio::Source for WindDecoder {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> rodio::ChannelCount {
        NonZero::new(1).expect("un canal")
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        NonZero::new(SAMPLE_RATE).expect("fréquence non nulle")
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

impl Decodable for WindTone {
    type Decoder = WindDecoder;

    fn decoder(&self) -> WindDecoder {
        WindDecoder {
            airspeed: self.airspeed.clone(),
            airbrake: self.airbrake.clone(),
            buffet: self.buffet.clone(),
            rumble: self.rumble.clone(),
            voice: WindVoice::new(),
            phase: 0.0,
        }
    }
}

/// Source audio infinie : le câble de remorquage (tension et niveau d'à-coup partagés avec le fil audio).
#[derive(Asset, TypePath, Clone)]
pub struct CableTone {
    tension: Arc<AtomicU64>,
    jerk: Arc<AtomicU64>,
}

pub struct CableDecoder {
    tension: Arc<AtomicU64>,
    jerk: Arc<AtomicU64>,
    voice: CableVoice,
}

impl Iterator for CableDecoder {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let t = f64::from_bits(self.tension.load(Ordering::Relaxed));
        let j = f64::from_bits(self.jerk.load(Ordering::Relaxed));
        Some(self.voice.sample(t, j, SAMPLE_RATE as f64))
    }
}

impl rodio::Source for CableDecoder {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> rodio::ChannelCount {
        NonZero::new(1).expect("un canal")
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        NonZero::new(SAMPLE_RATE).expect("fréquence non nulle")
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

impl Decodable for CableTone {
    type Decoder = CableDecoder;

    fn decoder(&self) -> CableDecoder {
        CableDecoder {
            tension: self.tension.clone(),
            jerk: self.jerk.clone(),
            voice: CableVoice::new(),
        }
    }
}

/// Vitesse verticale et vitesse air envoyées au fil audio, et interrupteur du son.
#[derive(Resource)]
pub struct VarioAudio {
    vz: Arc<AtomicU64>,
    airspeed: Arc<AtomicU64>,
    airbrake: Arc<AtomicU64>,
    buffet: Arc<AtomicU64>,
    rumble: Arc<AtomicU64>,
    target: Arc<AtomicU64>,
    mode: Arc<AtomicU64>,
    /// Tension du câble (N) et niveau d'à-coup (0 à 1) pour le son du câble.
    tension: Arc<AtomicU64>,
    jerk: Arc<AtomicU64>,
    pub on: bool,
}

/// MacCready utilisé pour la vitesse à adopter (m/s) : valeur fixe en attendant un réglage par le pilote.
const MACCREADY: f64 = 1.0;

impl VarioAudio {
    /// Libellé du mode sonore pour le HUD.
    pub fn label(&self) -> &'static str {
        match self.mode.load(Ordering::Relaxed) {
            1 => "vitesse (XCSoar)",
            2 => "vitesse (Borgelt)",
            _ => "variomètre",
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_audio_source::<VarioTone>()
        .add_audio_source::<WindTone>()
        .add_audio_source::<CableTone>();
}

pub fn setup(
    mut commands: Commands,
    mut tones: ResMut<Assets<VarioTone>>,
    mut winds: ResMut<Assets<WindTone>>,
    mut cables: ResMut<Assets<CableTone>>,
    args: Res<Args>,
) {
    let vz = Arc::new(AtomicU64::new(0f64.to_bits()));
    let airspeed = Arc::new(AtomicU64::new(0f64.to_bits()));
    let airbrake = Arc::new(AtomicU64::new(0f64.to_bits()));
    let buffet = Arc::new(AtomicU64::new(0f64.to_bits()));
    let rumble = Arc::new(AtomicU64::new(0f64.to_bits()));
    let target = Arc::new(AtomicU64::new(0f64.to_bits()));
    let mode = Arc::new(AtomicU64::new(0));
    let tension = Arc::new(AtomicU64::new(0f64.to_bits()));
    let jerk = Arc::new(AtomicU64::new(0f64.to_bits()));
    // Pas de son pendant les captures et le banc.
    if args.capture.is_none() && args.bench.is_none() {
        // Priorité : `--vario` ; sinon le fichier du club (`config/vario-par-planeur.txt`) pour ce planeur ; sinon le
        // profil par défaut. Aucune affectation n'est inventée : un planeur absent du fichier garde le défaut.
        let spec = match args.vario.as_deref().and_then(VarioProfile::parse) {
            Some(p) => VarioSpec::new(p),
            None => fleet_spec().unwrap_or_else(|| VarioSpec::new(VarioProfile::default())),
        };
        let profile = spec.profile;
        eprintln!("variomètre sonore : profil {}", profile.name());
        let handle = tones.add(VarioTone {
            vz: vz.clone(),
            spec,
            target: target.clone(),
            airspeed: airspeed.clone(),
            mode: mode.clone(),
        });
        commands.spawn((
            AudioPlayer::<VarioTone>(handle),
            crate::session::FlightEntity,
        ));
        let wind = winds.add(WindTone {
            airspeed: airspeed.clone(),
            airbrake: airbrake.clone(),
            buffet: buffet.clone(),
            rumble: rumble.clone(),
        });
        commands.spawn((AudioPlayer::<WindTone>(wind), crate::session::FlightEntity));
        let cable = cables.add(CableTone {
            tension: tension.clone(),
            jerk: jerk.clone(),
        });
        commands.spawn((
            AudioPlayer::<CableTone>(cable),
            crate::session::FlightEntity,
        ));
    }
    commands.insert_resource(VarioAudio {
        vz,
        airspeed,
        airbrake,
        buffet,
        rumble,
        target,
        mode,
        tension,
        jerk,
        on: true,
    });
}

pub fn update(
    mut audio: ResMut<VarioAudio>,
    clock: Res<Clock>,
    keys: Res<ButtonInput<KeyCode>>,
    keybinds: Res<crate::keybinds::Keybinds>,
    feel: Res<crate::tow_feel::TowFeel>,
) {
    let _prof = crate::prof::scope("vario_audio::update");
    if keys.just_pressed(keybinds.key(crate::keybinds::BindAction::VarioProfile)) {
        audio.on = !audio.on;
    }
    // K : variomètre → vitesse à adopter (XCSoar) → vitesse à adopter (Borgelt) → variomètre.
    if keys.just_pressed(keybinds.key(crate::keybinds::BindAction::VarioMode)) {
        let m = (audio.mode.load(Ordering::Relaxed) + 1) % 3;
        audio.mode.store(m, Ordering::Relaxed);
    }
    let s = &clock.cur;
    let vz = if audio.on && !clock.paused && s.status == Status::Flying {
        s.te_vario
    } else {
        0.0
    };
    audio.vz.store(vz.to_bits(), Ordering::Relaxed);
    let active = audio.on && !clock.paused;
    let air = if active && (s.status == Status::Flying || s.agl < 1.0) {
        s.airspeed
    } else {
        0.0
    };
    audio.airspeed.store(air.to_bits(), Ordering::Relaxed);
    let ab = if active { s.controls.airbrake } else { 0.0 };
    let bf = if active && s.status == Status::Flying && s.attached < 0.78 {
        ((0.78 - s.attached) / 0.55).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let rb = if active && s.agl < 0.48 && s.vel.truncate().length() > 1.2 {
        (s.vel.truncate().length() / 22.0).clamp(0.0, 1.0)
    } else {
        0.0
    };
    audio.airbrake.store(ab.to_bits(), Ordering::Relaxed);
    audio.buffet.store(bf.to_bits(), Ordering::Relaxed);
    audio.rumble.store(rb.to_bits(), Ordering::Relaxed);
    // Son du câble : tension câble tendu seulement, silence sinon (largué, rompu, mou, son coupé par V).
    let (tension, jerk) = match s.tow {
        Some(t) if audio.on && !clock.paused && matches!(t.status, fg_sim::TowStatus::Attached) => {
            (t.tension, f64::from(feel.jerk_level()))
        }
        _ => (0.0, 0.0),
    };
    audio.tension.store(tension.to_bits(), Ordering::Relaxed);
    audio.jerk.store(jerk.to_bits(), Ordering::Relaxed);
    // Vitesse à voler de MacCready (polaire générique de `fg-avionique`, pas celle du planeur : NON VÉRIFIÉ), air
    // montant ou descendant pris sur place, sans vent de face.
    let target = fg_avionique::speed_to_fly(MACCREADY, s.air_w, 0.0);
    audio.target.store(target.to_bits(), Ordering::Relaxed);
}
