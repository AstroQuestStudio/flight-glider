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
use fg_avionique::ambiance::{Ambiance, Choc, Entrees, REGIME_PLEIN};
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
    gain: Arc<AtomicU64>,
    vz: Arc<AtomicU64>,
    spec: VarioSpec,
    /// Vitesse à voler (m/s), vitesse air (m/s) et mode du son : 0 variomètre, 1 vitesse (style XCSoar), 2 vitesse (style Borgelt).
    target: Arc<AtomicU64>,
    airspeed: Arc<AtomicU64>,
    mode: Arc<AtomicU64>,
}

pub struct VarioDecoder {
    gain: Arc<AtomicU64>,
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
        let gain = f64::from_bits(self.gain.load(Ordering::Relaxed)) as f32;
        let s = match self.mode.load(Ordering::Relaxed) {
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
        };
        Some(s * gain)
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
            gain: self.gain.clone(),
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
    gain: Arc<AtomicU64>,
    airspeed: Arc<AtomicU64>,
    airbrake: Arc<AtomicU64>,
}

pub struct WindDecoder {
    gain: Arc<AtomicU64>,
    airspeed: Arc<AtomicU64>,
    airbrake: Arc<AtomicU64>,
    voice: WindVoice,
}

impl Iterator for WindDecoder {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let v = f64::from_bits(self.airspeed.load(Ordering::Relaxed));
        let ab = f64::from_bits(self.airbrake.load(Ordering::Relaxed)).clamp(0.0, 1.0);
        let gain = f64::from_bits(self.gain.load(Ordering::Relaxed)) as f32;
        // Aérofreins : le souffle général monte ; leur bruit propre, le buffet et le roulement sont dans l'ambiance.
        let s = self.voice.sample(v * (1.0 + 0.32 * ab), SAMPLE_RATE as f64);
        Some((s * gain).clamp(-1.0, 1.0))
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
            gain: self.gain.clone(),
            airspeed: self.airspeed.clone(),
            airbrake: self.airbrake.clone(),
            voice: WindVoice::new(),
        }
    }
}

/// Source audio infinie : le câble de remorquage (tension et niveau d'à-coup partagés avec le fil audio).
#[derive(Asset, TypePath, Clone)]
pub struct CableTone {
    gain: Arc<AtomicU64>,
    tension: Arc<AtomicU64>,
    jerk: Arc<AtomicU64>,
}

pub struct CableDecoder {
    gain: Arc<AtomicU64>,
    tension: Arc<AtomicU64>,
    jerk: Arc<AtomicU64>,
    voice: CableVoice,
}

impl Iterator for CableDecoder {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let t = f64::from_bits(self.tension.load(Ordering::Relaxed));
        let j = f64::from_bits(self.jerk.load(Ordering::Relaxed));
        let gain = f64::from_bits(self.gain.load(Ordering::Relaxed)) as f32;
        Some(self.voice.sample(t, j, SAMPLE_RATE as f64) * gain)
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
            gain: self.gain.clone(),
            tension: self.tension.clone(),
            jerk: self.jerk.clone(),
            voice: CableVoice::new(),
        }
    }
}

/// Valeurs partagées avec le fil audio de l'ambiance : les neuf champs d'[`Entrees`], puis le gain et les compteurs de
/// chocs (toucher, avec sa vitesse ; largage).
#[derive(Default)]
struct Partage {
    valeurs: [AtomicU64; 9],
    gain: AtomicU64,
    touchers: AtomicU64,
    vz_toucher: AtomicU64,
    largages: AtomicU64,
}

impl Partage {
    fn ecrire(&self, e: &Entrees) {
        let v = [
            e.regime,
            e.gaz,
            e.distance,
            e.rapprochement,
            e.roulage,
            e.buffet,
            e.aerofreins,
            e.a_coup,
            e.sol,
        ];
        for (a, v) in self.valeurs.iter().zip(v) {
            a.store(v.to_bits(), Ordering::Relaxed);
        }
    }

    fn lire(&self) -> Entrees {
        let v: [f64; 9] =
            std::array::from_fn(|i| f64::from_bits(self.valeurs[i].load(Ordering::Relaxed)));
        Entrees {
            regime: v[0],
            gaz: v[1],
            distance: v[2],
            rapprochement: v[3],
            roulage: v[4],
            buffet: v[5],
            aerofreins: v[6],
            a_coup: v[7],
            sol: v[8],
        }
    }
}

