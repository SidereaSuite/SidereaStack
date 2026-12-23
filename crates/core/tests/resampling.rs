//! Port of `ResamplingInterpolationTests` and `ResamplingTests` (SimilarityTransformTests.swift, CoreTests.swift).

use stack_core::{ImageBuffer, Interpolation, SimilarityTransform};

fn counting(width: usize, height: usize) -> ImageBuffer {
    let pixels = (0..width * height).map(|index| index as f32).collect();
    ImageBuffer::new(width, height, 1, pixels).unwrap()
}

fn shift(tx: f64, ty: f64) -> SimilarityTransform {
    SimilarityTransform {
        tx,
        ty,
        ..SimilarityTransform::IDENTITY
    }
}

fn resample(
    image: &ImageBuffer,
    transform: SimilarityTransform,
    interpolation: Interpolation,
) -> ImageBuffer {
    image
        .resampled(transform, interpolation, None, false)
        .unwrap()
}

#[test]
fn bilinear_blends_by_the_position_past_the_pixel() {
    let image = counting(3, 3);
    // Output (x, y) reads at (x + 0.25, y): 75 % of pixel x, 25 % of pixel x + 1.
    let quarter = resample(&image, shift(0.25, 0.0), Interpolation::Bilinear);
    assert_eq!(quarter.pixels()[0], 0.25);
    assert_eq!(quarter.pixels()[3], 3.25);
    // Output (x, y) reads halfway between four pixels: their mean.
    let half = resample(&image, shift(0.5, 0.5), Interpolation::Bilinear);
    assert_eq!(half.pixels()[0], 2.0);
    assert_eq!(half.pixels()[4], 6.0);
    // The last column and row would read beyond the edge.
    assert!(half.pixels()[2].is_nan() && half.pixels()[6].is_nan());
}

#[test]
fn lanczos_keeps_a_constant_image_constant_at_fractional_shifts() {
    let image = ImageBuffer::filled(16, 16, 1, 0.5).unwrap();
    let result = resample(&image, shift(0.3, 0.7), Interpolation::Lanczos3);
    let mut covered = 0;
    for &value in result.pixels() {
        if !value.is_nan() {
            covered += 1;
            assert!((value - 0.5).abs() < 1e-5);
        }
    }
    assert!(covered > 14 * 14);
}

#[test]
fn lanczos_reproduces_a_linear_ramp_at_fractional_shifts() {
    let size = 24;
    let mut image = ImageBuffer::filled(size, size, 1, 0.0).unwrap();
    for y in 0..size {
        for x in 0..size {
            image.pixels_mut()[y * size + x] = 0.02 * x as f32 + 0.01 * y as f32;
        }
    }
    let result = resample(&image, shift(0.4, 0.25), Interpolation::Lanczos3);
    // Away from the edge (where taps reuse the edge pixel) the ramp is reproduced to within a small error.
    let mut worst = 0.0_f32;
    for y in 4..size - 6 {
        for x in 4..size - 6 {
            let expected = 0.02 * (x as f32 + 0.4) + 0.01 * (y as f32 + 0.25);
            worst = worst.max((result.pixels()[y * size + x] - expected).abs());
        }
    }
    assert!(worst < 0.002, "{worst}");
}

#[test]
fn a_nan_pixel_makes_only_outputs_whose_footprint_contains_it_nan() {
    let mut image = ImageBuffer::filled(12, 5, 1, 1.0).unwrap();
    image.pixels_mut()[2 * 12 + 2] = f32::NAN;
    // Bilinear, half a pixel to the right: output x reads pixels x and x + 1 of the same row (the row weights are 1 and
    // 0, and a tap with weight 0 does not count).
    let bilinear = resample(&image, shift(0.5, 0.0), Interpolation::Bilinear);
    for (x, is_nan) in [(0, false), (1, true), (2, true), (3, false)] {
        assert_eq!(bilinear.pixels()[2 * 12 + x].is_nan(), is_nan, "x {x}");
    }
    for x in 1..=2 {
        assert!(!bilinear.pixels()[12 + x].is_nan() && !bilinear.pixels()[3 * 12 + x].is_nan());
    }
    // Lanczos3 reads pixels x - 2 ... x + 3: output 4 still sees the NaN at 2, output 5 does not.
    let lanczos = resample(&image, shift(0.5, 0.0), Interpolation::Lanczos3);
    assert!(lanczos.pixels()[2 * 12 + 4].is_nan());
    assert!((lanczos.pixels()[2 * 12 + 5] - 1.0).abs() < 1e-5);
}

