#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod library;
mod lyrics;
mod media_controls;
mod models;
mod storage;
mod ui;
mod views;

use audio::AudioEngine;
use eframe::egui::{self, Color32, ColorImage, Key, Stroke, TextureHandle, TextureOptions};
use media_controls::{HardwareMediaCmd, OsMediaBridge};
use lyrics::LyricsData;
use models::{ListenTracker, PlaybackState, Playlist, RepeatMode, Track};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;
use ui::{CANVAS, HAIRLINE, ORANGE, TEXT, TagEditorState};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveView {
    AllSongs,
    Stats,
    Playlist(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SortColumn {
    DefaultOrder,
    Title,
    Artist,
    Album,
    Duration,
}

/// User intents emitted by views and applied once per frame, outside rendering.
#[derive(Debug, Clone, PartialEq)]
enum Action {
    TogglePlay,
    Stop,
    Next,
    Previous,
    Seek(Duration),
    SeekBy(i64),
    Play(PathBuf),
    /// Play the first track of the current view's queue.
    PlayFirst,
    Select(PathBuf),
    Edit(PathBuf),
    Import { folder: bool, playlist: Option<usize> },
    AddToPlaylist(usize, PathBuf),
    RemoveFromPlaylist(usize, PathBuf),
    RemoveFromLibrary(PathBuf),
    /// Lyrics actions target the playing track.
    LyricsUpload,
    LyricsSave { embed: bool },
    LyricsClear,
}

const AUDIO_EXTS: &[&str] = &["mp3", "flac", "wav", "ogg", "m4a", "aac"];

fn load_window_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../assets/rustify.ico");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("RUSTIFY // Lightweight Audio Engine")
        .with_inner_size([1120.0, 740.0])
        .with_min_inner_size([900.0, 600.0]);

    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Rustify",
        options,
        Box::new(|cc| {
            apply_dorfic_theme(&cc.egui_ctx);
            let mut app = RustifyApp::new();
            app.media_bridge = OsMediaBridge::new(cc);
            Ok(Box::new(app))
        }),
    )
}

fn apply_dorfic_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::light();
    visuals.panel_fill = CANVAS;
    visuals.window_fill = ui::CARD;
    visuals.window_stroke = Stroke::new(1.0_f32, HAIRLINE);
    visuals.window_corner_radius = ui::RADIUS_SOFT.into();
    visuals.menu_corner_radius = ui::RADIUS_SOFT.into();
    visuals.extreme_bg_color = ui::CARD; // text inputs
    visuals.faint_bg_color = ui::PANEL;

    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, HAIRLINE);
    visuals.widgets.inactive.bg_fill = ui::PANEL;
    visuals.widgets.inactive.weak_bg_fill = ui::PANEL;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, HAIRLINE);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    visuals.widgets.hovered.bg_fill = ui::ROW_HOVER_BG;
    visuals.widgets.hovered.weak_bg_fill = ui::ROW_HOVER_BG;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ORANGE);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT);
    visuals.widgets.active.bg_fill = ui::SELECT_BG;
    visuals.widgets.active.weak_bg_fill = ui::SELECT_BG;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ORANGE);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, TEXT);
    visuals.widgets.open.weak_bg_fill = ui::SELECT_BG;

    visuals.selection.bg_fill = ui::SELECT_BG;
    visuals.selection.stroke = Stroke::new(1.5_f32, ORANGE); // focus ring on text inputs
    visuals.hyperlink_color = ORANGE;
    visuals.error_fg_color = ui::DANGER;

    // Forced so a dark Windows theme can't swap in egui's dark visuals and wreck contrast.
    ctx.set_theme(egui::Theme::Light);
    ctx.set_visuals_of(egui::Theme::Light, visuals);

    // One motion knob for the whole UI: 0 disables every transition (Windows "Show animations" off).
    let animation_time = if storage::system_animations_enabled() { 0.10 } else { 0.0 };
    ctx.all_styles_mut(|style| style.animation_time = animation_time);
}

fn format_secs(total_secs: u64) -> String {
    format!("{:02}:{:02}", total_secs / 60, total_secs % 60)
}

/// A decoded cover thumbnail plus its ambient accent color.
#[derive(Clone)]
struct Art {
    tex: TextureHandle,
    tint: Color32,
}

/// Saturation-weighted mean color, so vivid regions win over gray/black borders.
fn ambient_tint(rgba: &[u8]) -> Color32 {
    let (mut r, mut g, mut b, mut w) = (0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32);
    for px in rgba.chunks_exact(4).step_by(3) {
        let (pr, pg, pb) = (px[0] as f32, px[1] as f32, px[2] as f32);
        let weight = (pr.max(pg).max(pb) - pr.min(pg).min(pb)) + 8.0;
        r += pr * weight;
        g += pg * weight;
        b += pb * weight;
        w += weight;
    }
    if w == 0.0 {
        return Color32::from_rgb(40, 40, 48);
    }
    Color32::from_rgb((r / w) as u8, (g / w) as u8, (b / w) as u8)
}

/// Longest edge for list thumbnails, and for the playing cover (full-screen view).
const THUMB_PX: u32 = 160;
const COVER_PX: u32 = 640;

