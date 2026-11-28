use eframe::egui;

use crate::midi_export::export_standard_midi;
use crate::music::{
    add_unique_note, chord_pitches, note_name, ChordQuality, DrumPadKind, NoteEvent,
    ProgressionPreset, TimeSignature,
};

use super::{MusicWorkshopApp, NoteSize};

impl MusicWorkshopApp {
    pub(super) fn add_measure(&mut self) {
        let idx = self.session.measure_sigs.len();
        self.insert_measure_after(idx.saturating_sub(1));
    }

    fn shift_notes_from_beat(&mut self, from_beat: f64, delta_beats: f64) {
        if delta_beats.abs() < 1e-9 {
            return;
        }
        for track in &mut self.session.tracks {
            for note in &mut track.notes {
                if note.start_beat >= from_beat - 1e-9 {
                    note.start_beat = (note.start_beat + delta_beats).max(0.0);
                }
            }
        }
        self.session.transport.active_scheduled_notes.clear();
    }

    pub(super) fn insert_measure_before(&mut self, idx: usize) {
        let at = idx.min(self.session.measure_sigs.len());
        let ts = self
            .session
            .measure_sigs
            .get(at)
            .copied()
            .unwrap_or(TimeSignature {
                numerator: 4,
                denominator: 4,
            });
        let insert_start_beat: f64 = self
            .session
            .measure_sigs
            .iter()
            .take(at)
            .map(|m| m.beats_in_measure())
            .sum();
        let inserted_beats = ts.beats_in_measure();

        self.session.measure_sigs.insert(at, ts);
        self.shift_notes_from_beat(insert_start_beat, inserted_beats);
        self.session.selected_measure = at;
        self.status_message = format!(
            "Inserted Measure {} ({}/{})",
            at + 1,
            ts.numerator,
            ts.denominator
        );
    }

    pub(super) fn insert_measure_after(&mut self, idx: usize) {
        let at = if self.session.measure_sigs.is_empty() {
            0
        } else {
            (idx + 1).min(self.session.measure_sigs.len())
        };
        let ts = self
            .session
            .measure_sigs
            .get(idx.min(self.session.measure_sigs.len().saturating_sub(1)))
            .copied()
            .unwrap_or(TimeSignature {
                numerator: 4,
                denominator: 4,
            });
        let insert_start_beat: f64 = self
            .session
            .measure_sigs
            .iter()
            .take(at)
            .map(|m| m.beats_in_measure())
            .sum();
        let inserted_beats = ts.beats_in_measure();

        self.session.measure_sigs.insert(at, ts);
        self.shift_notes_from_beat(insert_start_beat, inserted_beats);
        self.session.selected_measure = at;
        self.status_message = format!(
            "Inserted Measure {} ({}/{})",
            at + 1,
            ts.numerator,
            ts.denominator
        );
    }

    pub(super) fn delete_measure(&mut self, idx: usize) {
        if self.session.measure_sigs.len() <= 1 || idx >= self.session.measure_sigs.len() {
            self.status_message = "At least one measure must remain".into();
            return;
        }
        self.session.measure_sigs.remove(idx);
        self.session.selected_measure = self
            .session
            .selected_measure
            .min(self.session.measure_sigs.len() - 1);
        self.status_message = format!("Deleted Measure {}", idx + 1);
    }

    fn non_overlapping_duration(
        notes: &[NoteEvent],
        pitch: u8,
        start_beat: f64,
        desired_duration: f64,
    ) -> Option<f64> {
        let occupied_at_start = notes.iter().any(|n| {
            n.pitch == pitch
                && start_beat >= n.start_beat - 1e-9
                && start_beat < (n.start_beat + n.duration) - 1e-9
        });
        if occupied_at_start {
            return None;
        }

        let next_start = notes
            .iter()
            .filter(|n| n.pitch == pitch && n.start_beat > start_beat + 1e-9)
            .map(|n| n.start_beat)
            .fold(f64::INFINITY, f64::min);

        let max_dur = if next_start.is_finite() {
            (next_start - start_beat).max(0.05)
        } else {
            desired_duration.max(0.05)
        };

        Some(desired_duration.max(0.05).min(max_dur))
    }

