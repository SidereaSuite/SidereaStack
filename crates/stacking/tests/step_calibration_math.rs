//! Swift: `CalibrationMathTests` (in `MasterFrameTests.swift`) and `CosmeticCorrectionTests` (in `CalibrationTests.swift`).

mod step_a_support;

use stack_core::{BayerPattern, FrameType, ImageBuffer, ImageMetadata, median};
use stack_stacking::calibration_math::CalibrationMath;
use step_a_support::{bayer, filled, image, with};

fn rggb() -> ImageMetadata {
    bayer(BayerPattern::Rggb)
}

fn median_of(values: &[f32]) -> f32 {
    let mut values = values.to_vec();
    median(&mut values).expect("values")
}

fn close(value: f32, expected: f32, tolerance: f32, what: &str) {
    assert!(
        (value - expected).abs() < tolerance,
        "{what}: {value} vs {expected}"
    );
}

// MARK: Normalizing

#[test]
fn normalizes_every_bayer_cell_to_its_own_median() {
    // Four CFA positions at clearly different levels, with one outlier pixel in the (0, 0) cell.
    let levels = [[0.2_f32, 0.4], [0.6, 0.8]]; // [y % 2][x % 2]
    let mut pixels: Vec<f32> = (0..16)
        .map(|index| levels[(index / 4) % 2][index % 2])
        .collect();
    pixels[0] = 5.0;
    let frame = with(image(4, 4, 1, pixels), rggb());

    let result = frame.normalized_to_median();

    for cell_y in 0..2 {
        for cell_x in 0..2 {
            let mut cell = Vec::new();
            for y in (cell_y..4).step_by(2) {
                for x in (cell_x..4).step_by(2) {
                    cell.push(result.pixels()[y * 4 + x]);
                }
            }
            assert_eq!(median_of(&cell), 1.0, "cell ({cell_x}, {cell_y})");
        }
    }
    // Without a pattern the whole frame shares one median instead: of the 16 pixels (one of them 5) the sorted middle pair is 0.6 and
    // 0.6, so every pixel is divided by 0.6.
    let mut mono = frame.clone();
    mono.metadata.bayer_pattern = None;
    let normalized = mono.normalized_to_median();
    assert_eq!(median_of(normalized.pixels()), 1.0);
    close(normalized.pixels()[0], 5.0 / 0.6, 1e-4, "outlier");
    close(normalized.pixels()[1], 0.4 / 0.6, 1e-5, "pixel 1");
    close(normalized.pixels()[4], 1.0, 1e-6, "pixel 4");
    close(normalized.pixels()[5], 0.8 / 0.6, 1e-5, "pixel 5");
    // With the pattern the same pixel 1 sits in a cell of its own and becomes 1.
    close(result.pixels()[1], 1.0, 1e-6, "pixel 1 with a pattern");
}

#[test]
fn ignores_nan_when_taking_the_cell_median_and_keeps_it_in_place() {
    // Cell (0, 0) holds 0.2, 0.4, NaN, 0.6: the median of the three real values is 0.4. Other cells are flat at 1.
    let mut pixels = vec![1.0_f32; 16];
    pixels[0] = 0.2;
    pixels[2] = 0.4;
    pixels[8] = f32::NAN;
    pixels[10] = 0.6;
    let frame = with(image(4, 4, 1, pixels), rggb());

    let result = frame.normalized_to_median();

    close(result.pixels()[0], 0.5, 1e-6, "pixel 0");
    close(result.pixels()[2], 1.0, 1e-6, "pixel 2");
    assert!(result.pixels()[8].is_nan());
    close(result.pixels()[10], 1.5, 1e-6, "pixel 10");
    assert_eq!(result.pixels()[1], 1.0);
}

