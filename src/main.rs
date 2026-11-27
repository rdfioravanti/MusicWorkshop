mod audio;
mod midi;
mod model;

use std::time::Instant;

use eframe::egui::{self, Color32, Context, Key, RichText, Sense};

use model::*;

const HEADER_W: f32 = 250.0;
const CELL_W: f32 = 17.0;
const CELL_H: f32 = 26.0;
const RULER_H: f32 = 34.0;
const PLACE_VELOCITY: f32 = 0.85;

/// What a grid click / key press will place into the active track.
#[derive(Clone)]
enum Input {
    Pitch(u8),
    Chord(Vec<u8>),
}

impl Input {
    fn pitches(&self) -> Vec<u8> {
        match self {
            Input::Pitch(p) => vec![*p],
            Input::Chord(cs) => cs.clone(),
        }
    }
}

#[derive(PartialEq, Clone, Copy)]
enum Quality {
    Maj,
    Min,
    Maj7,
    Min7,
}

impl Quality {
    fn intervals(self) -> &'static [u8] {
        match self {
            Quality::Maj => &[0, 4, 7],
            Quality::Min => &[0, 3, 7],
            Quality::Maj7 => &[0, 4, 7, 11],
            Quality::Min7 => &[0, 3, 7, 10],
        }
    }
    fn label(self) -> &'static str {
        match self {
            Quality::Maj => "Maj",
            Quality::Min => "Min",
            Quality::Maj7 => "Maj7",
            Quality::Min7 => "Min7",
        }
    }
}

const TRACK_COLORS: [Color32; 8] = [
    Color32::from_rgb(96, 165, 250),
    Color32::from_rgb(74, 222, 128),
    Color32::from_rgb(251, 146, 60),
    Color32::from_rgb(192, 132, 252),
    Color32::from_rgb(244, 114, 182),
    Color32::from_rgb(45, 212, 191),
    Color32::from_rgb(250, 204, 21),
    Color32::from_rgb(148, 163, 184),
];

const NOTE_KEYS: [(Key, u8); 12] = [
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
];

const DRUM_KEYS: [(Key, u8); 8] = [
    (Key::Z, 36), // kick
    (Key::X, 38), // snare
    (Key::C, 42), // closed hat
    (Key::V, 46), // open hat
    (Key::B, 39), // clap
    (Key::N, 44), // low tom
    (Key::M, 45), // mid tom
    (Key::Comma, 47), // high tom
];

const DRUM_PADS: [(u8, &str, Key); 8] = [
    (36, "Kick", Key::Z),
    (38, "Snare", Key::X),
    (42, "Closed HH", Key::C),
    (46, "Open HH", Key::V),
    (39, "Clap", Key::B),
    (44, "Low Tom", Key::N),
    (45, "Mid Tom", Key::M),
    (47, "High Tom", Key::Comma),
];

/// Generate a chord progression for the current project
fn generate_chord_progression(project: &mut Project) {
    // Get piano track if it exists
    let piano_track_idx = project.tracks.iter().position(|t| t.instrument == InstrumentKind::GrandPiano);

    if let Some(track_index) = piano_track_idx {
        let track = &mut project.tracks[track_index];

        // Clear existing notes in the first few measures to make room for new chords
        let num_measures_to_clear = 4;
        for measure in 0..num_measures_to_clear.min(project.measures.len()) {
            track.notes.retain(|note| note.measure != measure);
        }

        // Create simple C major progression (C - Am - F - G)
        let root_notes = [60, 69, 53, 55]; // C, A, F, G in MIDI numbers

        for (measure, &root_note) in root_notes.iter().enumerate() {
            if measure >= project.measures.len() { break; }

            // Add bass note on beat 1
            track.add_note(measure, 0, root_note - 12, 0.8);

            // Add chord notes on beats 1-4
            track.add_note(measure, 0, root_note + 0, 0.7);   // Root
            track.add_note(measure, 4, root_note + 4, 0.7);   // Third
            track.add_note(measure, 8, root_note + 7, 0.7);   // Fifth

            // Add some arpeggiated notes
            track.add_note(measure, 12, root_note + 12, 0.6); // Octave
        }
    }
}

