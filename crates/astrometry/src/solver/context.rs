//! Swift: `SolveContext` (`Verification.swift`). Wall-clock budget, cancellation and progress of one solve.

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use super::types::{PlateSolveFailure, SolveControl};

pub struct SolveContext<'a> {
    start: Instant,
    deadline: Instant,
    cancel: Option<&'a AtomicBool>,
    progress: Option<&'a dyn Fn(f64)>,
    last_progress: Cell<f64>,
}

impl<'a> SolveContext<'a> {
    pub fn new(time_limit: f64, control: &SolveControl<'a>) -> SolveContext<'a> {
        let start = Instant::now();
        // A limit that does not fit an `Instant` (or is not a number) means no limit.
        let limit = if time_limit.is_finite() && time_limit >= 0.0 {
            Duration::try_from_secs_f64(time_limit).unwrap_or(Duration::from_secs(u32::MAX.into()))
        } else {
            Duration::from_secs(u32::MAX.into())
        };
        SolveContext {
            start,
            deadline: start.checked_add(limit).unwrap_or(start),
            cancel: control.cancel,
            progress: control.progress,
            last_progress: Cell::new(-1.0),
        }
    }

    pub fn elapsed(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }

    /// Fails with `Cancelled` or `TimedOut`; cheap enough for loops that run a few microseconds per round.
    pub fn checkpoint(&self) -> Result<(), PlateSolveFailure> {
        if self.cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            return Err(PlateSolveFailure::Cancelled);
        }
        if Instant::now() > self.deadline {
            return Err(PlateSolveFailure::TimedOut);
        }
        Ok(())
    }

    pub fn report(&self, fraction: f64) {
        let value = fraction.clamp(0.0, 1.0);
        if value > self.last_progress.get() {
            self.last_progress.set(value);
            if let Some(handler) = self.progress {
                handler(value);
            }
        }
    }
}
