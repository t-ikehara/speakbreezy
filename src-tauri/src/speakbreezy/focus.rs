//! Paste only into the window that had focus when recording started. If the
//! focus moved (or can't be told), the text goes to the clipboard instead and
//! the user is told (docs/speakbreezy/AGENTS.md, "守ること").

use std::cell::RefCell;
use std::sync::{Mutex, PoisonError};

use log::info;
use tauri::AppHandle;

use super::target;
use crate::clipboard::{self, PasteOutcome, PastePlan};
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
    now: Option<WindowId>,
) -> bool {
    if !guarded || !clipboard::sends_keys(paste_method) {
        return false;
    }
    let copy = should_copy_instead(started, now);
    if copy {
        info!("Focus moved since recording started ({started:?} -> {now:?}); copying instead of pasting");
    }
    copy
}

/// What to do with `text`: copy it if the focus moved, or else paste it in
/// the form and with the keys the focused window takes (`target`).
fn plan(
    guarded: bool,
    configured: PasteMethod,
    text: String,
    started: Option<WindowId>,
    now: Option<WindowId>,
    process_of: impl FnOnce(WindowId) -> Option<String>,
) -> PastePlan {
    if guard(guarded, configured, started, now) {
        return PastePlan::CopyInstead(text);
    }
    let process = now.and_then(process_of);
    let paste_method = target::paste_method_for(process.as_deref(), configured);
    info!(
        "Pasting into {} with {paste_method:?} (terminal: {})",
        process.as_deref().unwrap_or("an unknown process"),
        target::is_terminal(process.as_deref())
    );
    let text = target::text_for(text, process.as_deref(), paste_method);
    PastePlan::Paste { text, paste_method }
}

/// Pastes `text` if the focus is where the recording started, or else copies
/// it to the clipboard and returns [`PasteOutcome::CopiedInstead`]. The focus
/// is checked under the paste lock, right before pasting. Call from the paste
/// thread, like [`clipboard::paste`].
pub fn paste_to_target(
    text: String,
    app: AppHandle,
    started: Option<WindowId>,
) -> Result<PasteOutcome, String> {
    REPORT.with(|r| r.borrow_mut().take());
    // What went to which window, for the key that takes the paste back.
    let sent = RefCell::new(None);
    let outcome = clipboard::paste(text, app, |settings, text| {
        let now = foreground_window();
        let breaks = line_breaks(&text);
        // The name plan looks up, kept for the report: nothing more runs
        // between the focus check and the paste.
        let looked_up = RefCell::new(None);
        let planned = plan(
            GUARDED,
            settings.paste_method,
            text,
            started,
            now,
            |window| {
                let name = target::process_name(window);
                looked_up.borrow_mut().clone_from(&name);
                name
            },
        );
        if let (PastePlan::Paste { text, paste_method }, Some(window)) = (&planned, now) {
            *sent.borrow_mut() = Some((
                text.clone(),
                window,
                *paste_method,
                settings.append_trailing_space,
                super::redo::before_paste(),
            ));
        }
        let report = match &planned {
            PastePlan::CopyInstead(_) => Raw::CopiedInstead { started, now },
            PastePlan::Paste { text, paste_method } => Raw::Pasted {
                process: looked_up.into_inner(),
                method: *paste_method,
                joined: breaks.saturating_sub(line_breaks(text)),
            },
        };
        REPORT.with(|r| *r.borrow_mut() = Some(report));
        planned
    });
    if let (Ok(PasteOutcome::Pasted), Some((text, window, method, trailing, before))) =
        (&outcome, sent.into_inner())
    {
        super::redo::remember(text, window, method, trailing, before);
    }
    outcome
}

/// Where the last paste on this thread went, for the apply log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PasteReport {
    /// Pasted into `process`; `joined` line breaks became spaces.
    Pasted {
        process: Option<String>,
        joined: usize,
    },
    /// The paste method doesn't paste (none), or hands the text to the
    /// user's script.
    NotPasted { script: bool },
    /// The focus moved from `started` to `now`, so it was copied instead.
    CopiedInstead {
        started: Option<String>,
        now: Option<String>,
    },
}

/// The report as taken during the paste; window names are looked up after.
enum Raw {
    Pasted {
        process: Option<String>,
        method: PasteMethod,
        joined: usize,
    },
    CopiedInstead {
        started: Option<WindowId>,
        now: Option<WindowId>,
    },
}

