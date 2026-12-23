//! Port of `CropModuleTests` (GeometryModuleTests.swift), `CropModuleWCSTests` (GeometryWCSTests.swift) and the
//! `CropAspect` test of `CropRectangleTests`.

mod geometry;
mod support;

use geometry::{
    STALE_CARDS, cards, image_with_wcs, mono, ones_with_nan, ramp, separation, sky, solved,
    test_wcs,
};
use stack_core::wcs::PixelPoint;
use stack_core::{
    BayerPattern, ImageBuffer, ImageMetadata, ParameterKind, ParameterScale, ParameterUnit,
    ParameterValue, ParameterValues, ProcessingModule,
};
use stack_modules::{CropAspect, CropModule};
use support::{invalid_parameter_id, invalid_parameter_reason, pixel, values_of};

fn module() -> CropModule {
    CropModule::new()
}

fn values(top: f64, bottom: f64, left: f64, right: f64) -> ParameterValues {
    values_of(
        &module(),
        &[
            ("top", top),
            ("bottom", bottom),
            ("left", left),
            ("right", right),
        ],
        &[],
    )
}

fn defaults() -> ParameterValues {
    ParameterValues::from_defaults(module().parameters())
}

#[test]
fn declares_the_swift_parameters() {
    let module = module();
    assert_eq!(module.id(), "builtin.crop");
    assert_eq!(module.name(), "Crop");
    assert_eq!(module.icon(), "crop");
    let ids: Vec<&str> = module.parameters().iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["aspect", "top", "bottom", "left", "right"]);
    assert!(matches!(
        &module.parameters()[0].kind,
        ParameterKind::Choice { options }
            if options.iter().map(|o| o.id.as_str()).collect::<Vec<_>>() == ["free", "1:1", "2:3", "3:4"]
    ));
    for margin in &module.parameters()[1..] {
        assert_eq!(margin.default_value, ParameterValue::Number(0.0));
        assert_eq!(margin.unit, Some(ParameterUnit::Pixels));
        assert!(matches!(
            margin.kind,
            ParameterKind::Number { min, max, step: Some(step), scale: ParameterScale::Linear }
                if min == 0.0 && max == 10000.0 && step == 1.0
        ));
    }
    // Geometry: the result has another size than the input, so no mask.
    assert!(!module.supports_mask());
}

// MARK: The Format choice

#[test]
fn the_format_choice_names_the_shape_or_none_for_free() {
    let mut parameters = values(0.0, 0.0, 0.0, 0.0);
    assert_eq!(
        CropModule::aspect_of(&parameters),
        None,
        "Free is the default"
    );
    for (id, expected) in [
        ("1:1", CropAspect::SQUARE),
        ("2:3", CropAspect::TWO_BY_THREE),
        ("3:4", CropAspect::THREE_BY_FOUR),
    ] {
        parameters.set("aspect", ParameterValue::Choice(id.into()));
        assert_eq!(CropModule::aspect_of(&parameters), Some(expected), "{id}");
    }
}

#[test]
fn values_saved_before_the_format_existed_mean_free() {
    // An older project has no `aspect` entry at all.
    let mut old = ParameterValues::new();
    old.set("mode", ParameterValue::Choice("manual".into()));
    old.set("top", ParameterValue::Number(10.0));
    assert!(old.get("aspect").is_none());
    assert_eq!(CropModule::aspect_of(&old), None);
}

#[test]
fn an_unknown_format_choice_means_free() {
    let mut parameters = values(0.0, 0.0, 0.0, 0.0);
    parameters.set("aspect", ParameterValue::Choice("16:9".into()));
    assert_eq!(CropModule::aspect_of(&parameters), None);
}

#[test]
fn the_format_does_not_change_what_apply_cuts() {
    let mut parameters = values(1.0, 0.0, 2.0, 1.0);
    parameters.set("aspect", ParameterValue::Choice("1:1".into()));
    let result = module()
        .apply(&ramp(10, 5, ImageMetadata::default()), &parameters)
        .unwrap();
    // The margins alone decide; the format only steers the rectangle on the image.
    assert_eq!((result.width(), result.height()), (7, 4));
}

