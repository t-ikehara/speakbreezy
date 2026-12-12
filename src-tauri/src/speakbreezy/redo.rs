//! The two keys that act on the last dictation: "undo and record again"
//! erases what was just pasted with Backspace and starts a recording, and
//! "paste again" pastes the latest dictation into the focused window. Both
//! start unassigned (04-decisions.md, 2026-12-11).
//!
//! Erasing sends keys into someone else's text, so it only happens when it
//! can only hit the paste: same window, nothing typed or clicked since, soon
//! after, and a short one-line text whose every character one Backspace
//! removes. Otherwise nothing is erased and the recording starts anyway.

use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};
use std::time::{Duration, Instant};

use log::{info, warn};
use tauri::{AppHandle, Manager};

use std::collections::HashMap;

use super::focus::{self, WindowId};
use crate::actions::ShortcutAction;
use crate::clipboard::PasteOutcome;
use crate::managers::history::HistoryManager;
use crate::notices::{self, Notice, NoticeCode, NoticeSource};
use crate::settings::{PasteMethod, ShortcutBinding};

pub const UNDO_AND_RECORD: &str = "speakbreezy_undo_and_record";
pub const PASTE_AGAIN: &str = "speakbreezy_paste_again";

/// Adds the two keys, unassigned, to the default bindings.
pub fn add_default_bindings(bindings: &mut HashMap<String, ShortcutBinding>) {
    for (id, name, description) in [
        (
            UNDO_AND_RECORD,
            "Undo and Record Again",
            "Erases what was just pasted and starts recording again.",
        ),
        (
            PASTE_AGAIN,
            "Paste Again",
            "Pastes the latest dictation into the focused window.",
        ),
    ] {
        bindings.insert(
            id.to_string(),
            ShortcutBinding {
                id: id.to_string(),
                name: name.to_string(),
                description: description.to_string(),
                default_binding: String::new(),
                current_binding: String::new(),
            },
        );
    }
}

/// The bindings that may be left without a key.
pub fn may_unassign(id: &str) -> bool {
    id == UNDO_AND_RECORD || id == PASTE_AGAIN
}

/// Past this, the user has likely moved on.
const MAX_AGE: Duration = Duration::from_secs(60);
/// Far below Claude Code's 800 characters, past which a paste collapses into
/// one "[Pasted text]" item (spike PF-031).
const MAX_CHARS: usize = 200;
/// How long to wait for the shortcut's modifiers to be let go: held, they
/// would turn Backspace into Ctrl+Backspace (a whole word). Letting go took
/// up to 0.8s in use.
const MODIFIER_WAIT: Duration = Duration::from_secs(3);

/// The last paste the user could still take back.
#[derive(Debug, Clone)]
pub struct LastPaste {
    /// As sent, after the form the window takes (one line in a terminal).
    pub text: String,
    pub window: WindowId,
    pub method: PasteMethod,
    /// A space was added after the text (Windows Terminal trims it).
    pub trailing_space: bool,
    pub at: Instant,
    /// The user's key and button presses so far (`None`: not watched).
    pub inputs: Option<u64>,
}

static LAST: Mutex<Option<LastPaste>> = Mutex::new(None);
/// One key's work at a time.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// Takes the one-at-a-time lock, or `None` while a press is still being
/// handled: a press made meanwhile is dropped, not queued to run later.
fn one_at_a_time() -> Option<MutexGuard<'static, ()>> {
    match ONE_AT_A_TIME.try_lock() {
        Ok(guard) => Some(guard),
        Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}

/// Where things stand right before the paste keys go out: the user's input
/// after this is theirs, typed after the paste.
pub fn before_paste() -> (Option<u64>, Instant) {
    (handy_keys::user_input_count(), Instant::now())
}

/// Remembers a paste that went through, with [`before_paste`] as taken
/// before it.
pub fn remember(
    text: String,
    window: WindowId,
    method: PasteMethod,
    trailing_space: bool,
    (inputs, at): (Option<u64>, Instant),
) {
    *LAST.lock().unwrap_or_else(PoisonError::into_inner) = Some(LastPaste {
        text,
        window,
        method,
        trailing_space,
        at,
        inputs,
    });
}

