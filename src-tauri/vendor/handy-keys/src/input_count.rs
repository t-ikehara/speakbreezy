//! SpeakBreezy: a count of what the user did with the keyboard and mouse, so
//! an app can tell whether anything happened between two moments (a paste
//! and a later shortcut) without seeing what it was.
//!
//! Counted: presses of keys that aren't modifiers and that no hotkey
//! swallowed, and presses of mouse buttons. Not counted: modifiers (a
//! hotkey's Ctrl reaches the app), releases, moves, the wheel, and input
//! that enigo sent (it marks its events with [`ENIGO_MARKER`]).

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

/// The `dwExtraInfo` enigo stamps on the input it sends (enigo's
/// `EVENT_MARKER`).
pub const ENIGO_MARKER: usize = 100;

static COUNT: AtomicU64 = AtomicU64::new(0);
static HOOKS: AtomicUsize = AtomicUsize::new(0);

/// How many times the user pressed a key or a mouse button, or `None` while
/// nothing is watching (no hook running, or not Windows).
pub fn user_input_count() -> Option<u64> {
    (HOOKS.load(Ordering::SeqCst) > 0).then(|| COUNT.load(Ordering::SeqCst))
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
