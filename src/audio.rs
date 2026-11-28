use std::sync::mpsc::{self, Receiver, Sender};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::music::{midi_to_freq, DrumPadKind, VoiceKind};

const DECLICK_ATTACK_SECS: f32 = 0.005;
const DECLICK_RETIRE_SECS: f32 = 0.004;

pub enum AudioMsg {
    NoteOn {
        voice: VoiceKind,
        drum_kind: DrumPadKind,
        pitch: u8,
        velocity: f32,
        pressure: f32,
        duration_secs: Option<f32>,
        fade_in: f32,
        fade_out: f32,
        fade_curve: f32,
    },
    NoteOff {
        voice: VoiceKind,
        pitch: u8,
    },
    AllOff,
}

#[derive(Clone, Copy, Debug)]
struct VoiceEnvelopeSpec {
    release_secs: f32,
    vibrato_rate_hz: f32,
    vibrato_semitones: f32,
}

fn envelope_spec_for(voice: VoiceKind) -> VoiceEnvelopeSpec {
    match voice {
        VoiceKind::Piano => VoiceEnvelopeSpec {
            release_secs: 0.28,
            vibrato_rate_hz: 0.0,
            vibrato_semitones: 0.0,
        },
        VoiceKind::Synth => VoiceEnvelopeSpec {
            release_secs: 0.09,
            vibrato_rate_hz: 5.2,
            vibrato_semitones: 0.04,
        },
        VoiceKind::Drum => VoiceEnvelopeSpec {
            release_secs: 0.04,
            vibrato_rate_hz: 0.0,
            vibrato_semitones: 0.0,
        },
    }
}

struct ActiveVoice {
    voice: VoiceKind,
    drum_kind: DrumPadKind,
    pitch: u8,
    phase: f32,
    lfo_phase: f32,
    env: f32,
    release_env: f32,
    declick: f32,
    gate: bool,
    retiring: bool,
    pressure: f32,
    age: f32,
    duration_secs: Option<f32>,
    fade_in: f32,
    fade_out: f32,
    fade_curve: f32,
    spec: VoiceEnvelopeSpec,
    noise_seed: u32,
}

impl ActiveVoice {
    fn shape_gain(&self) -> f32 {
        let Some(dur) = self.duration_secs.filter(|&d| d > 0.001) else {
            return 1.0;
        };
        let t = (self.age / dur).clamp(0.0, 1.0);
        let curve = self.fade_curve.clamp(0.25, 3.0);
        let mut g = 1.0_f32;
        if self.fade_in > 0.001 && t < self.fade_in {
            g *= (t / self.fade_in).clamp(0.0, 1.0).powf(curve);
        }
        let out_start = (1.0 - self.fade_out).clamp(0.0, 1.0);
        if self.fade_out > 0.001 && t > out_start {
            g *= ((1.0 - t) / self.fade_out).clamp(0.0, 1.0).powf(curve);
        }
        g
    }

    fn update_envelopes(&mut self, dt: f32) {
        if !self.retiring {
            let step = dt / DECLICK_ATTACK_SECS.max(0.0005);
            self.declick = (self.declick + step).min(1.0);
        } else {
            let step = dt / DECLICK_RETIRE_SECS.max(0.0005);
            self.declick = (self.declick - step).max(0.0);
        }

        if !self.gate {
            let rel_secs = self.spec.release_secs.max(0.005);
            self.release_env = (self.release_env - dt / rel_secs).max(0.0);
        }
    }

    fn effective_freq(&self) -> f32 {
        let base = midi_to_freq(self.pitch);
        if self.spec.vibrato_rate_hz > 0.0 && self.spec.vibrato_semitones > 0.0 {
            let vib_lfo = (self.lfo_phase * std::f32::consts::TAU).sin();
            let semitone_offset = vib_lfo * self.spec.vibrato_semitones;
            base * 2.0_f32.powf(semitone_offset / 12.0)
        } else {
            base
        }
    }
}

