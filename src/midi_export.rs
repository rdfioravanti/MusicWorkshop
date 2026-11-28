use std::fs;
use std::path::Path;

use midly::num::{u15, u24, u28, u4, u7};
use midly::{Format, Header, MetaMessage, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind};

use crate::music::{TimeSignature, Track};

pub fn export_standard_midi<P: AsRef<Path>>(
    path: P,
    bpm: f64,
    measures: &[(usize, f64, f64, TimeSignature)],
    tracks: &[Track],
) -> Result<(), String> {
    const PPQ: u16 = 480;
    let mut smf = Smf::new(Header::new(
        Format::Parallel,
        Timing::Metrical(u15::new(PPQ)),
    ));

    let mut meta_events: Vec<(u32, TrackEventKind<'static>)> = Vec::new();
    let micros_per_quarter =
        ((60_000_000.0 / bpm.max(1.0)).round() as u32).min(0x00FF_FFFF);
    meta_events.push((
        0,
        TrackEventKind::Meta(MetaMessage::Tempo(u24::new(micros_per_quarter))),
    ));

    let mut prev_ts: Option<TimeSignature> = None;
    for &(_, start_beat, _, ts) in measures {
        if Some(ts) != prev_ts {
            let tick = (start_beat * PPQ as f64).round() as u32;
            let denom_pow2 = ts.denominator.max(1).trailing_zeros() as u8;
            meta_events.push((
                tick,
                TrackEventKind::Meta(MetaMessage::TimeSignature(
                    ts.numerator,
                    denom_pow2,
                    24,
                    8,
                )),
            ));
            prev_ts = Some(ts);
        }
    }

    meta_events.sort_by_key(|(tick, _)| *tick);
    smf.tracks.push(events_to_midly_track(meta_events));

    let mut melodic_ch: u8 = 0;
    for track in tracks {
        let ch_num: u8 = if track.voice.is_drum() {
            9
        } else {
            let ch = melodic_ch % 16;
            melodic_ch += 1;
            if ch == 9 {
                melodic_ch += 1;
                melodic_ch % 16
            } else {
                ch
            }
        };
        let channel = u4::new(ch_num);

        let mut raw_events: Vec<(u32, u8, TrackEventKind<'static>)> = Vec::new();
        for note in &track.notes {
            let start_tick = (note.start_beat.max(0.0) * PPQ as f64).round() as u32;
            let end_tick = ((note.start_beat + note.duration).max(note.start_beat + 0.05)
                * PPQ as f64)
                .round() as u32;
            let key = u7::new(note.pitch.min(127));
            let vel = u7::new(((note.velocity * 127.0).round() as u8).clamp(1, 127));

            raw_events.push((
                end_tick,
                0,
                TrackEventKind::Midi {
                    channel,
                    message: MidiMessage::NoteOff {
                        key,
                        vel: u7::new(0),
                    },
                },
            ));
            raw_events.push((
                start_tick,
                1,
                TrackEventKind::Midi {
                    channel,
                    message: MidiMessage::NoteOn { key, vel },
                },
            ));
        }

        raw_events.sort_by_key(|(tick, prio, _)| (*tick, *prio));
        let timed: Vec<(u32, TrackEventKind<'static>)> = raw_events
            .into_iter()
            .map(|(tick, _, kind)| (tick, kind))
            .collect();
        smf.tracks.push(events_to_midly_track(timed));
    }

    let mut bytes = Vec::new();
    smf.write(&mut bytes)
        .map_err(|e| format!("MIDI encode failed: {e}"))?;
    fs::write(path, bytes).map_err(|e| format!("File write failed: {e}"))
}

fn events_to_midly_track(events: Vec<(u32, TrackEventKind<'static>)>) -> Vec<TrackEvent<'static>> {
    let mut out = Vec::with_capacity(events.len() + 1);
    let mut last_tick = 0_u32;

    for (tick, kind) in events {
        let delta_ticks = tick.saturating_sub(last_tick);
        last_tick = tick;
        out.push(TrackEvent {
            delta: u28::new(delta_ticks.min(0x0FFF_FFFF)),
            kind,
        });
    }

    out.push(TrackEvent {
        delta: u28::new(0),
        kind: TrackEventKind::Meta(MetaMessage::EndOfTrack),
    });
    out
}