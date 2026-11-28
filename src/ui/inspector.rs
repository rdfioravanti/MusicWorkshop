use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, Vec2};

use crate::music::{note_name, DrumChannel, DrumPadKind, NoteEvent, VoiceKind};

use super::{CurveHandle, MusicWorkshopApp};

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

        let graph_size = Vec2::new(200.0, 72.0);
        let (rect, resp) = ui.allocate_exact_size(graph_size, Sense::click_and_drag());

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
            Pos2::new(handle_in_x, rect.top() + 10.0),
            5.0,
            Color32::from_rgb(130, 185, 250),
        );
        painter.circle_filled(
            Pos2::new(handle_out_x, rect.top() + 10.0),
            5.0,
            Color32::from_rgb(245, 165, 95),
        );

        let mut fade_curve_mut = fade_curve;
        ui.vertical(|ui| {
            ui.label("Fade In / Out Curve");
            ui.horizontal(|ui| {
                ui.label("In:");
                ui.add(egui::Slider::new(&mut fade_in, 0.0..=0.45).show_value(false));
                ui.label("Out:");
                ui.add(egui::Slider::new(&mut fade_out, 0.0..=0.45).show_value(false));
            });
            ui.horizontal(|ui| {
                ui.label("Curve:");
                ui.add(egui::Slider::new(&mut fade_curve_mut, 0.3..=2.5));
            });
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

    pub(super) fn draw_live_player(&mut self, ui: &mut egui::Ui) {
        let Some(track_idx) = (self.selected_track < self.tracks.len()).then_some(self.selected_track)
        else {
            return;
        };
        let voice = self.tracks[track_idx].voice;
        let track_name = self.tracks[track_idx].name.clone();

        ui.horizontal_wrapped(|ui| {
            ui.vertical(|ui| {
                ui.heading(format!("Live Player — {track_name}"));

                if voice.is_drum() {
                    ui.label("Click pad to play • Right-click pad to add/remove channels");
                    ui.horizontal_wrapped(|ui| {
                        let channels_snapshot = self.tracks[track_idx].drum_channels.clone();

                        for (c_idx, ch) in channels_snapshot.iter().enumerate() {
                            ui.group(|ui| {
                                let pad_resp = ui.button(&ch.name);
                                if pad_resp.clicked() {
                                    self.trigger_live_note_on(
                                        VoiceKind::Drum,
                                        ch.kind,
                                        ch.pitch,
                                    );
                                }
                                pad_resp.context_menu(|ui| {
                                    self.draw_drum_channel_context_menu(ui, track_idx, Some(c_idx));
                                });

                                if let Some(m_ch) =
                                    self.tracks[track_idx].drum_channels.get_mut(c_idx)
                                {
                                    ui.horizontal(|ui| {
                                        ui.label("Pitch:");
                                        if ui
                                            .add(
                                                egui::DragValue::new(&mut m_ch.pitch)
                                                    .range(0..=127)
                                                    .custom_formatter(|v, _| {
                                                        let p = v.round().clamp(0.0, 127.0) as u8;
                                                        format!("{} ({p})", note_name(p))
                                                    })
                                                    .custom_parser(|s| {
                                                        s.trim().parse::<u8>().ok().map(|p| p as f64)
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
                } else {
                    ui.label("Click keys or use A-K (white) and W,E,T,Y,U (sharps):");
                    let key_w = 30.0;
                    let key_h = 68.0;
                    let pitches: Vec<u8> = (60..=72).collect();
                    let desired = Vec2::new(pitches.len() as f32 * key_w, key_h);
                    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click_and_drag());

                    if resp.clicked() || resp.drag_started() {
                        if let Some(pos) = resp.interact_pointer_pos() {
                            let idx = ((pos.x - rect.left()) / key_w).floor() as usize;
                            if let Some(&pitch) = pitches.get(idx) {
                                self.trigger_live_note_on(voice, DrumPadKind::Kick, pitch);
                            }
                        }
                    }
                    if resp.drag_stopped() {
                        if let Some(pos) = resp.interact_pointer_pos() {
                            let idx = ((pos.x - rect.left()) / key_w).floor() as usize;
                            if let Some(&pitch) = pitches.get(idx) {
                                self.trigger_live_note_off(voice, pitch);
                            }
                        }
                    }

                    let painter = ui.painter();
                    for (i, &pitch) in pitches.iter().enumerate() {
                        let x0 = rect.left() + i as f32 * key_w;
                        let k_rect = Rect::from_min_size(
                            Pos2::new(x0, rect.top()),
                            Vec2::new(key_w - 2.0, key_h),
                        );
                        let is_sharp = matches!(pitch % 12, 1 | 3 | 6 | 8 | 10);
                        let fill = if is_sharp {
                            Color32::from_gray(45)
                        } else {
                            Color32::from_gray(235)
                        };
                        let text_color = if is_sharp {
                            Color32::WHITE
                        } else {
                            Color32::BLACK
                        };
                        painter.rect_filled(k_rect, 4.0, fill);
                        painter.rect_stroke(k_rect, 4.0, Stroke::new(1.0_f32, Color32::BLACK));
                        painter.text(
                            k_rect.center_bottom() - Vec2::new(0.0, 11.0),
                            egui::Align2::CENTER_CENTER,
                            note_name(pitch),
                            egui::FontId::proportional(10.0),
                            text_color,
                        );
                    }
                }
            });

            ui.separator();

            if let Some((t_idx, n_idx)) = self.selected_note {
                if let Some(note) = self.tracks.get(t_idx).and_then(|t| t.notes.get(n_idx)) {
                    let mut vel = note.velocity;
                    let mut dur = note.duration;
                    let note_label = format!("Note Inspector — {}", note_name(note.pitch));

                    ui.vertical(|ui| {
                        ui.heading(note_label);
                        ui.horizontal(|ui| {
                            ui.label("Velocity:");
                            ui.add(egui::Slider::new(&mut vel, 0.05..=1.0));
                        });
                        ui.horizontal(|ui| {
                            ui.label("Length (beats):");
                            ui.add(
                                egui::DragValue::new(&mut dur)
                                    .range(0.05..=16.0)
                                    .speed(0.05),
                            );
                            if ui.button("Delete (Del)").clicked() {
                                self.delete_selected_note();
                                return;
                            }
                        });
                    });

                    if let Some(n_mut) = self
                        .tracks
                        .get_mut(t_idx)
                        .and_then(|t| t.notes.get_mut(n_idx))
                    {
                        n_mut.velocity = vel;
                        n_mut.duration = dur.max(0.05);
                    }

                    ui.separator();
                    self.draw_fade_curve_graph(ui, t_idx, n_idx);
                }
            } else {
                ui.label("Click a note on the grid to edit velocity and fade curve.");
            }
        });
    }
}