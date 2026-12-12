use crate::models::{PlaybackState, Playlist, Track};
use crate::ui::{self, PHOSPHOR_GREEN, SLATE_PANEL, SPOTIFY_EMERALD, WINAMP_CYAN};
use crate::{Action, ActiveView, RustifyApp, format_secs};
use eframe::egui::{self, Color32, Rect, RichText, Sense, Stroke, Vec2};
use std::time::Duration;

impl RustifyApp {
    /// Left navigation: library, imports, playlists, and the bottom LCD + spectrum.
    pub(crate) fn render_sidebar(
        &mut self,
        ctx: &egui::Context,
        active_track: Option<&Track>,
        playback_state: PlaybackState,
        elapsed: Duration,
    ) {
        egui::SidePanel::left("sidebar_v2")
            .resizable(true)
            .default_width(210.0)
            .width_range(175.0..=280.0)
            .frame(egui::Frame::new().fill(SLATE_PANEL).inner_margin(12.0))
            .show(ctx, |ui| {
                let content_w = ui.available_width().min(256.0);
                ui.set_max_width(content_w);

                ui.horizontal(|ui| {
                    ui.label(RichText::new("RUSTIFY").monospace().strong().size(17.0).color(PHOSPHOR_GREEN));
                    ui.label(RichText::new("// 2.9").monospace().size(13.0).color(WINAMP_CYAN));
                });
                ui.separator();

                ui.label(RichText::new("LIBRARY").small().strong().color(Color32::LIGHT_GRAY));
                ui.add_space(4.0);
                let is_all = self.active_view == ActiveView::AllSongs;
                if ui::hardware_button(
                    ui,
                    &format!("ALL SONGS ({})", self.tracks.len()),
                    Vec2::new(content_w, 26.0),
                    is_all,
                    SPOTIFY_EMERALD,
                )
                .clicked()
                {
                    self.active_view = ActiveView::AllSongs;
                    self.search_query.clear();
                    self.renaming_playlist = false;
                }

                ui.add_space(4.0);
                let is_stats = self.active_view == ActiveView::Stats;
                if ui::hardware_button(ui, "LISTENING STATS", Vec2::new(content_w, 26.0), is_stats, PHOSPHOR_GREEN).clicked() {
                    self.active_view = ActiveView::Stats;
                    self.renaming_playlist = false;
                }

                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let half_w = (content_w - 4.0) * 0.5;
                    if ui::hardware_button(ui, "+ FOLDER", Vec2::new(half_w, 26.0), false, WINAMP_CYAN).clicked() {
                        self.pending.push(Action::Import { folder: true, playlist: None });
                    }
                    if ui::hardware_button(ui, "+ FILES", Vec2::new(half_w, 26.0), false, SPOTIFY_EMERALD).clicked() {
                        self.pending.push(Action::Import { folder: false, playlist: None });
                    }
                });

                ui.add_space(14.0);
                ui.label(RichText::new("PLAYLISTS").small().strong().color(Color32::LIGHT_GRAY));
                ui.add_space(4.0);

                if self.creating_playlist {
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.new_playlist_name)
                                .hint_text("Playlist name...")
                                .desired_width((content_w - 44.0).max(90.0)),
                        );
                        if ui::hardware_button(ui, "OK", Vec2::new(38.0, 22.0), true, SPOTIFY_EMERALD).clicked() {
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
                } else if ui::hardware_button(ui, "+ NEW PLAYLIST", Vec2::new(content_w, 24.0), false, Color32::WHITE).clicked() {
                    self.creating_playlist = true;
                }

                ui.add_space(6.0);
                let max_pl_height = (ui.available_height() - 115.0).max(60.0);
                egui::ScrollArea::vertical()
                    .max_height(max_pl_height)
                    .show(ui, |ui| {
                        self.render_sidebar_playlists(ctx, ui);
                    });