/// Forgets the last paste. Called when a recording starts: what's pasted
/// next is the one to take back.
pub fn forget() {
    LAST.lock().unwrap_or_else(PoisonError::into_inner).take();
}

fn take() -> Option<LastPaste> {
    LAST.lock().unwrap_or_else(PoisonError::into_inner).take()
}

/// Why the last paste is left in place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    /// Nothing pasted since the last recording started.
    NothingPasted,
    /// Key and button presses aren't being watched.
    NotWatched,
    /// The user pressed a key or a button since the paste.
    Touched,
    /// Another window has the focus.
    OtherWindow,
    /// Pasted too long ago.
    Old,
    /// Not pasted with a paste key (typed one by one, or by a script).
    Method,
    /// A trailing space was added, which some windows trim.
    TrailingSpace,
    /// Empty, too long, or with a character one Backspace may not remove
    /// whole (line breaks, emoji, combining marks, and anything unusual).
    Text,
    /// Looks like Markdown, which some editors turn into formatting,
    /// taking characters away ([`may_be_formatted`]).
    MayBeFormatted,
    /// The shortcut's modifiers were still held.
    ModifiersHeld,
}

/// How many Backspaces take `last` back, if it can be taken back now.
pub fn erasable(
    last: Option<&LastPaste>,
    window: Option<WindowId>,
    inputs: Option<u64>,
    now: Instant,
) -> Result<usize, Keep> {
    let last = last.ok_or(Keep::NothingPasted)?;
    let (Some(then), Some(now_inputs)) = (last.inputs, inputs) else {
        return Err(Keep::NotWatched);
    };
    if now_inputs != then {
        return Err(Keep::Touched);
    }
    if window != Some(last.window) {
        return Err(Keep::OtherWindow);
    }
    if now.saturating_duration_since(last.at) > MAX_AGE {
        return Err(Keep::Old);
    }
    if !matches!(
        last.method,
        PasteMethod::CtrlV | PasteMethod::CtrlShiftV | PasteMethod::ShiftInsert
    ) {
        return Err(Keep::Method);
    }
    if last.trailing_space {
        return Err(Keep::TrailingSpace);
    }
    let count = last.text.chars().count();
    if count == 0
        || count > MAX_CHARS
        || last.text.ends_with(char::is_whitespace)
        || !last.text.chars().all(one_backspace)
    {
        return Err(Keep::Text);
    }
    if may_be_formatted(&last.text) {
        return Err(Keep::MayBeFormatted);
    }
    Ok(count)
}

/// Looks like Markdown a rich editor (Notion, Slack) may turn into a list,
/// a quote, a heading, code, emphasis, a link or an emoji as it's pasted,
/// taking characters away. Spoken symbols ("バッククォート") make these.
fn may_be_formatted(text: &str) -> bool {
    let start = text.trim_start();
    let digits = start.chars().take_while(char::is_ascii_digit).count();
    let starts_block = ["- ", "* ", "+ ", "> ", "#", "--", "[ ]", "[x]"]
        .iter()
        .any(|block| start.starts_with(block))
        || (digits > 0 && matches!(start[digits..].chars().next(), Some('.' | ')')));
    let inline = text.contains(['`', '*', '_', '~', '\\', '$']) || text.contains("](");
    // An emoji name between colons, as Slack writes `:smile:` or `:了解:`.
    let pieces: Vec<&str> = text.split(':').collect();
    let emoji = pieces.len() > 2
        && pieces[1..pieces.len() - 1]
            .iter()
            .any(|name| !name.is_empty() && !name.contains(char::is_whitespace));
    starts_block || inline || emoji
}

/// Characters a single Backspace removes whole everywhere checked: printable
/// ASCII and Latin-1, Japanese and CJK, and common punctuation. Anything else
/// leaves the paste in place.
fn one_backspace(c: char) -> bool {
    matches!(c,
        '\u{20}'..='\u{7E}'
        | '\u{A1}'..='\u{AC}'
        | '\u{AE}'..='\u{FF}'
        | '\u{2010}'..='\u{2027}'
        | '\u{2030}'..='\u{205E}'
        | '\u{2190}'..='\u{21FF}'
        | '\u{2460}'..='\u{24FF}'
        | '\u{25A0}'..='\u{25FF}'
        | '\u{3000}'..='\u{3029}'
        | '\u{3030}'..='\u{3098}'
        | '\u{309B}'..='\u{30FF}'
        | '\u{3400}'..='\u{4DBF}'
        | '\u{4E00}'..='\u{9FFF}'
        | '\u{F900}'..='\u{FAFF}'
        | '\u{FF01}'..='\u{FF9D}'
        | '\u{FFE0}'..='\u{FFEE}'
    )
}

