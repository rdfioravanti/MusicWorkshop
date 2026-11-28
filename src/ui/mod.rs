mod grid;
mod inspector;
mod tracks;
mod transport;

use std::collections::HashSet;
use std::sync::mpsc::Sender;
use std::time::Instant;

use cpal::Stream;
use eframe::egui::{self, Key};

use crate::audio::AudioMsg;
use crate::music::{default_drum_channels, note_name, ChordQuality, DrumPadKind, NoteEvent, ProgressionPreset, TimeSignature, Track, VoiceKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteSize {
    Sixteenth,
    Eighth,
    Quarter,
    Half,
    Whole,
}

impl NoteSize {
    const ALL: [NoteSize; 5] = [
        Self::Sixteenth,
        Self::Eighth,
        Self::Quarter,
        Self::Half,
        Self::Whole,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Sixteenth => "1/16",
            Self::Eighth => "1/8",
            Self::Quarter => "1/4",
            Self::Half => "1/2",
            Self::Whole => "1/1",
        }
    }

    pub fn beats(self) -> f64 {
        match self {
            Self::Sixteenth => 0.25,
            Self::Eighth => 0.5,
            Self::Quarter => 1.0,
            Self::Half => 2.0,
            Self::Whole => 4.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ResizeEdge {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug)]
struct DragResizeState {
    track_idx: usize,
    note_idx: usize,
    edge: ResizeEdge,
    fixed_end_beat: f64,
    fixed_start_beat: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CurveHandle {
    FadeIn,
    FadeOut,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GridContextTarget {
    None,
    Note { track_idx: usize, note_idx: usize },
    DrumChannel { track_idx: usize, channel_idx: usize },
    Measure { measure_idx: usize },
}

pub struct MusicWorkshopApp {
    audio_tx: Sender<AudioMsg>,
    _audio_stream: Option<Stream>,

    bpm: f64,
    measure_sigs: Vec<TimeSignature>,
    selected_measure: usize,
    step_divisions: usize,
    note_size: NoteSize,
    default_velocity: f32,
    snap_to_grid: bool,
    note_placing_enabled: bool,
    grid_h_zoom: f32,
    drag_resize: Option<DragResizeState>,
    selected_note: Option<(usize, usize)>,
    grid_context_target: GridContextTarget,
    drag_curve_handle: Option<CurveHandle>,
    pending_delete_track: Option<usize>,

    tracks: Vec<Track>,
    selected_track: usize,
    new_drum_kind: DrumPadKind,
    new_drum_pitch: u8,

    key_root_pitch: u8,
    chord_quality: ChordQuality,
    chord_inversion: usize,
    progression_preset: ProgressionPreset,
    status_message: String,

    playing: bool,
    playhead_beat: f64,
    last_frame_time: Instant,
    active_scheduled_notes: HashSet<(usize, usize)>,
    held_computer_pitches: HashSet<u8>,
}

impl MusicWorkshopApp {
    pub fn new(
        audio_tx: Sender<AudioMsg>,
        audio_stream: Option<Stream>,
        audio_status: String,
    ) -> Self {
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
            _audio_stream: audio_stream,
            bpm: 120.0,
            measure_sigs,
            selected_measure: 0,
            step_divisions: 4,
            note_size: NoteSize::Quarter,
            default_velocity: 0.85,
            snap_to_grid: true,
            note_placing_enabled: true,
            grid_h_zoom: 1.0,
            drag_resize: None,
            selected_note: Some((0, 0)),
            grid_context_target: GridContextTarget::None,
            drag_curve_handle: None,
            pending_delete_track: None,
            tracks,
            selected_track: 0,
            new_drum_kind: DrumPadKind::FloorTom,
            new_drum_pitch: 43,
            key_root_pitch: 60,
            chord_quality: ChordQuality::Major,
            chord_inversion: 0,
            progression_preset: ProgressionPreset::Pop1564,
            status_message: audio_status,
            playing: false,
            playhead_beat: 0.0,
            last_frame_time: Instant::now(),
            active_scheduled_notes: HashSet::new(),
            held_computer_pitches: HashSet::new(),
        }
    }

    pub(super) fn drum_kind_for_pitch(&self, track_idx: usize, pitch: u8) -> DrumPadKind {
        self.tracks
            .get(track_idx)
            .and_then(|t| t.drum_channels.iter().find(|c| c.pitch == pitch))
            .map(|c| c.kind)
            .unwrap_or(DrumPadKind::Kick)
    }

    pub(super) fn beats_to_secs(&self, beats: f64) -> f32 {
        ((beats.max(0.05) * 60.0) / self.bpm.max(1.0)) as f32
    }

    pub(super) fn total_beats(&self) -> f64 {
        self.measure_sigs
            .iter()
            .map(|ts| ts.beats_in_measure())
            .sum()
    }

    pub(super) fn measure_start_beats(&self) -> Vec<(usize, f64, f64, TimeSignature)> {
        let mut out = Vec::with_capacity(self.measure_sigs.len());
        let mut cursor = 0.0;
        for (idx, &ts) in self.measure_sigs.iter().enumerate() {
            let len = ts.beats_in_measure();
            out.push((idx, cursor, cursor + len, ts));
            cursor += len;
        }
        out
    }

    pub(super) fn is_track_audible(&self, track: &Track) -> bool {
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

    pub(super) fn trigger_live_note_on(&mut self, voice: VoiceKind, drum_kind: DrumPadKind, pitch: u8) {
        let _ = self.audio_tx.send(AudioMsg::NoteOn {
            voice,
            drum_kind,
            pitch,
            velocity: self.default_velocity,
            duration_secs: Some(0.35),
            fade_in: 0.03,
            fade_out: 0.25,
            fade_curve: 1.0,
        });
    }

    pub(super) fn trigger_live_note_off(&mut self, voice: VoiceKind, pitch: u8) {
        let _ = self.audio_tx.send(AudioMsg::NoteOff { voice, pitch });
    }

    pub(super) fn delete_selected_note(&mut self) {
        let Some((t_idx, n_idx)) = self.selected_note else {
            return;
        };
        if let Some(track) = self.tracks.get_mut(t_idx) {
            if n_idx < track.notes.len() {
                let removed_pitch = track.notes[n_idx].pitch;
                track.notes.remove(n_idx);
                self.active_scheduled_notes.clear();
                self.selected_note = None;
                self.grid_context_target = GridContextTarget::None;
                self.status_message = format!("Deleted {}", note_name(removed_pitch));
            }
        }
    }

    pub(super) fn toggle_play(&mut self) {
        self.playing = !self.playing;
        if !self.playing {
            let _ = self.audio_tx.send(AudioMsg::AllOff);
            self.active_scheduled_notes.clear();
        }
        self.last_frame_time = Instant::now();
    }

    fn handle_computer_keyboard(&mut self, ctx: &egui::Context) {
        let active_voice = self
            .tracks
            .get(self.selected_track)
            .map(|t| t.voice)
            .unwrap_or(VoiceKind::Piano);

        let mappings: Vec<(Key, u8)> = if active_voice.is_drum() {
            self.tracks
                .get(self.selected_track)
                .map(|t| {
                    let keys = [
                        Key::Num1,
                        Key::Num2,
                        Key::Num3,
                        Key::Num4,
                        Key::Num5,
                        Key::Num6,
                    ];
                    t.drum_channels
                        .iter()
                        .zip(keys.iter())
                        .map(|(ch, &k)| (k, ch.pitch))
                        .collect()
                })
                .unwrap_or_default()
        } else {
            vec![
                (Key::A, 60),
                (Key::W, 61),
                (Key::S, 62),
                (Key::E, 63),
                (Key::D, 64),
                (Key::F, 65),
                (Key::T, 66),
                (Key::G, 67),
                (Key::Y, 68),
                (Key::H, 69),
                (Key::U, 70),
                (Key::J, 71),
                (Key::K, 72),
            ]
        };

        let mut currently_down = HashSet::new();
        let mut delete_pressed = false;
        let mut space_pressed = false;
        let mut snap_toggled = false;
        let mut place_toggled = false;

        ctx.input(|i| {
            for (key, pitch) in &mappings {
                if i.key_down(*key) {
                    currently_down.insert(*pitch);
                }
            }
            delete_pressed = i.key_pressed(Key::Backspace) || i.key_pressed(Key::Delete);
            space_pressed = i.key_pressed(Key::Space);
            snap_toggled = i.key_pressed(Key::G);
            place_toggled = i.key_pressed(Key::P);
        });

        if delete_pressed {
            self.delete_selected_note();
        }
        if space_pressed {
            self.toggle_play();
        }
        if snap_toggled {
            self.snap_to_grid = !self.snap_to_grid;
            self.status_message = format!(
                "Grid snap: {}",
                if self.snap_to_grid { "ON" } else { "OFF" }
            );
        }
        if place_toggled {
            self.note_placing_enabled = !self.note_placing_enabled;
            self.status_message = format!(
                "Note placing: {}",
                if self.note_placing_enabled { "ON" } else { "OFF" }
            );
        }

        let newly_pressed: Vec<u8> = currently_down
            .iter()
            .copied()
            .filter(|p| !self.held_computer_pitches.contains(p))
            .collect();
        let released: Vec<u8> = self
            .held_computer_pitches
            .iter()
            .copied()
            .filter(|p| !currently_down.contains(p))
            .collect();

        for pitch in newly_pressed {
            let dk = self.drum_kind_for_pitch(self.selected_track, pitch);
            self.trigger_live_note_on(active_voice, dk, pitch);
        }
        for pitch in released {
            self.trigger_live_note_off(active_voice, pitch);
        }

        self.held_computer_pitches = currently_down;
    }

    fn advance_transport(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        let elapsed_secs = now.duration_since(self.last_frame_time).as_secs_f64();
        self.last_frame_time = now;

        if !self.playing {
            return;
        }

        ctx.request_repaint();

        let beats_per_sec = self.bpm / 60.0;
        let prev_beat = self.playhead_beat;
        let mut next_beat = prev_beat + elapsed_secs * beats_per_sec;
        let total = self.total_beats().max(1.0);

        let mut wrapped = false;
        if next_beat >= total {
            next_beat %= total;
            wrapped = true;
        }

        let audible_flags: Vec<bool> = self.tracks.iter().map(|t| self.is_track_audible(t)).collect();
        let mut scheduled_msgs: Vec<AudioMsg> = Vec::new();

        for (t_idx, track) in self.tracks.iter().enumerate() {
            if !audible_flags[t_idx] {
                continue;
            }
            for (n_idx, note) in track.notes.iter().enumerate() {
                let start = note.start_beat;
                let end = note.start_beat + note.duration;

                let hit_now = if !wrapped {
                    prev_beat <= start && next_beat > start
                } else {
                    (prev_beat <= start && start < total) || (0.0 <= start && next_beat > start)
                };

                if hit_now && !self.active_scheduled_notes.contains(&(t_idx, n_idx)) {
                    let dk = self.drum_kind_for_pitch(t_idx, note.pitch);
                    scheduled_msgs.push(AudioMsg::NoteOn {
                        voice: track.voice,
                        drum_kind: dk,
                        pitch: note.pitch,
                        velocity: note.velocity,
                        duration_secs: Some(self.beats_to_secs(note.duration)),
                        fade_in: note.fade_in,
                        fade_out: note.fade_out,
                        fade_curve: note.fade_curve,
                    });
                    self.active_scheduled_notes.insert((t_idx, n_idx));
                }

                let past_end = next_beat >= end || (wrapped && start < end && next_beat < start);
                if self.active_scheduled_notes.contains(&(t_idx, n_idx)) && past_end {
                    scheduled_msgs.push(AudioMsg::NoteOff {
                        voice: track.voice,
                        pitch: note.pitch,
                    });
                    self.active_scheduled_notes.remove(&(t_idx, n_idx));
                }
            }
        }

        for msg in scheduled_msgs {
            let _ = self.audio_tx.send(msg);
        }

        self.playhead_beat = next_beat;
    }
}

impl eframe::App for MusicWorkshopApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_computer_keyboard(ctx);
        self.advance_transport(ctx);

        let top_resp = egui::TopBottomPanel::top("top_transport").show(ctx, |ui| {
            self.draw_top_bar(ui);
        });

        let left_resp = egui::SidePanel::left("tracks_panel")
            .resizable(true)
            .default_width(210.0)
            .width_range(140.0..=420.0)
            .show(ctx, |ui| {
                self.draw_track_sidebar(ui);
            });

        let bottom_resp = egui::TopBottomPanel::bottom("live_player_panel")
            .resizable(true)
            .default_height(190.0)
            .height_range(80.0..=440.0)
            .show(ctx, |ui| {
                self.draw_live_player(ui);
            });

        let panel_clicked = top_resp.response.clicked()
            || top_resp.response.secondary_clicked()
            || left_resp.response.clicked()
            || left_resp.response.secondary_clicked()
            || bottom_resp.response.clicked()
            || bottom_resp.response.secondary_clicked();
        if panel_clicked {
            self.selected_note = None;
            self.grid_context_target = GridContextTarget::None;
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(&ctx.style()).inner_margin(egui::Margin::same(6.0)))
            .show(ctx, |ui| {
                self.draw_note_grid(ui);
            });

        self.draw_delete_track_modal(ctx);
    }
}