/// Source audio infinie : moteur, roulement, chocs, grincements, buffet, oiseaux.
#[derive(Asset, TypePath, Clone)]
pub struct AmbianceTone {
    partage: Arc<Partage>,
}

pub struct AmbianceDecoder {
    partage: Arc<Partage>,
    voix: Ambiance,
    touchers: u64,
    largages: u64,
}

impl Iterator for AmbianceDecoder {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let t = self.partage.touchers.load(Ordering::Acquire);
        if t != self.touchers {
            self.touchers = t;
            self.voix.choc(Choc::Toucher(f64::from_bits(
                self.partage.vz_toucher.load(Ordering::Relaxed),
            )));
        }
        let l = self.partage.largages.load(Ordering::Relaxed);
        if l != self.largages {
            self.largages = l;
            self.voix.choc(Choc::Largage);
        }
        let gain = f64::from_bits(self.partage.gain.load(Ordering::Relaxed)) as f32;
        Some(
            self.voix
                .echantillon(&self.partage.lire(), SAMPLE_RATE as f64)
                * gain,
        )
    }
}

impl rodio::Source for AmbianceDecoder {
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

impl Decodable for AmbianceTone {
    type Decoder = AmbianceDecoder;

    fn decoder(&self) -> AmbianceDecoder {
        AmbianceDecoder {
            partage: self.partage.clone(),
            voix: Ambiance::new(),
            touchers: self.partage.touchers.load(Ordering::Relaxed),
            largages: self.partage.largages.load(Ordering::Relaxed),
        }
    }
}

/// État d'une image à l'autre pour détecter les événements.
#[derive(Default, Clone, Copy)]
pub struct Memoire {
    au_sol: bool,
    attele: bool,
    vz: f64,
    charge: f64,
    a_coup: f64,
    instant: f64,
}

/// Ce que l'ambiance doit jouer pour cet instant de la simulation.
fn entrees(s: &fg_sim::Snapshot, a_coup: f64) -> Entrees {
    let mut e = Entrees {
        a_coup,
        ..Entrees::default()
    };
    if let Some(t) = s.tow {
        let vers = t.tug_pos - s.pos;
        let d = vers.length().max(1.0);
        e.distance = d;
        e.rapprochement = -(t.tug_vel - s.vel).dot(vers / d);
        let (regime, gaz) = if t.tug_failed {
            (0.0, 0.0)
        } else {
            use fg_sim::TowPhase as P;
            match t.phase {
                P::Parking | P::CableFree | P::HookCheck | P::Aborted => (900.0, 0.1),
                P::TugTaxi | P::SlackTakeup | P::ReadyForTakeoff => (1_200.0, 0.2),
                P::TakeoffRoll | P::Climb => (REGIME_PLEIN, 1.0),
                P::Released | P::Broken | P::Separation | P::TugReturn => (1_900.0, 0.35),
            }
        };
        (e.regime, e.gaz) = (regime, gaz);
    }
    // Moto-planeur : son propre moteur, derrière la tête du pilote, l'emporte sur un remorqueur lointain.
    if let Some(p) = s.power.filter(|p| p.rpm > 100.0) {
        e.regime = p.rpm;
        e.gaz = p.throttle;
        e.distance = 3.0;
        e.rapprochement = 0.0;
    }
    let sol = s.agl < 0.6;
    let vitesse_sol = s.vel.truncate().length();
    if sol && vitesse_sol > 1.0 {
        e.roulage = vitesse_sol;
    }
    if s.status == Status::Flying && !sol && s.attached < 0.82 {
        e.buffet = ((0.82 - s.attached) / 0.5).clamp(0.0, 1.0);
    }
    e.aerofreins = s.controls.airbrake.clamp(0.0, 1.0) * (s.airspeed / 40.0).clamp(0.0, 1.0);
    if s.agl < 25.0 {
        e.sol = (1.0 - vitesse_sol / 8.0).clamp(0.0, 1.0) * (1.0 - s.agl / 25.0).clamp(0.0, 1.0);
    }
    e
}

/// Vitesse verticale et vitesse air envoyées au fil audio, et interrupteur du son.
#[derive(Resource)]
pub struct VarioAudio {
    vz: Arc<AtomicU64>,
    airspeed: Arc<AtomicU64>,
    airbrake: Arc<AtomicU64>,
    target: Arc<AtomicU64>,
    mode: Arc<AtomicU64>,
    /// Gains des curseurs variomètre, vent et câble (0 à 1).
    gains: [Arc<AtomicU64>; 3],
    ambiance: Arc<Partage>,
    memoire: Memoire,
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

fn gain(pour_cent: u32) -> f64 {
    f64::from(pour_cent.min(100)) / 100.0
}

fn gains_de(c: crate::audio_cfg::AudioCfg) -> [f64; 3] {
    [gain(c.vario), gain(c.wind), gain(c.cable)]
}

fn jouer_ambiance(audio: &mut VarioAudio, s: &fg_sim::Snapshot, actif: bool, volume: f64) {
    let m = audio.memoire;
    let au_sol = s.agl < 0.6;
    let attele = s
        .tow
        .is_some_and(|t| matches!(t.status, fg_sim::TowStatus::Attached));
    // Variation du facteur de charge par seconde de simulation, lissée.
    let dt = s.time - m.instant;
    let a_coup = if dt > 1e-4 && dt < 0.5 {
        let brut = (s.load_factor - m.charge) / dt;
        m.a_coup + (brut - m.a_coup) * (dt / 0.1).min(1.0)
    } else {
        m.a_coup
    };
    // Aucun choc au premier passage ni après un saut dans le temps.
    let continu = dt > 0.0 && dt < 0.5;
    if actif && continu {
        if au_sol && !m.au_sol && m.vz < -0.25 {
            audio
                .ambiance
                .vz_toucher
                .store(m.vz.to_bits(), Ordering::Relaxed);
            audio.ambiance.touchers.fetch_add(1, Ordering::Release);
        }
        if m.attele && !attele {
            audio.ambiance.largages.fetch_add(1, Ordering::Relaxed);
        }
    }
    if dt.abs() > 1e-4 {
        audio.memoire = Memoire {
            au_sol,
            attele,
            vz: s.vel.z,
            charge: s.load_factor,
            a_coup,
            instant: s.time,
        };
    }
    audio.ambiance.ecrire(&entrees(s, a_coup));
    audio.ambiance.gain.store(
        (if actif { volume } else { 0.0 }).to_bits(),
        Ordering::Relaxed,
    );
}

pub fn plugin(app: &mut App) {
    app.add_audio_source::<VarioTone>()
        .add_audio_source::<WindTone>()
        .add_audio_source::<CableTone>()
        .add_audio_source::<AmbianceTone>();
}

pub fn setup(
    mut commands: Commands,
    mut tones: ResMut<Assets<VarioTone>>,
    mut winds: ResMut<Assets<WindTone>>,
    mut cables: ResMut<Assets<CableTone>>,
    mut ambiances: ResMut<Assets<AmbianceTone>>,
    cfg: Res<crate::audio_cfg::AudioCfg>,
    args: Res<Args>,
) {
    let vz = Arc::new(AtomicU64::new(0f64.to_bits()));
    let airspeed = Arc::new(AtomicU64::new(0f64.to_bits()));
    let airbrake = Arc::new(AtomicU64::new(0f64.to_bits()));
    let target = Arc::new(AtomicU64::new(0f64.to_bits()));
    let mode = Arc::new(AtomicU64::new(0));
    let tension = Arc::new(AtomicU64::new(0f64.to_bits()));
    let jerk = Arc::new(AtomicU64::new(0f64.to_bits()));
    let gains = gains_de(*cfg).map(|g| Arc::new(AtomicU64::new(g.to_bits())));
    let ambiance = Arc::new(Partage::default());
    ambiance
        .gain
        .store(gain(cfg.ambiance).to_bits(), Ordering::Relaxed);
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
            gain: gains[0].clone(),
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
            gain: gains[1].clone(),
            airspeed: airspeed.clone(),
            airbrake: airbrake.clone(),
        });
        commands.spawn((AudioPlayer::<WindTone>(wind), crate::session::FlightEntity));
        let amb = ambiances.add(AmbianceTone {
            partage: ambiance.clone(),
        });
        commands.spawn((
            AudioPlayer::<AmbianceTone>(amb),
            crate::session::FlightEntity,
        ));
        let cable = cables.add(CableTone {
            gain: gains[2].clone(),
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
        target,
        mode,
        gains,
        ambiance,
        memoire: Memoire::default(),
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
    cfg: Res<crate::audio_cfg::AudioCfg>,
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
    audio.airbrake.store(ab.to_bits(), Ordering::Relaxed);
    for (a, g) in audio.gains.iter().zip(gains_de(*cfg)) {
        a.store(g.to_bits(), Ordering::Relaxed);
    }
    jouer_ambiance(&mut audio, s, active, gain(cfg.ambiance));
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
