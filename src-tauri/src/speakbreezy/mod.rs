//! SpeakBreezy's own code, kept apart from upstream's files.
//!
//! The display name is not here: it is `productName` in `tauri.conf.json`,
//! read at runtime with `app.package_info().name`.

/// Self-update stays off: upstream's update feed would replace this fork with
/// Handy, and this fork publishes no feed of its own.
pub const SELF_UPDATE_ENABLED: bool = false;

/// Auto Submit (pressing Enter after a paste) stays off whatever the stored
/// setting says: a person reads the text before anything runs.
pub const AUTO_SUBMIT_ENABLED: bool = false;

/// Whether to press Enter after a paste, given the stored `auto_submit` setting.
pub fn effective_auto_submit(setting: bool) -> bool {
    setting && AUTO_SUBMIT_ENABLED
}

/// Refuses a request to turn Auto Submit on. Turning it off is always allowed.
pub fn check_auto_submit_change(enabled: bool) -> Result<(), String> {
    if enabled && !AUTO_SUBMIT_ENABLED {
        return Err("Auto Submit is disabled in this app".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_submit_is_never_effective() {
        assert!(!effective_auto_submit(true));
        assert!(!effective_auto_submit(false));
    }

    #[test]
    fn auto_submit_cannot_be_turned_on() {
        assert!(check_auto_submit_change(true).is_err());
        assert!(check_auto_submit_change(false).is_ok());
    }
}
