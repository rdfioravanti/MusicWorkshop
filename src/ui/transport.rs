use eframe::egui;

use crate::audio::AudioMsg;
use crate::midi_export::export_standard_midi;
use crate::music::{add_unique_note, chord_pitches, note_name, ChordQuality, DrumPadKind, NoteEvent, ProgressionPreset, TimeSignature};

use super::{MusicWorkshopApp, NoteSize};

impl MusicWorkshopApp {
    pub(super) fn add_measure(&mut self) {
        let idx = self.measure_sigs.len();
        self.insert_measure_after(idx.saturating_sub(1));
    }

    fn shift_notes_from_beat(&mut self, from_beat: f64, delta_beats: f64) {
        if delta_beats.abs() < 1e-9 {
            return;
        }
        for track in &mut self.tracks {
            for note in &mut track.notes {
                if note.start_beat >= from_beat - 1e-9 {
                    note.start_beat = (note.start_beat + delta_beats).max(0.0);
                }
            }
        }
        self.active_scheduled_notes.clear();
    }

    pub(super) fn insert_measure_before(&mut self, idx: usize) {
        let at = idx.min(self.measure_sigs.len());
        let ts = self
            .measure_sigs
            .get(at)
            .copied()
            .unwrap_or(TimeSignature {
                numerator: 4,
                denominator: 4,
            });
        let insert_start_beat: f64 = self
            .measure_sigs
            .iter()
            .take(at)
            .map(|m| m.beats_in_measure())
            .sum();
        let inserted_beats = ts.beats_in_measure();

        self.measure_sigs.insert(at, ts);
        self.shift_notes_from_beat(insert_start_beat, inserted_beats);
        self.selected_measure = at;
        self.status_message = format!(
            "Inserted Measure {} ({}/{})",
            at + 1,
            ts.numerator,
            ts.denominator
        );
    }

    pub(super) fn insert_measure_after(&mut self, idx: usize) {
        let at = if self.measure_sigs.is_empty() {
            0
        } else {
            (idx + 1).min(self.measure_sigs.len())
        };
        let ts = self
            .measure_sigs
            .get(idx.min(self.measure_sigs.len().saturating_sub(1)))
            .copied()
            .unwrap_or(TimeSignature {
                numerator: 4,
                denominator: 4,
            });
        let insert_start_beat: f64 = self
            .measure_sigs
            .iter()
            .take(at)
            .map(|m| m.beats_in_measure())
            .sum();
        let inserted_beats = ts.beats_in_measure();

        self.measure_sigs.insert(at, ts);
        self.shift_notes_from_beat(insert_start_beat, inserted_beats);
        self.selected_measure = at;
        self.status_message = format!(
            "Inserted Measure {} ({}/{})",
            at + 1,
            ts.numerator,
            ts.denominator
        );
    }

    pub(super) fn delete_measure(&mut self, idx: usize) {
        if self.measure_sigs.len() <= 1 || idx >= self.measure_sigs.len() {
            self.status_message = "At least one measure must remain".into();
            return;
        }
        self.measure_sigs.remove(idx);
        self.selected_measure = self.selected_measure.min(self.measure_sigs.len() - 1);
        self.status_message = format!("Deleted Measure {}", idx + 1);
    }

    fn stamp_chord(
        &mut self,
        root_pitch: u8,
        quality: ChordQuality,
        start_beat: f64,
        duration: f64,
    ) {
        let Some(voice) = self.tracks.get(self.selected_track).map(|t| t.voice) else {
            return;
        };
        if voice.is_drum() {
            self.status_message = "Select an instrument track to stamp chords".into();
            return;
        }

        let pitches = chord_pitches(root_pitch, quality, self.chord_inversion);
        let vel = self.default_velocity;
        if let Some(track) = self.tracks.get_mut(self.selected_track) {
            for &pitch in &pitches {
                add_unique_note(
                    &mut track.notes,
                    NoteEvent::new(pitch, start_beat, duration, vel),
                );
            }
        }

        for pitch in pitches {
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
        let Some(voice) = self.tracks.get(self.selected_track).map(|t| t.voice) else {
            return;
        };
        if voice.is_drum() {
            self.status_message = "Select an instrument track to stamp progressions".into();
            return;
        }

        let measures = self.measure_start_beats();
        let start_m = self.selected_measure.min(measures.len().saturating_sub(1));
        let steps = self.progression_preset.steps();
        let vel = self.default_velocity;

        let mut preview_pitches = Vec::new();
        if let Some(track) = self.tracks.get_mut(self.selected_track) {
            for (offset_idx, &(semitone, quality)) in steps.iter().enumerate() {
                let m_idx = start_m + offset_idx;
                if let Some((_, m_start, m_end, _)) = measures.get(m_idx) {
                    let duration = (m_end - m_start).max(0.25);
                    let root = self.key_root_pitch.saturating_add(semitone);
                    let pitches = chord_pitches(root, quality, self.chord_inversion);

                    for &pitch in &pitches {
                        add_unique_note(
                            &mut track.notes,
                            NoteEvent::new(pitch, *m_start, duration, vel),
                        );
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

        let measures = self.measure_start_beats();
        match export_standard_midi(&path, self.bpm, &measures, &self.tracks) {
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
            let play_label = if self.playing {
                "Stop (Space)"
            } else {
                "Play (Space)"
            };
            if ui.button(play_label).clicked() {
                self.toggle_play();
            }

            if ui.button("Rewind").clicked() {
                self.playhead_beat = 0.0;
                self.active_scheduled_notes.clear();
                let _ = self.audio_tx.send(AudioMsg::AllOff);
            }

            ui.separator();

            ui.label("BPM:");
            ui.add(
                egui::DragValue::new(&mut self.bpm)
                    .range(40.0..=240.0)
                    .speed(0.5),
            );

            ui.separator();

            let max_m = self.measure_sigs.len().saturating_sub(1);
            self.selected_measure = self.selected_measure.min(max_m);
            let cur_m = self.selected_measure;

            if ui.button("+ Left").clicked() {
                self.insert_measure_before(cur_m);
            }
            if ui.button("+ Right").clicked() {
                self.insert_measure_after(cur_m);
            }
            if ui.button("+ Add Measure").clicked() {
                self.add_measure();
            }
            if self.measure_sigs.len() > 1 && ui.button("Del Measure").clicked() {
                self.delete_measure(cur_m);
            }

            let max_m_after = self.measure_sigs.len().saturating_sub(1);
            self.selected_measure = self.selected_measure.min(max_m_after);
            ui.label("Measure:");
            ui.add(egui::DragValue::new(&mut self.selected_measure).range(0..=max_m_after));

            if let Some(ts) = self.measure_sigs.get_mut(self.selected_measure) {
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

            ui.toggle_value(&mut self.snap_to_grid, "Snap (G)");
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

            ui.label(format!("Playhead: {:.2}b", self.playhead_beat));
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
                let beat = self.playhead_beat;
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