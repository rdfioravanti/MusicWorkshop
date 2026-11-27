use serde::{Deserialize, Serialize};
use std::fmt;

/// How many 16th-note steps are in one beat. We always subdivide beats into
/// 16ths, so one measure of 4/4 has 16 steps.
pub const STEPS_PER_BEAT: usize = 4;

/// Helper function for generating chord progressions
pub fn generate_chord_progression(root_notes: &[u8], progression_type: &str) -> Vec<Vec<u8>> {
    match progression_type {
        "I-vi-IV-V" => vec![
            // C - Am - F - G (common pop progression)
            vec![root_notes[0], root_notes[0] + 4, root_notes[0] + 7],
            vec![root_notes[1], root_notes[1] + 3, root_notes[1] + 7],
            vec![root_notes[2], root_notes[2] + 4, root_notes[2] + 7],
            vec![root_notes[3], root_notes[3] + 4, root_notes[3] + 7],
        ],
        "vi-IV-I-V" => vec![
            // Am - F - C - G
            vec![root_notes[1], root_notes[1] + 3, root_notes[1] + 7],
            vec![root_notes[2], root_notes[2] + 4, root_notes[2] + 7],
            vec![root_notes[0], root_notes[0] + 4, root_notes[0] + 7],
            vec![root_notes[3], root_notes[3] + 4, root_notes[3] + 7],
        ],
        _ => {
            // Default to a basic triad for each note in the key
            root_notes.iter().map(|&note| vec![note, note+4, note+7]).collect()
        }
    }
}

