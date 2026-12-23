//! Port of the `ParallelRows` tests of `ParallelSelectionTests`.

use std::sync::atomic::{AtomicUsize, Ordering};

use stack_core::parallel;

#[test]
fn parallel_rows_cover_every_index_exactly_once() {
    let count = 10_007;
    let hits: Vec<AtomicUsize> = (0..count).map(|_| AtomicUsize::new(0)).collect();
    parallel::perform(count, |range| {
        for index in range {
            hits[index].fetch_add(1, Ordering::Relaxed);
        }
    });
    assert!(hits.iter().all(|hit| hit.load(Ordering::Relaxed) == 1));
}

#[test]
fn parallel_rows_handle_empty_and_single_counts() {
    parallel::perform(0, |_| panic!("called for an empty range"));
    let seen = AtomicUsize::new(0);
    parallel::perform(1, |range| {
        seen.fetch_add(range.len(), Ordering::Relaxed);
    });
    assert_eq!(seen.load(Ordering::Relaxed), 1);
}

#[test]
fn the_ranges_are_disjoint_and_consecutive_and_map_returns_them_in_order() {
    let ranges = parallel::map_ranges(1_000, |range| range);
    assert_eq!(ranges.first().map(|range| range.start), Some(0));
    assert_eq!(ranges.last().map(|range| range.end), Some(1_000));
    for pair in ranges.windows(2) {
        assert_eq!(pair[0].end, pair[1].start);
    }
    assert!(parallel::map_ranges(0, |range| range).is_empty());
}
