//! Paste only into the window that had focus when recording started. If the
//! focus moved (or can't be told), the text goes to the clipboard instead and
//! the user is told (docs/speakbreezy/AGENTS.md, "守ること").

use std::sync::{Mutex, PoisonError};

use log::info;
use tauri::AppHandle;

use crate::clipboard::{self, PasteOutcome};
use crate::settings::PasteMethod;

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

/// Whether a paste with `paste_method` must become a copy. Only methods that
/// send keys to the focused window are guarded, and only where the focused
/// window can be told (Windows).
fn guard(
    guarded: bool,
    paste_method: PasteMethod,
    started: Option<WindowId>,
    now: impl FnOnce() -> Option<WindowId>,
) -> bool {
    if !guarded || !clipboard::sends_keys(paste_method) {
        return false;
    }
    let now = now();
    let copy = should_copy_instead(started, now);
    if copy {
        info!("Focus moved since recording started ({started:?} -> {now:?}); copying instead of pasting");
    }
    copy
}

/// Pastes `text` if the focus is where the recording started, or else copies
/// it to the clipboard and returns [`PasteOutcome::CopiedInstead`]. The focus
/// is checked under the paste lock, right before pasting. Call from the paste
/// thread, like [`clipboard::paste`].
pub fn paste_to_target(
    text: String,
    app: AppHandle,
    target: Option<WindowId>,
) -> Result<PasteOutcome, String> {
    clipboard::paste(text, app, |settings| {
        guard(GUARDED, settings.paste_method, target, foreground_window)
    })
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
    fn methods_that_send_keys_are_guarded() {
        for method in [
            PasteMethod::CtrlV,
            PasteMethod::CtrlShiftV,
            PasteMethod::ShiftInsert,
            PasteMethod::Direct,
        ] {
            assert!(guard(true, method, Some(1), || Some(2)), "{method:?}");
            assert!(!guard(true, method, Some(1), || Some(1)), "{method:?}");
        }
    }

    #[test]
    fn methods_without_keys_and_other_platforms_paste_as_before() {
        for method in [PasteMethod::None, PasteMethod::ExternalScript] {
            assert!(!guard(true, method, Some(1), || Some(2)), "{method:?}");
        }
        assert!(!guard(false, PasteMethod::CtrlV, None, || None));
    }

    #[test]
    fn the_target_is_taken_once() {
        *TARGET.lock().unwrap() = Some(42);
        assert_eq!(take_target(), Some(42));
        assert_eq!(take_target(), None);
    }
}
