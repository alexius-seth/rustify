use crate::models::{PlaybackState, Track};
use eframe::egui::{
    self, Color32, FontId, Mesh, Pos2, Rect, Response, RichText, Sense, Shape, Stroke,
    TextureHandle, Vec2, WidgetInfo, WidgetType,
};
use std::path::PathBuf;

// DORFIc color tokens (daylight industrial)
pub const CANVAS: Color32 = Color32::from_rgb(242, 243, 245); // #F2F3F5
pub const PANEL: Color32 = Color32::from_rgb(230, 232, 236); // #E6E8EC
pub const CARD: Color32 = Color32::WHITE;
pub const HAIRLINE: Color32 = Color32::from_rgb(200, 204, 212); // #C8CCD4
pub const TEXT: Color32 = Color32::from_rgb(26, 28, 32); // #1A1C20
pub const TEXT_MUTED: Color32 = Color32::from_rgb(92, 98, 112); // #5C6270
pub const ORANGE: Color32 = Color32::from_rgb(255, 106, 0); // #FF6A00
pub const DANGER: Color32 = Color32::from_rgb(230, 57, 40); // #E63928 signal red
pub const SELECT_BG: Color32 = Color32::from_rgb(255, 232, 214); // #FFE8D6
pub const ROW_HOVER_BG: Color32 = Color32::from_rgb(228, 231, 236); // #E4E7EC
pub const OLED_BG: Color32 = Color32::from_rgb(20, 22, 26); // #14161A
pub const OLED_TEXT: Color32 = Color32::from_rgb(214, 218, 226);
pub const LCD_OFF: Color32 = Color32::from_rgb(44, 34, 28); // unlit OLED segments
pub const AMBER: Color32 = Color32::from_rgb(255, 214, 160); // peak-hold caps

// Layout tokens
pub const SP_4: f32 = 4.0;
pub const SP_8: f32 = 8.0;
pub const SP_12: f32 = 12.0;
pub const SP_16: f32 = 16.0;
pub const RADIUS_SOFT: u8 = 3;

// Motion tokens (seconds)
pub const ANIM_HOVER: f32 = 0.06; // crisp detent snaps
pub const ANIM_ROW: f32 = 0.07;
pub const ANIM_SLIDE: f32 = 0.10;

/// `secs`, or 0 when the user turned animations off (style.animation_time == 0).
pub fn anim(ctx: &egui::Context, secs: f32) -> f32 {
    if ctx.style().animation_time == 0.0 { 0.0 } else { secs }
}

/// Eased 0→1 progress since `start` (ctx time). Requests frames only while running,
/// so finished animations cost nothing when the app is idle.
pub fn progress(ctx: &egui::Context, start: f64, duration: f32) -> f32 {
    let duration = anim(ctx, duration);
    if duration == 0.0 {
        return 1.0;
    }
    let t = ((ctx.input(|i| i.time) - start) as f32 / duration).clamp(0.0, 1.0);
    if t < 1.0 {
        ctx.request_repaint();
    }
    egui::emath::easing::cubic_out(t)
}

/// 0→1 hover fade for a widget.
pub fn hover_t(ui: &egui::Ui, response: &Response) -> f32 {
    ui.ctx().animate_bool_with_time(response.id.with("hover"), response.hovered(), anim(ui.ctx(), ANIM_HOVER))
}

pub struct TagEditorState {
    pub loaded_track_path: Option<PathBuf>,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub year: String,
    pub pending_cover_path: Option<PathBuf>,
    pub feedback_msg: String,
    /// `ctx.input().time` when `feedback_msg` was set; the message fades after 3 s.
    pub feedback_time: f64,
}

impl Default for TagEditorState {
    fn default() -> Self {
        Self {
            loaded_track_path: None,
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            year: String::new(),
            pending_cover_path: None,
            feedback_msg: String::new(),
            feedback_time: 0.0,
        }
    }
}

impl TagEditorState {
    pub fn load_from_track(&mut self, track: &Track) {
        self.loaded_track_path = Some(track.path.clone());
        self.title = track.title.clone();
        self.artist = track.artist.clone();
        self.album = track.album.clone();
        self.year = track.year.map(|y| y.to_string()).unwrap_or_default();
        self.pending_cover_path = None;
        self.feedback_msg.clear();
    }

