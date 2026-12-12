//! SpeakBreezy: a count of what the user did with the keyboard and mouse, so
//! an app can tell whether anything happened between two moments (a paste
//! and a later shortcut) without seeing what it was.
//!
//! Counted: presses of keys that aren't modifiers and that no hotkey
//! swallowed, presses of mouse buttons, and turns of the wheel. Not counted:
//! modifiers (a hotkey's Ctrl reaches the app), releases, moves, and input
//! that enigo sent (it marks its events with [`ENIGO_MARKER`]).

use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};

/// The `dwExtraInfo` enigo stamps on the input it sends (enigo's
/// `EVENT_MARKER`).
pub const ENIGO_MARKER: usize = 100;

static COUNT: AtomicU64 = AtomicU64::new(0);
static HOOKS: AtomicUsize = AtomicUsize::new(0);
static MODIFIERS: AtomicU32 = AtomicU32::new(0);

/// How many times the user pressed a key or a mouse button, or `None` while
/// nothing is watching (no hook running, or not Windows).
pub fn user_input_count() -> Option<u64> {
    (HOOKS.load(Ordering::SeqCst) > 0).then(|| COUNT.load(Ordering::SeqCst))
}

/// Whether a modifier (Shift, Ctrl, Alt, Win) is held, by the presses and
/// releases the hook saw, or `None` while nothing is watching. Not from the
/// system's async key state, which can report a released key as down for
/// seconds after a hotkey swallowed a key.
pub fn modifiers_held() -> Option<bool> {
    (HOOKS.load(Ordering::SeqCst) > 0).then(|| MODIFIERS.load(Ordering::SeqCst) != 0)
}

/// A modifier's press or release (its `Modifiers` bits).
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) fn note_modifier(bits: u32, is_key_down: bool) {
    note_modifier_in(&MODIFIERS, bits, is_key_down);
}

fn note_modifier_in(modifiers: &AtomicU32, bits: u32, is_key_down: bool) {
    if is_key_down {
        modifiers.fetch_or(bits, Ordering::SeqCst);
    } else {
        modifiers.fetch_and(!bits, Ordering::SeqCst);
    }
}

/// Drops the modifiers the listener found released after missing their
/// release (a secure desktop). Never adds one: the async key state can
/// claim a released key is down.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) fn keep_only_modifiers(bits: u32) {
    keep_only_modifiers_in(&MODIFIERS, bits);
}

fn keep_only_modifiers_in(modifiers: &AtomicU32, bits: u32) {
    modifiers.fetch_and(bits, Ordering::SeqCst);
}

/// Whether a key event is the user pressing a key: a press that no hotkey
/// swallowed and that enigo didn't send. Modifiers are left out by the caller.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) fn counts_key(is_key_down: bool, blocked: bool, extra_info: usize) -> bool {
    is_key_down && !blocked && extra_info != ENIGO_MARKER
}

/// Whether a mouse event is the user pressing a button or turning the wheel
/// (a terminal can turn the wheel into arrow keys that move the cursor).
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) fn counts_mouse(button_down_or_wheel: bool, blocked: bool, extra_info: usize) -> bool {
    button_down_or_wheel && !blocked && extra_info != ENIGO_MARKER
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) fn note() {
    COUNT.fetch_add(1, Ordering::SeqCst);
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) fn hooks_started() {
    // Only the first hook starts from nothing; a second listener (recording
    // a new shortcut) must not drop what the running one saw held.
    if HOOKS.load(Ordering::SeqCst) == 0 {
        MODIFIERS.store(0, Ordering::SeqCst);
    }
    HOOKS.fetch_add(1, Ordering::SeqCst);
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) fn hooks_stopped() {
    HOOKS.fetch_sub(1, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifiers_follow_presses_and_releases_only() {
        let modifiers = AtomicU32::new(0);
        note_modifier_in(&modifiers, 0b10, true);
        note_modifier_in(&modifiers, 0b100, true);
        note_modifier_in(&modifiers, 0b10, false);
        assert_eq!(modifiers.load(Ordering::SeqCst), 0b100);
        keep_only_modifiers_in(&modifiers, 0b110);
        assert_eq!(modifiers.load(Ordering::SeqCst), 0b100, "never adds");
        keep_only_modifiers_in(&modifiers, 0);
        assert_eq!(modifiers.load(Ordering::SeqCst), 0, "a missed release");
    }

    #[test]
    fn only_the_users_unswallowed_presses_count() {
        assert!(counts_key(true, false, 0));
        assert!(!counts_key(false, false, 0), "a release");
        assert!(!counts_key(true, true, 0), "a hotkey's key");
        assert!(!counts_key(true, false, ENIGO_MARKER), "sent by enigo");
        assert!(counts_mouse(true, false, 0));
        assert!(!counts_mouse(false, false, 0), "a move or a release");
        assert!(!counts_mouse(true, true, 0), "a hotkey's button");
        assert!(!counts_mouse(true, false, ENIGO_MARKER), "sent by enigo");
    }
}
