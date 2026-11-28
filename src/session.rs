use std::collections::{HashMap, HashSet};
use std::sync::mpsc::Sender;
use std::time::Instant;

use crate::audio::AudioMsg;
use crate::music::{
    add_unique_note, default_drum_channels, DrumPadKind, NoteEvent, TimeSignature, Track,
    VoiceKind,
};

pub struct TransportState {
    pub bpm: f64,
    pub playing: bool,
    pub recording: bool,
    pub playhead_beat: f64,
    pub last_frame_time: Instant,
    pub active_scheduled_notes: HashSet<(usize, usize)>,
    /// Maps live pitch -> `(track_idx, pitch, start_beat)` for notes expanding while held.
    pub recording_notes: HashMap<u8, (usize, u8, f64)>,
}

impl Default for TransportState {
    fn default() -> Self {
        Self {
            bpm: 120.0,
            playing: false,
            recording: false,
            playhead_beat: 0.0,
            last_frame_time: Instant::now(),
            active_scheduled_notes: HashSet::new(),
            recording_notes: HashMap::new(),
        }
    }
}

pub struct SessionState {
    pub audio_tx: Sender<AudioMsg>,
    pub tracks: Vec<Track>,
    pub measure_sigs: Vec<TimeSignature>,
    pub selected_track: usize,
    pub selected_measure: usize,
    pub transport: TransportState,
}

impl SessionState {
    pub fn new(audio_tx: Sender<AudioMsg>) -> Self {
        let measure_sigs = vec![
            TimeSignature { numerator: 4, denominator: 4 },
            TimeSignature { numerator: 4, denominator: 4 },
            TimeSignature { numerator: 3, denominator: 4 },
            TimeSignature { numerator: 4, denominator: 4 },
            TimeSignature { numerator: 4, denominator: 4 },
            TimeSignature { numerator: 4, denominator: 4 },
            TimeSignature { numerator: 4, denominator: 4 },
            TimeSignature { numerator: 4, denominator: 4 },
        ];

        let tracks = vec![
            Track {
                name: "Piano".into(),
                voice: VoiceKind::Piano,
                drum_channels: Vec::new(),
                muted: false,
                solo: false,
                notes: vec![
                    NoteEvent::new(60, 0.0, 0.5, 0.85),
                    NoteEvent::new(64, 1.0, 0.5, 0.85),
                    NoteEvent::new(67, 2.0, 0.5, 0.85),
                    NoteEvent::new(72, 3.0, 1.0, 0.9),
                ],
            },
            Track {
                name: "Synth".into(),
                voice: VoiceKind::Synth,
                drum_channels: Vec::new(),
                muted: false,
                solo: false,
                notes: vec![
                    NoteEvent::new(48, 0.0, 1.0, 0.8),
                    NoteEvent::new(48, 2.0, 1.0, 0.8),
                ],
            },
            Track {
                name: "Drum".into(),
                voice: VoiceKind::Drum,
                drum_channels: default_drum_channels(),
                muted: false,
                solo: false,
                notes: vec![
                    NoteEvent::new(36, 0.0, 0.25, 0.95),
                    NoteEvent::new(38, 1.0, 0.25, 0.85),
                    NoteEvent::new(36, 2.0, 0.25, 0.9),
                    NoteEvent::new(38, 3.0, 0.25, 0.85),
                    NoteEvent::new(42, 0.5, 0.25, 0.65),
                    NoteEvent::new(42, 1.5, 0.25, 0.65),
                    NoteEvent::new(42, 2.5, 0.25, 0.65),
                    NoteEvent::new(42, 3.5, 0.25, 0.65),
                ],
            },
        ];

        Self {
            audio_tx,
            tracks,
            measure_sigs,
            selected_track: 0,
            selected_measure: 0,
            transport: TransportState::default(),
        }
    }

    pub fn beats_to_secs(&self, beats: f64) -> f32 {
        ((beats.max(0.05) * 60.0) / self.transport.bpm.max(1.0)) as f32
    }

    pub fn total_beats(&self) -> f64 {
        let sum: f64 = self
            .measure_sigs
            .iter()
            .map(|ts| ts.beats_in_measure())
            .sum();
        if sum > 0.0 {
            sum
        } else {
            16.0
        }
    }

