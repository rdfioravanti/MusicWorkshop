//! Minimal Standard MIDI File (format 1) writer — one SMF track per project
//! track, with tempo + time-signature meta events at every measure boundary.
//! No external dependency needed.

use std::fs;

use crate::model::{default_note_duration, InstrumentKind, Project, STEPS_PER_BEAT};

const TPQ: u32 = 960; // ticks per quarter note

fn vlq(mut value: u32) -> Vec<u8> {
    let mut bytes = vec![(value & 0x7f) as u8];
    value >>= 7;
    while value > 0 {
        bytes.push(0x80 | (value & 0x7f) as u8);
        value >>= 7;
    }
    bytes.reverse();
    bytes
}

struct MidiEvent {
    tick: u32,
    msg: Vec<u8>,
}

/// GM program number for melodic instruments.
fn program(kind: InstrumentKind) -> u8 {
    match kind {
        InstrumentKind::GrandPiano => 0,
        InstrumentKind::ElectricPiano => 4,
        InstrumentKind::SynthLead => 81,
        InstrumentKind::Bass => 33,
        InstrumentKind::DrumKit => 0, // drums live on channel 9, no program
    }
}

fn track_chunk(track_idx: usize, p: &Project) -> Vec<u8> {
    let track = &p.tracks[track_idx];
    let is_drum = track.instrument.is_drum();
    let channel = if is_drum { 9u8 } else { (track_idx % 9) as u8 };

    // Cumulative beats at the start of each measure.
    let mut measure_beats: Vec<f64> = Vec::with_capacity(p.measures.len() + 1);
    let mut acc = 0.0f64;
    for m in &p.measures {
        measure_beats.push(acc);
        acc += m.beats() as f64;
    }

    let mut events: Vec<MidiEvent> = Vec::new();

    if track_idx == 0 {
        // Global tempo / time-signature changes, emitted on the first track.
        for (m, meas) in p.measures.iter().enumerate() {
            let tick = (measure_beats[m] * TPQ as f64).round() as u32;
            let tempo_us = (60_000_000.0 / p.tempo_of(m).max(1.0)).round() as u32;
            events.push(MidiEvent {
                tick,
                msg: vec![
                    0xFF, 0x51, 0x03,
                    (tempo_us >> 16) as u8,
                    (tempo_us >> 8) as u8,
                    tempo_us as u8,
                ],
            });
            events.push(MidiEvent {
                tick,
                msg: vec![
                    0xFF, 0x58, 0x04, meas.beats, 2, 24, 24,
                ],
            });
        }
    }

    // Program change at time zero.
    if !is_drum {
        events.push(MidiEvent {
            tick: 0,
            msg: vec![0xC0 | channel, program(track.instrument)],
        });
    }

    for note in &track.notes {
        let m = note.measure;
        if m >= p.measures.len() {
            continue;
        }
        let spm = p.beats_of(m) as usize * STEPS_PER_BEAT;
        if note.step >= spm {
            continue;
        }
        let beats = measure_beats[m] + note.step as f64 / STEPS_PER_BEAT as f64;
        let on_tick = (beats * TPQ as f64).round() as u32;
        let tempo = p.tempo_of(m).max(1.0);
        // Note length: default duration for the instrument, converted to ticks.
        let dur_secs = default_note_duration(track.instrument);
        let off_ticks = ((dur_secs * tempo as f64 / 60.0) * TPQ as f64).round() as u32;
        let vel = ((note.velocity * track.gain).clamp(0.0, 1.0) * 127.0).round() as u8;
        let vel = vel.clamp(1, 127);

        events.push(MidiEvent {
            tick: on_tick,
            msg: vec![0x90 | channel, note.pitch, vel],
        });
        events.push(MidiEvent {
            tick: on_tick + off_ticks.max(120),
            msg: vec![0x80 | channel, note.pitch, 0],
        });
    }

    events.sort_by_key(|e| e.tick);

    let mut body = Vec::new();
    let mut last = 0u32;
    for ev in &events {
        body.extend(vlq(ev.tick - last));
        last = ev.tick;
        body.extend(&ev.msg);
    }
    // End of track.
    body.extend(vlq(0));
    body.extend([0xFF, 0x2F, 0x00]);

    let mut chunk = b"MTrk".to_vec();
    chunk.extend((body.len() as u32).to_be_bytes());
    chunk.extend(body);
    chunk
}

pub fn export_midi(path: &str, project: &Project) -> anyhow::Result<()> {
    if project.tracks.is_empty() {
        anyhow::bail!("no tracks to export");
    }
    let mut file = Vec::new();
    file.extend(b"MThd");
    file.extend(6u32.to_be_bytes()); // header length
    file.extend(1u16.to_be_bytes()); // format 1
    file.extend((project.tracks.len() as u16).to_be_bytes());
    file.extend(TPQ.to_be_bytes());

    for i in 0..project.tracks.len() {
        file.extend(track_chunk(i, project));
    }

    fs::write(path, file)?;
    Ok(())
}
