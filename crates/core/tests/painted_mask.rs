//! Port of `PaintBrushTests`, `PaintStrokeTests`, `PaintedMaskTests`, `PaintHistoryTests` and `PaintedStepMaskTests`
//! (PaintedMaskTests.swift).

use stack_core::{
    MaskRegion, PaintBrush, PaintEdit, PaintEditKind, PaintHistory, PaintMode, PaintStroke,
    PaintedMask,
};

fn blank(size: usize) -> PaintedMask {
    PaintedMask::new(size, size, 0.0).unwrap()
}

fn brush(size: f64, softness: f64) -> PaintBrush {
    PaintBrush::default()
        .setting_size(size)
        .setting_softness(softness)
}

fn stroke(brush: PaintBrush, on: &PaintedMask, points: &[(f64, f64)]) -> PaintStroke {
    let mut stroke = PaintStroke::new(brush, on);
    for &(x, y) in points {
        stroke.add(x, y);
    }
    stroke
}

fn value(mask: &PaintedMask, x: usize, y: usize) -> f32 {
    mask.values()[y * mask.width() + x]
}

// MARK: PaintBrush

#[test]
fn settings_outside_their_ranges_are_brought_back() {
    let brush = PaintBrush::new(PaintMode::Paint, 5000.0, -1.0, f64::NAN);
    assert_eq!(brush.size(), PaintBrush::SIZE_RANGE.1);
    assert_eq!(brush.softness(), 0.0);
    assert_eq!(brush.opacity(), PaintBrush::DEFAULT_OPACITY);
}

#[test]
fn the_falloff_is_one_in_the_core_and_zero_at_the_radius() {
    let brush = brush(20.0, 0.5);
    assert_eq!(brush.falloff(0.0), 1.0);
    assert_eq!(
        brush.falloff(5.0),
        1.0,
        "the core reaches to radius * (1 - softness)"
    );
    assert_eq!(brush.falloff(10.0), 0.0);
    assert_eq!(brush.falloff(7.5), 0.5, "the middle of the ramp");
}

// MARK: PaintStroke

#[test]
fn a_dab_paints_a_disc_of_the_brush_size() {
    let result = stroke(brush(20.0, 0.0), &blank(64), &[(32.0, 32.0)]);
    let mask = result.mask();
    assert_eq!(value(mask, 32, 32), 1.0);
    assert_eq!(value(mask, 32 + 8, 32), 1.0, "inside the radius of 10");
    assert_eq!(value(mask, 32 + 11, 32), 0.0, "outside it");
    assert_eq!(value(mask, 32, 32 + 11), 0.0);
    assert_eq!(value(mask, 0, 0), 0.0, "the rest of the mask is untouched");
}

#[test]
fn softness_fades_the_edge() {
    let result = stroke(brush(40.0, 1.0), &blank(64), &[(32.0, 32.0)]);
    let mask = result.mask();
    let (centre, halfway, near) = (
        value(mask, 32, 32),
        value(mask, 42, 32),
        value(mask, 50, 32),
    );
    assert!(centre > 0.99);
    assert!(halfway > 0.4 && halfway < 0.6);
    assert!(near > 0.0 && near < halfway);
    assert_eq!(value(mask, 32 + 21, 32), 0.0);
}

#[test]
fn opacity_caps_the_reach() {
    let brush = PaintBrush::new(PaintMode::Paint, 20.0, 0.0, 0.3);
    let result = stroke(brush, &blank(64), &[(32.0, 32.0)]);
    assert!((value(result.mask(), 32, 32) - 0.3).abs() < 1e-6);
}

