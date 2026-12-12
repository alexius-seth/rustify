use crate::ui::{self, PHOSPHOR_GREEN, SLATE_PANEL, SPOTIFY_EMERALD, WINAMP_CYAN};
use crate::{Action, ActiveView, RustifyApp, storage};
use eframe::egui::{self, Color32, RichText, Sense, Stroke, TextureHandle, Vec2};

impl RustifyApp {
    /// Playlist header: cover/collage, name, rename and management actions.
    pub(crate) fn render_playlist_banner(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, p_idx: usize) {
        let Some(playlist) = self.playlists.get(p_idx) else {
            return;
        };
        let name = playlist.name.clone();
        let track_count = playlist.track_paths.len();

        let custom_tex = playlist
            .cover_path
            .as_deref()
            .and_then(|p| self.thumbs.image_file(ctx, p));

        let mut collage_textures: Vec<TextureHandle> = Vec::new();
        if custom_tex.is_none() {
            for t_path in &playlist.track_paths {
                if collage_textures.len() >= 4 {
                    break;
                }
                if let Some(tex) = self.thumbs.track_art(ctx, t_path) {
                    if !collage_textures.iter().any(|existing| existing.id() == tex.id()) {
                        collage_textures.push(tex);
                    }
                }
            }
        }

        let resp = egui::Frame::new()
            .fill(SLATE_PANEL)
            .inner_margin(14.0)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    if let Some(tex) = custom_tex {
                        ui.image((tex.id(), Vec2::new(104.0, 104.0)));
                    } else if collage_textures.len() >= 4 {
                        egui::Grid::new("playlist_collage_2x2")
                            .spacing([2.0, 2.0])
                            .show(ui, |ui| {
                                ui.image((collage_textures[0].id(), Vec2::new(51.0, 51.0)));
                                ui.image((collage_textures[1].id(), Vec2::new(51.0, 51.0)));
                                ui.end_row();
                                ui.image((collage_textures[2].id(), Vec2::new(51.0, 51.0)));
                                ui.image((collage_textures[3].id(), Vec2::new(51.0, 51.0)));
                                ui.end_row();
                            });
                    } else if let Some(first_tex) = collage_textures.first() {
                        ui.image((first_tex.id(), Vec2::new(104.0, 104.0)));
                    } else {
                        let (rect, _) = ui.allocate_exact_size(Vec2::new(104.0, 104.0), Sense::hover());
                        ui.painter().rect_filled(rect, 1.0_f32, Color32::BLACK);
                        ui.painter().rect_stroke(
                            rect,
                            1.0_f32,
                            Stroke::new(1.0_f32, WINAMP_CYAN),
                            egui::StrokeKind::Inside,
                        );
                        ui.painter().text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "PLAYLIST",
                            egui::FontId::monospace(12.0),
                            PHOSPHOR_GREEN,
                        );
                    }

                    ui.add_space(16.0);

                    ui.vertical(|ui| {
                        ui.label(RichText::new("CUSTOM PLAYLIST").monospace().small().color(WINAMP_CYAN));

                        if self.renaming_playlist {
                            ui.horizontal(|ui| {
                                ui.add(egui::TextEdit::singleline(&mut self.rename_playlist_buf).desired_width(220.0));
                                if ui::hardware_button(ui, "SAVE", Vec2::new(54.0, 24.0), true, SPOTIFY_EMERALD).clicked() {
                                    let trimmed = self.rename_playlist_buf.trim().to_string();
                                    if !trimmed.is_empty() {
                                        if let Some(pl) = self.playlists.get_mut(p_idx) {
                                            pl.name = trimmed;
                                        }
                                        self.persist_playlists();
                                    }
                                    self.renaming_playlist = false;
                                }
                                if ui::hardware_button(ui, "CANCEL", Vec2::new(62.0, 24.0), false, Color32::GRAY).clicked() {
                                    self.renaming_playlist = false;
                                }
                            });
                        } else {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&name).size(26.0).strong().color(Color32::WHITE));
                                ui.add_space(8.0);
                                if ui::hardware_button(ui, "RENAME", Vec2::new(64.0, 22.0), false, Color32::LIGHT_GRAY).clicked() {
                                    self.rename_playlist_buf = name.clone();
                                    self.renaming_playlist = true;
                                }
                            });
                        }

                        ui.label(RichText::new(format!("{} tracks", track_count)).small().color(Color32::LIGHT_GRAY));
                        ui.add_space(8.0);

                        ui.horizontal_wrapped(|ui| {
                            if ui::hardware_button(ui, "+ ADD SONGS", Vec2::new(98.0, 24.0), self.add_songs_modal_open, SPOTIFY_EMERALD).clicked() {
                                self.add_songs_modal_open = !self.add_songs_modal_open;
                                self.add_songs_filter.clear();
                            }

                            if ui::hardware_button(ui, "+ FOLDER", Vec2::new(82.0, 24.0), false, WINAMP_CYAN).clicked() {
                                self.pending.push(Action::Import { folder: true, playlist: Some(p_idx) });
                            }

                            if ui::hardware_button(ui, "+ FILES", Vec2::new(72.0, 24.0), false, SPOTIFY_EMERALD).clicked() {
                                self.pending.push(Action::Import { folder: false, playlist: Some(p_idx) });
                            }

                            if ui::hardware_button(ui, "SET COVER", Vec2::new(88.0, 24.0), false, WINAMP_CYAN).clicked() {
                                if let Some(img) = rfd::FileDialog::new()
                                    .add_filter("Cover Image", &["png", "jpg", "jpeg"])
                                    .pick_file()
                                {
                                    // Covers are copied to a unique timestamped path, so no cache invalidation is needed.
                                    if let Ok(saved_path) = storage::import_playlist_cover(&img) {
                                        if let Some(pl) = self.playlists.get_mut(p_idx) {
                                            pl.cover_path = Some(saved_path);
                                        }
                                        self.persist_playlists();
                                        storage::trim_working_set();
                                    }
                                }
                            }

                            if ui::hardware_button(ui, "DELETE PLAYLIST", Vec2::new(124.0, 24.0), false, Color32::from_rgb(255, 110, 110)).clicked() {
                                self.playlists.remove(p_idx);
                                self.persist_playlists();
                                self.active_view = ActiveView::AllSongs;
                                self.add_songs_modal_open = false;
                                self.renaming_playlist = false;
                            }
                        });
                    });
                });
            });
        ui::paint_bevel(ui.painter(), resp.response.rect, false);
        ui.add_space(10.0);
    }
}