    fn stamp_chord(
        &mut self,
        root_pitch: u8,
        quality: ChordQuality,
        start_beat: f64,
        duration: f64,
    ) {
        let Some(voice) = self
            .session
            .tracks
            .get(self.session.selected_track)
            .map(|t| t.voice)
        else {
            return;
        };
        if voice.is_drum() {
            self.status_message = "Select an instrument track to stamp chords".into();
            return;
        }

        let pitches = chord_pitches(root_pitch, quality, self.chord_inversion);
        let vel = self.default_velocity;
        let mut stamped_pitches = Vec::new();
        if let Some(track) = self.session.tracks.get_mut(self.session.selected_track) {
            for &pitch in &pitches {
                if let Some(clamped_dur) =
                    Self::non_overlapping_duration(&track.notes, pitch, start_beat, duration)
                {
                    add_unique_note(
                        &mut track.notes,
                        NoteEvent::new(pitch, start_beat, clamped_dur, vel),
                    );
                    stamped_pitches.push(pitch);
                }
            }
        }

        for pitch in stamped_pitches {
            self.trigger_live_note_on(voice, DrumPadKind::Kick, pitch);
        }
        self.status_message = format!(
            "Stamped {}{} at beat {:.2}",
            note_name(root_pitch),
            quality.label(),
            start_beat
        );
    }

    fn stamp_progression(&mut self) {
        let Some(voice) = self
            .session
            .tracks
            .get(self.session.selected_track)
            .map(|t| t.voice)
        else {
            return;
        };
        if voice.is_drum() {
            self.status_message = "Select an instrument track to stamp progressions".into();
            return;
        }

        let measures = self.session.measure_start_beats();
        let start_m = self
            .session
            .selected_measure
            .min(measures.len().saturating_sub(1));
        let steps = self.progression_preset.steps();
        let vel = self.default_velocity;

        let mut preview_pitches = Vec::new();
        if let Some(track) = self.session.tracks.get_mut(self.session.selected_track) {
            for (offset_idx, &(semitone, quality)) in steps.iter().enumerate() {
                let m_idx = start_m + offset_idx;
                if let Some((_, m_start, m_end, _)) = measures.get(m_idx) {
                    let duration = (m_end - m_start).max(0.25);
                    let root = self.key_root_pitch.saturating_add(semitone);
                    let pitches = chord_pitches(root, quality, self.chord_inversion);

                    for &pitch in &pitches {
                        if let Some(clamped_dur) =
                            Self::non_overlapping_duration(&track.notes, pitch, *m_start, duration)
                        {
                            add_unique_note(
                                &mut track.notes,
                                NoteEvent::new(pitch, *m_start, clamped_dur, vel),
                            );
                        }
                    }
                    if offset_idx == 0 {
                        preview_pitches = pitches;
                    }
                }
            }
        }

        for pitch in preview_pitches {
            self.trigger_live_note_on(voice, DrumPadKind::Kick, pitch);
        }
        self.status_message = format!(
            "Stamped {} in {}",
            self.progression_preset.label(),
            note_name(self.key_root_pitch)
        );
    }

    fn export_midi_with_dialog(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Standard MIDI", &["mid", "midi"])
            .set_file_name("music_workshop_song.mid")
            .save_file()
        else {
            self.status_message = "MIDI export canceled".into();
            return;
        };

        let measures = self.session.measure_start_beats();
        match export_standard_midi(
            &path,
            self.session.transport.bpm,
            &measures,
            &self.session.tracks,
        ) {
            Ok(()) => {
                let display_name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("music_workshop_song.mid");
                self.status_message = format!("Exported {display_name}");
            }
            Err(err) => self.status_message = err,
        }
    }

    pub(super) fn draw_top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            let play_pause_label = if self.session.transport.playing {
                "Pause (Space)"
            } else {
                "Play (Space)"
            };
            if ui.button(play_pause_label).clicked() {
                self.session.play_or_pause();
            }

            if ui.button("Stop").clicked() {
                self.session.stop_transport();
            }

            let rec_clicked = ui
                .toggle_value(&mut self.session.transport.recording, "Record")
                .clicked();
            if rec_clicked {
                self.status_message = if self.session.transport.recording {
                    "Recording live notes at playhead until release".into()
                } else {
                    self.session.transport.recording_notes.clear();
                    "Recording off".into()
                };
            }

            let max_beats = self.session.total_beats().max(1.0);
            let mut scrub_beat = self.session.transport.playhead_beat;
            ui.label("Scrub:");
            let slider_resp = ui.add(
                egui::Slider::new(&mut scrub_beat, 0.0..=max_beats)
                    .step_by(0.05)
                    .show_value(false),
            );
            if slider_resp.dragged() || (slider_resp.changed() && !self.session.transport.playing) {
                self.session.scrub_playhead_to(scrub_beat);
            }
            ui.label(format!("{:.2}b", self.session.transport.playhead_beat));

