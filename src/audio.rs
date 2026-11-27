//! Tiny software synthesizer on top of rodio. Every voice is rendered into a
//! plain sample buffer and appended to a sink, so playback stays trivially
//! simple and crash-free. Quality is intentionally "workshop grade": enough
//! to tell instruments apart and judge your arrangement.

use std::sync::{Arc, Mutex};

use rodio::{OutputStreamBuilder, Sink, Source};

use crate::model::{default_note_duration, midi_to_freq, InstrumentKind};

/// A mono PCM buffer played back as one source.
struct BufferSource {
    buf: Vec<f32>,
    pos: usize,
    sample_rate: u32,
}

impl Source for BufferSource {
    type Item = f32;
    fn next(&mut self) -> Option<Self::Item> {
        if self.pos < self.buf.len() {
            let s = self.buf[self.pos];
            self.pos += 1;
            Some(s)
        } else {
            None
        }
    }
    fn current_frame_len(&self) -> Option<usize> {
        Some(self.buf.len().saturating_sub(self.pos))
    }
    fn channels(&self) -> usize {
        1
    }
    fn sample_rate(&self) -> usize {
        self.sample_rate as usize
    }
}

/// Deterministic noise source (xorshift64).
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Rng(if seed == 0 { 0x9E3779B97F4A7C15 } else { seed })
    }
    /// Uniform float in [-1, 1].
    fn next_f32(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        (x as f32 / u32::MAX as f32 * 2.0 - 1.0).clamp(-1.0, 1.0)
    }
}

pub struct Audio {
    sink: Sink,
    sample_rate: u32,
}

impl Audio {
    pub fn new() -> anyhow::Result<Self> {
        let rate = Arc::new(Mutex::new(48_000u32));
        let captured = Arc::clone(&rate);
        let (_stream, handle) = OutputStreamBuilder::global_default().build(move |cfg, cb| {
            *captured.lock().unwrap_or_else(|e| e.into_inner()) = cfg.sample_rate;
            cb(cfg)
        })?;
        let sink = Sink::connect_new(&handle)?;
        Ok(Audio {
            sink,
            sample_rate: *rate.lock().unwrap_or_else(|e| e.into_inner()),
        })
    }

    /// Play a single note immediately (preview or scheduled event).
    pub fn play(&self, kind: InstrumentKind, pitch: u8, velocity: f32) {
        if velocity <= 0.0 {
            return;
        }
        let dur = default_note_duration(kind);
        let mut buf: Vec<f32> = match kind {
            InstrumentKind::GrandPiano => render_piano(self.sample_rate, midi_to_freq(pitch), dur),
            InstrumentKind::ElectricPiano => {
                render_epiano(self.sample_rate, midi_to_freq(pitch), dur)
            }
            InstrumentKind::SynthLead => render_lead(self.sample_rate, midi_to_freq(pitch), dur),
            InstrumentKind::Bass => render_bass(self.sample_rate, midi_to_freq(pitch), dur),
            InstrumentKind::DrumKit => render_drum(self.sample_rate, pitch),
        };
        normalize(&mut buf, 0.85 * velocity);
        self.sink.append(BufferSource {
            buf,
            pos: 0,
            sample_rate: self.sample_rate,
        });
    }

    pub fn pause(&self) {
        // We don't need to keep anything around; events are fire-and-forget.
    }
}

fn normalize(buf: &mut [f32], peak: f32) {
    let max = buf.iter().fold(0f32, |m, &s| m.max(s.abs()));
    if max > 1e-6 {
        let g = (peak / max).min(1.0);
        for s in buf.iter_mut() {
            *s *= g;
        }
    }
}

fn attack(t: f64, ms: f64) -> f64 {
    (t / ms).min(1.0)
}

// ---------------------------------------------------------------- melodic ---

fn render_piano(sr: u32, freq: f64, dur: f64) -> Vec<f32> {
    let n = (sr as f64 * dur) as usize;
    let mut out = vec![0f32; n];
    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f64 / sr as f64;
        let env = attack(t, 0.004) * (-t * 5.5).exp();
        let mut v = 0.0f64;
        for h in 1..=8u32 {
            let amp = (1.0 / h as f64).powf(1.4);
            // Slight inharmonicity makes it read as "piano" rather than organ.
            let f = freq * h as f64 * (1.0 + 0.0008 * (h as f64).powi(2));
            v += amp * (2.0 * std::f64::consts::PI * f * t).sin();
        }
        *s = (v * env * 0.22) as f32;
    }
    out
}

fn render_epiano(sr: u32, freq: f64, dur: f64) -> Vec<f32> {
    let n = (sr as f64 * dur) as usize;
    let mut out = vec![0f32; n];
    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f64 / sr as f64;
        let env = attack(t, 0.002) * (-t * 7.0).exp();
        let vib = 1.0 + 0.004 * (2.0 * std::f64::consts::PI * 5.5 * t).sin();
        let mut v = 0.0f64;
        for h in 1..=6u32 {
            let amp = (1.0 / h as f64).powf(0.8);
            v += amp * (2.0 * std::f64::consts::PI * freq * h as f64 * vib * t).sin();
        }
        *s = (v * env * 0.25) as f32;
    }
    out
}