/// Generate a drum pattern based on the current tempo and time signature
fn generate_drum_pattern(project: &mut Project) {
    // Get drums track if it exists
    let drums_track_idx = project.tracks.iter().position(|t| t.instrument == InstrumentKind::DrumKit);

    if let Some(track_index) = drums_track_idx {
        let track = &mut project.tracks[track_index];

        // Clear existing drum patterns
        for measure in 0..project.measures.len() {
            track.notes.retain(|note| note.measure != measure);
        }

        // Simple rock-style drum pattern (kick snare kick snare)
        for i in 0..project.measures.len() {
            // Kick on beats 1 and 3 of each measure
            track.add_note(i, 0, 36, 1.0);   // Kick
            track.add_note(i, 8, 36, 1.0);   // Kick

            // Snare on beat 2 and 4
            track.add_note(i, 4, 38, 0.9);   // Snare
            track.add_note(i, 12, 38, 0.9);  // Snare

            // Hi-hat on every eighth note
            for step in (0..=15).step_by(2) {
                track.add_note(i, step, 42, 0.5);
            }

            // Add some variation - open hi-hats at the end of measures
            if i % 2 == 0 {  // Every other measure
                track.add_note(i, 14, 46, 0.7);
            }
        }
    }
}

fn key_label(k: Key) -> String {
    match k {
        Key::Comma => ",".into(),
        _ => format!("{k:?}"),
    }
}

struct App {
    project: Project,
    audio: Option<audio::Audio>,

    playing: bool,
    position: f64, // seconds into the timeline
    last_frame: Instant,

    active_track: usize,
    input: Input,
    cursor_measure: usize,
    cursor_step: usize,
    loop_on: bool,
    arm_record: bool,
    chord_quality: Quality,
    status: String,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> anyhow::Result<Self> {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        let mut project = Project::new("Untitled".into());
        project.load_demo();

        let audio = match audio::Audio::new() {
            Ok(a) => Some(a),
            Err(e) => {
                eprintln!("audio unavailable: {e}");
                None
            }
        };

        Ok(App {
            project,
            audio,
            playing: false,
            position: 0.0,
            last_frame: Instant::now(),
            active_track: 0,
            input: Input::Pitch(64),
            cursor_measure: 0,
            cursor_step: 0,
            loop_on: true,
            arm_record: false,
            chord_quality: Quality::Maj,
            status: "Left-click a cell to place the selected note/chord · right-click clears it"
                .into(),
        })
    }

    // ------------------------------------------------------------ transport ---

    fn stop(&mut self) {
        self.playing = false;
        self.position = 0.0;
        self.cursor_measure = 0;
        self.cursor_step = 0;
    }

    fn seek_to_measure(&mut self, m: usize) {
        let starts = measure_start_times(&self.project);
        if let Some(t) = starts.get(m).copied() {
            self.position = t;
            self.cursor_measure = m;
            self.cursor_step = 0;
        }
    }

    fn position_to_cell(&self, pos: f64, starts: &[f64]) -> Option<(usize, usize)> {
        for (m, &start) in starts.iter().enumerate().take(starts.len().saturating_sub(1)) {
            let end = starts[m + 1];
            if pos < end {
                let spm = self.project.beats_of(m) as usize * STEPS_PER_BEAT;
                let step_dur = (end - start) / spm.max(1) as f64;
                let s = ((pos - start) / step_dur).round() as usize;
                return Some((m, s.min(spm.saturating_sub(1))));
            }
        }
        None
    }

    fn position_cell(&self) -> (usize, usize) {
        let starts = measure_start_times(&self.project);
        self.position_to_cell(self.position, &starts).unwrap_or((0, 0))
    }

    fn tick_transport(&mut self, dt: f64) {
        if !self.playing {
            return;
        }
        let audio = match &self.audio {
            Some(a) => a,
            None => {
                self.playing = false;
                self.status = "No audio device — playback unavailable".into();
                return;
            }
        };
        let prev = self.position;
        // Cap the step so a stalled window can't dump the whole song at once.
        let new_pos = prev + dt.min(0.25);
        let (events, starts) = build_timeline(&self.project);
        let total = *starts.last().unwrap_or(&0.0);

        for ev in &events {
            if ev.time > prev && ev.time <= new_pos {
                audio.play(ev.instrument, ev.pitch, ev.velocity);
            }
        }

        if total > 0.0 && new_pos >= total {
            if self.loop_on {
                self.position = new_pos % total.max(1e-6);
            } else {
                self.stop();
                return;
            }
        } else {
            self.position = new_pos;
        }

        // Keep the cursor glued to the playhead.
        if let Some((m, s)) = self.position_to_cell(self.position, &starts) {
            self.cursor_measure = m;
            self.cursor_step = s;
        }
    }