fn load_texture_from_bytes(ctx: &egui::Context, name: &str, bytes: &[u8], max_px: u32) -> Option<Art> {
    let dyn_img = image::load_from_memory(bytes).ok()?;
    let resized = if dyn_img.width() > max_px || dyn_img.height() > max_px {
        dyn_img.thumbnail(max_px, max_px)
    } else {
        dyn_img
    };
    let rgba = resized.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    let tint = ambient_tint(rgba.as_raw());
    let color_image = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
    Some(Art {
        tex: ctx.load_texture(name, color_image, TextureOptions::LINEAR),
        tint,
    })
}

const THUMB_CAP: usize = 24; // 160px RGBA ≈ 100 KB each → ≤ 2.4 MB

/// Bounded thumbnail cache keyed by file path. Misses are remembered so
/// art-less tracks are probed on disk once, not every frame.
#[derive(Default)]
struct ThumbCache {
    hits: Vec<(PathBuf, Art)>, // oldest first
    misses: HashSet<PathBuf>,
}

impl ThumbCache {
    // shortcut: FIFO eviction still thrashes if >THUMB_CAP thumbs are on screen at once; switch to per-size caches if that happens.
    fn get_or_load(
        &mut self,
        path: &Path,
        load: impl FnOnce() -> Option<Art>,
    ) -> Option<Art> {
        if let Some((_, art)) = self.hits.iter().find(|(p, _)| p == path) {
            return Some(art.clone());
        }
        if self.misses.contains(path) {
            return None;
        }
        match load() {
            Some(art) => {
                if self.hits.len() >= THUMB_CAP {
                    drop(self.hits.remove(0)); // frees the GPU texture
                }
                self.hits.push((path.to_path_buf(), art.clone()));
                Some(art)
            }
            None => {
                self.misses.insert(path.to_path_buf());
                None
            }
        }
    }

    fn image_file(&mut self, ctx: &egui::Context, path: &Path) -> Option<Art> {
        self.get_or_load(path, || {
            let bytes = std::fs::read(path).ok()?;
            load_texture_from_bytes(ctx, &format!("file:{}", path.display()), &bytes, THUMB_PX)
        })
    }

    fn track_art(&mut self, ctx: &egui::Context, path: &Path) -> Option<Art> {
        self.get_or_load(path, || {
            let bytes = library::extract_cover_bytes(path)?;
            load_texture_from_bytes(ctx, &format!("track:{}", path.display()), &bytes, THUMB_PX)
        })
    }

    fn playlist_thumb(&mut self, ctx: &egui::Context, pl: &Playlist) -> Option<Art> {
        if let Some(art) = pl.cover_path.as_deref().and_then(|p| self.image_file(ctx, p)) {
            return Some(art);
        }
        pl.track_paths.iter().find_map(|p| self.track_art(ctx, p))
    }

    fn forget(&mut self, path: &Path) {
        self.hits.retain(|(p, _)| p != path);
        self.misses.remove(path);
    }
}

#[derive(Debug, Clone, PartialEq)]
struct ViewKey {
    data_gen: u64,
    view: ActiveView,
    sort: SortColumn,
    asc: bool,
    query: String,
}

/// Track indices for the current view, rebuilt only when the key changes.
#[derive(Default)]
struct ViewCache {
    key: Option<ViewKey>,
    /// Sorted, unfiltered: what next/previous walk through.
    queue: Vec<usize>,
    /// `queue` filtered by the search query: what the table shows.
    filtered: Vec<usize>,
}

/// Top-tracks/artists rankings: (track index, plays, seconds) and (artist, plays, seconds).
struct StatsCache {
    key: (u64, u64, u64),
    tracks: Vec<(usize, u64, u64)>,
    artists: Vec<(String, u64, u64)>,
}

struct RustifyApp {
    audio: Option<AudioEngine>,
    media_bridge: Option<OsMediaBridge>,
    status_msg: String,
    tracks: Vec<Track>,
    track_index: HashMap<PathBuf, usize>,
    playlists: Vec<Playlist>,
    /// Bumped on every library/playlist mutation; invalidates `view_cache`.
    data_gen: u64,
    view_cache: ViewCache,
    pending: Vec<Action>,
    active_view: ActiveView,
    creating_playlist: bool,
    new_playlist_name: String,
    renaming_playlist: bool,
    rename_playlist_buf: String,
    /// Highlighted in the table and loaded in the tag editor.
    selected_track_path: Option<PathBuf>,
    selected_cover: Option<TextureHandle>,
    /// What the deck, LCD, queue position and listening stats follow.
    playing_path: Option<PathBuf>,
    playing_art: Option<Art>,
    /// Previous cover, kept only while it crossfades out.
    prev_art: Option<Art>,
    art_changed_at: f64,
    last_view: ActiveView,
    view_entered_at: f64,
    spectrum_peaks: [f32; 16],
    /// Playing track's lyrics; replaced (old one dropped) on every track change.
    lyrics: Option<LyricsData>,
    lyrics_open: bool,
    lyrics_editing: bool,
    lyrics_edit_buf: String,
    lyrics_msg: String,
    /// Auto-scroll pauses until this time after the user scrolls by hand.
    lyrics_scroll_hold_until: f64,
    lyrics_last_active: Option<usize>,
    confirm_delete: Option<usize>,
    stats_cache: Option<StatsCache>,
    thumbs: ThumbCache,
    search_query: String,
    sort_col: SortColumn,
    sort_asc: bool,
    tag_drawer_open: bool,
    /// Theater Now Playing view (also OS full screen).
    fullscreen: bool,
    tag_editor: TagEditorState,
    muted: bool,
    pre_mute_volume: f32,
    add_songs_modal_open: bool,
    add_songs_filter: String,
    shuffle: bool,
    repeat_mode: RepeatMode,
    focus_search_next_frame: bool,
    listen: ListenTracker,
    last_smtc: Option<(PlaybackState, u64)>,
    cached_ram_mb: f32,
}

