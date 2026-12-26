use crate::models::ListenTracker;
use crate::ui::{self, DANGER, ORANGE, RADIUS_SOFT, SP_4, SP_8, SP_12, SP_16};
use crate::{Action, RustifyApp, StatsCache, storage};
use eframe::egui::{self, Color32, Rect, RichText, Sense, Vec2};
use std::collections::HashMap;

/// One ranked row: rank, label, a bar sized against the leader, and a stat readout.
/// Returns true when a clickable row is clicked.
/// `fill` is the bar length as a fraction of the row (already scaled by the entry animation).
fn rank_row(ui: &mut egui::Ui, rank: usize, label: &str, plays: u64, secs: u64, fill: f32, accent: Color32, clickable: bool) -> bool {
    let sense = if clickable { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), sense);
    let hover = if clickable { ui::hover_t(ui, &resp) } else { 0.0 };
    let hovered = clickable && resp.hovered();
    let painter = ui.painter();

    let bar = Rect::from_min_size(rect.min, Vec2::new(rect.width() * fill, rect.height()));
    painter.rect_filled(bar, 2, accent.gamma_multiply(0.22 + 0.14 * hover));

    let rank_x = rect.left() + SP_8;
    if hovered {
        let c = egui::pos2(rank_x + 6.0, rect.center().y);
        ui::paint_icon(painter, Rect::from_center_size(c, Vec2::splat(18.0)), ui::Icon::Play, ui::TEXT);
    } else {
        painter.text(egui::pos2(rank_x, rect.center().y), egui::Align2::LEFT_CENTER, format!("{rank:>2}"), egui::FontId::monospace(12.0), accent);
    }

    let stat = format!("{plays} plays · {}m", secs / 60);
    let stat_galley = painter.layout_no_wrap(stat, egui::FontId::monospace(11.0), ui::TEXT_MUTED);
    let stat_w = stat_galley.size().x;
    painter.galley(egui::pos2(rect.right() - SP_8 - stat_w, rect.center().y - stat_galley.size().y * 0.5), stat_galley, ui::TEXT_MUTED);

    let text_left = rank_x + 28.0;
    let mut job = egui::text::LayoutJob::simple_singleline(label.to_owned(), egui::FontId::proportional(14.0), ui::TEXT);
    job.wrap = egui::text::TextWrapping::truncate_at_width((rect.right() - text_left - stat_w - SP_16).max(20.0));
    let galley = painter.layout_job(job);
    painter.galley(egui::pos2(text_left, rect.center().y - galley.size().y * 0.5), galley, ui::TEXT);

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
                ui.label(RichText::new("Your stats").size(26.0).strong().color(ui::TEXT));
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
        // Numbers count up and bars grow each time the view is opened.
        let k = ui::progress(ui.ctx(), self.view_entered_at, 0.35);
        let up = |v: u64| (v as f32 * k).round() as u64;
        let session = up(self.listen.session_secs);

        ui.columns(4, |cols| {
            let cards = [
                ("TOTAL PLAYS", format!("{}", up(metrics.total_plays)), ORANGE),
                ("ALL-TIME", format!("{} min", up(metrics.total_seconds_listened / 60)), ORANGE),
                ("THIS SESSION", format!("{:02}:{:02}", session / 60, session % 60), ORANGE),
                ("ENGINE RAM", format!("{:.1} MB", self.cached_ram_mb * k), ui::TEXT),
            ];
            for (col, (label, val, accent)) in cols.iter_mut().zip(cards) {
                let card = egui::Frame::new().fill(ui::CARD).stroke(egui::Stroke::new(1.0_f32, ui::HAIRLINE)).corner_radius(RADIUS_SOFT).inner_margin(SP_12).show(col, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(label).monospace().size(10.0).extra_letter_spacing(1.0).color(ui::TEXT_MUTED));
                    ui.add_space(SP_4);
                    ui::lcd_readout(ui, &val, 22.0, accent);
                });
                // 2 px orange top accent.
                let r = card.response.rect;
                col.painter().rect_filled(egui::Rect::from_min_size(r.min, Vec2::new(r.width(), 2.0)), 0, ORANGE);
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
                    .fill(ui::CARD).stroke(egui::Stroke::new(1.0_f32, ui::HAIRLINE))
                    .corner_radius(RADIUS_SOFT)
                    .inner_margin(SP_12)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(title).monospace().strong().color(accent));
                        ui.add_space(SP_8);
                        body(ui);
                    });
            };

            panel(&mut cols[0], "TOP TRACKS", ORANGE, &mut |ui| {
                if cache.tracks.is_empty() {
                    ui.label(RichText::new("Play a song for 10+ seconds to record plays.").color(ui::TEXT_MUTED));
                    return;
                }
                let max = cache.tracks[0].1.max(1) as f32;
                for (rank, &(i, plays, secs)) in cache.tracks.iter().take(10).enumerate() {
                    let t = &self.tracks[i];
                    if rank_row(ui, rank + 1, &t.title, plays, secs, plays as f32 / max * k, ORANGE, true) {
                        play_clicked = Some(t.path.clone());
                    }
                }
            });

            panel(&mut cols[1], "TOP ARTISTS", ORANGE, &mut |ui| {
                if cache.artists.is_empty() {
                    ui.label(RichText::new("No artist metrics recorded yet.").color(ui::TEXT_MUTED));
                    return;
                }
                let max = cache.artists[0].1.max(1) as f32;
                for (rank, (artist, plays, secs)) in cache.artists.iter().take(10).enumerate() {
                    rank_row(ui, rank + 1, artist, *plays, *secs, *plays as f32 / max * k, ORANGE, false);
                }
            });
        });

        if let Some(path) = play_clicked {
            self.pending.push(Action::Play(path));
        }
    }
}
