use std::sync::mpsc::{self, Receiver, Sender};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::music::{midi_to_freq, DrumPadKind, VoiceKind};

pub enum AudioMsg {
    NoteOn {
        voice: VoiceKind,
        drum_kind: DrumPadKind,
        pitch: u8,
        velocity: f32,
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

struct ActiveVoice {
    voice: VoiceKind,
    drum_kind: DrumPadKind,
    pitch: u8,
    phase: f32,
    env: f32,
    gate: bool,
    age: f32,
    duration_secs: Option<f32>,
    fade_in: f32,
    fade_out: f32,
    fade_curve: f32,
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
                duration_secs,
                fade_in,
                fade_out,
                fade_curve,
            } => {
                let seed_base =
                    0x1234_5678_u32.wrapping_add((pitch as u32).wrapping_mul(2_654_435_761));
                let vel = velocity.clamp(0.05, 1.0);
                if let Some(v) = voices
                    .iter_mut()
                    .find(|v| v.voice == voice && v.pitch == pitch)
                {
                    v.drum_kind = drum_kind;
                    v.phase = 0.0;
                    v.env = vel;
                    v.gate = true;
                    v.age = 0.0;
                    v.duration_secs = duration_secs;
                    v.fade_in = fade_in;
                    v.fade_out = fade_out;
                    v.fade_curve = fade_curve;
                    v.noise_seed = seed_base;
                } else {
                    voices.push(ActiveVoice {
                        voice,
                        drum_kind,
                        pitch,
                        phase: 0.0,
                        env: vel,
                        gate: true,
                        age: 0.0,
                        duration_secs,
                        fade_in,
                        fade_out,
                        fade_curve,
                        noise_seed: seed_base,
                    });
                }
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
                    v.env = 0.0;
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
            let freq = midi_to_freq(v.pitch);
            let shape = v.shape_gain();

            let sample = match v.voice {
                VoiceKind::Piano => {
                    let f1 = (v.phase * std::f32::consts::TAU).sin();
                    let f2 = (v.phase * 2.0 * std::f32::consts::TAU).sin() * 0.35;
                    let f3 = (v.phase * 3.0 * std::f32::consts::TAU).sin() * 0.12;
                    v.phase = (v.phase + freq * dt) % 1.0;
                    let decay = if v.gate { 0.99995 } else { 0.9992 };
                    v.env *= decay;
                    (f1 + f2 + f3) * v.env * shape * 0.55
                }
                VoiceKind::Synth => {
                    let saw = 2.0 * v.phase - 1.0;
                    let sub = (v.phase * 0.5 * std::f32::consts::TAU).sin() * 0.5;
                    v.phase = (v.phase + freq * dt) % 1.0;
                    if v.gate {
                        v.env *= (-dt * 1.4).exp();
                    } else {
                        v.env *= (-dt * 12.0).exp();
                    }
                    (saw * 0.45 + sub) * v.env * shape * 0.45
                }
                VoiceKind::Drum => match v.drum_kind {
                    DrumPadKind::Kick => {
                        let pitch_env = (-v.age * 24.0).exp();
                        let f = freq.clamp(30.0, 140.0) + 120.0 * pitch_env;
                        let s = (v.phase * std::f32::consts::TAU).sin();
                        v.phase = (v.phase + f * dt) % 1.0;
                        v.env *= (-dt * 6.5).exp();
                        s * v.env * shape * 0.85
                    }
                    DrumPadKind::Snare => {
                        let noise = next_noise(&mut v.noise_seed);
                        let tone = (v.phase * std::f32::consts::TAU).sin() * 0.38;
                        v.phase = (v.phase + freq.clamp(90.0, 450.0) * dt) % 1.0;
                        v.env *= (-dt * 11.0).exp();
                        (noise * 0.75 + tone) * v.env * shape * 0.65
                    }
                    DrumPadKind::HiHat => {
                        let noise = next_noise(&mut v.noise_seed);
                        v.env *= (-dt * 26.0).exp();
                        noise * v.env * shape * 0.45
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
                        body * v.env * shape * 0.75
                    }
                    DrumPadKind::Cymbal => {
                        let noise = next_noise(&mut v.noise_seed);
                        let ring = (v.phase * std::f32::consts::TAU).sin() * 0.2;
                        v.phase = (v.phase + (freq * 2.5).clamp(400.0, 3200.0) * dt) % 1.0;
                        v.env *= (-dt * 4.2).exp();
                        (noise * 0.85 + ring) * v.env * shape * 0.42
                    }
                },
            };

            mix += sample;
        }

        voices.retain(|v| v.env > 0.0001);
        let out = (mix * 1.4).tanh();
        for ch in frame.iter_mut() {
            *ch = out;
        }
    }
}