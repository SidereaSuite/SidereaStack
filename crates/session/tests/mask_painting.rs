//! Port of `MaskPaintingSessionTests` (MaskPaintingSessionTests.swift): painting the mask of the open image, its undo, and
//! how a geometry step carries it. The overlay test has no counterpart (the overlay is a later ticket); "unsaved edits" is
//! `snapshot().paint.edited` here.

mod support;

use stack_core::{
    ImageBuffer, PaintBrush, PaintEditKind, PaintMode, PaintedMask, ParameterValue,
    ParameterValues, StepMask, StepMaskKind,
};
use stack_session::{AppliedStep, ApplyOutcome, PreviewRequest, Session};
use support::*;

fn brush() -> PaintBrush {
    PaintBrush::new(PaintMode::Paint, 10.0, 0.0, 1.0)
}

fn value(mask: &Option<PaintedMask>, x: usize, y: usize) -> f32 {
    mask.as_ref()
        .map_or(-1.0, |mask| mask.values()[y * mask.width() + x])
}

fn paint(session: &Session, at: (f64, f64), brush: PaintBrush) {
    session.begin_stroke(brush, at.0, at.1);
    session.end_stroke();
}

fn painted() -> StepMask {
    StepMask::of_kind(StepMaskKind::Painted)
}

fn apply_brighten(session: &Session, mask: StepMask) {
    let job = session.apply_masked("test.add", add(0.1), mask).unwrap();
    assert_eq!(job.wait(), ApplyOutcome::Applied);
}

fn apply_crop(session: &Session, left: f64) {
    let mut values = ParameterValues::new();
    values.set("left", ParameterValue::Number(left));
    let job = session.apply("test.crop-left", values).unwrap();
    assert_eq!(job.wait(), ApplyOutcome::Applied);
}

fn all_pixels(session: &Session, expected: f32) -> bool {
    session
        .current_image()
        .unwrap()
        .pixels()
        .iter()
        .all(|&pixel| (pixel - expected).abs() < 1e-6)
}

#[test]
fn a_stroke_creates_the_layer_at_the_size_of_the_image() {
    let session = mask_session(64, 48, 1);
    assert!(session.painted_mask().is_none());

    paint(&session, (20.0, 20.0), brush());

    let mask = session.painted_mask();
    assert_eq!(
        mask.as_ref().map(|m| (m.width(), m.height())),
        Some((64, 48))
    );
    assert_eq!(value(&mask, 20, 20), 1.0);
    assert_eq!(value(&mask, 40, 40), 0.0);
}

#[test]
fn the_stroke_in_progress_is_visible_before_it_ends() {
    let session = mask_session(64, 48, 1);

    session.begin_stroke(brush(), 10.0, 10.0);
    session.extend_stroke(30.0, 10.0);

    assert!(session.is_stroking());
    assert_eq!(value(&session.current_painted_mask(), 25, 10), 1.0);
    assert!(session.painted_mask().is_some_and(|mask| mask.is_blank()));
    session.end_stroke();
    assert!(!session.is_stroking());
    assert_eq!(value(&session.painted_mask(), 25, 10), 1.0);
}

#[test]
fn each_stroke_is_one_undo_step() {
    let session = mask_session(64, 48, 1);
    paint(&session, (10.0, 10.0), brush());
    paint(&session, (40.0, 30.0), brush());

    assert!(session.can_undo_paint() && !session.can_redo_paint());
    assert_eq!(
        session.undo_paint_kind(),
        Some(PaintEditKind::Stroke(PaintMode::Paint))
    );
    session.undo_paint();
    assert!(
        value(&session.painted_mask(), 40, 30) == 0.0
            && value(&session.painted_mask(), 10, 10) == 1.0
    );
    session.undo_paint();
    assert!(session.painted_mask().is_some_and(|mask| mask.is_blank()));
    assert!(!session.undo_paint(), "nothing left");
    session.redo_paint();
    session.redo_paint();
    assert!(
        value(&session.painted_mask(), 40, 30) == 1.0
            && value(&session.painted_mask(), 10, 10) == 1.0
    );
    assert!(!session.can_redo_paint());
}

