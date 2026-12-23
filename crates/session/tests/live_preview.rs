//! Port of `LivePreviewTests` and `LivePreviewApproximationTests` (SidereaSessionTests.swift): what the preview delivers, how
//! a stale or cancelled one is dropped, the shrunk copy and its cache, and the before/after toggle.

mod support;

use std::sync::Arc;
use std::time::Duration;

use stack_core::{ImageBuffer, ParameterValue, ParameterValues};
use stack_session::{PreviewRequest, PreviewStatus, Session, SessionError};
use support::*;

fn preview_add(session: &Session, amount: f64) {
    session
        .start_live_preview(PreviewRequest::new("test.add", add(amount), 64))
        .unwrap();
}

fn after(session: &Session) -> f32 {
    brightness(&session.preview_after_image().unwrap())
}

fn wait_for_picture(session: &Session) {
    wait_until(|| snapshot(session).preview.has_picture);
}

#[test]
fn delivers_the_processed_picture() {
    let session = session(&Gate::new());

    preview_add(&session, 0.25);
    wait_for_picture(&session);

    assert_eq!(after(&session), 0.25);
    let preview = snapshot(&session).preview;
    assert_eq!(preview.status, PreviewStatus::Ready);
    assert_eq!(preview.module_id.as_deref(), Some("test.add"));
    assert_eq!(preview.revision, 1);
    assert!(!preview.is_approximate);
}

#[test]
fn the_unprocessed_picture_lies_beside_the_preview_and_the_toggle_picks_one() {
    let session = session(&Gate::new());

    preview_add(&session, 0.25);
    wait_for_picture(&session);

    // The "before" is the shrunk image as it is, made before the module ran on it.
    assert_eq!(brightness(&session.preview_before_image().unwrap()), 0.0);
    assert_eq!(
        brightness(&session.displayed_preview_image().unwrap()),
        0.25
    );
    assert!(!snapshot(&session).shows_before);

    session.set_shows_before(true);
    assert!(snapshot(&session).shows_before);
    assert_eq!(brightness(&session.displayed_preview_image().unwrap()), 0.0);

    session.set_shows_before(false);
    assert_eq!(
        brightness(&session.displayed_preview_image().unwrap()),
        0.25
    );
}

#[test]
fn a_failing_module_still_shows_the_current_picture_and_reports_the_failure() {
    let session = session(&Gate::new());

    session
        .start_live_preview(PreviewRequest::new("test.fail", ParameterValues::new(), 64))
        .unwrap();
    wait_until(|| snapshot(&session).preview.status == PreviewStatus::Failed);

    let preview = snapshot(&session).preview;
    assert_eq!(preview.error.as_deref(), Some("nope"));
    assert!(!preview.has_picture);
    // The left half is the image as it is, which the failure does not change.
    assert_eq!(brightness(&session.preview_before_image().unwrap()), 0.0);
}

#[test]
fn a_failure_keeps_the_last_good_picture() {
    let session = session(&Gate::new());
    preview_add(&session, 0.25);
    wait_for_picture(&session);

    session
        .start_live_preview(PreviewRequest::new("test.fail", ParameterValues::new(), 64))
        .unwrap();
    wait_until(|| snapshot(&session).preview.status == PreviewStatus::Failed);

    assert_eq!(after(&session), 0.25);
    // The next good one clears the message.
    preview_add(&session, 0.5);
    wait_until(|| snapshot(&session).preview.status == PreviewStatus::Ready);
    assert_eq!(after(&session), 0.5);
    assert_eq!(snapshot(&session).preview.error, None);
}

#[test]
fn a_cancelled_preview_delivers_nothing() {
    let session = session_with(standard_modules(&Gate::new()), Duration::from_millis(100));

    preview_add(&session, 0.25);
    assert_eq!(snapshot(&session).preview.status, PreviewStatus::Running);
    session.cancel_live_preview();
    settle();
    std::thread::sleep(Duration::from_millis(100));

    let preview = snapshot(&session).preview;
    assert_eq!(preview.status, PreviewStatus::Idle);
    assert!(!preview.has_picture);
    assert!(session.preview_after_image().is_none());
}

