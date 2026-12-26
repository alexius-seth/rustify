use crate::lyrics::LyricsData;
use crate::models::Track;
use crate::ui::{self, DANGER, CARD, SP_4, SP_8, SP_12, ORANGE};
use crate::{Action, RustifyApp, format_secs};
use eframe::egui::{self, RichText, Sense, Vec2};
use std::time::Duration;

/// Seconds auto-scroll stays paused after the user scrolls the lyrics by hand.
const SCROLL_HOLD_SECS: f64 = 4.0;

impl RustifyApp {
    /// Right-hand lyrics panel for the playing track: synced/plain view, upload, edit, clear.
    pub(crate) fn render_lyrics_panel(&mut self, ctx: &egui::Context, playing: Option<&Track>, elapsed: Duration) {
        egui::SidePanel::right("lyrics_panel")
            .resizable(true)
            .default_width(300.0)
            .width_range(250.0..=440.0)
            .frame(egui::Frame::new().fill(CARD).inner_margin(SP_12))
            .show_animated(ctx, self.lyrics_open, |ui| {
                // Fill the panel: egui stores a panel's size from its content, so narrower
                // content would make a user-resized panel snap back.
                ui.set_min_width(ui.available_width());

                ui::section_label(ui, "LYRICS");
                let title = playing.map(|t| t.title.as_str()).unwrap_or("Nothing playing");
                ui.add(egui::Label::new(RichText::new(title).size(16.0).strong().color(ui::TEXT)).truncate());
                ui.add_space(SP_8);

                let has_track = playing.is_some();
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(SP_4);
                    ui.add_enabled_ui(has_track, |ui| {
                        if ui::hardware_button(ui, "UPLOAD .LRC/.TXT", Vec2::new(128.0, 24.0), false, ORANGE)
                            .on_hover_text("Copies the file into Rustify's data folder")
                            .clicked()
                        {
                            self.pending.push(Action::LyricsUpload);
                        }
                        if ui::hardware_button(ui, "EDIT", Vec2::new(48.0, 24.0), self.lyrics_editing, ORANGE).clicked() {
                            self.lyrics_editing = !self.lyrics_editing;
                            if self.lyrics_editing {
                                self.lyrics_edit_buf = self.lyrics.as_ref().map(LyricsData::to_text).unwrap_or_default();
                            }
                        }
                        if ui::hardware_button(ui, "CLEAR", Vec2::new(54.0, 24.0), false, DANGER)
                            .on_hover_text("Removes Rustify's saved copy. Sidecar files and embedded tags are left alone.")
                            .clicked()
                        {
                            self.pending.push(Action::LyricsClear);
                        }
                    });
                });
                if !self.lyrics_msg.is_empty() {
                    let color = if self.lyrics_msg.starts_with("Error") { DANGER } else { ORANGE };
                    ui.label(RichText::new(&self.lyrics_msg).monospace().size(10.5).color(color));
                }
                ui.add_space(SP_8);

                // Recessed off-white reading surface.
                let screen = egui::Frame::new().fill(ui::CANVAS).inner_margin(SP_12).show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    self.lyrics_body(ui, has_track, elapsed);
                });
                ui::paint_bevel(ui.painter(), screen.response.rect, true);
            });
    }

    /// Lyrics content: editor, synced/plain view, or an empty state. Shared with full screen.
    pub(super) fn lyrics_body(&mut self, ui: &mut egui::Ui, has_track: bool, elapsed: Duration) {
        if !has_track {
            empty_state(ui, "Play a track to see its lyrics.", None);
        } else if self.lyrics_editing {
            self.lyrics_editor(ui);
        } else {
            match &self.lyrics {
                Some(LyricsData::Synced(_)) => self.synced_view(ui, elapsed),
                Some(LyricsData::Plain(text)) => {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        ui.label(RichText::new(text).size(14.0).line_height(Some(22.0)).color(ui::TEXT_MUTED));
                    });
                }
                None => {
                    if empty_state(ui, "No lyrics for this track.\nUpload a .lrc/.txt file or use EDIT to paste them.", Some("UPLOAD LYRICS")) {
                        self.pending.push(Action::LyricsUpload);
                    }
                }
            }
        }
    }

    fn synced_view(&mut self, ui: &mut egui::Ui, elapsed: Duration) {
        let Some(LyricsData::Synced(lines)) = &self.lyrics else {
            return;
        };
        let now = ui.input(|i| i.time);
        if ui.rect_contains_pointer(ui.max_rect()) && ui.input(|i| i.raw_scroll_delta.y != 0.0) {
            self.lyrics_scroll_hold_until = now + SCROLL_HOLD_SECS;
        }

        let pos = elapsed.as_secs_f32();
        let active = lines.partition_point(|l| l.timestamp_secs <= pos).checked_sub(1);
        let recenter = active != self.lyrics_last_active && now >= self.lyrics_scroll_hold_until;
        let mut seek_to = None;

        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = SP_8;
            ui.add_space(SP_8);
            for (i, line) in lines.iter().enumerate() {
                let (size, color) = match active {
                    Some(a) if a == i => (17.0, ORANGE),
                    Some(a) if i < a => (14.0, ui::TEXT_MUTED),
                    _ => (14.0, ui::TEXT),
                };
                let text = if line.text.is_empty() { "· · ·" } else { &line.text };
                let resp = ui
                    .add(egui::Label::new(RichText::new(text).size(size).color(color).strong()).wrap().sense(Sense::click()))
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(format!("Jump to {}", format_secs(line.timestamp_secs as u64)));
                if resp.clicked() {
                    seek_to = Some(line.timestamp_secs);
                }
                // Scroll only once the active line passes the middle (or leaves the view);
                // early lines stay put at the top.
                let view = ui.clip_rect();
                if recenter && Some(i) == active && (resp.rect.center().y > view.center().y || !view.contains_rect(resp.rect)) {
                    resp.scroll_to_me(Some(egui::Align::Center));
                }
            }
            ui.add_space(ui.available_height().max(120.0));
        });

        if recenter || active.is_none() {
            self.lyrics_last_active = active;
        }
        if let Some(t) = seek_to {
            self.lyrics_scroll_hold_until = 0.0; // a deliberate jump should recenter
            self.pending.push(Action::Seek(Duration::from_secs_f32(t)));
        }
    }

    fn lyrics_editor(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = SP_4;
            if ui::hardware_button(ui, "SAVE", Vec2::new(52.0, 24.0), true, ORANGE).clicked() {
                self.pending.push(Action::LyricsSave { embed: false });
            }
            if ui::hardware_button(ui, "SAVE + EMBED", Vec2::new(100.0, 24.0), false, ORANGE)
                .on_hover_text("Also writes the lyrics into the audio file's tags")
                .clicked()
            {
                self.pending.push(Action::LyricsSave { embed: true });
            }
            if ui::hardware_button(ui, "CANCEL", Vec2::new(62.0, 24.0), false, ui::TEXT_MUTED).clicked() {
                self.lyrics_editing = false;
            }
        });
        ui.add_space(SP_8);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.add_sized(
                ui.available_size(),
                egui::TextEdit::multiline(&mut self.lyrics_edit_buf)
                    .font(egui::TextStyle::Monospace)
                    .hint_text("[00:12.00] First line\n[00:15.50] Second line\n\n…or paste plain text"),
            );
        });
    }
}

/// Centered empty-state message, with an optional button; returns true when it is clicked.
fn empty_state(ui: &mut egui::Ui, msg: &str, button: Option<&str>) -> bool {
    let mut clicked = false;
    ui.vertical_centered(|ui| {
        ui.add_space(ui.available_height() * 0.3);
        ui.label(RichText::new(msg).color(ui::TEXT_MUTED));
        if let Some(label) = button {
            ui.add_space(SP_12);
            clicked = ui::hardware_button(ui, label, Vec2::new(120.0, 26.0), false, ORANGE).clicked();
        }
    });
    clicked
}