    pub fn set_feedback(&mut self, msg: String, now: f64) {
        self.feedback_msg = msg;
        self.feedback_time = now;
    }

    /// True when the fields differ from what is stored in the file.
    pub fn is_dirty(&self, track: &Track) -> bool {
        self.pending_cover_path.is_some()
            || self.title != track.title
            || self.artist != track.artist
            || self.album != track.album
            || self.year.trim() != track.year.map(|y| y.to_string()).unwrap_or_default()
    }
}

/// Crisp 1 px hardware edge: hairline frame plus a white top highlight (raised)
/// or a darker top lip (recessed).
pub fn paint_bevel(painter: &egui::Painter, rect: Rect, pressed: bool) {
    painter.rect_stroke(rect, 2, Stroke::new(1.0_f32, HAIRLINE), egui::StrokeKind::Inside);
    let lip = if pressed { TEXT_MUTED.gamma_multiply(0.45) } else { Color32::WHITE };
    painter.hline(rect.shrink(2.0).x_range(), rect.top() + 1.5, Stroke::new(1.0_f32, lip));
}

/// Keyboard focus ring shared by all custom-painted widgets.
pub fn paint_focus(ui: &egui::Ui, response: &Response, radius: u8) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect.expand(2.0),
            radius,
            Stroke::new(1.5_f32, ORANGE),
            egui::StrokeKind::Outside,
        );
    }
}

fn button_info(response: &Response, label: &str) {
    let enabled = response.enabled();
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, label));
}

/// Two-color linear gradient over `rect` as a 4-vertex mesh (no texture).
pub fn paint_gradient(painter: &egui::Painter, rect: Rect, from: Color32, to: Color32, horizontal: bool) {
    painter.add(gradient_shape(rect, from, to, horizontal));
}

pub fn gradient_shape(rect: Rect, from: Color32, to: Color32, horizontal: bool) -> Shape {
    let (tl, tr, bl, br) = if horizontal {
        (from, to, from, to)
    } else {
        (from, from, to, to)
    };
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), tl);
    mesh.colored_vertex(rect.right_top(), tr);
    mesh.colored_vertex(rect.left_bottom(), bl);
    mesh.colored_vertex(rect.right_bottom(), br);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    Shape::mesh(mesh)
}

/// Tactile rectangular Winamp hardware button with 3D bevel edges.
pub fn hardware_button(
    ui: &mut egui::Ui,
    label: &str,
    size: Vec2,
    active: bool,
    accent: Color32,
) -> Response {
    let (slot, response) = ui.allocate_exact_size(size, Sense::click());
    button_info(&response, label);

    // Key-switch travel: the cap drops 1 px while held.
    let held = response.is_pointer_button_down_on();
    let rect = slot.translate(if held { Vec2::new(0.0, 1.0) } else { Vec2::ZERO });
    let hover = hover_t(ui, &response);
    let painter = ui.painter();
    let bg = if active { CARD.lerp_to_gamma(accent, 0.14) } else { PANEL.lerp_to_gamma(CARD, hover) };

    painter.rect_filled(rect, 2, bg);
    paint_bevel(painter, rect, held || active);
    if active || hover > 0.0 {
        let edge = if active { accent } else { ORANGE.gamma_multiply(hover) };
        painter.rect_stroke(rect, 2, Stroke::new(1.0_f32, edge), egui::StrokeKind::Inside);
    }

    let text_color = if active { accent } else { TEXT_MUTED.lerp_to_gamma(TEXT, hover) };
    painter.text(rect.center(), egui::Align2::CENTER_CENTER, label, FontId::monospace(12.0), text_color);
    paint_focus(ui, &response, 2);

    response
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Play,
    Pause,
    Stop,
    Previous,
    Next,
    Speaker { muted: bool },
    /// Four corner brackets; pointing inward when `on` (exit).
    Fullscreen { on: bool },
}

