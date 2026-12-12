use crate::ui::{self, CHARCOAL_BG, DANGER, PHOSPHOR_GREEN, RADIUS_SOFT, SLATE_PANEL, SP_4, SP_8, SP_12, SP_16, SPOTIFY_EMERALD, WINAMP_CYAN};
use crate::{Action, ActiveView, Art, RustifyApp, format_secs, storage};
use eframe::egui::{self, Color32, RichText, Sense, Shape, Stroke, Vec2};

const COVER: f32 = 132.0;

impl RustifyApp {
    /// Playlist header: ambient gradient, cover/collage, name, play and management actions.
    pub(crate) fn render_playlist_banner(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, p_idx: usize) {
        let Some(playlist) = self.playlists.get(p_idx) else {
            return;
        };
        let name = playlist.name.clone();
        let track_count = playlist.track_paths.len();
        let total_secs: u64 = playlist
            .track_paths
            .iter()
            .filter_map(|p| self.track_index.get(p).map(|&i| self.tracks[i].duration_secs))
            .sum();

        let custom = playlist.cover_path.as_deref().and_then(|p| self.thumbs.image_file(ctx, p));
        let mut collage: Vec<Art> = Vec::new();
        if custom.is_none() {
            for t_path in &playlist.track_paths {
                if collage.len() >= 4 {
                    break;
                }
                if let Some(art) = self.thumbs.track_art(ctx, t_path) {
                    if !collage.iter().any(|c| c.tex.id() == art.tex.id()) {
                        collage.push(art);
                    }
                }
            }
        }
        let tint = custom.as_ref().or(collage.first()).map(|a| a.tint).unwrap_or(SLATE_PANEL);

        // Reserve the background slot first so the gradient sits behind the content.
        let bg_slot = ui.painter().add(Shape::Noop);
        let resp = egui::Frame::new().inner_margin(SP_16).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let shadow = egui::epaint::Shadow {
                    offset: [0, 6],
                    blur: 18,
                    spread: 0,
                    color: Color32::from_black_alpha(150),
                };
                egui::Frame::new().shadow(shadow).show(ui, |ui| {
                    if let Some(art) = &custom {
                        ui.image((art.tex.id(), Vec2::splat(COVER)));
                    } else if collage.len() >= 4 {
                        ui.spacing_mut().item_spacing = Vec2::ZERO;
                        ui.vertical(|ui| {
                            for pair in collage.chunks(2) {
                                ui.horizontal(|ui| {
                                    for art in pair {
                                        ui.image((art.tex.id(), Vec2::splat(COVER * 0.5)));
                                    }
                                });
                            }
                        });
                    } else if let Some(art) = collage.first() {
                        ui.image((art.tex.id(), Vec2::splat(COVER)));
                    } else {
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(COVER), Sense::hover());
                        ui.painter().rect_filled(rect, 1.0_f32, Color32::BLACK);
                        ui.painter().rect_stroke(rect, 1.0_f32, Stroke::new(1.0_f32, WINAMP_CYAN), egui::StrokeKind::Inside);
                        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "PLAYLIST", egui::FontId::monospace(12.0), PHOSPHOR_GREEN);
                    }
                });

                ui.add_space(SP_16 + SP_4);

                ui.vertical(|ui| {
                    ui.add_space(SP_8);
                    ui::section_label(ui, "PLAYLIST");

                    if self.renaming_playlist {
                        ui.horizontal(|ui| {
                            let resp = ui.add(egui::TextEdit::singleline(&mut self.rename_playlist_buf).desired_width(240.0).font(egui::TextStyle::Heading));
                            let submitted = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            if ui::hardware_button(ui, "SAVE", Vec2::new(54.0, 24.0), true, SPOTIFY_EMERALD).clicked() || submitted {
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
                        ui.add(egui::Label::new(RichText::new(&name).size(30.0).strong().color(Color32::WHITE)).truncate());
                    }

                    ui.label(
                        RichText::new(format!("{track_count} tracks · {}", format_secs(total_secs)))
                            .monospace()
                            .size(11.0)
                            .color(Color32::LIGHT_GRAY),
                    );
                    ui.add_space(SP_12);

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = SP_8;
                        let enabled = track_count > 0;
                        if ui.add_enabled_ui(enabled, |ui| ui::round_play_button(ui, 44.0, false)).inner.on_hover_text("Play from track 1").clicked() {
                            self.pending.push(Action::PlayFirst);
                        }
                        ui.add_space(SP_4);

                        if ui::hardware_button(ui, "+ ADD SONGS", Vec2::new(98.0, 26.0), self.add_songs_modal_open, SPOTIFY_EMERALD).clicked() {
                            self.add_songs_modal_open = !self.add_songs_modal_open;
                            self.add_songs_filter.clear();
                        }
                        if ui::hardware_button(ui, "+ FOLDER", Vec2::new(78.0, 26.0), false, WINAMP_CYAN).clicked() {
                            self.pending.push(Action::Import { folder: true, playlist: Some(p_idx) });
                        }
                        if ui::hardware_button(ui, "+ FILES", Vec2::new(70.0, 26.0), false, SPOTIFY_EMERALD).clicked() {
                            self.pending.push(Action::Import { folder: false, playlist: Some(p_idx) });
                        }

                        ui.menu_button(RichText::new(" ••• ").strong().size(15.0), |ui| {
                            if ui.button("Rename").clicked() {
                                self.rename_playlist_buf = name.clone();
                                self.renaming_playlist = true;
                                ui.close_menu();
                            }
                            if ui.button("Set Cover Image…").clicked() {
                                ui.close_menu();
                                if let Some(img) = rfd::FileDialog::new().add_filter("Cover Image", &["png", "jpg", "jpeg"]).pick_file() {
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
                            ui.separator();
                            if ui.button(RichText::new("Delete Playlist…").color(DANGER)).clicked() {
                                self.confirm_delete = Some(p_idx);
                                ui.close_menu();
                            }
                        })
                        .response
                        .on_hover_text("More options");
                    });
                });
            });
        });

        let rect = resp.response.rect;
        ui.painter().set(bg_slot, ui::gradient_shape(rect, tint.gamma_multiply(0.45), CHARCOAL_BG, false));
        ui.painter().rect_stroke(rect, RADIUS_SOFT, Stroke::new(1.0_f32, tint.gamma_multiply(0.25)), egui::StrokeKind::Inside);
        ui.add_space(SP_12);
    }

    /// Confirmation modal for deleting a playlist (tracks stay in the library).
    pub(crate) fn render_delete_confirm(&mut self, ctx: &egui::Context) {
        let modal_id = egui::Id::new("confirm_delete_playlist");
        let fade = ctx.animate_bool_with_time(modal_id.with("fade"), self.confirm_delete.is_some(), ui::anim(ctx, 0.18));
        let Some(p_idx) = self.confirm_delete else {
            return;
        };
        let Some(name) = self.playlists.get(p_idx).map(|p| p.name.clone()) else {
            self.confirm_delete = None;
            return;
        };

        let mut confirmed = false;
        let mut cancelled = false;
        let modal = egui::Modal::new(modal_id)
            .backdrop_color(Color32::from_black_alpha((150.0 * fade) as u8))
            .frame(egui::Frame::window(&ctx.style()).fill(SLATE_PANEL).inner_margin(SP_16))
            .show(ctx, |ui| {
                ui.set_width(340.0);
                ui.label(RichText::new("DELETE PLAYLIST").monospace().strong().color(DANGER));
                ui.add_space(SP_8);
                ui.label(RichText::new(format!("Delete \"{name}\"?")).size(16.0).color(Color32::WHITE));
                ui.label(RichText::new("Its songs stay in your library and on disk.").color(Color32::LIGHT_GRAY));
                ui.add_space(SP_16);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui::hardware_button(ui, "DELETE", Vec2::new(76.0, 26.0), false, DANGER).clicked() {
                        confirmed = true;
                    }
                    let cancel = ui::hardware_button(ui, "CANCEL", Vec2::new(76.0, 26.0), false, Color32::LIGHT_GRAY);
                    if ui.memory(|m| m.focused().is_none()) {
                        cancel.request_focus(); // safe default for Enter
                    }
                    if cancel.clicked() {
                        cancelled = true;
                    }
                });
            });

        if confirmed {
            self.playlists.remove(p_idx);
            self.persist_playlists();
            self.active_view = ActiveView::AllSongs;
            self.add_songs_modal_open = false;
            self.renaming_playlist = false;
            self.confirm_delete = None;
        } else if cancelled || modal.should_close() {
            self.confirm_delete = None;
        }
    }
}
