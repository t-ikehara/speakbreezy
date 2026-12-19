//! How the log file is kept: several files, so a problem met in daily use is
//! still on disk when the user reports it, with local times to the
//! millisecond, so a report ("it froze at 9:05") lines up with the log.

use std::fmt::Arguments;
use std::path::Path;
use std::time::{Duration, Instant};

use chrono::{DateTime, TimeZone};
use tauri_plugin_log::fern::FormatCallback;
use tauri_plugin_log::RotationStrategy;

/// Size at which the log file is renamed with its date and a new one started.
pub const MAX_FILE_SIZE: u128 = 1_000_000;

/// Renamed files kept besides the current one. At the most verbose level,
/// these hold about a day of dictation.
pub const KEPT_FILES: usize = 10;

/// A key event that waited at least this long before the coordinator handled
/// it is logged: the wait is the app not answering the key.
pub const SLOW_INPUT: Duration = Duration::from_millis(100);

/// Development builds log transcripts in full upstream. Off, because the
/// development build shares the release build's log folder, and the logs
/// are kept for many hours.
pub const DEV_LOGS_SHOW_TEXT: bool = false;

pub fn rotation() -> RotationStrategy {
    RotationStrategy::KeepSome(KEPT_FILES)
}

/// `[date][time.ms][target][level] message`, upstream's layout with
/// milliseconds, in local time.
pub fn format(out: FormatCallback, message: &Arguments, record: &log::Record) {
    out.finish(format_args!(
        "{}[{}][{}] {}",
        stamp(&chrono::Local::now()),
        record.target(),
        record.level(),
        message
    ))
}

fn stamp<Tz: TimeZone>(at: &DateTime<Tz>) -> String
where
    Tz::Offset: std::fmt::Display,
{
    at.format("[%Y-%m-%d][%H:%M:%S%.3f]").to_string()
}

/// One line per recording start, however it ended, so the slow starts the
/// user gave up on are counted with the rest. `accepted` is when the
/// microphone took the request; `total` is from the start to `outcome`.
pub fn start_timing(outcome: &str, accepted: Option<Duration>, total: Duration) {
    log::info!("Start timing: {outcome}; microphone accepted after {accepted:?}, {total:?} in all");
}

/// Logs a key event that waited in the coordinator's queue.
pub fn note_input_wait(binding_id: &str, pressed: bool, received_at: Instant) {
    let waited = received_at.elapsed();
    if waited >= SLOW_INPUT {
        log::info!(
            "Input for '{binding_id}' (pressed={pressed}) waited {waited:?} before it was handled"
        );
    }
}

/// Logs how long the output took to open for a feedback sound, which delays
/// the sound after the cue it goes with.
pub fn feedback_output_opened(sound: &Path, took: Duration) {
    let name = sound.file_name().unwrap_or_default().to_string_lossy();
    log::info!("Output opened for feedback sound '{name}' in {took:?}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_files_are_kept() {
        assert!(matches!(rotation(), RotationStrategy::KeepSome(n) if n >= 2));
    }

    #[test]
    fn times_are_written_to_the_millisecond() {
        let at = chrono::FixedOffset::east_opt(9 * 3600)
            .unwrap()
            .with_ymd_and_hms(2026, 12, 19, 9, 5, 7)
            .unwrap()
            + chrono::Duration::milliseconds(42);
        assert_eq!(stamp(&at), "[2026-12-19][09:05:07.042]");
    }

    #[test]
    fn transcripts_are_hidden_in_every_build() {
        assert_eq!(crate::utils::redact_text("聞こえた文"), "[REDACTED]");
    }
}
