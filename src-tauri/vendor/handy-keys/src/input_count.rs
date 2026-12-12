//! SpeakBreezy: a count of what the user did with the keyboard and mouse, so
//! an app can tell whether anything happened between two moments (a paste
//! and a later shortcut) without seeing what it was.
//!
//! Counted: presses of keys that aren't modifiers and that no hotkey
//! swallowed, presses of mouse buttons, and turns of the wheel. Not counted:
//! modifiers (a hotkey's Ctrl reaches the app), releases, moves, and input
//! that enigo sent (it marks its events with [`ENIGO_MARKER`]).

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

/// The `dwExtraInfo` enigo stamps on the input it sends (enigo's
/// `EVENT_MARKER`).
pub const ENIGO_MARKER: usize = 100;

static COUNT: AtomicU64 = AtomicU64::new(0);
static HOOKS: AtomicUsize = AtomicUsize::new(0);
static MODIFIERS_HELD: AtomicBool = AtomicBool::new(false);

/// How many times the user pressed a key or a mouse button, or `None` while
/// nothing is watching (no hook running, or not Windows).
pub fn user_input_count() -> Option<u64> {
    (HOOKS.load(Ordering::SeqCst) > 0).then(|| COUNT.load(Ordering::SeqCst))
}

/// Whether the hook last saw a modifier (Shift, Ctrl, Alt, Win) held, or
/// `None` while nothing is watching. Read from the hook's own events, as the
/// system's async key state can still report a released Shift as down.
pub fn modifiers_held() -> Option<bool> {
    (HOOKS.load(Ordering::SeqCst) > 0).then(|| MODIFIERS_HELD.load(Ordering::SeqCst))
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) fn set_modifiers_held(held: bool) {
    MODIFIERS_HELD.store(held, Ordering::SeqCst);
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
