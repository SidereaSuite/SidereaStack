//! The number of frames a step works on at once follows the compute-thread limit (SIDEREA-256). The limit is global to the process,
//! so this binary holds one test only and nothing else in it touches the limit.

use stack_core::threads;
use stack_stacking::StackingContext;

#[test]
fn the_default_of_concurrent_frames_never_exceeds_the_thread_limit() {
    // One compute thread means one frame at a time, although the usual minimum is 2.
    threads::set_limit(Some(1));
    assert_eq!(StackingContext::default_concurrent_frames(), 1);

    // With room for two the minimum of 2 is kept; the memory cap may only lower it to that minimum.
    let two = threads::set_limit(Some(2));
    assert_eq!(StackingContext::default_concurrent_frames(), two.min(2));
    assert_eq!(
        StackingContext::new(
            "/unused",
            std::sync::Arc::new(stack_io::ImageFormatRegistry::portable())
        )
        .max_concurrent_frames,
        two.min(2),
        "a new context takes the default"
    );

    // No limit: one frame per core as before, at least 2 (when the machine has one core the limit is 1 and so is the default).
    threads::set_limit(None);
    let all = threads::available();
    let default = StackingContext::default_concurrent_frames();
    assert!(default <= all, "{default} frames for {all} cores");
    assert!(default >= all.min(2), "{default} frames for {all} cores");
}