pub fn spawn_audio_engine() -> Result<(Sender<AudioMsg>, cpal::Stream, String), String> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or_else(|| "No default audio output device found".to_string())?;
    let dev_name = device.name().unwrap_or_else(|_| "Default Device".to_string());
    let config = device
        .default_output_config()
        .map_err(|e| format!("Audio config error on '{dev_name}': {e}"))?;

    let sample_rate = config.sample_rate().0.max(1) as f32;
    let channels = (config.channels() as usize).max(1);
    let sample_format = config.sample_format();
    let info = format!(
        "Audio: {dev_name} ({} Hz, {}ch, {:?})",
        config.sample_rate().0,
        channels,
        sample_format
    );

    let (tx, rx) = mpsc::channel::<AudioMsg>();
    let mut voices: Vec<ActiveVoice> = Vec::new();
    let err_fn = |err| eprintln!("Audio stream error: {err}");

    let stream = match sample_format {
        cpal::SampleFormat::F32 => device.build_output_stream(
            &config.into(),
            move |data: &mut [f32], _| {
                process_audio(&rx, &mut voices, sample_rate, channels, data);
            },
            err_fn,
            None,
        ),
        cpal::SampleFormat::I16 => device.build_output_stream(
            &config.into(),
            move |data: &mut [i16], _| {
                let mut tmp = vec![0.0_f32; data.len()];
                process_audio(&rx, &mut voices, sample_rate, channels, &mut tmp);
                for (dst, &src) in data.iter_mut().zip(tmp.iter()) {
                    *dst = (src.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                }
            },
            err_fn,
            None,
        ),
        cpal::SampleFormat::U16 => device.build_output_stream(
            &config.into(),
            move |data: &mut [u16], _| {
                let mut tmp = vec![0.0_f32; data.len()];
                process_audio(&rx, &mut voices, sample_rate, channels, &mut tmp);
                for (dst, &src) in data.iter_mut().zip(tmp.iter()) {
                    let norm = (src.clamp(-1.0, 1.0) + 1.0) * 0.5;
                    *dst = (norm * u16::MAX as f32) as u16;
                }
            },
            err_fn,
            None,
        ),
        other => return Err(format!("Unsupported sample format: {other:?}")),
    }
    .map_err(|e| format!("Failed to build audio stream: {e}"))?;

    stream.play().map_err(|e| format!("Failed to start stream: {e}"))?;
    Ok((tx, stream, info))
}

fn next_noise(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    ((*seed >> 8) as f32 / 16_777_216.0) * 2.0 - 1.0
}

