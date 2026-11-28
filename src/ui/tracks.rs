use eframe::egui;

use crate::music::{default_drum_channels, Track, VoiceKind};

use super::{GridContextTarget, MusicWorkshopApp};

impl MusicWorkshopApp {
    fn add_track_with_voice(&mut self, voice: VoiceKind) {
        let idx = self.tracks.len();
        self.tracks.push(Track {
            name: voice.label().into(),
            voice,
            drum_channels: if voice.is_drum() {
                default_drum_channels()
            } else {
                Vec::new()
            },
            muted: false,
            solo: false,
            notes: Vec::new(),
        });
        self.selected_track = idx;
        self.selected_note = None;
        self.grid_context_target = GridContextTarget::None;
        self.status_message = format!("Added {} track", voice.label());
    }

    fn request_delete_track(&mut self, idx: usize) {
        if idx >= self.tracks.len() {
            return;
        }
        if self.tracks[idx].notes.is_empty() {
            self.delete_track_now(idx);
        } else {
            self.pending_delete_track = Some(idx);
        }
    }

    fn delete_track_now(&mut self, idx: usize) {
        if idx >= self.tracks.len() {
            return;
        }
        let removed_name = self.tracks[idx].name.clone();
        self.tracks.remove(idx);
        self.active_scheduled_notes.clear();
        self.drag_resize = None;
        self.grid_context_target = GridContextTarget::None;
        self.pending_delete_track = None;

        if self.tracks.is_empty() {
            self.selected_track = 0;
            self.selected_note = None;
        } else {
            if self.selected_track >= self.tracks.len() {
                self.selected_track = self.tracks.len() - 1;
            }
            if let Some((t_idx, n_idx)) = self.selected_note {
                if t_idx == idx {
                    self.selected_note = None;
                } else if t_idx > idx {
                    self.selected_note = Some((t_idx - 1, n_idx));
                }
            }
        }
        self.status_message = format!("Deleted {removed_name}");
    }

    pub(super) fn draw_track_sidebar(&mut self, ui: &mut egui::Ui) {
        let mut delete_candidate: Option<usize> = None;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.heading("Tracks");
                ui.separator();

                let mut chosen_new_voice: Option<VoiceKind> = None;
                ui.menu_button("+ Add Track", |ui| {
                    for v in [VoiceKind::Piano, VoiceKind::Synth, VoiceKind::Drum] {
                        if ui.button(v.label()).clicked() {
                            chosen_new_voice = Some(v);
                            ui.close_menu();
                        }
                    }
                });
                if let Some(v) = chosen_new_voice {
                    self.add_track_with_voice(v);
                }

                ui.separator();

                for idx in 0..self.tracks.len() {
                    let is_selected = self.selected_track == idx;
                    egui::Frame::group(ui.style())
                        .inner_margin(egui::Margin::same(6.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                if ui
                                    .selectable_label(is_selected, &self.tracks[idx].name)
                                    .clicked()
                                {
                                    self.selected_track = idx;
                                    self.selected_note = None;
                                    self.grid_context_target = GridContextTarget::None;
                                }
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.small_button("X").clicked() {
                                            delete_candidate = Some(idx);
                                        }
                                    },
                                );
                            });

                            ui.horizontal_wrapped(|ui| {
                                ui.toggle_value(&mut self.tracks[idx].muted, "Mute");
                                ui.toggle_value(&mut self.tracks[idx].solo, "Solo");
                            });

                            egui::ComboBox::from_id_salt(format!("voice_{idx}"))
                                .selected_text(self.tracks[idx].voice.label())
                                .show_ui(ui, |ui| {
                                    for v in [VoiceKind::Piano, VoiceKind::Synth, VoiceKind::Drum] {
                                        if ui
                                            .selectable_value(
                                                &mut self.tracks[idx].voice,
                                                v,
                                                v.label(),
                                            )
                                            .changed()
                                        {
                                            self.tracks[idx].name = v.label().to_string();
                                            if v.is_drum()
                                                && self.tracks[idx].drum_channels.is_empty()
                                            {
                                                self.tracks[idx].drum_channels =
                                                    default_drum_channels();
                                            }
                                        }
                                    }
                                });
                        });
                }
            });

        if let Some(idx) = delete_candidate {
            self.request_delete_track(idx);
        }
    }

    pub(super) fn draw_delete_track_modal(&mut self, ctx: &egui::Context) {
        let Some(idx) = self.pending_delete_track else {
            return;
        };
        if idx >= self.tracks.len() {
            self.pending_delete_track = None;
            return;
        }

        let track_name = self.tracks[idx].name.clone();
        let note_count = self.tracks[idx].notes.len();
        let mut confirm_delete = false;
        let mut cancel_delete = false;

        egui::Window::new("Delete Track?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(format!(
                    "Are you sure you want to delete \"{track_name}\"? It has {note_count} placed note(s)."
                ));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Delete Track").clicked() {
                        confirm_delete = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel_delete = true;
                    }
                });
            });

        if confirm_delete {
            self.delete_track_now(idx);
        } else if cancel_delete {
            self.pending_delete_track = None;
        }
    }
}