//! SpeakBreezy's own code, kept apart from upstream's files.
//!
//! The display name is not here: it is `productName` in `tauri.conf.json`,
//! read at runtime with `app.package_info().name`, or with `brand::name()`
//! where there is no `AppHandle`.

pub mod apply_log;
pub mod brand;
pub mod bulk_add;
pub mod correction;
pub mod custom_modes;
pub mod deadline;
pub mod focus;
pub mod latency;
pub mod layer_file;
pub mod learned;
pub mod llm;
pub mod logs;
pub mod overlay;
pub mod recordings;
pub mod redo;
pub mod regress;
pub mod replacements;
pub mod standard;
pub mod suspicious;
pub mod target;
pub mod unfixed;
pub mod vocabulary;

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

/// The default wait between writing the clipboard and sending the paste keys.
/// Windows writes the clipboard before `write_text` returns, so the target
/// reads the transcript without one; other platforms keep upstream's 60ms.
pub fn default_paste_delay_ms() -> u64 {
    if cfg!(target_os = "windows") {
        0
    } else {
        60
    }
}

/// Catalog id of the speech model chosen in Phase 0 (Whisper Large v3 Turbo,
/// at the catalog's default Q8_0 file). The front end names it in
/// `src/speakbreezy/models.ts`.
pub const DEFAULT_MODEL: &str = "whisper-large-v3-turbo";

/// The editorial rank a catalog model sorts by (lower first), given
/// upstream's: the default model goes ahead of every model upstream ranks, so
/// it is the one picked when several are on disk and none is selected.
pub fn model_rank(catalog_id: &str, upstream: Option<u32>) -> Option<u32> {
    if catalog_id == DEFAULT_MODEL {
        Some(0)
    } else {
        upstream
    }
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

    #[test]
    fn new_settings_paste_without_waiting_on_windows_only() {
        let expected = if cfg!(target_os = "windows") { 0 } else { 60 };
        assert_eq!(default_paste_delay_ms(), expected);
        assert_eq!(
            crate::settings::get_default_settings().paste_delay_ms,
            expected
        );
    }

    #[test]
    fn default_model_ranks_ahead_of_every_other_model() {
        let default = crate::catalog::CATALOG
            .iter()
            .find(|d| d.id.contains("/whisper-large-v3-turbo-Q8_0.gguf"))
            .expect("the default model is in the catalog");
        let rank = crate::catalog::rank_of(&default.id);
        for d in crate::catalog::CATALOG.iter() {
            if d.id != default.id {
                let other = crate::catalog::rank_of(&d.id);
                assert!(rank < other, "{} ranks ahead of the default", d.id);
            }
        }
    }

    #[test]
    fn other_models_keep_upstream_rank() {
        assert_eq!(model_rank("whisper-medium", Some(5)), Some(5));
        assert_eq!(model_rank("whisper-small", None), None);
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
