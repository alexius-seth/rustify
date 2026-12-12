use crate::models::{PlaybackState, Playlist, Track};
use crate::ui::{self, HOVER_BG, PHOSPHOR_GREEN, SELECT_BG, SLATE_PANEL, SP_4, SP_8, SP_12, SPOTIFY_EMERALD, WINAMP_CYAN};
use crate::{Action, ActiveView, RustifyApp, format_secs};
use eframe::egui::{self, Color32, Rect, RichText, Sense, Stroke, Vec2, WidgetInfo, WidgetType};
use std::time::Duration;

const THUMB: f32 = 40.0;

impl RustifyApp {
    /// Left navigation: library, imports, playlists, and the bottom LCD + spectrum.
    pub(crate) fn render_sidebar(
        &mut self,
        ctx: &egui::Context,
        playing: Option<&Track>,
        playback_state: PlaybackState,
        elapsed: Duration,
    ) {
        egui::SidePanel::left("sidebar_v2")
            .resizable(true)
            .default_width(220.0)
            .width_range(180.0..=280.0)
            .frame(egui::Frame::new().fill(SLATE_PANEL).inner_margin(SP_12))
            .show(ctx, |ui| {
                let content_w = ui.available_width().min(256.0);
                ui.set_max_width(content_w);

                ui.horizontal(|ui| {
                    ui.label(RichText::new("RUSTIFY").monospace().strong().size(17.0).color(PHOSPHOR_GREEN));
                    ui.label(RichText::new("// 2.9").monospace().size(13.0).color(WINAMP_CYAN));
                });
                ui.add_space(SP_12);

                ui::section_label(ui, "LIBRARY");
                ui.add_space(SP_4);
                let count = self.tracks.len().to_string();
                if ui::nav_row(ui, "All Songs", &count, self.active_view == ActiveView::AllSongs, SPOTIFY_EMERALD).clicked() {
                    self.active_view = ActiveView::AllSongs;
                    self.search_query.clear();
                    self.renaming_playlist = false;
                }
                if ui::nav_row(ui, "Listening Stats", "", self.active_view == ActiveView::Stats, PHOSPHOR_GREEN).clicked() {
                    self.active_view = ActiveView::Stats;
                    self.renaming_playlist = false;
                }

                ui.add_space(SP_8);
                ui.horizontal(|ui| {
                    let half_w = (content_w - SP_4) * 0.5;
                    ui.spacing_mut().item_spacing.x = SP_4;
                    if ui::hardware_button(ui, "+ FOLDER", Vec2::new(half_w, 26.0), false, WINAMP_CYAN).clicked() {
                        self.pending.push(Action::Import { folder: true, playlist: None });
                    }
                    if ui::hardware_button(ui, "+ FILES", Vec2::new(half_w, 26.0), false, SPOTIFY_EMERALD).clicked() {
                        self.pending.push(Action::Import { folder: false, playlist: None });
                    }
                });

                ui.add_space(SP_12 + SP_4);
                ui.horizontal(|ui| {
                    ui::section_label(ui, "PLAYLISTS");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui::hardware_button(ui, "+ NEW", Vec2::new(50.0, 20.0), self.creating_playlist, Color32::WHITE)
                            .on_hover_text("Create playlist")
                            .clicked()
                        {
                            self.creating_playlist = !self.creating_playlist;
                        }
                    });
                });
                ui.add_space(SP_4);

                if self.creating_playlist {
                    ui.horizontal(|ui| {
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut self.new_playlist_name)
                                .hint_text("Playlist name...")
                                .desired_width((content_w - 44.0).max(90.0)),
                        );
                        let submitted = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if ui::hardware_button(ui, "OK", Vec2::new(38.0, 22.0), true, SPOTIFY_EMERALD).clicked() || submitted {
                            let trimmed = self.new_playlist_name.trim().to_string();
                            if !trimmed.is_empty() {
                                self.playlists.push(Playlist {
                                    name: trimmed,
                                    track_paths: Vec::new(),
                                    cover_path: None,
                                });
                                self.persist_playlists();
                                self.active_view = ActiveView::Playlist(self.playlists.len() - 1);
                            }
                            self.new_playlist_name.clear();
                            self.creating_playlist = false;
                        }
                    });
                    ui.add_space(SP_4);
                }

                let max_pl_height = (ui.available_height() - 140.0).max(60.0);
                egui::ScrollArea::vertical()
                    .max_height(max_pl_height)
                    .show(ui, |ui| self.render_sidebar_playlists(ctx, ui, playback_state));

                ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                    self.render_lcd(ui, content_w, playing, playback_state, elapsed);
                });
            });
    }

    /// Recessed black LCD: ghosted time, scrolling title, telemetry, spectrum, scanlines.
    fn render_lcd(
        &mut self,
        ui: &mut egui::Ui,
        content_w: f32,
        playing: Option<&Track>,
        playback_state: PlaybackState,
        elapsed: Duration,
    ) {
        let time = ui.input(|i| i.time);
        let lcd_resp = egui::Frame::new()
            .fill(Color32::BLACK)
            .inner_margin(SP_8 + 2.0)
            .show(ui, |ui| {
                ui.set_width((content_w - 20.0).max(120.0));
                ui.spacing_mut().item_spacing.y = SP_4;

                let title = playing
                    .map(|t| format!("{} - {}", t.artist, t.title))
                    .unwrap_or_else(|| "RUSTIFY  ·  NO TRACK LOADED".to_owned());
                ui::marquee(ui, &title, 13.0, PHOSPHOR_GREEN.gamma_multiply(0.85), time, playback_state == PlaybackState::Playing);

                // Fixed height: the 3-line telemetry is taller than the clock and must not spill upward.
                let row_w = ui.available_width();
                ui.allocate_ui_with_layout(Vec2::new(row_w, 40.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.set_min_size(Vec2::new(row_w, 40.0));
                    ui::lcd_readout(ui, &format_secs(elapsed.as_secs()), 24.0, PHOSPHOR_GREEN);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let kbps = playing.and_then(|t| t.bitrate_kbps).unwrap_or(0);
                        let khz = playing.and_then(|t| t.sample_rate_hz).unwrap_or(44100) as f32 / 1000.0;
                        ui.label(
                            RichText::new(format!("{kbps:>3} kbps\n{khz:.1} kHz\nRAM {:.1} MB", self.cached_ram_mb))
                                .monospace()
                                .size(9.5)
                                .color(WINAMP_CYAN),
                        );
                    });
                });
                ui::draw_winamp_spectrum(ui, playback_state, elapsed.as_secs_f32(), &mut self.spectrum_peaks);
            });
        let rect = lcd_resp.response.rect;
        ui::paint_scanlines(ui.painter(), rect.shrink(2.0));
        // Double bezel: dark inner lip inside the recessed outer bevel.
        ui.painter().rect_stroke(rect.shrink(1.5), 0, Stroke::new(1.0_f32, Color32::from_rgb(8, 8, 10)), egui::StrokeKind::Inside);
        ui::paint_bevel(ui.painter(), rect, true);
    }

    fn render_sidebar_playlists(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, playback_state: PlaybackState) {
        let row_w = ui.available_width();
        let time = ui.input(|i| i.time);

        for p_idx in 0..self.playlists.len() {
            let pl = &self.playlists[p_idx];
            let selected = self.active_view == ActiveView::Playlist(p_idx);
            let thumb = self.thumbs.playlist_thumb(ctx, pl);
            let is_playing_here = self.playing_path.as_ref().is_some_and(|p| pl.track_paths.contains(p));

            let (rect, response) = ui.allocate_exact_size(Vec2::new(row_w, THUMB + SP_8), Sense::click());
            response.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, selected, &pl.name));
            let painter = ui.painter();

            if selected {
                painter.rect_filled(rect, 3, SELECT_BG);
                painter.rect_filled(Rect::from_min_size(rect.min, Vec2::new(3.0, rect.height())), 1, SPOTIFY_EMERALD);
            } else if response.hovered() {
                painter.rect_filled(rect, 3, HOVER_BG);
            }

            let img_rect = Rect::from_min_size(egui::pos2(rect.left() + SP_8, rect.center().y - THUMB * 0.5), Vec2::splat(THUMB));
            match thumb {
                Some(art) => {
                    painter.image(art.tex.id(), img_rect, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                }
                None => {
                    painter.rect_filled(img_rect, 2, Color32::from_rgb(24, 26, 38));
                    let initial = pl.name.chars().next().unwrap_or('#').to_uppercase().to_string();
                    painter.text(img_rect.center(), egui::Align2::CENTER_CENTER, initial, egui::FontId::monospace(16.0), WINAMP_CYAN);
                }
            }
            ui::paint_bevel(painter, img_rect, false);

            let text_left = img_rect.right() + SP_8 + 2.0;
            let trailing_w = if is_playing_here { 18.0 } else { 0.0 };
            let max_text_w = (rect.right() - text_left - trailing_w - SP_4).max(20.0);
            let title_color = if is_playing_here {
                SPOTIFY_EMERALD
            } else if selected || response.hovered() {
                Color32::WHITE
            } else {
                Color32::LIGHT_GRAY
            };

            let mut job = egui::text::LayoutJob::simple_singleline(pl.name.clone(), egui::FontId::proportional(14.0), title_color);
            job.wrap = egui::text::TextWrapping::truncate_at_width(max_text_w);
            painter.galley(egui::pos2(text_left, rect.center().y - 17.0), painter.layout_job(job), title_color);
            painter.text(
                egui::pos2(text_left, rect.center().y + 9.0),
                egui::Align2::LEFT_CENTER,
                format!("{} tracks", pl.track_paths.len()),
                egui::FontId::monospace(10.5),
                Color32::GRAY,
            );

            if is_playing_here {
                let eq = Rect::from_min_size(egui::pos2(rect.right() - 16.0, rect.center().y - 6.0), Vec2::new(11.0, 12.0));
                ui::paint_eq_glyph(painter, eq, time, playback_state == PlaybackState::Playing, SPOTIFY_EMERALD);
            }
            ui::paint_focus(ui, &response, 3);

            if response.clicked() {
                self.active_view = ActiveView::Playlist(p_idx);
                self.renaming_playlist = false;
            }
            ui.add_space(2.0);
        }
    }
}