#[test]
fn a_quarter_turn_moves_pixels_to_the_known_positions() {
    let image = counting(4, 4);
    // Output (x, y) reads the source at (3 - y, x): the image turned by a quarter.
    let transform = SimilarityTransform {
        rotation: std::f64::consts::FRAC_PI_2,
        tx: 3.0,
        ..SimilarityTransform::IDENTITY
    };
    let result = resample(&image, transform, Interpolation::Bilinear);
    for y in 0..4 {
        for x in 0..4 {
            assert!((result.pixels()[y * 4 + x] - image.pixels()[x * 4 + (3 - y)]).abs() < 1e-5);
        }
    }
}

#[test]
fn a_scale_of_two_reads_every_second_pixel_and_half_scale_blends() {
    let image = counting(8, 8);
    let doubled = image
        .resampled(
            SimilarityTransform {
                scale: 2.0,
                ..SimilarityTransform::IDENTITY
            },
            Interpolation::Bilinear,
            Some((4, 4)),
            false,
        )
        .unwrap();
    for y in 0..4 {
        for x in 0..4 {
            assert_eq!(
                doubled.pixels()[y * 4 + x],
                image.pixels()[2 * y * 8 + 2 * x]
            );
        }
    }
    let halved = resample(
        &image,
        SimilarityTransform {
            scale: 0.5,
            ..SimilarityTransform::IDENTITY
        },
        Interpolation::Bilinear,
    );
    assert_eq!(halved.pixels()[2 * 8 + 2], image.pixels()[8 + 1]);
    assert_eq!(halved.pixels()[1], 0.5);
    assert_eq!(halved.pixels()[8 + 1], 4.5);
}

#[test]
fn resamples_to_another_output_size() {
    let image = ImageBuffer::new(4, 2, 1, vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]).unwrap();
    let result = image
        .resampled(
            SimilarityTransform {
                scale: 2.0,
                ..SimilarityTransform::IDENTITY
            },
            Interpolation::Bilinear,
            Some((2, 1)),
            false,
        )
        .unwrap();
    assert_eq!((result.width(), result.height()), (2, 1));
    assert_eq!(result.pixels(), [1.0, 3.0]);
}

#[test]
fn clamping_keeps_positions_beyond_the_edge_inside_the_image() {
    let image = ImageBuffer::new(2, 1, 1, vec![0.0, 1.0]).unwrap();
    let transform = shift(-0.5, 0.0);
    assert!(resample(&image, transform, Interpolation::Bilinear).pixels()[0].is_nan());
    let clamped = image
        .resampled(transform, Interpolation::Bilinear, None, true)
        .unwrap();
    assert_eq!(clamped.pixels(), [0.0, 0.5]);
    // Beyond the far edge the position moves back onto the last pixel.
    let beyond = image
        .resampled(shift(0.5, 0.0), Interpolation::Bilinear, None, true)
        .unwrap();
    assert_eq!(beyond.pixels(), [0.5, 1.0]);
}

#[test]
fn an_output_size_of_zero_is_an_error() {
    let image = counting(4, 4);
    assert!(
        image
            .resampled(
                SimilarityTransform::IDENTITY,
                Interpolation::Bilinear,
                Some((0, 4)),
                false
            )
            .is_err()
    );
}

