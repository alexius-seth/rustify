use crate::models::{MetricsData, Playlist, Track};
use std::fs;
use std::path::{Path, PathBuf};

const DATA_DIR: &str = "data";
const COVERS_DIR: &str = "data/covers";
const LIBRARY_FILE: &str = "data/library_cache.json";
const PLAYLISTS_FILE: &str = "data/playlists.json";
const METRICS_FILE: &str = "data/metrics.json";
const LYRICS_DIR: &str = "data/lyrics";

fn ensure_dirs() {
    let _ = fs::create_dir_all(DATA_DIR);
    let _ = fs::create_dir_all(COVERS_DIR);
}

pub fn load_library() -> Vec<Track> {
    ensure_dirs();
    let Ok(raw) = fs::read_to_string(LIBRARY_FILE) else {
        return Vec::new();
    };
    let mut tracks: Vec<Track> = serde_json::from_str(&raw).unwrap_or_default();
    let before = tracks.len();
    tracks.retain(|t| t.path.exists());
    if tracks.len() != before {
        save_library(&tracks);
    }
    tracks
}

pub fn save_library(tracks: &[Track]) {
    ensure_dirs();
    if let Ok(json) = serde_json::to_string_pretty(tracks) {
        let _ = fs::write(LIBRARY_FILE, json);
    }
}

pub fn load_playlists() -> Vec<Playlist> {
    ensure_dirs();
    let Ok(raw) = fs::read_to_string(PLAYLISTS_FILE) else {
        return Vec::new();
    };
    let mut playlists: Vec<Playlist> = serde_json::from_str(&raw).unwrap_or_default();
    let mut dirty = false;

    for pl in &mut playlists {
        let before = pl.track_paths.len();
        pl.track_paths.retain(|p| p.exists());
        if pl.track_paths.len() != before {
            dirty = true;
        }
        if let Some(cover) = &pl.cover_path {
            if !cover.exists() {
                pl.cover_path = None;
                dirty = true;
            }
        }
    }

    if dirty {
        save_playlists(&playlists);
    }
    playlists
}

pub fn save_playlists(playlists: &[Playlist]) {
    ensure_dirs();
    if let Ok(json) = serde_json::to_string_pretty(playlists) {
        let _ = fs::write(PLAYLISTS_FILE, json);
    }
}

pub fn import_playlist_cover(source_path: &Path) -> Result<PathBuf, String> {
    ensure_dirs();
    let ext = source_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("png");
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let dest = PathBuf::from(COVERS_DIR).join(format!("cover_{stamp}.{ext}"));
    fs::copy(source_path, &dest).map_err(|e| format!("Failed to copy cover image: {e}"))?;
    Ok(dest)
}

pub fn load_metrics() -> MetricsData {
    ensure_dirs();
    let Ok(raw) = fs::read_to_string(METRICS_FILE) else {
        return MetricsData::default();
    };
    let mut metrics: MetricsData = serde_json::from_str(&raw).unwrap_or_default();
    let before = metrics.per_track.len();
    metrics.per_track.retain(|path, _| path.exists());
    if metrics.per_track.len() != before {
        save_metrics(&metrics);
    }
    metrics
}

pub fn save_metrics(metrics: &MetricsData) {
    ensure_dirs();
    if let Ok(json) = serde_json::to_string_pretty(metrics) {
        let _ = fs::write(METRICS_FILE, json);
    }
}