#[test]
fn a_newer_preview_supersedes_the_older_one() {
    let gate = Gate::new();
    let session = session(&gate);

    // The older run is inside its module when the newer request comes.
    session
        .start_live_preview(PreviewRequest::new(
            "test.gated",
            ParameterValues::new(),
            64,
        ))
        .unwrap();
    gate.wait_until_entered();
    preview_add(&session, 0.5);
    wait_for_picture(&session);
    gate.open();
    settle();

    // The older one finished later and was not delivered: the picture is still the newer one's.
    assert_eq!(after(&session), 0.5);
    assert_eq!(snapshot(&session).preview.revision, 1);
    assert_eq!(
        snapshot(&session).preview.module_id.as_deref(),
        Some("test.add")
    );
}

#[test]
fn only_the_newest_of_two_quick_requests_runs_the_module() {
    let module = AddModule::new();
    let threads = module.threads.clone();
    let session = session_with(vec![Box::new(module)], Duration::from_millis(200));

    preview_add(&session, 0.25);
    preview_add(&session, 0.5);
    wait_for_picture(&session);
    settle();

    assert_eq!(after(&session), 0.5);
    // Only the newer request got as far as running the module.
    assert_eq!(threads.lock().unwrap().len(), 1);
}

#[test]
fn a_changed_image_drops_the_running_preview() {
    let gate = Gate::new();
    let session = session(&gate);
    session
        .start_live_preview(PreviewRequest::new(
            "test.gated",
            ParameterValues::new(),
            64,
        ))
        .unwrap();
    gate.wait_until_entered();

    session.start(image(4, 4, 1.0));
    gate.open();
    settle();

    assert!(!snapshot(&session).preview.has_picture);
    assert_eq!(snapshot(&session).preview.status, PreviewStatus::Idle);
}

#[test]
fn a_step_applied_while_the_preview_runs_drops_its_result() {
    let gate = Gate::new();
    let session = session(&gate);
    session
        .start_live_preview(PreviewRequest::new(
            "test.gated",
            ParameterValues::new(),
            64,
        ))
        .unwrap();
    gate.wait_until_entered();

    // The image changes under the running preview without anyone cancelling it.
    session.apply("test.add", add(0.5)).unwrap().wait();
    gate.open();
    settle();

    let preview = snapshot(&session).preview;
    assert!(!preview.has_picture);
    assert_eq!(preview.error, None);
    assert_eq!(preview.status, PreviewStatus::Idle);
}

#[test]
fn cancelling_while_the_module_runs_delivers_nothing() {
    let gate = Gate::new();
    let session = session(&gate);
    session
        .start_live_preview(PreviewRequest::new(
            "test.gated",
            ParameterValues::new(),
            64,
        ))
        .unwrap();
    gate.wait_until_entered();

    session.cancel_live_preview();
    gate.open();
    settle();

    assert!(!snapshot(&session).preview.has_picture);
    assert_eq!(snapshot(&session).preview.status, PreviewStatus::Idle);
}

#[test]
fn undo_drops_the_preview_of_the_image_it_replaces() {
    let session = session(&Gate::new());
    session.apply("test.add", add(0.5)).unwrap().wait();
    preview_add(&session, 0.25);
    wait_for_picture(&session);

    session.undo().unwrap();

    assert!(!snapshot(&session).preview.has_picture);
    assert!(session.preview_after_image().is_none());
}

#[test]
fn a_preview_needs_an_image_a_known_module_and_a_size() {
    let session = session(&Gate::new());
    assert_eq!(
        session.start_live_preview(PreviewRequest::new("test.add", add(0.1), 0)),
        Err(SessionError::InvalidPreviewSize)
    );
    assert_eq!(
        session.start_live_preview(PreviewRequest::new("test.nope", add(0.1), 64)),
        Err(SessionError::UnknownModule("test.nope".into()))
    );
    session.close();
    assert!(matches!(
        session.start_live_preview(PreviewRequest::new("test.add", add(0.1), 64)),
        Err(SessionError::Blocked(_))
    ));
}

