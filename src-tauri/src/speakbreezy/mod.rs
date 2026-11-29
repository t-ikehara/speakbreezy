//! SpeakBreezy's own code, kept apart from upstream's files.
//!
//! The display name is not here: it is `productName` in `tauri.conf.json`,
//! read at runtime with `app.package_info().name`.

use std::collections::HashMap;

use crate::settings::{KeyboardImplementation, ShortcutBinding};

/// Self-update stays off: upstream's update feed would replace this fork with
/// Handy, and this fork publishes no feed of its own.
pub const SELF_UPDATE_ENABLED: bool = false;

/// Auto Submit (pressing Enter after a paste) stays off whatever the stored
/// setting says: a person reads the text before anything runs.
pub const AUTO_SUBMIT_ENABLED: bool = false;

/// Whether to press Enter after a paste, given the stored `auto_submit` setting.
pub fn effective_auto_submit(setting: bool) -> bool {
    setting && AUTO_SUBMIT_ENABLED
}

/// Refuses a request to turn Auto Submit on. Turning it off is always allowed.
pub fn check_auto_submit_change(enabled: bool) -> Result<(), String> {
    if enabled && !AUTO_SUBMIT_ENABLED {
        return Err("Auto Submit is disabled in this app".into());
    }
    Ok(())
}

/// The Windows default for the dictation shortcut: the Muhenkan key, held to
/// record or tapped to toggle. Only the handy-keys implementation knows it.
#[cfg(target_os = "windows")]
pub const DEFAULT_TRANSCRIBE_SHORTCUT: &str = "nonconvert";

/// Upstream's Windows default, which stores written before the change keep.
#[cfg(target_os = "windows")]
const UPSTREAM_TRANSCRIBE_SHORTCUT: &str = "ctrl+space";

/// Moves a stored `transcribe` binding from upstream's default to ours: the
/// default always, the current key only if the user never changed it and
/// handy-keys (the only implementation that knows Muhenkan) is in use.
/// Returns whether anything changed. Reset uses the stored default, so a store
/// left on upstream's default would reset to Ctrl+Space.
#[cfg(target_os = "windows")]
pub fn migrate_transcribe_shortcut(
    bindings: &mut HashMap<String, ShortcutBinding>,
    implementation: KeyboardImplementation,
) -> bool {
    let Some(binding) = bindings.get_mut("transcribe") else {
        return false;
    };
    if binding.default_binding != UPSTREAM_TRANSCRIBE_SHORTCUT {
        return false;
    }
    if binding.current_binding == UPSTREAM_TRANSCRIBE_SHORTCUT
        && implementation == KeyboardImplementation::HandyKeys
    {
        binding.current_binding = DEFAULT_TRANSCRIBE_SHORTCUT.to_string();
    }
    binding.default_binding = DEFAULT_TRANSCRIBE_SHORTCUT.to_string();
    true
}

#[cfg(not(target_os = "windows"))]
pub fn migrate_transcribe_shortcut(
    _bindings: &mut HashMap<String, ShortcutBinding>,
    _implementation: KeyboardImplementation,
) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_submit_is_never_effective() {
        assert!(!effective_auto_submit(true));
        assert!(!effective_auto_submit(false));
    }

    #[test]
    fn auto_submit_cannot_be_turned_on() {
        assert!(check_auto_submit_change(true).is_err());
        assert!(check_auto_submit_change(false).is_ok());
    }
}

#[cfg(all(test, target_os = "windows"))]
mod shortcut_tests {
    use super::*;

    fn bindings(default: &str, current: &str) -> HashMap<String, ShortcutBinding> {
        HashMap::from([(
            "transcribe".to_string(),
            ShortcutBinding {
                id: "transcribe".to_string(),
                name: "Transcribe".to_string(),
                description: String::new(),
                default_binding: default.to_string(),
                current_binding: current.to_string(),
            },
        )])
    }

    #[test]
    fn default_shortcut_is_the_muhenkan_key() {
        let hotkey: handy_keys::Hotkey = DEFAULT_TRANSCRIBE_SHORTCUT.parse().unwrap();
        assert_eq!(hotkey.key, Some(handy_keys::Key::NonConvert));
        assert!(hotkey.modifiers.is_empty());
    }

    const HANDY_KEYS: KeyboardImplementation = KeyboardImplementation::HandyKeys;

    #[test]
    fn untouched_upstream_shortcut_moves_to_muhenkan() {
        let mut b = bindings("ctrl+space", "ctrl+space");
        assert!(migrate_transcribe_shortcut(&mut b, HANDY_KEYS));
        assert_eq!(b["transcribe"].default_binding, "nonconvert");
        assert_eq!(b["transcribe"].current_binding, "nonconvert");
    }

    #[test]
    fn a_key_the_user_chose_is_kept() {
        let mut b = bindings("ctrl+space", "f13");
        assert!(migrate_transcribe_shortcut(&mut b, HANDY_KEYS));
        assert_eq!(b["transcribe"].default_binding, "nonconvert");
        assert_eq!(b["transcribe"].current_binding, "f13");
    }

    #[test]
    fn tauri_implementation_keeps_a_key_it_can_register() {
        let mut b = bindings("ctrl+space", "ctrl+space");
        assert!(migrate_transcribe_shortcut(
            &mut b,
            KeyboardImplementation::Tauri
        ));
        assert_eq!(b["transcribe"].default_binding, "nonconvert");
        assert_eq!(b["transcribe"].current_binding, "ctrl+space");
    }

    #[test]
    fn migrated_store_is_left_alone() {
        let mut b = bindings("nonconvert", "ctrl+space");
        assert!(!migrate_transcribe_shortcut(&mut b, HANDY_KEYS));
        assert_eq!(b["transcribe"].current_binding, "ctrl+space");
    }
}
