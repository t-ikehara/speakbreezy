//! The wait the user feels: from stopping the recording until the paste keys
//! go out, when the text appears.

use std::cell::Cell;
use std::time::{Duration, Instant};

thread_local! {
    static STOPPED_AT: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// Notes, on the thread that will paste, when the recording stopped.
pub fn recording_stopped_at(at: Instant) {
    STOPPED_AT.with(|stopped| stopped.set(Some(at)));
}

/// How long since the recording this thread pastes for stopped, once: a
/// second paste on the thread isn't measured from the same stop.
pub fn take_since_stop() -> Option<Duration> {
    STOPPED_AT
        .with(|stopped| stopped.take())
        .map(|at| at.elapsed())
}

/// Logs the wait just before the paste keys are sent.
pub fn log_paste_keys() {
    if let Some(waited) = take_since_stop() {
        log::debug!("Paste keys sent {waited:?} after the recording stopped");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wait_is_measured_once_from_the_stop_on_this_thread() {
        recording_stopped_at(Instant::now() - Duration::from_millis(300));
        let waited = take_since_stop().expect("a stop was noted");
        assert!(waited >= Duration::from_millis(300), "{waited:?}");
        assert_eq!(take_since_stop(), None);
    }

    #[test]
    fn another_thread_has_no_stop_to_measure_from() {
        recording_stopped_at(Instant::now());
        let elsewhere = std::thread::spawn(take_since_stop).join().unwrap();
        assert_eq!(elsewhere, None);
    }
}