impl RustifyApp {
    fn new() -> Self {
        let tracks = storage::load_library();
        let playlists = storage::load_playlists();
        let metrics = storage::load_metrics();
        let (audio, status_msg) = match AudioEngine::new() {
            Ok(engine) => (Some(engine), "Audio engine ready".to_string()),
            Err(err) => (None, err),
        };
        storage::trim_working_set();
        let cached_ram_mb = storage::current_process_ram_mb();

        let mut app = Self {
            audio,
            media_bridge: None,
            status_msg,
            tracks,
            track_index: HashMap::new(),
            playlists,
            data_gen: 0,
            view_cache: ViewCache::default(),
            pending: Vec::new(),
            active_view: ActiveView::AllSongs,
            creating_playlist: false,
            new_playlist_name: String::new(),
            renaming_playlist: false,
            rename_playlist_buf: String::new(),
            selected_track_path: None,
            selected_cover: None,
            playing_path: None,
            playing_art: None,
            prev_art: None,
            art_changed_at: 0.0,
            last_view: ActiveView::AllSongs,
            view_entered_at: 0.0,
            spectrum_peaks: [0.0; 16],
            lyrics: None,
            lyrics_open: false,
            lyrics_editing: false,
            lyrics_edit_buf: String::new(),
            lyrics_msg: String::new(),
            lyrics_scroll_hold_until: 0.0,
            lyrics_last_active: None,
            confirm_delete: None,
            stats_cache: None,
            thumbs: ThumbCache::default(),
            search_query: String::new(),
            sort_col: SortColumn::DefaultOrder,
            sort_asc: true,
            tag_drawer_open: false,
            fullscreen: false,
            tag_editor: TagEditorState::default(),
            muted: false,
            pre_mute_volume: 0.8,
            add_songs_modal_open: false,
            add_songs_filter: String::new(),
            shuffle: false,
            repeat_mode: RepeatMode::Off,
            focus_search_next_frame: false,
            listen: ListenTracker::new(metrics),
            last_smtc: None,
            cached_ram_mb,
        };
        app.reindex();
        app
    }

    // ---- data access & persistence ------------------------------------------------

    fn reindex(&mut self) {
        self.track_index = self
            .tracks
            .iter()
            .enumerate()
            .map(|(i, t)| (t.path.clone(), i))
            .collect();
        self.data_gen += 1;
    }

    fn persist_library(&mut self) {
        storage::save_library(&self.tracks);
        self.reindex();
    }

    fn persist_playlists(&mut self) {
        storage::save_playlists(&self.playlists);
        self.data_gen += 1;
    }

    fn track(&self, path: &Path) -> Option<&Track> {
        self.track_index.get(path).map(|&i| &self.tracks[i])
    }

    fn playback_state(&self) -> PlaybackState {
        self.audio.as_ref().map(|a| a.state).unwrap_or(PlaybackState::Stopped)
    }

    fn refresh_view(&mut self) {
        let fresh = self.view_cache.key.as_ref().is_some_and(|k| {
            k.data_gen == self.data_gen
                && k.view == self.active_view
                && k.sort == self.sort_col
                && k.asc == self.sort_asc
                && k.query == self.search_query
        });
        if fresh {
            return;
        }

        let mut queue: Vec<usize> = match self.active_view {
            ActiveView::AllSongs | ActiveView::Stats => (0..self.tracks.len()).collect(),
            ActiveView::Playlist(p_idx) => self
                .playlists
                .get(p_idx)
                .map(|p| {
                    p.track_paths
                        .iter()
                        .filter_map(|path| self.track_index.get(path).copied())
                        .collect()
                })
                .unwrap_or_default(),
        };

        if self.sort_col != SortColumn::DefaultOrder {
            let tracks = &self.tracks;
            queue.sort_by(|&a, &b| {
                let (a, b) = (&tracks[a], &tracks[b]);
                let ord = match self.sort_col {
                    SortColumn::DefaultOrder => std::cmp::Ordering::Equal,
                    SortColumn::Title => a.title.to_lowercase().cmp(&b.title.to_lowercase()),
                    SortColumn::Artist => a.artist.to_lowercase().cmp(&b.artist.to_lowercase()),
                    SortColumn::Album => a.album.to_lowercase().cmp(&b.album.to_lowercase()),
                    SortColumn::Duration => a.duration_secs.cmp(&b.duration_secs),
                };
                if self.sort_asc { ord } else { ord.reverse() }
            });
        }

        let query = self.search_query.to_lowercase();
        let filtered = queue
            .iter()
            .copied()
            .filter(|&i| {
                let t = &self.tracks[i];
                query.is_empty()
                    || t.title.to_lowercase().contains(&query)
                    || t.artist.to_lowercase().contains(&query)
                    || t.album.to_lowercase().contains(&query)
            })
            .collect();

        self.view_cache = ViewCache {
            key: Some(ViewKey {
                data_gen: self.data_gen,
                view: self.active_view,
                sort: self.sort_col,
                asc: self.sort_asc,
                query: self.search_query.clone(),
            }),
            queue,
            filtered,
        };
    }