/// "Undo and record again".
pub struct UndoAndRecordAction;

impl ShortcutAction for UndoAndRecordAction {
    fn start(&self, app: &AppHandle, _binding_id: &str, _shortcut_str: &str) {
        let app = app.clone();
        std::thread::spawn(move || undo_and_record(&app));
    }

    fn stop(&self, _app: &AppHandle, _binding_id: &str, _shortcut_str: &str) {}
}

fn undo_and_record(app: &AppHandle) {
    let Some(_one) = one_at_a_time() else {
        info!("Undo and record: the last press is still being handled; dropping this one");
        return;
    };
    if crate::tray::dictation_in_progress(app) {
        info!("Undo and record: a dictation is in progress; doing nothing");
        return;
    }
    let last = take();
    let erased = if modifiers_released(MODIFIER_WAIT) {
        erasable(
            last.as_ref(),
            focus::foreground_window(),
            handy_keys::user_input_count(),
            Instant::now(),
        )
    } else {
        Err(Keep::ModifiersHeld)
    };
    match erased {
        Ok(count) => match send_backspaces(count) {
            Ok(()) => info!("Undo and record: erased the last paste ({count} characters)"),
            Err(e) => warn!("Undo and record: erasing failed: {e}"),
        },
        Err(keep) => info!("Undo and record: left the last paste in place ({keep:?})"),
    }
    // Only from idle: a recording the user began meanwhile isn't stopped.
    if let Some(coordinator) = app.try_state::<crate::TranscriptionCoordinator>() {
        coordinator.send_external_start("transcribe", "undo and record");
    }
}

/// "Paste again".
pub struct PasteAgainAction;

impl ShortcutAction for PasteAgainAction {
    fn start(&self, app: &AppHandle, _binding_id: &str, _shortcut_str: &str) {
        // The window the key was pressed in is the one to paste into.
        let window = focus::foreground_window();
        let app = app.clone();
        std::thread::spawn(move || paste_again(&app, window));
    }

    fn stop(&self, _app: &AppHandle, _binding_id: &str, _shortcut_str: &str) {}
}

fn paste_again(app: &AppHandle, window: Option<WindowId>) {
    let Some(_one) = one_at_a_time() else {
        info!("Paste again: the last press is still being handled; dropping this one");
        return;
    };
    if crate::tray::dictation_in_progress(app) {
        info!("Paste again: a dictation is in progress; doing nothing");
        return;
    }
    // Whatever happens next, the earlier paste is no longer the last thing
    // in the window; a successful paste here is remembered instead.
    forget();
    if !modifiers_released(MODIFIER_WAIT) {
        info!("Paste again: the shortcut's modifiers were still held; not pasting");
        return;
    }
    let entry = match app
        .state::<std::sync::Arc<HistoryManager>>()
        .get_latest_completed_entry()
    {
        Ok(Some(entry)) => entry,
        Ok(None) => {
            info!("Paste again: no dictation in the history");
            return;
        }
        Err(e) => {
            warn!("Paste again: reading the history failed: {e}");
            return;
        }
    };
    let text = entry
        .post_processed_text
        .unwrap_or(entry.transcription_text);
    let notice = match focus::paste_to_target(text, app.clone(), window) {
        Ok(PasteOutcome::Pasted) => {
            notices::clear(app, NoticeSource::Dictation);
            None
        }
        Ok(PasteOutcome::CopiedInstead) => Some(NoticeCode::PasteTargetChanged),
        Ok(PasteOutcome::Blocked) => Some(NoticeCode::PasteBlockedElevated),
        Err(e) => {
            warn!("Paste again failed: {e}");
            Some(NoticeCode::PasteFailed)
        }
    };
    if let Some(code) = notice {
        notices::raise(app, Notice::new(code, NoticeSource::Dictation));
    }
}