fn process_audio(
    rx: &Receiver<AudioMsg>,
    voices: &mut Vec<ActiveVoice>,
    sample_rate: f32,
    channels: usize,
    output: &mut [f32],
) {
    while let Ok(msg) = rx.try_recv() {
        match msg {
            AudioMsg::NoteOn {
                voice,
                drum_kind,
                pitch,
                velocity,
                pressure,
                duration_secs,
                fade_in,
                fade_out,
                fade_curve,
            } => {
                // Retire any active gated voice on the same (voice, pitch) with a
                // brief de-click ramp while starting the fresh voice cleanly.
                for v in voices.iter_mut() {
                    if v.voice == voice && v.pitch == pitch && v.gate {
                        v.gate = false;
                        v.retiring = true;
                    }
                }

                let seed_base =
                    0x1234_5678_u32.wrapping_add((pitch as u32).wrapping_mul(2_654_435_761));
                let vel = velocity.clamp(0.05, 1.0);
                let spec = envelope_spec_for(voice);
                voices.push(ActiveVoice {
                    voice,
                    drum_kind,
                    pitch,
                    phase: 0.0,
                    lfo_phase: 0.0,
                    env: vel,
                    release_env: 1.0,
                    declick: 0.0,
                    gate: true,
                    retiring: false,
                    pressure: pressure.clamp(0.0, 1.0),
                    age: 0.0,
                    duration_secs,
                    fade_in,
                    fade_out,
                    fade_curve,
                    spec,
                    noise_seed: seed_base,
                });
            }
            AudioMsg::NoteOff { voice, pitch } => {
                for v in voices.iter_mut() {
                    if v.voice == voice && v.pitch == pitch {
                        v.gate = false;
                    }
                }
            }
            AudioMsg::AllOff => {
                for v in voices.iter_mut() {
                    v.gate = false;
                    v.retiring = true;
                }
            }
        }
    }

    let dt = 1.0 / sample_rate;
    let ch_count = channels.max(1);

    for frame in output.chunks_mut(ch_count) {
        let mut mix = 0.0_f32;

        for v in voices.iter_mut() {
            v.age += dt;
            v.update_envelopes(dt);

            if v.spec.vibrato_rate_hz > 0.0 {
                v.lfo_phase = (v.lfo_phase + v.spec.vibrato_rate_hz * dt) % 1.0;
            }

            let freq = v.effective_freq();
            let shape = v.shape_gain();
            let anti_click = v.declick * v.declick;
            let rel_curve = v.release_env * v.release_env;

            let sample = match v.voice {
                VoiceKind::Piano => {
                    let f1 = (v.phase * std::f32::consts::TAU).sin();
                    let f2 = (v.phase * 2.0 * std::f32::consts::TAU).sin() * 0.35;
                    let f3 = (v.phase * 3.0 * std::f32::consts::TAU).sin() * 0.12;
                    v.phase = (v.phase + freq * dt) % 1.0;
                    // Continuous natural decay while held; smooth damper release after key-up.
                    v.env *= (-dt * 0.55).exp();
                    (f1 + f2 + f3) * v.env * rel_curve * shape * anti_click * 0.55
                }
                VoiceKind::Synth => {
                    let saw = 2.0 * v.phase - 1.0;
                    let sub = (v.phase * 0.5 * std::f32::consts::TAU).sin() * 0.5;
                    v.phase = (v.phase + freq * dt) % 1.0;
                    if v.gate {
                        v.env *= (-dt * 0.18).exp();
                    }
                    (saw * 0.45 + sub) * v.env * rel_curve * shape * anti_click * 0.45
                }
                VoiceKind::Drum => match v.drum_kind {
                    DrumPadKind::Kick => {
                        let pitch_env = (-v.age * 24.0).exp();
                        let f = freq.clamp(30.0, 140.0) + 120.0 * pitch_env;
                        let s = (v.phase * std::f32::consts::TAU).sin();
                        v.phase = (v.phase + f * dt) % 1.0;
                        v.env *= (-dt * 6.5).exp();
                        s * v.env * rel_curve * shape * anti_click * 0.85
                    }
                    DrumPadKind::Snare => {
                        let noise = next_noise(&mut v.noise_seed);
                        let tone = (v.phase * std::f32::consts::TAU).sin() * 0.38;
                        v.phase = (v.phase + freq.clamp(90.0, 450.0) * dt) % 1.0;
                        v.env *= (-dt * 11.0).exp();
                        (noise * 0.75 + tone) * v.env * rel_curve * shape * anti_click * 0.65
                    }
                    DrumPadKind::HiHat => {
                        let noise = next_noise(&mut v.noise_seed);
                        v.env *= (-dt * 26.0).exp();
                        noise * v.env * rel_curve * shape * anti_click * 0.45
                    }
                    DrumPadKind::HighTom | DrumPadKind::FloorTom => {
                        let pitch_drop = (-v.age * 14.0).exp();
                        let f = freq * (1.0 + 0.35 * pitch_drop);
                        let body = (v.phase * std::f32::consts::TAU).sin();
                        v.phase = (v.phase + f * dt) % 1.0;
                        let decay_rate = match v.drum_kind {
                            DrumPadKind::HighTom => 9.5,
                            _ => 7.0,
                        };
                        v.env *= (-dt * decay_rate).exp();
                        body * v.env * rel_curve * shape * anti_click * 0.75
                    }
                    DrumPadKind::Cymbal => {
                        let noise = next_noise(&mut v.noise_seed);
                        let ring = (v.phase * std::f32::consts::TAU).sin() * 0.2;
                        v.phase = (v.phase + (freq * 2.5).clamp(400.0, 3200.0) * dt) % 1.0;
                        v.env *= (-dt * 4.2).exp();
                        (noise * 0.85 + ring) * v.env * rel_curve * shape * anti_click * 0.42
                    }
                },
            };

            mix += sample;
        }

        voices.retain(|v| v.env > 0.0001 && v.release_env > 0.0001 && v.declick > 0.0001);
        let out = (mix * 1.4).tanh();
        for ch in frame.iter_mut() {
            *ch = out;
        }
    }
}