/// Helper function for generating chord progressions
pub fn generate_chord_progression(root_notes: &[u8], progression_type: &str) -> Vec<Vec<u8>> {
    match progression_type {
        "I-vi-IV-V" => vec![
            // C - Am - F - G (common pop progression)
            vec![root_notes[0], root_notes[0] + 4, root_notes[0] + 7],
            vec![root_notes[1], root_notes[1] + 3, root_notes[1] + 7],
            vec![root_notes[2], root_notes[2] + 4, root_notes[2] + 7],
            vec![root_notes[3], root_notes[3] + 4, root_notes[3] + 7],
        ],
        "vi-IV-I-V" => vec![
            // Am - F - C - G
            vec![root_notes[1], root_notes[1] + 3, root_notes[1] + 7],
            vec![root_notes[2], root_notes[2] + 4, root_notes[2] + 7],
            vec![root_notes[0], root_notes[0] + 4, root_notes[0] + 7],
            vec![root_notes[3], root_notes[3] + 4, root_notes[3] + 7],
        ],
        _ => {
            // Default to a basic triad for each note in the key
            root_notes.iter().map(|&note| vec![note, note+4, note+7]).collect()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InstrumentKind {
    GrandPiano,
    ElectricPiano,
    SynthLead,
    Bass,
    DrumKit,
}

impl InstrumentKind {
    pub fn all() -> [InstrumentKind; 5] {
        [
            InstrumentKind::GrandPiano,
            InstrumentKind::ElectricPiano,
            InstrumentKind::SynthLead,
            InstrumentKind::Bass,
            InstrumentKind::DrumKit,
        ]
    }

    pub fn is_drum(&self) -> bool {
        matches!(self, InstrumentKind::DrumKit)
    }

    pub fn label(&self) -> &'static str {
        match self {
            InstrumentKind::GrandPiano => "Grand Piano",
            InstrumentKind::ElectricPiano => "Electric Piano",
            InstrumentKind::SynthLead => "Synth Lead",
            InstrumentKind::Bass => "Bass",
            InstrumentKind::DrumKit => "Drum Kit",
        }
    }
}

impl fmt::Display for InstrumentKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// A single scheduled note. `pitch` is a MIDI note number for melodic
/// instruments, or a General-MIDI drum voice (35..48) for the drum kit.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub measure: usize,
    /// 0-based 16th-note step within the measure.
    pub step: usize,
    pub pitch: u8,
    /// 0.0 .. 1.0
    pub velocity: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    pub name: String,
    pub instrument: InstrumentKind,
    pub gain: f32,
    pub muted: bool,
    pub solo: bool,
    pub notes: Vec<Note>,
}

impl Track {
    pub fn new(name: String, instrument: InstrumentKind) -> Self {
        Track {
            name,
            instrument,
            gain: 0.9,
            muted: false,
            solo: false,
            notes: Vec::new(),
        }
    }

    /// All notes occupying one grid cell (measure, step) — may be several for chords.
    pub fn notes_at(&self, measure: usize, step: usize) -> Vec<&Note> {
        self.notes.iter().filter(|n| n.measure == measure && n.step == step).collect()
    }

    /// Add (or replace) one pitch in a cell. Chords are just several pitches
    /// sharing the same (measure, step).
    pub fn add_note(&mut self, measure: usize, step: usize, pitch: u8, velocity: f32) {
        if let Some(n) = self
            .notes
            .iter_mut()
            .find(|n| n.measure == measure && n.step == step && n.pitch == pitch)
        {
            n.velocity = velocity;
        } else {
            self.notes.push(Note {
                measure,
                step,
                pitch,
                velocity,
            });
        }
        self.notes.sort_by_key(|n| (n.measure, n.step, n.pitch));
    }

    pub fn remove_note(&mut self, measure: usize, step: usize, pitch: u8) {
        self.notes
            .retain(|n| !(n.measure == measure && n.step == step && n.pitch == pitch));
    }

    /// Remove every note in a cell.
    pub fn clear_cell(&mut self, measure: usize, step: usize) {
        self.notes.retain(|n| !(n.measure == measure && n.step == step));
    }

    /// Toggle a set of pitches (a single note or a chord) in one cell: if any
    /// of the pitches is present they are all removed, otherwise all added.
    /// Returns true if the cell now contains the set.
    pub fn toggle_pitches(
        &mut self,
        measure: usize,
        step: usize,
        pitches: &[u8],
        velocity: f32,
    ) -> bool {
        let present = self
            .notes_at(measure, step)
            .iter()
            .any(|n| pitches.contains(&n.pitch));
        if present {
            for p in pitches {
                self.remove_note(measure, step, *p);
            }
            false
        } else {
            for p in pitches {
                self.add_note(measure, step, *p, velocity);
            }
            true
        }
    }

    /// A compact chord: root + intervals (semitones).
    pub fn add_chord(
        &mut self,
        measure: usize,
        step: usize,
        root: u8,
        intervals: &[u8],
        velocity: f32,
    ) {
        for iv in intervals {
            self.add_note(measure, step, root.wrapping_add(*iv), velocity);
        }
    }

    pub fn steps_per_measure(&self, beats: u8) -> usize {
        beats as usize * STEPS_PER_BEAT
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Measure {
    /// Time-signature numerator (denominator is always 4). e.g. 4 for 4/4.
    pub beats: u8,
    /// Optional per-measure tempo override in BPM. `None` uses the project default.
    pub tempo: Option<f32>,
}

impl Measure {
    pub fn new(beats: u8) -> Self {
        Measure {
            beats,
            tempo: None,
        }
    }

    pub fn beats(&self) -> usize {
        self.beats as usize
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub name: String,
    pub default_tempo: f32,
    pub measures: Vec<Measure>,
    pub tracks: Vec<Track>,
}

impl Project {
    pub fn new(name: String) -> Self {
        Project {
            name,
            default_tempo: 120.0,
            measures: (0..8).map(|_| Measure::new(4)).collect(),
            tracks: vec![
                Track::new("Piano".into(), InstrumentKind::GrandPiano),
                Track::new("Drums".into(), InstrumentKind::DrumKit),
            ],
        }
    }

    pub fn tempo_of(&self, measure: usize) -> f32 {
        self.measures
            .get(measure)
            .and_then(|m| m.tempo)
            .unwrap_or(self.default_tempo)
    }

    pub fn beats_of(&self, measure: usize) -> u8 {
        self.measures.get(measure).map(|m| m.beats).unwrap_or(4)
    }

    /// Total number of 16th-note steps across all measures (for sanity checks).
    pub fn total_steps(&self) -> usize {
        self.measures
            .iter()
            .map(|m| m.beats() * STEPS_PER_BEAT)
            .sum()
    }

    /// Fill the project with a small demo arrangement so there is something
    /// to hear and edit right away.
    pub fn load_demo(&mut self) {
        *self = Project::new("Demo".into());
        self.default_tempo = 112.0;
        self.measures = (0..8).map(|_| Measure::new(4)).collect();

        let piano = &mut self.tracks[0];
        // Simple C - Am - F - G progression, one chord per measure, root position.
        let chords: Vec<[u8; 4]> = vec![
            [60, 64, 67, 72], // C
            [57, 60, 64, 69], // Am
            [53, 57, 60, 65], // F
            [55, 59, 62, 67], // G
        ];
        for m in 0..8 {
            let chord = chords[m % chords.len()];
            // Bass-ish root on beat 1 and 3, chord arpeggio on the offbeats.
            piano.add_note(m, 0, chord[0] - 12, 0.9);
            piano.add_note(m, 8, chord[0] - 12, 0.85);
            for (i, &p) in chord.iter().enumerate() {
                piano.add_note(m, 4 + i * 1, p, 0.7);
            }
        }

        let drums = &mut self.tracks[1];
        // Kick on 1 & 3, snare on 2 & 4, hats on every 8th.
        for m in 0..8 {
            drums.add_note(m, 0, 36, 1.0);
            drums.add_note(m, 8, 36, 1.0);
            drums.add_note(m, 4, 38, 0.9);
            drums.add_note(m, 12, 38, 0.9);
            for s in (0..16).step_by(2) {
                let vel = if s % 4 == 0 { 0.7 } else { 0.5 };
                drums.add_note(m, s, 42, vel);
            }
        }
    }
}

/// One time-sorted playback event used by the scheduler and MIDI export.
#[derive(Debug, Clone)]
pub struct TimelineEvent {
    pub time: f64,
    pub measure: usize,
    pub step: usize,
    pub instrument: InstrumentKind,
    pub pitch: u8,
    pub velocity: f32,
    pub duration: f64,
}

/// Start time (seconds) of every measure; the final element is total duration.
pub fn measure_start_times(p: &Project) -> Vec<f64> {
    let mut starts: Vec<f64> = Vec::with_capacity(p.measures.len() + 1);
    let mut t = 0.0f64;
    for m in &p.measures {
        starts.push(t);
        let beats = m.beats() as f64;
        let tempo = p.tempo_of(starts.len() - 1).max(1.0) as f64;
        t += beats * 60.0 / tempo;
    }
    starts.push(t);
    starts
}

/// Build a time-sorted timeline plus the start time of every measure.
/// `measure_starts[m]` is the start time (seconds) of measure `m`; the final
/// element is the total project duration.
pub fn build_timeline(p: &Project) -> (Vec<TimelineEvent>, Vec<f64>) {
    let measure_starts = measure_start_times(p);

    let mut events: Vec<TimelineEvent> = Vec::new();
    let any_solo = p.tracks.iter().any(|tr| tr.solo);
    for track in &p.tracks {
        if track.muted {
            continue;
        }
        if any_solo && !track.solo {
            continue;
        }
        for note in &track.notes {
            let m = note.measure;
            if m >= p.measures.len() {
                continue;
            }
            let beats = p.beats_of(m) as usize;
            let spm = beats * STEPS_PER_BEAT;
            if note.step >= spm {
                continue;
            }
            let tempo = p.tempo_of(m) as f64;
            let step_dur = 60.0 / tempo.max(1.0) / STEPS_PER_BEAT as f64;
            let time = measure_starts[m] + (note.step as f64) * step_dur;
            let dur = default_note_duration(track.instrument);
            let vel = (note.velocity * track.gain).clamp(0.0, 1.0);
            events.push(TimelineEvent {
                time,
                measure: m,
                step: note.step,
                instrument: track.instrument,
                pitch: note.pitch,
                velocity: vel,
                duration: dur,
            });
        }
    }
    events.sort_by(|a, b| a.time.partial_cmp(&b.time).unwrap_or(std::cmp::Ordering::Equal));
    (events, measure_starts)
}

/// Sensible default note length (seconds) per instrument, used for playback
/// and MIDI note-off timing.
pub fn default_note_duration(kind: InstrumentKind) -> f64 {
    match kind {
        InstrumentKind::GrandPiano => 0.6,
        InstrumentKind::ElectricPiano => 0.5,
        InstrumentKind::SynthLead => 0.4,
        InstrumentKind::Bass => 0.5,
        InstrumentKind::DrumKit => 0.3,
    }
}

/// Convert a MIDI note number to a frequency in Hz.
pub fn midi_to_freq(note: u8) -> f64 {
    440.0 * 2.0f64.powf((note as i32 - 69) as f64 / 12.0)
}

/// Note name like "C4", "Bb3", etc.
pub fn note_name(note: u8) -> String {
    const NAMES: &[u8] = b"C C# D D# E F F# G G# A A# B";
    let names = core::str::from_utf8(NAMES).unwrap();
    let n = names.split_whitespace().collect::<Vec<_>>();
    let name = n[note as usize % 12];
    let octave = (note as i32 / 12 - 1) as i32;
    format!("{}{}", name, octave)
}

/// Human-readable drum voice name.
pub fn drum_name(voice: u8) -> String {
    match voice {
        35 => "Bass Drum 1".into(),
        36 => "Kick".into(),
        37 => "Side Stick".into(),
        38 => "Snare".into(),
        39 => "Clap".into(),
        40 => "Low Flam HH".into(),
        42 => "Closed Hi-Hat".into(),
        43 => "Pedal HH".into(),
        44 => "Low Tom".into(),
        45 => "Mid Tom".into(),
        46 => "Open Hi-Hat".into(),
        47 => "High Tom".into(),
        48 => "High Agogo".into(),
        other => format!("Voice {}", other),
    }
}