    // ------------------------------------------------------------- keyboard ---

    fn handle_keys(&mut self, ctx: &Context) {
        if ctx.input(|i| i.focused_text_edit_id().is_some()) {
            return; // don't hijack typing in text fields
        }
        let pressed = |k: Key| ctx.input(|i| i.key_pressed(k));

        if pressed(Key::Space) {
            if self.audio.is_some() {
                self.playing = !self.playing;
            } else {
                self.status = "No audio device — playback unavailable".into();
            }
            return;
        }

        let Some(kind) = self.project.tracks.get(self.active_track).map(|t| t.instrument) else {
            return;
        };

        if kind.is_drum() {
            for (k, voice) in DRUM_KEYS {
                if pressed(k) {
                    self.input = Input::Pitch(voice);
                    if let Some(a) = &self.audio {
                        a.play(kind, voice, 0.9);
                    }
                    if self.arm_record {
                        add_at_cursor(&mut self.project, self.active_track, self.cursor_measure, self.cursor_step, voice);
                    }
                }
            }
        } else {
            for (k, pitch) in NOTE_KEYS {
                if pressed(k) {
                    self.input = Input::Pitch(pitch);
                    if let Some(a) = &self.audio {
                        a.play(kind, pitch, 0.8);
                    }
                    if self.arm_record {
                        add_at_cursor(&mut self.project, self.active_track, self.cursor_measure, self.cursor_step, pitch);
                    }
                }
            }
        }
    }

    // ----------------------------------------------------------------- files ---

    fn save_project(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_file_types(&[rfd::FileFilter::new("Music Workshop project", &["json"])])
            .save_file()
        {
            match serde_json::to_string_pretty(&self.project).and_then(|json| std::fs::write(&path, json)) {
                Ok(()) => self.status = format!("saved {}", path.display()),
                Err(e) => self.status = format!("save failed: {e}"),
            }
        }
    }

    fn load_project(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_file_types(&[rfd::FileFilter::new("Music Workshop project", &["json"])])
            .pick_file()
        {
            match std::fs::read_to_string(&path).and_then(|s| serde_json::from_str::<Project>(&s)) {
                Ok(p) => {
                    self.stop();
                    self.project = p;
                    self.active_track = 0.min(self.project.tracks.len().saturating_sub(1));
                    self.status = format!("loaded {}", path.display());
                }
                Err(e) => self.status = format!("load failed: {e}"),
            }
        }
    }

    fn export_midi(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_file_types(&[rfd::FileFilter::new("MIDI file", &["mid"])])
            .save_file()
        else {
            return;
        };
        match midi::export_midi(&path.to_string_lossy(), &self.project) {
            Ok(()) => self.status = format!("MIDI exported to {}", path.display()),
            Err(e) => self.status = format!("MIDI export failed: {e}"),
        }
    }

    // -------------------------------------------------------------------- ui ---

    fn update(&mut self, ctx: &Context, _frame: &eframe::Frame) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f64();
        self.last_frame = now;

        self.tick_transport(dt);
        self.handle_keys(ctx);

