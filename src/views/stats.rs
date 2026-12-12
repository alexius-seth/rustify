use crate::models::{ListenTracker, Track};
use crate::ui::{self, PHOSPHOR_GREEN, SLATE_PANEL, SPOTIFY_EMERALD, WINAMP_CYAN};
use crate::{Action, RustifyApp, storage};
use eframe::egui::{self, Color32, RichText, Sense, Vec2};
use std::collections::HashMap;

impl RustifyApp {
    /// Offline listening metrics: KPI cards, top tracks, top artists.
    pub(crate) fn render_stats_view(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("OFFLINE LISTENING METRICS")
                    .monospace()
                    .strong()
                    .size(20.0)
                    .color(PHOSPHOR_GREEN),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui::hardware_button(ui, "RESET STATS", Vec2::new(96.0, 24.0), false, Color32::from_rgb(255, 110, 110)).clicked() {
                    self.listen = ListenTracker::default();
                    storage::save_metrics(&self.listen.metrics);
                }
            });
        });
        ui.separator();
        ui.add_space(6.0);

        let metrics = &self.listen.metrics;
        let total_mins = metrics.total_seconds_listened / 60;
        let session_mins = self.listen.session_secs / 60;
        let session_secs = self.listen.session_secs % 60;

        ui.columns(4, |cols| {
            let cards = [
                ("TOTAL PLAYS", format!("{}", metrics.total_plays), SPOTIFY_EMERALD),
                ("ALL-TIME LISTENED", format!("{} min", total_mins), WINAMP_CYAN),
                ("THIS SESSION", format!("{:02}m {:02}s", session_mins, session_secs), PHOSPHOR_GREEN),
                ("ENGINE MEMORY", format!("{:.1} MB", self.cached_ram_mb), Color32::WHITE),
            ];
            for (i, (label, val, accent)) in cards.iter().enumerate() {
                let card = egui::Frame::new()
                    .fill(SLATE_PANEL)
                    .inner_margin(12.0)
                    .show(&mut cols[i], |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(*label).monospace().small().color(Color32::GRAY));
                        ui.add_space(4.0);
                        ui.label(RichText::new(val).monospace().strong().size(20.0).color(*accent));
                    });
                ui::paint_bevel(cols[i].painter(), card.response.rect, false);
            }
        });

        ui.add_space(16.0);

        // shortcut: rankings are recomputed every frame the Stats view is open; cache on the 1 s tick in Phase 2.
        let mut ranked_tracks: Vec<(&Track, u64, u64)> = self
            .tracks
            .iter()
            .filter_map(|t| {
                let m = metrics.per_track.get(&t.path)?;
                (m.play_count > 0 || m.seconds_listened > 0).then_some((t, m.play_count, m.seconds_listened))
            })
            .collect();
        ranked_tracks.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.2.cmp(&a.2)));

        let mut artist_map: HashMap<&str, (u64, u64)> = HashMap::new();
        for (track, plays, secs) in &ranked_tracks {
            let entry = artist_map.entry(track.artist.as_str()).or_insert((0, 0));
            entry.0 += plays;
            entry.1 += secs;
        }
        let mut ranked_artists: Vec<(&str, u64, u64)> =
            artist_map.into_iter().map(|(a, (p, s))| (a, p, s)).collect();
        ranked_artists.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.2.cmp(&a.2)));

        let mut play_clicked = None;

        ui.columns(2, |cols| {
            // Left: Top Songs
            let left_frame = egui::Frame::new()
                .fill(SLATE_PANEL)
                .inner_margin(12.0)
                .show(&mut cols[0], |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("TOP TRACKS").monospace().strong().color(SPOTIFY_EMERALD));
                    ui.separator();
                    if ranked_tracks.is_empty() {
                        ui.label(RichText::new("Play a song for 10+ seconds to record plays.").color(Color32::GRAY));
                    } else {
                        for (idx, (track, plays, secs)) in ranked_tracks.iter().take(10).enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(format!("#{}", idx + 1)).monospace().strong().color(WINAMP_CYAN));
                                if ui
                                    .add(
                                        egui::Label::new(RichText::new(&track.title).color(Color32::WHITE))
                                            .truncate()
                                            .sense(Sense::click()),
                                    )
                                    .clicked()
                                {
                                    play_clicked = Some(track.path.clone());
                                }
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(
                                        RichText::new(format!("{} plays · {}m", plays, secs / 60))
                                            .monospace()
                                            .small()
                                            .color(PHOSPHOR_GREEN),
                                    );
                                });
                            });
                            ui.add_space(4.0);
                        }
                    }
                });
            ui::paint_bevel(cols[0].painter(), left_frame.response.rect, false);

            // Right: Top Artists
            let right_frame = egui::Frame::new()
                .fill(SLATE_PANEL)
                .inner_margin(12.0)
                .show(&mut cols[1], |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("TOP ARTISTS").monospace().strong().color(WINAMP_CYAN));
                    ui.separator();
                    if ranked_artists.is_empty() {
                        ui.label(RichText::new("No artist metrics recorded yet.").color(Color32::GRAY));
                    } else {
                        for (idx, (artist, plays, secs)) in ranked_artists.iter().take(10).enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(format!("#{}", idx + 1)).monospace().strong().color(SPOTIFY_EMERALD));
                                ui.add(egui::Label::new(RichText::new(*artist).color(Color32::WHITE)).truncate());
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(
                                        RichText::new(format!("{} plays · {}m", plays, secs / 60))
                                            .monospace()
                                            .small()
                                            .color(Color32::LIGHT_GRAY),
                                    );
                                });
                            });
                            ui.add_space(4.0);
                        }
                    }
                });
            ui::paint_bevel(cols[1].painter(), right_frame.response.rect, false);
        });

        if let Some(path) = play_clicked {
            self.pending.push(Action::Play(path));
        }
    }
}