#[test]
fn a_color_image_is_resampled_per_channel_and_chunks_agree_with_a_serial_pass() {
    // A tall image so that the rows are split into several chunks: every row must land in its place.
    let (width, height) = (5, 300);
    let pixels: Vec<f32> = (0..width * height * 3).map(|index| index as f32).collect();
    let image = ImageBuffer::new(width, height, 3, pixels).unwrap();
    let identity = resample(
        &image,
        SimilarityTransform::IDENTITY,
        Interpolation::Lanczos3,
    );
    assert_eq!(identity.pixels(), image.pixels());
    let moved = resample(&image, shift(1.0, 2.0), Interpolation::Bilinear);
    let plane = width * height;
    for channel in 0..3 {
        for y in 0..height - 2 {
            for x in 0..width - 1 {
                assert_eq!(
                    moved.pixels()[channel * plane + y * width + x],
                    image.pixels()[channel * plane + (y + 2) * width + x + 1]
                );
            }
        }
    }
}

/// Lanczos weights (a = 3) of the six taps around `fraction` past the floor pixel, in f64 and normalized.
fn exact_lanczos_weights(fraction: f64) -> [f64; 6] {
    let sinc = |x: f64| {
        if x == 0.0 {
            1.0
        } else {
            let px = std::f64::consts::PI * x;
            px.sin() / px
        }
    };
    let raw: Vec<f64> = (0..6)
        .map(|tap| {
            let d = fraction - (tap as f64 - 2.0);
            sinc(d) * sinc(d / 3.0)
        })
        .collect();
    let sum: f64 = raw.iter().sum();
    std::array::from_fn(|tap| raw[tap] / sum)
}

#[test]
fn lanczos_of_a_rotated_color_image_matches_the_sum_over_the_taps_written_out() {
    // Large enough for pixels with all taps inside (the quick path) and pixels at every border (edge taps reuse the edge).
    let (width, height) = (29, 23);
    let pixels: Vec<f32> = (0..width * height * 3)
        .map(|index| ((index as f64 * 12.9898).sin() * 0.5 + 0.5) as f32)
        .collect();
    let image = ImageBuffer::new(width, height, 3, pixels).unwrap();
    let transform = SimilarityTransform {
        scale: 0.93,
        rotation: 0.4,
        tx: 3.3,
        ty: -1.7,
    };
    let result = resample(&image, transform, Interpolation::Lanczos3);
    let (a, b) = (
        transform.scale * transform.rotation.cos(),
        transform.scale * transform.rotation.sin(),
    );
    let (mut inside, mut outside) = (0, 0);
    for y in 0..height {
        for x in 0..width {
            let position_x = a * x as f64 - b * y as f64 + transform.tx;
            let position_y = b * x as f64 + a * y as f64 + transform.ty;
            let in_image = position_x >= 0.0
                && position_y >= 0.0
                && position_x <= (width - 1) as f64
                && position_y <= (height - 1) as f64;
            for channel in 0..3 {
                let got = result.channel(channel).unwrap()[y * width + x];
                if !in_image {
                    assert!(got.is_nan(), "({x}, {y}) is outside the source");
                    outside += 1;
                    continue;
                }
                let (x0, y0) = (position_x.floor(), position_y.floor());
                let column_weights = exact_lanczos_weights(position_x - x0);
                let row_weights = exact_lanczos_weights(position_y - y0);
                let mut expected = 0.0_f64;
                for (row, row_weight) in row_weights.iter().enumerate() {
                    let source_y =
                        (y0 as i64 + row as i64 - 2).clamp(0, height as i64 - 1) as usize;
                    for (column, column_weight) in column_weights.iter().enumerate() {
                        let source_x =
                            (x0 as i64 + column as i64 - 2).clamp(0, width as i64 - 1) as usize;
                        expected += row_weight
                            * column_weight
                            * f64::from(
                                image.channel(channel).unwrap()[source_y * width + source_x],
                            );
                    }
                }
                assert!(
                    (f64::from(got) - expected).abs() < 2e-6,
                    "({x}, {y}) channel {channel}: {got} against {expected}"
                );
                inside += 1;
            }
        }
    }
    // The test only means something if both kinds of pixels are there.
    assert!(
        inside > 1000 && outside > 100,
        "{inside} inside, {outside} outside"
    );
}
