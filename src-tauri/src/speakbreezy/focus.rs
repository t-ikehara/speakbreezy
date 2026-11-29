//! Paste only into the window that had focus when recording started. If the
//! focus moved (or can't be told), the text goes to the clipboard instead and
//! the user is told (docs/speakbreezy/AGENTS.md, "守ること").

use std::sync::{Mutex, PoisonError};

use log::{info, warn};
use tauri::AppHandle;

use crate::clipboard::{self, PasteOutcome};

/// A top-level window, as its handle's value.
pub type WindowId = isize;

/// The window that had focus when the current recording started.
static TARGET: Mutex<Option<WindowId>> = Mutex::new(None);

/// Remembers the focused window. Called when a recording starts.
pub fn remember_target() {
    *TARGET.lock().unwrap_or_else(PoisonError::into_inner) = foreground_window();
}

/// The window remembered for the recording that is stopping, if any.
pub fn take_target() -> Option<WindowId> {
    TARGET.lock().unwrap_or_else(PoisonError::into_inner).take()
}

/// Whether the text must be copied instead of pasted: the focused window now
/// isn't the one from the start, or either can't be told.
pub fn should_copy_instead(started: Option<WindowId>, now: Option<WindowId>) -> bool {
    match (started, now) {
        (Some(started), Some(now)) => started != now,
        _ => true,
    }
}

/// Pastes `text` if the focus is where the recording started, or else copies
/// it to the clipboard and returns [`PasteOutcome::CopiedInstead`]. Call from
/// the paste thread, like [`clipboard::paste`].
pub fn paste_to_target(
    text: String,
    app: AppHandle,
    target: Option<WindowId>,
) -> Result<PasteOutcome, String> {
    if !GUARDED {
        return clipboard::paste(text, app);
    }
    let now = foreground_window();
    if !should_copy_instead(target, now) {
        return clipboard::paste(text, app);
    }
    info!(
        "Focus moved since recording started ({target:?} -> {now:?}); copying instead of pasting"
    );
    match clipboard::write_text_to_clipboard(&app, &text) {
        Ok(()) => Ok(PasteOutcome::CopiedInstead),
        Err(e) => {
            warn!("Couldn't copy the text after the focus moved: {e}");
            Err(e)
        }
    }
}

/// Only Windows can tell which window has focus here; elsewhere Handy pastes
/// as before.
const GUARDED: bool = cfg!(target_os = "windows");

#[cfg(target_os = "windows")]
fn foreground_window() -> Option<WindowId> {
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

    // SAFETY: GetForegroundWindow takes no arguments and only returns a handle.
    let window = unsafe { GetForegroundWindow() };
    (!window.is_invalid()).then_some(window.0 as WindowId)
}

#[cfg(not(target_os = "windows"))]
fn foreground_window() -> Option<WindowId> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_window_gets_the_paste() {
        assert!(!should_copy_instead(Some(10), Some(10)));
    }

    #[test]
    fn another_window_gets_a_copy() {
        assert!(should_copy_instead(Some(10), Some(20)));
    }

    #[test]
    fn an_unknown_window_gets_a_copy() {
        assert!(should_copy_instead(None, Some(10)));
        assert!(should_copy_instead(Some(10), None));
        assert!(should_copy_instead(None, None));
    }

    #[test]
    fn the_target_is_taken_once() {
        *TARGET.lock().unwrap() = Some(42);
        assert_eq!(take_target(), Some(42));
        assert_eq!(take_target(), None);
    }
}