/// Waits until Shift, Ctrl, Alt and Win are all up, for at most `wait`.
#[cfg(target_os = "windows")]
fn modifiers_released(wait: Duration) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
    };

    let start = Instant::now();
    loop {
        // The hook's view: the system's async key state can keep a released
        // Shift down after a hotkey with it. Without the hook (the Tauri
        // keyboard implementation), the async key state is all there is.
        let held = handy_keys::modifiers_held().unwrap_or_else(|| {
            [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN]
                .iter()
                // SAFETY: GetAsyncKeyState only reads the key's state.
                .any(|vk| unsafe { GetAsyncKeyState(i32::from(vk.0)) } < 0)
        });
        match held {
            false => {
                log::debug!("Modifiers released after {:?}", start.elapsed());
                return true;
            }
            true if start.elapsed() >= wait => return false,
            true => std::thread::sleep(Duration::from_millis(10)),
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn modifiers_released(_wait: Duration) -> bool {
    false
}

/// Sends `count` Backspaces in one batch, so nothing the user types can land
/// between them. Marked like enigo's input, so they don't count as the
/// user's.
#[cfg(target_os = "windows")]
fn send_backspaces(count: usize) -> Result<(), String> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        MapVirtualKeyW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
        KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, VK_BACK,
    };

    // SAFETY: MapVirtualKeyW only translates a key code. Some apps read the
    // scan code rather than the virtual key, as enigo also fills it in.
    let scan = unsafe { MapVirtualKeyW(u32::from(VK_BACK.0), MAPVK_VK_TO_VSC) } as u16;

    let key = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VK_BACK,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: handy_keys::ENIGO_MARKER,
            },
        },
    };
    let inputs: Vec<INPUT> = (0..count)
        .flat_map(|_| [key(KEYBD_EVENT_FLAGS(0)), key(KEYEVENTF_KEYUP)])
        .collect();
    // SAFETY: `inputs` is a live slice of fully initialized keyboard inputs.
    let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent as usize == inputs.len() {
        Ok(())
    } else {
        Err(format!(
            "{sent} of {} key events went through",
            inputs.len()
        ))
    }
}

