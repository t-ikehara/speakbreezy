//! Audio stays only in memory unless the user turns on Keep Recordings, which
//! is for building a regression test set (U-17). History keeps the text either
//! way; an entry without audio has an empty file name.

use tauri::AppHandle;

use crate::settings::{self, RecordingRetentionPeriod};

/// How long history is kept on a new install (U-08): text only, so three
/// months costs little and leaves material for later tuning.
pub const DEFAULT_HISTORY_RETENTION: RecordingRetentionPeriod = RecordingRetentionPeriod::Months3;

/// The WAV file to write for a recording made at `timestamp`, or `None` when
/// recordings aren't kept.
pub fn audio_file_name(keep: bool, timestamp: i64) -> Option<String> {
    keep.then(|| format!("handy-{timestamp}.wav"))
}

/// Whether a transcribed recording goes into history. With audio kept, only
/// once its WAV is safely written (an empty text can then be retried); without
/// audio, only if there is text, since nothing could be retried or played.
pub fn should_save_history(keep: bool, wav_saved: bool, has_text: bool) -> bool {
    if keep {
        wav_saved
    } else {
        has_text
    }
}

#[tauri::command]
#[specta::specta]
pub fn change_keep_recordings_setting(app: AppHandle, enabled: bool) -> Result<(), String> {
    let mut settings = settings::get_settings(&app);
    settings.keep_recordings = enabled;
    settings::write_settings(&app, settings);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_wav_is_written_by_default() {
        assert!(!settings::get_default_settings().keep_recordings);
        assert_eq!(audio_file_name(false, 1_700_000_000), None);
    }

    #[test]
    fn a_wav_is_written_when_recordings_are_kept() {
        assert_eq!(
            audio_file_name(true, 1_700_000_000).as_deref(),
            Some("handy-1700000000.wav")
        );
    }

    #[test]
    fn history_keeps_the_text_without_audio() {
        assert!(should_save_history(false, false, true));
    }

    #[test]
    fn an_empty_text_without_audio_leaves_no_entry() {
        assert!(!should_save_history(false, false, false));
    }

    #[test]
    fn kept_audio_must_be_written_before_history_points_at_it() {
        assert!(should_save_history(true, true, true));
        assert!(should_save_history(true, true, false));
        assert!(!should_save_history(true, false, true));
    }

    #[test]
    fn history_is_kept_three_months_by_default() {
        assert_eq!(
            settings::get_default_settings().recording_retention_period,
            RecordingRetentionPeriod::Months3
        );
    }
}