thread_local! {
    static REPORT: RefCell<Option<Raw>> = const { RefCell::new(None) };
}

/// What [`paste_to_target`] last did on this thread, once.
pub fn take_paste_report() -> Option<PasteReport> {
    let raw = REPORT.with(|r| r.borrow_mut().take())?;
    Some(match raw {
        Raw::Pasted {
            method: PasteMethod::None,
            ..
        } => PasteReport::NotPasted { script: false },
        Raw::Pasted {
            method: PasteMethod::ExternalScript,
            ..
        } => PasteReport::NotPasted { script: true },
        Raw::Pasted {
            process, joined, ..
        } => PasteReport::Pasted { process, joined },
        Raw::CopiedInstead { started, now } => PasteReport::CopiedInstead {
            started: started.and_then(target::process_name),
            now: now.and_then(target::process_name),
        },
    })
}

fn line_breaks(text: &str) -> usize {
    text.replace("\r\n", "\n")
        .chars()
        .filter(|c| {
            matches!(
                c,
                '\n' | '\r' | '\u{0B}' | '\u{0C}' | '\u{85}' | '\u{2028}' | '\u{2029}'
            )
        })
        .count()
}

/// Only Windows can tell which window has focus here; elsewhere Handy pastes
/// as before.
const GUARDED: bool = cfg!(target_os = "windows");

/// The window that has the focus now.
#[cfg(target_os = "windows")]
pub fn foreground_window() -> Option<WindowId> {
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

    // SAFETY: GetForegroundWindow takes no arguments and only returns a handle.
    let window = unsafe { GetForegroundWindow() };
    (!window.is_invalid()).then_some(window.0 as WindowId)
}

#[cfg(not(target_os = "windows"))]
pub fn foreground_window() -> Option<WindowId> {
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
            assert!(guard(true, method, Some(1), Some(2)), "{method:?}");
            assert!(!guard(true, method, Some(1), Some(1)), "{method:?}");
        }
    }

    #[test]
    fn methods_without_keys_and_other_platforms_paste_as_before() {
        for method in [PasteMethod::None, PasteMethod::ExternalScript] {
            assert!(!guard(true, method, Some(1), Some(2)), "{method:?}");
        }
        assert!(!guard(false, PasteMethod::CtrlV, None, None));
    }

    fn process(name: &'static str) -> impl FnOnce(WindowId) -> Option<String> {
        move |_| Some(name.to_string())
    }

    #[test]
    fn a_moved_focus_copies_the_text_as_spoken() {
        let plan = plan(
            true,
            PasteMethod::CtrlV,
            "a\nb".into(),
            Some(1),
            Some(2),
            process("mintty.exe"),
        );
        assert_eq!(plan, PastePlan::CopyInstead("a\nb".into()));
    }

    #[test]
    fn mintty_gets_one_line_with_shift_insert() {
        let plan = plan(
            true,
            PasteMethod::CtrlV,
            "a\nb".into(),
            Some(1),
            Some(1),
            process("mintty.exe"),
        );
        assert_eq!(
            plan,
            PastePlan::Paste {
                text: "a b".into(),
                paste_method: PasteMethod::ShiftInsert
            }
        );
    }

    #[test]
    fn windows_terminal_gets_one_line_with_the_configured_keys() {
        let plan = plan(
            true,
            PasteMethod::CtrlV,
            "a\nb".into(),
            Some(1),
            Some(1),
            process("windowsterminal.exe"),
        );
        assert_eq!(
            plan,
            PastePlan::Paste {
                text: "a b".into(),
                paste_method: PasteMethod::CtrlV
            }
        );
    }

    #[test]
    fn typing_never_presses_return_even_where_focus_is_unknown() {
        let plan = plan(
            false,
            PasteMethod::Direct,
            "a\nb".into(),
            None,
            None,
            |_| None,
        );
        assert_eq!(
            plan,
            PastePlan::Paste {
                text: "a b".into(),
                paste_method: PasteMethod::Direct
            }
        );
    }

    #[test]
    fn the_target_is_taken_once() {
        *TARGET.lock().unwrap() = Some(42);
        assert_eq!(take_target(), Some(42));
        assert_eq!(take_target(), None);
    }
}