        egui::TopBottomPanel::top("transport").show(ctx, |ui| self.toolbar(ui));
        egui::CentralPanel::default().show(ctx, |ui| self.workshop(ui));
        egui::TopBottomPanel::bottom("statusbar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(&self.status)
                        .small()
                        .color(Color32::from_rgb(160, 170, 190)),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (m, s) = self.position_cell();
                    ui.label(RichText::new(format!("{}:{}", m + 1, s + 1)).monospace().weak());
                });
            });
        });

        ctx.request_repaint_after(std::time::Duration::from_millis(16));
    }

    fn toolbar(&mut self, ui: &egui::Ui) {
        ui.horizontal(|ui| {
            let can_play = self.audio.is_some();
            if ui.add_enabled(can_play, egui::Button::new(RichText::new(if self.playing { "⏸ Pause" } else { "▶ Play" }).strong())).clicked() {
                self.playing = !self.playing;
            }
            if ui.button("⏹ Stop").clicked() {
                self.stop();
            }
            ui.selectable_value(&mut self.loop_on, true, "Loop");
            ui.checkbox(&mut self.arm_record, "Arm keyboard record");
            ui.separator();

            let (m, s) = self.position_cell();
            ui.label(RichText::new(format!("measure {} · step {}", m + 1, s + 1)).monospace());
            ui.separator();

            ui.label("BPM");
            ui.add(egui::Slider::new(&mut self.project.default_tempo, 40.0..=240.0).text(format!("{:0.0}", self.project.default_tempo)));
            ui.separator();

            ui.label("Measures");
            if ui.small_button("+").clicked() && self.project.measures.len() < 512 {
                let last = self.project.measures.len().saturating_sub(1);
                self.project.measures.push(Measure::new(self.project.beats_of(last)));
            }
            if ui.small_button("−").clicked() && self.project.measures.len() > 1 {
                self.project.measures.pop();
            }
            ui.separator();

            if ui.button("Demo song").clicked() {
                self.stop();
                self.project.load_demo();
                self.active_track = 0;
            }

            // Add chord progression generation button
            if ui.button("Chord Progression").clicked() {
                self.generate_chord_progression();
            }

            // Add drum pattern generation button
            if ui.button("Drum Pattern").clicked() {
                self.generate_drum_pattern();
            }

            if ui.button("Save…").clicked() {
                self.save_project();
            }
            if ui.button("Load…").clicked() {
                self.load_project();
            }
            if ui.button("Export MIDI…").clicked() {
                self.export_midi();
            }
        });
    }

    fn workshop(&mut self, ui: &egui::Ui) {
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            // ------------------------------------------------------ ruler row ---
            ui.horizontal(|ui| {
                ui.add_sized(
                    [HEADER_W, RULER_H],
                    egui::Label::new(RichText::new("TRACK / MEASURE").small()),
                );
                for m in 0..self.project.measures.len() {
                    let beats = self.project.measures[m].beats;
                    let tempo_override = self.project.measures[m].tempo;
                    let w = beats as f32 * STEPS_PER_BEAT as f32 * CELL_W + 8.0;
                    let is_cursor = m == self.cursor_measure && self.playing;
                    egui::Frame::none()
                        .fill(if is_cursor { Color32::from_rgb(56, 70, 95) } else { Color32::from_rgb(40, 45, 55) })
                        .rounding(egui::Rounding::same(3.0))
                        .inner_margin(egui::Margin::symmetric(6.0, 2.0))
                        .show(ui, |ui| {
                            ui.set_max_width(w - 12.0);
                            ui.horizontal(|ui| {
                                if ui.button(RichText::new(format!("{} · {}/4", m + 1, beats)).strong()).clicked() {
                                    self.seek_to_measure(m);
                                }
                                if ui.small_button("↻").on_hover_text("Cycle time signature (beats per measure)").clicked() {
                                    self.project.measures[m].beats = match beats { 2 => 3, 3 => 4, 4 => 6, _ => 2 };
                                }
                                if let Some(t) = tempo_override {
                                    ui.label(RichText::new(format!("{t:.0}")).color(Color32::from_rgb(125, 211, 252)).small());
                                    if ui.small_button("×").on_hover_text("Clear per-measure tempo override").clicked() {
                                        self.project.measures[m].tempo = None;
                                    }
                                } else if ui.small_button("♪").on_hover_text("Pin this measure to the project BPM (click again to unpin)").clicked() {
                                    let d = self.project.default_tempo;
                                    self.project.measures[m].tempo = if tempo_override == Some(d) { None } else { Some(d) };
                                }
                            });
                        });
                }
            });

            // ------------------------------------------------------- track rows ---
            for i in 0..self.project.tracks.len() {
                let selected = i == self.active_track;
                let color = TRACK_COLORS[i % TRACK_COLORS.len()];

                // ---- header bar ----
                egui::Frame::none()
                    .fill(if selected { Color32::from_rgb(45, 52, 66) } else { Color32::from_rgb(33, 37, 45) })
                    .rounding(egui::Rounding::same(3.0))
                    .inner_margin(egui::Margin::symmetric(8.0, 3.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let name = self.project.tracks[i].name.clone();
                            if ui.button(RichText::new(&name).strong().color(if selected { color } else { Color32::LIGHT_GRAY })).clicked() {
                                self.active_track = i;
                            }
                            let current_kind = self.project.tracks[i].instrument;
                            egui::ComboBox::from_id_salt(format!("inst-{i}"))
                                .width(140.0)
                                .selected_text(current_kind.label())
                                .show_ui(ui, |ui| {
                                    for k in InstrumentKind::all() {
                                        if ui.selectable_value(&mut current_kind, k, k.label()).clicked() && current_kind != self.project.tracks[i].instrument {
                                            self.project.tracks[i].instrument = current_kind;
                                            self.project.tracks[i].notes.clear(); // "pitch" means something different per family
                                        }
                                    }
                                });
                            ui.add(egui::Slider::new(&mut self.project.tracks[i].gain, 0.0..=1.5).text("gain"));
                            let muted = self.project.tracks[i].muted;
                            if ui.button(if muted { "M●" } else { "M○" }).on_hover_text("Mute").clicked() {
                                self.project.tracks[i].muted = !muted;
                            }
                            let solo = self.project.tracks[i].solo;
                            if ui.button(if solo { "S●" } else { "S○" }).on_hover_text("Solo").clicked() {
                                self.project.tracks[i].solo = !solo;
                            }
                            ui.label(RichText::new(format!("{} notes", self.project.tracks[i].notes.len())).weak().small());
                            if ui.small_button("✕").on_hover_text("Delete track").clicked() && self.project.tracks.len() > 1 {
                                self.project.tracks.remove(i);
                                if self.active_track >= self.project.tracks.len() {
                                    self.active_track = self.project.tracks.len() - 1;
                                }
                                break;
                            }
                        });
                    });

                // ---- grid lane ----
                let input_pitches = self.input.pitches();
                ui.horizontal(|ui| {
                    ui.add_sized([HEADER_W, CELL_H], egui::Label::new(""));
                    for m in 0..self.project.measures.len() {
                        let spm = self.project.measures[m].beats as usize * STEPS_PER_BEAT;
                        for s in 0..spm {
                            let is_beat_start = s % STEPS_PER_BEAT == 0;
                            let notes_here: Vec<u8> = self.project.tracks[i].notes_at(m, s).iter().map(|n| n.pitch).collect();
                            let has_active = !input_pitches.is_empty() && input_pitches.iter().any(|p| notes_here.contains(p));
                            let has_other = !notes_here.is_empty() && !has_active;

                            let fill = if has_active {
                                color
                            } else if has_other {
                                Color32::from_rgb(100, 105, 115)
                            } else if is_beat_start {
                                Color32::from_rgb(48, 53, 64)
                            } else {
                                Color32::from_rgb(38, 42, 51)
                            };

                            let (rect, resp) = ui.allocate_exact_size(egui::vec2(CELL_W - 1.0, CELL_H - 2.0), Sense::click());
                            ui.painter().rect_filled(rect, egui::Rounding::same(2.0), fill);

                            if selected && m == self.cursor_measure && s == self.cursor_step {
                                ui.painter().rect_stroke(rect, egui::Rounding::same(2.0), egui::Stroke::new(1.5, Color32::WHITE));
                            }
                            if resp.clicked() {
                                self.project.tracks[i].toggle_pitches(m, s, &input_pitches, PLACE_VELOCITY);
                                self.cursor_measure = m;
                                self.cursor_step = s;
                                if let Some(a) = &self.audio {
                                    for p in &input_pitches {
                                        a.play(self.project.tracks[i].instrument, *p, 0.7);
                                    }
                                }
                            } else if resp.button_clicked(egui::PointerButton::Secondary) {
                                self.project.tracks[i].clear_cell(m, s);
                                self.cursor_measure = m;
                                self.cursor_step = s;
                            }
                        }
                    }
                });

                // ---- input panel for the selected track ----
                if selected {
                    let kind = self.project.tracks[i].instrument;
                    egui::Frame::none()
                        .fill(Color32::from_rgb(30, 34, 42))
                        .rounding(egui::Rounding::same(4.0))
                        .inner_margin(8.0)
                        .show(ui, |ui| {
                            if kind.is_drum() {
                                ui.horizontal_wrapped(|ui| {
                                    for (voice, name, key) in DRUM_PADS {
                                        let active = matches!(&self.input, Input::Pitch(p) if *p == voice);
                                        let btn = egui::Button::new(RichText::new(format!("{name}  [{}]", key_label(key))).small())
                                            .min_size(egui::vec2(110.0, 40.0))
                                            .fill(if active { color } else { Color32::from_rgb(75, 82, 96) })
                                            .text_color(Color32::WHITE);
                                        if ui.add(btn).clicked() {
                                            self.input = Input::Pitch(voice);
                                            if let Some(a) = &self.audio {
                                                a.play(kind, voice, 0.9);
                                            }
                                        }
                                    }
                                });
                            } else {
                                // Piano keys C4..B5
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new("Keys (A–K on your keyboard):").weak());
                                    for p in 60..=72u8 {
                                        let is_black = matches!(p % 12, 1 | 3 | 6 | 8 | 10);
                                        let active = matches!(&self.input, Input::Pitch(cur) if *cur == p);
                                        let btn = egui::Button::new(RichText::new(note_name(p)).monospace().small())
                                            .min_size(egui::vec2(if is_black { 34.0 } else { 40.0 }, 30.0))
                                            .fill(if active {
                                                color
                                            } else if is_black {
                                                Color32::from_rgb(70, 75, 88)
                                            } else {
                                                Color32::from_rgb(190, 195, 205)
                                            })
                                            .text_color(if is_black && !active { Color32::WHITE } else { Color32::BLACK });
                                        if ui.add(btn).clicked() {
                                            self.input = Input::Pitch(p);
                                            if let Some(a) = &self.audio {
                                                a.play(kind, p, 0.8);
                                            }
                                        }
                                    }
                                });

                                // Chord palette
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new("Chord (select, then click the grid):").weak());
                                    for q in [Quality::Maj, Quality::Min, Quality::Maj7, Quality::Min7] {
                                        ui.selectable_value(&mut self.chord_quality, q, q.label());
                                    }
                                    let base = 48u8; // C3 — sits nicely under most melodies
                                    let active_chord = match &self.input {
                                        Input::Chord(cs) => cs.clone(),
                                        _ => Vec::new(),
                                    };
                                    for r in 0..12u8 {
                                        let root = base + r;
                                        let chord: Vec<u8> = self.chord_quality.intervals().iter().map(|iv| root.wrapping_add(*iv)).collect();
                                        let suffix = if matches!(self.chord_quality, Quality::Min | Quality::Min7) { "m" } else { "" };
                                        let label = format!("{}{}", note_name(root), suffix);
                                        let is_active = active_chord == chord;
                                        let btn = egui::Button::new(RichText::new(label).monospace())
                                            .min_size(egui::vec2(34.0, 26.0))
                                            .fill(if is_active { color } else { Color32::from_rgb(85, 92, 106) })
                                            .text_color(Color32::WHITE);
                                        if ui.add(btn).clicked() {
                                            self.input = Input::Chord(chord.clone());
                                            if let Some(a) = &self.audio {
                                                for p in &chord {
                                                    a.play(kind, *p, 0.55);
                                                }
                                            }
                                        }
                                    }
                                });
                            }
                        });
                }
            }

            // ------------------------------------------------------- add track ---
            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Add track:");
                let mut kind = InstrumentKind::GrandPiano;
                egui::ComboBox::from_id_salt("add-track-kind")
                    .selected_text(kind.label())
                    .show_ui(ui, |ui| {
                        for k in InstrumentKind::all() {
                            ui.selectable_value(&mut kind, k, k.label());
                        }
                    });
                if ui.button("+ Add").clicked() {
                    let n = self.project.tracks.iter().filter(|t| t.instrument == kind).count() + 1;
                    let name = format!("{} {}", kind.label(), n);
                    self.project.tracks.push(Track::new(name, kind));
                    self.active_track = self.project.tracks.len() - 1;
                }
            });

            // Keep the selected input sensible when switching track types.
            if let Some(t) = self.project.tracks.get(self.active_track) {
                let is_drum = t.instrument.is_drum();
                let input_is_drum_voice = matches!(&self.input, Input::Pitch(p) if (35..=48).contains(p));
                if is_drum && !input_is_drum_voice {
                    self.input = Input::Pitch(36);
                }
            }
        });
    }
}

