mod grid;
mod inspector;
mod tracks;
mod transport;

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::Sender;

use cpal::Stream;
use eframe::egui::{self, Key};

use crate::audio::AudioMsg;
use crate::music::{
    default_drum_channels, note_name, ChordQuality, DrumPadKind, ProgressionPreset, VoiceKind,
};
use crate::session::SessionState;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ShortcutEditTarget {
    MelodicPitch(u8),
    DrumChannel(usize),
}

pub(super) fn all_configurable_keys() -> &'static [Key] {
    &[
        Key::A,
        Key::B,
        Key::C,
        Key::D,
        Key::E,
        Key::F,
        Key::G,
        Key::H,
        Key::I,
        Key::J,
        Key::K,
        Key::L,
        Key::M,
        Key::N,
        Key::O,
        Key::P,
        Key::Q,
        Key::R,
        Key::S,
        Key::T,
        Key::U,
        Key::V,
        Key::W,
        Key::X,
        Key::Y,
        Key::Z,
        Key::Num0,
        Key::Num1,
        Key::Num2,
        Key::Num3,
        Key::Num4,
        Key::Num5,
        Key::Num6,
        Key::Num7,
        Key::Num8,
        Key::Num9,
    ]
}

pub(super) fn key_short_label(key: Key) -> String {
    match key {
        Key::Num0 => "0".into(),
        Key::Num1 => "1".into(),
        Key::Num2 => "2".into(),
        Key::Num3 => "3".into(),
        Key::Num4 => "4".into(),
        Key::Num5 => "5".into(),
        Key::Num6 => "6".into(),
        Key::Num7 => "7".into(),
        Key::Num8 => "8".into(),
        Key::Num9 => "9".into(),
        other => format!("{other:?}"),
    }
}

pub struct MusicWorkshopApp {
    _audio_stream: Option<Stream>,
    pub(super) session: SessionState,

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

    new_drum_kind: DrumPadKind,
    new_drum_pitch: u8,

    melodic_key_map: Vec<(Key, u8)>,
    drum_key_map: HashMap<u8, Key>,
    editing_shortcut: Option<ShortcutEditTarget>,

    key_root_pitch: u8,
    chord_quality: ChordQuality,
    chord_inversion: usize,
    progression_preset: ProgressionPreset,
    status_message: String,

    held_computer_pitches: HashSet<u8>,
}

impl MusicWorkshopApp {
    pub fn new(
        audio_tx: Sender<AudioMsg>,
        audio_stream: Option<Stream>,
        audio_status: String,
    ) -> Self {
        let melodic_key_map = vec![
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
        ];

        let mut drum_key_map = HashMap::new();
        let default_drum_keys = [
            Key::Num1,
            Key::Num2,
            Key::Num3,
            Key::Num4,
            Key::Num5,
            Key::Num6,
            Key::Num7,
            Key::Num8,
        ];
        for (idx, ch) in default_drum_channels().iter().enumerate() {
            if let Some(&k) = default_drum_keys.get(idx) {
                drum_key_map.insert(ch.pitch, k);
            }
        }

        Self {
            _audio_stream: audio_stream,
            session: SessionState::new(audio_tx),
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
            new_drum_kind: DrumPadKind::Kick,
            new_drum_pitch: 43,
            melodic_key_map,
            drum_key_map,
            editing_shortcut: None,
            key_root_pitch: 60,
            chord_quality: ChordQuality::Major,
            chord_inversion: 0,
            progression_preset: ProgressionPreset::Pop1564,
            status_message: audio_status,
            held_computer_pitches: HashSet::new(),
        }
    }

    pub(super) fn shortcut_for_pitch(&self, pitch: u8) -> Option<Key> {
        self.drum_key_map.get(&pitch).copied().or_else(|| {
            self.melodic_key_map
                .iter()
                .find(|(_, p)| *p == pitch)
                .map(|(k, _)| *k)
        })
    }