    fn queue_paths(&mut self) -> Vec<PathBuf> {
        self.refresh_view();
        self.view_cache
            .queue
            .iter()
            .map(|&i| self.tracks[i].path.clone())
            .collect()
    }

    // ---- playback -------------------------------------------------------------------

    fn load_cover(ctx: &egui::Context, name: &str, path: &Path, max_px: u32) -> Option<Art> {
        let bytes = library::extract_cover_bytes(path)?;
        load_texture_from_bytes(ctx, name, &bytes, max_px)
    }

    fn select_track_only(&mut self, ctx: &egui::Context, path: &Path) {
        if self.selected_track_path.as_deref() == Some(path) {
            return;
        }
        let Some(track) = self.track(path).cloned() else {
            return;
        };
        self.selected_track_path = Some(track.path.clone());
        self.tag_editor.load_from_track(&track);
        // Reuse the playing cover instead of decoding the same art twice.
        self.selected_cover = if self.playing_path.as_deref() == Some(path) {
            self.playing_art.as_ref().map(|a| a.tex.clone())
        } else {
            Self::load_cover(ctx, "selected_cover", path, THUMB_PX).map(|a| a.tex)
        };
        storage::trim_working_set();
    }

    fn play_track_by_path(&mut self, ctx: &egui::Context, path: &Path) {
        let Some(track) = self.track(path).cloned() else {
            return;
        };

        // Repeat-one replays keep their art; a new track crossfades from the old cover.
        if self.playing_path.as_deref() != Some(path) {
            self.prev_art = self.playing_art.take();
            self.playing_art = Self::load_cover(ctx, "playing_cover", &track.path, COVER_PX);
            self.art_changed_at = ctx.input(|i| i.time);
            self.lyrics = lyrics::load_lyrics_for_track(&track.path);
            self.lyrics_editing = false;
            self.lyrics_msg.clear();
            self.lyrics_last_active = None;
        }
        self.playing_path = Some(track.path.clone());
        self.selected_track_path = Some(track.path.clone());
        self.selected_cover = self.playing_art.as_ref().map(|a| a.tex.clone());
        self.listen.last_counted = None;
        self.tag_editor.load_from_track(&track);
        storage::trim_working_set();

        if let Some(bridge) = &mut self.media_bridge {
            bridge.set_metadata(&track);
        }

        if let Some(audio) = &mut self.audio {
            match audio.play_file(&track.path) {
                Ok(()) => self.status_msg = format!("Playing: {}", track.title),
                Err(e) => self.status_msg = e,
            }
        }
    }

