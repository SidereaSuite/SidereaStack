//! Cancelling a job at job granularity.
//!
//! Swift cancels a `Task`, which the pixel math checks at a few places. The Rust `ProcessingModule::apply` has no hook to
//! look at a flag from inside the module, so a cancelled job runs to its end on its thread and its result is dropped; the
//! session checks the token before it starts the next stage and before it delivers.

use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use crate::lock;

#[derive(Debug, Default)]
pub struct CancelToken {
    cancelled: Mutex<bool>,
    changed: Condvar,
}

impl CancelToken {
    pub fn new() -> Arc<CancelToken> {
        Arc::new(CancelToken::default())
    }

    pub fn cancel(&self) {
        *lock(&self.cancelled) = true;
        self.changed.notify_all();
    }

    pub fn is_cancelled(&self) -> bool {
        *lock(&self.cancelled)
    }

    /// Sleeps for `duration` or until the token is cancelled; returns whether it is cancelled. The debounce of the live
    /// preview waits like this, so a newer request ends the wait of an older one at once.
    pub fn wait_cancelled_for(&self, duration: Duration) -> bool {
        let guard = lock(&self.cancelled);
        let (guard, _) = self
            .changed
            .wait_timeout_while(guard, duration, |cancelled| !*cancelled)
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *guard
    }
}
