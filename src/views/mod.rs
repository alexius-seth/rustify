//! Panel renderers. Each is an `impl RustifyApp` block: it reads app state and
//! pushes `Action`s into `self.pending` instead of running playback/library logic inline.

mod add_songs;
mod banner;
mod deck;
mod fullscreen;
mod lyrics;
mod sidebar;
mod stats;
mod table;
