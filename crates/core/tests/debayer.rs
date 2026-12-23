//! Port of `DebayerTests` (SidereaCoreTests/DebayerTests.swift) and the comparison with the Swift results
//! `core.debayer.<pattern>` of the reference set.

mod common;

use common::image;
use stack_core::{BayerPattern, ImageBuffer, ImageError, ImageMetadata};
use stack_reference::ReferenceSet;

const RGB: [f32; 3] = [0.8, 0.5, 0.2];

fn metadata_of(pattern: BayerPattern) -> ImageMetadata {
    ImageMetadata {
        bayer_pattern: Some(pattern),
        exposure_time: Some(60.0),
        header_cards: [("OBJECT".to_string(), "'M 31'".to_string())].into(),
        ..ImageMetadata::default()
    }
}

/// A mosaic sampled from a flat-colored scene: every pixel holds the value of the one color its cell position selects
/// under `pattern`.
fn make_mosaic(width: usize, height: usize, pattern: BayerPattern, rgb: [f32; 3]) -> ImageBuffer {
    let letters = pattern.as_str().as_bytes();
    let mut pixels = vec![0.0; width * height];
    for y in 0..height {
        for x in 0..width {
            pixels[y * width + x] = match letters[(y % 2) * 2 + x % 2] {
                b'r' => rgb[0],
                b'g' => rgb[1],
                _ => rgb[2],
            };
        }
    }
    image(width, height, 1, &pixels).with_metadata(metadata_of(pattern))
}

fn plane(image: &ImageBuffer, channel: usize) -> &[f32] {
    &image.pixels()[image.channel_range(channel)]
}

fn assert_flat_scene(result: &ImageBuffer) {
    for (channel, expected) in RGB.iter().enumerate() {
        for value in plane(result, channel) {
            assert!((value - expected).abs() < 1e-6);
        }
    }
}

#[test]
fn recovers_the_colors_of_a_flat_scene_and_keeps_metadata() {
    let mosaic = make_mosaic(4, 4, BayerPattern::Rggb, RGB);
    let result = mosaic.debayered(BayerPattern::Rggb).unwrap();
    assert_eq!(
        (result.width(), result.height(), result.channel_count()),
        (4, 4, 3)
    );
    assert_flat_scene(&result);
    assert_eq!(result.metadata.bayer_pattern, None);
    assert_eq!(result.metadata.exposure_time, Some(60.0));
    assert_eq!(result.metadata.header_cards["OBJECT"], "'M 31'");
}

#[test]
fn honors_the_pattern() {
    // The same samples read as BGGR swap red and blue, so the result must not match the scene.
    let mosaic = make_mosaic(4, 4, BayerPattern::Rggb, RGB);
    let result = mosaic.debayered(BayerPattern::Bggr).unwrap();
    assert!((result.pixels()[0] - RGB[0]).abs() > 0.3);
    assert!((plane(&result, 2)[0] - RGB[2]).abs() > 0.3);
}

#[test]
fn recovers_the_scene_for_every_pattern() {
    for pattern in BayerPattern::ALL {
        assert_flat_scene(&make_mosaic(6, 4, pattern, RGB).debayered(pattern).unwrap());
    }
}

#[test]
fn copies_measured_samples_and_averages_the_neighbours_for_the_rest() {
    // 4x4 RGGB, value i^2 at index i (not linear, so a wrong neighbour set changes the mean).
    let pixels: Vec<f32> = (0..16).map(|i| (i * i) as f32).collect();
    let result = image(4, 4, 1, &pixels)
        .debayered(BayerPattern::Rggb)
        .unwrap();
    let (red, green, blue) = (plane(&result, 0), plane(&result, 1), plane(&result, 2));
    assert_eq!(red[2], 4.0); // measured red at (2, 0)
    assert_eq!(blue[5], 25.0); // measured blue at (1, 1)
    assert_eq!(red[5], (0.0 + 4.0 + 64.0 + 100.0) / 4.0); // blue site: the 4 diagonal reds
    assert_eq!(green[5], (1.0 + 16.0 + 36.0 + 81.0) / 4.0); // blue site: the 4 direct green neighbours
    assert_eq!(red[1], (0.0 + 4.0) / 2.0); // green site in a red row: red left and right
    assert_eq!(blue[0], 25.0); // corner: the only blue in reach is (1, 1)
}