#[test]
fn a_stroke_does_not_build_up_where_it_crosses_itself() {
    let brush = PaintBrush::new(PaintMode::Paint, 20.0, 0.0, 0.4);
    let slow_points: Vec<(f64, f64)> = (0..=40)
        .map(|i| (20.0 + f64::from(i) * 0.5, 32.0))
        .collect();
    let slow = stroke(brush, &blank(64), &slow_points);
    let fast = stroke(brush, &blank(64), &[(20.0, 32.0), (40.0, 32.0)]);
    assert!(
        (value(slow.mask(), 30, 32) - 0.4).abs() < 1e-6,
        "0.4 however often the brush passed"
    );
    assert!((value(fast.mask(), 30, 32) - 0.4).abs() < 1e-6);
    let strongest = slow.mask().values().iter().copied().fold(0.0_f32, f32::max);
    assert!(
        strongest <= 0.4 + 1e-6,
        "no pixel is stronger than the opacity"
    );
}

#[test]
fn a_dragged_line_covers_the_whole_path() {
    let result = stroke(brush(6.0, 0.0), &blank(64), &[(10.0, 20.0), (50.0, 20.0)]);
    for x in (10..50).step_by(5) {
        assert_eq!(value(result.mask(), x, 20), 1.0);
    }
    assert_eq!(value(result.mask(), 30, 25), 0.0);
}

#[test]
fn the_eraser_lowers_what_is_painted() {
    let painted = stroke(brush(30.0, 0.0), &blank(64), &[(32.0, 32.0)])
        .mask()
        .clone();
    let eraser = brush(10.0, 0.0).setting_mode(PaintMode::Erase);
    let erased = stroke(eraser, &painted, &[(32.0, 32.0)]);
    assert_eq!(value(erased.mask(), 32, 32), 0.0);
    assert_eq!(
        value(erased.mask(), 32 + 12, 32),
        1.0,
        "outside the eraser the paint stays"
    );
}

#[test]
fn the_eraser_with_opacity_takes_part_of_the_way() {
    let painted = PaintedMask::new(8, 8, 1.0).unwrap();
    let eraser = PaintBrush::new(PaintMode::Erase, 20.0, 0.0, 0.25);
    let erased = stroke(eraser, &painted, &[(4.0, 4.0)]);
    assert!((value(erased.mask(), 4, 4) - 0.75).abs() < 1e-6);
}

#[test]
fn painting_over_partly_painted_pixels_blends_towards_one() {
    let half = PaintedMask::new(8, 8, 0.5).unwrap();
    let brush = PaintBrush::new(PaintMode::Paint, 20.0, 0.0, 0.5);
    let result = stroke(brush, &half, &[(4.0, 4.0)]);
    assert!((value(result.mask(), 4, 4) - 0.75).abs() < 1e-6);
}

#[test]
fn a_stroke_at_the_border_is_clipped_not_crashing() {
    let result = stroke(
        brush(50.0, 0.0),
        &blank(64),
        &[(0.0, 0.0), (-30.0, -30.0), (500.0, 500.0), (f64::NAN, 3.0)],
    );
    assert_eq!(value(result.mask(), 0, 0), 1.0);
    assert_eq!(result.mask().values().len(), 64 * 64);
}

#[test]
fn a_dab_of_size_one_on_a_one_pixel_mask_paints_that_pixel() {
    // The centre of the only pixel is (0.5, 0.5): distance 0 from the dab, inside the radius of 0.5, so the reach is 1.
    let one = PaintedMask::new(1, 1, 0.0).unwrap();
    let finished = stroke(brush(1.0, 0.0), &one, &[(0.5, 0.5)]);
    assert_eq!(finished.mask().values(), &[1.0]);
    assert_eq!(finished.dirty(), Some(MaskRegion::new(0, 0, 1, 1)));
}

#[test]
fn the_dirty_rectangle_holds_every_changed_pixel() {
    let finished = stroke(
        brush(10.0, 0.5),
        &blank(64),
        &[(10.0, 10.0), (50.0, 10.0), (50.0, 50.0)],
    );
    let dirty = finished.dirty().unwrap();
    for y in 0..64 {
        for x in 0..64 {
            if value(finished.mask(), x, y) != 0.0 {
                let (x, y) = (x as i64, y as i64);
                assert!(x >= dirty.x && x < dirty.max_x() && y >= dirty.y && y < dirty.max_y());
            }
        }
    }
}

