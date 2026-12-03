//! Waiting a bounded time for work on another thread.

use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

enum Slot<T> {
    Waiting,
    Done(T),
    /// The caller went on without the result.
    GaveUp,
}

/// Runs `work` on another thread and waits at most `limit` for it: its result,
/// or past the limit what `give_up` returns. `give_up` runs before `work` can
/// see that the caller went on, so `on_late` (given the late result once
/// `work` ends) always runs after it.
pub fn run_within<T, G>(
    limit: Duration,
    work: impl FnOnce() -> T + Send + 'static,
    give_up: impl FnOnce() -> G,
    on_late: impl FnOnce(T) + Send + 'static,
) -> Result<T, G>
where
    T: Send + 'static,
{
    let shared = Arc::new((Mutex::new(Slot::Waiting), Condvar::new()));
    {
        let shared = Arc::clone(&shared);
        std::thread::spawn(move || {
            let result = work();
            let (slot, ready) = &*shared;
            let mut slot = slot.lock().unwrap_or_else(|e| e.into_inner());
            if matches!(*slot, Slot::GaveUp) {
                drop(slot);
                on_late(result);
            } else {
                *slot = Slot::Done(result);
                ready.notify_one();
            }
        });
    }

    let (slot, ready) = &*shared;
    let slot = slot.lock().unwrap_or_else(|e| e.into_inner());
    let (mut slot, _) = ready
        .wait_timeout_while(slot, limit, |slot| matches!(slot, Slot::Waiting))
        .unwrap_or_else(|e| e.into_inner());
    if matches!(*slot, Slot::Done(_)) {
        match std::mem::replace(&mut *slot, Slot::GaveUp) {
            Slot::Done(result) => Ok(result),
            _ => unreachable!("matched above"),
        }
    } else {
        // Still holding the slot: `work` can't hand over until this is done.
        let given_up = give_up();
        *slot = Slot::GaveUp;
        Err(given_up)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc;
    use std::time::Instant;

    #[test]
    fn quick_work_returns_its_result_and_is_never_late() {
        let late = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&late);
        let result = run_within(
            Duration::from_secs(5),
            || 7,
            || panic!("gave up on quick work"),
            move |_: i32| {
                counted.fetch_add(1, Ordering::SeqCst);
            },
        );
        assert_eq!(result, Ok(7));
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(late.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn slow_work_gives_up_at_the_limit_and_hands_its_result_over_later() {
        let (late_tx, late_rx) = mpsc::channel();
        let (order_tx, order_rx) = mpsc::channel();
        let order_late = order_tx.clone();
        let started = Instant::now();
        let result = run_within(
            Duration::from_millis(50),
            || {
                std::thread::sleep(Duration::from_millis(1000));
                9
            },
            move || {
                order_tx.send("give_up").unwrap();
                "snapshot"
            },
            move |late| {
                order_late.send("late").unwrap();
                late_tx.send(late).unwrap();
            },
        );
        let waited = started.elapsed();
        assert_eq!(result, Err("snapshot"));
        assert!(waited >= Duration::from_millis(50), "{waited:?}");
        // Well before the work ends.
        assert!(waited < Duration::from_millis(900), "{waited:?}");
        assert_eq!(late_rx.recv_timeout(Duration::from_secs(5)), Ok(9));
        assert_eq!(order_rx.recv().unwrap(), "give_up");
        assert_eq!(order_rx.recv().unwrap(), "late");
    }

    #[test]
    fn work_ending_while_the_caller_gives_up_is_handed_over_late() {
        let (giving_up_tx, giving_up_rx) = mpsc::channel();
        let (ended_tx, ended_rx) = mpsc::channel();
        let (late_tx, late_rx) = mpsc::channel();
        let result = run_within(
            Duration::from_millis(20),
            move || {
                // Ends only once the caller is giving up.
                giving_up_rx.recv().unwrap();
                ended_tx.send(()).unwrap();
                5
            },
            move || {
                giving_up_tx.send(()).unwrap();
                ended_rx.recv_timeout(Duration::from_secs(5)).unwrap();
            },
            move |late: i32| late_tx.send(late).unwrap(),
        );
        assert_eq!(result, Err(()));
        assert_eq!(late_rx.recv_timeout(Duration::from_secs(5)), Ok(5));
        assert!(late_rx.recv_timeout(Duration::from_millis(50)).is_err());
    }
}