                // Bottom-anchored Winamp Pitch-Black LCD Screen + Live Spectrum Analyzer
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                    let lcd_resp = egui::Frame::new()
                        .fill(Color32::BLACK)
                        .inner_margin(10.0)
                        .show(ui, |ui| {
                            ui.set_max_width((content_w - 20.0).max(120.0));
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format_secs(elapsed.as_secs()))
                                        .monospace()
                                        .size(22.0)
                                        .strong()
                                        .color(PHOSPHOR_GREEN),
                                );

                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    let kbps = active_track.and_then(|t| t.bitrate_kbps).unwrap_or(0);
                                    let khz = active_track.and_then(|t| t.sample_rate_hz).unwrap_or(44100) as f32 / 1000.0;
                                    ui.label(
                                        RichText::new(format!(
                                            "{:>3} kbps · {:.1} kHz\nRAM: {:.1} MB",
                                            kbps, khz, self.cached_ram_mb
                                        ))
                                        .monospace()
                                        .small()
                                        .color(WINAMP_CYAN),
                                    );
                                });
                            });
                            ui.add_space(6.0);
                            ui::draw_winamp_spectrum(ui, playback_state, elapsed.as_secs_f32());
                        });
                    ui::paint_bevel(ui.painter(), lcd_resp.response.rect, true);
                });
            });
    }

    fn render_sidebar_playlists(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let row_w = ui.available_width().min(256.0);
        let cover_size = ((row_w - 105.0) * 0.55).clamp(36.0, 56.0);

        for p_idx in 0..self.playlists.len() {
            let pl = &self.playlists[p_idx];
            let selected = self.active_view == ActiveView::Playlist(p_idx);
            let thumb = self.thumbs.playlist_thumb(ctx, pl);

            let row_height = if thumb.is_some() { cover_size + 10.0 } else { 26.0 };
            let (rect, response) = ui.allocate_exact_size(Vec2::new(row_w, row_height), Sense::click());

            let bg = if selected {
                Color32::from_rgb(32, 46, 40)
            } else if response.hovered() {
                Color32::from_rgb(46, 50, 72)
            } else {
                Color32::TRANSPARENT
            };

            if bg != Color32::TRANSPARENT {
                ui.painter().rect_filled(rect, 3.0_f32, bg);
            }
            if selected {
                ui.painter().rect_stroke(
                    rect,
                    3.0_f32,
                    Stroke::new(1.0_f32, SPOTIFY_EMERALD),
                    egui::StrokeKind::Inside,
                );
            }

            let mut text_left = rect.left() + 8.0;

            if let Some(tex) = thumb {
                let img_rect = Rect::from_min_size(
                    egui::pos2(rect.left() + 5.0, rect.center().y - cover_size * 0.5),
                    Vec2::new(cover_size, cover_size),
                );
                ui.painter().image(
                    tex.id(),
                    img_rect,
                    Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
                ui::paint_bevel(ui.painter(), img_rect, false);
                text_left = img_rect.right() + 10.0;
            }

            let title_color = if selected {
                SPOTIFY_EMERALD
            } else if response.hovered() {
                Color32::WHITE
            } else {
                Color32::LIGHT_GRAY
            };

            if cover_size >= 48.0 && rect.height() > 40.0 {
                ui.painter().text(
                    egui::pos2(text_left, rect.center().y - 8.0),
                    egui::Align2::LEFT_CENTER,
                    &pl.name,
                    egui::FontId::proportional(14.0),
                    title_color,
                );
                ui.painter().text(
                    egui::pos2(text_left, rect.center().y + 9.0),
                    egui::Align2::LEFT_CENTER,
                    format!("{} tracks", pl.track_paths.len()),
                    egui::FontId::monospace(11.0),
                    Color32::GRAY,
                );
            } else {
                ui.painter().text(
                    egui::pos2(text_left, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    format!("{} ({})", pl.name, pl.track_paths.len()),
                    egui::FontId::proportional(13.5),
                    title_color,
                );
            }

            if response.clicked() {
                self.active_view = ActiveView::Playlist(p_idx);
                self.renaming_playlist = false;
            }
            ui.add_space(4.0);
        }
    }
}