/// Add one pitch at the cursor cell (keyboard record arming).
fn add_at_cursor(project: &mut Project, track_idx: usize, m: usize, s: usize, pitch: u8) {
    if let Some(t) = project.tracks.get_mut(track_idx) {
        t.add_note(m, s, pitch, PLACE_VELOCITY);
    }
}

/// Helper function to create a basic chord progression
fn generate_chord_progression(project: &mut Project) {
    // Get piano track if it exists
    let piano_track_idx = project.tracks.iter().position(|t| t.instrument == InstrumentKind::GrandPiano);

    if let Some(track_index) = piano_track_idx {
        let track = &mut project.tracks[track_index];

        // Clear existing notes in first few measures
        let num_measures_to_clear = 4;
        for measure in 0..num_measures_to_clear.min(project.measures.len()) {
            track.notes.retain(|note| note.measure != measure);
        }

        // Create simple C major progression (C - Am - F - G)
        let root_notes = [60, 69, 53, 55]; // C, A, F, G in MIDI numbers

        for (measure, &root_note) in root_notes.iter().enumerate() {
            if measure >= project.measures.len() { break; }

            // Add bass note on beat 1 of each measure
            track.add_note(measure, 0, root_note - 12, 0.8);   // Bass note one octave below

            // Add chord notes
            track.add_note(measure, 0, root_note + 0, 0.7);     // Root
            track.add_note(measure, 4, root_note + 4, 0.7);     // Third
            track.add_note(measure, 8, root_note + 7, 0.7);     // Fifth

            // Add some arpeggiated notes to make it more interesting
            track.add_note(measure, 12, root_note + 12, 0.6);   // Octave
        }
    }
}

