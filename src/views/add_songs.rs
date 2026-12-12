use crate::ui::{self, BEVEL_LIGHT, SLATE_PANEL, SPOTIFY_EMERALD};
use crate::{ActiveView, RustifyApp};
use eframe::egui::{self, Color32, RichText, Stroke, Vec2};

impl RustifyApp {
    /// Modal picker that toggles library tracks in/out of the active playlist.
    pub(crate) fn render_add_songs_modal(&mut self, ctx: &egui::Context) {
        if !self.add_songs_modal_open {
            return;
        }
        let ActiveView::Playlist(p_idx) = self.active_view else {
            self.add_songs_modal_open = false;
            return;
        };

        let mut open = true;
        let pl_name = self.playlists.get(p_idx).map(|p| p.name.to_uppercase()).unwrap_or_default();
        let mut changed = false;

        egui::Window::new(format!("ADD SONGS // {pl_name}"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_size([460.0, 380.0])
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(SLATE_PANEL)
                    .stroke(Stroke::new(1.5_f32, BEVEL_LIGHT))
                    .inner_margin(12.0),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Filter:").color(Color32::LIGHT_GRAY));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.add_songs_filter)
                            .hint_text("Search library tracks...")
                            .desired_width(280.0),
                    );
                });
                ui.separator();

                if self.tracks.is_empty() {
                    ui.label(
                        RichText::new("No songs in library. Click '+ FOLDER' or '+ FILES' first.")
                            .color(Color32::GRAY),
                    );
                    return;
                }

                let filter = self.add_songs_filter.to_lowercase();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for track in &self.tracks {
                        if !filter.is_empty()
                            && !track.title.to_lowercase().contains(&filter)
                            && !track.artist.to_lowercase().contains(&filter)
                        {
                            continue;
                        }
                        let Some(pl) = self.playlists.get_mut(p_idx) else {
                            break;
                        };
                        let already_added = pl.track_paths.contains(&track.path);

                        ui.horizontal(|ui| {
                            let btn_label = if already_added { "ADDED" } else { "+ ADD" };
                            let btn_color = if already_added { Color32::GRAY } else { SPOTIFY_EMERALD };

                            if ui::hardware_button(ui, btn_label, Vec2::new(62.0, 22.0), already_added, btn_color).clicked() {
                                if already_added {
                                    pl.track_paths.retain(|p| p != &track.path);
                                } else {
                                    pl.track_paths.push(track.path.clone());
                                }
                                changed = true;
                            }

                            ui.add_space(6.0);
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
                        ui.separator();
                    }
                });
            });

        if changed {
            self.persist_playlists();
        }
        self.add_songs_modal_open = open;
    }
}