#[test]
fn the_mask_before_the_stroke_is_kept() {
    let finished = stroke(brush(20.0, 0.0), &blank(64), &[(32.0, 32.0)]);
    assert!(finished.before().is_blank());
    assert!(!finished.mask().is_blank());
}

// MARK: PaintedMask

#[test]
fn values_are_brought_into_range() {
    let mask = PaintedMask::from_values(2, 2, vec![-1.0, 2.0, f32::NAN, 0.5]).unwrap();
    assert_eq!(mask.values(), &[0.0, 1.0, 0.0, 0.5]);
}

#[test]
fn a_mask_needs_a_size_and_its_values() {
    assert!(PaintedMask::new(0, 4, 0.0).is_err());
    assert!(PaintedMask::from_values(2, 2, vec![0.0; 3]).is_err());
}

#[test]
fn equality_is_by_content_and_a_change_needs_a_new_revision() {
    let a = PaintedMask::new(2, 2, 0.5).unwrap();
    let b = PaintedMask::new(2, 2, 0.5).unwrap();
    let changed = a.filled(1.0);
    assert_eq!(a, b, "same values, different revisions");
    assert_ne!(a.revision(), b.revision());
    assert_ne!(a, changed);
    assert_eq!(
        a.revision(),
        a.clone().revision(),
        "a copy keeps the revision"
    );
}

#[test]
fn a_mask_of_the_size_is_resampled_to_itself() {
    let values: Vec<f32> = (0..12).map(|i| i as f32 / 11.0).collect();
    let mask = PaintedMask::from_values(4, 3, values).unwrap();
    assert_eq!(mask.resampled(4, 3).unwrap(), mask);
}

#[test]
fn shrinking_averages_the_covered_pixels() {
    let mask =
        PaintedMask::from_values(4, 2, vec![0.0, 1.0, 1.0, 1.0, 0.0, 1.0, 0.0, 0.0]).unwrap();
    let small = mask.resampled(2, 1).unwrap();
    assert_eq!(small.values(), &[0.5, 0.5]);
}

#[test]
fn enlarging_interpolates_and_keeps_a_constant_mask_constant() {
    let constant = PaintedMask::new(3, 3, 0.6)
        .unwrap()
        .resampled(7, 5)
        .unwrap();
    assert!(constant.values().iter().all(|v| (v - 0.6).abs() < 1e-6));
    let ramp = PaintedMask::from_values(2, 1, vec![0.0, 1.0])
        .unwrap()
        .resampled(4, 1)
        .unwrap();
    assert_eq!(ramp.values(), &[0.0, 0.25, 0.75, 1.0]);
}

#[test]
fn a_single_pixel_enlarged_to_three_stays_that_value() {
    let wide = PaintedMask::from_values(1, 1, vec![0.4])
        .unwrap()
        .resampled(3, 1)
        .unwrap();
    assert_eq!((wide.width(), wide.height()), (3, 1));
    assert_eq!(wide.values(), &[0.4, 0.4, 0.4]);
}

#[test]
fn three_pixels_shrunk_to_one_are_their_average() {
    let one = PaintedMask::from_values(3, 1, vec![0.1, 0.4, 0.7])
        .unwrap()
        .resampled(1, 1)
        .unwrap();
    assert_eq!((one.width(), one.height()), (1, 1));
    assert!((one.values()[0] - 0.4).abs() < 1e-6);
}

#[test]
fn a_non_integer_shrink_averages_every_pixel_the_new_pixel_touches() {
    // 5 -> 2: each new pixel is 2.5 old ones wide. The first spans [0, 2.5) and touches pixels 0, 1, 2; the second spans
    // [2.5, 5) and touches 2, 3, 4, so the middle pixel counts in both.
    let small = PaintedMask::from_values(5, 1, vec![0.0, 0.3, 0.6, 0.9, 0.3])
        .unwrap()
        .resampled(2, 1)
        .unwrap();
    assert_eq!(small.values().len(), 2);
    assert!((small.values()[0] - 0.3).abs() < 1e-6);
    assert!((small.values()[1] - 0.6).abs() < 1e-6);
}