#[test]
fn the_eraser_is_a_stroke_too() {
    let session = mask_session(64, 48, 1);
    paint(&session, (20.0, 20.0), brush());

    paint(
        &session,
        (20.0, 20.0),
        brush().setting_mode(PaintMode::Erase),
    );

    assert_eq!(value(&session.painted_mask(), 20, 20), 0.0);
    assert_eq!(
        session.undo_paint_kind(),
        Some(PaintEditKind::Stroke(PaintMode::Erase))
    );
    session.undo_paint();
    assert_eq!(value(&session.painted_mask(), 20, 20), 1.0);
}

#[test]
fn fill_and_clear_are_undoable() {
    let session = mask_session(64, 48, 1);
    paint(&session, (20.0, 20.0), brush());

    session.fill_painted_mask();
    assert!(
        session
            .painted_mask()
            .unwrap()
            .values()
            .iter()
            .all(|&v| v == 1.0)
    );
    assert_eq!(session.undo_paint_kind(), Some(PaintEditKind::Fill));
    session.clear_painted_mask();
    assert!(session.painted_mask().unwrap().is_blank());
    assert_eq!(session.undo_paint_kind(), Some(PaintEditKind::Clear));
    session.undo_paint();
    assert!(
        session
            .painted_mask()
            .unwrap()
            .values()
            .iter()
            .all(|&v| v == 1.0)
    );
    session.undo_paint();
    assert!(
        value(&session.painted_mask(), 20, 20) == 1.0
            && value(&session.painted_mask(), 0, 0) == 0.0
    );
}

#[test]
fn clearing_a_blank_mask_leaves_no_undo_entry() {
    let session = mask_session(64, 48, 1);

    session.clear_painted_mask();

    assert!(!session.can_undo_paint());
}

#[test]
fn strokes_are_not_image_history() {
    let session = mask_session(64, 48, 1);

    paint(&session, (20.0, 20.0), brush());

    assert!(session.history().is_empty());
}

#[test]
fn a_step_keeps_the_layer_it_ran_through_while_later_strokes_go_on() {
    let session = mask_session(64, 48, 1);
    paint(&session, (20.0, 20.0), brush());

    apply_brighten(&session, painted());
    paint(&session, (50.0, 40.0), brush());

    let history = session.history();
    let recorded = history.last().unwrap().mask.painted().cloned();
    let recorded = recorded.expect("the layer is recorded with the step");
    assert!(
        recorded.values()[20 * 64 + 20] == 1.0 && recorded.values()[40 * 64 + 50] == 0.0,
        "the layer as it was when the step ran"
    );
    assert_eq!(value(&session.painted_mask(), 50, 40), 1.0);
    let image = session.current_image().unwrap();
    assert!(
        (image.pixels()[20 * 64 + 20] - 0.3).abs() < 1e-6,
        "brightened where painted"
    );
    assert_eq!(
        image.pixels()[40 * 64 + 50],
        0.2,
        "untouched where not painted yet"
    );
    assert_eq!(
        session.applied_steps().last().unwrap().mask.painted(),
        Some(&recorded)
    );
}

#[test]
fn the_complement_kind_changes_everything_but_the_paint() {
    let session = mask_session(64, 48, 1);
    paint(&session, (20.0, 20.0), brush());

    apply_brighten(&session, StepMask::of_kind(StepMaskKind::OutsidePainted));

    let image = session.current_image().unwrap();
    assert_eq!(image.pixels()[20 * 64 + 20], 0.2);
    assert!((image.pixels()[40 * 64 + 50] - 0.3).abs() < 1e-6);
}

#[test]
fn a_painted_step_without_any_paint_changes_nothing() {
    let session = mask_session(64, 48, 1);

    apply_brighten(&session, painted());

    assert!(all_pixels(&session, 0.2));
}

#[test]
fn a_geometry_step_carries_the_mask_and_undo_brings_it_back() {
    let session = mask_session(64, 48, 1);
    paint(&session, (40.0, 20.0), brush());
    let before = session.painted_mask().unwrap();

    apply_crop(&session, 30.0);

    let cropped = session.painted_mask().unwrap();
    assert_eq!((cropped.width(), cropped.height()), (34, 48));
    assert_eq!(
        cropped.values()[20 * 34 + 10],
        1.0,
        "the same spot of the picture: x - 30"
    );
    assert!(
        !session.can_undo_paint(),
        "the strokes of the old size cannot be undone any more"
    );

    session.undo().unwrap();
    assert_eq!(session.painted_mask(), Some(before));
    assert_eq!(session.painted_mask().unwrap().width(), 64);

    session.redo().unwrap();
    assert_eq!(session.painted_mask(), Some(cropped));
}