fn render_lead(sr: u32, freq: f64, dur: f64) -> Vec<f32> {
    let n = (sr as f64 * dur) as usize;
    let release = 0.08;
    let mut out = vec![0f32; n];
    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f64 / sr as f64;
        let env = if t < 0.015 {
            t / 0.015
        } else if t > dur - release {
            ((dur - t) / release).max(0.0)
        } else {
            1.0
        };
        // Saw-ish: odd harmonics with 1/h rolloff.
        let mut v = 0.0f64;
        for h in (1..=9u32).step_by(2) {
            v += (1.0 / h as f64) * (2.0 * std::f64::consts::PI * freq * h as f64 * t).sin();
        }
        *s = (v * env * 0.18) as f32;
    }
    out
}

fn render_bass(sr: u32, freq: f64, dur: f64) -> Vec<f32> {
    let n = (sr as f64 * dur) as usize;
    let mut out = vec![0f32; n];
    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f64 / sr as f64;
        let env = attack(t, 0.003) * (-t * 7.0).exp();
        let v = (2.0 * std::f64::consts::PI * freq * t).sin()
            + 0.35 * (2.0 * std::f64::consts::PI * freq * 2.0 * t).sin()
            + 0.12 * (2.0 * std::f64::consts::PI * freq * 3.0 * t).sin();
        *s = (v * env * 0.3) as f32;
    }
    out
}

// ------------------------------------------------------------------ drums ---

fn render_drum(sr: u32, voice: u8) -> Vec<f32> {
    match voice {
        35 | 36 => kick(sr),
        37 => stick(sr),
        38 => snare(sr),
        39 => clap(sr),
        40 | 42 => hat(sr, 0.06),
        43 => hat(sr, 0.12),
        44 => tom(sr, 95.0),
        45 => tom(sr, 75.0),
        46 => hat(sr, 0.35),
        47 => tom(sr, 55.0),
        48 => agogo(sr),
        _ => kick(sr),
    }
}

fn kick(sr: u32) -> Vec<f32> {
    let dur = 0.35;
    let n = (sr as f64 * dur) as usize;
    let mut out = vec![0f32; n];
    let mut rng = Rng::new(1);
    let mut phase = 0.0f64;
    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f64 / sr as f64;
        let freq = 42.0 + 90.0 * (-t * 40.0).exp();
        phase += 2.0 * std::f64::consts::PI * freq / sr as f64;
        let body = phase.sin() * (-t * 16.0).exp();
        let click = if t < 0.005 { rng.next_f32() as f64 * (1.0 - t / 0.005) } else { 0.0 };
        *s = (body + 0.4 * click) as f32;
    }
    out
}

fn stick(sr: u32) -> Vec<f32> {
    let dur = 0.08;
    let n = (sr as f64 * dur) as usize;
    let mut rng = Rng::new(7);
    let mut prev = 0.0f64;
    let mut out = vec![0f32; n];
    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f64 / sr as f64;
        let x = rng.next_f32() as f64;
        let hp = x - prev; // crude high-pass
        prev = x;
        *s = (hp * (-t * 55.0).exp()) as f32;
    }
    out
}

fn snare(sr: u32) -> Vec<f32> {
    let dur = 0.22;
    let n = (sr as f64 * dur) as usize;
    let mut rng = Rng::new(11);
    let mut out = vec![0f32; n];
    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f64 / sr as f64;
        let noise = rng.next_f32() as f64 * (-t * 28.0).exp();
        let tone = (2.0 * std::f64::consts::PI * 190.0 * t).sin() * (-t * 38.0).exp();
        *s = (0.75 * noise + 0.55 * tone) as f32;
    }
    out
}

fn clap(sr: u32) -> Vec<f32> {
    let dur = 0.25;
    let n = (sr as f64 * dur) as usize;
    let mut rng = Rng::new(23);
    let mut out = vec![0f32; n];
    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f64 / sr as f64;
        // Three quick bursts then a tail — reads as "clap".
        let burst = [0.0, 0.012, 0.024].iter().fold(0.0f64, |a, &b| {
            a + if t >= b && t - b < 0.008 { 1.0 } else { 0.0 }
        });
        let env = burst.max((-t * 14.0).exp() * 0.5);
        *s = (rng.next_f32() as f64 * env) as f32;
    }
    out
}

fn hat(sr: u32, dur: f64) -> Vec<f32> {
    let n = (sr as f64 * dur) as usize;
    let mut rng = Rng::new(42);
    let decay = if dur < 0.1 { 70.0 } else { 14.0 };
    let mut prev = 0.0f64;
    let mut out = vec![0f32; n];
    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f64 / sr as f64;
        let x = rng.next_f32() as f64;
        let hp = x - prev;
        prev = x;
        *s = (hp * (-t * decay).exp()) as f32;
    }
    out
}

fn tom(sr: u32, freq: f64) -> Vec<f32> {
    let dur = 0.35;
    let n = (sr as f64 * dur) as usize;
    let mut phase = 0.0f64;
    let mut out = vec![0f32; n];
    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f64 / sr as f64;
        let f = freq * (1.0 + 0.6 * (-t * 25.0).exp());
        phase += 2.0 * std::f64::consts::PI * f / sr as f64;
        *s = (phase.sin() * (-t * 9.0).exp()) as f32;
    }
    out
}

fn agogo(sr: u32) -> Vec<f32> {
    let dur = 0.18;
    let n = (sr as f64 * dur) as usize;
    let mut out = vec![0f32; n];
    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f64 / sr as f64;
        let env = attack(t, 0.001) * (-t * 25.0).exp();
        let v = (2.0 * std::f64::consts::PI * 600.0 * t).sin()
            + 0.6 * (2.0 * std::f64::consts::PI * 900.0 * t).sin();
        *s = (v * env * 0.3) as f32;
    }
    out
}
