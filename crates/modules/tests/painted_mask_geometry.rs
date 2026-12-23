//! Port of `PaintedMaskGeometryTests` (PaintedMaskGeometryTests.swift): a painted mask follows the geometry steps.

mod support;

use stack_core::{ImageBuffer, PaintedMask, ParameterValues, ProcessingModule};
use stack_modules::{CropModule, InvertModule, ResampleModule, RotateModule};
use support::values_of;

/// A 10 x 6 image and a mask that is 1 on the 2 x 2 block at (6, 2) and 0 elsewhere.
fn image() -> ImageBuffer {
    ImageBuffer::filled(10, 6, 1, 0.5).unwrap()
}

fn mask() -> PaintedMask {
    let mut values = vec![0.0_f32; 60];
    for y in 2..4 {
        for x in 6..8 {
            values[y * 10 + x] = 1.0;
        }
    }
    PaintedMask::from_values(10, 6, values).unwrap()
}

fn value(mask: &PaintedMask, x: usize, y: usize) -> f32 {
    mask.values()[y * mask.width() + x]
}

fn crop_values(top: f64, bottom: f64, left: f64, right: f64) -> ParameterValues {
    values_of(
        &CropModule::new(),
        &[
            ("top", top),
            ("bottom", bottom),
            ("left", left),
            ("right", right),
        ],
        &[],
    )
}

#[test]
fn a_crop_cuts_the_mask_by_the_same_margins() {
    let result = CropModule::new()
        .carrying(&mask(), &image(), &crop_values(1.0, 0.0, 4.0, 1.0))
        .unwrap();
    assert_eq!((result.width(), result.height()), (5, 5));
    assert!(
        value(&result, 2, 1) == 1.0 && value(&result, 3, 2) == 1.0,
        "the block moved by (-4, -1)"
    );
    assert_eq!(value(&result, 0, 0), 0.0);
}

#[test]
fn a_rotation_moves_the_mask_with_the_picture() {
    let values = values_of(&RotateModule::new(), &[], &[("operation", "rotate-cw")]);
    let result = RotateModule::new()
        .carrying(&mask(), &image(), &values)
        .unwrap();
    assert_eq!((result.width(), result.height()), (6, 10));
    // Clockwise: source (x, y) lands at (height - 1 - y, x).
    assert!(value(&result, 5 - 2, 6) == 1.0 && value(&result, 5 - 3, 7) == 1.0);
    assert_eq!(result.values().iter().sum::<f32>(), 4.0);
}

#[test]
fn a_flip_mirrors_the_mask() {
    let values = values_of(
        &RotateModule::new(),
        &[],
        &[("operation", "flip-horizontal")],
    );
    let result = RotateModule::new()
        .carrying(&mask(), &image(), &values)
        .unwrap();
    assert!(value(&result, 9 - 6, 2) == 1.0 && value(&result, 9 - 7, 3) == 1.0);
}

#[test]
fn binning_averages_the_mask() {
    let values = values_of(&ResampleModule::new(), &[], &[("method", "bin2")]);
    let result = ResampleModule::new()
        .carrying(&mask(), &image(), &values)
        .unwrap();
    assert_eq!((result.width(), result.height()), (5, 3));
    assert_eq!(value(&result, 3, 1), 1.0, "the block fills exactly one bin");
    assert_eq!(value(&result, 0, 0), 0.0);
}

#[test]
fn scaling_resamples_the_mask_and_keeps_it_in_range() {
    let values = values_of(
        &ResampleModule::new(),
        &[("factor", 2.0)],
        &[("method", "scale"), ("interpolation", "lanczos3")],
    );
    let result = ResampleModule::new()
        .carrying(&mask(), &image(), &values)
        .unwrap();
    assert_eq!((result.width(), result.height()), (20, 12));
    assert!(value(&result, 13, 5) > 0.9, "inside the doubled block");
    assert!(value(&result, 1, 1) < 0.01);
    assert!(
        result.values().iter().all(|&v| (0.0..=1.0).contains(&v)),
        "Lanczos overshoot is clamped"
    );
}

#[test]
fn a_mask_that_does_not_fit_the_image_is_fitted_first() {
    let small = PaintedMask::new(5, 3, 1.0).unwrap();
    let values = values_of(&RotateModule::new(), &[], &[("operation", "rotate-cw")]);
    let result = RotateModule::new()
        .carrying(&small, &image(), &values)
        .unwrap();
    assert_eq!(
        (result.width(), result.height()),
        (6, 10),
        "the rotated image's size"
    );
    assert!(result.values().iter().all(|&v| v == 1.0));
}

#[test]
fn a_step_that_is_not_geometry_leaves_the_mask_alone() {
    let values = ParameterValues::from_defaults(InvertModule::new().parameters());
    let result = InvertModule::new()
        .carrying(&mask(), &image(), &values)
        .unwrap();
    assert_eq!(result, mask());
}