    fn pick_random_index(&self, len: usize, exclude: Option<usize>) -> usize {
        if len <= 1 {
            return 0;
        }
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos() as usize)
            .unwrap_or(0);
        let mut idx = nanos % len;
        if Some(idx) == exclude {
            idx = (idx + 1) % len;
        }
        idx
    }

    fn advance_track(&mut self, ctx: &egui::Context, auto_advance: bool) {
        let queue = self.queue_paths();
        if queue.is_empty() {
            return;
        }

        if auto_advance && self.repeat_mode == RepeatMode::One {
            if let Some(current) = self.playing_path.clone() {
                self.play_track_by_path(ctx, &current);
                return;
            }
        }

        let current_pos = self
            .playing_path
            .as_ref()
            .and_then(|p| queue.iter().position(|q| q == p));

        if self.shuffle {
            let next_idx = self.pick_random_index(queue.len(), current_pos);
            self.play_track_by_path(ctx, &queue[next_idx]);
            return;
        }

        match current_pos {
            Some(pos) if pos + 1 < queue.len() => {
                self.play_track_by_path(ctx, &queue[pos + 1]);
            }
            Some(_) | None => {
                if self.repeat_mode == RepeatMode::All || !auto_advance {
                    self.play_track_by_path(ctx, &queue[0]);
                } else if let Some(audio) = &mut self.audio {
                    audio.stop();
                }
            }
        }
    }

    fn play_previous(&mut self, ctx: &egui::Context) {
        let queue = self.queue_paths();
        if queue.is_empty() {
            return;
        }

        let elapsed_secs = self.audio.as_ref().map(|a| a.position().as_secs()).unwrap_or(0);
        if elapsed_secs > 3 {
            if let Some(audio) = &mut self.audio {
                audio.seek(Duration::ZERO);
            }
            return;
        }

        let current_pos = self
            .playing_path
            .as_ref()
            .and_then(|p| queue.iter().position(|q| q == p));

        if self.shuffle {
            let prev_idx = self.pick_random_index(queue.len(), current_pos);
            self.play_track_by_path(ctx, &queue[prev_idx]);
            return;
        }

        let prev_idx = match current_pos {
            Some(0) => {
                if self.repeat_mode == RepeatMode::All {
                    queue.len() - 1
                } else {
                    0
                }
            }
            Some(pos) => pos - 1,
            None => 0,
        };
        self.play_track_by_path(ctx, &queue[prev_idx]);
    }

    // ---- library mutations ----------------------------------------------------------

    fn import_audio_files(&mut self, paths: Vec<PathBuf>, target_playlist: Option<usize>) {
        let mut added_to_lib = 0;
        let mut added_to_pl = 0;

        for path in paths {
            if !self.track_index.contains_key(&path) {
                self.track_index.insert(path.clone(), self.tracks.len());
                self.tracks.push(library::read_track_metadata(&path));
                added_to_lib += 1;
            }

            if let Some(pl) = target_playlist.and_then(|i| self.playlists.get_mut(i)) {
                if !pl.track_paths.contains(&path) {
                    pl.track_paths.push(path);
                    added_to_pl += 1;
                }
            }
        }

        if added_to_lib > 0 {
            self.persist_library();
        }
        if added_to_pl > 0 {
            self.persist_playlists();
        }
        if added_to_lib > 0 || added_to_pl > 0 {
            storage::trim_working_set();
            self.status_msg = match target_playlist {
                Some(p_idx) => {
                    let name = self
                        .playlists
                        .get(p_idx)
                        .map(|p| p.name.as_str())
                        .unwrap_or("playlist");
                    format!("Added {} track(s) to '{}'", added_to_pl, name)
                }
                None => format!("Imported {} track(s)", added_to_lib),
            };
        }
    }

    fn remove_track_from_library(&mut self, path: &Path) {
        if self.playing_path.as_deref() == Some(path) {
            if let Some(audio) = &mut self.audio {
                audio.stop();
            }
            self.playing_path = None;
            self.playing_art = None;
            self.prev_art = None;
            self.lyrics = None;
            self.lyrics_editing = false;
        }
        if self.selected_track_path.as_deref() == Some(path) {
            self.selected_track_path = None;
            self.selected_cover = None;
        }

        self.tracks.retain(|t| t.path != path);
        self.persist_library();

        let mut playlists_changed = false;
        for pl in &mut self.playlists {
            let before = pl.track_paths.len();
            pl.track_paths.retain(|p| p != path);
            if pl.track_paths.len() != before {
                playlists_changed = true;
            }
        }
        if playlists_changed {
            self.persist_playlists();
        }
        self.thumbs.forget(path);
        storage::trim_working_set();
        self.status_msg = "Removed track from library (file kept on disk)".to_string();
    }

    fn save_edited_tags(&mut self, ctx: &egui::Context) {
        let Some(target_path) = self.selected_track_path.clone() else {
            return;
        };
        let Some(&idx) = self.track_index.get(&target_path) else {
            return;
        };

        let parsed_year = self.tag_editor.year.trim().parse::<u32>().ok();

        // The decoder holds the file open, so only the playing track must stop to be written.
        let is_playing_file = self.playing_path.as_ref() == Some(&target_path);
        let was_playing = is_playing_file && self.playback_state() == PlaybackState::Playing;
        if is_playing_file {
            if let Some(audio) = &mut self.audio {
                audio.stop();
            }
        }
        let now = ctx.input(|i| i.time);

        match library::save_track_metadata(
            &target_path,
            &self.tag_editor.title,
            &self.tag_editor.artist,
            &self.tag_editor.album,
            parsed_year,
            self.tag_editor.pending_cover_path.as_deref(),
        ) {
            Ok(()) => {
                let updated = library::read_track_metadata(&target_path);
                self.tracks[idx] = updated.clone();
                self.persist_library();
                self.thumbs.forget(&target_path);

                self.tag_editor.load_from_track(&updated);
                self.tag_editor.set_feedback("Tags & cover saved to file!".to_string(), now);
                let art = Self::load_cover(ctx, "selected_cover", &updated.path, if is_playing_file { COVER_PX } else { THUMB_PX });
                self.selected_cover = art.as_ref().map(|a| a.tex.clone());
                if is_playing_file {
                    self.playing_art = art;
                    if let Some(bridge) = &mut self.media_bridge {
                        bridge.set_metadata(&updated);
                    }
                }
                storage::trim_working_set();

                if was_playing {
                    if let Some(audio) = &mut self.audio {
                        let _ = audio.play_file(&updated.path);
                    }
                }
            }
            Err(err) => {
                self.tag_editor.set_feedback(format!("Error: {err}"), now);
            }
        }
    }

    // ---- action dispatch ------------------------------------------------------------

    fn apply_actions(&mut self, ctx: &egui::Context) {
        for action in std::mem::take(&mut self.pending) {
            self.apply(ctx, action);
        }
    }

    fn apply(&mut self, ctx: &egui::Context, action: Action) {
        match action {
            Action::TogglePlay => {
                if self.playback_state() == PlaybackState::Stopped {
                    self.advance_track(ctx, false);
                } else if let Some(audio) = &mut self.audio {
                    audio.toggle_play_pause();
                }
            }
            Action::Stop => {
                if let Some(audio) = &mut self.audio {
                    audio.stop();
                }
            }
            Action::Next => self.advance_track(ctx, false),
            Action::Previous => self.play_previous(ctx),
            Action::Seek(pos) => {
                if let Some(audio) = &mut self.audio {
                    audio.seek(pos);
                }
            }
            Action::SeekBy(secs) => {
                if let Some(audio) = &mut self.audio {
                    let delta = Duration::from_secs(secs.unsigned_abs());
                    let pos = audio.position();
                    audio.seek(if secs >= 0 { pos + delta } else { pos.saturating_sub(delta) });
                }
            }
            Action::Play(path) => self.play_track_by_path(ctx, &path),
            Action::PlayFirst => {
                if let Some(first) = self.queue_paths().into_iter().next() {
                    self.play_track_by_path(ctx, &first);
                }
            }
            Action::Select(path) => self.select_track_only(ctx, &path),
            Action::Edit(path) => {
                self.select_track_only(ctx, &path);
                self.tag_drawer_open = true;
            }
            Action::Import { folder, playlist } => {
                let paths = if folder {
                    rfd::FileDialog::new()
                        .pick_folder()
                        .map(|dir| library::scan_folder(&dir).into_iter().map(|t| t.path).collect())
                } else {
                    rfd::FileDialog::new()
                        .add_filter("Audio Files", AUDIO_EXTS)
                        .pick_files()
                };
                if let Some(paths) = paths {
                    self.import_audio_files(paths, playlist);
                }
            }
            Action::AddToPlaylist(p_idx, path) => {
                if let Some(pl) = self.playlists.get_mut(p_idx) {
                    if !pl.track_paths.contains(&path) {
                        pl.track_paths.push(path);
                        self.persist_playlists();
                    }
                }
            }
            Action::RemoveFromPlaylist(p_idx, path) => {
                if let Some(pl) = self.playlists.get_mut(p_idx) {
                    pl.track_paths.retain(|p| p != &path);
                    self.persist_playlists();
                }
            }
            Action::RemoveFromLibrary(path) => self.remove_track_from_library(&path),
            Action::LyricsUpload => {
                let Some(track) = self.playing_path.clone() else { return };
                let Some(src) = rfd::FileDialog::new().add_filter("Lyrics", &["lrc", "txt"]).pick_file() else {
                    return;
                };
                let result = std::fs::read(&src)
                    .map_err(|e| format!("Cannot read file: {e}"))
                    .and_then(|bytes| {
                        let text = String::from_utf8_lossy(&bytes);
                        let data = lyrics::parse(&text).ok_or("That file has no lyrics in it")?;
                        storage::save_user_lyrics(&track, &text, data.extension())
                    });
                self.finish_lyrics_change(result, "Lyrics imported");
            }
            Action::LyricsSave { embed } => {
                let Some(track) = self.playing_path.clone() else { return };
                let text = self.lyrics_edit_buf.trim().to_owned();
                let mut result = match lyrics::parse(&text) {
                    Some(data) => storage::save_user_lyrics(&track, &text, data.extension()),
                    None => {
                        storage::clear_user_lyrics(&track);
                        Ok(())
                    }
                };
                if embed && result.is_ok() {
                    result = self.embed_lyrics(&track, &text);
                }
                if result.is_ok() {
                    self.lyrics_editing = false;
                }
                self.finish_lyrics_change(result, if embed { "Saved and embedded in file" } else { "Lyrics saved" });
            }
            Action::LyricsClear => {
                let Some(track) = self.playing_path.clone() else { return };
                storage::clear_user_lyrics(&track);
                self.finish_lyrics_change(Ok(()), "Rustify's copy removed");
                if self.lyrics.is_some() {
                    self.lyrics_msg = "Rustify's copy removed; showing the file's own lyrics".to_owned();
                }
            }
        }
    }

    fn finish_lyrics_change(&mut self, result: Result<(), String>, ok_msg: &str) {
        self.lyrics_msg = match result {
            Ok(()) => ok_msg.to_owned(),
            Err(e) => format!("Error: {e}"),
        };
        if let Some(track) = &self.playing_path {
            self.lyrics = lyrics::load_lyrics_for_track(track);
            self.lyrics_last_active = None;
        }
    }

    /// Writes the lyrics tag. The decoder holds the playing file open, so playback is
    /// stopped for the write and resumed at the same position and play/pause state.
    fn embed_lyrics(&mut self, track: &Path, text: &str) -> Result<(), String> {
        let state = self.playback_state();
        let pos = self.audio.as_ref().map(|a| a.position()).unwrap_or_default();
        if let Some(audio) = &mut self.audio {
            audio.stop();
        }
        let result = library::embed_lyrics(track, text);
        if state != PlaybackState::Stopped {
            if let Some(audio) = &mut self.audio {
                if audio.play_file(track).is_ok() {
                    audio.seek(pos);
                    if state == PlaybackState::Paused {
                        audio.toggle_play_pause();
                    }
                }
            }
        }
        result
    }

    fn collect_input(&mut self, ctx: &egui::Context) {
        let state = self.playback_state();
        let media_cmds = self.media_bridge.as_ref().map(|b| b.poll()).unwrap_or_default();
        for cmd in media_cmds {
            let action = match cmd {
                HardwareMediaCmd::Play if state != PlaybackState::Playing => Action::TogglePlay,
                HardwareMediaCmd::Pause if state == PlaybackState::Playing => Action::TogglePlay,
                HardwareMediaCmd::Play | HardwareMediaCmd::Pause => continue,
                HardwareMediaCmd::Toggle => Action::TogglePlay,
                HardwareMediaCmd::Next => Action::Next,
                HardwareMediaCmd::Previous => Action::Previous,
                HardwareMediaCmd::Stop => Action::Stop,
            };
            self.pending.push(action);
        }

        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::F)) {
            self.focus_search_next_frame = true;
        }
        if ctx.wants_keyboard_input() {
            return;
        }

        let pressed = |key| ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key));
        let modal_open = self.add_songs_modal_open || self.confirm_delete.is_some();
        let nothing_focused = ctx.memory(|m| m.focused().is_none());
        // Enter belongs to a focused button / modal when there is one.
        if !modal_open && nothing_focused && pressed(Key::Enter) {
            if let Some(path) = self.selected_track_path.clone() {
                self.pending.push(Action::Play(path));
            }
        }
        if self.fullscreen && pressed(Key::Escape) {
            self.toggle_fullscreen(ctx);
        }
        if self.tag_drawer_open && !modal_open && pressed(Key::Escape) {
            self.tag_drawer_open = false;
        }
        if pressed(Key::Space) {
            self.pending.push(Action::TogglePlay);
        }
        if pressed(Key::ArrowRight) {
            self.pending.push(Action::SeekBy(5));
        }
        if pressed(Key::ArrowLeft) {
            self.pending.push(Action::SeekBy(-5));
        }
        if pressed(Key::ArrowUp) {
            if let Some(audio) = &mut self.audio {
                audio.set_volume((audio.volume + 0.05).min(1.0));
                self.muted = false;
            }
        }
        if pressed(Key::ArrowDown) {
            if let Some(audio) = &mut self.audio {
                let vol = (audio.volume - 0.05).max(0.0);
                audio.set_volume(vol);
                self.muted = vol == 0.0;
            }
        }
    }
}