    pub fn measure_start_beats(&self) -> Vec<(usize, f64, f64, TimeSignature)> {
        let mut out = Vec::with_capacity(self.measure_sigs.len());
        let mut cursor = 0.0;
        for (idx, &ts) in self.measure_sigs.iter().enumerate() {
            let len = ts.beats_in_measure();
            out.push((idx, cursor, cursor + len, ts));
            cursor += len;
        }
        out
    }

    pub fn is_track_audible(&self, track: &Track) -> bool {
        if track.muted {
            return false;
        }
        let any_solo = self.tracks.iter().any(|t| t.solo);
        if any_solo {
            track.solo
        } else {
            true
        }
    }

    pub fn drum_kind_for_pitch(&self, track_idx: usize, pitch: u8) -> DrumPadKind {
        self.tracks
            .get(track_idx)
            .and_then(|t| t.drum_channels.iter().find(|c| c.pitch == pitch))
            .map(|c| c.kind)
            .unwrap_or(DrumPadKind::Kick)
    }

    pub fn is_note_actively_recording(&self, t_idx: usize, note: &NoteEvent) -> bool {
        self.transport.recording_notes.values().any(|&(rt, rp, rstart)| {
            rt == t_idx && rp == note.pitch && (note.start_beat - rstart).abs() < 1e-6
        })
    }

    pub fn expand_active_recorded_notes(&mut self) {
        let cur_beat = self.transport.playhead_beat;
        for &(t_idx, pitch, start_beat) in self.transport.recording_notes.values() {
            if let Some(track) = self.tracks.get_mut(t_idx) {
                if let Some(note) = track
                    .notes
                    .iter_mut()
                    .find(|n| n.pitch == pitch && (n.start_beat - start_beat).abs() < 1e-6)
                {
                    if cur_beat >= note.start_beat {
                        note.duration = (cur_beat - note.start_beat).max(0.05);
                    }
                }
            }
        }
    }

    pub fn start_recording_note(&mut self, pitch: u8, velocity: f32) -> Option<(usize, usize)> {
        if !self.transport.recording || self.selected_track >= self.tracks.len() {
            return None;
        }
        let t_idx = self.selected_track;
        let start_beat = self.transport.playhead_beat.max(0.0);

        let n_idx = add_unique_note(
            &mut self.tracks[t_idx].notes,
            NoteEvent::new(pitch, start_beat, 0.05, velocity),
        );
        self.transport
            .recording_notes
            .insert(pitch, (t_idx, pitch, start_beat));
        self.transport.active_scheduled_notes.insert((t_idx, n_idx));
        Some((t_idx, n_idx))
    }

    pub fn finish_recording_note(&mut self, pitch: u8) {
        if let Some((t_idx, p, start_beat)) = self.transport.recording_notes.remove(&pitch) {
            let cur_beat = self.transport.playhead_beat;
            if let Some(track) = self.tracks.get_mut(t_idx) {
                if let Some(note) = track
                    .notes
                    .iter_mut()
                    .find(|n| n.pitch == p && (n.start_beat - start_beat).abs() < 1e-6)
                {
                    if cur_beat >= note.start_beat {
                        note.duration = (cur_beat - note.start_beat).max(0.05);
                    }
                }
            }
        }
    }

    pub fn trigger_live_note_on(
        &mut self,
        voice: VoiceKind,
        drum_kind: DrumPadKind,
        pitch: u8,
        velocity: f32,
    ) -> Option<(usize, usize)> {
        let recorded = self.start_recording_note(pitch, velocity);
        let _ = self.audio_tx.send(AudioMsg::NoteOn {
            voice,
            drum_kind,
            pitch,
            velocity,
            pressure: 1.0,
            duration_secs: None,
            fade_in: 0.0,
            fade_out: 0.0,
            fade_curve: 1.0,
        });
        recorded
    }

    pub fn trigger_live_note_off(&mut self, voice: VoiceKind, pitch: u8) {
        self.finish_recording_note(pitch);
        let _ = self.audio_tx.send(AudioMsg::NoteOff { voice, pitch });
    }

