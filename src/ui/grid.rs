use eframe::egui::{self, Color32, CursorIcon, Key, Pos2, Rect, Sense, Stroke, Vec2};

use crate::music::{add_unique_note, note_name, NoteEvent};

use super::{
    DragDrumRowState, DragResizeState, GridContextTarget, MusicWorkshopApp, ResizeEdge,
};

impl MusicWorkshopApp {
    pub(super) fn draw_note_grid(&mut self, ui: &mut egui::Ui) {
        let Some(track_idx) = (self.session.selected_track < self.session.tracks.len())
            .then_some(self.session.selected_track)
        else {
            ui.label("No track selected. Use + Add Track on the left to add one.");
            return;
        };

        let is_drum = self.session.tracks[track_idx].voice.is_drum();
        let voice = self.session.tracks[track_idx].voice;
        let bpm = self.session.transport.bpm;

        let row_entries: Vec<(u8, Option<usize>, String)> = if is_drum {
            self.session.tracks[track_idx]
                .drum_channels
                .iter()
                .enumerate()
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

        let measures = self.session.measure_start_beats();
        let total_beats = measures
            .last()
            .map(|(_, _, end_b, _)| *end_b)
            .unwrap_or_else(|| self.session.total_beats())
            .max(1.0);

        let label_width = if is_drum { 128.0_f32 } else { 64.0_f32 };
        let header_h = 24.0_f32;

        ui.horizontal_wrapped(|ui| {
            ui.heading("Note Grid");
            ui.label(format!("Zoom: {:.0}%", self.grid_h_zoom * 100.0));
            if ui.small_button("Reset Zoom").clicked() {
                self.grid_h_zoom = 1.0;
            }
            ui.label(
                "Scroll to zoom horizontally • Scrollbar or Up/Down keys to scroll vertically • Click/drag measure bar to scrub playhead • Click cell to add (P toggles placing)",
            );
        });

        let avail = ui.available_size();
        let scroll_view_h = avail.y.max(80.0);
        let row_count = row_entries.len().max(1) as f32;
        let row_height = ((scroll_view_h - header_h) / row_count).max(20.0);
        let beat_width = (56.0_f32 * self.grid_h_zoom).clamp(24.0, 220.0);

        let grid_w = label_width + (total_beats as f32) * beat_width;
        let grid_h = row_count * row_height;

        let step_divisions = self.step_divisions.max(1);
        let step_beats = 1.0 / step_divisions as f64;
        let new_note_beats = self.note_size.beats();
        let new_note_vel = self.default_velocity;
        let snap_enabled = self.snap_to_grid;
        let placing_enabled = self.note_placing_enabled;

        let mut clicked_measure: Option<usize> = None;
        let mut scrubbed_beat: Option<f64> = None;
        let mut pending_measure_action: Option<(usize, i8)> = None;
        let mut pending_drum_move: Option<(usize, usize, usize)> = None;
        let mut zoom_delta_y: f32 = 0.0;
        let mut v_key_delta: f32 = 0.0;
        let mut just_finished_resize = false;
        let mut just_finished_row_drag = false;

        let scroll_resp = egui::ScrollArea::both()
            .id_salt(("note_grid_scroll", track_idx))
            .auto_shrink([false, false])
            .max_height(scroll_view_h)
            .show(ui, |ui| {
                let (outer_rect, response) = ui.allocate_exact_size(
                    Vec2::new(grid_w, (grid_h + header_h).max(scroll_view_h)),
                    Sense::click_and_drag(),
                );

                let grid_rect = Rect::from_min_size(
                    Pos2::new(outer_rect.left() + label_width, outer_rect.top() + header_h),
                    Vec2::new((total_beats as f32) * beat_width, grid_h),
                );

                if response.hovered() || ui.rect_contains_pointer(ui.clip_rect()) {
                    ui.ctx().input_mut(|i| {
                        let dy = i.smooth_scroll_delta.y;
                        if dy.abs() > 0.01 {
                            zoom_delta_y = dy;
                        }
                        i.smooth_scroll_delta.y = 0.0;
                        i.raw_scroll_delta.y = 0.0;

                        if i.key_pressed(Key::ArrowUp) {
                            v_key_delta -= row_height * 2.0;
                        }
                        if i.key_pressed(Key::ArrowDown) {
                            v_key_delta += row_height * 2.0;
                        }
                    });
                }

                if v_key_delta.abs() > 0.01 {
                    ui.scroll_with_delta(Vec2::new(0.0, -v_key_delta));
                }

                let note_row_idx = |note: &NoteEvent| -> Option<usize> {
                    row_entries.iter().position(|(p, _, _)| *p == note.pitch)
                };

                let mut note_rects: Vec<(usize, Rect)> = Vec::new();
                for (n_idx, note) in self.session.tracks[track_idx].notes.iter().enumerate() {
                    if let Some(r_idx) = note_row_idx(note) {
                        let x0 = grid_rect.left() + (note.start_beat as f32) * beat_width;
                        let w = (((note.duration as f32) * beat_width) - 2.0).max(12.0);
                        let y0 = grid_rect.top() + r_idx as f32 * row_height + 2.0;
                        let n_rect = Rect::from_min_size(
                            Pos2::new(x0, y0),
                            Vec2::new(w, (row_height - 4.0).max(10.0)),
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

                let hit_drum_row_label = |pos: Pos2| -> Option<(usize, usize)> {
                    if !is_drum {
                        return None;
                    }
                    let labels_rect = Rect::from_min_size(
                        Pos2::new(outer_rect.left(), grid_rect.top()),
                        Vec2::new(label_width, grid_h),
                    );
                    if !labels_rect.contains(pos) {
                        return None;
                    }
                    let r_idx = (((pos.y - grid_rect.top()) / row_height).floor() as usize)
                        .min(row_entries.len().saturating_sub(1));
                    row_entries
                        .get(r_idx)
                        .and_then(|(_, c_idx, _)| c_idx.map(|c| (r_idx, c)))
                };

                let (primary_pressed, primary_down, primary_released, pointer_pos) =
                    ui.ctx().input(|i| {
                        let pos = i
                            .pointer
                            .latest_pos()
                            .or_else(|| i.pointer.hover_pos())
                            .or_else(|| i.pointer.interact_pos());
                        (
                            i.pointer.primary_pressed(),
                            i.pointer.primary_down(),
                            i.pointer.primary_released(),
                            pos,
                        )
                    });

                if let Some(hover_pos) = pointer_pos {
                    if self.drag_drum_row.is_some() {
                        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                    } else if hit_edge(hover_pos).is_some() || self.drag_resize.is_some() {
                        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
                    } else if hit_drum_row_label(hover_pos).is_some() {
                        ui.ctx().set_cursor_icon(CursorIcon::Grab);
                    }
                }

                if primary_pressed
                    && self.drag_resize.is_none()
                    && self.drag_drum_row.is_none()
                {
                    if let Some(press_pos) = pointer_pos {
                        if ui.clip_rect().contains(press_pos) {
                            if let Some((_r_idx, c_idx)) = hit_drum_row_label(press_pos) {
                                self.grid_context_target = GridContextTarget::None;
                                self.drag_drum_row = Some(DragDrumRowState {
                                    track_idx,
                                    from_channel_idx: c_idx,
                                    target_channel_idx: c_idx,
                                });
                            } else if grid_rect.contains(press_pos) {
                                if let Some((n_idx, edge)) = hit_edge(press_pos) {
                                    if let Some(note) =
                                        self.session.tracks[track_idx].notes.get(n_idx)
                                    {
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
                                }
                            }
                        }
                    }
                }

                if let Some(mut row_drag) = self.drag_drum_row {
                    if row_drag.track_idx == track_idx
                        && primary_down
                        && !primary_released
                        && !row_entries.is_empty()
                    {
                        if let Some(cur_pos) = pointer_pos {
                            let clamped_y =
                                cur_pos.y.clamp(grid_rect.top(), grid_rect.bottom() - 0.01);
                            let hover_r_idx = (((clamped_y - grid_rect.top()) / row_height)
                                .floor() as usize)
                                .min(row_entries.len() - 1);
                            if let Some((_, Some(target_c), _)) = row_entries.get(hover_r_idx) {
                                row_drag.target_channel_idx = *target_c;
                            }
                        }
                        self.drag_drum_row = Some(row_drag);
                    } else {
                        if row_drag.track_idx == track_idx
                            && row_drag.from_channel_idx != row_drag.target_channel_idx
                        {
                            pending_drum_move = Some((
                                row_drag.track_idx,
                                row_drag.from_channel_idx,
                                row_drag.target_channel_idx,
                            ));
                        }
                        self.drag_drum_row = None;
                        just_finished_row_drag = true;
                    }
                }

                if (primary_released || response.drag_stopped()) && self.drag_drum_row.is_some() {
                    if let Some(row_drag) = self.drag_drum_row.take() {
                        if row_drag.track_idx == track_idx
                            && row_drag.from_channel_idx != row_drag.target_channel_idx
                        {
                            pending_drum_move = Some((
                                row_drag.track_idx,
                                row_drag.from_channel_idx,
                                row_drag.target_channel_idx,
                            ));
                        }
                        just_finished_row_drag = true;
                    }
                }

                if let Some(drag) = self.drag_resize {
                    if drag.track_idx == track_idx && primary_down && !primary_released {
                        if let Some(cur_pos) = pointer_pos {
                            let track_notes = &self.session.tracks[track_idx].notes;
                            let target_pitch = track_notes.get(drag.note_idx).map(|n| n.pitch);

                            if let Some(pitch) = target_pitch {
                                let next_note_start = track_notes
                                    .iter()
                                    .enumerate()
                                    .filter(|&(idx, n)| {
                                        idx != drag.note_idx
                                            && n.pitch == pitch
                                            && n.start_beat >= drag.fixed_start_beat - 1e-9
                                    })
                                    .map(|(_, n)| n.start_beat)
                                    .fold(f64::INFINITY, f64::min);

                                let prev_note_end = track_notes
                                    .iter()
                                    .enumerate()
                                    .filter(|&(idx, n)| {
                                        idx != drag.note_idx
                                            && n.pitch == pitch
                                            && (n.start_beat + n.duration)
                                                <= drag.fixed_end_beat + 1e-9
                                    })
                                    .map(|(_, n)| n.start_beat + n.duration)
                                    .fold(0.0_f64, f64::max);

                                if let Some(note) =
                                    self.session.tracks[track_idx].notes.get_mut(drag.note_idx)
                                {
                                    let raw_beat = (((cur_pos.x - grid_rect.left()) as f64)
                                        / beat_width as f64)
                                        .max(0.0);
                                    match drag.edge {
                                        ResizeEdge::Right => {
                                            let min_dur =
                                                if snap_enabled { step_beats } else { 0.05 };
                                            let max_dur_from_neighbor = if next_note_start.is_finite()
                                            {
                                                (next_note_start - drag.fixed_start_beat).max(0.05)
                                            } else {
                                                f64::INFINITY
                                            };
                                            let allowed_max_dur =
                                                max_dur_from_neighbor.max(min_dur);
                                            let raw_dur = (raw_beat - drag.fixed_start_beat)
                                                .clamp(min_dur, allowed_max_dur);
                                            note.start_beat = drag.fixed_start_beat;
                                            let snapped_dur = if snap_enabled {
                                                ((raw_dur / step_beats).round() * step_beats)
                                                    .clamp(min_dur, allowed_max_dur)
                                            } else {
                                                raw_dur
                                            };
                                            note.duration = snapped_dur.min(max_dur_from_neighbor);
                                        }
                                        ResizeEdge::Left => {
                                            let min_gap =
                                                if snap_enabled { step_beats } else { 0.05 };
                                            let min_start = prev_note_end
                                                .min((drag.fixed_end_beat - 0.05).max(0.0));
                                            let max_start =
                                                (drag.fixed_end_beat - min_gap).max(min_start);
                                            let clamped_start = if snap_enabled {
                                                ((raw_beat / step_beats).round() * step_beats)
                                                    .clamp(min_start, max_start)
                                            } else {
                                                raw_beat.clamp(min_start, max_start)
                                            };
                                            note.start_beat = clamped_start;
                                            note.duration =
                                                (drag.fixed_end_beat - clamped_start).max(0.05);
                                        }
                                    }
                                }
                            }
                        }
                    } else {
                        self.drag_resize = None;
                        just_finished_resize = true;
                    }
                }

                if (primary_released || response.drag_stopped()) && self.drag_resize.is_some() {
                    self.drag_resize = None;
                    just_finished_resize = true;
                }

                let is_header_drag = response.dragged()
                    && self.drag_resize.is_none()
                    && self.drag_drum_row.is_none()
                    && response
                        .hover_pos()
                        .or_else(|| response.interact_pointer_pos())
                        .is_some_and(|pos| {
                            pos.y >= outer_rect.top() && pos.y <= outer_rect.top() + header_h
                        });

                if is_header_drag {
                    if let Some(pos) =
                        response.hover_pos().or_else(|| response.interact_pointer_pos())
                    {
                        let beat = (((pos.x - grid_rect.left()) as f64) / beat_width as f64)
                            .max(0.0);
                        scrubbed_beat = Some(beat);
                    }
                }

                if response.secondary_clicked() {
                    if let Some(pos) = response.interact_pointer_pos() {
                        let mut found_m = None;
                        for &(m_idx, start_b, end_b, _) in &measures {
                            let x0 = grid_rect.left() + (start_b as f32) * beat_width;
                            let x1 = grid_rect.left() + (end_b as f32) * beat_width;
                            if pos.x >= x0 && pos.x <= x1 {
                                found_m = Some(m_idx);
                                break;
                            }
                        }

                        if pos.y >= outer_rect.top() && pos.y <= outer_rect.top() + header_h {
                            self.selected_note = None;
                            self.grid_context_target = match found_m {
                                Some(m_idx) => {
                                    self.session.selected_measure = m_idx;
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
                                let r_idx =
                                    ((pos.y - grid_rect.top()) / row_height).floor() as usize;
                                if let Some((_, Some(c_idx), _)) = row_entries.get(r_idx) {
                                    self.grid_context_target = GridContextTarget::DrumChannel {
                                        track_idx,
                                        channel_idx: *c_idx,
                                    };
                                } else if let Some(m_idx) = found_m {
                                    self.session.selected_measure = m_idx;
                                    self.grid_context_target =
                                        GridContextTarget::Measure { measure_idx: m_idx };
                                } else {
                                    self.grid_context_target = GridContextTarget::None;
                                }
                            } else if let Some(m_idx) = found_m {
                                self.session.selected_measure = m_idx;
                                self.grid_context_target =
                                    GridContextTarget::Measure { measure_idx: m_idx };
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
                            .session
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
                        let ch_count = self
                            .session
                            .tracks
                            .get(t_idx)
                            .map(|t| t.drum_channels.len())
                            .unwrap_or(0);
                        if c_idx > 0 && ui.button("Move Up").clicked() {
                            pending_drum_move = Some((t_idx, c_idx, c_idx - 1));
                            self.grid_context_target = GridContextTarget::DrumChannel {
                                track_idx: t_idx,
                                channel_idx: c_idx - 1,
                            };
                            ui.close_menu();
                        }
                        if c_idx + 1 < ch_count && ui.button("Move Down").clicked() {
                            pending_drum_move = Some((t_idx, c_idx, c_idx + 1));
                            self.grid_context_target = GridContextTarget::DrumChannel {
                                track_idx: t_idx,
                                channel_idx: c_idx + 1,
                            };
                            ui.close_menu();
                        }
                        if c_idx > 0 || c_idx + 1 < ch_count {
                            ui.separator();
                        }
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
                        if self.session.measure_sigs.len() > 1
                            && ui.button("Delete Measure").clicked()
                        {
                            pending_measure_action = Some((measure_idx, 0));
                            ui.close_menu();
                        }
                    }
                    GridContextTarget::None => {
                        let m_idx = self
                            .session
                            .selected_measure
                            .min(self.session.measure_sigs.len().saturating_sub(1));
                        ui.label(format!("Measure {}", m_idx + 1));
                        if ui.button("Insert Measure Left").clicked() {
                            pending_measure_action = Some((m_idx, -1));
                            ui.close_menu();
                        }
                        if ui.button("Insert Measure Right").clicked() {
                            pending_measure_action = Some((m_idx, 1));
                            ui.close_menu();
                        }
                        if self.session.measure_sigs.len() > 1
                            && ui.button("Delete Measure").clicked()
                        {
                            pending_measure_action = Some((m_idx, 0));
                            ui.close_menu();
                        }
                    }
                });

                if response.clicked()
                    && self.drag_resize.is_none()
                    && self.drag_drum_row.is_none()
                    && !just_finished_resize
                    && !just_finished_row_drag
                    && scrubbed_beat.is_none()
                {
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
                                if let Some(note) =
                                    self.session.tracks[track_idx].notes.get(n_idx).cloned()
                                {
                                    self.session.audition_note_event(track_idx, &note, bpm);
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
                                        let existing_at_start = self.session.tracks[track_idx]
                                            .notes
                                            .iter()
                                            .enumerate()
                                            .find(|(_, n)| {
                                                n.pitch == pitch
                                                    && start_beat >= n.start_beat - 1e-9
                                                    && start_beat
                                                        < (n.start_beat + n.duration) - 1e-9
                                            });

                                        if let Some((existing_idx, _)) = existing_at_start {
                                            self.selected_note = Some((track_idx, existing_idx));
                                            if let Some(note) = self.session.tracks[track_idx]
                                                .notes
                                                .get(existing_idx)
                                                .cloned()
                                            {
                                                self.session.audition_note_event(
                                                    track_idx, &note, bpm,
                                                );
                                            }
                                        } else {
                                            let next_start = self.session.tracks[track_idx]
                                                .notes
                                                .iter()
                                                .filter(|n| {
                                                    n.pitch == pitch && n.start_beat > start_beat + 1e-9
                                                })
                                                .map(|n| n.start_beat)
                                                .fold(f64::INFINITY, f64::min);

                                            let max_dur = if next_start.is_finite() {
                                                (next_start - start_beat).max(0.05)
                                            } else {
                                                new_note_beats.max(0.05)
                                            };
                                            let clamped_dur = new_note_beats.min(max_dur);

                                            let placed_idx = add_unique_note(
                                                &mut self.session.tracks[track_idx].notes,
                                                NoteEvent::new(
                                                    pitch,
                                                    start_beat,
                                                    clamped_dur,
                                                    new_note_vel,
                                                ),
                                            );
                                            self.selected_note = Some((track_idx, placed_idx));
                                            let dk = self.session.drum_kind_for_pitch(track_idx, pitch);
                                            self.trigger_live_note_on(voice, dk, pitch);
                                        }
                                    }
                                }
                            }
                        } else {
                            self.selected_note = None;
                        }
                    }
                }

                let painter = ui.painter();

                for (r_idx, (_pitch, c_idx, row_label)) in row_entries.iter().enumerate() {
                    let y0 = grid_rect.top() + r_idx as f32 * row_height;
                    let label_rect = Rect::from_min_size(
                        Pos2::new(outer_rect.left(), y0),
                        Vec2::new(label_width, row_height),
                    );

                    let is_dragged_row = self.drag_drum_row.is_some_and(|d| {
                        d.track_idx == track_idx && Some(d.from_channel_idx) == *c_idx
                    });
                    let label_bg = if is_dragged_row {
                        Color32::from_rgb(55, 85, 130)
                    } else {
                        Color32::from_gray(35)
                    };
                    painter.rect_filled(label_rect, 0.0, label_bg);
                    painter.rect_stroke(
                        label_rect,
                        0.0,
                        Stroke::new(0.5_f32, Color32::from_gray(65)),
                    );
                    let display_label = if is_drum {
                        format!(":: {row_label}")
                    } else {
                        row_label.clone()
                    };
                    painter.text(
                        label_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        display_label,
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

                if let Some(row_drag) = self.drag_drum_row {
                    if row_drag.track_idx == track_idx {
                        if let Some(target_r_idx) = row_entries
                            .iter()
                            .position(|(_, c_idx, _)| *c_idx == Some(row_drag.target_channel_idx))
                        {
                            let drop_y = grid_rect.top() + target_r_idx as f32 * row_height;
                            painter.line_segment(
                                [
                                    Pos2::new(outer_rect.left(), drop_y),
                                    Pos2::new(grid_rect.right(), drop_y),
                                ],
                                Stroke::new(2.0_f32, Color32::from_rgb(110, 215, 175)),
                            );
                        }
                    }
                }

                for (m_idx, start_b, end_b, ts) in &measures {
                    let x0 = grid_rect.left() + (*start_b as f32) * beat_width;
                    let x1 = grid_rect.left() + (*end_b as f32) * beat_width;
                    let m_w = (x1 - x0).max(0.0);

                    let m_rect = Rect::from_min_max(
                        Pos2::new(x0, outer_rect.top()),
                        Pos2::new(x1, outer_rect.top() + header_h),
                    );
                    let bg = if *m_idx == self.session.selected_measure {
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

                    let beats_in_m = ts.numerator.max(1) as f32;
                    let sub_per_beat = step_divisions.max(1) as f32;
                    let total_m_steps = (beats_in_m * sub_per_beat).round().max(1.0) as usize;
                    let step_px = m_w / total_m_steps as f32;

                    for step_i in 0..total_m_steps {
                        let lx = x0 + (step_i as f32) * step_px;
                        let is_beat_line = (step_i % (step_divisions.max(1))) == 0;
                        let stroke = if is_beat_line {
                            Stroke::new(1.0_f32, Color32::from_gray(90))
                        } else {
                            Stroke::new(0.5_f32, Color32::from_gray(48))
                        };
                        painter.line_segment(
                            [Pos2::new(lx, grid_rect.top()), Pos2::new(lx, grid_rect.bottom())],
                            stroke,
                        );
                    }

                    painter.line_segment(
                        [Pos2::new(x0, grid_rect.top()), Pos2::new(x0, grid_rect.bottom())],
                        Stroke::new(2.0_f32, Color32::from_rgb(130, 175, 240)),
                    );
                }

                let end_all_x = grid_rect.left() + (total_beats as f32) * beat_width;
                painter.line_segment(
                    [
                        Pos2::new(end_all_x, grid_rect.top()),
                        Pos2::new(end_all_x, grid_rect.bottom()),
                    ],
                    Stroke::new(2.0_f32, Color32::from_rgb(130, 175, 240)),
                );

                for (n_idx, note) in self.session.tracks[track_idx].notes.iter().enumerate() {
                    if let Some(r_idx) = note_row_idx(note) {
                        let x0 = grid_rect.left() + (note.start_beat as f32) * beat_width;
                        let w = (((note.duration as f32) * beat_width) - 2.0).max(12.0);
                        let y0 = grid_rect.top() + r_idx as f32 * row_height + 2.0;
                        let n_rect = Rect::from_min_size(
                            Pos2::new(x0, y0),
                            Vec2::new(w, (row_height - 4.0).max(10.0)),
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

                let ph_x = grid_rect.left() + (self.session.transport.playhead_beat as f32) * beat_width;
                painter.line_segment(
                    [Pos2::new(ph_x, outer_rect.top()), Pos2::new(ph_x, grid_rect.bottom())],
                    Stroke::new(2.0_f32, Color32::from_rgb(240, 100, 90)),
                );
            });

        let _ = scroll_resp;

        if zoom_delta_y.abs() > 0.01 {
            let factor = (zoom_delta_y * 0.002).exp();
            self.grid_h_zoom = (self.grid_h_zoom * factor).clamp(0.45, 3.5);
        }

        if let Some((t_idx, from_c, to_c)) = pending_drum_move {
            self.move_drum_channel(t_idx, from_c, to_c);
        }

        if let Some(beat) = scrubbed_beat {
            self.session.scrub_playhead_to(beat);
        } else if let Some(m_idx) = clicked_measure {
            self.session.selected_measure = m_idx;
            if let Some((_, m_start, _, _)) = measures.get(m_idx) {
                self.session.scrub_playhead_to(*m_start);
            }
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