impl Icon {
    fn label(self) -> &'static str {
        match self {
            Icon::Play => "Play",
            Icon::Pause => "Pause",
            Icon::Stop => "Stop",
            Icon::Previous => "Previous track",
            Icon::Next => "Next track",
            Icon::Speaker { muted: true } => "Unmute",
            Icon::Speaker { muted: false } => "Mute",
            Icon::Fullscreen { on: false } => "Full screen",
            Icon::Fullscreen { on: true } => "Exit full screen",
        }
    }
}

/// Paints a crisp vector glyph centered in `rect` (≈ 40 % of its height).
pub fn paint_icon(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let c = rect.center();
    let s = rect.height().min(rect.width()) * 0.2;
    let tri = |pts: Vec<Pos2>| Shape::convex_polygon(pts, color, Stroke::NONE);
    match icon {
        Icon::Play => {
            painter.add(tri(vec![
                c + Vec2::new(-s * 0.8, -s),
                c + Vec2::new(s * 1.1, 0.0),
                c + Vec2::new(-s * 0.8, s),
            ]));
        }
        Icon::Pause => {
            for dx in [-s * 0.55, s * 0.55] {
                painter.rect_filled(
                    Rect::from_center_size(c + Vec2::new(dx, 0.0), Vec2::new(s * 0.6, s * 2.0)),
                    0.0,
                    color,
                );
            }
        }
        Icon::Stop => {
            painter.rect_filled(Rect::from_center_size(c, Vec2::splat(s * 1.7)), 0.0, color);
        }
        Icon::Previous | Icon::Next => {
            let dir = if icon == Icon::Next { 1.0 } else { -1.0 };
            painter.add(tri(vec![
                c + Vec2::new(-s * 0.7 * dir, -s),
                c + Vec2::new(s * 0.7 * dir, 0.0),
                c + Vec2::new(-s * 0.7 * dir, s),
            ]));
            painter.rect_filled(
                Rect::from_center_size(c + Vec2::new(s * 0.95 * dir, 0.0), Vec2::new(s * 0.4, s * 2.0)),
                0.0,
                color,
            );
        }
        Icon::Fullscreen { on } => {
            let stroke = Stroke::new(1.6_f32, color);
            let (d, l) = (s * 1.1, s * 0.7);
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let corner = c + Vec2::new(sx * d, sy * d);
                // Arms point away from the center (enter) or toward it (exit).
                let k = if on { 1.0 } else { -1.0 };
                painter.line_segment([corner, corner + Vec2::new(k * sx * l, 0.0)], stroke);
                painter.line_segment([corner, corner + Vec2::new(0.0, k * sy * l)], stroke);
            }
        }
        Icon::Speaker { muted } => {
            let body = c + Vec2::new(-s * 0.6, 0.0);
            painter.rect_filled(
                Rect::from_center_size(body + Vec2::new(-s * 0.4, 0.0), Vec2::new(s * 0.6, s * 0.9)),
                0.0,
                color,
            );
            painter.add(tri(vec![
                body + Vec2::new(-s * 0.2, -s * 0.45),
                body + Vec2::new(s * 0.6, -s),
                body + Vec2::new(s * 0.6, s),
                body + Vec2::new(-s * 0.2, s * 0.45),
            ]));
            let stroke = Stroke::new(1.4_f32, color);
            if muted {
                let x = c + Vec2::new(s * 0.9, 0.0);
                let d = s * 0.45;
                painter.line_segment([x + Vec2::new(-d, -d), x + Vec2::new(d, d)], stroke);
                painter.line_segment([x + Vec2::new(-d, d), x + Vec2::new(d, -d)], stroke);
            } else {
                for r in [s * 0.7, s * 1.2] {
                    painter.add(Shape::line(
                        (-3..=3)
                            .map(|i| {
                                let a = i as f32 * 0.22;
                                c + Vec2::new(s * 0.1 + r * a.cos(), r * a.sin())
                            })
                            .collect(),
                        stroke,
                    ));
                }
            }
        }
    }
}

