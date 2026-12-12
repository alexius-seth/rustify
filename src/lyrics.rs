use crate::{library, storage};
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct LyricLine {
    pub timestamp_secs: f32,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LyricsData {
    Synced(Vec<LyricLine>),
    Plain(String),
}

/// `mm:ss`, `mm:ss.xx` or `mm:ss.xxx` → seconds. Rejects id tags like `ar:Artist`.
fn parse_timestamp(s: &str) -> Option<f32> {
    let (mins, secs) = s.split_once(':')?;
    let mins: u32 = mins.trim().parse().ok()?;
    let secs: f32 = secs.trim().parse().ok()?;
    (0.0..60.0).contains(&secs).then_some(mins as f32 * 60.0 + secs)
}

/// LRC when any line carries a timestamp (metadata and malformed lines are dropped),
/// otherwise plain text. None for empty input.
pub fn parse(raw: &str) -> Option<LyricsData> {
    let raw = raw.trim_start_matches('\u{feff}').trim();
    if raw.is_empty() {
        return None;
    }

    let mut lines = Vec::new();
    for line in raw.lines() {
        let mut rest = line.trim();
        let mut stamps = Vec::new();
        while let Some(tag) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            match parse_timestamp(tag.0) {
                Some(t) => stamps.push(t),
                None => break, // [ar:...] style metadata, or garbage
            }
            rest = tag.1.trim_start();
        }
        for t in stamps {
            lines.push(LyricLine { timestamp_secs: t, text: rest.trim_end().to_owned() });
        }
    }

    if lines.is_empty() {
        return Some(LyricsData::Plain(raw.to_owned()));
    }
    lines.sort_by(|a, b| a.timestamp_secs.total_cmp(&b.timestamp_secs));
    Some(LyricsData::Synced(lines))
}

impl LyricsData {
    /// Editable text: `[mm:ss.xx] line` per synced line, or the plain text.
    pub fn to_text(&self) -> String {
        match self {
            LyricsData::Plain(text) => text.clone(),
            LyricsData::Synced(lines) => lines
                .iter()
                .map(|l| {
                    let m = (l.timestamp_secs / 60.0).floor();
                    format!("[{:02}:{:05.2}] {}", m as u32, (l.timestamp_secs - m * 60.0).min(59.99), l.text)
                })
                .collect::<Vec<_>>()
                .join("\n"),
        }
    }

    /// File extension to store this kind of lyrics under.
    pub fn extension(&self) -> &'static str {
        match self {
            LyricsData::Synced(_) => "lrc",
            LyricsData::Plain(_) => "txt",
        }
    }
}

fn read_text(path: &Path) -> Option<String> {
    std::fs::read(path).ok().map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// Lookup chain: Rustify's own copy in data/lyrics/ (what upload and edit write), then a
/// `<stem>.lrc` / `<stem>.txt` sidecar next to the audio file, then the embedded lyrics tag.
pub fn load_lyrics_for_track(track_path: &Path) -> Option<LyricsData> {
    storage::read_user_lyrics(track_path)
        .and_then(|t| parse(&t))
        .or_else(|| {
            ["lrc", "txt"]
                .iter()
                .find_map(|ext| read_text(&track_path.with_extension(ext)).and_then(|t| parse(&t)))
        })
        .or_else(|| library::read_embedded_lyrics(track_path).and_then(|t| parse(&t)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(t: f32, s: &str) -> LyricLine {
        LyricLine { timestamp_secs: t, text: s.into() }
    }

    #[test]
    fn parses_single_and_multi_timestamps_sorted() {
        let lrc = "[ar:Someone]\n[00:12.00][01:04.50] Chorus line\n[00:05.123]First\n[00:30]No fraction";
        assert_eq!(
            parse(lrc),
            Some(LyricsData::Synced(vec![
                line(5.123, "First"),
                line(12.0, "Chorus line"),
                line(30.0, "No fraction"),
                line(64.5, "Chorus line"),
            ]))
        );
    }

    #[test]
    fn drops_malformed_lines_but_keeps_empty_instrumental_ones() {
        let lrc = "[00:01.00]ok\n[xx:yy]bad\n[00:99.00]bad seconds\n[00:02.00\nplain stray text\n[00:03.00]";
        assert_eq!(parse(lrc), Some(LyricsData::Synced(vec![line(1.0, "ok"), line(3.0, "")])));
    }

    #[test]
    fn plain_text_fallback_and_empty_input() {
        assert_eq!(parse("\u{feff}  Verse one\nVerse two \n"), Some(LyricsData::Plain("Verse one\nVerse two".into())));
        assert_eq!(parse("[ti:Only metadata]"), Some(LyricsData::Plain("[ti:Only metadata]".into())));
        assert_eq!(parse("  \n "), None);
    }

    #[test]
    fn editable_text_round_trips() {
        let synced = parse("[01:04.50]Chorus\n[00:05.10]First").unwrap();
        assert_eq!(synced.to_text(), "[00:05.10] First\n[01:04.50] Chorus");
        assert_eq!(parse(&synced.to_text()), Some(synced));
    }
}
