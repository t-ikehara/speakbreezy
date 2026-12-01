//! What to paste, and with which keys, for the window it goes to: a terminal
//! gets one line (a line break would run what came before it), mintty gets
//! Shift+Insert (it ignores Ctrl+V, spike PF-010), and typed text (Direct)
//! never carries a line break, since typing one presses Return (U-27).

use once_cell::sync::Lazy;
use regex::Regex;

use crate::settings::PasteMethod;

use super::focus::WindowId;

/// Processes that own a terminal window, by file name in lower case. VS Code
/// (`code.exe`) is not here: its terminal can't be told from its editor.
const TERMINALS: &[&str] = &[
    "windowsterminal.exe",
    "openconsole.exe",
    "conhost.exe",
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "bash.exe",
    "wsl.exe",
    "ssh.exe",
    "mintty.exe",
    "alacritty.exe",
    "wezterm-gui.exe",
    "conemu64.exe",
    "conemu.exe",
    "putty.exe",
];

/// Terminals that paste with Shift+Insert instead of Ctrl+V.
const SHIFT_INSERT_TERMINALS: &[&str] = &["mintty.exe", "putty.exe"];

pub fn is_terminal(process: Option<&str>) -> bool {
    process.is_some_and(|p| TERMINALS.contains(&p))
}

/// The paste method for the target: Shift+Insert for the terminals that take
/// only that, where a key combo would paste; the configured method otherwise.
pub fn paste_method_for(process: Option<&str>, configured: PasteMethod) -> PasteMethod {
    let combo = matches!(configured, PasteMethod::CtrlV | PasteMethod::CtrlShiftV);
    if combo && process.is_some_and(|p| SHIFT_INSERT_TERMINALS.contains(&p)) {
        PasteMethod::ShiftInsert
    } else {
        configured
    }
}

/// The text to send: on one line for a terminal or when it is typed.
pub fn text_for(text: String, process: Option<&str>, paste_method: PasteMethod) -> String {
    if is_terminal(process) || paste_method == PasteMethod::Direct {
        one_line(&text)
    } else {
        text
    }
}

/// A run of line breaks, with the spaces (full-width too) and tabs around it.
static LINE_BREAKS: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?:[ \t\x{3000}]*(?:\r\n|[\r\n\x0B\x0C\x{85}\x{2028}\x{2029}]))+[ \t\x{3000}]*")
        .expect("the line break pattern is valid")
});

/// Joins the lines with single spaces; line breaks at either end go.
pub fn one_line(text: &str) -> String {
    if !LINE_BREAKS.is_match(text) {
        return text.to_string();
    }
    let joined = LINE_BREAKS.replace_all(text, " ");
    let starts = LINE_BREAKS.find(text).is_some_and(|m| m.start() == 0);
    let ends = LINE_BREAKS
        .find_iter(text)
        .last()
        .is_some_and(|m| m.end() == text.len());
    let mut joined = joined.as_ref();
    if starts {
        joined = joined.strip_prefix(' ').unwrap_or(joined);
    }
    if ends {
        joined = joined.strip_suffix(' ').unwrap_or(joined);
    }
    joined.to_string()
}

/// The file name of the process that owns `window`, in lower case.
#[cfg(target_os = "windows")]
pub fn process_name(window: WindowId) -> Option<String> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::{CloseHandle, HWND};
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;

    // SAFETY: the window handle is only passed to Win32, which checks it; the
    // process handle is closed before returning and the buffer outlives the
    // call that fills it.
    let path = unsafe {
        let mut process_id = 0u32;
        let hwnd = HWND(window as *mut core::ffi::c_void);
        if GetWindowThreadProcessId(hwnd, Some(&mut process_id)) == 0 {
            return None;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id).ok()?;
        let mut buffer = [0u16; 1024];
        let mut length = buffer.len() as u32;
        let queried = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut length,
        );
        let _ = CloseHandle(process);
        queried.ok()?;
        String::from_utf16_lossy(&buffer[..length as usize])
    };
    std::path::Path::new(&path)
        .file_name()
        .map(|name| name.to_string_lossy().to_lowercase())
}

#[cfg(not(target_os = "windows"))]
pub fn process_name(_window: WindowId) -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_joined_with_single_spaces() {
        for (input, expected) in [
            ("一行目\n二行目", "一行目 二行目"),
            ("a\r\nb\rc", "a b c"),
            ("a  \n\n\t b", "a b"),
            ("a\n \nb", "a b"),
            ("a \t\n\t \n b", "a b"),
            ("a\n\u{3000}\nb", "a b"),
            ("a\u{2028}b\u{2029}c\u{85}d", "a b c d"),
            ("\nfront and back\n", "front and back"),
            ("no break", "no break"),
            ("  keeps its spaces  ", "  keeps its spaces  "),
            ("\n", ""),
        ] {
            assert_eq!(one_line(input), expected, "{input:?}");
        }
    }

    #[test]
    fn a_terminal_gets_one_line() {
        for process in [
            "windowsterminal.exe",
            "mintty.exe",
            "pwsh.exe",
            "conhost.exe",
            "bash.exe",
            "putty.exe",
        ] {
            assert_eq!(
                text_for("a\nb".into(), Some(process), PasteMethod::CtrlV),
                "a b",
                "{process}"
            );
        }
    }

    #[test]
    fn other_windows_keep_their_line_breaks() {
        for process in [Some("notepad.exe"), Some("code.exe"), None] {
            assert_eq!(
                text_for("a\nb".into(), process, PasteMethod::CtrlV),
                "a\nb",
                "{process:?}"
            );
        }
    }

    #[test]
    fn typed_text_never_carries_a_line_break() {
        for process in [Some("notepad.exe"), Some("code.exe"), None] {
            let spoken = "a\nb\r\nc\rd\u{85}e\u{2028}f\u{2029}g\u{b}h\u{c}i";
            let typed = text_for(spoken.into(), process, PasteMethod::Direct);
            let breaks = [
                '\n', '\r', '\u{85}', '\u{2028}', '\u{2029}', '\u{b}', '\u{c}',
            ];
            assert!(!typed.contains(breaks), "{process:?}: {typed:?}");
        }
    }

    #[test]
    fn mintty_and_putty_paste_with_shift_insert() {
        let mintty = Some("mintty.exe");
        assert_eq!(
            paste_method_for(mintty, PasteMethod::CtrlV),
            PasteMethod::ShiftInsert
        );
        assert_eq!(
            paste_method_for(mintty, PasteMethod::CtrlShiftV),
            PasteMethod::ShiftInsert
        );
        assert_eq!(
            paste_method_for(mintty, PasteMethod::Direct),
            PasteMethod::Direct
        );
        assert_eq!(
            paste_method_for(mintty, PasteMethod::None),
            PasteMethod::None
        );
        assert_eq!(
            paste_method_for(Some("putty.exe"), PasteMethod::CtrlV),
            PasteMethod::ShiftInsert
        );
    }

    #[test]
    fn other_windows_keep_the_configured_method() {
        for process in [Some("windowsterminal.exe"), Some("notepad.exe"), None] {
            assert_eq!(
                paste_method_for(process, PasteMethod::CtrlV),
                PasteMethod::CtrlV
            );
        }
    }
}
