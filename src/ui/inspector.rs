use eframe::egui::{self, Color32, Pos2, Rect, Sense, Shape, Stroke, Vec2};

use crate::music::{note_name, DrumChannel, DrumPadKind, NoteEvent, VoiceKind};

use super::{CurveHandle, MusicWorkshopApp};

fn is_accidental(pitch: u8) -> bool {
    matches!(pitch % 12, 1 | 3 | 6 | 8 | 10)
}

fn keyboard_shortcut_for_pitch(pitch: u8) -> Option<&'static str> {
    match pitch {
        60 => Some("A"),
        61 => Some("W"),
        62 => Some("S"),
        63 => Some("E"),
        64 => Some("D"),
        65 => Some("F"),
        66 => Some("T"),
        67 => Some("G"),
        68 => Some("Y"),
        69 => Some("H"),
        70 => Some("U"),
        71 => Some("J"),
        72 => Some("K"),
        _ => None,
    }
}

fn point_in_polygon(pt: Pos2, poly: &[Pos2]) -> bool {
    if poly.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let xi = poly[i].x;
        let yi = poly[i].y;
        let xj = poly[j].x;
        let yj = poly[j].y;

        let intersect = ((yi > pt.y) != (yj > pt.y))
            && (pt.x < (xj - xi) * (pt.y - yi) / ((yj - yi).abs().max(1e-5)) + xi);
        if intersect {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn paint_drum_pad_shape(
    painter: &egui::Painter,
    rect: Rect,
    kind: DrumPadKind,
    fill: Color32,
    stroke: Stroke,
) {
    let c = rect.center();
    let half_w = rect.width() * 0.5;
    let half_h = rect.height() * 0.5;
    let r = half_w.min(half_h);

    match kind {
        DrumPadKind::Kick => {
            painter.circle_filled(c, r, fill);
            painter.circle_stroke(c, r, stroke);
            painter.circle_stroke(c, r * 0.72, Stroke::new(1.0_f32, Color32::from_white_alpha(45)));
        }
        DrumPadKind::Snare => {
            let pts = vec![
                Pos2::new(c.x, rect.top()),
                Pos2::new(rect.right(), c.y),
                Pos2::new(c.x, rect.bottom()),
                Pos2::new(rect.left(), c.y),
            ];
            painter.add(Shape::convex_polygon(pts, fill, stroke));
        }
        DrumPadKind::HiHat => {
            let pts = vec![
                Pos2::new(rect.left() + half_w * 0.14, rect.top()),
                Pos2::new(rect.right() - half_w * 0.14, rect.top()),
                Pos2::new(c.x, rect.bottom()),
            ];
            painter.add(Shape::convex_polygon(pts, fill, stroke));
        }
        _ => {
            // Chamfered / rounded pad for any additional DrumPadKind variants
            let dx = rect.width() * 0.2;
            let dy = rect.height() * 0.2;
            let pts = vec![
                Pos2::new(rect.left() + dx, rect.top()),
                Pos2::new(rect.right() - dx, rect.top()),
                Pos2::new(rect.right(), rect.top() + dy),
                Pos2::new(rect.right(), rect.bottom() - dy),
                Pos2::new(rect.right() - dx, rect.bottom()),
                Pos2::new(rect.left() + dx, rect.bottom()),
                Pos2::new(rect.left(), rect.bottom() - dy),
                Pos2::new(rect.left(), rect.top() + dy),
            ];
            painter.add(Shape::convex_polygon(pts, fill, stroke));
        }
    }
}

fn drum_base_color(kind: DrumPadKind) -> Color32 {
    match kind {
        DrumPadKind::Kick => Color32::from_rgb(155, 65, 65),
        DrumPadKind::Snare => Color32::from_rgb(175, 115, 50),
        DrumPadKind::HiHat => Color32::from_rgb(65, 130, 165),
        _ => Color32::from_rgb(110, 95, 155),
    }
}

impl MusicWorkshopApp {
    pub(super) fn draw_drum_channel_context_menu(
        &mut self,
        ui: &mut egui::Ui,
        track_idx: usize,
        channel_idx: Option<usize>,
    ) {
        let Some(track) = self.tracks.get_mut(track_idx) else {
            return;
        };
        if !track.voice.is_drum() {
            return;
        }

        if let Some(c_idx) = channel_idx {
            if let Some(ch) = track.drum_channels.get_mut(c_idx) {
                ui.label(format!("Channel {}: {}", c_idx + 1, ch.name));
                ui.horizontal(|ui| {
                    ui.label("Type:");
                    egui::ComboBox::from_id_salt(format!("ctx_drum_kind_{track_idx}_{c_idx}"))
                        .selected_text(ch.kind.label())
                        .show_ui(ui, |ui| {
                            for k in DrumPadKind::ALL {
                                if ui.selectable_value(&mut ch.kind, k, k.label()).changed() {
                                    ch.name = format!("{} ({})", k.label(), note_name(ch.pitch));
                                }
                            }
                        });
                });
                ui.horizontal(|ui| {
                    ui.label("Pitch:");
                    if ui
                        .add(egui::DragValue::new(&mut ch.pitch).range(0..=127))
                        .changed()
                    {
                        ch.name = format!("{} ({})", ch.kind.label(), note_name(ch.pitch));
                    }
                    ui.label(note_name(ch.pitch));
                });

                if track.drum_channels.len() > 1 && ui.button("Remove Channel").clicked() {
                    track.drum_channels.remove(c_idx);
                    ui.close_menu();
                }
                ui.separator();
            }
        }

        ui.label("Add Drum Channel:");
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt(format!("ctx_add_drum_kind_{track_idx}"))
                .selected_text(self.new_drum_kind.label())
                .show_ui(ui, |ui| {
                    for k in DrumPadKind::ALL {
                        ui.selectable_value(&mut self.new_drum_kind, k, k.label());
                    }
                });
            ui.add(egui::DragValue::new(&mut self.new_drum_pitch).range(0..=127));
            ui.label(note_name(self.new_drum_pitch));
        });

        if ui.button("+ Add Channel").clicked() {
            let next_num = track.drum_channels.len() + 1;
            let label = format!(
                "{} #{} ({})",
                self.new_drum_kind.label(),
                next_num,
                note_name(self.new_drum_pitch)
            );
            track.drum_channels.push(DrumChannel::new(
                label,
                self.new_drum_kind,
                self.new_drum_pitch,
            ));
            ui.close_menu();
        }
    }

    pub(super) fn draw_fade_curve_graph(&mut self, ui: &mut egui::Ui, t_idx: usize, n_idx: usize) {
        let Some(note) = self.tracks.get(t_idx).and_then(|t| t.notes.get(n_idx)) else {
            return;
        };

        let mut fade_in = note.fade_in;
        let mut fade_out = note.fade_out;
        let fade_curve = note.fade_curve;

        let pane_w = ui.available_width().max(90.0);
        let graph_h = ui.available_height().clamp(40.0, 62.0);
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(pane_w, graph_h), Sense::click_and_drag());

        let in_handle_pos = Pos2::new(
            rect.left() + (fade_in * 2.0).clamp(0.0, 1.0) * rect.width(),
            rect.top() + rect.height() * 0.25,
        );
        let out_handle_pos = Pos2::new(
            rect.right() - (fade_out * 2.0).clamp(0.0, 1.0) * rect.width(),
            rect.top() + rect.height() * 0.25,
        );

        if resp.drag_started() {
            if let Some(pos) = resp.interact_pointer_pos() {
                if pos.distance(in_handle_pos) <= 12.0 {
                    self.drag_curve_handle = Some(CurveHandle::FadeIn);
                } else if pos.distance(out_handle_pos) <= 12.0 {
                    self.drag_curve_handle = Some(CurveHandle::FadeOut);
                } else if rect.contains(pos) {
                    let rel_x = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
                    if rel_x < 0.5 {
                        self.drag_curve_handle = Some(CurveHandle::FadeIn);
                    } else {
                        self.drag_curve_handle = Some(CurveHandle::FadeOut);
                    }
                }
            }
        }

        if resp.dragged() {
            if let Some(pos) = resp.hover_pos().or_else(|| resp.interact_pointer_pos()) {
                match self.drag_curve_handle {
                    Some(CurveHandle::FadeIn) => {
                        let frac = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 0.5);
                        fade_in = frac * 0.9;
                    }
                    Some(CurveHandle::FadeOut) => {
                        let frac = ((rect.right() - pos.x) / rect.width()).clamp(0.0, 0.5);
                        fade_out = frac * 0.9;
                    }
                    None => {}
                }
            }
        }

        if resp.drag_stopped() {
            self.drag_curve_handle = None;
        }

        let painter = ui.painter();
        painter.rect_filled(rect, 4.0, Color32::from_gray(24));
        painter.rect_stroke(rect, 4.0, Stroke::new(1.0_f32, Color32::from_gray(75)));

        let preview_note = NoteEvent {
            pitch: note.pitch,
            start_beat: note.start_beat,
            duration: note.duration,
            velocity: note.velocity,
            fade_in,
            fade_out,
            fade_curve,
        };

        let samples = 48;
        let mut points = Vec::with_capacity(samples + 1);
        for s in 0..=samples {
            let t = s as f32 / samples as f32;
            let amp = preview_note.envelope_at(t).clamp(0.0, 1.0);
            let x = rect.left() + t * rect.width();
            let y = rect.bottom() - 6.0 - amp * (rect.height() - 12.0);
            points.push(Pos2::new(x, y));
        }

        for pair in points.windows(2) {
            painter.line_segment(
                [pair[0], pair[1]],
                Stroke::new(2.0_f32, Color32::from_rgb(95, 205, 155)),
            );
        }

        let handle_in_x = rect.left() + (fade_in / 0.45).clamp(0.0, 1.0) * (rect.width() * 0.5);
        let handle_out_x = rect.right() - (fade_out / 0.45).clamp(0.0, 1.0) * (rect.width() * 0.5);
        painter.circle_filled(
            Pos2::new(handle_in_x, rect.top() + 9.0),
            4.5,
            Color32::from_rgb(130, 185, 250),
        );
        painter.circle_filled(
            Pos2::new(handle_out_x, rect.top() + 9.0),
            4.5,
            Color32::from_rgb(245, 165, 95),
        );

        let mut fade_curve_mut = fade_curve;
        ui.horizontal_wrapped(|ui| {
            ui.label("In:");
            ui.add(
                egui::Slider::new(&mut fade_in, 0.0..=0.45)
                    .show_value(false)
                    .custom_formatter(|_, _| String::new()),
            );
            ui.label("Out:");
            ui.add(
                egui::Slider::new(&mut fade_out, 0.0..=0.45)
                    .show_value(false)
                    .custom_formatter(|_, _| String::new()),
            );
            ui.label("Curve:");
            ui.add(egui::DragValue::new(&mut fade_curve_mut).range(0.3..=2.5).speed(0.05));
        });

        if let Some(target) = self
            .tracks
            .get_mut(t_idx)
            .and_then(|t| t.notes.get_mut(n_idx))
        {
            target.fade_in = fade_in;
            target.fade_out = fade_out;
            target.fade_curve = fade_curve_mut;
        }
    }

    fn draw_shaped_piano_keyboard(
        &mut self,
        ui: &mut egui::Ui,
        voice: VoiceKind,
        pitches: &[u8],
    ) {
        let avail = ui.available_size();
        let kb_w = avail.x.max(90.0);
        let kb_h = avail.y.max(34.0);

        let (rect, resp) = ui.allocate_exact_size(Vec2::new(kb_w, kb_h), Sense::click_and_drag());

        let white_pitches: Vec<u8> = pitches
            .iter()
            .copied()
            .filter(|p| !is_accidental(*p))
            .collect();
        let white_count = white_pitches.len().max(1);
        let white_w = kb_w / white_count as f32;
        let split_y = rect.top() + kb_h * 0.62;
        let black_w = (white_w * 0.58).max(8.0);
        let half_black = black_w * 0.5;

        let mut black_keys: Vec<(u8, Rect)> = Vec::new();
        let mut white_keys: Vec<(u8, Vec<Pos2>, Rect)> = Vec::new();

        for (w_idx, &pitch) in white_pitches.iter().enumerate() {
            let x0 = rect.left() + w_idx as f32 * white_w;
            let x1 = x0 + white_w;

            let has_left_black = if w_idx > 0 {
                let prev_w = white_pitches[w_idx - 1];
                let candidate = prev_w.saturating_add(1);
                pitches.contains(&candidate) && is_accidental(candidate)
            } else {
                false
            };

            let has_right_black = {
                let candidate = pitch.saturating_add(1);
                pitches.contains(&candidate) && is_accidental(candidate) && (w_idx + 1 < white_count)
            };

            let top_left = if has_left_black { x0 + half_black } else { x0 };
            let top_right = if has_right_black {
                x1 - half_black
            } else {
                x1
            };

            let mut poly = Vec::new();
            if has_left_black {
                poly.push(Pos2::new(top_left, rect.top()));
                poly.push(Pos2::new(top_left, split_y));
                poly.push(Pos2::new(x0, split_y));
            } else {
                poly.push(Pos2::new(x0, rect.top()));
            }

            poly.push(Pos2::new(x0, rect.bottom()));
            poly.push(Pos2::new(x1, rect.bottom()));

            if has_right_black {
                poly.push(Pos2::new(x1, split_y));
                poly.push(Pos2::new(top_right, split_y));
                poly.push(Pos2::new(top_right, rect.top()));
            } else {
                poly.push(Pos2::new(x1, rect.top()));
            }

            let label_rect = Rect::from_min_max(
                Pos2::new(
                    x0,
                    if has_left_black || has_right_black {
                        split_y
                    } else {
                        rect.top()
                    },
                ),
                Pos2::new(x1, rect.bottom()),
            );

            white_keys.push((pitch, poly, label_rect));

            if has_right_black {
                let sharp_pitch = pitch.saturating_add(1);
                let b_rect = Rect::from_min_max(
                    Pos2::new(x1 - half_black, rect.top()),
                    Pos2::new(x1 + half_black, split_y),
                );
                black_keys.push((sharp_pitch, b_rect));
            }
        }

        let hit_pitch = |pos: Pos2| -> Option<u8> {
            for &(p, b_rect) in &black_keys {
                if b_rect.contains(pos) {
                    return Some(p);
                }
            }
            for (p, poly, _) in &white_keys {
                if point_in_polygon(pos, poly) {
                    return Some(*p);
                }
            }
            None
        };

        if resp.clicked() || resp.drag_started() {
            if let Some(pos) = resp.interact_pointer_pos() {
                if let Some(pitch) = hit_pitch(pos) {
                    self.trigger_live_note_on(voice, DrumPadKind::Kick, pitch);
                }
            }
        }
        if resp.drag_stopped() {
            if let Some(pos) = resp.interact_pointer_pos() {
                if let Some(pitch) = hit_pitch(pos) {
                    self.trigger_live_note_off(voice, pitch);
                }
            }
        }

        let painter = ui.painter();

        for (pitch, poly, label_rect) in &white_keys {
            painter.add(Shape::convex_polygon(
                poly.clone(),
                Color32::from_gray(238),
                Stroke::new(1.0_f32, Color32::from_gray(45)),
            ));
            let text = if let Some(k) = keyboard_shortcut_for_pitch(*pitch) {
                format!("{}\n[{k}]", note_name(*pitch))
            } else {
                note_name(*pitch)
            };
            painter.text(
                Pos2::new(label_rect.center().x, rect.bottom() - 14.0),
                egui::Align2::CENTER_CENTER,
                text,
                egui::FontId::proportional(10.0),
                Color32::from_gray(25),
            );
        }

        for (pitch, b_rect) in &black_keys {
            painter.rect_filled(*b_rect, 2.0, Color32::from_gray(28));
            painter.rect_stroke(*b_rect, 2.0, Stroke::new(1.0_f32, Color32::BLACK));
            if b_rect.height() >= 22.0 {
                let text = if let Some(k) = keyboard_shortcut_for_pitch(*pitch) {
                    format!("{}\n[{k}]", note_name(*pitch))
                } else {
                    note_name(*pitch)
                };
                painter.text(
                    b_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    text,
                    egui::FontId::proportional(8.5),
                    Color32::from_gray(230),
                );
            }
        }
    }

    fn draw_shaped_drum_pads(&mut self, ui: &mut egui::Ui, track_idx: usize) {
        let channels_snapshot = self.tracks[track_idx].drum_channels.clone();
        let avail = ui.available_size();
        let pad_w = 88.0_f32;
        let pad_h = (avail.y - 24.0).clamp(48.0, 96.0);

        egui::ScrollArea::both()
            .id_salt(("drum_live_pads_scroll", track_idx))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (c_idx, ch) in channels_snapshot.iter().enumerate() {
                        ui.vertical(|ui| {
                            let (pad_rect, pad_resp) = ui.allocate_exact_size(
                                Vec2::new(pad_w, pad_h),
                                Sense::click_and_drag(),
                            );

                            let held_mouse = pad_resp.is_pointer_button_down_on()
                                || (pad_resp.hovered()
                                    && ui.ctx().input(|i| i.pointer.any_down()));
                            let held_key = self.held_computer_pitches.contains(&ch.pitch);
                            let active = held_mouse || held_key;

                            if pad_resp.clicked() || pad_resp.drag_started() {
                                self.trigger_live_note_on(VoiceKind::Drum, ch.kind, ch.pitch);
                            }
                            if pad_resp.drag_stopped() {
                                self.trigger_live_note_off(VoiceKind::Drum, ch.pitch);
                            }

                            pad_resp.context_menu(|ui| {
                                self.draw_drum_channel_context_menu(
                                    ui,
                                    track_idx,
                                    Some(c_idx),
                                );
                            });

                            let base = drum_base_color(ch.kind);
                            let fill = if active {
                                Color32::from_rgb(110, 220, 175)
                            } else if pad_resp.hovered() {
                                base.linear_multiply(1.18)
                            } else {
                                base
                            };
                            let stroke = if active {
                                Stroke::new(2.0_f32, Color32::from_rgb(250, 230, 120))
                            } else {
                                Stroke::new(1.2_f32, Color32::from_gray(35))
                            };

                            let shape_rect = pad_rect.shrink2(Vec2::new(6.0, 4.0));
                            paint_drum_pad_shape(
                                ui.painter(),
                                shape_rect,
                                ch.kind,
                                fill,
                                stroke,
                            );

                            ui.painter().text(
                                pad_rect.center() - Vec2::new(0.0, 6.0),
                                egui::Align2::CENTER_CENTER,
                                ch.kind.label(),
                                egui::FontId::proportional(11.0),
                                Color32::WHITE,
                            );
                            ui.painter().text(
                                pad_rect.center() + Vec2::new(0.0, 8.0),
                                egui::Align2::CENTER_CENTER,
                                note_name(ch.pitch),
                                egui::FontId::proportional(9.5),
                                Color32::from_gray(240),
                            );

                            if let Some(m_ch) =
                                self.tracks[track_idx].drum_channels.get_mut(c_idx)
                            {
                                ui.horizontal(|ui| {
                                    ui.set_max_width(pad_w);
                                    if ui
                                        .add(
                                            egui::DragValue::new(&mut m_ch.pitch)
                                                .range(0..=127)
                                                .custom_formatter(|v, _| {
                                                    let p = v
                                                        .round()
                                                        .clamp(0.0, 127.0)
                                                        as u8;
                                                    format!("{} ({p})", note_name(p))
                                                })
                                                .custom_parser(|s| {
                                                    s.trim()
                                                        .parse::<u8>()
                                                        .ok()
                                                        .map(|p| p as f64)
                                                }),
                                        )
                                        .changed()
                                    {
                                        m_ch.name = format!(
                                            "{} ({})",
                                            m_ch.kind.label(),
                                            note_name(m_ch.pitch)
                                        );
                                    }
                                });
                            }
                        });
                    }
                });
            });
    }

    pub(super) fn draw_live_player(&mut self, ui: &mut egui::Ui) {
        let Some(track_idx) = (self.selected_track < self.tracks.len()).then_some(self.selected_track)
        else {
            return;
        };
        let voice = self.tracks[track_idx].voice;
        let track_name = self.tracks[track_idx].name.clone();

        let total_w = ui.available_width().max(180.0);
        let total_h = ui.available_height().max(44.0);
        let gap_w = 12.0;
        let half_w = ((total_w - gap_w) * 0.5).max(90.0);

        ui.horizontal(|ui| {
            // Left half: Live Player
            ui.allocate_ui_with_layout(
                Vec2::new(half_w, total_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_max_width(half_w);
                    ui.horizontal(|ui| {
                        ui.heading(format!("Live Player — {track_name}"));
                        if voice.is_drum() {
                            ui.small("Click pad • Right-click to edit/add");
                        }
                    });

                    if voice.is_drum() {
                        self.draw_shaped_drum_pads(ui, track_idx);
                    } else {
                        let pitches: Vec<u8> = (60..=72).collect();
                        self.draw_shaped_piano_keyboard(ui, voice, &pitches);
                    }
                },
            );

            ui.separator();

            // Right half: Note Inspector & Fade Curve
            ui.allocate_ui_with_layout(
                Vec2::new(half_w, total_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_max_width(half_w);

                    if let Some((t_idx, n_idx)) = self.selected_note {
                        if let Some(note) =
                            self.tracks.get(t_idx).and_then(|t| t.notes.get(n_idx))
                        {
                            let mut vel = note.velocity;
                            let mut dur = note.duration;
                            let note_label = format!("Note Inspector — {}", note_name(note.pitch));

                            ui.horizontal_wrapped(|ui| {
                                ui.heading(note_label);
                                if ui.small_button("Delete (Del)").clicked() {
                                    self.delete_selected_note();
                                    return;
                                }
                            });

                            ui.horizontal_wrapped(|ui| {
                                ui.label("Vel:");
                                ui.add(
                                    egui::Slider::new(&mut vel, 0.05..=1.0)
                                        .show_value(false),
                                );
                                ui.label("Len:");
                                ui.add(
                                    egui::DragValue::new(&mut dur)
                                        .range(0.05..=16.0)
                                        .speed(0.05),
                                );
                            });

                            if let Some(n_mut) = self
                                .tracks
                                .get_mut(t_idx)
                                .and_then(|t| t.notes.get_mut(n_idx))
                            {
                                n_mut.velocity = vel;
                                n_mut.duration = dur.max(0.05);
                            }

                            self.draw_fade_curve_graph(ui, t_idx, n_idx);
                        }
                    } else {
                        ui.heading("Note Inspector");
                        ui.label("Click a note on the grid to edit velocity and fade curve.");
                    }
                },
            );
        });
    }
}