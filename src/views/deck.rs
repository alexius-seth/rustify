use crate::models::{PlaybackState, RepeatMode, Track};
use crate::ui::{self, PHOSPHOR_GREEN, SLATE_PANEL, SPOTIFY_EMERALD, WINAMP_CYAN};
use crate::{Action, RustifyApp, format_secs};
use eframe::egui::{self, Color32, RichText, Sense, Vec2};
use std::time::Duration;

impl RustifyApp {
    /// Bottom now-playing deck: track info | transport + scrubber | volume & TAG.
    pub(crate) fn render_deck(
        &mut self,
        ctx: &egui::Context,
        active_track: Option<&Track>,
        playback_state: PlaybackState,
        elapsed_secs: u64,
    ) {
        let total_secs = active_track.map(|t| t.duration_secs).unwrap_or(0);

        let bottom_resp = egui::TopBottomPanel::bottom("now_playing_bar")
            .exact_height(92.0)
            .frame(egui::Frame::new().fill(SLATE_PANEL).inner_margin(12.0))
            .show(ctx, |ui| {
                ui.columns(3, |cols| {
                    // Column 0 (Left): Album Art + Active Track Metadata
                    cols[0].horizontal(|ui| {
                        if let Some(tex) = &self.cover_texture {
                            let resp = ui.image((tex.id(), Vec2::new(62.0, 62.0)));
                            ui::paint_bevel(ui.painter(), resp.rect, false);
                        } else {
                            let (rect, _) = ui.allocate_exact_size(Vec2::new(62.0, 62.0), Sense::hover());
                            ui.painter().rect_filled(rect, 1.0_f32, Color32::BLACK);
                            ui::paint_bevel(ui.painter(), rect, true);
                            ui.painter().text(
                                rect.center(),
                                egui::Align2::CENTER_CENTER,
                                "DISC",
                                egui::FontId::monospace(12.0),
                                PHOSPHOR_GREEN,
                            );
                        }

                        ui.add_space(10.0);

                        ui.vertical(|ui| {
                            if let Some(track) = active_track {
                                ui.add(egui::Label::new(RichText::new(&track.title).strong().color(Color32::WHITE)).truncate());
                                ui.add(egui::Label::new(RichText::new(&track.artist).small().color(Color32::LIGHT_GRAY)).truncate());
                                let ext = track
                                    .path
                                    .extension()
                                    .and_then(|e| e.to_str())
                                    .unwrap_or("AUDIO")
                                    .to_uppercase();
                                let khz = track.sample_rate_hz.unwrap_or(44100) as f32 / 1000.0;
                                ui.label(
                                    RichText::new(format!("[{} · {:.1} kHz]", ext, khz))
                                        .monospace()
                                        .small()
                                        .color(WINAMP_CYAN),
                                );
                            } else {
                                ui.label(RichText::new("No Track Selected").strong().color(Color32::WHITE));
                                ui.label(RichText::new(&self.status_msg).small().color(Color32::GRAY));
                            }
                        });
                    });

                    // Column 1 (Center): Centered Transport Buttons + Emerald Progress Scrubber
                    cols[1].vertical_centered(|ui| {
                        let buttons_w = 40.0 + 36.0 + 42.0 + 36.0 + 36.0 + 62.0 + (5.0 * 4.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(buttons_w, 26.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;

                                if ui::hardware_button(ui, "SHF", Vec2::new(40.0, 26.0), self.shuffle, WINAMP_CYAN).clicked() {
                                    self.shuffle = !self.shuffle;
                                }

                                if ui::hardware_button(ui, "|<<", Vec2::new(36.0, 26.0), false, Color32::WHITE).clicked() {
                                    self.pending.push(Action::Previous);
                                }

                                let is_playing = playback_state == PlaybackState::Playing;
                                let play_label = if is_playing { "||" } else { ">" };
                                if ui::hardware_button(ui, play_label, Vec2::new(42.0, 26.0), is_playing, SPOTIFY_EMERALD).clicked() {
                                    self.pending.push(Action::TogglePlay);
                                }

                                if ui::hardware_button(ui, "[]", Vec2::new(36.0, 26.0), false, Color32::WHITE).clicked() {
                                    self.pending.push(Action::Stop);
                                }

                                if ui::hardware_button(ui, ">>|", Vec2::new(36.0, 26.0), false, Color32::WHITE).clicked() {
                                    self.pending.push(Action::Next);
                                }

                                let rpt_active = self.repeat_mode != RepeatMode::Off;
                                let rpt_accent = if self.repeat_mode == RepeatMode::One {
                                    PHOSPHOR_GREEN
                                } else {
                                    WINAMP_CYAN
                                };
                                if ui::hardware_button(ui, self.repeat_mode.label(), Vec2::new(62.0, 26.0), rpt_active, rpt_accent).clicked() {
                                    self.repeat_mode = self.repeat_mode.next();
                                }
                            },
                        );

                        ui.add_space(6.0);

                        let slider_w = (ui.available_width() - 92.0).clamp(180.0, 340.0);
                        let scrubber_total_w = slider_w + 84.0;
                        ui.allocate_ui_with_layout(
                            Vec2::new(scrubber_total_w, 18.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.label(RichText::new(format_secs(elapsed_secs)).monospace().small().color(Color32::LIGHT_GRAY));
                                let mut pos_f32 = elapsed_secs.min(total_secs) as f32;
                                let max_f32 = total_secs.max(1) as f32;
                                if ui::emerald_slider(ui, &mut pos_f32, max_f32, slider_w, Color32::from_rgb(200, 205, 220)) {
                                    self.pending.push(Action::Seek(Duration::from_secs(pos_f32 as u64)));
                                }
                                ui.label(RichText::new(format_secs(total_secs)).monospace().small().color(Color32::LIGHT_GRAY));
                            },
                        );
                    });

                    // Column 2 (Right): Volume Controls + TAG Drawer Toggle
                    cols[2].with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui::hardware_button(ui, "TAG", Vec2::new(52.0, 28.0), self.tag_drawer_open, PHOSPHOR_GREEN).clicked() {
                            self.tag_drawer_open = !self.tag_drawer_open;
                        }

                        ui.add_space(14.0);
                        if let Some(audio) = &mut self.audio {
                            let mut vol = audio.volume;
                            if ui::emerald_slider(ui, &mut vol, 1.0, 96.0, SPOTIFY_EMERALD) {
                                audio.set_volume(vol);
                                self.muted = vol == 0.0;
                            }
                            ui.add_space(6.0);
                            let vol_label = if self.muted || audio.volume == 0.0 { "MUTE" } else { "VOL" };
                            if ui::hardware_button(ui, vol_label, Vec2::new(42.0, 22.0), self.muted, Color32::from_rgb(255, 110, 110)).clicked() {
                                if self.muted {
                                    audio.set_volume(self.pre_mute_volume);
                                    self.muted = false;
                                } else {
                                    self.pre_mute_volume = audio.volume.max(0.2);
                                    audio.set_volume(0.0);
                                    self.muted = true;
                                }
                            }
                        }
                    });
                });
            });
        ui::paint_bevel(
            &ctx.layer_painter(egui::LayerId::background()),
            bottom_resp.response.rect,
            false,
        );
    }
}
