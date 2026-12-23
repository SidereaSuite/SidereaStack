//! Port of `RotateModuleTests` (GeometryModuleTests.swift) and `RotateModuleWCSTests` (GeometryWCSTests.swift).

mod geometry;
mod support;

use geometry::{STALE_CARDS, cards, image_with_wcs, mono, ramp, separation, sky, solved};
use stack_core::wcs::{Matrix, PixelPoint, Wcs};
use stack_core::{
    BayerPattern, FrameType, ImageBuffer, ImageMetadata, ParameterKind, ParameterValue,
    ParameterValues, ProcessingModule, RightAngleTransform, SkyCoordinate,
};
use stack_modules::RotateModule;
use support::{invalid_parameter_id, values_of};

const CW: &str = "rotate-cw";
const CCW: &str = "rotate-ccw";
const R180: &str = "rotate-180";
const FLIP_H: &str = "flip-horizontal";
const FLIP_V: &str = "flip-vertical";

/// Every operation id with its transform, in menu order.
const ALL: [(&str, RightAngleTransform); 5] = [
    (CW, RightAngleTransform::RotateClockwise),
    (R180, RightAngleTransform::Rotate180),
    (CCW, RightAngleTransform::RotateCounterclockwise),
    (FLIP_H, RightAngleTransform::FlipHorizontal),
    (FLIP_V, RightAngleTransform::FlipVertical),
];

fn module() -> RotateModule {
    RotateModule::new()
}

fn apply(operation: &str, image: &ImageBuffer) -> ImageBuffer {
    let values = values_of(&module(), &[], &[("operation", operation)]);
    module().apply(image, &values).unwrap()
}

/// 3x2 mono image:  1 2 3
///                  4 5 6
fn small() -> ImageBuffer {
    mono(3, 2, &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0])
}

fn assert_result(result: &ImageBuffer, width: usize, height: usize, pixels: &[f32]) {
    assert_eq!((result.width(), result.height()), (width, height));
    assert_eq!(result.pixels(), pixels);
}

#[test]
fn declares_the_swift_parameters() {
    let module = module();
    assert_eq!(module.id(), "builtin.rotate");
    assert_eq!(module.name(), "Rotate and Flip");
    assert_eq!(module.icon(), "rotate");
    assert_eq!(module.parameters().len(), 1);
    assert_eq!(module.parameters()[0].id, "operation");
    assert_eq!(
        module.parameters()[0].default_value,
        ParameterValue::Choice(CW.into())
    );
    let ParameterKind::Choice { options } = &module.parameters()[0].kind else {
        panic!("a choice");
    };
    let listed: Vec<(&str, &str)> = options
        .iter()
        .map(|option| (option.id.as_str(), option.label.as_str()))
        .collect();
    assert_eq!(
        listed,
        [
            (CW, "90° clockwise"),
            (R180, "180°"),
            (CCW, "90° counterclockwise"),
            (FLIP_H, "Flip horizontally"),
            (FLIP_V, "Flip vertically"),
        ]
    );
    // Geometry: the result has another size than the input, so no mask.
    assert!(!module.supports_mask());
}

#[test]
fn rotates_ninety_degrees_clockwise_by_default() {
    let defaults = ParameterValues::from_defaults(module().parameters());
    let result = module().apply(&small(), &defaults).unwrap();
    assert_result(&result, 2, 3, &[4.0, 1.0, 5.0, 2.0, 6.0, 3.0]);
}

#[test]
fn rotates_ninety_degrees_counterclockwise() {
    assert_result(&apply(CCW, &small()), 2, 3, &[3.0, 6.0, 2.0, 5.0, 1.0, 4.0]);
}

#[test]
fn rotates_one_hundred_eighty_degrees() {
    assert_result(
        &apply(R180, &small()),
        3,
        2,
        &[6.0, 5.0, 4.0, 3.0, 2.0, 1.0],
    );
}

#[test]
fn flips_horizontally() {
    assert_result(
        &apply(FLIP_H, &small()),
        3,
        2,
        &[3.0, 2.0, 1.0, 6.0, 5.0, 4.0],
    );
}

#[test]
fn flips_vertically() {
    assert_result(
        &apply(FLIP_V, &small()),
        3,
        2,
        &[4.0, 5.0, 6.0, 1.0, 2.0, 3.0],
    );
}

