use eframe::egui::{self, Color32, CursorIcon, Pos2, Rect, Sense, Stroke, Vec2};

use crate::music::{add_unique_note, note_name, NoteEvent};

use super::{DragResizeState, GridContextTarget, MusicWorkshopApp, ResizeEdge};

impl MusicWorkshopApp {
    pub(super) fn draw_note_grid(&mut self, ui: &mut egui::Ui) {
        let Some(track_idx) = (self.selected_track < self.tracks.len()).then_some(self.selected_track)
        else {
            return;
        };

        let is_drum = self.tracks[track_idx].voice.is_drum();
        let voice = self.tracks[track_idx].voice;

        // Each row is (pitch, optional_drum_channel_idx, label)
        let row_entries: Vec<(u8, Option<usize>, String)> = if is_drum {
            self.tracks[track_idx]
                .drum_channels
                .iter()
                .enumerate()
                .rev()
                .map(|(c_idx, ch)| {
                    (
                        ch.pitch,
                        Some(c_idx),
                        format!("{} ({})", ch.name, note_name(ch.pitch)),
                    )
                })
                .collect()
        } else {
            (48..=71)
                .rev()
                .map(|p| (p, None, note_name(p)))
                .collect()
        };

        let total_beats = self.total_beats().max(1.0);
        let beat_width = 56.0_f32;
        let row_height = 22.0_f32;
        let label_width = if is_drum { 128.0_f32 } else { 64.0_f32 };
        let header_h = 24.0_f32;

        let grid_w = label_width + (total_beats as f32) * beat_width;
        let grid_h = (row_entries.len().max(1) as f32) * row_height;

        ui.horizontal_wrapped(|ui| {
            ui.heading("Note Grid");
            ui.label(
                "Click cell to add (P toggles placing) • Drag note edges to resize • Click/right-click non-note to deselect • Right-click note, drum row, or measure",
            );
        });

        let measures = self.measure_start_beats();
        let step_beats = 1.0 / self.step_divisions as f64;
        let new_note_beats = self.note_size.beats();
        let new_note_vel = self.default_velocity;
        let snap_enabled = self.snap_to_grid;
        let placing_enabled = self.note_placing_enabled;

        let mut clicked_measure: Option<usize> = None;
        let mut pending_measure_action: Option<(usize, i8)> = None;

        egui::ScrollArea::both()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let (outer_rect, response) = ui.allocate_exact_size(
                    Vec2::new(grid_w, grid_h + header_h),
                    Sense::click_and_drag(),
                );

                let grid_rect = Rect::from_min_size(
                    Pos2::new(outer_rect.left() + label_width, outer_rect.top() + header_h),
                    Vec2::new((total_beats as f32) * beat_width, grid_h),
                );

                let note_row_idx = |note: &NoteEvent| -> Option<usize> {
                    row_entries.iter().position(|(p, _, _)| *p == note.pitch)
                };

                let mut note_rects: Vec<(usize, Rect)> = Vec::new();
                for (n_idx, note) in self.tracks[track_idx].notes.iter().enumerate() {
                    if let Some(r_idx) = note_row_idx(note) {
                        let x0 = grid_rect.left() + (note.start_beat as f32) * beat_width;
                        let w = (((note.duration as f32) * beat_width) - 2.0).max(12.0);
                        let y0 = grid_rect.top() + r_idx as f32 * row_height + 2.0;
                        let n_rect = Rect::from_min_size(
                            Pos2::new(x0, y0),
                            Vec2::new(w, row_height - 4.0),
                        );
                        note_rects.push((n_idx, n_rect));
                    }
                }

                let hit_edge = |pos: Pos2| -> Option<(usize, ResizeEdge)> {
                    for &(n_idx, r) in &note_rects {
                        if !r.contains(pos) {
                            continue;
                        }
                        let edge_zone = (r.width() * 0.35).clamp(4.0, 9.0);
                        if (pos.x - r.left()) <= edge_zone {
                            return Some((n_idx, ResizeEdge::Left));
                        }
                        if (r.right() - pos.x) <= edge_zone {
                            return Some((n_idx, ResizeEdge::Right));
                        }
                    }
                    None
                };

                let pointer_pos = ui
                    .ctx()
                    .input(|i| i.pointer.hover_pos().or_else(|| i.pointer.interact_pos()));

                if let Some(hover_pos) = pointer_pos {
                    if hit_edge(hover_pos).is_some() || self.drag_resize.is_some() {
                        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
                    }
                }

                if response.drag_started() {
                    if let Some(start_pos) = response.interact_pointer_pos() {
                        if let Some((n_idx, edge)) = hit_edge(start_pos) {
                            if let Some(note) = self.tracks[track_idx].notes.get(n_idx) {
                                self.selected_note = Some((track_idx, n_idx));
                                self.grid_context_target = GridContextTarget::None;
                                self.drag_resize = Some(DragResizeState {
                                    track_idx,
                                    note_idx: n_idx,
                                    edge,
                                    fixed_end_beat: note.start_beat + note.duration,
                                    fixed_start_beat: note.start_beat,
                                });
                            }
                        } else {
                            self.selected_note = None;
                            self.grid_context_target = GridContextTarget::None;
                        }
                    }
                }

                if let Some(drag) = self.drag_resize {
                    if drag.track_idx == track_idx && ui.ctx().input(|i| i.pointer.any_down()) {
                        if let Some(cur_pos) = pointer_pos {
                            if let Some(note) = self.tracks[track_idx].notes.get_mut(drag.note_idx) {
                                let raw_beat =
                                    (((cur_pos.x - grid_rect.left()) as f64) / beat_width as f64)
                                        .max(0.0);
                                match drag.edge {
                                    ResizeEdge::Right => {
                                        let min_dur = if snap_enabled { step_beats } else { 0.05 };
                                        let raw_dur = (raw_beat - drag.fixed_start_beat).max(min_dur);
                                        note.start_beat = drag.fixed_start_beat;
                                        note.duration = if snap_enabled {
                                            ((raw_dur / step_beats).round() * step_beats)
                                                .max(step_beats)
                                        } else {
                                            raw_dur
                                        };
                                    }
                                    ResizeEdge::Left => {
                                        let min_gap = if snap_enabled { step_beats } else { 0.05 };
                                        let max_start =
                                            (drag.fixed_end_beat - min_gap).max(0.0);
                                        let clamped_start = if snap_enabled {
                                            ((raw_beat / step_beats).round() * step_beats)
                                                .clamp(0.0, max_start)
                                        } else {
                                            raw_beat.clamp(0.0, max_start)
                                        };
                                        note.start_beat = clamped_start;
                                        note.duration =
                                            (drag.fixed_end_beat - clamped_start).max(0.05);
                                    }
                                }
                            }
                        }
                    } else if !ui.ctx().input(|i| i.pointer.any_down()) {
                        self.drag_resize = None;
                    }
                }

                if response.drag_stopped() {
                    self.drag_resize = None;
                }

                if response.secondary_clicked() {
                    if let Some(pos) = response.interact_pointer_pos() {
                        if pos.y >= outer_rect.top() && pos.y <= outer_rect.top() + header_h {
                            self.selected_note = None;
                            let mut found_m = None;
                            for &(m_idx, start_b, end_b, _) in &measures {
                                let x0 = grid_rect.left() + (start_b as f32) * beat_width;
                                let x1 = grid_rect.left() + (end_b as f32) * beat_width;
                                if pos.x >= x0 && pos.x <= x1 {
                                    found_m = Some(m_idx);
                                    break;
                                }
                            }
                            self.grid_context_target = match found_m {
                                Some(m_idx) => {
                                    self.selected_measure = m_idx;
                                    GridContextTarget::Measure { measure_idx: m_idx }
                                }
                                None => GridContextTarget::None,
                            };
                        } else if let Some(&(n_idx, _)) =
                            note_rects.iter().find(|(_, r)| r.contains(pos))
                        {
                            self.selected_note = Some((track_idx, n_idx));
                            self.grid_context_target = GridContextTarget::Note {
                                track_idx,
                                note_idx: n_idx,
                            };
                        } else {
                            self.selected_note = None;
                            if is_drum && pos.y >= grid_rect.top() && pos.y <= grid_rect.bottom() {
                                let r_idx = ((pos.y - grid_rect.top()) / row_height).floor() as usize;
                                if let Some((_, Some(c_idx), _)) = row_entries.get(r_idx) {
                                    self.grid_context_target = GridContextTarget::DrumChannel {
                                        track_idx,
                                        channel_idx: *c_idx,
                                    };
                                } else {
                                    self.grid_context_target = GridContextTarget::None;
                                }
                            } else {
                                self.grid_context_target = GridContextTarget::None;
                            }
                        }
                    } else {
                        self.selected_note = None;
                        self.grid_context_target = GridContextTarget::None;
                    }
                }

                response.context_menu(|ui| match self.grid_context_target {
                    GridContextTarget::Note { track_idx, note_idx } => {
                        if let Some(note) = self
                            .tracks
                            .get_mut(track_idx)
                            .and_then(|t| t.notes.get_mut(note_idx))
                        {
                            ui.label(format!("Edit {}", note_name(note.pitch)));
                            ui.add(
                                egui::Slider::new(&mut note.velocity, 0.05..=1.0).text("Velocity"),
                            );
                            ui.add(egui::Slider::new(&mut note.fade_in, 0.0..=0.45).text("Fade In"));
                            ui.add(
                                egui::Slider::new(&mut note.fade_out, 0.0..=0.45).text("Fade Out"),
                            );
                            if ui.button("Reset Fades").clicked() {
                                note.fade_in = 0.05;
                                note.fade_out = 0.15;
                                note.fade_curve = 1.0;
                                ui.close_menu();
                            }
                            if ui.button("Delete Note (Del)").clicked() {
                                self.delete_selected_note();
                                ui.close_menu();
                            }
                        }
                    }
                    GridContextTarget::DrumChannel {
                        track_idx: t_idx,
                        channel_idx: c_idx,
                    } => {
                        self.draw_drum_channel_context_menu(ui, t_idx, Some(c_idx));
                    }
                    GridContextTarget::Measure { measure_idx } => {
                        ui.label(format!("Measure {}", measure_idx + 1));
                        if ui.button("Insert Measure Left").clicked() {
                            pending_measure_action = Some((measure_idx, -1));
                            ui.close_menu();
                        }
                        if ui.button("Insert Measure Right").clicked() {
                            pending_measure_action = Some((measure_idx, 1));
                            ui.close_menu();
                        }
                        if self.measure_sigs.len() > 1 && ui.button("Delete Measure").clicked() {
                            pending_measure_action = Some((measure_idx, 0));
                            ui.close_menu();
                        }
                    }
                    GridContextTarget::None => {
                        ui.close_menu();
                    }
                });

                if response.clicked() && self.drag_resize.is_none() {
                    self.grid_context_target = GridContextTarget::None;
                    if let Some(pos) = response.interact_pointer_pos() {
                        if pos.y >= outer_rect.top() && pos.y <= outer_rect.top() + header_h {
                            self.selected_note = None;
                            for &(m_idx, start_b, end_b, _) in &measures {
                                let x0 = grid_rect.left() + (start_b as f32) * beat_width;
                                let x1 = grid_rect.left() + (end_b as f32) * beat_width;
                                if pos.x >= x0 && pos.x <= x1 {
                                    clicked_measure = Some(m_idx);
                                    break;
                                }
                            }
                        } else if grid_rect.contains(pos) {
                            if let Some(&(n_idx, _)) =
                                note_rects.iter().find(|(_, r)| r.contains(pos))
                            {
                                self.selected_note = Some((track_idx, n_idx));
                                if let Some(note) = self.tracks[track_idx].notes.get(n_idx) {
                                    let dk = self.drum_kind_for_pitch(track_idx, note.pitch);
                                    self.trigger_live_note_on(voice, dk, note.pitch);
                                }
                            } else {
                                self.selected_note = None;
                                if placing_enabled {
                                    let rel_x = (pos.x - grid_rect.left()) as f64;
                                    let rel_y = pos.y - grid_rect.top();
                                    let raw_beat = (rel_x / beat_width as f64).max(0.0);
                                    let start_beat = if snap_enabled {
                                        (raw_beat / step_beats).floor() * step_beats
                                    } else {
                                        raw_beat
                                    };
                                    let r_idx = (rel_y / row_height).floor() as usize;

                                    if let Some(&(pitch, _, _)) = row_entries.get(r_idx) {
                                        let placed_idx = add_unique_note(
                                            &mut self.tracks[track_idx].notes,
                                            NoteEvent::new(
                                                pitch,
                                                start_beat,
                                                new_note_beats,
                                                new_note_vel,
                                            ),
                                        );
                                        self.selected_note = Some((track_idx, placed_idx));
                                        let dk = self.drum_kind_for_pitch(track_idx, pitch);
                                        self.trigger_live_note_on(voice, dk, pitch);
                                    }
                                }
                            }
                        } else {
                            self.selected_note = None;
                        }
                    }
                }

                let painter = ui.painter();

                for (m_idx, start_b, end_b, ts) in &measures {
                    let x0 = grid_rect.left() + (*start_b as f32) * beat_width;
                    let x1 = grid_rect.left() + (*end_b as f32) * beat_width;
                    let m_rect = Rect::from_min_max(
                        Pos2::new(x0, outer_rect.top()),
                        Pos2::new(x1, outer_rect.top() + header_h),
                    );
                    let bg = if *m_idx == self.selected_measure {
                        Color32::from_rgb(55, 85, 130)
                    } else {
                        Color32::from_gray(42)
                    };
                    painter.rect_filled(m_rect, 2.0, bg);
                    painter.rect_stroke(m_rect, 0.0, Stroke::new(1.0_f32, Color32::from_gray(80)));
                    painter.text(
                        m_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        format!("M{} ({}/{})", m_idx + 1, ts.numerator, ts.denominator),
                        egui::FontId::proportional(11.0),
                        Color32::WHITE,
                    );
                }

                for (r_idx, (_pitch, _c_idx, row_label)) in row_entries.iter().enumerate() {
                    let y0 = grid_rect.top() + r_idx as f32 * row_height;
                    let label_rect = Rect::from_min_size(
                        Pos2::new(outer_rect.left(), y0),
                        Vec2::new(label_width, row_height),
                    );

                    painter.rect_filled(label_rect, 0.0, Color32::from_gray(35));
                    painter.rect_stroke(
                        label_rect,
                        0.0,
                        Stroke::new(0.5_f32, Color32::from_gray(65)),
                    );
                    painter.text(
                        label_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        row_label,
                        egui::FontId::proportional(11.0),
                        Color32::LIGHT_GRAY,
                    );

                    let row_rect = Rect::from_min_size(
                        Pos2::new(grid_rect.left(), y0),
                        Vec2::new(grid_rect.width(), row_height),
                    );
                    let row_bg = if r_idx % 2 == 0 {
                        Color32::from_gray(26)
                    } else {
                        Color32::from_gray(31)
                    };
                    painter.rect_filled(row_rect, 0.0, row_bg);
                    painter.rect_stroke(row_rect, 0.0, Stroke::new(0.5_f32, Color32::from_gray(50)));
                }

                let total_steps = (total_beats / step_beats).round() as usize;
                for s in 0..=total_steps {
                    let b = s as f64 * step_beats;
                    let x = grid_rect.left() + (b as f32) * beat_width;
                    let is_beat = (b.fract()).abs() < 1e-6;
                    let stroke = if is_beat {
                        Stroke::new(1.0_f32, Color32::from_gray(85))
                    } else {
                        Stroke::new(0.5_f32, Color32::from_gray(48))
                    };
                    painter.line_segment(
                        [Pos2::new(x, grid_rect.top()), Pos2::new(x, grid_rect.bottom())],
                        stroke,
                    );
                }

                for (_, start_b, _, _) in &measures {
                    let x = grid_rect.left() + (*start_b as f32) * beat_width;
                    painter.line_segment(
                        [Pos2::new(x, grid_rect.top()), Pos2::new(x, grid_rect.bottom())],
                        Stroke::new(2.0_f32, Color32::from_rgb(130, 175, 240)),
                    );
                }

                for (n_idx, note) in self.tracks[track_idx].notes.iter().enumerate() {
                    if let Some(r_idx) = note_row_idx(note) {
                        let x0 = grid_rect.left() + (note.start_beat as f32) * beat_width;
                        let w = (((note.duration as f32) * beat_width) - 2.0).max(12.0);
                        let y0 = grid_rect.top() + r_idx as f32 * row_height + 2.0;
                        let n_rect = Rect::from_min_size(
                            Pos2::new(x0, y0),
                            Vec2::new(w, row_height - 4.0),
                        );
                        let is_selected = self.selected_note == Some((track_idx, n_idx));
                        let vel_shade =
                            (110.0 + note.velocity * 110.0).clamp(90.0, 235.0) as u8;
                        let fill = if is_selected {
                            Color32::from_rgb(110, 215, 175)
                        } else {
                            Color32::from_rgb(65, vel_shade, 135)
                        };
                        painter.rect_filled(n_rect, 3.0, fill);
                        if is_selected {
                            painter.rect_stroke(
                                n_rect,
                                3.0,
                                Stroke::new(1.5_f32, Color32::from_rgb(245, 225, 110)),
                            );
                        }
                        painter.line_segment(
                            [
                                Pos2::new(n_rect.left() + 2.0, n_rect.top() + 2.0),
                                Pos2::new(n_rect.left() + 2.0, n_rect.bottom() - 2.0),
                            ],
                            Stroke::new(2.0_f32, Color32::from_rgb(25, 70, 50)),
                        );
                        painter.line_segment(
                            [
                                Pos2::new(n_rect.right() - 2.0, n_rect.top() + 2.0),
                                Pos2::new(n_rect.right() - 2.0, n_rect.bottom() - 2.0),
                            ],
                            Stroke::new(2.0_f32, Color32::from_rgb(25, 70, 50)),
                        );
                    }
                }

                let ph_x = grid_rect.left() + (self.playhead_beat as f32) * beat_width;
                painter.line_segment(
                    [Pos2::new(ph_x, outer_rect.top()), Pos2::new(ph_x, grid_rect.bottom())],
                    Stroke::new(2.0_f32, Color32::from_rgb(240, 100, 90)),
                );
            });

        if let Some(m_idx) = clicked_measure {
            self.selected_measure = m_idx;
        }
        if let Some((m_idx, action)) = pending_measure_action {
            match action {
                -1 => self.insert_measure_before(m_idx),
                1 => self.insert_measure_after(m_idx),
                0 => self.delete_measure(m_idx),
                _ => {}
            }
            self.grid_context_target = GridContextTarget::None;
        }
    }
}