/// Hardware button carrying a painted icon instead of ASCII art.
pub fn icon_button(ui: &mut egui::Ui, icon: Icon, size: Vec2, active: bool, accent: Color32) -> Response {
    let response = hardware_button(ui, "", size, active, accent);
    button_info(&response, icon.label());
    let color = if active {
        accent
    } else if response.hovered() {
        TEXT
    } else {
        TEXT_MUTED
    };
    let offset = if response.is_pointer_button_down_on() { Vec2::new(0.0, 1.0) } else { Vec2::ZERO };
    paint_icon(ui.painter(), response.rect.translate(offset), icon, color);
    response
}

/// Round safety-orange play/pause button.
pub fn round_play_button(ui: &mut egui::Ui, diameter: f32, playing: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::click());
    let icon = if playing { Icon::Pause } else { Icon::Play };
    button_info(&response, icon.label());
    let hover = hover_t(ui, &response);
    let pressed = response.is_pointer_button_down_on();
    let fill = if pressed {
        DANGER
    } else {
        ORANGE.lerp_to_gamma(Color32::from_rgb(255, 128, 32), hover)
    };
    let center = rect.center() + if pressed { Vec2::new(0.0, 1.0) } else { Vec2::ZERO };
    let radius = diameter * 0.5;
    let painter = ui.painter();
    if playing {
        // Expanding sonar ring; frames are already being requested while audio plays.
        let t = if ui.style().animation_time == 0.0 { 0.0 } else { (ui.input(|i| i.time) as f32 * 0.8).fract() };
        painter.circle_stroke(center, radius + 1.5 + 5.0 * t, Stroke::new(1.0_f32, ORANGE.gamma_multiply(0.6 * (1.0 - t))));
    }
    painter.circle_filled(center, radius, fill);
    paint_icon(painter, Rect::from_center_size(center, Vec2::splat(radius * 2.0)), icon, Color32::WHITE);
    paint_focus(ui, &response, (diameter * 0.5) as u8);
    response
}

/// Fading hover/selection background for list rows. The accent bar is painted by
/// the caller so it can slide between rows.
pub fn paint_row_bg(ui: &egui::Ui, response: &Response, selected: bool) {
    let ctx = ui.ctx();
    let sel = ctx.animate_bool_with_time(response.id.with("sel"), selected, anim(ctx, ANIM_ROW));
    let hover = ctx.animate_bool_with_time(response.id.with("hover"), response.hovered(), anim(ctx, ANIM_ROW)) * (1.0 - sel);
    if sel > 0.0 {
        ui.painter().rect_filled(response.rect, 2, SELECT_BG.gamma_multiply(sel));
    }
    if hover > 0.0 {
        ui.painter().rect_filled(response.rect, 2, ROW_HOVER_BG.gamma_multiply(hover));
    }
}

/// Flat navigation row with fading hover/selection tint.
pub fn nav_row(ui: &mut egui::Ui, label: &str, trailing: &str, selected: bool, accent: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, selected, label));
    paint_row_bg(ui, &response, selected);
    let painter = ui.painter();
    let text_color = TEXT_MUTED.lerp_to_gamma(TEXT, if selected { 1.0 } else { hover_t(ui, &response) });
    painter.text(
        egui::pos2(rect.left() + SP_12, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(14.0),
        text_color,
    );
    if !trailing.is_empty() {
        painter.text(
            egui::pos2(rect.right() - SP_8, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            trailing,
            FontId::monospace(11.0),
            if selected { accent } else { TEXT_MUTED },
        );
    }
    paint_focus(ui, &response, 3);
    response
}

/// Small uppercase monospace section heading.
pub fn section_label(ui: &mut egui::Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .monospace()
            .size(10.5)
            .extra_letter_spacing(1.2)
            .color(TEXT_MUTED),
    );
}

/// Three-bar "now playing" equalizer glyph; static when `animate` is false.
pub fn paint_eq_glyph(painter: &egui::Painter, rect: Rect, time: f64, animate: bool, color: Color32) {
    let bar_w = rect.width() / 5.0;
    for i in 0..3 {
        let level = if animate {
            let t = time as f32 * (5.0 + i as f32 * 1.7) + i as f32 * 1.3;
            0.3 + 0.7 * (t.sin() * 0.5 + 0.5)
        } else {
            [0.5, 0.85, 0.35][i]
        };
        let x = rect.left() + i as f32 * bar_w * 2.0;
        let h = rect.height() * level;
        painter.rect_filled(
            Rect::from_min_max(egui::pos2(x, rect.bottom() - h), egui::pos2(x + bar_w, rect.bottom())),
            0.0,
            color,
        );
    }
}

