//! Swift: `ParallelRows`. Splits a loop over rows (or any independent indices) across the CPU cores with rayon.

use std::ops::Range;

use rayon::prelude::*;

/// Several chunks per core even out rows of unequal cost (a Lanczos row with many NaN pixels is cheaper).
const CHUNKS_PER_THREAD: usize = 4;

fn chunk_count(count: usize) -> usize {
    count.min(rayon::current_num_threads() * CHUNKS_PER_THREAD)
}

/// The `chunk`-th of `chunks` consecutive, disjoint ranges that together cover `0..count`.
fn chunk_range(count: usize, chunks: usize, chunk: usize) -> Range<usize> {
    // Widened so that `count * chunk` cannot overflow on a 32-bit target.
    let bound = |chunk: usize| (count as u128 * chunk as u128 / chunks as u128) as usize;
    bound(chunk)..bound(chunk + 1)
}

/// Calls `body` with disjoint, consecutive ranges that together cover `0..count`, concurrently when there is more
/// than one core and more than one index. `body` must not rely on the order of the calls. Returns when every range
/// is done.
pub fn perform(count: usize, body: impl Fn(Range<usize>) + Sync + Send) {
    if count == 0 {
        return;
    }
    // On the pool of the thread limit (`threads`), so that the chunks are counted for the threads there are.
    crate::threads::install(|| {
        let chunks = chunk_count(count);
        if chunks <= 1 {
            body(0..count);
            return;
        }
        (0..chunks)
            .into_par_iter()
            .for_each(|chunk| body(chunk_range(count, chunks, chunk)));
    });
}

/// Like [`perform`], and collects what `body` returns for each range, in the order of the ranges. This is the way to
/// get results out of the parallel part without sharing memory: the safe counterpart of the disjoint writes of
/// Swift's `ParallelRows`.
pub fn map_ranges<T: Send>(count: usize, body: impl Fn(Range<usize>) -> T + Sync + Send) -> Vec<T> {
    if count == 0 {
        return Vec::new();
    }
    crate::threads::install(|| {
        let chunks = chunk_count(count);
        if chunks <= 1 {
            return vec![body(0..count)];
        }
        (0..chunks)
            .into_par_iter()
            .map(|chunk| body(chunk_range(count, chunks, chunk)))
            .collect()
    })
}
