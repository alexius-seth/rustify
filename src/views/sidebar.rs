use crate::models::{PlaybackState, Playlist, Track};
use crate::ui::{self, ORANGE, PANEL, SP_4, SP_8, SP_12};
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
            .frame(egui::Frame::new().fill(PANEL).inner_margin(SP_12))
            .show(ctx, |ui| {
                let content_w = ui.available_width().min(256.0);
                ui.set_max_width(content_w);

                ui.horizontal(|ui| {
                    ui.label(RichText::new("RUSTIFY").monospace().strong().size(17.0).color(ORANGE));
                    ui.label(RichText::new("// 2.9").monospace().size(13.0).color(ui::TEXT_MUTED));
                });
                ui.add_space(SP_12);

                ui::section_label(ui, "LIBRARY");
                ui.add_space(SP_4);
                let count = self.tracks.len().to_string();
                let all = ui::nav_row(ui, "All Songs", &count, self.active_view == ActiveView::AllSongs, ORANGE);
                let stats = ui::nav_row(ui, "Listening Stats", "", self.active_view == ActiveView::Stats, ORANGE);
                // Row rects in selection-slot order: All Songs, Stats, then each playlist.
                let mut slots = vec![all.rect, stats.rect];
                if all.clicked() {
                    self.active_view = ActiveView::AllSongs;
                    self.search_query.clear();
                    self.renaming_playlist = false;
                }
                if stats.clicked() {
                    self.active_view = ActiveView::Stats;
                    self.renaming_playlist = false;
                }

                ui.add_space(SP_8);
                ui.horizontal(|ui| {
                    let half_w = (content_w - SP_4) * 0.5;
                    ui.spacing_mut().item_spacing.x = SP_4;
                    if ui::hardware_button(ui, "+ FOLDER", Vec2::new(half_w, 26.0), false, ORANGE).clicked() {
                        self.pending.push(Action::Import { folder: true, playlist: None });
                    }
                    if ui::hardware_button(ui, "+ FILES", Vec2::new(half_w, 26.0), false, ORANGE).clicked() {
                        self.pending.push(Action::Import { folder: false, playlist: None });
                    }
                });

                ui.add_space(SP_12 + SP_4);
                ui.horizontal(|ui| {
                    ui::section_label(ui, "PLAYLISTS");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui::hardware_button(ui, "+ NEW", Vec2::new(50.0, 20.0), self.creating_playlist, ORANGE)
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
                        if ui::hardware_button(ui, "OK", Vec2::new(38.0, 22.0), true, ORANGE).clicked() || submitted {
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
                let scroll = egui::ScrollArea::vertical()
                    .max_height(max_pl_height)
                    .show(ui, |ui| self.render_sidebar_playlists(ctx, ui, playback_state));
                slots.extend(scroll.inner);
                self.paint_selection_bar(ui, &slots, scroll.inner_rect);

                ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                    self.render_lcd(ui, content_w, playing, playback_state, elapsed);
                });
            });
    }

    /// Dark OLED strip: ghosted time, scrolling title, telemetry, spectrum.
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
            .fill(ui::OLED_BG)
            .inner_margin(SP_8 + 2.0)
            .show(ui, |ui| {
                ui.set_width((content_w - 20.0).max(120.0));
                ui.spacing_mut().item_spacing.y = SP_4;

                let title = playing
                    .map(|t| format!("{} - {}", t.artist, t.title))
                    .unwrap_or_else(|| "RUSTIFY  ·  NO TRACK LOADED".to_owned());
                ui::marquee(ui, &title, 13.0, ORANGE, time, playback_state == PlaybackState::Playing);

                // Fixed height: the 3-line telemetry is taller than the clock and must not spill upward.
                let row_w = ui.available_width();
                ui.allocate_ui_with_layout(Vec2::new(row_w, 40.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.set_min_size(Vec2::new(row_w, 40.0));
                    ui::lcd_readout(ui, &format_secs(elapsed.as_secs()), 24.0, ORANGE);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let kbps = playing.and_then(|t| t.bitrate_kbps).unwrap_or(0);
                        let khz = playing.and_then(|t| t.sample_rate_hz).unwrap_or(44100) as f32 / 1000.0;
                        ui.label(
                            RichText::new(format!("{kbps:>3} kbps\n{khz:.1} kHz\nRAM {:.1} MB", self.cached_ram_mb))
                                .monospace()
                                .size(9.5)
                                .color(ui::OLED_TEXT),
                        );
                    });
                });
                ui::draw_winamp_spectrum(ui, playback_state, elapsed.as_secs_f32(), &mut self.spectrum_peaks);
            });
        let rect = lcd_resp.response.rect;
        ui.painter().rect_stroke(rect, 2, Stroke::new(1.0_f32, ui::TEXT), egui::StrokeKind::Inside);
    }

    /// One 3 px accent bar that slides between the selected rows. The animated value is a
    /// slot index mapped onto this frame's row rects, so it eases between rows on selection
    /// change but tracks scrolling without lag.
    fn paint_selection_bar(&self, ui: &egui::Ui, slots: &[Rect], playlist_viewport: Rect) {
        let target = match self.active_view {
            ActiveView::AllSongs => 0,
            ActiveView::Stats => 1,
            ActiveView::Playlist(i) => 2 + i,
        }
        .min(slots.len().saturating_sub(1));
        // Eased (cubic_out) slide from wherever the bar was when the target changed.
        let ctx = ui.ctx();
        let id = egui::Id::new("sidebar_sel_slot");
        let target = target as f32;
        let (from, to, start) = ctx.data(|d| d.get_temp::<(f32, f32, f64)>(id)).unwrap_or((target, target, 0.0));
        let mut slot = from + (to - from) * ui::progress(ctx, start, ui::ANIM_SLIDE);
        if to != target {
            let now = ctx.input(|i| i.time);
            ctx.data_mut(|d| d.insert_temp(id, (slot, target, now)));
            ui::progress(ctx, now, ui::ANIM_SLIDE); // schedules the next frame
        }
        slot = slot.clamp(0.0, (slots.len() - 1) as f32);
        let (lo, frac) = (slot.floor() as usize, slot.fract());
        let hi = (lo + 1).min(slots.len() - 1);
        let rect = slots[lo].lerp_towards(&slots[hi], frac);

        let accent = match self.active_view {
            ActiveView::Stats => ORANGE,
            _ => ORANGE,
        };
        // Inside the playlist list, respect its scroll viewport.
        let clip = if slot >= 2.0 { playlist_viewport } else { ui.clip_rect() };
        ui.painter()
            .with_clip_rect(clip)
            .rect_filled(Rect::from_min_size(rect.min, Vec2::new(3.0, rect.height())), 1, accent);
    }

    /// Returns each row's rect, for the sliding selection bar.
    fn render_sidebar_playlists(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, playback_state: PlaybackState) -> Vec<Rect> {
        let row_w = ui.available_width();
        let time = ui.input(|i| i.time);
        let mut rects = Vec::with_capacity(self.playlists.len());

        for p_idx in 0..self.playlists.len() {
            let pl = &self.playlists[p_idx];
            let selected = self.active_view == ActiveView::Playlist(p_idx);
            let thumb = self.thumbs.playlist_thumb(ctx, pl);
            let is_playing_here = self.playing_path.as_ref().is_some_and(|p| pl.track_paths.contains(p));

            let (rect, response) = ui.allocate_exact_size(Vec2::new(row_w, THUMB + SP_8), Sense::click());
            response.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, selected, &pl.name));
            ui::paint_row_bg(ui, &response, selected);
            rects.push(rect);
            let painter = ui.painter();

            let img_rect = Rect::from_min_size(egui::pos2(rect.left() + SP_8, rect.center().y - THUMB * 0.5), Vec2::splat(THUMB));
            match thumb {
                Some(art) => {
                    painter.image(art.tex.id(), img_rect, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                }
                None => {
                    painter.rect_filled(img_rect, 2, ui::CARD);
                    let initial = pl.name.chars().next().unwrap_or('#').to_uppercase().to_string();
                    painter.text(img_rect.center(), egui::Align2::CENTER_CENTER, initial, egui::FontId::monospace(16.0), ORANGE);
                }
            }
            ui::paint_bevel(painter, img_rect, false);

            let text_left = img_rect.right() + SP_8 + 2.0;
            let trailing_w = if is_playing_here { 18.0 } else { 0.0 };
            let max_text_w = (rect.right() - text_left - trailing_w - SP_4).max(20.0);
            let title_color = if is_playing_here {
                ORANGE
            } else if selected || response.hovered() {
                ui::TEXT
            } else {
                ui::TEXT_MUTED
            };

            let mut job = egui::text::LayoutJob::simple_singleline(pl.name.clone(), egui::FontId::proportional(14.0), title_color);
            job.wrap = egui::text::TextWrapping::truncate_at_width(max_text_w);
            painter.galley(egui::pos2(text_left, rect.center().y - 17.0), painter.layout_job(job), title_color);
            painter.text(
                egui::pos2(text_left, rect.center().y + 9.0),
                egui::Align2::LEFT_CENTER,
                format!("{} tracks", pl.track_paths.len()),
                egui::FontId::monospace(10.5),
                ui::TEXT_MUTED,
            );

            if is_playing_here {
                let eq = Rect::from_min_size(egui::pos2(rect.right() - 16.0, rect.center().y - 6.0), Vec2::new(11.0, 12.0));
                ui::paint_eq_glyph(painter, eq, time, playback_state == PlaybackState::Playing, ORANGE);
            }
            ui::paint_focus(ui, &response, 3);

            if response.clicked() {
                self.active_view = ActiveView::Playlist(p_idx);
                self.renaming_playlist = false;
            }
            ui.add_space(2.0);
        }
        rects
    }
}