#[cfg(target_os = "windows")]
pub fn current_process_ram_mb() -> f32 {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> isize;
    }

    #[link(name = "psapi")]
    unsafe extern "system" {
        fn K32QueryWorkingSet(
            hprocess: isize,
            pv: *mut usize,
            cb: u32,
        ) -> i32;
    }

    unsafe {
        let proc = GetCurrentProcess();
        // First call with a small buffer to read the required entry count in buf[0]
        let mut count_buf = [0usize; 2];
        let _ = K32QueryWorkingSet(
            proc,
            count_buf.as_mut_ptr(),
            std::mem::size_of_val(&count_buf) as u32,
        );

        let total_entries = count_buf[0].saturating_add(256);
        let mut ws_info = vec![0usize; total_entries + 1];
        let byte_size = (ws_info.len() * std::mem::size_of::<usize>()) as u32;

        if K32QueryWorkingSet(proc, ws_info.as_mut_ptr(), byte_size) != 0 {
            let entry_count = ws_info[0].min(ws_info.len() - 1);
            // Bit 8 (0x100) in each PSAPI_WORKING_SET_BLOCK is the Shared flag
            let private_pages = ws_info[1..=entry_count]
                .iter()
                .filter(|&&block| (block & 0x100) == 0)
                .count();
            // Each standard x64 Windows page is 4 KB (4096 bytes)
            return (private_pages * 4096) as f32 / (1024.0 * 1024.0);
        }
    }
    0.0
}

#[cfg(target_os = "windows")]
pub fn trim_working_set() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> isize;
    }
    #[link(name = "psapi")]
    unsafe extern "system" {
        fn K32EmptyWorkingSet(process: isize) -> i32;
    }
    unsafe {
        let _ = K32EmptyWorkingSet(GetCurrentProcess());
    }
}



/// Windows "Show animations in Windows" (Settings → Accessibility → Visual effects).
/// Rustify turns its UI motion off when this is disabled.
pub fn system_animations_enabled() -> bool {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SystemParametersInfoW(action: u32, param: u32, pv: *mut std::ffi::c_void, win_ini: u32) -> i32;
    }
    const SPI_GETCLIENTAREAANIMATION: u32 = 0x1042;
    let mut enabled: i32 = 1;
    let ok = unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&mut enabled as *mut i32).cast(), 0)
    };
    ok == 0 || enabled != 0 // if the query fails, keep animations on
}

/// data/lyrics/<fnv64 of track path>: FNV-1a is stable across Rust releases
/// (std's DefaultHasher is not), and tracks with the same file name in different
/// folders get different entries.
fn lyrics_base(track: &Path) -> PathBuf {
    let hash = track
        .to_string_lossy()
        .bytes()
        .fold(0xcbf29ce484222325_u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    PathBuf::from(LYRICS_DIR).join(format!("{hash:016x}"))
}

/// Rustify's saved lyrics for a track (uploaded or edited in the app), if any.
pub fn read_user_lyrics(track: &Path) -> Option<String> {
    let base = lyrics_base(track);
    ["lrc", "txt"]
        .iter()
        .find_map(|ext| fs::read(base.with_extension(ext)).ok())
        .map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// Saves lyrics as data/lyrics/<hash>.<ext> ("lrc" or "txt"), replacing the other kind.
pub fn save_user_lyrics(track: &Path, text: &str, ext: &str) -> Result<(), String> {
    fs::create_dir_all(LYRICS_DIR).map_err(|e| format!("Cannot create lyrics folder: {e}"))?;
    let base = lyrics_base(track);
    fs::write(base.with_extension(ext), text).map_err(|e| format!("Failed to save lyrics: {e}"))?;
    let other = if ext == "lrc" { "txt" } else { "lrc" };
    let _ = fs::remove_file(base.with_extension(other));
    Ok(())
}

/// Removes Rustify's saved copy; sidecar files and embedded tags are left untouched.
pub fn clear_user_lyrics(track: &Path) {
    let base = lyrics_base(track);
    for ext in ["lrc", "txt"] {
        let _ = fs::remove_file(base.with_extension(ext));
    }
}

#[cfg(test)]
mod lyrics_key_tests {
    use super::*;

    #[test]
    fn lyrics_key_is_stable_and_folder_specific() {
        let a = lyrics_base(Path::new("C:/Music/A/song.mp3"));
        assert_eq!(a, lyrics_base(Path::new("C:/Music/A/song.mp3")));
        assert_ne!(a, lyrics_base(Path::new("C:/Music/B/song.mp3")));
        // Pinned so a future refactor can't silently orphan users' saved lyrics.
        assert_eq!(lyrics_base(Path::new("")), PathBuf::from(LYRICS_DIR).join("cbf29ce484222325"));
    }
}
