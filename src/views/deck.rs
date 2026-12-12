use crate::models::{PlaybackState, RepeatMode, Track};
use crate::ui::{self, Icon, PHOSPHOR_GREEN, SLATE_PANEL, SP_8, SP_12, SPOTIFY_EMERALD, WINAMP_CYAN};
use crate::{Action, RustifyApp, format_secs};
use eframe::egui::{self, Color32, Rect, RichText, Sense, Vec2};
use std::time::Duration;

impl RustifyApp {
    /// Bottom now-playing deck: track info | transport + scrubber | volume & TAG.
    pub(crate) fn render_deck(
        &mut self,
        ctx: &egui::Context,
        playing: Option<&Track>,
        playback_state: PlaybackState,
        elapsed: Duration,
    ) {
        let total_secs = playing.map(|t| t.duration_secs).unwrap_or(0);
        let elapsed_secs = elapsed.as_secs();

        let bottom_resp = egui::TopBottomPanel::bottom("now_playing_bar")
            .exact_height(92.0)
            .frame(egui::Frame::new().fill(SLATE_PANEL).inner_margin(SP_12))
            .show(ctx, |ui| {
                // Ambient accent: the cover's color bleeding in from the left edge.
                if let Some(art) = &self.playing_art {
                    let full = ui.max_rect().expand(SP_12);
                    let glow = Rect::from_min_max(full.min, egui::pos2(full.left() + full.width() * 0.4, full.bottom()));
                    ui::paint_gradient(ui.painter(), glow, art.tint.gamma_multiply(0.22), Color32::TRANSPARENT, true);
                }

                ui.columns(3, |cols| {
                    // Left: album art + track metadata
                    cols[0].horizontal(|ui| {
                        if let Some(art) = &self.playing_art {
                            let resp = ui.image((art.tex.id(), Vec2::new(64.0, 64.0)));
                            ui::paint_bevel(ui.painter(), resp.rect, false);
                        } else {
                            let (rect, _) = ui.allocate_exact_size(Vec2::new(64.0, 64.0), Sense::hover());
                            ui.painter().rect_filled(rect, 1.0_f32, Color32::BLACK);
                            ui::paint_bevel(ui.painter(), rect, true);
                            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "DISC", egui::FontId::monospace(12.0), PHOSPHOR_GREEN);
                        }

                        ui.add_space(SP_12);

                        ui.vertical(|ui| {
                            ui.add_space(4.0);
                            if let Some(track) = playing {
                                ui.add(egui::Label::new(RichText::new(&track.title).size(14.0).strong().color(Color32::WHITE)).truncate());
                                ui.add(egui::Label::new(RichText::new(&track.artist).color(Color32::LIGHT_GRAY)).truncate());
                                let ext = track.path.extension().and_then(|e| e.to_str()).unwrap_or("AUDIO").to_uppercase();
                                let khz = track.sample_rate_hz.unwrap_or(44100) as f32 / 1000.0;
                                ui.label(RichText::new(format!("{ext} · {khz:.1} kHz")).monospace().size(10.5).color(WINAMP_CYAN));
                            } else {
                                ui.label(RichText::new("Nothing playing").size(14.0).strong().color(Color32::WHITE));
                                ui.label(RichText::new(&self.status_msg).small().color(Color32::GRAY));
                            }
                        });
                    });

                    // Center: transport + scrubber
                    cols[1].vertical_centered(|ui| {
                        let btn = Vec2::new(34.0, 26.0);
                        let buttons_w = 40.0 + btn.x * 3.0 + 36.0 + 62.0 + 5.0 * 6.0;
                        ui.allocate_ui_with_layout(
                            Vec2::new(buttons_w, 36.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;

                                if ui::hardware_button(ui, "SHF", Vec2::new(40.0, 26.0), self.shuffle, WINAMP_CYAN)
                                    .on_hover_text("Shuffle")
                                    .clicked()
                                {
                                    self.shuffle = !self.shuffle;
                                }
                                if ui::icon_button(ui, Icon::Previous, btn, false, Color32::WHITE).clicked() {
                                    self.pending.push(Action::Previous);
                                }
                                if ui::round_play_button(ui, 36.0, playback_state == PlaybackState::Playing).clicked() {
                                    self.pending.push(Action::TogglePlay);
                                }
                                if ui::icon_button(ui, Icon::Stop, btn, false, Color32::WHITE).clicked() {
                                    self.pending.push(Action::Stop);
                                }
                                if ui::icon_button(ui, Icon::Next, btn, false, Color32::WHITE).clicked() {
                                    self.pending.push(Action::Next);
                                }

                                let rpt_active = self.repeat_mode != RepeatMode::Off;
                                let rpt_accent = if self.repeat_mode == RepeatMode::One { PHOSPHOR_GREEN } else { WINAMP_CYAN };
                                if ui::hardware_button(ui, self.repeat_mode.label(), Vec2::new(62.0, 26.0), rpt_active, rpt_accent)
                                    .on_hover_text("Repeat: off → all → one")
                                    .clicked()
                                {
                                    self.repeat_mode = self.repeat_mode.next();
                                }
                            },
                        );

                        ui.add_space(2.0);

                        let slider_w = (ui.available_width() - 92.0).clamp(180.0, 340.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(slider_w + 84.0, 18.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.label(RichText::new(format_secs(elapsed_secs)).monospace().small().color(Color32::LIGHT_GRAY));
                                // Fractional seconds so the fill glides instead of stepping once per second.
                                let mut pos = elapsed.as_secs_f32().min(total_secs as f32);
                                let max = total_secs.max(1) as f32;
                                let resp = ui::emerald_slider(ui, &mut pos, max, slider_w, Color32::from_rgb(200, 205, 220));
                                if resp.changed() {
                                    self.pending.push(Action::Seek(Duration::from_secs_f32(pos)));
                                }
                                if total_secs > 0 {
                                    if let Some(hover) = resp.hover_pos() {
                                        let ratio = ((hover.x - resp.rect.left()) / resp.rect.width()).clamp(0.0, 1.0);
                                        resp.on_hover_text_at_pointer(format_secs((ratio * max) as u64));
                                    }
                                }
                                ui.label(RichText::new(format_secs(total_secs)).monospace().small().color(Color32::LIGHT_GRAY));
                            },
                        );
                    });

                    // Right: TAG drawer toggle + volume
                    cols[2].with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui::hardware_button(ui, "TAG", Vec2::new(52.0, 28.0), self.tag_drawer_open, PHOSPHOR_GREEN)
                            .on_hover_text("Tag editor (Esc closes)")
                            .clicked()
                        {
                            self.tag_drawer_open = !self.tag_drawer_open;
                        }

                        ui.add_space(SP_12);
                        if let Some(audio) = &mut self.audio {
                            let mut vol = audio.volume;
                            if ui::emerald_slider(ui, &mut vol, 1.0, 96.0, SPOTIFY_EMERALD).changed() {
                                audio.set_volume(vol);
                                self.muted = vol == 0.0;
                            }
                            ui.add_space(SP_8 * 0.5);
                            let muted = self.muted || audio.volume == 0.0;
                            if ui::icon_button(ui, Icon::Speaker { muted }, Vec2::new(30.0, 24.0), muted, ui::DANGER).clicked() {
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
        ui::paint_bevel(&ctx.layer_painter(egui::LayerId::background()), bottom_resp.response.rect, false);
    }
}