#[test]
fn leaves_cells_with_zero_or_negative_median_unchanged() {
    // Cell (1, 0) has median 0 (values -1, 0, 0, 0.5), cell (0, 1) median -0.25; cells (0, 0) and (1, 1) are normal.
    let mut pixels = vec![2.0_f32; 16];
    for (index, value) in [1, 3, 9, 11].into_iter().zip([-1.0, 0.0, 0.0, 0.5]) {
        pixels[index] = value;
    }
    for (index, value) in [4, 6, 12, 14].into_iter().zip([-0.3, -0.1, -0.5, -0.2]) {
        pixels[index] = value;
    }
    let frame = with(image(4, 4, 1, pixels.clone()), rggb());

    let result = frame.normalized_to_median();

    for index in [1, 3, 9, 11, 4, 6, 12, 14] {
        assert_eq!(result.pixels()[index], pixels[index], "pixel {index}");
    }
    for index in [0, 2, 8, 10, 5, 7, 13, 15] {
        close(result.pixels()[index], 1.0, 1e-6, &format!("pixel {index}"));
    }
}

#[test]
fn normalizes_every_channel_of_an_rgb_image_by_its_own_median() {
    // Three channels with the same ramp 1...16 at levels 0.5, 1 and 2: a shared median would not give the same result in each channel.
    let ramp: Vec<f32> = (1..=16).map(|value| value as f32).collect();
    let pixels: Vec<f32> = [0.5_f32, 1.0, 2.0]
        .iter()
        .flat_map(|level| ramp.iter().map(move |value| value * level))
        .collect();
    let frame = image(4, 4, 3, pixels);

    let result = frame.normalized_to_median();

    for channel in 0..3 {
        for (index, value) in ramp.iter().enumerate() {
            // The median of the ramp is 8.5.
            close(
                result.pixels()[channel * 16 + index],
                value / 8.5,
                1e-5,
                &format!("channel {channel} pixel {index}"),
            );
        }
    }
}

// MARK: Subtracting

#[test]
fn subtracting_scales_the_master_per_pixel_and_keeps_the_metadata_of_the_image() {
    let metadata = ImageMetadata {
        bayer_pattern: Some(BayerPattern::Rggb),
        exposure_time: Some(30.0),
        frame_type: Some(FrameType::Light),
        ..ImageMetadata::default()
    };
    let frame = with(
        image(2, 1, 3, vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0]),
        metadata.clone(),
    );
    let master = with(
        image(2, 1, 3, vec![0.2, 0.4, 0.6, 0.8, 1.0, 1.2]),
        ImageMetadata {
            exposure_time: Some(99.0),
            frame_type: Some(FrameType::Dark),
            ..ImageMetadata::default()
        },
    );

    let result = frame.subtracting_scaled(&master, 0.5).expect("a result");

    let expected = [0.9_f32, 1.8, 2.7, 3.6, 4.5, 5.4];
    assert_eq!(result.channel_count(), 3);
    for (index, (value, want)) in result.pixels().iter().zip(expected).enumerate() {
        close(*value, want, 1e-6, &format!("pixel {index}"));
    }
    assert_eq!(result.metadata, metadata);
    // The default factor is 1.
    let plain = frame.subtracting(&master).expect("a result");
    for (index, (value, want)) in plain
        .pixels()
        .iter()
        .zip([0.8_f32, 1.6, 2.4, 3.2, 4.0, 4.8])
        .enumerate()
    {
        close(*value, want, 1e-6, &format!("pixel {index}"));
    }
}

#[test]
fn subtracting_and_dividing_refuse_images_of_another_size_or_channel_count() {
    let frame = filled(4, 4, 1, 0.5);
    for other in [
        filled(5, 4, 1, 0.5),
        filled(4, 5, 1, 0.5),
        filled(4, 4, 3, 0.5),
    ] {
        assert!(frame.subtracting(&other).is_err());
        assert!(frame.subtracting_scaled(&other, 2.0).is_err());
        assert!(frame.dividing_by_flat(&other).is_err());
    }
}

// MARK: Outlier correction

/// The levels of the CFA positions as [y % 2][x % 2].
const BAYER_LEVELS: [[f32; 2]; 2] = [[0.2, 0.4], [0.6, 0.8]];