#[test]
fn moves_every_plane_of_an_rgb_image_the_same_way() {
    // Plane c holds 100 * c + the values of `small`.
    let base = small();
    let pixels: Vec<f32> = (0..3)
        .flat_map(|c| base.pixels().iter().map(move |v| v + 100.0 * c as f32))
        .collect();
    let image = ImageBuffer::new(3, 2, 3, pixels).unwrap();
    let result = apply(CW, &image);
    assert_eq!(result.channel_count(), 3);
    assert_result(
        &result,
        2,
        3,
        &[
            4.0, 1.0, 5.0, 2.0, 6.0, 3.0, 104.0, 101.0, 105.0, 102.0, 106.0, 103.0, 204.0, 201.0,
            205.0, 202.0, 206.0, 203.0,
        ],
    );
}

#[test]
fn four_quarter_turns_return_the_original() {
    let mut image = small();
    for _ in 0..4 {
        image = apply(CW, &image);
    }
    assert_eq!(image, small());
    for _ in 0..4 {
        image = apply(CCW, &image);
    }
    assert_eq!(image, small());
}

#[test]
fn flipping_twice_returns_the_original() {
    for operation in [FLIP_H, FLIP_V, R180] {
        assert_eq!(apply(operation, &apply(operation, &small())), small());
    }
}

#[test]
fn keeps_the_metadata_except_for_the_bayer_pattern() {
    let metadata = ImageMetadata {
        exposure_time: Some(30.0),
        frame_type: Some(FrameType::Light),
        filter: Some("L".to_string()),
        header_cards: cards(&[("OBJECT", "'M31'")]),
        ..ImageMetadata::default()
    };
    let image = small().with_metadata(metadata.clone());
    for (operation, _) in ALL {
        assert_eq!(apply(operation, &image).metadata, metadata, "{operation}");
    }
}

#[test]
fn an_unknown_operation_is_an_invalid_parameter() {
    let values = values_of(&module(), &[], &[("operation", "spin")]);
    assert_eq!(
        invalid_parameter_id(module().apply(&small(), &values)),
        "operation"
    );
}

// MARK: Bayer pattern

fn mosaic(pattern: BayerPattern, width: usize, height: usize) -> ImageBuffer {
    ramp(
        width,
        height,
        ImageMetadata {
            bayer_pattern: Some(pattern),
            ..ImageMetadata::default()
        },
    )
}

fn bayer_result(
    operation: &str,
    pattern: BayerPattern,
    width: usize,
    height: usize,
) -> Option<BayerPattern> {
    apply(operation, &mosaic(pattern, width, height))
        .metadata
        .bayer_pattern
}

#[test]
fn turns_the_bayer_pattern_with_an_even_sized_image() {
    // Rows and columns of RGGB: R G / G B. The old bottom-left pixel (G) becomes the new top-left after a clockwise turn.
    let rggb = BayerPattern::Rggb;
    assert_eq!(bayer_result(CW, rggb, 4, 4), Some(BayerPattern::Grbg));
    assert_eq!(bayer_result(CCW, rggb, 4, 4), Some(BayerPattern::Gbrg));
    assert_eq!(bayer_result(R180, rggb, 4, 4), Some(BayerPattern::Bggr));
    assert_eq!(bayer_result(FLIP_H, rggb, 4, 4), Some(BayerPattern::Grbg));
    assert_eq!(bayer_result(FLIP_V, rggb, 4, 4), Some(BayerPattern::Gbrg));
}

#[test]
fn depends_on_the_image_size_when_a_dimension_is_odd() {
    let rggb = BayerPattern::Rggb;
    // 2 wide, 3 high: a clockwise turn puts the old bottom-left pixel (row 2, even) at the origin: red, not green.
    assert_eq!(bayer_result(CW, rggb, 2, 3), Some(BayerPattern::Rggb));
    assert_eq!(bayer_result(CW, rggb, 2, 4), Some(BayerPattern::Grbg));
    // 3 wide, 2 high: the flip keeps the column parity, the mirrored rows are an odd step apart.
    assert_eq!(bayer_result(FLIP_H, rggb, 3, 2), Some(BayerPattern::Rggb));
    assert_eq!(bayer_result(FLIP_V, rggb, 3, 2), Some(BayerPattern::Gbrg));
    assert_eq!(bayer_result(FLIP_V, rggb, 3, 3), Some(BayerPattern::Rggb));
}