/// Generate a drum pattern based on current tempo and time signature
fn generate_drum_pattern(project: &mut Project) {
    // Get drums track if it exists
    let drums_track_idx = project.tracks.iter().position(|t| t.instrument == InstrumentKind::DrumKit);

    if let Some(track_index) = drums_track_idx {
        let track = &mut project.tracks[track_index];

        // Clear existing drum patterns in all measures
        for measure in 0..project.measures.len() {
            track.notes.retain(|note| note.measure != measure);
        }

        // Simple rock-style drum pattern (kick snare kick snare)
        for i in 0..project.measures.len() {
            // Kick on beats 1 and 3 of each measure
            track.add_note(i, 0, 36, 1.0);   // Kick
            track.add_note(i, 8, 36, 1.0);   // Kick

            // Snare on beat 2 and 4
            track.add_note(i, 4, 38, 0.9);   // Snare
            track.add_note(i, 12, 38, 0.9);  // Snare

            // Hi-hat on every eighth note
            for step in (0..=15).step_by(2) {
                track.add_note(i, step, 42, 0.5);
            }

            // Add some variation - open hi-hats at the end of measures
            if i % 2 == 0 {  // Every other measure
                track.add_note(i, 14, 46, 0.7);
            }
        }
    }
}

/// Generate a more complex chord progression with different patterns
fn generate_advanced_chord_progression(project: &mut Project) {
    let piano_track_idx = project.tracks.iter().position(|t| t.instrument == InstrumentKind::GrandPiano);

    if let Some(track_index) = piano_track_idx {
        let track = &mut project.tracks[track_index];

        // Clear existing notes in first few measures
        let num_measures_to_clear = 8;
        for measure in 0..num_measures_to_clear.min(project.measures.len()) {
            track.notes.retain(|note| note.measure != measure);
        }

        // Create an interesting progression using common progressions:
        // I-vi-IV-V (C-Am-F-G)
        let chords = [
            vec![60, 64, 67],   // C major
            vec![57, 60, 64],   // A minor
            vec![53, 57, 60],   // F major
            vec![55, 59, 62],   // G major
            vec![62, 65, 69],   // D major
            vec![59, 62, 66],   // Bb major
            vec![67, 71, 74],   // E major
            vec![64, 67, 71]    // F# minor
        ];

        for (measure, chord) in chords.iter().enumerate() {
            if measure >= project.measures.len() { break; }

            // Add bass note on beat 1
            track.add_note(measure, 0, chord[0] - 12, 0.8);

            // Add the chord notes with different velocities to create a more dynamic sound
            track.add_note(measure, 0, chord[0], 0.7);     // Root
            track.add_note(measure, 4, chord[1], 0.7);     // Third
            track.add_note(measure, 8, chord[2], 0.7);     // Fifth

            // Add some arpeggiated notes
            track.add_note(measure, 12, chord[0] + 12, 0.6);
        }

        project.name = "Advanced Chord Progression".to_string();
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::with_inner_size([1400.0, 850.0]).with_title("Music Workshop"),
        ..Default::default()
    };
    let creator = |cc: &eframe::CreationContext<'_>| -> Result<Box<dyn eframe::App>, Box<dyn std::error::Error + Send + Sync>> {
        let app = App::new(cc).map_err(|e| e.to_string())?;
        Ok(Box::new(app))
    };
    eframe::run_native("Music Workshop", options, creator)
}