/// Quiet frame: `level` plus deterministic noise of about +-0.01.
fn quiet_pixels(
    width: usize,
    height: usize,
    level: impl Fn(usize, usize) -> f32,
    phase: f32,
) -> Vec<f32> {
    (0..width * height)
        .map(|index| {
            let (x, y) = (index % width, index / width);
            level(x, y) + 0.01 * ((x * 7 + y * 13) as f32 + phase).sin()
        })
        .collect()
}

fn bayer_image(pixels: Vec<f32>, width: usize) -> ImageBuffer {
    let height = pixels.len() / width;
    with(image(width, height, 1, pixels), rggb())
}

fn bayer_levels(x: usize, y: usize) -> f32 {
    BAYER_LEVELS[y % 2][x % 2]
}

fn assert_only_changed(result: &ImageBuffer, clean: &[f32], changed: &[usize]) {
    for (index, value) in clean.iter().enumerate() {
        if !changed.contains(&index) {
            assert_eq!(
                result.pixels()[index].to_bits(),
                value.to_bits(),
                "pixel {index}"
            );
        }
    }
}

#[test]
fn replaces_a_hot_pixel_by_its_same_color_neighbours_and_leaves_the_rest_alone() {
    // Each CFA position has its own level plus a little deterministic noise.
    let width = 8;
    let mut pixels: Vec<f32> = (0..width * width)
        .map(|index| {
            let (x, y) = (index % width, index / width);
            BAYER_LEVELS[y % 2][x % 2] + 0.01 * ((x * 7 + y * 13) as f32).sin()
        })
        .collect();
    let clean = pixels.clone();
    let hot = 3 * width + 3; // CFA position (1, 1), level 0.8
    pixels[hot] = 1.0;

    let result = bayer_image(pixels, width).correcting_outliers(5.0);

    close(result.pixels()[hot], 0.8, 0.02, "hot pixel");
    assert_only_changed(&result, &clean, &[hot]);
}

#[test]
fn keeps_the_core_of_a_sharp_star() {
    // A tight star (sigma 0.8 px) on a quiet Bayer frame: its core towers over the same-color pixels two steps away, just like a hot
    // pixel, but its direct neighbours are bright too.
    let width = 16;
    let pixels: Vec<f32> = (0..width * width)
        .map(|index| {
            let (x, y) = ((index % width) as f32, (index / width) as f32);
            let distance_squared = (x - 8.0) * (x - 8.0) + (y - 7.0) * (y - 7.0);
            let star = 0.5 * (-distance_squared / 1.28).exp(); // sigma 0.8 px: 2 sigma^2 = 1.28
            let level = BAYER_LEVELS[index / width % 2][index % width % 2];
            let noise = 0.01 * (x * 7.0 + y * 13.0).sin();
            level + noise + star
        })
        .collect();
    let frame = with(image(width, width, 1, pixels.clone()), rggb());

    let result = frame.correcting_outliers(5.0);

    for (x, y) in [(8, 7), (7, 7), (9, 7), (8, 6), (8, 8)] {
        assert_eq!(
            result.pixels()[y * width + x],
            pixels[y * width + x],
            "({x}, {y})"
        );
    }
}

#[test]
fn replaces_a_cold_pixel_by_its_same_color_neighbours() {
    let mut pixels = quiet_pixels(8, 8, bayer_levels, 0.0);
    let clean = pixels.clone();
    let cold = 4 * 8 + 3; // CFA position (1, 0), level 0.4
    pixels[cold] = 0.0;

    let result = bayer_image(pixels, 8).correcting_outliers(5.0);

    close(result.pixels()[cold], 0.4, 0.02, "cold pixel");
    assert_only_changed(&result, &clean, &[cold]);
}

#[test]
fn corrects_a_hot_pixel_without_a_bayer_pattern_from_its_direct_neighbours() {
    // 3x3: the centre has eight direct neighbours but nothing two steps away, so only step 1 can correct it.
    let mut pixels = quiet_pixels(3, 3, |_, _| 0.3, 0.0);
    let clean = pixels.clone();
    pixels[4] = 1.0;
    let frame = image(3, 3, 1, pixels);

    let result = frame.correcting_outliers(5.0);

    close(result.pixels()[4], 0.3, 0.02, "centre");
    assert_only_changed(&result, &clean, &[4]);
}

