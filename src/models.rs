use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    pub path: PathBuf,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub year: Option<u32>,
    pub duration_secs: u64,
    pub bitrate_kbps: Option<u32>,
    pub sample_rate_hz: Option<u32>,
}

impl Track {
    pub fn formatted_duration(&self) -> String {
        let mins = self.duration_secs / 60;
        let secs = self.duration_secs % 60;
        format!("{:02}:{:02}", mins, secs)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackState {
    Stopped,
    Playing,
    Paused,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Playlist {
    pub name: String,
    pub track_paths: Vec<PathBuf>,
    pub cover_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatMode {
    Off,
    All,
    One,
}

impl RepeatMode {
    pub fn next(self) -> Self {
        match self {
            RepeatMode::Off => RepeatMode::All,
            RepeatMode::All => RepeatMode::One,
            RepeatMode::One => RepeatMode::Off,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            RepeatMode::Off => "RPT",
            RepeatMode::All => "RPT:ALL",
            RepeatMode::One => "RPT:1",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TrackMetric {
    pub play_count: u64,
    pub seconds_listened: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MetricsData {
    pub total_plays: u64,
    pub total_seconds_listened: u64,
    pub per_track: HashMap<PathBuf, TrackMetric>,
}
/// Listening-time accounting: one tick per playback second, a play counts after 10 s.
#[derive(Debug, Default)]
pub struct ListenTracker {
    pub metrics: MetricsData,
    pub session_secs: u64,
    pub last_counted: Option<PathBuf>,
    last_tick: u64,
}

impl ListenTracker {
    pub fn new(metrics: MetricsData) -> Self {
        Self { metrics, ..Default::default() }
    }

    /// Call every frame while playing. Returns None within the same second,
    /// otherwise Some(should_save_metrics).
    pub fn tick(&mut self, path: Option<&Path>, elapsed_secs: u64) -> Option<bool> {
        if elapsed_secs == self.last_tick {
            return None;
        }
        self.last_tick = elapsed_secs;
        let Some(path) = path else {
            return Some(false);
        };

        self.session_secs += 1;
        self.metrics.total_seconds_listened += 1;
        let entry = self.metrics.per_track.entry(path.to_path_buf()).or_default();
        entry.seconds_listened += 1;

        if elapsed_secs >= 10 && self.last_counted.as_deref() != Some(path) {
            entry.play_count += 1;
            self.metrics.total_plays += 1;
            self.last_counted = Some(path.to_path_buf());
            return Some(true);
        }
        Some(self.metrics.total_seconds_listened % 15 == 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listen_tracker_counts_one_play_after_ten_seconds() {
        let mut t = ListenTracker::default();
        let p = Path::new("song.mp3");

        assert_eq!(t.tick(Some(p), 1), Some(false));
        assert_eq!(t.tick(Some(p), 1), None, "same second must not double count");
        for s in 2..10 {
            t.tick(Some(p), s);
        }
        assert_eq!(t.metrics.total_plays, 0);
        assert_eq!(t.tick(Some(p), 10), Some(true));
        assert_eq!(t.tick(Some(p), 11), Some(false));
        assert_eq!(t.metrics.total_plays, 1, "play counted once per track start");
        assert_eq!(t.metrics.per_track[p].seconds_listened, 11);
        assert_eq!(t.session_secs, 11);

        assert_eq!(t.tick(None, 12), Some(false));
        assert_eq!(t.session_secs, 11, "no active track, no listening time");
    }
}