#[test]
fn a_thin_line_survives_shrinking_as_a_faint_line() {
    let line = stroke(brush(1.0, 0.0), &blank(16), &[(0.0, 9.5), (16.0, 9.5)]);
    let small = line.mask().resampled(4, 4).unwrap();
    let strongest = small.values().iter().copied().fold(0.0_f32, f32::max);
    assert!(strongest > 0.2, "averaged, not skipped");
}

#[test]
fn the_image_form_round_trips_and_clamps_overshoot() {
    let mask = PaintedMask::from_values(2, 1, vec![0.25, 0.75]).unwrap();
    let mut image = mask.as_image();
    image.pixels_mut()[1] = 1.3;
    assert_eq!(mask.as_image().channel_count(), 1);
    assert_eq!(PaintedMask::from_image(&image).values(), &[0.25, 1.0]);
}

// MARK: PaintHistory

fn stroked(mask: &PaintedMask, x: f64) -> (PaintedMask, PaintEdit) {
    let stroke = stroke(brush(10.0, 0.0), mask, &[(x, 20.0)]);
    let edit = PaintEdit::new(
        PaintEditKind::Stroke(PaintMode::Paint),
        &stroke.dirty().unwrap(),
        mask,
        stroke.mask(),
    )
    .unwrap();
    (stroke.mask().clone(), edit)
}

#[test]
fn undo_and_redo_walk_through_the_strokes() {
    let start = blank(64);
    let (after_one, first) = stroked(&start, 10.0);
    let (after_two, second) = stroked(&after_one, 40.0);
    let mut history = PaintHistory::new();
    history.record(first);
    history.record(second);
    let mut mask = after_two.clone();

    assert!(history.undo(&mut mask));
    assert_eq!(mask, after_one);
    assert!(history.undo(&mut mask));
    assert_eq!(mask, start);
    assert!(!history.undo(&mut mask), "nothing left");
    assert!(history.redo(&mut mask));
    assert_eq!(mask, after_one);
    assert!(history.redo(&mut mask));
    assert_eq!(mask, after_two);
    assert!(!history.redo(&mut mask));
}

#[test]
fn a_new_edit_ends_the_undone_branch() {
    let start = blank(64);
    let (after_one, first) = stroked(&start, 10.0);
    let (_, other) = stroked(&start, 50.0);
    let mut history = PaintHistory::new();
    history.record(first);
    let mut mask = after_one;
    assert!(history.undo(&mut mask));
    assert!(history.can_redo());

    history.record(other);

    assert!(!history.can_redo());
}

#[test]
fn the_kind_of_the_newest_edit_is_reported() {
    let (_, edit) = stroked(&blank(64), 10.0);
    let mut history = PaintHistory::new();
    history.record(edit);
    assert_eq!(
        history.undo_kind(),
        Some(PaintEditKind::Stroke(PaintMode::Paint))
    );
    assert_eq!(history.redo_kind(), None);
}

#[test]
fn an_edit_that_changes_nothing_is_not_an_edit() {
    let start = blank(8);
    let whole = MaskRegion::new(0, 0, 8, 8);
    assert!(PaintEdit::new(PaintEditKind::Clear, &whole, &start, &start.filled(0.0)).is_none());
}

#[test]
fn the_oldest_edits_are_dropped_over_the_budget_but_the_newest_stays() {
    let start = blank(64);
    let (after_one, first) = stroked(&start, 10.0);
    let (after_two, second) = stroked(&after_one, 40.0);
    let mut history = PaintHistory::with_byte_budget(second.byte_count());
    history.record(first);
    history.record(second);
    let mut mask = after_two;

    assert!(history.undo(&mut mask));
    assert!(!history.undo(&mut mask), "the first one was dropped");
}

#[test]
fn an_edit_that_does_not_fit_the_mask_is_refused() {
    let (_, edit) = stroked(&blank(64), 60.0);
    let mut history = PaintHistory::new();
    history.record(edit);
    let mut small = blank(8);
    assert!(!history.undo(&mut small));
    assert!(small.is_blank());
}
