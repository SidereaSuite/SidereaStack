//! Port of Swift's `MosaicBlendTests` (SIDEREA-156, SIDEREA-255): the weights of a tile and the running weighted mean of a mosaic.

use stack_core::ImageBuffer;
use stack_stacking::mosaic::background::{BackgroundModel, Plane};
use stack_stacking::mosaic::blend::MosaicBlend;
use stack_stacking::mosaic::grid::PixelRect;

/// Small deterministic generator (Swift: `FieldRandom`).
struct FieldRandom(u64);

impl FieldRandom {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn uniform(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * ((self.next_u64() >> 11) as f64 / (1u64 << 53) as f64)
    }

    fn gaussian(&mut self) -> f64 {
        let u1 = self.uniform(f64::MIN_POSITIVE, 1.0);
        let u2 = self.uniform(0.0, 1.0);
        (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
    }
}

fn model(
    scale: f64,
    noise: f64,
    plane: Plane,
    width: usize,
    height: usize,
    channels: usize,
) -> BackgroundModel {
    BackgroundModel::new(scale, vec![plane; channels], noise, width, height)
}

fn flat(width: usize, height: usize) -> BackgroundModel {
    model(1.0, 1.0, Plane::default(), width, height, 1)
}

fn filled(width: usize, height: usize, channels: usize, value: f32) -> ImageBuffer {
    ImageBuffer::filled(width, height, channels, value).expect("an image")
}

fn rect(x: i64, y: i64, width: i64, height: i64) -> PixelRect {
    PixelRect {
        x,
        y,
        width,
        height,
    }
}

#[test]
fn the_feather_is_six_percent_of_the_shorter_side() {
    assert!((MosaicBlend::feather_width(6000, 4000) - 240.0).abs() < 1e-3);
    assert!((MosaicBlend::feather_width(100, 400) - 6.0).abs() < 1e-4);
}

#[test]
fn a_noisier_tile_weighs_less_by_the_square_of_its_noise() {
    let coverage = vec![1.0f32; 40 * 40];
    let quiet = MosaicBlend::weights(&coverage, 40, 40, 5.0, 1.0).expect("weights");
    let noisy = MosaicBlend::weights(&coverage, 40, 40, 5.0, 2.0).expect("weights");
    let center = 20 * 40 + 20;
    assert_eq!(quiet[center], 1.0);
    assert!((quiet[center] / noisy[center] - 4.0).abs() < 1e-5);
}

#[test]
fn a_tile_without_noise_still_gets_finite_weights() {
    // A flat tile measures no noise at all; 1 / 0 would be infinite, and infinity times the 0 of the feather's edge is NaN.
    let coverage = vec![1.0f32; 40 * 40];
    for noise in [0.0, 1e-30, -1.0] {
        let weights = MosaicBlend::weights(&coverage, 40, 40, 5.0, noise).expect("weights");
        assert!(
            weights
                .iter()
                .all(|weight| weight.is_finite() && *weight >= 0.0),
            "noise {noise}"
        );
        assert!(weights[20 * 40 + 20] > 0.0, "noise {noise}");
    }
}

#[test]
fn a_half_covered_pixel_weighs_half() {
    let mut coverage = vec![1.0f32; 60 * 60];
    for y in 0..60 {
        for x in 30..60 {
            coverage[y * 60 + x] = 0.5;
        }
    }
    let weights = MosaicBlend::weights(&coverage, 60, 60, 5.0, 1.0).expect("weights");
    // Both pixels are further than the feather from the nearest edge of the data.
    assert!((weights[30 * 60 + 40] / weights[30 * 60 + 20] - 0.5).abs() < 1e-6);
}

#[test]
fn the_weight_fades_smoothly_towards_the_edge_of_the_data() {
    let width = 100;
    let mut coverage = vec![1.0f32; width * 41];
    for y in 0..41 {
        for x in 0..10 {
            coverage[y * width + x] = f32::NAN; // no data in the first ten columns
        }
    }
    let weights = MosaicBlend::weights(&coverage, width, 41, 20.0, 1.0).expect("weights");
    let row = &weights[20 * width..21 * width];
    assert!(row[0..10].iter().all(|&weight| weight == 0.0));
    assert!(row[10] > 0.0 && row[10] < 0.01);
    assert!(row[10..30].windows(2).all(|pair| pair[0] < pair[1]));
    assert!(row[29..80].iter().all(|&weight| weight == 1.0));
    // Never a step: neighbours differ by far less than the whole range.
    assert!(row.windows(2).all(|pair| (pair[1] - pair[0]).abs() < 0.1));
}

#[test]
fn a_pixel_without_data_adds_nothing_and_stays_zero() {
    let mut sum = filled(4, 2, 1, 0.0);
    let mut weight_sum = vec![0.0f32; 8];
    let mut band = filled(4, 2, 1, 0.5);
    band.pixels_mut()[1] = f32::NAN;
    let weights = [1.0f32, 1.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0];
    MosaicBlend::accumulate(
        &band,
        &weights,
        &flat(4, 2),
        rect(0, 0, 4, 2),
        0..2,
        &mut sum,
        &mut weight_sum,
    );
    assert_eq!(sum.pixels(), [0.5, 0.0, 0.0, 0.5, 0.5, 0.5, 0.5, 0.5]);
    assert_eq!(weight_sum, [1.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0]);
}

#[test]
fn a_pixel_only_one_tile_covers_keeps_that_tiles_value_exactly() {
    let mut random = FieldRandom(4);
    let mut band = filled(16, 8, 3, 0.0);
    for value in band.pixels_mut() {
        *value = random.gaussian() as f32;
    }
    let mut sum = filled(16, 8, 3, 0.0);
    let mut weight_sum = vec![0.0f32; 16 * 8];
    // An odd weight, so that a division of a weighted sum would not give the value back.
    MosaicBlend::accumulate(
        &band,
        &vec![0.37f32; 16 * 8],
        &model(1.0, 1.0, Plane::default(), 16, 8, 3),
        rect(0, 0, 16, 8),
        0..8,
        &mut sum,
        &mut weight_sum,
    );
    assert_eq!(sum.pixels(), band.pixels());
}

#[test]
fn the_value_is_scaled_and_leveled_before_it_is_added() {
    let band = filled(4, 2, 1, 2.0);
    let mut sum = filled(4, 2, 1, 0.0);
    let mut weight_sum = vec![0.0f32; 8];
    let leveled = model(
        0.5,
        1.0,
        Plane {
            offset: 0.1,
            slope_u: 0.2,
            slope_v: -0.4,
        },
        4,
        2,
        1,
    );
    MosaicBlend::accumulate(
        &band,
        &[1.0f32; 8],
        &leveled,
        rect(0, 0, 4, 2),
        0..2,
        &mut sum,
        &mut weight_sum,
    );
    for y in 0..2 {
        for x in 0..4 {
            let expected = 0.5 * 2.0 + 0.1 + 0.2 * leveled.u(x) - 0.4 * leveled.v(y);
            assert!((sum.pixels()[(y * 4 + x) as usize] as f64 - expected).abs() < 1e-6);
        }
    }
}

#[test]
fn tiles_are_averaged_by_their_weights() {
    // Two tiles on the same pixels: values 1 and 3, weights 3 and 1 -> 1.5.
    let mut sum = filled(2, 1, 1, 0.0);
    let mut weight_sum = vec![0.0f32; 2];
    for (value, weight) in [(1.0f32, 3.0f32), (3.0, 1.0)] {
        MosaicBlend::accumulate(
            &filled(2, 1, 1, value),
            &[weight, weight],
            &flat(2, 1),
            rect(0, 0, 2, 1),
            0..1,
            &mut sum,
            &mut weight_sum,
        );
    }
    assert!(sum.pixels().iter().all(|value| (value - 1.5).abs() < 1e-6));
    assert_eq!(weight_sum, [4.0, 4.0]);
}

#[test]
fn a_seam_between_tiles_at_different_levels_fades_instead_of_jumping() {
    // Two tiles overlap by 40 columns; the right one sits 0.1 higher (no correction applied). A hard seam would jump by 0.1.
    let (width, height) = (100usize, 40usize);
    let mut sum = filled(width, height, 1, 0.0);
    let mut weight_sum = vec![0.0f32; width * height];
    for (box_, value) in [
        (rect(0, 0, 70, height as i64), 0.5f32),
        (rect(30, 0, 70, height as i64), 0.6),
    ] {
        let (box_width, box_height) = (box_.width as usize, box_.height as usize);
        let weights = MosaicBlend::weights(
            &vec![1.0f32; box_width * box_height],
            box_width,
            box_height,
            35.0,
            1.0,
        )
        .expect("weights");
        MosaicBlend::accumulate(
            &filled(box_width, box_height, 1, value),
            &weights,
            &flat(width, height),
            box_,
            0..height,
            &mut sum,
            &mut weight_sum,
        );
    }
    let row = &sum.pixels()[20 * width..21 * width];
    assert!(row[0] == 0.5 && (row[99] - 0.6).abs() < 1e-6);
    let largest_step = row
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .fold(0.0f32, f32::max);
    assert!(
        largest_step < 0.01,
        "largest step between neighbours {largest_step}"
    );
    assert!(row.windows(2).all(|pair| pair[1] >= pair[0] - 1e-6));
}

#[test]
fn a_band_of_few_rows_gives_the_same_image_as_one_big_band() {
    let (width, height) = (30usize, 20usize);
    let mut random = FieldRandom(8);
    let boxes = [rect(0, 2, 20, 15), rect(10, 0, 20, 20)];
    let tiles: Vec<(ImageBuffer, Vec<f32>)> = boxes
        .iter()
        .map(|box_| {
            let (box_width, box_height) = (box_.width as usize, box_.height as usize);
            let mut image = filled(box_width, box_height, 1, 0.0);
            for value in image.pixels_mut() {
                *value = random.gaussian() as f32;
            }
            let weights = MosaicBlend::weights(
                &vec![1.0f32; box_width * box_height],
                box_width,
                box_height,
                6.0,
                1.0,
            )
            .expect("weights");
            (image, weights)
        })
        .collect();
    let blend = |band_rows: usize| -> Vec<f32> {
        let mut sum = filled(width, height, 1, 0.0);
        let mut start = 0;
        while start < height {
            let rows = start..(start + band_rows).min(height);
            let mut weight_sum = vec![0.0f32; width * rows.len()];
            for (box_, tile) in boxes.iter().zip(&tiles) {
                let first = (rows.start as i64).max(box_.y);
                let last = (rows.end as i64).min(box_.y + box_.height);
                if first >= last {
                    continue;
                }
                let (from, to) = ((first - box_.y) as usize, (last - box_.y) as usize);
                let box_width = box_.width as usize;
                let mut band = filled(box_width, to - from, 1, 0.0);
                band.pixels_mut()
                    .copy_from_slice(&tile.0.pixels()[from * box_width..to * box_width]);
                let weights = &tile.1[from * box_width..to * box_width];
                MosaicBlend::accumulate(
                    &band,
                    weights,
                    &flat(width, height),
                    *box_,
                    rows.clone(),
                    &mut sum,
                    &mut weight_sum,
                );
            }
            start += band_rows;
        }
        sum.pixels().to_vec()
    };
    assert_eq!(blend(3), blend(20));
    assert_eq!(blend(1), blend(20));
}

#[test]
fn a_band_large_enough_for_several_threads_gives_the_weighted_mean_of_every_pixel() {
    // 400 x 200 pixels per tile is more than the 65536 a band needs before its rows go to several threads.
    let (width, height) = (600usize, 200usize);
    let mut random = FieldRandom(15);
    let boxes = [rect(0, 0, 400, 200), rect(200, 0, 400, 200)];
    let tiles: Vec<(ImageBuffer, Vec<f32>)> = boxes
        .iter()
        .map(|box_| {
            let mut image = filled(box_.width as usize, box_.height as usize, 1, 0.0);
            for value in image.pixels_mut() {
                *value = random.gaussian() as f32;
            }
            let weights = (0..image.pixels().len())
                .map(|_| random.uniform(0.1, 1.0) as f32)
                .collect();
            (image, weights)
        })
        .collect();
    let mut sum = filled(width, height, 1, 0.0);
    let mut weight_sum = vec![0.0f32; width * height];
    for (box_, (image, weights)) in boxes.iter().zip(&tiles) {
        MosaicBlend::accumulate(
            image,
            weights,
            &flat(width, height),
            *box_,
            0..height,
            &mut sum,
            &mut weight_sum,
        );
    }
    for y in 0..height {
        for x in 0..width {
            let (mut total, mut weighted) = (0.0f64, 0.0f64);
            for (box_, (image, weights)) in boxes.iter().zip(&tiles) {
                if (x as i64) < box_.x || (x as i64) >= box_.x + box_.width {
                    continue;
                }
                let index = y * box_.width as usize + (x - box_.x as usize);
                total += weights[index] as f64;
                weighted += weights[index] as f64 * image.pixels()[index] as f64;
            }
            assert!(
                (sum.pixels()[y * width + x] as f64 - weighted / total).abs() < 1e-4,
                "pixel {x}, {y}"
            );
            assert!((weight_sum[y * width + x] as f64 - total).abs() < 1e-4);
        }
    }
}