            ui.separator();

            ui.label("BPM:");
            ui.add(
                egui::DragValue::new(&mut self.session.transport.bpm)
                    .range(40.0..=240.0)
                    .speed(0.5),
            );

            ui.separator();

            let max_m = self.session.measure_sigs.len().saturating_sub(1);
            self.session.selected_measure = self.session.selected_measure.min(max_m);
            let cur_m = self.session.selected_measure;

            if ui.button("+ Left").clicked() {
                self.insert_measure_before(cur_m);
            }
            if ui.button("+ Right").clicked() {
                self.insert_measure_after(cur_m);
            }
            if ui.button("+ Add Measure").clicked() {
                self.add_measure();
            }
            if self.session.measure_sigs.len() > 1 && ui.button("Del Measure").clicked() {
                self.delete_measure(cur_m);
            }

            let max_m_after = self.session.measure_sigs.len().saturating_sub(1);
            self.session.selected_measure = self.session.selected_measure.min(max_m_after);
            ui.label("Measure:");
            ui.add(
                egui::DragValue::new(&mut self.session.selected_measure).range(0..=max_m_after),
            );

            if let Some(ts) = self.session.measure_sigs.get_mut(self.session.selected_measure) {
                ui.label("Time Sig:");
                ui.add(egui::DragValue::new(&mut ts.numerator).range(1..=32));
                ui.label("/");
                ui.add(egui::DragValue::new(&mut ts.denominator).range(1..=32));
            }

            ui.separator();

            ui.label("Grid:");
            egui::ComboBox::from_id_salt("subdiv_combo")
                .selected_text(match self.step_divisions {
                    1 => "1/4 (Quarter)",
                    2 => "1/8 (Eighth)",
                    _ => "1/16 (Sixteenth)",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.step_divisions, 1, "1/4 (Quarter)");
                    ui.selectable_value(&mut self.step_divisions, 2, "1/8 (Eighth)");
                    ui.selectable_value(&mut self.step_divisions, 4, "1/16 (Sixteenth)");
                });

            ui.toggle_value(&mut self.snap_to_grid, "Snap (B)");
            ui.toggle_value(&mut self.note_placing_enabled, "Place (P)");

            ui.label("Note Size:");
            for size in NoteSize::ALL {
                if ui
                    .selectable_label(self.note_size == size, size.label())
                    .clicked()
                {
                    self.note_size = size;
                }
            }

            ui.label("Vel:");
            ui.add(egui::Slider::new(&mut self.default_velocity, 0.1..=1.0).show_value(false));
        });

        ui.separator();

        ui.horizontal_wrapped(|ui| {
            ui.label("Key / Chord:");
            egui::ComboBox::from_id_salt("key_root_combo")
                .selected_text(note_name(self.key_root_pitch))
                .show_ui(ui, |ui| {
                    for p in 48..=72 {
                        ui.selectable_value(&mut self.key_root_pitch, p, note_name(p));
                    }
                });

            egui::ComboBox::from_id_salt("chord_qual_combo")
                .selected_text(self.chord_quality.label())
                .show_ui(ui, |ui| {
                    for q in ChordQuality::ALL {
                        ui.selectable_value(&mut self.chord_quality, q, q.label());
                    }
                });

            ui.label("Inv:");
            ui.add(egui::DragValue::new(&mut self.chord_inversion).range(0..=2));

            if ui.button("Stamp Chord").clicked() {
                let beat = self.session.transport.playhead_beat;
                self.stamp_chord(
                    self.key_root_pitch,
                    self.chord_quality,
                    beat,
                    self.note_size.beats(),
                );
            }

            ui.separator();

            ui.label("Progression:");
            egui::ComboBox::from_id_salt("prog_combo")
                .selected_text(self.progression_preset.label())
                .show_ui(ui, |ui| {
                    for preset in ProgressionPreset::ALL {
                        ui.selectable_value(&mut self.progression_preset, preset, preset.label());
                    }
                });

            if ui.button("Stamp Progression").clicked() {
                self.stamp_progression();
            }

            ui.separator();

            if ui.button("Export .mid...").clicked() {
                self.export_midi_with_dialog();
            }

            if !self.status_message.is_empty() {
                ui.label(&self.status_message);
            }
        });
    }
}