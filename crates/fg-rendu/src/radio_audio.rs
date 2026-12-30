//! Radio VHF 8,33 kHz française hors ligne (NG-18) : écoute les transitions du remorquage,
//! les swaps de fréquence cockpit et la touche PTT (`X` par défaut, réaffectable ; la pause reste sur `P`), émet le clic VHF sans allocation
//! audio et affiche le sous-titre radio sur le HUD.

use std::num::NonZero;
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};
use std::time::Duration;

use bevy::audio::{AddAudioSource, AudioPlayer, Decodable};
use bevy::prelude::*;
use fg_avionique::radio_fr::{RadioCallsign, RadioEvent, SquelchVoice};
use fg_sim::TowPhase;

use crate::{Args, Clock, Instruments};

const SAMPLE_RATE: u32 = 44_100;

/// Source audio VHF sans allocation : joue un bref squelch passe-bande quand `trigger_seq` s'incrémente.
#[derive(Asset, TypePath, Clone)]
pub struct RadioTone {
    trigger_seq: Arc<AtomicU32>,
}

pub struct RadioDecoder {
    trigger_seq: Arc<AtomicU32>,
    last_seq: u32,
    voice: SquelchVoice,
}

impl Iterator for RadioDecoder {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let cur = self.trigger_seq.load(Ordering::Relaxed);
        if cur != self.last_seq {
            self.last_seq = cur;
            self.voice.trigger(SAMPLE_RATE as f64);
        }
        Some(self.voice.next_sample())
    }
}

impl rodio::Source for RadioDecoder {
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

impl Decodable for RadioTone {
    type Decoder = RadioDecoder;

    fn decoder(&self) -> RadioDecoder {
        RadioDecoder {
            trigger_seq: self.trigger_seq.clone(),
            last_seq: self.trigger_seq.load(Ordering::Relaxed),
            voice: SquelchVoice::new(),
        }
    }
}

#[derive(Resource)]
pub struct RadioState {
    pub callsign: RadioCallsign,
    pub subtitle: String,
    pub sender: String,
    pub freq_mhz: String,
    pub ttl_s: f32,
    last_phase: Option<TowPhase>,
    last_freq_khz: u32,
    climb_announced: bool,
    trigger_seq: Arc<AtomicU32>,
}

#[derive(Component)]
pub struct RadioBanner;

#[derive(Component)]
pub struct RadioText;

pub fn plugin(app: &mut App) {
    app.add_audio_source::<RadioTone>();
}

pub fn setup(
    mut commands: Commands,
    mut tones: ResMut<Assets<RadioTone>>,
    args: Res<Args>,
    mut inst: ResMut<Instruments>,
) {
    let trigger_seq = Arc::new(AtomicU32::new(0));
    if args.capture.is_none() && args.bench.is_none() {
        let h = tones.add(RadioTone {
            trigger_seq: trigger_seq.clone(),
        });
        commands.spawn((AudioPlayer::<RadioTone>(h), crate::session::FlightEntity));
    }

    let airfield_name = args
        .lancement
        .stream_site
        .as_ref()
        .map(|z| z.0.clone())
        .unwrap_or_else(|| "Corbas".to_string());
    let terrain = args
        .lancement
        .stream_site
        .as_ref()
        .map(|site| site.0.as_str())
        .or_else(|| args.lancement.lyon.as_ref().map(|_| "LFHJ"))
        .and_then(fg_avionique::terrains::terrain);
    if let Some(canal) = terrain.and_then(|terrain| terrain.canaux.first()) {
        inst.radio.active_khz = canal.khz;
    }
    let glider_type = args
        .lancement
        .glider
        .as_deref()
        .unwrap_or("ASK 21")
        .to_string();

    commands.insert_resource(RadioState {
        callsign: RadioCallsign {
            registration: "F-CEFG".to_string(),
            glider_type,
            tug_callsign: "F-GTOW".to_string(),
            airfield_name,
        },
        subtitle: String::new(),
        sender: String::new(),
        freq_mhz: format!("{:.3}", inst.radio.active_khz as f64 / 1000.0),
        ttl_s: 0.0,
        last_phase: None,
        last_freq_khz: inst.radio.active_khz,
        climb_announced: false,
        trigger_seq,
    });

    // Bandeau sous-titre VHF discret en bas-centre du HUD (masqué quand silencieux ou HUD caché).
    commands
        .spawn((
            RadioBanner,
            crate::session::FlightEntity,
            Node {
                position_type: PositionType::Absolute,
                left: percent(22),
                right: percent(22),
                // Au-dessus des valeurs de vol (vitesse, vario, altitude), qu'il recouvrait.
                bottom: px(148),
                padding: UiRect::axes(px(16), px(8)),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(8)),
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.06, 0.11, 0.84)),
            BorderColor::all(Color::srgba(0.38, 0.82, 1.0, 0.42)),
            Visibility::Hidden,
            GlobalZIndex(2),
        ))
        .with_children(|p| {
            p.spawn((
                RadioText,
                Text::new(""),
                crate::ui::face(15.5),
                TextColor(Color::srgb(0.92, 0.97, 1.0)),
            ));
        });
}

