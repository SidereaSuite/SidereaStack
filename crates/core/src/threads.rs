//! The one limit for the compute threads (SIDEREA-256). The app's setting "Compute threads" sets it; every parallel calculation asks
//! it instead of counting the cores itself: the rayon loops through [`install`] (and [`crate::parallel`], which uses it), the places
//! that spawn their own `std::thread`s through [`limit`]. No limit set means all cores, as before.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use rayon::{ThreadPool, ThreadPoolBuilder};

/// The limit as set (already clamped), 0 while none is set.
static REQUESTED: AtomicUsize = AtomicUsize::new(0);
/// The rayon pool of the last limit that differed from the global pool, so that [`install`] does not build one per call.
static POOL: Mutex<Option<(usize, Arc<ThreadPool>)>> = Mutex::new(None);

/// The cores of this machine (at least 1). Not the limit: use this for what the machine *is* (the load share in the status bar),
/// [`limit`] for what the app may *use*.
pub fn available() -> usize {
    std::thread::available_parallelism().map_or(1, usize::from)
}

/// `requested` brought into `1..=available`: no thread count below one makes sense, and more threads than cores only add overhead.
fn clamped(requested: usize, available: usize) -> usize {
    requested.clamp(1, available.max(1))
}

/// The number of threads the app may compute on: the limit set with [`set_limit`], else all cores. Always at least 1.
pub fn limit() -> usize {
    match REQUESTED.load(Ordering::Relaxed) {
        0 => available(),
        requested => clamped(requested, available()),
    }
}

/// Sets the limit (`None`: all cores again) and returns the number that is in force. Works at any time, but how much of a running
/// app it reaches depends on the place: [`install`] and [`limit`] read it on every call, so the next calculation obeys it;
/// a calculation that is already running keeps the threads it has, and objects that took the number when they were built (a
/// `StackingContext`, a `FrameAnalyzer`) keep theirs until they are built anew. rayon's global pool can be sized only once per
/// process: this call does it if nothing has used the pool yet (the usual case at launch), later changes go through [`install`].
pub fn set_limit(threads: Option<usize>) -> usize {
    let Some(threads) = threads else {
        REQUESTED.store(0, Ordering::Relaxed);
        return available();
    };
    let effective = clamped(threads, available());
    REQUESTED.store(effective, Ordering::Relaxed);
    // An error means the global pool exists already, which `install` handles.
    let _ = ThreadPoolBuilder::new()
        .num_threads(effective)
        .build_global();
    effective
}

/// The pool of `size` threads, built on the first call and kept while the size stays the same.
fn pool_of(size: usize) -> Option<Arc<ThreadPool>> {
    let mut slot = POOL.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((existing, pool)) = slot.as_ref()
        && *existing == size
    {
        return Some(Arc::clone(pool));
    }
    let pool = Arc::new(ThreadPoolBuilder::new().num_threads(size).build().ok()?);
    *slot = Some((size, Arc::clone(&pool)));
    Some(pool)
}

/// Runs `op` so that every rayon loop inside it obeys the limit: directly when no limit is set or the global pool has the size of the
/// limit already, else on a pool of the limit's size. Wrap the *whole* parallel calculation, not a single `par_iter`.
pub fn install<R: Send>(op: impl FnOnce() -> R + Send) -> R {
    let limit = limit();
    if REQUESTED.load(Ordering::Relaxed) == 0 || rayon::current_num_threads() == limit {
        return op();
    }
    match pool_of(limit) {
        Some(pool) => pool.install(op),
        // No thread could be started for the pool: compute on the global one rather than not at all.
        None => op(),
    }
}

#[cfg(test)]
mod tests {
    use super::clamped;

    #[test]
    fn a_request_is_brought_into_one_to_the_cores() {
        assert_eq!(clamped(0, 8), 1);
        assert_eq!(clamped(1, 8), 1);
        assert_eq!(clamped(5, 8), 5);
        assert_eq!(clamped(64, 8), 8);
        assert_eq!(clamped(3, 0), 1);
    }
}
