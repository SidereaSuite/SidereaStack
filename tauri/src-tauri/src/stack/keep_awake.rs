//! A long run must go on while the window is hidden or minimized (SIDEREA-259). macOS naps an app whose windows are covered (App Nap) and
//! sleeps an idle Mac; the work of a run happens inside `NSProcessInfo.performActivity`, which switches both off for exactly as long as the
//! block runs (Swift: `SleepBlocker`). The block form needs no unsafe call: there is nothing to forget to end. Other systems need nothing
//! here: Windows and Linux keep a process running behind a covered window (the system sleeping is not prevented there).

/// Runs `work` on this thread with the system kept from napping the app and from sleeping.
#[cfg(target_os = "macos")]
pub fn while_awake(reason: &str, work: impl FnOnce() + Send + 'static) {
    use std::sync::{Arc, Mutex, PoisonError};

    use block2::RcBlock;
    use objc2_foundation::{NSActivityOptions, NSProcessInfo, NSString};

    let slot = Arc::new(Mutex::new(Some(work)));
    let block = {
        let slot = Arc::clone(&slot);
        RcBlock::new(move || {
            let work = slot.lock().unwrap_or_else(PoisonError::into_inner).take();
            if let Some(work) = work {
                work();
            }
        })
    };
    NSProcessInfo::processInfo().performActivityWithOptions_reason_usingBlock(
        NSActivityOptions::UserInitiated,
        &NSString::from_str(reason),
        &block,
    );
    // The block did not run (it always does): do the work anyway rather than lose the run.
    let work = slot.lock().unwrap_or_else(PoisonError::into_inner).take();
    if let Some(work) = work {
        work();
    }
}

#[cfg(not(target_os = "macos"))]
pub fn while_awake(_reason: &str, work: impl FnOnce() + Send + 'static) {
    work();
}

/// Keeps the system from napping the app and from sleeping for as long as it is held, wherever the work runs (the queue's thread belongs to the
/// core). A thread of its own holds the activity so the token itself never crosses threads.
pub struct Awake {
    release: Option<std::sync::mpsc::Sender<()>>,
    /// Set by the holding thread once the activity has ended.
    ended: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl Awake {
    pub fn hold(reason: &str) -> Awake {
        let (release, held) = std::sync::mpsc::channel::<()>();
        let reason = reason.to_string();
        let ended = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let signal = std::sync::Arc::clone(&ended);
        let spawned = std::thread::Builder::new()
            .name("keep-awake".to_string())
            .spawn(move || {
                while_awake(&reason, move || {
                    // Returns when the holder is dropped (the channel closes).
                    let _ = held.recv();
                });
                signal.store(true, std::sync::atomic::Ordering::SeqCst);
            });
        Awake {
            release: spawned.ok().map(|_| release),
            ended,
        }
    }
}

impl Awake {
    /// Whether the activity has ended (after the holder was dropped; the holding thread notes it).
    pub fn has_ended(&self) -> bool {
        self.ended.load(std::sync::atomic::Ordering::SeqCst)
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        // Dropping the sender ends the wait of the thread.
        self.release.take();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    #[test]
    fn a_held_activity_ends_when_the_holder_is_dropped() {
        let awake = Awake::hold("test");
        let ended = Arc::clone(&awake.ended);
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert!(!ended.load(Ordering::SeqCst), "still held");
        drop(awake);
        let started = std::time::Instant::now();
        while !ended.load(Ordering::SeqCst) {
            assert!(
                started.elapsed() < std::time::Duration::from_secs(5),
                "the activity never ended"
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    #[test]
    fn the_work_runs_exactly_once_on_the_calling_thread() {
        let runs = Arc::new(AtomicUsize::new(0));
        let thread = std::thread::current().id();
        let seen = Arc::new(std::sync::Mutex::new(None));
        {
            let (runs, seen) = (Arc::clone(&runs), Arc::clone(&seen));
            while_awake("test", move || {
                runs.fetch_add(1, Ordering::SeqCst);
                *seen.lock().unwrap() = Some(std::thread::current().id());
            });
        }
        assert_eq!(runs.load(Ordering::SeqCst), 1);
        assert_eq!(*seen.lock().unwrap(), Some(thread));
    }
}