#[test]
fn a_geometry_step_without_a_mask_leaves_none_behind() {
    let session = mask_session(64, 48, 1);

    apply_crop(&session, 30.0);

    assert!(session.painted_mask().is_none());
}

#[test]
fn undoing_a_crop_that_came_before_painting_leaves_no_stretched_mask() {
    let session = mask_session(64, 48, 1);
    apply_crop(&session, 30.0);
    paint(&session, (10.0, 20.0), brush());
    assert_eq!(
        session.painted_mask().unwrap().width(),
        34,
        "painted on the cropped image"
    );

    session.undo().unwrap();

    // The layer has the size of the cropped image; over the 64 px wide image it would be stretched, so it is gone.
    assert!(session.painted_mask().is_none());
    apply_brighten(&session, painted());
    assert!(
        all_pixels(&session, 0.2),
        "nothing painted on this image: the step changes nothing"
    );
}

#[test]
fn redoing_a_crop_that_came_before_painting_gives_back_no_mask() {
    let session = mask_session(64, 48, 1);
    apply_crop(&session, 30.0);
    paint(&session, (10.0, 20.0), brush());
    session.undo().unwrap();

    session.redo().unwrap();

    assert_eq!(session.current_image().unwrap().width(), 34);
    assert!(
        session.painted_mask().is_none(),
        "the crop carried no mask; strokes of the undone branch are gone"
    );
}

#[test]
fn a_project_reopened_with_a_crop_forgets_the_mask_when_the_crop_is_undone() {
    let session = mask_session(64, 48, 1);
    let mut values = ParameterValues::new();
    values.set("left", ParameterValue::Number(30.0));
    let step = AppliedStep {
        module_id: "test.crop-left".to_string(),
        module_name: "Crop Left".to_string(),
        parameters: values,
        mask: StepMask::none(),
        group: None,
    };
    assert_eq!(session.replay(&[step]), Ok(()));
    // The saved mask belongs to the cropped image (34 x 48); the replay ran without it.
    let mut values = vec![0.0_f32; 34 * 48];
    values[20 * 34 + 10] = 1.0;
    session.restore_painted_mask(Some(PaintedMask::from_values(34, 48, values).unwrap()));

    session.undo().unwrap();

    assert_eq!(session.current_image().unwrap().width(), 64);
    assert!(
        session.painted_mask().is_none(),
        "the history before the crop is unknown; a mask of the wrong size is dropped, not stretched"
    );
    apply_brighten(&session, painted());
    assert!(all_pixels(&session, 0.2));
}

#[test]
fn a_mask_of_another_size_than_the_image_is_dropped_by_undo_and_redo() {
    let session = mask_session(64, 48, 1);
    apply_brighten(&session, StepMask::none());
    session.restore_painted_mask(Some(PaintedMask::new(32, 24, 1.0).unwrap()));

    session.undo().unwrap();
    assert!(session.painted_mask().is_none());

    session.restore_painted_mask(Some(PaintedMask::new(32, 24, 1.0).unwrap()));
    session.redo().unwrap();
    assert!(session.painted_mask().is_none());
}

#[test]
fn undo_keeps_a_mask_that_fits_the_image() {
    let session = mask_session(64, 48, 1);
    paint(&session, (20.0, 20.0), brush());
    apply_brighten(&session, StepMask::none());

    session.undo().unwrap();

    assert_eq!(value(&session.painted_mask(), 20, 20), 1.0);
}

#[test]
fn a_step_with_a_painted_mask_works_on_every_channel_of_a_color_image() {
    let session = mask_session(64, 48, 3);
    paint(&session, (20.0, 20.0), brush());

    apply_brighten(&session, painted());

    let result = session.current_image().unwrap();
    let plane = 64 * 48;
    for channel in 0..3 {
        assert!(
            (result.pixels()[channel * plane + 20 * 64 + 20] - 0.3).abs() < 1e-6,
            "channel {channel} painted"
        );
        assert_eq!(
            result.pixels()[channel * plane + 40 * 64 + 50],
            0.2,
            "channel {channel} unpainted"
        );
    }
}

