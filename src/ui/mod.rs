mod grid;
mod inspector;
mod tracks;
mod transport;

use std::collections::HashSet;
use std::sync::mpsc::Sender;

use cpal::Stream;
use eframe::egui::{self, Key};

use crate::audio::AudioMsg;
use crate::music::{
    note_name, ChordQuality, DrumChannel, DrumPadKind, ProgressionPreset, VoiceKind,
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

#[derive(Clone, Copy, Debug)]
struct DragDrumRowState {
    track_idx: usize,
    from_channel_idx: usize,
    target_channel_idx: usize,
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

pub(super) const RESERVED_DRUM_SHORTCUT_KEYS: &[Key] = &[
    Key::Num1,
    Key::Num2,
    Key::Num3,
    Key::Num4,
    Key::Num5,
    Key::Num6,
    Key::Num7,
    Key::Num8,
    Key::Num9,
    Key::Num0,
    Key::Minus,
    Key::Equals,
];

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
        Key::Minus => "-".into(),
        Key::Equals => "=".into(),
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
    drag_drum_row: Option<DragDrumRowState>,
    selected_note: Option<(usize, usize)>,
    grid_context_target: GridContextTarget,
    drag_curve_handle: Option<CurveHandle>,
    pending_delete_track: Option<usize>,

    new_drum_kind: DrumPadKind,
    new_drum_pitch: u8,

    melodic_key_map: Vec<(Key, u8)>,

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
            drag_drum_row: None,
            selected_note: Some((0, 0)),
            grid_context_target: GridContextTarget::None,
            drag_curve_handle: None,
            pending_delete_track: None,
            new_drum_kind: DrumPadKind::Kick,
            new_drum_pitch: 43,
            melodic_key_map,
            key_root_pitch: 60,
            chord_quality: ChordQuality::Major,
            chord_inversion: 0,
            progression_preset: ProgressionPreset::Pop1564,
            status_message: audio_status,
            held_computer_pitches: HashSet::new(),
        }
    }

    pub(super) fn drum_shortcut_for_channel_index(&self, channel_idx: usize) -> Option<Key> {
        RESERVED_DRUM_SHORTCUT_KEYS.get(channel_idx).copied()
    }

    pub(super) fn drum_shortcut_for_pitch(&self, pitch: u8) -> Option<Key> {
        let track = self.session.tracks.get(self.session.selected_track)?;
        if !track.voice.is_drum() {
            return None;
        }
        let c_idx = track.drum_channels.iter().position(|c| c.pitch == pitch)?;
        self.drum_shortcut_for_channel_index(c_idx)
    }

    pub(super) fn add_drum_channel_to_track(
        &mut self,
        track_idx: usize,
        kind: DrumPadKind,
        preferred_pitch: u8,
    ) {
        let Some(track) = self.session.tracks.get_mut(track_idx) else {
            return;
        };
        if !track.voice.is_drum() {
            return;
        }

        let used_pitches: HashSet<u8> = track.drum_channels.iter().map(|c| c.pitch).collect();
        let pitch = if !used_pitches.contains(&preferred_pitch) {
            preferred_pitch
        } else {
            (35..=81)
                .chain(24..=96)
                .find(|p| !used_pitches.contains(p))
                .unwrap_or(preferred_pitch)
        };

        let next_num = track.drum_channels.len() + 1;
        let label = format!("{} #{} ({})", kind.label(), next_num, note_name(pitch));
        track
            .drum_channels
            .push(DrumChannel::new(label.clone(), kind, pitch));

        let new_c_idx = track.drum_channels.len() - 1;
        if let Some(key) = self.drum_shortcut_for_channel_index(new_c_idx) {
            self.status_message = format!("Added {label} [Key {}]", key_short_label(key));
        } else {
            self.status_message = format!("Added {label} [No free shortcut]");
        }
    }

    pub(super) fn move_drum_channel(
        &mut self,
        track_idx: usize,
        from_channel_idx: usize,
        to_channel_idx: usize,
    ) {
        let Some(track) = self.session.tracks.get_mut(track_idx) else {
            return;
        };
        if !track.voice.is_drum() || from_channel_idx >= track.drum_channels.len() {
            return;
        }
        let clamped_target = to_channel_idx.min(track.drum_channels.len().saturating_sub(1));
        if from_channel_idx == clamped_target {
            return;
        }
        let moved = track.drum_channels.remove(from_channel_idx);
        let name = moved.name.clone();
        track.drum_channels.insert(clamped_target, moved);
        self.status_message = format!("Reordered drum channel: {name}");
    }

    pub(super) fn shortcut_for_pitch(&self, pitch: u8) -> Option<Key> {
        let active_is_drum = self
            .session
            .tracks
            .get(self.session.selected_track)
            .map(|t| t.voice.is_drum())
            .unwrap_or(false);

        if active_is_drum {
            self.drum_shortcut_for_pitch(pitch)
        } else {
            self.melodic_key_map
                .iter()
                .find(|(_, p)| *p == pitch)
                .map(|(k, _)| *k)
        }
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
                        .enumerate()
                        .filter_map(|(c_idx, ch)| {
                            self.drum_shortcut_for_channel_index(c_idx)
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
            for (key, pitch) in &mappings {
                if i.key_down(*key) {
                    currently_down.insert(*pitch);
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