    pub fn audition_note_event(&self, track_idx: usize, note: &NoteEvent, bpm: f64) {
        let Some(track) = self.tracks.get(track_idx) else {
            return;
        };
        let duration_beats = note.duration.max(0.05);
        let duration_secs = ((duration_beats * 60.0) / bpm.max(1.0)) as f32;
        let dk = self.drum_kind_for_pitch(track_idx, note.pitch);
        let _ = self.audio_tx.send(AudioMsg::NoteOn {
            voice: track.voice,
            drum_kind: dk,
            pitch: note.pitch,
            velocity: note.velocity,
            pressure: 1.0,
            duration_secs: Some(duration_secs),
            fade_in: note.fade_in,
            fade_out: note.fade_out,
            fade_curve: note.fade_curve,
        });
    }

    pub fn scrub_playhead_to(&mut self, beat: f64) {
        let max_b = self.total_beats().max(0.0);
        self.transport.playhead_beat = beat.clamp(0.0, max_b);
        self.transport.last_frame_time = Instant::now();
        self.transport.active_scheduled_notes.clear();
        self.expand_active_recorded_notes();
    }

    pub fn play_or_pause(&mut self) {
        if self.transport.playing {
            self.transport.playing = false;
            self.expand_active_recorded_notes();
            let _ = self.audio_tx.send(AudioMsg::AllOff);
            self.transport.active_scheduled_notes.clear();
        } else {
            self.transport.playing = true;
            self.transport.last_frame_time = Instant::now();
        }
    }

    pub fn stop_transport(&mut self) {
        self.transport.playing = false;
        self.transport.recording = false;
        self.transport.recording_notes.clear();
        self.transport.playhead_beat = 0.0;
        self.transport.active_scheduled_notes.clear();
        let _ = self.audio_tx.send(AudioMsg::AllOff);
        self.transport.last_frame_time = Instant::now();
    }

    pub fn advance_transport(&mut self) -> bool {
        let now = Instant::now();
        let elapsed_secs = now
            .duration_since(self.transport.last_frame_time)
            .as_secs_f64()
            .min(0.25);
        self.transport.last_frame_time = now;

        if !self.transport.playing {
            return false;
        }

        let bpm = if self.transport.bpm.is_finite() && self.transport.bpm > 0.0 {
            self.transport.bpm
        } else {
            120.0
        };
        let beats_per_sec = bpm / 60.0;
        let prev_beat = self.transport.playhead_beat;
        let mut next_beat = prev_beat + elapsed_secs * beats_per_sec;
        let total = self.total_beats().max(1.0);

        let mut wrapped = false;
        if next_beat >= total {
            next_beat %= total;
            wrapped = true;
        }

        self.transport.playhead_beat = next_beat;
        self.expand_active_recorded_notes();

        let audible_flags: Vec<bool> = self.tracks.iter().map(|t| self.is_track_audible(t)).collect();
        let mut scheduled_msgs: Vec<AudioMsg> = Vec::new();

        for (t_idx, track) in self.tracks.iter().enumerate() {
            if !audible_flags[t_idx] {
                continue;
            }
            for (n_idx, note) in track.notes.iter().enumerate() {
                if self.is_note_actively_recording(t_idx, note) {
                    continue;
                }
                let start = note.start_beat;
                let end = note.start_beat + note.duration;

                let hit_now = if !wrapped {
                    prev_beat <= start && next_beat > start
                } else {
                    (prev_beat <= start && start < total) || (0.0 <= start && next_beat > start)
                };

                if hit_now && !self.transport.active_scheduled_notes.contains(&(t_idx, n_idx)) {
                    let dk = self.drum_kind_for_pitch(t_idx, note.pitch);
                    scheduled_msgs.push(AudioMsg::NoteOn {
                        voice: track.voice,
                        drum_kind: dk,
                        pitch: note.pitch,
                        velocity: note.velocity,
                        pressure: 1.0,
                        duration_secs: Some(self.beats_to_secs(note.duration)),
                        fade_in: note.fade_in,
                        fade_out: note.fade_out,
                        fade_curve: note.fade_curve,
                    });
                    self.transport.active_scheduled_notes.insert((t_idx, n_idx));
                }

                let past_end = next_beat >= end || (wrapped && start < end && next_beat < start);
                if self.transport.active_scheduled_notes.contains(&(t_idx, n_idx)) && past_end {
                    scheduled_msgs.push(AudioMsg::NoteOff {
                        voice: track.voice,
                        pitch: note.pitch,
                    });
                    self.transport.active_scheduled_notes.remove(&(t_idx, n_idx));
                }
            }
        }

        for msg in scheduled_msgs {
            let _ = self.audio_tx.send(msg);
        }

        true
    }
}