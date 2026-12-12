use crate::ui::{self, SPOTIFY_EMERALD, WINAMP_CYAN};
use crate::{Action, ActiveView, RustifyApp, SortColumn};
use eframe::egui::{self, Color32, RichText, Sense, Vec2};
use egui_extras::{Column, TableBuilder};

impl RustifyApp {
    fn toggle_sort(&mut self, col: SortColumn) {
        if self.sort_col == col {
            if self.sort_asc {
                self.sort_asc = false;
            } else {
                self.sort_col = SortColumn::DefaultOrder;
                self.sort_asc = true;
            }
        } else {
            self.sort_col = col;
            self.sort_asc = true;
        }
    }

    fn sort_header_label(&self, title: &str, col: SortColumn) -> String {
        match (self.sort_col == col, self.sort_asc) {
            (true, true) => format!("{title} ^"),
            (true, false) => format!("{title} v"),
            (false, _) => title.to_string(),
        }
    }

    /// Search bar + sortable, virtualized track table for All Songs / a playlist.
    pub(crate) fn render_track_table(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Search:").color(Color32::LIGHT_GRAY));
            let search_resp = ui.add(
                egui::TextEdit::singleline(&mut self.search_query)
                    .hint_text("Filter by title, artist, or album... (Ctrl+F)")
                    .desired_width(340.0),
            );
            if self.focus_search_next_frame {
                search_resp.request_focus();
                self.focus_search_next_frame = false;
            }

            if self.sort_col != SortColumn::DefaultOrder {
                ui.add_space(12.0);
                if ui::hardware_button(ui, "RESET SORT", Vec2::new(86.0, 22.0), false, WINAMP_CYAN).clicked() {
                    self.sort_col = SortColumn::DefaultOrder;
                    self.sort_asc = true;
                }
            }
        });
        ui.add_space(6.0);
        ui.separator();

        self.refresh_view();

        if self.view_cache.queue.is_empty() {
            ui.centered_and_justified(|ui| {
                let msg = match self.active_view {
                    ActiveView::AllSongs | ActiveView::Stats => {
                        "Your library is empty.\nClick '+ FOLDER' or '+ FILES' in the sidebar to import local music."
                    }
                    ActiveView::Playlist(_) => {
                        "This playlist has no songs yet.\nClick '+ ADD SONGS', '+ FOLDER', or '+ FILES' above."
                    }
                };
                ui.label(RichText::new(msg).color(Color32::GRAY));
            });
            return;
        }

        let mut sort_clicked: Option<SortColumn> = None;
        let headers = [
            (self.sort_header_label("TITLE", SortColumn::Title), SortColumn::Title),
            (self.sort_header_label("ARTIST", SortColumn::Artist), SortColumn::Artist),
            (self.sort_header_label("ALBUM", SortColumn::Album), SortColumn::Album),
            (self.sort_header_label("TIME", SortColumn::Duration), SortColumn::Duration),
        ];
        let row_count = self.view_cache.filtered.len();

        TableBuilder::new(ui)
            .striped(true)
            .resizable(false)
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
            .column(Column::exact(36.0))
            .column(Column::remainder().at_least(220.0))
            .column(Column::initial(160.0).at_least(110.0))
            .column(Column::initial(160.0).at_least(110.0))
            .column(Column::exact(68.0))
            .column(Column::exact(104.0))
            .header(26.0, |mut header| {
                header.col(|ui| {
                    ui.label(RichText::new("#").monospace().strong().color(Color32::GRAY));
                });
                for (label, col) in &headers {
                    header.col(|ui| {
                        let color = if self.sort_col == *col { SPOTIFY_EMERALD } else { Color32::GRAY };
                        let mut text = RichText::new(label).strong().color(color);
                        if *col == SortColumn::Duration {
                            text = text.monospace();
                        }
                        if ui.add(egui::Label::new(text).sense(Sense::click())).clicked() {
                            sort_clicked = Some(*col);
                        }
                    });
                }
                header.col(|ui| {
                    ui.label(RichText::new("ACTION").strong().color(Color32::GRAY));
                });
            })
            .body(|body| {
                body.rows(30.0, row_count, |mut row| {
                    let row_idx = row.index();
                    let track = &self.tracks[self.view_cache.filtered[row_idx]];
                    let is_selected = self.selected_track_path.as_ref() == Some(&track.path);
                    let title_color = if is_selected { SPOTIFY_EMERALD } else { Color32::WHITE };
                    row.set_selected(is_selected);

                    row.col(|ui| {
                        let idx_text = if is_selected {
                            RichText::new(">").monospace().strong().color(SPOTIFY_EMERALD)
                        } else {
                            RichText::new(format!("{}", row_idx + 1)).monospace().color(Color32::GRAY)
                        };
                        ui.label(idx_text);
                    });

                    row.col(|ui| {
                        let title_resp = ui.add(
                            egui::Label::new(RichText::new(&track.title).color(title_color))
                                .truncate()
                                .sense(Sense::click()),
                        );
                        if title_resp.clicked() {
                            self.pending.push(Action::Play(track.path.clone()));
                        }
                        title_resp.context_menu(|ui| {
                            if ui.button("Play Now").clicked() {
                                self.pending.push(Action::Play(track.path.clone()));
                                ui.close_menu();
                            }
                            if ui.button("Edit Tags & Cover").clicked() {
                                self.pending.push(Action::Edit(track.path.clone()));
                                ui.close_menu();
                            }
                            if !self.playlists.is_empty() {
                                ui.separator();
                                for (p_i, pl) in self.playlists.iter().enumerate() {
                                    if ui.button(format!("Add to '{}'", pl.name)).clicked() {
                                        self.pending.push(Action::AddToPlaylist(p_i, track.path.clone()));
                                        ui.close_menu();
                                    }
                                }
                            }
                            ui.separator();
                            if ui.button("Remove from Library").clicked() {
                                self.pending.push(Action::RemoveFromLibrary(track.path.clone()));
                                ui.close_menu();
                            }
                        });
                    });

                    row.col(|ui| {
                        ui.add(egui::Label::new(RichText::new(&track.artist).color(Color32::LIGHT_GRAY)).truncate());
                    });

                    row.col(|ui| {
                        ui.add(egui::Label::new(RichText::new(&track.album).color(Color32::GRAY)).truncate());
                    });

                    row.col(|ui| {
                        ui.label(RichText::new(track.formatted_duration()).monospace().color(Color32::LIGHT_GRAY));
                    });

                    row.col(|ui| match self.active_view {
                        ActiveView::AllSongs | ActiveView::Stats => {
                            if !self.playlists.is_empty() {
                                ui.menu_button(RichText::new("+ PL").monospace().small(), |ui| {
                                    for (p_i, pl) in self.playlists.iter().enumerate() {
                                        if ui.button(&pl.name).clicked() {
                                            self.pending.push(Action::AddToPlaylist(p_i, track.path.clone()));
                                            ui.close_menu();
                                        }
                                    }
                                });
                            }
                            if ui::hardware_button(ui, "DEL", Vec2::new(36.0, 22.0), false, Color32::from_rgb(255, 110, 110))
                                .on_hover_text("Remove from Rustify library (keeps file on disk)")
                                .clicked()
                            {
                                self.pending.push(Action::RemoveFromLibrary(track.path.clone()));
                            }
                        }
                        ActiveView::Playlist(p_idx) => {
                            if ui::hardware_button(ui, "REMOVE", Vec2::new(62.0, 22.0), false, Color32::from_rgb(255, 110, 110)).clicked() {
                                self.pending.push(Action::RemoveFromPlaylist(p_idx, track.path.clone()));
                            }
                        }
                    });
                });
            });

        if let Some(col) = sort_clicked {
            self.toggle_sort(col);
        }
    }
}
