//! SpeakBreezy's own code, kept apart from upstream's files.
//!
//! The display name is not here: it is `productName` in `tauri.conf.json`,
//! read at runtime with `app.package_info().name`.

/// Self-update stays off: upstream's update feed would replace this fork with
/// Handy, and this fork publishes no feed of its own.
pub const SELF_UPDATE_ENABLED: bool = false;