impl eframe::App for RustifyApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.audio.as_ref().is_some_and(|a| a.is_finished()) {
            self.advance_track(ctx, true);
        }
        self.collect_input(ctx);
        self.apply_actions(ctx);

        let playback_state = self.playback_state();
        let elapsed = self.audio.as_ref().map(|a| a.position()).unwrap_or(Duration::ZERO);
        let elapsed_secs = elapsed.as_secs();

        // Windows media overlay only needs updates on state change or a new second.
        if self.last_smtc != Some((playback_state, elapsed_secs)) {
            self.last_smtc = Some((playback_state, elapsed_secs));
            if let Some(bridge) = &mut self.media_bridge {
                bridge.set_playback(playback_state, elapsed);
            }
        }

        if playback_state == PlaybackState::Playing {
            if let Some(save) = self.listen.tick(self.playing_path.as_deref(), elapsed_secs) {
                self.cached_ram_mb = storage::current_process_ram_mb();
                if save {
                    storage::save_metrics(&self.listen.metrics);
                }
            }
        }

        let playing_track = self.playing_path.as_deref().and_then(|p| self.track(p)).cloned();
        let selected_track = self.selected_track_path.as_deref().and_then(|p| self.track(p)).cloned();

        if self.active_view != self.last_view {
            self.last_view = self.active_view;
            self.view_entered_at = ctx.input(|i| i.time);
        }

        if self.fullscreen {
            self.render_fullscreen(ctx, playing_track.as_ref(), playback_state, elapsed);
        } else {
            self.render_deck(ctx, playing_track.as_ref(), playback_state, elapsed);
            self.render_sidebar(ctx, playing_track.as_ref(), playback_state, elapsed);
            self.render_lyrics_panel(ctx, playing_track.as_ref(), elapsed);

            egui::TopBottomPanel::bottom("tag_editor_drawer")
                .resizable(true)
                .default_height(185.0)
                .height_range(160.0..=360.0)
                .frame(egui::Frame::new().fill(ui::PANEL).inner_margin(12.0))
                .show_animated(ctx, self.tag_drawer_open, |ui| {
                    let save_clicked = ui::render_tag_editor_drawer(
                        ui,
                        &mut self.tag_editor,
                        selected_track.as_ref(),
                        self.selected_cover.as_ref(),
                    );
                    if save_clicked {
                        self.save_edited_tags(ctx);
                    }
                });

            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(CANVAS).inner_margin(16.0))
                .show(ctx, |ui| match self.active_view {
                    ActiveView::Stats => self.render_stats_view(ui),
                    ActiveView::Playlist(p_idx) => {
                        self.render_playlist_banner(ctx, ui, p_idx);
                        self.render_track_table(ui);
                    }
                    ActiveView::AllSongs => self.render_track_table(ui),
                });
        }

        self.render_add_songs_modal(ctx);
        self.render_delete_confirm(ctx);
        self.apply_actions(ctx);

        // Repaint only while audio is moving; media keys wake us via the bridge,
        // and egui animations request their own frames.
        if self.playback_state() == PlaybackState::Playing {
            let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
            let interval = if minimized { 500 } else { 33 };
            ctx.request_repaint_after(Duration::from_millis(interval));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(path: &str, title: &str, secs: u64) -> Track {
        Track {
            path: PathBuf::from(path),
            title: title.into(),
            artist: String::new(),
            album: String::new(),
            year: None,
            duration_secs: secs,
            bitrate_kbps: None,
            sample_rate_hz: None,
        }
    }

    fn app_with(tracks: Vec<Track>, playlists: Vec<Playlist>) -> RustifyApp {
        let mut app = RustifyApp {
            audio: None,
            media_bridge: None,
            status_msg: String::new(),
            tracks,
            track_index: HashMap::new(),
            playlists,
            data_gen: 0,
            view_cache: ViewCache::default(),
            pending: Vec::new(),
            active_view: ActiveView::AllSongs,
            creating_playlist: false,
            new_playlist_name: String::new(),
            renaming_playlist: false,
            rename_playlist_buf: String::new(),
            selected_track_path: None,
            selected_cover: None,
            playing_path: None,
            playing_art: None,
            prev_art: None,
            art_changed_at: 0.0,
            last_view: ActiveView::AllSongs,
            view_entered_at: 0.0,
            spectrum_peaks: [0.0; 16],
            lyrics: None,
            lyrics_open: false,
            lyrics_editing: false,
            lyrics_edit_buf: String::new(),
            lyrics_msg: String::new(),
            lyrics_scroll_hold_until: 0.0,
            lyrics_last_active: None,
            confirm_delete: None,
            stats_cache: None,
            thumbs: ThumbCache::default(),
            search_query: String::new(),
            sort_col: SortColumn::DefaultOrder,
            sort_asc: true,
            tag_drawer_open: false,
            fullscreen: false,
            tag_editor: TagEditorState::default(),
            muted: false,
            pre_mute_volume: 0.8,
            add_songs_modal_open: false,
            add_songs_filter: String::new(),
            shuffle: false,
            repeat_mode: RepeatMode::Off,
            focus_search_next_frame: false,
            listen: ListenTracker::default(),
            last_smtc: None,
            cached_ram_mb: 0.0,
        };
        app.reindex();
        app
    }

    #[test]
    fn view_cache_sorts_filters_and_invalidates() {
        let mut app = app_with(
            vec![track("c.mp3", "Charlie", 30), track("a.mp3", "alpha", 90), track("b.mp3", "Bravo", 60)],
            vec![Playlist {
                name: "pl".into(),
                track_paths: vec!["b.mp3".into(), "missing.mp3".into(), "c.mp3".into()],
                cover_path: None,
            }],
        );

        app.refresh_view();
        assert_eq!(app.view_cache.queue, vec![0, 1, 2], "default order is library order");

        app.sort_col = SortColumn::Title;
        app.refresh_view();
        assert_eq!(app.view_cache.queue, vec![1, 2, 0], "title sort is case-insensitive");

        app.sort_asc = false;
        app.search_query = "R".into();
        app.refresh_view();
        assert_eq!(app.view_cache.queue, vec![0, 2, 1]);
        assert_eq!(app.view_cache.filtered, vec![0, 2], "search filters the table, not the queue");

        app.active_view = ActiveView::Playlist(0);
        app.sort_col = SortColumn::DefaultOrder;
        app.search_query.clear();
        app.refresh_view();
        assert_eq!(app.view_cache.queue, vec![2, 0], "playlist order kept, missing files skipped");

        app.playlists[0].track_paths.reverse();
        app.data_gen += 1; // what persist_playlists does
        app.refresh_view();
        assert_eq!(app.view_cache.queue, vec![0, 2]);
    }

    #[test]
    fn thumb_cache_remembers_misses_and_evicts_oldest() {
        let ctx = egui::Context::default();
        let tex = |name: &str| {
            Some(Art {
                tex: ctx.load_texture(name, ColorImage::example(), TextureOptions::LINEAR),
                tint: Color32::BLACK,
            })
        };
        let mut cache = ThumbCache::default();

        let mut probes = 0;
        for _ in 0..3 {
            cache.get_or_load(Path::new("no_art.mp3"), || {
                probes += 1;
                None
            });
        }
        assert_eq!(probes, 1, "a miss is probed on disk once");

        for i in 0..=THUMB_CAP {
            let name = format!("{i}.mp3");
            cache.get_or_load(Path::new(&name), || tex(&name));
        }
        assert_eq!(cache.hits.len(), THUMB_CAP);
        assert!(cache.hits.iter().all(|(p, _)| p != Path::new("0.mp3")), "oldest evicted");

        cache.forget(Path::new("no_art.mp3"));
        assert!(cache.get_or_load(Path::new("no_art.mp3"), || tex("x")).is_some());
    }

    #[test]
    fn ambient_tint_prefers_saturated_pixels() {
        // 3/4 near-black border, 1/4 vivid red: the tint should lean clearly red.
        let mut px = Vec::new();
        for i in 0..400 {
            px.extend_from_slice(if i % 4 == 0 { &[220, 30, 30, 255] } else { &[12, 12, 12, 255] });
        }
        let tint = ambient_tint(&px);
        assert!(tint.r() > 120 && tint.r() > tint.g() * 3, "got {tint:?}");
        assert_eq!(ambient_tint(&[]), Color32::from_rgb(40, 40, 48));
    }
}