/// Seven-segment-style OLED readout: unlit "8"s ghosted behind the lit digits.
pub fn lcd_readout(ui: &mut egui::Ui, text: &str, size: f32, color: Color32) -> Response {
    let font = FontId::monospace(size);
    let ghost: String = text.chars().map(|c| if c.is_ascii_digit() { '8' } else { c }).collect();
    // Ghost tinted from the lit color, so it reads on both the dark OLED and white cards.
    let ghost_color = color.gamma_multiply(0.12);
    let galley = ui.painter().layout_no_wrap(ghost, font.clone(), ghost_color);
    let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::hover());
    let painter = ui.painter();
    painter.galley(rect.min, galley, ghost_color);
    painter.text(rect.min, egui::Align2::LEFT_TOP, text, font, color);
    response
}

/// Text that scrolls horizontally inside `rect` when it does not fit.
pub fn marquee(ui: &mut egui::Ui, text: &str, height: f32, color: Color32, time: f64, scroll: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    let painter = ui.painter().with_clip_rect(rect);
    let galley = painter.layout_no_wrap(text.to_owned(), FontId::monospace(height - 2.0), color);
    let text_w = galley.size().x;
    if text_w <= rect.width() || !scroll {
        painter.galley(rect.left_top(), galley, color);
        return;
    }
    let gap = 40.0;
    let offset = (time as f32 * 28.0) % (text_w + gap);
    painter.galley(rect.left_top() - Vec2::new(offset, 0.0), galley.clone(), color);
    painter.galley(rect.left_top() + Vec2::new(text_w + gap - offset, 0.0), galley, color);
}

/// Recessed progress/volume bar with orange fill and a carbon/orange thumb.
/// The returned response is marked changed when the user moves the value.
pub fn emerald_slider(
    ui: &mut egui::Ui,
    value: &mut f32,
    max_val: f32,
    width: f32,
    fill_color: Color32,
) -> Response {
    let height = 16.0_f32;
    let (rect, mut response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click_and_drag());

    if response.dragged() || response.clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            let ratio = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
            *value = ratio * max_val;
            response.mark_changed();
        }
    }

    let ratio = if max_val > 0.0 { (*value / max_val).clamp(0.0, 1.0) } else { 0.0 };
    let active = response.hovered() || response.dragged();
    let grow = ui.ctx().animate_bool_responsive(response.id.with("grow"), active);
    let painter = ui.painter();

    let track_h = 4.0 + 2.0 * grow;
    let track_rect = Rect::from_min_max(
        Pos2::new(rect.left(), rect.center().y - track_h * 0.5),
        Pos2::new(rect.right(), rect.center().y + track_h * 0.5),
    );
    painter.rect_filled(track_rect, 2, HAIRLINE);
    painter.hline(track_rect.x_range(), track_rect.top() + 0.5, Stroke::new(1.0_f32, TEXT_MUTED.gamma_multiply(0.35)));

    let fill_x = rect.left() + rect.width() * ratio;
    let fill_rect = Rect::from_min_max(track_rect.min, Pos2::new(fill_x, track_rect.max.y));
    painter.rect_filled(fill_rect, 2, fill_color.lerp_to_gamma(ORANGE, grow));

    let thumb = Pos2::new(fill_x, rect.center().y);
    painter.circle_filled(thumb, 4.0 + 2.0 * grow, TEXT);
    painter.circle_filled(thumb, 1.5 + 1.0 * grow, ORANGE);
    response
}

