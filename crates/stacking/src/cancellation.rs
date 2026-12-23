//! Swift: `CancellationFlag`. The cancellation of a run, readable from any thread. Frame loops and the parallel passes of the
//! steps check it between frames (and between blocks of rows), so a cancel takes effect within one frame.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// A flag shared by everything a run starts; cloning it shares the same flag.
#[derive(Debug, Clone, Default)]
pub struct CancellationFlag {
    cancelled: Arc<AtomicBool>,
}

impl CancellationFlag {
    pub fn new() -> CancellationFlag {
        CancellationFlag::default()
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    /// The flag as the plain atomic the plate solver polls (`SolveControl::cancel`).
    pub fn as_atomic(&self) -> &AtomicBool {
        &self.cancelled
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    /// `Err(Cancelled)` once the flag is set (Swift: `Task.checkCancellation()`).
    pub fn check(&self) -> Result<(), crate::error::StackingError> {
        if self.is_cancelled() {
            Err(crate::error::StackingError::Cancelled)
        } else {
            Ok(())
        }
    }
}