#[test]
fn the_live_preview_of_a_painted_step_uses_the_layer_resampled_to_the_preview_size() {
    let session = mask_session(64, 48, 1);
    paint(&session, (20.0, 20.0), brush()); // radius 5 around (20, 20) of the 64 x 48 image

    session
        .start_live_preview(PreviewRequest::new("test.add", add(0.1), 32).with_mask(painted()))
        .unwrap();
    wait_until(|| snapshot(&session).preview.has_picture);

    let preview = session.preview_after_image().unwrap();
    assert_eq!(
        (preview.width(), preview.height()),
        (32, 24),
        "half the image size"
    );
    assert!(
        (preview.pixels()[10 * 32 + 10] - 0.3).abs() < 1e-5,
        "the painted spot, at half the coordinates"
    );
    // The brush reaches pixels 15...25 of the image, 7...12 of the preview: everything from column or row 16 on is untouched.
    for y in 0..24 {
        for x in 0..32 {
            if x >= 16 || y >= 16 {
                assert_eq!(
                    preview.pixels()[y * 32 + x],
                    0.2,
                    "({x}, {y}) is not painted"
                );
            }
        }
    }
}

#[test]
fn a_mask_that_no_longer_fits_the_image_is_resampled_when_painting_resumes() {
    let session = mask_session(64, 48, 1);
    session.restore_painted_mask(Some(PaintedMask::new(32, 24, 1.0).unwrap()));

    session.prepare_painted_mask();

    let mask = session.painted_mask().unwrap();
    assert_eq!((mask.width(), mask.height()), (64, 48));
    assert!(mask.values().iter().all(|&v| v == 1.0));
}

#[test]
fn a_mask_that_does_not_fit_still_works_as_a_step_mask() {
    let session = mask_session(64, 48, 1);
    session.restore_painted_mask(Some(PaintedMask::new(32, 24, 1.0).unwrap()));

    apply_brighten(&session, painted());

    assert!(all_pixels(&session, 0.3));
}

#[test]
fn painting_is_an_edit_until_the_mask_is_restored() {
    let session = mask_session(64, 48, 1);
    assert!(!snapshot(&session).paint.edited);

    paint(&session, (20.0, 20.0), brush());
    assert!(snapshot(&session).paint.edited);

    session.restore_painted_mask(Some(PaintedMask::new(64, 48, 1.0).unwrap()));
    assert!(!snapshot(&session).paint.edited);
    assert!(!session.can_undo_paint());

    session.fill_painted_mask();
    session.clear_painted_mask();
    session.undo_paint();
    assert!(snapshot(&session).paint.edited);
}

#[test]
fn a_new_image_has_no_mask() {
    let session = mask_session(64, 48, 1);
    paint(&session, (20.0, 20.0), brush());

    session.start(ImageBuffer::filled(8, 8, 1, 0.0).unwrap());

    let paint_info = snapshot(&session).paint;
    assert!(session.painted_mask().is_none() && !paint_info.can_undo && !paint_info.edited);
    assert!(!paint_info.has_mask);
}

#[test]
fn the_snapshot_tells_the_ui_about_the_mask_and_its_undo() {
    let session = mask_session(64, 48, 1);
    assert!(!snapshot(&session).paint.has_mask);

    paint(&session, (20.0, 20.0), brush());
    let info = snapshot(&session).paint;

    assert!(info.has_mask && info.can_undo && !info.can_redo && !info.is_stroking);
    assert_eq!(info.undo_kind, Some("paint"));
    let revision = info.revision;
    session.begin_stroke(brush(), 40.0, 30.0);
    assert!(snapshot(&session).paint.is_stroking);
    assert_ne!(
        snapshot(&session).paint.revision,
        revision,
        "a stroke in progress changes the layer"
    );
    session.end_stroke();
    let json = session.state_json().unwrap();
    assert!(json.contains("\"paint\":{\"hasMask\":true"), "{json}");
}

#[test]
fn drawing_tells_the_listener() {
    let session = mask_session(64, 48, 1);
    let seen = std::sync::Arc::new(std::sync::Mutex::new(0_u32));
    let counter = seen.clone();
    session.set_listener(move |_| *counter.lock().unwrap() += 1);

    session.begin_stroke(brush(), 10.0, 10.0);
    session.extend_stroke(20.0, 10.0);
    session.end_stroke();

    assert_eq!(*seen.lock().unwrap(), 3);
}