/// OLED spectrum: 16 orange bands with signal-red tips and falling amber peak caps.
/// `peaks` persists between frames; levels are synthesized (no FFT tap on the audio).
pub fn draw_winamp_spectrum(ui: &mut egui::Ui, state: PlaybackState, elapsed_secs: f32, peaks: &mut [f32; 16]) {
    let desired_size = Vec2::new(ui.available_width().max(80.0), 34.0);
    let (rect, _) = ui.allocate_exact_size(desired_size, Sense::hover());
    let painter = ui.painter();
    let dt = ui.input(|i| i.stable_dt).min(0.1);

    let bands = peaks.len();
    let segments = 9;
    let gap = 2.0_f32;
    let bar_width = (rect.width() - gap * (bands as f32 - 1.0)) / bands as f32;
    let seg_gap = 1.5_f32;
    let seg_height = (rect.height() - 3.0 - seg_gap * (segments as f32 - 1.0)) / segments as f32;
    let seg_top = |s: usize| rect.bottom() - s as f32 * (seg_height + seg_gap) - seg_height;

    for (b, peak) in peaks.iter_mut().enumerate() {
        let level = match state {
            PlaybackState::Playing => {
                let t = elapsed_secs * 7.5 + b as f32 * 0.65;
                let tilt = 1.0 - b as f32 / bands as f32 * 0.35; // lows a bit hotter than highs
                ((t.sin() * 0.5 + 0.5) * 0.65 + ((t * 1.9).cos() * 0.5 + 0.5) * 0.35) * tilt
            }
            PlaybackState::Paused => 1.0 / segments as f32,
            PlaybackState::Stopped => 0.0,
        };
        *peak = (*peak - dt * 0.6).max(level);
        let active_segments = (level * segments as f32).round() as usize;
        let x = rect.left() + b as f32 * (bar_width + gap);

        for s in 0..segments {
            let seg_rect = Rect::from_min_size(Pos2::new(x, seg_top(s)), Vec2::new(bar_width, seg_height));
            let color = if s >= active_segments {
                LCD_OFF
            } else if s >= segments - 2 {
                DANGER
            } else {
                ORANGE
            };
            painter.rect_filled(seg_rect, 1, color);
        }

        if *peak > 0.02 {
            let y = (rect.bottom() - *peak * (rect.height() - 3.0)).max(rect.top());
            painter.rect_filled(
                Rect::from_min_size(Pos2::new(x, y - 1.5), Vec2::new(bar_width, 1.5)),
                0,
                AMBER,
            );
        }
    }
}

