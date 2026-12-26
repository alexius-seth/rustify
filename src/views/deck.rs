use crate::models::{PlaybackState, RepeatMode, Track};
use crate::ui::{self, Icon, ORANGE, PANEL, SP_8, SP_12};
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
        let fade = self.art_fade(ctx);

        let bottom_resp = egui::TopBottomPanel::bottom("now_playing_bar")
            .exact_height(92.0)
            .frame(egui::Frame::new().fill(PANEL).inner_margin(SP_12))
            .show(ctx, |ui| {
                // Ambient accent: the cover's color bleeding in from the left edge, blended across track changes.
                let glow_color = self.art_tint(fade, 0.17);
                if glow_color != Color32::TRANSPARENT {
                    let full = ui.max_rect().expand(SP_12);
                    let glow = Rect::from_min_max(full.min, egui::pos2(full.left() + full.width() * 0.4, full.bottom()));
                    ui::paint_gradient(ui.painter(), glow, glow_color, Color32::TRANSPARENT, true);
                }

                ui.columns(3, |cols| {
                    // Left: album art + track metadata
                    cols[0].horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::new(64.0, 64.0), Sense::hover());
                        self.paint_art(ui, rect, fade, 0);
                        ui::paint_bevel(ui.painter(), rect, self.playing_art.is_none());

                        ui.add_space(SP_12);

                        ui.vertical(|ui| {
                            ui.add_space(4.0);
                            if let Some(track) = playing {
                                ui.add(egui::Label::new(RichText::new(&track.title).size(14.0).strong().color(ui::TEXT)).truncate());
                                ui.add(egui::Label::new(RichText::new(&track.artist).color(ui::TEXT_MUTED)).truncate());
                                let ext = track.path.extension().and_then(|e| e.to_str()).unwrap_or("AUDIO").to_uppercase();
                                let khz = track.sample_rate_hz.unwrap_or(44100) as f32 / 1000.0;
                                ui.label(RichText::new(format!("{ext} · {khz:.1} kHz")).monospace().size(10.5).color(ORANGE));
                            } else {
                                ui.label(RichText::new("Nothing playing").size(14.0).strong().color(ui::TEXT));
                                ui.label(RichText::new(&self.status_msg).small().color(ui::TEXT_MUTED));
                            }
                        });
                    });

                    // Center: transport + scrubber
                    self.transport_controls(&mut cols[1], playback_state, elapsed, total_secs);

                    // Right: TAG drawer toggle + volume
                    cols[2].with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui::hardware_button(ui, "TAG", Vec2::new(52.0, 28.0), self.tag_drawer_open, ORANGE)
                            .on_hover_text("Tag editor (Esc closes)")
                            .clicked()
                        {
                            self.tag_drawer_open = !self.tag_drawer_open;
                        }

                        let lyr = ui::hardware_button(ui, "LYR", Vec2::new(46.0, 28.0), self.lyrics_open, ORANGE)
                            .on_hover_text(if self.lyrics.is_some() { "Lyrics (available for this track)" } else { "Lyrics" });
                        if self.lyrics.is_some() {
                            ui.painter().circle_filled(lyr.rect.right_top() + Vec2::new(-6.0, 6.0), 2.5, ORANGE);
                        }
                        if lyr.clicked() {
                            self.lyrics_open = !self.lyrics_open;
                        }

                        let fs = ui::icon_button(ui, Icon::Fullscreen { on: false }, Vec2::new(34.0, 28.0), false, ORANGE)
                            .on_hover_text("Full screen (Esc exits)");
                        if fs.clicked() {
                            self.toggle_fullscreen(ctx);
                        }
                        ui.add_space(SP_12);
                        self.volume_controls(ui);
                    });
                });
            });
        ui::paint_bevel(&ctx.layer_painter(egui::LayerId::background()), bottom_resp.response.rect, false);
    }

    /// Cover crossfade progress; the old texture is released as soon as the fade completes.
    pub(super) fn art_fade(&mut self, ctx: &egui::Context) -> f32 {
        let fade = ui::progress(ctx, self.art_changed_at, 0.15);
        if fade >= 1.0 {
            self.prev_art = None;
        }
        fade
    }

    /// The cover's ambient color at `alpha`, blended across track changes.
    pub(super) fn art_tint(&self, fade: f32, alpha: f32) -> Color32 {
        let tint_of = |art: &Option<crate::Art>| art.as_ref().map(|a| a.tint.gamma_multiply(alpha)).unwrap_or(Color32::TRANSPARENT);
        tint_of(&self.prev_art).lerp_to_gamma(tint_of(&self.playing_art), fade)
    }

    /// Playing cover crossfading over the previous one, or a DISC placeholder.
    pub(super) fn paint_art(&self, ui: &egui::Ui, rect: Rect, fade: f32, radius: u8) {
        let draw = |art: &crate::Art, alpha: f32| {
            egui::Image::new((art.tex.id(), rect.size()))
                .corner_radius(radius)
                .tint(Color32::WHITE.gamma_multiply(alpha))
                .paint_at(ui, rect);
        };
        match (&self.prev_art, &self.playing_art) {
            (Some(prev), Some(new)) => {
                draw(prev, 1.0);
                draw(new, fade);
            }
            (None, Some(new)) => {
                ui.painter().rect_filled(rect, radius, ui::CARD);
                draw(new, fade);
            }
            (prev, None) => {
                ui.painter().rect_filled(rect, radius, ui::CARD);
                ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "DISC", egui::FontId::monospace((rect.height() * 0.18).clamp(12.0, 40.0)), ORANGE);
                if let Some(prev) = prev {
                    draw(prev, 1.0 - fade);
                }
            }
        }
    }

    /// SHF / Prev / Play / Stop / Next / RPT row with the scrubber under it.
    pub(super) fn transport_controls(&mut self, ui: &mut egui::Ui, playback_state: PlaybackState, elapsed: Duration, total_secs: u64) {
        let elapsed_secs = elapsed.as_secs();
        ui.vertical_centered(|ui| {
            let btn = Vec2::new(34.0, 26.0);
            let buttons_w = 40.0 + btn.x * 3.0 + 36.0 + 62.0 + 5.0 * 6.0;
            ui.allocate_ui_with_layout(
                Vec2::new(buttons_w, 36.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;

                    if ui::hardware_button(ui, "SHF", Vec2::new(40.0, 26.0), self.shuffle, ORANGE)
                        .on_hover_text("Shuffle")
                        .clicked()
                    {
                        self.shuffle = !self.shuffle;
                    }
                    if ui::icon_button(ui, Icon::Previous, btn, false, ui::TEXT).clicked() {
                        self.pending.push(Action::Previous);
                    }
                    if ui::round_play_button(ui, 36.0, playback_state == PlaybackState::Playing).clicked() {
                        self.pending.push(Action::TogglePlay);
                    }
                    if ui::icon_button(ui, Icon::Stop, btn, false, ui::TEXT).clicked() {
                        self.pending.push(Action::Stop);
                    }
                    if ui::icon_button(ui, Icon::Next, btn, false, ui::TEXT).clicked() {
                        self.pending.push(Action::Next);
                    }

                    let rpt_active = self.repeat_mode != RepeatMode::Off;
                    let rpt_accent = if self.repeat_mode == RepeatMode::One { ui::DANGER } else { ORANGE };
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
                    ui.label(RichText::new(format_secs(elapsed_secs)).monospace().small().color(ui::TEXT_MUTED));
                    // Fractional seconds so the fill glides instead of stepping once per second.
                    let mut pos = elapsed.as_secs_f32().min(total_secs as f32);
                    let max = total_secs.max(1) as f32;
                    let resp = ui::emerald_slider(ui, &mut pos, max, slider_w, ORANGE);
                    if resp.changed() {
                        self.pending.push(Action::Seek(Duration::from_secs_f32(pos)));
                    }
                    if total_secs > 0 {
                        if let Some(hover) = resp.hover_pos() {
                            let ratio = ((hover.x - resp.rect.left()) / resp.rect.width()).clamp(0.0, 1.0);
                            resp.on_hover_text_at_pointer(format_secs((ratio * max) as u64));
                        }
                    }
                    ui.label(RichText::new(format_secs(total_secs)).monospace().small().color(ui::TEXT_MUTED));
                },
            );
        });
}

    /// Volume slider + mute key, laid out right-to-left by the caller.
    pub(super) fn volume_controls(&mut self, ui: &mut egui::Ui) {
        if let Some(audio) = &mut self.audio {
            let mut vol = audio.volume;
            if ui::emerald_slider(ui, &mut vol, 1.0, 96.0, ORANGE).changed() {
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
    }


    pub(crate) fn toggle_fullscreen(&mut self, ctx: &egui::Context) {
        self.fullscreen = !self.fullscreen;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
    }
}