    pub(super) fn set_shortcut_for_target(&mut self, target: ShortcutEditTarget, key: Key) {
        match target {
            ShortcutEditTarget::MelodicPitch(pitch) => {
                self.melodic_key_map.retain(|(k, p)| *k != key && *p != pitch);
                self.melodic_key_map.push((key, pitch));
                self.status_message =
                    format!("Mapped {} -> {}", key_short_label(key), note_name(pitch));
            }
            ShortcutEditTarget::DrumChannel(c_idx) => {
                if let Some(ch) = self
                    .session
                    .tracks
                    .get(self.session.selected_track)
                    .and_then(|t| t.drum_channels.get(c_idx))
                {
                    let pitch = ch.pitch;
                    self.drum_key_map.retain(|_, k| *k != key);
                    self.drum_key_map.insert(pitch, key);
                    self.status_message =
                        format!("Mapped {} -> {}", key_short_label(key), ch.name);
                }
            }
        }
        self.editing_shortcut = None;
    }

    pub(super) fn trigger_live_note_on(
        &mut self,
        voice: VoiceKind,
        drum_kind: DrumPadKind,
        pitch: u8,
    ) {
        if let Some(sel) =
            self.session
                .trigger_live_note_on(voice, drum_kind, pitch, self.default_velocity)
        {
            self.selected_note = Some(sel);
        }
    }

    pub(super) fn trigger_live_note_off(&mut self, voice: VoiceKind, pitch: u8) {
        self.session.trigger_live_note_off(voice, pitch);
    }

    pub(super) fn delete_selected_note(&mut self) {
        let Some((t_idx, n_idx)) = self.selected_note else {
            return;
        };
        if let Some(track) = self.session.tracks.get_mut(t_idx) {
            if n_idx < track.notes.len() {
                let removed = track.notes.remove(n_idx);
                self.session
                    .transport
                    .recording_notes
                    .retain(|_, (rt, rp, rstart)| {
                        !(*rt == t_idx
                            && *rp == removed.pitch
                            && (removed.start_beat - *rstart).abs() < 1e-6)
                    });
                self.session.transport.active_scheduled_notes.clear();
                self.selected_note = None;
                self.grid_context_target = GridContextTarget::None;
                self.status_message = format!("Deleted {}", note_name(removed.pitch));
            }
        }
    }

    fn handle_computer_keyboard(&mut self, ctx: &egui::Context) {
        let active_voice = self
            .session
            .tracks
            .get(self.session.selected_track)
            .map(|t| t.voice)
            .unwrap_or(VoiceKind::Piano);

        let mappings: Vec<(Key, u8)> = if active_voice.is_drum() {
            self.session
                .tracks
                .get(self.session.selected_track)
                .map(|t| {
                    t.drum_channels
                        .iter()
                        .filter_map(|ch| {
                            self.drum_key_map
                                .get(&ch.pitch)
                                .copied()
                                .map(|k| (k, ch.pitch))
                        })
                        .collect()
                })
                .unwrap_or_default()
        } else {
            self.melodic_key_map.clone()
        };

        let mut currently_down = HashSet::new();
        let mut delete_pressed = false;
        let mut space_pressed = false;
        let mut snap_toggled = false;
        let mut place_toggled = false;

        ctx.input(|i| {
            if self.editing_shortcut.is_none() {
                for (key, pitch) in &mappings {
                    if i.key_down(*key) {
                        currently_down.insert(*pitch);
                    }
                }
            }
            delete_pressed = i.key_pressed(Key::Backspace) || i.key_pressed(Key::Delete);
            space_pressed = i.key_pressed(Key::Space);
            snap_toggled = i.key_pressed(Key::B);
            place_toggled = i.key_pressed(Key::P);
        });

        if delete_pressed {
            self.delete_selected_note();
        }
        if space_pressed {
            self.session.play_or_pause();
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
            let dk = self.session.drum_kind_for_pitch(self.session.selected_track, pitch);
            self.trigger_live_note_on(active_voice, dk, pitch);
        }
        for pitch in released {
            self.trigger_live_note_off(active_voice, pitch);
        }

        self.held_computer_pitches = currently_down;
    }
}

impl eframe::App for MusicWorkshopApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_computer_keyboard(ctx);
        if self.session.advance_transport() {
            ctx.request_repaint();
        }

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
            .default_height(210.0)
            .height_range(95.0..=460.0)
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