//! SpeakBreezy's own code, kept apart from upstream's files.
//!
//! The display name is not here: it is `productName` in `tauri.conf.json`,
//! read at runtime with `app.package_info().name`.

/// Self-update stays off: upstream's update feed would replace this fork with
/// Handy, and this fork publishes no feed of its own.
pub const SELF_UPDATE_ENABLED: bool = false;

/// The Windows default for the dictation shortcut: the Muhenkan key, held to
/// record or tapped to toggle. Only the handy-keys implementation knows it.
#[cfg(target_os = "windows")]
pub const DEFAULT_TRANSCRIBE_SHORTCUT: &str = "nonconvert";

#[cfg(test)]
mod tests {
    #[cfg(target_os = "windows")]
    #[test]
    fn default_shortcut_is_the_muhenkan_key() {
        let hotkey: handy_keys::Hotkey = super::DEFAULT_TRANSCRIBE_SHORTCUT.parse().unwrap();
        assert_eq!(hotkey.key, Some(handy_keys::Key::NonConvert));
        assert!(hotkey.modifiers.is_empty());
    }
}
