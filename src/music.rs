#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoiceKind {
    Piano,
    Synth,
    Drum,
}

impl VoiceKind {
    pub fn is_drum(self) -> bool {
        matches!(self, Self::Drum)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Piano => "Piano",
            Self::Synth => "Synth",
            Self::Drum => "Drum",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrumPadKind {
    Kick,
    Snare,
    HiHat,
    HighTom,
    FloorTom,
    Cymbal,
}

impl DrumPadKind {
    pub const ALL: [DrumPadKind; 6] = [
        Self::Kick,
        Self::Snare,
        Self::HiHat,
        Self::HighTom,
        Self::FloorTom,
        Self::Cymbal,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Kick => "Kick",
            Self::Snare => "Snare",
            Self::HiHat => "Hi-Hat",
            Self::HighTom => "High Tom",
            Self::FloorTom => "Floor Tom",
            Self::Cymbal => "Cymbal",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrumChannel {
    pub name: String,
    pub kind: DrumPadKind,
    pub pitch: u8,
}

impl DrumChannel {
    pub fn new(name: impl Into<String>, kind: DrumPadKind, pitch: u8) -> Self {
        Self {
            name: name.into(),
            kind,
            pitch,
        }
    }
}

pub fn default_drum_channels() -> Vec<DrumChannel> {
    vec![
        DrumChannel::new("Kick", DrumPadKind::Kick, 36),
        DrumChannel::new("Snare", DrumPadKind::Snare, 38),
        DrumChannel::new("Hi-Hat", DrumPadKind::HiHat, 42),
        DrumChannel::new("High Tom", DrumPadKind::HighTom, 50),
        DrumChannel::new("Floor Tom", DrumPadKind::FloorTom, 43),
        DrumChannel::new("Cymbal", DrumPadKind::Cymbal, 49),
    ]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn beats_in_measure(self) -> f64 {
        let num = self.numerator.max(1) as f64;
        let den = self.denominator.max(1) as f64;
        num * (4.0 / den)
    }
}

#[derive(Clone, Debug)]
pub struct NoteEvent {
    pub pitch: u8,
    pub start_beat: f64,
    pub duration: f64,
    pub velocity: f32,
    pub fade_in: f32,
    pub fade_out: f32,
    pub fade_curve: f32,
}

impl NoteEvent {
    pub fn new(pitch: u8, start_beat: f64, duration: f64, velocity: f32) -> Self {
        Self {
            pitch,
            start_beat,
            duration,
            velocity,
            fade_in: 0.05,
            fade_out: 0.15,
            fade_curve: 1.0,
        }
    }

    pub fn envelope_at(&self, progress: f32) -> f32 {
        let t = progress.clamp(0.0, 1.0);
        let curve = self.fade_curve.clamp(0.25, 3.0);
        let mut amp = 1.0_f32;

        if self.fade_in > 0.001 && t < self.fade_in {
            let u = (t / self.fade_in).clamp(0.0, 1.0);
            amp *= u.powf(curve);
        }

        let fade_out_start = (1.0 - self.fade_out).clamp(0.0, 1.0);
        if self.fade_out > 0.001 && t > fade_out_start {
            let rem = ((1.0 - t) / self.fade_out).clamp(0.0, 1.0);
            amp *= rem.powf(curve);
        }

        amp
    }
}

#[derive(Clone, Debug)]
pub struct Track {
    pub name: String,
    pub voice: VoiceKind,
    pub drum_channels: Vec<DrumChannel>,
    pub muted: bool,
    pub solo: bool,
    pub notes: Vec<NoteEvent>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChordQuality {
    Major,
    Minor,
    Diminished,
    Dom7,
    Maj7,
    Min7,
    HalfDim7,
    Sus4,
}

impl ChordQuality {
    pub const ALL: [ChordQuality; 8] = [
        Self::Major,
        Self::Minor,
        Self::Diminished,
        Self::Dom7,
        Self::Maj7,
        Self::Min7,
        Self::HalfDim7,
        Self::Sus4,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Major => "Maj",
            Self::Minor => "Min",
            Self::Diminished => "Dim",
            Self::Dom7 => "7",
            Self::Maj7 => "Maj7",
            Self::Min7 => "Min7",
            Self::HalfDim7 => "m7b5",
            Self::Sus4 => "Sus4",
        }
    }

    pub fn intervals(self) -> &'static [u8] {
        match self {
            Self::Major => &[0, 4, 7],
            Self::Minor => &[0, 3, 7],
            Self::Diminished => &[0, 3, 6],
            Self::Dom7 => &[0, 4, 7, 10],
            Self::Maj7 => &[0, 4, 7, 11],
            Self::Min7 => &[0, 3, 7, 10],
            Self::HalfDim7 => &[0, 3, 6, 10],
            Self::Sus4 => &[0, 5, 7],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgressionPreset {
    Pop1564,
    Jazz251,
    Classic1451,
    Sad6415,
    Minor1637,
    Minor1451,
    Minor251,
    Andalusian1765,
}

impl ProgressionPreset {
    pub const ALL: [ProgressionPreset; 8] = [
        Self::Pop1564,
        Self::Jazz251,
        Self::Classic1451,
        Self::Sad6415,
        Self::Minor1637,
        Self::Minor1451,
        Self::Minor251,
        Self::Andalusian1765,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Pop1564 => "[Maj] I - V - vi - IV",
            Self::Jazz251 => "[Maj] ii - V - I",
            Self::Classic1451 => "[Maj] I - IV - V - I",
            Self::Sad6415 => "[Maj] vi - IV - I - V",
            Self::Minor1637 => "[Min] i - VI - III - VII",
            Self::Minor1451 => "[Min] i - iv - v - i",
            Self::Minor251 => "[Min] ii° - V7 - i",
            Self::Andalusian1765 => "[Min] i - VII - VI - V",
        }
    }

    pub fn steps(self) -> &'static [(u8, ChordQuality)] {
        match self {
            Self::Pop1564 => &[
                (0, ChordQuality::Major),
                (7, ChordQuality::Major),
                (9, ChordQuality::Minor),
                (5, ChordQuality::Major),
            ],
            Self::Jazz251 => &[
                (2, ChordQuality::Minor),
                (7, ChordQuality::Major),
                (0, ChordQuality::Major),
            ],
            Self::Classic1451 => &[
                (0, ChordQuality::Major),
                (5, ChordQuality::Major),
                (7, ChordQuality::Major),
                (0, ChordQuality::Major),
            ],
            Self::Sad6415 => &[
                (9, ChordQuality::Minor),
                (5, ChordQuality::Major),
                (0, ChordQuality::Major),
                (7, ChordQuality::Major),
            ],
            Self::Minor1637 => &[
                (0, ChordQuality::Minor),
                (8, ChordQuality::Major),
                (3, ChordQuality::Major),
                (10, ChordQuality::Major),
            ],
            Self::Minor1451 => &[
                (0, ChordQuality::Minor),
                (5, ChordQuality::Minor),
                (7, ChordQuality::Minor),
                (0, ChordQuality::Minor),
            ],
            Self::Minor251 => &[
                (2, ChordQuality::Diminished),
                (7, ChordQuality::Dom7),
                (0, ChordQuality::Minor),
            ],
            Self::Andalusian1765 => &[
                (0, ChordQuality::Minor),
                (10, ChordQuality::Major),
                (8, ChordQuality::Major),
                (7, ChordQuality::Major),
            ],
        }
    }
}

pub fn midi_to_freq(note: u8) -> f32 {
    440.0 * 2.0_f32.powf((note as f32 - 69.0) / 12.0)
}

pub fn note_name(note: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let octave = (note as i32 / 12) - 1;
    format!("{}{}", NAMES[(note % 12) as usize], octave)
}

pub fn chord_pitches(root_pitch: u8, quality: ChordQuality, inversion: usize) -> Vec<u8> {
    let intervals = quality.intervals();
    let len = intervals.len();
    let mut notes: Vec<u8> = (0..len)
        .map(|i| {
            let idx = (i + inversion) % len;
            let octave_lift = ((i + inversion) / len) as u8 * 12;
            root_pitch
                .saturating_add(intervals[idx])
                .saturating_add(octave_lift)
        })
        .collect();
    notes.sort_unstable();
    notes
}

pub fn add_unique_note(notes: &mut Vec<NoteEvent>, note: NoteEvent) -> usize {
    if let Some(existing) = notes
        .iter()
        .position(|n| n.pitch == note.pitch && (n.start_beat - note.start_beat).abs() < 1e-5)
    {
        return existing;
    }
    notes.push(note);
    notes.len() - 1
}