use crate::models::ListenTracker;
use crate::ui::{self, DANGER, PHOSPHOR_GREEN, RADIUS_SOFT, SLATE_PANEL, SP_4, SP_8, SP_12, SP_16, SPOTIFY_EMERALD, WINAMP_CYAN};
use crate::{Action, RustifyApp, StatsCache, storage};
use eframe::egui::{self, Color32, Rect, RichText, Sense, Vec2};
use std::collections::HashMap;

/// One ranked row: rank, label, a bar sized against the leader, and a stat readout.
/// Returns true when a clickable row is clicked.
fn rank_row(ui: &mut egui::Ui, rank: usize, label: &str, plays: u64, secs: u64, max_plays: u64, accent: Color32, clickable: bool) -> bool {
    let sense = if clickable { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), sense);
    let painter = ui.painter();
    let hovered = clickable && resp.hovered();

    let frac = plays as f32 / max_plays.max(1) as f32;
    let bar = Rect::from_min_size(rect.min, Vec2::new(rect.width() * frac, rect.height()));
    painter.rect_filled(bar, 3, accent.gamma_multiply(if hovered { 0.28 } else { 0.14 }));

    let rank_x = rect.left() + SP_8;
    if hovered {
        let c = egui::pos2(rank_x + 6.0, rect.center().y);
        ui::paint_icon(painter, Rect::from_center_size(c, Vec2::splat(18.0)), ui::Icon::Play, Color32::WHITE);
    } else {
        painter.text(egui::pos2(rank_x, rect.center().y), egui::Align2::LEFT_CENTER, format!("{rank:>2}"), egui::FontId::monospace(12.0), accent);
    }

    let stat = format!("{plays} plays · {}m", secs / 60);
    let stat_galley = painter.layout_no_wrap(stat, egui::FontId::monospace(11.0), Color32::LIGHT_GRAY);
    let stat_w = stat_galley.size().x;
    painter.galley(egui::pos2(rect.right() - SP_8 - stat_w, rect.center().y - stat_galley.size().y * 0.5), stat_galley, Color32::LIGHT_GRAY);

    let text_left = rank_x + 28.0;
    let mut job = egui::text::LayoutJob::simple_singleline(label.to_owned(), egui::FontId::proportional(14.0), Color32::WHITE);
    job.wrap = egui::text::TextWrapping::truncate_at_width((rect.right() - text_left - stat_w - SP_16).max(20.0));
    let galley = painter.layout_job(job);
    painter.galley(egui::pos2(text_left, rect.center().y - galley.size().y * 0.5), galley, Color32::WHITE);

    ui.add_space(2.0);
    resp.clicked()
}

impl RustifyApp {
    fn refresh_stats_cache(&mut self) {
        let m = &self.listen.metrics;
        let key = (self.data_gen, m.total_plays, m.total_seconds_listened);
        if self.stats_cache.as_ref().is_some_and(|c| c.key == key) {
            return;
        }

        let mut tracks: Vec<(usize, u64, u64)> = self
            .tracks
            .iter()
            .enumerate()
            .filter_map(|(i, t)| {
                let tm = m.per_track.get(&t.path)?;
                (tm.play_count > 0 || tm.seconds_listened > 0).then_some((i, tm.play_count, tm.seconds_listened))
            })
            .collect();
        tracks.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.2.cmp(&a.2)));

        let mut by_artist: HashMap<&str, (u64, u64)> = HashMap::new();
        for &(i, plays, secs) in &tracks {
            let e = by_artist.entry(self.tracks[i].artist.as_str()).or_default();
            e.0 += plays;
            e.1 += secs;
        }
        let mut artists: Vec<(String, u64, u64)> = by_artist.into_iter().map(|(a, (p, s))| (a.to_owned(), p, s)).collect();
        artists.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.2.cmp(&a.2)));

        self.stats_cache = Some(StatsCache { key, tracks, artists });
    }

    /// Offline listening metrics: LCD KPI cards, top tracks, top artists.
    pub(crate) fn render_stats_view(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui::section_label(ui, "OFFLINE LISTENING METRICS");
                ui.label(RichText::new("Your stats").size(26.0).strong().color(Color32::WHITE));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui::hardware_button(ui, "RESET STATS", Vec2::new(96.0, 24.0), false, DANGER).clicked() {
                    self.listen = ListenTracker::default();
                    storage::save_metrics(&self.listen.metrics);
                }
            });
        });
        ui.add_space(SP_16);

        self.refresh_stats_cache();
        let metrics = &self.listen.metrics;
        let session = self.listen.session_secs;

        ui.columns(4, |cols| {
            let cards = [
                ("TOTAL PLAYS", format!("{}", metrics.total_plays), SPOTIFY_EMERALD),
                ("ALL-TIME", format!("{} min", metrics.total_seconds_listened / 60), WINAMP_CYAN),
                ("THIS SESSION", format!("{:02}:{:02}", session / 60, session % 60), PHOSPHOR_GREEN),
                ("ENGINE RAM", format!("{:.1} MB", self.cached_ram_mb), Color32::WHITE),
            ];
            for (col, (label, val, accent)) in cols.iter_mut().zip(cards) {
                let card = egui::Frame::new().fill(Color32::BLACK).inner_margin(SP_12).show(col, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(label).monospace().size(10.0).extra_letter_spacing(1.0).color(Color32::GRAY));
                    ui.add_space(SP_4);
                    ui::lcd_readout(ui, &val, 22.0, accent);
                });
                ui::paint_scanlines(col.painter(), card.response.rect.shrink(1.0));
                ui::paint_bevel(col.painter(), card.response.rect, true);
            }
        });

        ui.add_space(SP_16);

        let Some(cache) = &self.stats_cache else {
            return;
        };
        let mut play_clicked = None;

        ui.columns(2, |cols| {
            let panel = |ui: &mut egui::Ui, title: &str, accent: Color32, body: &mut dyn FnMut(&mut egui::Ui)| {
                egui::Frame::new()
                    .fill(SLATE_PANEL)
                    .corner_radius(RADIUS_SOFT)
                    .inner_margin(SP_12)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(title).monospace().strong().color(accent));
                        ui.add_space(SP_8);
                        body(ui);
                    });
            };

            panel(&mut cols[0], "TOP TRACKS", SPOTIFY_EMERALD, &mut |ui| {
                if cache.tracks.is_empty() {
                    ui.label(RichText::new("Play a song for 10+ seconds to record plays.").color(Color32::GRAY));
                    return;
                }
                let max = cache.tracks[0].1;
                for (rank, &(i, plays, secs)) in cache.tracks.iter().take(10).enumerate() {
                    let t = &self.tracks[i];
                    if rank_row(ui, rank + 1, &t.title, plays, secs, max, SPOTIFY_EMERALD, true) {
                        play_clicked = Some(t.path.clone());
                    }
                }
            });

            panel(&mut cols[1], "TOP ARTISTS", WINAMP_CYAN, &mut |ui| {
                if cache.artists.is_empty() {
                    ui.label(RichText::new("No artist metrics recorded yet.").color(Color32::GRAY));
                    return;
                }
                let max = cache.artists[0].1;
                for (rank, (artist, plays, secs)) in cache.artists.iter().take(10).enumerate() {
                    rank_row(ui, rank + 1, artist, *plays, *secs, max, WINAMP_CYAN, false);
                }
            });
        });

        if let Some(path) = play_clicked {
            self.pending.push(Action::Play(path));
        }
    }
}