#[test]
fn an_aspect_knows_its_ratio_in_both_orientations() {
    let two_by_three = CropAspect::new(3, 2).unwrap();
    assert_eq!(two_by_three.ratio(false), 1.5);
    assert!((two_by_three.ratio(true) - 2.0 / 3.0).abs() < 1e-12);
    assert_eq!(CropAspect::new(0, 2), None);
    assert_eq!(CropAspect::new(2, 3), None, "the long side comes first");
    assert_eq!(CropAspect::SQUARE.ratio(true), 1.0);
}

// MARK: Cutting

#[test]
fn defaults_leave_the_image_unchanged() {
    let image = ramp(4, 3, ImageMetadata::default());
    assert_eq!(module().apply(&image, &defaults()).unwrap(), image);
}

#[test]
fn removes_the_margins_from_every_side() {
    let result = module()
        .apply(
            &ramp(6, 5, ImageMetadata::default()),
            &values(1.0, 2.0, 2.0, 1.0),
        )
        .unwrap();
    assert_eq!((result.width(), result.height()), (3, 2));
    assert_eq!(result.pixels(), [12.0, 13.0, 14.0, 22.0, 23.0, 24.0]);
}

#[test]
fn crops_every_plane_of_an_rgb_image() {
    // 3x2 RGB, plane c holds 100 * c + y * 10 + x.
    let image = ImageBuffer::new(
        3,
        2,
        3,
        vec![
            0.0, 1.0, 2.0, 10.0, 11.0, 12.0, 100.0, 101.0, 102.0, 110.0, 111.0, 112.0, 200.0,
            201.0, 202.0, 210.0, 211.0, 212.0,
        ],
    )
    .unwrap();
    let result = module().apply(&image, &values(1.0, 0.0, 1.0, 0.0)).unwrap();
    assert_eq!(result.channel_count(), 3);
    assert_eq!(result.pixels(), [11.0, 12.0, 111.0, 112.0, 211.0, 212.0]);
}

fn mosaic(pattern: BayerPattern) -> ImageBuffer {
    ramp(
        6,
        6,
        ImageMetadata {
            bayer_pattern: Some(pattern),
            ..ImageMetadata::default()
        },
    )
}

#[test]
fn shifts_the_bayer_pattern_by_an_odd_left_offset() {
    let result = module()
        .apply(&mosaic(BayerPattern::Rggb), &values(0.0, 0.0, 1.0, 0.0))
        .unwrap();
    assert_eq!(result.metadata.bayer_pattern, Some(BayerPattern::Grbg));
}

#[test]
fn shifts_the_bayer_pattern_by_an_odd_top_offset() {
    let result = module()
        .apply(&mosaic(BayerPattern::Rggb), &values(1.0, 0.0, 0.0, 0.0))
        .unwrap();
    assert_eq!(result.metadata.bayer_pattern, Some(BayerPattern::Gbrg));
}

#[test]
fn shifts_the_bayer_pattern_by_both_offsets() {
    let result = module()
        .apply(&mosaic(BayerPattern::Rggb), &values(1.0, 0.0, 1.0, 0.0))
        .unwrap();
    assert_eq!(result.metadata.bayer_pattern, Some(BayerPattern::Bggr));
}

#[test]
fn keeps_the_bayer_pattern_for_even_offsets_and_right_bottom_margins() {
    let image = ramp(
        8,
        8,
        ImageMetadata {
            bayer_pattern: Some(BayerPattern::Rggb),
            ..ImageMetadata::default()
        },
    );
    let result = module().apply(&image, &values(2.0, 1.0, 4.0, 3.0)).unwrap();
    assert_eq!(result.metadata.bayer_pattern, Some(BayerPattern::Rggb));
}