fn emit(radio: &mut RadioState, event: RadioEvent, powered: bool, khz: u32) {
    if let Some(msg) = radio.callsign.format_transmission(event, powered, khz) {
        radio.freq_mhz = msg.freq_mhz;
        radio.sender = msg.sender;
        radio.subtitle = msg.text;
        radio.ttl_s = 6.0;
        if msg.trigger_squelch {
            radio.trigger_seq.fetch_add(1, Ordering::Relaxed);
        }
    }
}

pub fn update(
    time: Res<Time>,
    clock: Res<Clock>,
    keys: Res<ButtonInput<KeyCode>>,
    binds: Res<crate::keybinds::Keybinds>,
    inst: Res<Instruments>,
    audio: Res<crate::vario_audio::VarioAudio>,
    hud: Res<crate::hud::HudState>,
    mut radio: ResMut<RadioState>,
    mut banner: Query<&mut Visibility, With<RadioBanner>>,
    mut text_q: Query<&mut Text, With<RadioText>>,
) {
    let dt = time.delta_secs();
    if radio.ttl_s > 0.0 {
        radio.ttl_s = (radio.ttl_s - dt).max(0.0);
    }

    let powered = inst.bus.alive() && audio.on;
    let freq = inst.radio.active_khz;
    if freq != radio.last_freq_khz {
        radio.last_freq_khz = freq;
        emit(&mut radio, RadioEvent::FrequencySwap(freq), powered, freq);
    }

    let s = &clock.cur;
    if let Some(t) = s.tow {
        if radio.last_phase != Some(t.phase) {
            radio.last_phase = Some(t.phase);
            match t.phase {
                TowPhase::ReadyForTakeoff => {
                    emit(&mut radio, RadioEvent::HookupReady, powered, freq)
                }
                TowPhase::TakeoffRoll => emit(&mut radio, RadioEvent::TakeoffRoll, powered, freq),
                TowPhase::Released => emit(
                    &mut radio,
                    RadioEvent::TowRelease(s.agl.round() as i32),
                    powered,
                    freq,
                ),
                TowPhase::Broken => emit(&mut radio, RadioEvent::CableBreak, powered, freq),
                _ => {}
            }
        }
        if !radio.climb_announced && matches!(t.phase, TowPhase::Climb) && s.agl >= 150.0 {
            radio.climb_announced = true;
            emit(&mut radio, RadioEvent::AirborneClimb, powered, freq);
        }
    }

    if keys.just_pressed(binds.key(crate::keybinds::BindAction::Radio)) {
        emit(
            &mut radio,
            RadioEvent::PttCircuitReport {
                agl_m: s.agl.max(0.0).round() as i32,
            },
            powered,
            freq,
        );
    }

    let show = radio.ttl_s > 0.0 && !radio.subtitle.is_empty() && hud.visible && audio.on;
    if let Ok(mut v) = banner.single_mut() {
        *v = if show {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
    if show && let Ok(mut txt) = text_q.single_mut() {
        let formatted = format!(
            "VHF {} MHz · {} : « {} »",
            radio.freq_mhz, radio.sender, radio.subtitle
        );
        if txt.0 != formatted {
            txt.0 = formatted;
        }
    }
}
