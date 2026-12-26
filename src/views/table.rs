use crate::models::PlaybackState;
use crate::ui::{self, DANGER, ROW_HOVER_BG, SELECT_BG, SP_8, SP_12, ORANGE};
use crate::{Action, ActiveView, RustifyApp, SortColumn};
use eframe::egui::{self, RichText, Sense, Shape, Stroke, Vec2};
use egui_extras::{Column, TableBuilder};

/// Header label with a painted ▲/▼ when it is the active sort column.
fn sort_header(ui: &mut egui::Ui, label: &str, sort: Option<bool>) -> egui::Response {
    let color = if sort.is_some() { ORANGE } else { ui::TEXT_MUTED };
    let resp = ui.add(
        egui::Label::new(RichText::new(label).monospace().size(10.5).extra_letter_spacing(1.0).color(color))
            .sense(Sense::click()),
    );
    if let Some(asc) = sort {
        let c = egui::pos2(resp.rect.right() + 8.0, resp.rect.center().y);
        let (tip, base) = if asc { (-3.5, 2.5) } else { (3.5, -2.5) };
        ui.painter().add(Shape::convex_polygon(
            vec![c + Vec2::new(0.0, tip), c + Vec2::new(4.0, base), c + Vec2::new(-4.0, base)],
            color,
            Stroke::NONE,
        ));
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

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

    /// Search bar + sortable, virtualized track table for All Songs / a playlist.
    /// Click selects, double-click (or Enter) plays.
    pub(crate) fn render_track_table(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let search_resp = ui.add(
                egui::TextEdit::singleline(&mut self.search_query)
                    .hint_text("Search title, artist, album   (Ctrl+F)")
                    .desired_width(340.0)
                    .margin(Vec2::new(SP_8, 5.0)),
            );
            if self.focus_search_next_frame {
                search_resp.request_focus();
                self.focus_search_next_frame = false;
            }

            if self.sort_col != SortColumn::DefaultOrder {
                ui.add_space(SP_12);
                if ui::hardware_button(ui, "RESET SORT", Vec2::new(86.0, 22.0), false, ORANGE).clicked() {
                    self.sort_col = SortColumn::DefaultOrder;
                    self.sort_asc = true;
                }
            }
        });
        ui.add_space(SP_8);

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
                ui.label(RichText::new(msg).color(ui::TEXT_MUTED));
            });
            return;
        }
        if self.view_cache.filtered.is_empty() {
            ui.add_space(SP_12);
            ui.label(RichText::new(format!("No tracks match \"{}\".", self.search_query)).color(ui::TEXT_MUTED));
            return;
        }

        let mut sort_clicked: Option<SortColumn> = None;
        let headers = [
            ("TITLE", SortColumn::Title),
            ("ARTIST", SortColumn::Artist),
            ("ALBUM", SortColumn::Album),
            ("TIME", SortColumn::Duration),
        ];
        let row_count = self.view_cache.filtered.len();
        let time = ui.input(|i| i.time);
        let is_playing = self.playback_state() == PlaybackState::Playing;

        // Row highlight colors come from these visuals; keep them light so dark/orange text stays readable.
        ui.visuals_mut().selection.bg_fill = SELECT_BG;
        ui.visuals_mut().widgets.hovered.bg_fill = ROW_HOVER_BG;

        TableBuilder::new(ui)
            .striped(false)
            .resizable(false)
            .sense(Sense::click())
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
            .column(Column::exact(40.0))
            .column(Column::remainder().at_least(220.0))
            .column(Column::initial(160.0).at_least(110.0))
            .column(Column::initial(160.0).at_least(110.0))
            .column(Column::exact(68.0))
            .column(Column::exact(104.0))
            .header(28.0, |mut header| {
                header.col(|ui| {
                    ui.label(RichText::new("#").monospace().size(10.5).color(ui::TEXT_MUTED));
                });
                for (label, col) in headers {
                    header.col(|ui| {
                        let sort = (self.sort_col == col).then_some(self.sort_asc);
                        if sort_header(ui, label, sort).clicked() {
                            sort_clicked = Some(col);
                        }
                    });
                }
                header.col(|_| {});
            })
            .body(|body| {
                body.rows(32.0, row_count, |mut row| {
                    let row_idx = row.index();
                    let track = &self.tracks[self.view_cache.filtered[row_idx]];
                    let is_selected = self.selected_track_path.as_ref() == Some(&track.path);
                    let is_current = self.playing_path.as_ref() == Some(&track.path);
                    row.set_selected(is_selected);

                    row.col(|ui| {
                        if is_current {
                            let (rect, _) = ui.allocate_exact_size(Vec2::new(14.0, 14.0), Sense::hover());
                            ui::paint_eq_glyph(ui.painter(), rect, time, is_playing, ORANGE);
                        } else {
                            ui.label(RichText::new(format!("{}", row_idx + 1)).monospace().color(ui::TEXT_MUTED));
                        }
                    });

                    row.col(|ui| {
                        let color = if is_current { ORANGE } else { ui::TEXT };
                        ui.add(egui::Label::new(RichText::new(&track.title).size(14.0).color(color)).truncate().selectable(false));
                    });
                    row.col(|ui| {
                        ui.add(egui::Label::new(RichText::new(&track.artist).color(ui::TEXT_MUTED)).truncate().selectable(false));
                    });
                    row.col(|ui| {
                        ui.add(egui::Label::new(RichText::new(&track.album).color(ui::TEXT_MUTED)).truncate().selectable(false));
                    });
                    row.col(|ui| {
                        ui.label(RichText::new(track.formatted_duration()).monospace().color(ui::TEXT_MUTED));
                    });

                    // Row actions appear only on hover/selection to keep the list calm. They are always
                    // laid out and only hidden: a cell whose size depends on hover changes the row's hit
                    // area, which flips hover every frame and makes egui repaint forever.
                    let show_actions = is_selected || row.response().hovered();
                    row.col(|ui| {
                        let builder = if show_actions { egui::UiBuilder::new() } else { egui::UiBuilder::new().invisible() };
                        ui.scope_builder(builder, |ui| match self.active_view {
                            ActiveView::AllSongs | ActiveView::Stats => {
                                if !self.playlists.is_empty() {
                                    ui.menu_button(RichText::new("+ PL").monospace().small(), |ui| {
                                        for (p_i, pl) in self.playlists.iter().enumerate() {
                                            if ui.button(&pl.name).clicked() {
                                                self.pending.push(Action::AddToPlaylist(p_i, track.path.clone()));
                                                ui.close_menu();
                                            }
                                        }
                                    })
                                    .response
                                    .on_hover_text("Add to playlist");
                                }
                                if ui::hardware_button(ui, "DEL", Vec2::new(36.0, 22.0), false, DANGER)
                                    .on_hover_text("Remove from Rustify library (keeps file on disk)")
                                    .clicked()
                                {
                                    self.pending.push(Action::RemoveFromLibrary(track.path.clone()));
                                }
                            }
                            ActiveView::Playlist(p_idx) => {
                                if ui::hardware_button(ui, "REMOVE", Vec2::new(62.0, 22.0), false, DANGER).clicked() {
                                    self.pending.push(Action::RemoveFromPlaylist(p_idx, track.path.clone()));
                                }
                            }
                        });
                    });

                    let resp = row.response();
                    if resp.double_clicked() {
                        self.pending.push(Action::Play(track.path.clone()));
                    } else if resp.clicked() {
                        self.pending.push(Action::Select(track.path.clone()));
                    }
                    resp.context_menu(|ui| {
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
            });

        if let Some(col) = sort_clicked {
            self.toggle_sort(col);
        }
    }
}