#[test]
fn keeps_the_bayer_pattern_of_an_image_with_odd_width_and_height() {
    for (operation, _) in ALL {
        assert_eq!(
            bayer_result(operation, BayerPattern::Rggb, 3, 3),
            Some(BayerPattern::Rggb),
            "{operation}"
        );
    }
}

#[test]
fn leaves_a_missing_bayer_pattern_missing() {
    assert_eq!(apply(CW, &small()).metadata.bayer_pattern, None);
}

#[test]
fn bayer_pattern_always_describes_the_pixels_that_moved() {
    // Paint each pixel with its filter color (0 R, 1 G, 2 B), transform, and read the pattern back off the result.
    fn color(pattern: BayerPattern, x: usize, y: usize) -> f32 {
        match pattern.as_str().as_bytes()[(y % 2) * 2 + (x % 2)] {
            b'r' => 0.0,
            b'g' => 1.0,
            _ => 2.0,
        }
    }
    for pattern in BayerPattern::ALL {
        // One pixel wide or high takes the `& 1` branch for negative source positions.
        for (width, height) in [
            (1, 1),
            (1, 4),
            (4, 1),
            (1, 3),
            (2, 2),
            (3, 2),
            (2, 3),
            (3, 3),
            (4, 6),
            (5, 4),
            (6, 5),
        ] {
            let pixels: Vec<f32> = (0..height)
                .flat_map(|y| (0..width).map(move |x| color(pattern, x, y)))
                .collect();
            let image = mono(width, height, &pixels).with_metadata(ImageMetadata {
                bayer_pattern: Some(pattern),
                ..ImageMetadata::default()
            });
            for (operation, _) in ALL {
                let result = apply(operation, &image);
                let new_pattern = result.metadata.bayer_pattern.expect("a pattern");
                for y in 0..result.height() {
                    for x in 0..result.width() {
                        assert_eq!(
                            result.pixels()[y * result.width() + x],
                            color(new_pattern, x, y),
                            "{pattern:?} {operation} {width}x{height} at ({x}, {y})"
                        );
                    }
                }
            }
        }
    }
}

// MARK: World coordinates

#[test]
fn every_star_keeps_its_sky_position() {
    let source = solved(5, 3);
    for (operation, transform) in ALL {
        let result = apply(operation, &source);
        for y in 0..result.height() {
            for x in 0..result.width() {
                let from =
                    transform.source_pixel(x as i64, y as i64, source.width(), source.height());
                let difference = separation(
                    sky(&result, x as f64, y as f64),
                    sky(&source, from.0 as f64, from.1 as f64),
                );
                assert!(difference < 1e-11, "{operation} {x},{y}: {difference}");
            }
        }
    }
}

#[test]
fn flipping_mirrors_the_picture_and_a_quarter_turn_turns_north() {
    let plain = Wcs {
        crval: SkyCoordinate::new(83.82, -5.39),
        crpix: PixelPoint { x: 2.0, y: 1.0 },
        cd: Matrix {
            m11: -0.0008,
            m12: 0.0,
            m21: 0.0,
            m22: -0.0008,
        },
        sip: None,
    };
    let source = image_with_wcs(5, 3, Some(plain), &[("TELESCOP", "'RC8'")]);
    assert!(apply(FLIP_V, &source).metadata.wcs.unwrap().is_mirrored());
    let turned = apply(CW, &source).metadata.wcs.unwrap();
    assert!(!turned.is_mirrored() && (turned.rotation_degrees() - -90.0).abs() < 1e-9);
    let half = apply(R180, &source).metadata.wcs.unwrap();
    assert!((half.rotation_degrees().abs() - 180.0).abs() < 1e-9);
}

#[test]
fn a_wcs_it_cannot_read_is_dropped_with_its_cards() {
    let source = image_with_wcs(5, 3, None, STALE_CARDS);
    for (operation, _) in ALL {
        let result = apply(operation, &source);
        assert!(result.metadata.wcs.is_none(), "{operation}");
        assert_eq!(
            result.metadata.header_cards,
            cards(&[("TELESCOP", "'RC8'")]),
            "{operation}"
        );
    }
}
