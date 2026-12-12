use crate::ui::{self, SLATE_PANEL, SP_8, SP_12, SP_16, SPOTIFY_EMERALD};
use crate::{ActiveView, RustifyApp};
use eframe::egui::{self, Color32, RichText, Vec2};

const LIST_H: f32 = 360.0;

impl RustifyApp {
    /// Modal picker that toggles library tracks in/out of the active playlist.
    /// Dimmed backdrop; Esc, a backdrop click or DONE closes it.
    pub(crate) fn render_add_songs_modal(&mut self, ctx: &egui::Context) {
        let modal_id = egui::Id::new("add_songs_modal");
        // Evaluated every frame (open or not) so opening animates from 0; contents fade in via egui's Area.
        let fade = ctx.animate_bool_with_time(modal_id.with("fade"), self.add_songs_modal_open, ui::anim(ctx, 0.18));
        if !self.add_songs_modal_open {
            return;
        }
        let ActiveView::Playlist(p_idx) = self.active_view else {
            self.add_songs_modal_open = false;
            return;
        };

        let pl_name = self.playlists.get(p_idx).map(|p| p.name.clone()).unwrap_or_default();
        let mut changed = false;
        let mut done = false;

        let modal = egui::Modal::new(modal_id)
            .backdrop_color(Color32::from_black_alpha((150.0 * fade) as u8))
            .frame(egui::Frame::window(&ctx.style()).fill(SLATE_PANEL).inner_margin(SP_16))
            .show(ctx, |ui| {
                ui.set_width(480.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui::section_label(ui, "ADD SONGS TO");
                        ui.label(RichText::new(&pl_name).size(18.0).strong().color(Color32::WHITE));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui::hardware_button(ui, "DONE", Vec2::new(64.0, 26.0), true, SPOTIFY_EMERALD).clicked() {
                            done = true;
                        }
                    });
                });
                ui.add_space(SP_8);
                let filter_resp = ui.add(
                    egui::TextEdit::singleline(&mut self.add_songs_filter)
                        .hint_text("Search library tracks...")
                        .desired_width(f32::INFINITY)
                        .margin(Vec2::new(SP_8, 5.0)),
                );
                if ui.memory(|m| m.focused().is_none()) {
                    filter_resp.request_focus();
                }
                ui.add_space(SP_8);

                if self.tracks.is_empty() {
                    ui.allocate_ui(Vec2::new(ui.available_width(), LIST_H), |ui| {
                        ui.set_min_height(LIST_H);
                        ui.label(
                            RichText::new("No songs in library. Click '+ FOLDER' or '+ FILES' first.")
                                .color(Color32::GRAY),
                        );
                    });
                    return;
                }

                let filter = self.add_songs_filter.to_lowercase();
                // Constant height: never shrink to the filtered rows.
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .min_scrolled_height(LIST_H)
                    .max_height(LIST_H)
                    .show(ui, |ui| {
                    let mut shown = 0;
                    for track in &self.tracks {
                        if !filter.is_empty()
                            && !track.title.to_lowercase().contains(&filter)
                            && !track.artist.to_lowercase().contains(&filter)
                        {
                            continue;
                        }
                        shown += 1;
                        let Some(pl) = self.playlists.get_mut(p_idx) else {
                            break;
                        };
                        let already_added = pl.track_paths.contains(&track.path);

                        ui.horizontal(|ui| {
                            let btn_label = if already_added { "ADDED" } else { "+ ADD" };
                            let btn_color = if already_added { Color32::GRAY } else { SPOTIFY_EMERALD };

                            if ui::hardware_button(ui, btn_label, Vec2::new(62.0, 22.0), already_added, btn_color)
                                .on_hover_text(if already_added { "Click to remove" } else { "Add to playlist" })
                                .clicked()
                            {
                                if already_added {
                                    pl.track_paths.retain(|p| p != &track.path);
                                } else {
                                    pl.track_paths.push(track.path.clone());
                                }
                                changed = true;
                            }

                            ui.add_space(SP_12 * 0.5);
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(&track.title)
                                        .color(if already_added { SPOTIFY_EMERALD } else { Color32::WHITE }),
                                );
                                ui.label(
                                    RichText::new(format!("{} · {}", track.artist, track.formatted_duration()))
                                        .small()
                                        .color(Color32::GRAY),
                                );
                            });
                        });
                        ui.add_space(SP_8 * 0.5);
                    }
                    if shown == 0 {
                        ui.label(RichText::new(format!("No tracks match \"{}\".", self.add_songs_filter)).color(Color32::GRAY));
                    }
                });
            });

        if changed {
            self.persist_playlists();
        }
        if done || modal.should_close() {
            self.add_songs_modal_open = false;
        }
    }
}