#[cfg(not(target_os = "windows"))]
fn send_backspaces(_count: usize) -> Result<(), String> {
    Err("not supported here".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pasted(text: &str) -> LastPaste {
        LastPaste {
            text: text.into(),
            window: 7,
            method: PasteMethod::CtrlV,
            trailing_space: false,
            at: Instant::now(),
            inputs: Some(3),
        }
    }

    fn check(last: &LastPaste) -> Result<usize, Keep> {
        erasable(Some(last), Some(7), Some(3), last.at)
    }

    #[test]
    fn a_short_line_in_the_same_window_untouched_is_erased_by_characters() {
        assert_eq!(check(&pasted("useAuth を直して")), Ok(12));
        assert_eq!(check(&pasted("カ、「テスト」・100％")), Ok(12));
    }

    #[test]
    fn nothing_pasted_or_nothing_watched_is_left() {
        assert_eq!(
            erasable(None, Some(7), Some(3), Instant::now()),
            Err(Keep::NothingPasted)
        );
        let last = pasted("abc");
        assert_eq!(
            erasable(Some(&last), Some(7), None, last.at),
            Err(Keep::NotWatched)
        );
        let unwatched = LastPaste {
            inputs: None,
            ..pasted("abc")
        };
        assert_eq!(check(&unwatched), Err(Keep::NotWatched));
    }

    #[test]
    fn any_key_or_click_since_the_paste_leaves_it() {
        let last = pasted("abc");
        assert_eq!(
            erasable(Some(&last), Some(7), Some(4), last.at),
            Err(Keep::Touched)
        );
    }

    #[test]
    fn another_or_an_unknown_window_leaves_it() {
        let last = pasted("abc");
        assert_eq!(
            erasable(Some(&last), Some(8), Some(3), last.at),
            Err(Keep::OtherWindow)
        );
        assert_eq!(
            erasable(Some(&last), None, Some(3), last.at),
            Err(Keep::OtherWindow)
        );
    }

    #[test]
    fn an_old_paste_is_left() {
        let last = pasted("abc");
        let later = last.at + MAX_AGE + Duration::from_secs(1);
        assert_eq!(
            erasable(Some(&last), Some(7), Some(3), later),
            Err(Keep::Old)
        );
        assert_eq!(
            erasable(Some(&last), Some(7), Some(3), last.at + MAX_AGE),
            Ok(3)
        );
    }

    #[test]
    fn only_a_paste_key_paste_is_erased() {
        for method in [PasteMethod::CtrlShiftV, PasteMethod::ShiftInsert] {
            let last = LastPaste {
                method,
                ..pasted("abc")
            };
            assert_eq!(check(&last), Ok(3));
        }
        for method in [
            PasteMethod::Direct,
            PasteMethod::None,
            PasteMethod::ExternalScript,
        ] {
            let last = LastPaste {
                method,
                ..pasted("abc")
            };
            assert_eq!(check(&last), Err(Keep::Method));
        }
    }

    #[test]
    fn a_trailing_space_is_left() {
        let added = LastPaste {
            trailing_space: true,
            ..pasted("abc")
        };
        assert_eq!(check(&added), Err(Keep::TrailingSpace));
        assert_eq!(check(&pasted("abc ")), Err(Keep::Text));
        assert_eq!(check(&pasted("abc\u{3000}")), Err(Keep::Text));
    }

    #[test]
    fn text_one_backspace_may_not_take_whole_is_left() {
        for text in [
            "",
            "two\nlines",
            "a\ttab",
            "emoji 😀",
            "か\u{3099}",
            "e\u{301}",
            "zero\u{200B}width",
            "ZWJ\u{200D}",
            "select\u{FE0F}",
            "control\u{7}",
            "ｶﾞ",
            "ﾊﾟ",
            "声調\u{302A}",
        ] {
            assert_eq!(check(&pasted(text)), Err(Keep::Text), "{text:?}");
        }
    }

    #[test]
    fn text_an_editor_may_turn_into_formatting_is_left() {
        for text in [
            "- 項目",
            "* item",
            "> 引用",
            "# 見出し",
            "1. 手順",
            "2) 手順",
            "[ ] todo",
            "この `useAuth` を直して",
            "*重要* です",
            "snake_case を直す",
            "~~消す~~",
            "[リンク](url)",
            "了解 :smile: です",
            "了解 :了解: です",
            "---",
            "\\! を書く",
            "$x$ を足す",
        ] {
            assert_eq!(check(&pasted(text)), Err(Keep::MayBeFormatted), "{text:?}");
        }
        for text in [
            "1つ目を直す",
            "-1 を足す",
            "a - b",
            "100% です",
            "時刻は 10:30 です",
            "例: これ",
        ] {
            assert!(check(&pasted(text)).is_ok(), "{text:?}");
        }
    }

    #[test]
    fn forgetting_and_remembering_keep_what_was_taken_before_the_paste() {
        remember(
            "abc".into(),
            7,
            PasteMethod::CtrlV,
            false,
            (Some(3), Instant::now()),
        );
        forget();
        assert!(take().is_none());
        let before = (Some(3), Instant::now());
        remember("abc".into(), 7, PasteMethod::CtrlV, false, before);
        let last = take().expect("remembered");
        assert_eq!(last.inputs, Some(3), "counted from before the paste keys");
        assert_eq!(last.at, before.1);
        assert!(take().is_none(), "taken once");
    }

    #[test]
    fn a_press_while_one_is_handled_is_dropped() {
        let held = one_at_a_time().expect("free");
        assert!(one_at_a_time().is_none(), "dropped, not queued");
        drop(held);
        assert!(one_at_a_time().is_some());
    }

    #[test]
    fn a_long_paste_is_left() {
        assert_eq!(check(&pasted(&"あ".repeat(MAX_CHARS))), Ok(MAX_CHARS));
        assert_eq!(check(&pasted(&"あ".repeat(MAX_CHARS + 1))), Err(Keep::Text));
    }

    #[test]
    fn only_the_two_keys_may_be_unassigned() {
        assert!(may_unassign(UNDO_AND_RECORD));
        assert!(may_unassign(PASTE_AGAIN));
        assert!(!may_unassign("transcribe"));
        assert!(!may_unassign("cancel"));
    }
}