fn big_session(width: usize, height: usize) -> Session {
    let session = session(&Gate::new());
    session.start(image(width, height, 0.0));
    session
}

#[test]
fn pixel_parameters_are_scaled_to_the_downsampled_image() {
    let session = big_session(256, 128);
    let mut values = ParameterValues::new();
    values.set("radius", ParameterValue::Number(20.0));

    // 256 px wide shown at most 64 px: a quarter, so a 20 px radius becomes 5 px.
    session
        .start_live_preview(PreviewRequest::new("test.radius", values, 64))
        .unwrap();
    wait_for_picture(&session);

    assert_eq!(after(&session), 5.0);
    assert_eq!(session.preview_after_image().unwrap().width(), 64);
}

fn preview_width_and_brightness(session: &Session, max_dimension: usize) -> (usize, f32) {
    let revision = snapshot(session).preview.revision;
    session
        .start_live_preview(PreviewRequest::new("test.add", add(0.0), max_dimension))
        .unwrap();
    wait_until(|| snapshot(session).preview.revision > revision);
    let image = session.preview_after_image().unwrap();
    (image.width(), brightness(&image))
}

#[test]
fn the_downsampled_copy_follows_apply_undo_and_the_size_setting() {
    let session = big_session(256, 256);

    assert_eq!(preview_width_and_brightness(&session, 64), (64, 0.0));
    assert_eq!(preview_width_and_brightness(&session, 64), (64, 0.0));
    assert_eq!(preview_width_and_brightness(&session, 128), (128, 0.0));
    session.apply("test.add", add(0.5)).unwrap().wait();
    assert_eq!(preview_width_and_brightness(&session, 128), (128, 0.5));
    session.undo().unwrap();
    assert_eq!(preview_width_and_brightness(&session, 128), (128, 0.0));
}

#[test]
fn the_downsampled_copy_is_reused_until_the_image_or_the_size_changes() {
    let session = big_session(256, 256);
    let mut copies: Vec<Arc<ImageBuffer>> = Vec::new();
    let mut run = |session: &Session, max_dimension: usize| {
        preview_width_and_brightness(session, max_dimension);
        copies.push(session.preview_before_image().unwrap());
    };

    run(&session, 64);
    run(&session, 64);
    run(&session, 128);
    run(&session, 128);
    session.apply("test.add", add(0.5)).unwrap().wait();
    run(&session, 128);
    session.undo().unwrap();
    run(&session, 128);

    // Same image and size: the second run gets the first run's copy.
    assert!(Arc::ptr_eq(&copies[0], &copies[1]));
    // Another size, an applied step and an undo each make a new copy.
    assert!(!Arc::ptr_eq(&copies[1], &copies[2]));
    assert!(Arc::ptr_eq(&copies[2], &copies[3]));
    assert!(!Arc::ptr_eq(&copies[3], &copies[4]));
    assert!(!Arc::ptr_eq(&copies[4], &copies[5]));
    assert!(!Arc::ptr_eq(&copies[3], &copies[5]));
}

fn is_approximate(image_width: usize, size: f64) -> bool {
    let session = session_with(vec![Box::new(SizeModule::new())], Duration::from_millis(5));
    session.start(image(image_width, image_width / 2, 0.0));
    let mut values = ParameterValues::new();
    values.set("size", ParameterValue::Number(size));
    session
        .start_live_preview(PreviewRequest::new("test.size", values, 64))
        .unwrap();
    wait_for_picture(&session);
    snapshot(&session).preview.is_approximate
}

#[test]
fn a_length_raised_to_the_lower_bound_makes_the_preview_approximate() {
    // 256 -> 64 is a factor of 0.25: a size of 1 px would be 0.25 px, but the range starts at 1.
    assert!(is_approximate(256, 1.0));
}

#[test]
fn a_length_that_fits_keeps_the_preview_exact() {
    assert!(!is_approximate(256, 8.0));
    // No downsampling at all: the preview is the real thing, even at the lower bound.
    assert!(!is_approximate(64, 1.0));
}
