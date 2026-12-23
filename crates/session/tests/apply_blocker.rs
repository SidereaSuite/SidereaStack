//! Port of `ApplyBlockerTests`.

use stack_session::ApplyBlocker;

#[test]
fn apply_needs_an_image() {
    assert_eq!(
        ApplyBlocker::reason(false, false),
        Some(ApplyBlocker::NoImage)
    );
    assert_eq!(
        ApplyBlocker::reason(false, true),
        Some(ApplyBlocker::NoImage)
    );
}

#[test]
fn apply_waits_for_a_running_operation() {
    assert_eq!(ApplyBlocker::reason(true, true), Some(ApplyBlocker::Busy));
}

#[test]
fn apply_is_free_with_an_image_and_nothing_running() {
    assert_eq!(ApplyBlocker::reason(true, false), None);
}

#[test]
fn each_reason_has_its_own_sentence() {
    assert!(!ApplyBlocker::NoImage.message().is_empty());
    assert!(!ApplyBlocker::Busy.message().is_empty());
    assert_ne!(
        ApplyBlocker::NoImage.message(),
        ApplyBlocker::Busy.message()
    );
}