#[test]
fn rejects_margins_that_leave_no_width_or_height() {
    let image = ramp(4, 4, ImageMetadata::default());
    let width = module().apply(&image, &values(0.0, 0.0, 2.0, 2.0));
    assert_eq!(invalid_parameter_id(width), "left");
    let height = module().apply(&image, &values(3.0, 5.0, 0.0, 0.0));
    assert_eq!(invalid_parameter_id(height), "top");
    let reason = module().apply(&image, &values(0.0, 0.0, 2.0, 2.0));
    assert_eq!(
        invalid_parameter_reason(reason),
        "The left and right margins leave no image width."
    );
    // An absurd margin reads as "no room", not as an overflow.
    let huge = module().apply(&image, &values(0.0, 0.0, 1e300, 1e300));
    assert_eq!(invalid_parameter_id(huge), "left");
}

#[test]
fn the_automatic_mode_is_gone_so_old_values_crop_by_the_margins_only() {
    // Values saved while Crop still had a mode: a NaN border is not cut away any more, only the margins count.
    let nan: Vec<(usize, usize)> = (0..5).map(|y| (0, y)).collect();
    let mut parameters = values(1.0, 0.0, 0.0, 0.0);
    parameters.set("mode", ParameterValue::Choice("automatic".into()));
    let result = module()
        .apply(&ones_with_nan(6, 5, &nan), &parameters)
        .unwrap();
    assert_eq!((result.width(), result.height()), (6, 4));
    assert!(module().parameters().iter().all(|p| p.id != "mode"));
}

#[test]
fn rejects_negative_margins() {
    for margin in ["top", "bottom", "left", "right"] {
        let mut parameters = values(0.0, 0.0, 0.0, 0.0);
        parameters.set(margin, ParameterValue::Number(-1.0));
        let result = module().apply(&ramp(4, 3, ImageMetadata::default()), &parameters);
        assert_eq!(invalid_parameter_id(result), margin);
    }
}

#[test]
fn rounds_the_margins_to_whole_pixels() {
    let result = module()
        .apply(
            &mono(4, 1, &[0.0, 1.0, 2.0, 3.0]),
            &values(0.0, 0.0, 1.4, 0.6),
        )
        .unwrap();
    assert_eq!(result.pixels(), [1.0, 2.0]);
    assert_eq!(pixel(&result, 0), [1.0]);
}

// MARK: World coordinates

#[test]
fn the_cropped_image_shows_the_same_sky_under_its_shifted_pixels() {
    let source = solved(9, 7);
    let result = module()
        .apply(&source, &values(2.0, 1.0, 3.0, 0.0))
        .unwrap();
    assert_eq!((result.width(), result.height()), (6, 4));
    for (x, y) in [(0.0, 0.0), (5.0, 3.0), (2.0, 1.0)] {
        assert!(
            separation(sky(&result, x, y), sky(&source, x + 3.0, y + 2.0)) < 1e-11,
            "({x}, {y})"
        );
    }
    let wcs = result.metadata.wcs.as_ref().unwrap();
    assert_eq!(wcs.crpix, PixelPoint { x: 0.5, y: 0.25 });
    assert_eq!(wcs.pixel_scale(), test_wcs().pixel_scale());
}

#[test]
fn a_wcs_it_cannot_read_is_dropped_with_its_cards() {
    let source = image_with_wcs(9, 7, None, STALE_CARDS);
    let result = module()
        .apply(&source, &values(1.0, 0.0, 1.0, 0.0))
        .unwrap();
    assert!(result.metadata.wcs.is_none());
    assert_eq!(
        result.metadata.header_cards,
        cards(&[("TELESCOP", "'RC8'")])
    );
}

#[test]
fn no_margins_keep_the_wcs_as_it_was() {
    let source = solved(9, 7);
    let result = module().apply(&source, &defaults()).unwrap();
    assert_eq!(result.metadata.wcs, Some(test_wcs()));
}