/// Collapsible, resizable Tag Editor drawer. Returns true when a save is requested
/// (SAVE TAGS clicked or Ctrl+S) and the fields differ from the file.
pub fn render_tag_editor_drawer(
    ui: &mut egui::Ui,
    editor: &mut TagEditorState,
    active_track: Option<&Track>,
    cover_texture: Option<&TextureHandle>,
) -> bool {
    // Fill the panel: egui stores the panel height from the content's height, so
    // content shorter than the panel makes a user-resized drawer snap back.
    ui.set_min_height(ui.available_height());

    let mut save_requested = false;
    let now = ui.input(|i| i.time);

    ui.horizontal(|ui| {
        ui.label(RichText::new("TAG EDITOR").monospace().strong().color(ORANGE));
        ui.label(RichText::new("// ID3v2 & VORBIS").monospace().size(10.5).color(TEXT_MUTED));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let age = now - editor.feedback_time;
            if !editor.feedback_msg.is_empty() && age < 3.0 {
                let alpha = (1.0 - (age - 2.5).max(0.0) * 2.0) as f32;
                let color = if editor.feedback_msg.starts_with("Error") { DANGER } else { ORANGE };
                ui.label(RichText::new(&editor.feedback_msg).monospace().size(11.0).color(color.gamma_multiply(alpha)));
                ui.ctx().request_repaint_after_secs(if age < 2.5 { (2.5 - age) as f32 } else { 0.05 });
            }
        });
    });
    ui.add_space(SP_4);
    ui.separator();
    ui.add_space(SP_4);

    let Some(track) = active_track else {
        ui.label(
            RichText::new("Select a track in the table above to inspect or edit its embedded metadata and cover art.")
                .color(TEXT_MUTED),
        );
        return false;
    };

    let dirty = editor.is_dirty(track);
    // Art scales with the drawer; 26 px = gap + CHANGE ART button below it.
    let art_size = (ui.available_height() - 26.0).clamp(74.0, 220.0);

    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = SP_4;
            if let Some(tex) = cover_texture {
                let resp = ui.image((tex.id(), Vec2::splat(art_size)));
                paint_bevel(ui.painter(), resp.rect, false);
            } else {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(art_size), Sense::hover());
                ui.painter().rect_filled(rect, 2, PANEL);
                paint_bevel(ui.painter(), rect, true);
                ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "NO ART", FontId::monospace(11.0), TEXT_MUTED);
            }
            if hardware_button(ui, "CHANGE ART", Vec2::new(art_size, 22.0), editor.pending_cover_path.is_some(), ORANGE).clicked() {
                if let Some(img) = rfd::FileDialog::new()
                    .add_filter("Cover Image", &["png", "jpg", "jpeg"])
                    .pick_file()
                {
                    let name = img.file_name().and_then(|n| n.to_str()).unwrap_or("image").to_owned();
                    editor.set_feedback(format!("Cover staged: {name}"), now);
                    editor.pending_cover_path = Some(img);
                }
            }
        });

        ui.add_space(SP_16);

        ui.vertical(|ui| {
            let wide = ((ui.available_width() - SP_16 - 90.0) * 0.5).clamp(160.0, 300.0);
            let label = |ui: &mut egui::Ui, text: &str| {
                ui.label(RichText::new(text).monospace().size(10.5).extra_letter_spacing(1.0).color(TEXT_MUTED));
            };
            egui::Grid::new("tag_editor_fields")
                .num_columns(2)
                .spacing([SP_16, SP_4])
                .show(ui, |ui| {
                    label(ui, "TITLE");
                    label(ui, "ARTIST");
                    ui.end_row();
                    ui.add(egui::TextEdit::singleline(&mut editor.title).desired_width(wide));
                    ui.add(egui::TextEdit::singleline(&mut editor.artist).desired_width(wide));
                    ui.end_row();
                    ui.add_space(SP_4);
                    ui.end_row();
                    label(ui, "ALBUM");
                    label(ui, "YEAR");
                    ui.end_row();
                    ui.add(egui::TextEdit::singleline(&mut editor.album).desired_width(wide));
                    ui.add(egui::TextEdit::singleline(&mut editor.year).desired_width(70.0).char_limit(4));
                    ui.end_row();
                });

            ui.add_space(SP_8);
            // Bottom row: file readout on the left, SAVE pinned to the right edge of the fields.
            let row_w = wide * 2.0 + SP_16;
            ui.allocate_ui_with_layout(Vec2::new(row_w, 26.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.set_min_width(row_w);
                let save_label = if dirty { "SAVE TAGS" } else { "SAVED" };
                let save = ui
                    .add_enabled_ui(dirty, |ui| hardware_button(ui, save_label, Vec2::new(100.0, 26.0), dirty, ORANGE))
                    .inner
                    .on_hover_text("Ctrl+S");
                if save.clicked() {
                    save_requested = true;
                }
                ui.add_space(SP_12);

                let file_name = track.path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::hover());
                ui.painter().rect_filled(rect, 2, OLED_BG);
                let mut job = egui::text::LayoutJob::simple_singleline(format!("FILE  {file_name}"), FontId::monospace(10.5), OLED_TEXT);
                job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - SP_12);
                let galley = ui.painter().layout_job(job);
                ui.painter().galley(egui::pos2(rect.left() + 6.0, rect.center().y - galley.size().y * 0.5), galley, OLED_TEXT);
                resp.on_hover_text(track.path.display().to_string());
            });
        });
    });

    if dirty && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S)) {
        save_requested = true;
    }
    save_requested && dirty
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_runs_then_finishes_and_honors_reduced_motion() {
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |_| {});
        let now = ctx.input(|i| i.time);
        assert_eq!(progress(&ctx, now, 0.5), 0.0, "just started");
        let mid = progress(&ctx, now - 0.25, 0.5);
        assert!(mid > 0.5 && mid < 1.0, "eased-out midpoint is past half: {mid}");
        assert_eq!(progress(&ctx, now - 1.0, 0.5), 1.0, "finished animations stay at 1");

        ctx.all_styles_mut(|s| s.animation_time = 0.0);
        assert_eq!(progress(&ctx, now, 0.5), 1.0, "reduced motion jumps to the end");
        assert_eq!(anim(&ctx, 0.2), 0.0);
    }
}