#[test]
fn interpolates_edges_and_corners_of_an_odd_sized_mosaic() {
    // 5x3 GBRG (rows: G B G B G / R G R G R / G B G B G), value i^2 at index i = y * 5 + x.
    // Odd width and height leave the last column and row without a partner cell.
    let pixels: Vec<f32> = (0..15).map(|i| (i * i) as f32).collect();
    let result = image(5, 3, 1, &pixels)
        .debayered(BayerPattern::Gbrg)
        .unwrap();
    let check = |channel: usize, x: usize, y: usize, expected: f32, what: &str| {
        let value = result.pixels()[channel * 15 + y * 5 + x];
        assert!((value - expected).abs() < 1e-4, "{what}: {value}");
    };
    // Corners: green is measured, red and blue come from the single sample in reach.
    check(0, 0, 0, 25.0, "red at top-left");
    check(1, 0, 0, 0.0, "green at top-left");
    check(2, 0, 0, 1.0, "blue at top-left");
    check(0, 4, 0, 81.0, "red at top-right");
    check(1, 4, 0, 16.0, "green at top-right");
    check(2, 4, 0, 9.0, "blue at top-right");
    check(0, 0, 2, 25.0, "red at bottom-left");
    check(1, 0, 2, 100.0, "green at bottom-left");
    check(2, 0, 2, 121.0, "blue at bottom-left");
    check(0, 4, 2, 81.0, "red at bottom-right");
    check(1, 4, 2, 196.0, "green at bottom-right");
    check(2, 4, 2, 169.0, "blue at bottom-right");
    // Edges: a shortened 3x3 window.
    check(0, 2, 0, 49.0, "red at top edge");
    check(2, 2, 0, 5.0, "blue at top edge");
    check(1, 0, 1, 136.0 / 3.0, "green at left edge");
    check(2, 0, 1, 61.0, "blue at left edge");
    check(1, 4, 1, 92.0, "green at right edge");
    check(2, 4, 1, 89.0, "blue at right edge");
    check(1, 1, 0, 40.0 / 3.0, "green at top edge");
    check(1, 1, 2, 280.0 / 3.0, "green at bottom edge");
    // Interior pixels, for reference.
    check(0, 1, 1, 37.0, "red at a green site");
    check(2, 1, 1, 61.0, "blue at a green site");
    check(1, 2, 1, 62.0, "green at a red site");
    check(2, 2, 1, 75.0, "blue at a red site");
}

#[test]
fn leaves_a_missing_color_at_zero_in_a_one_pixel_wide_image() {
    // A 1-pixel-wide RGGB mosaic only ever sees column 0 (R, G, R, G): no blue sample is in reach anywhere.
    // A 1-pixel-high one only sees row 0 (R, G, R, G), so blue is missing there too.
    let samples = [0.8, 0.5, 0.6, 0.4];
    let column = image(1, 4, 1, &samples)
        .debayered(BayerPattern::Rggb)
        .unwrap();
    let row = image(4, 1, 1, &samples)
        .debayered(BayerPattern::Rggb)
        .unwrap();
    for result in [column, row] {
        assert_eq!(plane(&result, 2), [0.0; 4]);
        for (actual, expected) in plane(&result, 0).iter().zip([0.8, 0.7, 0.6, 0.6]) {
            assert!((actual - expected).abs() < 1e-6);
        }
        for (actual, expected) in plane(&result, 1).iter().zip([0.5, 0.5, 0.45, 0.4]) {
            assert!((actual - expected).abs() < 1e-6);
        }
    }
}

#[test]
fn keeps_a_nan_sample_local_to_the_neighbours_that_use_it() {
    // 4x4 RGGB with a NaN at the blue site (1, 1).
    let mut mosaic = make_mosaic(4, 4, BayerPattern::Rggb, RGB);
    mosaic.pixels_mut()[4 + 1] = f32::NAN;
    let result = mosaic.debayered(BayerPattern::Rggb).unwrap();
    let blue = plane(&result, 2);
    assert!(blue[4 + 1].is_nan()); // the measured sample itself
    assert!(blue[0].is_nan()); // a neighbour that averages it
    assert_eq!(blue[3 * 4 + 3], RGB[2]); // a blue site out of reach
    assert_eq!(blue[3], RGB[2]); // the blue at (3, 0) comes from (3, 1) alone
}

#[test]
fn refuses_an_image_that_is_not_a_mosaic() {
    let color = ImageBuffer::filled(2, 2, 3, 0.5).unwrap();
    assert_eq!(
        color.debayered(BayerPattern::Rggb),
        Err(ImageError::NeedsMonoImage)
    );
}

#[test]
fn matches_the_swift_result_for_every_pattern() {
    let set = ReferenceSet::small().expect("small reference set");
    for pattern in BayerPattern::ALL {
        let case = set
            .case(&format!("core.debayer.{}", pattern.as_str()))
            .unwrap_or_else(|error| panic!("{error}"));
        let input = case.input(&format!("mosaic-{}", pattern.as_str()));
        let mosaic = ImageBuffer::new(
            input.width,
            input.height,
            input.channels,
            input.data.clone(),
        )
        .unwrap();
        let result = mosaic.debayered(pattern).unwrap();
        let actual = stack_reference::Array::planar(
            result.width(),
            result.height(),
            result.channel_count(),
            result.pixels().to_vec(),
        );
        case.assert_output("result", &actual);
    }
}
