use crate::models::{PlaybackState, Track};
use crate::ui::{self, Icon, ORANGE, SP_12, SP_16};
use crate::{ActiveView, RustifyApp};
use eframe::egui::{self, Color32, Rect, RichText, Sense, Vec2};
use std::time::Duration;

impl RustifyApp {
    /// Theater view: daylight canvas with a cover-tinted wash, big crossfading cover (or cover + lyrics), compact controls.
    pub(crate) fn render_fullscreen(
        &mut self,
        ctx: &egui::Context,
        playing: Option<&Track>,
        playback_state: PlaybackState,
        elapsed: Duration,
    ) {
        let fade = self.art_fade(ctx);
        let total_secs = playing.map(|t| t.duration_secs).unwrap_or(0);

        let bg = ctx.layer_painter(egui::LayerId::background());
        let screen = ctx.screen_rect();
        // Daylight canvas with a faint cover-colored wash from the top.
        bg.rect_filled(screen, 0, ui::CANVAS);
        ui::paint_gradient(&bg, screen, self.art_tint(fade, 0.18), Color32::TRANSPARENT, false);

        egui::TopBottomPanel::top("fs_top")
            .show_separator_line(false)
            .frame(egui::Frame::new().inner_margin(SP_16))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    // shortcut: shows the open view, not the queue's true source; track the queue origin if they diverge.
                    let context = match self.active_view {
                        ActiveView::Playlist(i) => self.playlists.get(i).map_or("Playlist", |p| p.name.as_str()),
                        ActiveView::AllSongs | ActiveView::Stats => "All Songs",
                    };
                    ui.vertical(|ui| {
                        ui.label(RichText::new("PLAYING FROM").monospace().size(10.5).extra_letter_spacing(1.2).color(ui::TEXT_MUTED));
                        ui.label(RichText::new(context).strong().color(ui::TEXT));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui::icon_button(ui, Icon::Fullscreen { on: true }, Vec2::new(34.0, 28.0), false, ORANGE)
                            .on_hover_text("Exit full screen (Esc)")
                            .clicked()
                        {
                            self.toggle_fullscreen(ctx);
                        }
                        if ui::hardware_button(ui, "LYR", Vec2::new(46.0, 28.0), self.lyrics_open, ORANGE).clicked() {
                            self.lyrics_open = !self.lyrics_open;
                        }
                    });
                });
            });

        egui::TopBottomPanel::bottom("fs_controls")
            .exact_height(92.0)
            .frame(egui::Frame::new().fill(ui::PANEL).inner_margin(SP_12))
            .show(ctx, |ui| {
                ui.columns(3, |cols| {
                    cols[0].horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(56.0), Sense::hover());
                        self.paint_art(ui, rect, fade, 2);
                        ui.add_space(SP_12);
                        ui.vertical(|ui| {
                            ui.add_space(8.0);
                            let (title, artist) = playing.map_or(("Nothing playing", ""), |t| (t.title.as_str(), t.artist.as_str()));
                            ui.add(egui::Label::new(RichText::new(title).size(14.0).strong().color(ui::TEXT)).truncate());
                            ui.add(egui::Label::new(RichText::new(artist).color(ui::TEXT_MUTED)).truncate());
                        });
                    });
                    self.transport_controls(&mut cols[1], playback_state, elapsed, total_secs);
                    cols[2].with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui::icon_button(ui, Icon::Fullscreen { on: true }, Vec2::new(34.0, 28.0), false, ORANGE)
                            .on_hover_text("Exit full screen (Esc)")
                            .clicked()
                        {
                            self.toggle_fullscreen(ctx);
                        }
                        ui.add_space(SP_12);
                        self.volume_controls(ui);
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().inner_margin(SP_16 * 2.0))
            .show(ctx, |ui| {
                let area = ui.available_rect_before_wrap();
                let text_h = 72.0;
                let cover_col = if self.lyrics_open {
                    Rect::from_min_max(area.min, egui::pos2(area.center().x - SP_16, area.bottom()))
                } else {
                    area
                };
                let side = (cover_col.height() - text_h).min(cover_col.width()).clamp(120.0, 560.0);
                let cover = Rect::from_center_size(
                    egui::pos2(cover_col.center().x, cover_col.top() + (cover_col.height() - text_h - side) * 0.5 + side * 0.5),
                    Vec2::splat(side),
                );
                let shadow = egui::epaint::Shadow { offset: [0, 10], blur: 30, spread: 0, color: Color32::from_black_alpha(40) };
                ui.painter().add(shadow.as_shape(cover, 6));
                self.paint_art(ui, cover, fade, 6);
                ui.painter().rect_stroke(cover, 6, egui::Stroke::new(1.0_f32, ui::HAIRLINE), egui::StrokeKind::Outside);

                let painter = ui.painter();
                let line = |text: &str, y: f32, size: f32, color: Color32| {
                    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), egui::FontId::proportional(size), color);
                    job.wrap = egui::text::TextWrapping::truncate_at_width(cover_col.width());
                    let galley = painter.layout_job(job);
                    painter.galley(egui::pos2(cover.center().x - galley.size().x * 0.5, y), galley, color);
                };
                let (title, artist) = playing.map_or(("Nothing playing", ""), |t| (t.title.as_str(), t.artist.as_str()));
                line(title, cover.bottom() + SP_16, 24.0, ui::TEXT);
                line(artist, cover.bottom() + SP_16 + 32.0, 15.0, ui::TEXT_MUTED);

                if self.lyrics_open {
                    let lyrics_rect = Rect::from_min_max(egui::pos2(area.center().x + SP_16, area.top()), area.max);
                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(lyrics_rect), |ui| {
                        egui::Frame::new().fill(ui::CARD).stroke(egui::Stroke::new(1.0_f32, ui::HAIRLINE)).corner_radius(6).inner_margin(SP_16).show(ui, |ui| {
                            ui.set_min_size(ui.available_size());
                            self.lyrics_body(ui, playing.is_some(), elapsed);
                        });
                    });
                }
            });
    }
}