#[test]
fn corrects_hot_pixels_in_the_corner_and_at_the_edge() {
    let mut pixels = quiet_pixels(8, 8, bayer_levels, 0.0);
    let clean = pixels.clone();
    let (corner, edge) = (0, 4 * 8); // (0, 0) level 0.2 with 3 neighbours; (0, 4) level 0.2 with 5
    pixels[corner] = 1.0;
    pixels[edge] = 1.0;

    let result = bayer_image(pixels, 8).correcting_outliers(5.0);

    close(result.pixels()[corner], 0.2, 0.02, "corner");
    close(result.pixels()[edge], 0.2, 0.02, "edge");
    assert_only_changed(&result, &clean, &[corner, edge]);
}

#[test]
fn leaves_a_pixel_alone_when_fewer_than_three_neighbours_are_known() {
    let mut pixels = quiet_pixels(8, 8, |_, _| 0.3, 0.0);
    pixels[0] = 1.0;
    pixels[1] = f32::NAN; // the corner is left with a single known neighbour, (1, 1)
    pixels[8] = f32::NAN;
    let frame = image(8, 8, 1, pixels);

    let result = frame.correcting_outliers(5.0);

    assert_eq!(result.pixels()[0], 1.0);
}

#[test]
fn keeps_nan_and_ignores_it_when_judging_its_neighbours() {
    let mut pixels = quiet_pixels(8, 8, |_, _| 0.3, 0.0);
    let clean = pixels.clone();
    let hot = 3 * 8 + 3;
    pixels[hot] = 1.0;
    let gaps = [3 * 8 + 4, 2 * 8 + 2]; // right of and diagonal to the hot pixel
    for gap in gaps {
        pixels[gap] = f32::NAN;
    }
    let frame = image(8, 8, 1, pixels);

    let result = frame.correcting_outliers(5.0);

    for gap in gaps {
        assert!(result.pixels()[gap].is_nan(), "gap {gap}");
    }
    close(result.pixels()[hot], 0.3, 0.02, "hot pixel");
    let mut changed = vec![hot];
    changed.extend(gaps);
    assert_only_changed(&result, &clean, &changed);
}

#[test]
fn leaves_a_constant_image_unchanged_even_with_one_slightly_different_pixel() {
    // Without measurable noise (MAD 0) every small step would count as an outlier, so nothing is touched.
    let constant = filled(8, 8, 1, 0.25);
    assert_eq!(constant.correcting_outliers(5.0), constant);

    let mut with_step = constant.clone();
    with_step.pixels_mut()[3 * 8 + 3] = 0.26;
    assert_eq!(with_step.correcting_outliers(5.0), with_step);
}

#[test]
fn corrects_each_channel_of_a_color_image_on_its_own() {
    let (width, count) = (8, 64);
    let levels = [0.2_f32, 0.5, 0.8];
    let mut pixels = Vec::new();
    for (channel, level) in levels.iter().enumerate() {
        pixels.extend(quiet_pixels(width, width, |_, _| *level, channel as f32));
    }
    let clean = pixels.clone();
    let hot_in_red = 3 * width + 3; // channel 0
    let cold_in_blue = 2 * count + 5 * width + 4; // channel 2
    pixels[hot_in_red] = 1.0;
    pixels[cold_in_blue] = 0.0;
    let frame = image(width, width, 3, pixels);

    let result = frame.correcting_outliers(5.0);

    close(result.pixels()[hot_in_red], 0.2, 0.02, "hot pixel in red");
    close(
        result.pixels()[cold_in_blue],
        0.8,
        0.02,
        "cold pixel in blue",
    );
    assert_only_changed(&result, &clean, &[hot_in_red, cold_in_blue]);
}
