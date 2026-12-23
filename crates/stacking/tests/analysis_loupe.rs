//! Swift: `LoupeTests` (`LoupeRegionTests`, `LoupeCropTests`, `ImageBufferCroppingTests`, `LoupeStarContrastTests`,
//! `LoupeStarsCropTests`) and `LoupeMoveTests` (SIDEREA-254). Which pixels of a full-resolution frame a click magnifies, how the crop is
//! made and how the star view is stretched.

use stack_core::{BayerPattern, ImageBuffer, ImageMetadata, median};
use stack_stacking::{CalibrationMath, Loupe, LoupeRegion};

fn mosaic_image(
    width: usize,
    height: usize,
    pattern: BayerPattern,
    color: impl Fn(usize, usize) -> [f32; 3],
) -> ImageBuffer {
    let letters: Vec<char> = pattern.as_str().chars().collect();
    let mut pixels = vec![0.0f32; width * height];
    for y in 0..height {
        for x in 0..width {
            let channel = match letters[(y % 2) * 2 + x % 2] {
                'r' => 0,
                'g' => 1,
                _ => 2,
            };
            pixels[y * width + x] = color(x, y)[channel];
        }
    }
    ImageBuffer::new(width, height, 1, pixels)
        .expect("a mosaic")
        .with_metadata(ImageMetadata {
            bayer_pattern: Some(pattern),
            ..ImageMetadata::default()
        })
}

/// A scene with a grey sky and a red star, sampled through a color filter array.
fn mosaic_scene(
    width: usize,
    height: usize,
    pattern: BayerPattern,
    star: (usize, usize),
) -> ImageBuffer {
    mosaic_image(width, height, pattern, |x, y| {
        if x.abs_diff(star.0) <= 1 && y.abs_diff(star.1) <= 1 {
            [0.9, 0.05, 0.05]
        } else {
            [0.1, 0.1, 0.1]
        }
    })
}

/// A scene in which every colour has its own sky level and gradient and coloured dots sit all over it, also in the last rows and
/// columns, so a crop border and a frame edge always cut through structure of another colour than its surroundings.
fn structured_mosaic(width: usize, height: usize, pattern: BayerPattern) -> ImageBuffer {
    mosaic_image(width, height, pattern, |x, y| {
        let is_dot = (x % 6 < 2 && y % 6 < 2) || x + 2 >= width || y + 2 >= height;
        if is_dot {
            let dots = [[0.9, 0.05, 0.05], [0.05, 0.8, 0.1], [0.1, 0.1, 0.95]];
            return dots[(x / 6 + y / 6) % 3];
        }
        [
            0.10 + 0.004 * x as f32,
            0.35 - 0.003 * y as f32,
            0.50 + 0.001 * (x + y) as f32,
        ]
    })
}

const PANEL: usize = 224;

fn region(width: usize, height: usize, x: f64, y: f64, zoom: usize) -> LoupeRegion {
    Loupe::region(width, height, x, y, zoom, PANEL)
}

fn spot(x: usize, y: usize, width: usize, height: usize) -> LoupeRegion {
    LoupeRegion {
        x,
        y,
        width,
        height,
    }
}

// MARK: - LoupeRegionTests

#[test]
fn the_zoom_levels_are_two_four_and_eight_times_with_four_as_the_default() {
    assert_eq!(Loupe::ZOOM_LEVELS, [2, 4, 8]);
    assert_eq!(Loupe::DEFAULT_ZOOM, 4);
}

#[test]
fn the_region_is_the_panel_size_divided_by_the_zoom() {
    assert_eq!(region(4000, 3000, 0.5, 0.5, 2).width, 112);
    assert_eq!(region(4000, 3000, 0.5, 0.5, 4).width, 56);
    assert_eq!(region(4000, 3000, 0.5, 0.5, 8).width, 28);
    assert_eq!(region(4000, 3000, 0.5, 0.5, 2).height, 112);
    assert_eq!(region(4000, 3000, 0.5, 0.5, 8).height, 28);
}

#[test]
fn a_panel_that_is_a_multiple_of_16_magnifies_by_whole_points_per_pixel_at_every_zoom() {
    for panel in (64..=672).step_by(16) {
        for zoom in Loupe::ZOOM_LEVELS {
            let shown = Loupe::region(4000, 3000, 0.5, 0.5, zoom, panel);
            assert!(shown.width * zoom == panel && shown.height * zoom == panel);
        }
    }
}

#[test]
fn an_odd_side_is_rounded_down_to_even() {
    // 228 / 4 = 57: the side stays even so a Bayer mosaic cropped there keeps its pattern (not in the Swift tests).
    let shown = Loupe::region(4000, 3000, 0.5, 0.5, 4, 228);
    assert!(shown.width == 56 && shown.height == 56);
}

#[test]
fn the_largest_panel_shows_three_times_the_area_of_the_old_one() {
    let big = |zoom: usize| Loupe::region(6000, 4000, 0.5, 0.5, zoom, 672);
    assert!(big(2).width == 336 && big(4).width == 168 && big(8).width == 84);
    assert_eq!(big(4).height, 168);
    // Centred and even, as before.
    assert_eq!(big(4), spot(2916, 1916, 168, 168));
}

#[test]
fn the_region_is_centered_on_the_position() {
    assert_eq!(region(4000, 3000, 0.5, 0.5, 8), spot(1986, 1486, 28, 28));
}

#[test]
fn the_origin_is_even_whatever_the_click() {
    for offset in 0..4 {
        let shown = region(
            4000,
            3000,
            (2000 + offset) as f64 / 4000.0,
            (1500 + offset) as f64 / 3000.0,
            8,
        );
        assert!(shown.x.is_multiple_of(2) && shown.y.is_multiple_of(2));
        assert!(shown.width.is_multiple_of(2) && shown.height.is_multiple_of(2));
    }
    // The odd click still lands inside the region.
    let odd = region(4000, 3000, 2001.0 / 4000.0, 1501.0 / 3000.0, 8);
    assert!(odd.x <= 2001 && 2001 < odd.x + odd.width);
}

#[test]
fn the_region_stays_inside_the_frame_at_edges_and_corners() {
    assert_eq!(region(4000, 3000, 0.0, 0.0, 8), spot(0, 0, 28, 28));
    assert_eq!(region(4000, 3000, 1.0, 1.0, 8), spot(3972, 2972, 28, 28));
    assert_eq!(region(4000, 3000, 1.0, 0.5, 8).x, 3972);
    assert_eq!(region(4000, 3000, 0.5, 0.0, 8).y, 0);
    // Positions outside 0...1 count as the edge.
    assert_eq!(region(4000, 3000, -0.4, 1.7, 8), spot(0, 2972, 28, 28));
}

#[test]
fn an_odd_frame_size_never_pushes_the_region_over_the_edge() {
    let corner = region(4001, 3001, 1.0, 1.0, 8);
    assert!(corner.x.is_multiple_of(2) && corner.y.is_multiple_of(2));
    assert!(corner.x + corner.width <= 4001 && corner.y + corner.height <= 3001);
    assert!(corner.x == 3972 && corner.y == 2972);
}

#[test]
fn a_frame_smaller_than_the_region_is_shown_whole() {
    assert_eq!(region(20, 10, 0.3, 0.9, 4), spot(0, 0, 20, 10));
}

#[test]
fn the_same_relative_position_lands_on_the_same_spot_of_a_frame_of_another_size() {
    let big = region(4000, 3000, 0.25, 0.75, 8);
    let small = region(2000, 1500, 0.25, 0.75, 8);
    assert!(((big.x + big.width / 2) as f64 / 4000.0 - 0.25).abs() < 0.002);
    assert!(((small.x + small.width / 2) as f64 / 2000.0 - 0.25).abs() < 0.002);
    assert!(((big.y + big.height / 2) as f64 / 3000.0 - 0.75).abs() < 0.002);
    assert!(((small.y + small.height / 2) as f64 / 1500.0 - 0.75).abs() < 0.002);
}

// MARK: - LoupeCropTests

#[test]
fn a_plain_image_is_cropped_in_every_channel() {
    let pixels: Vec<f32> = (0..8 * 6 * 3).map(|index| index as f32).collect();
    let rgb = ImageBuffer::new(8, 6, 3, pixels).expect("an image");
    let crop = Loupe::crop(&rgb, spot(2, 2, 4, 2)).expect("a crop");
    assert!(crop.width() == 4 && crop.height() == 2 && crop.channel_count() == 3);
    assert_eq!(crop.pixels()[0], rgb.pixels()[2 * 8 + 2]);
    assert_eq!(
        crop.pixels()[crop.channel_range(2).start + 5],
        rgb.pixels()[2 * 48 + 3 * 8 + 3]
    );
}

#[test]
fn a_mono_image_without_pattern_stays_mono() {
    let mono = ImageBuffer::filled(8, 8, 1, 0.3).expect("an image");
    let crop = Loupe::crop(&mono, spot(0, 0, 4, 4)).expect("a crop");
    assert_eq!(crop.channel_count(), 1);
}

#[test]
fn a_mosaic_crop_is_debayered_like_the_full_frame_wherever_it_sits() {
    for pattern in BayerPattern::ALL {
        let mosaic = structured_mosaic(64, 48, pattern);
        let full = mosaic.debayered(pattern).expect("a debayer");
        // Inside, in each corner and along each edge of the frame.
        for (x, y) in [
            (20, 12),
            (0, 0),
            (50, 36),
            (50, 0),
            (0, 36),
            (20, 0),
            (20, 36),
            (0, 12),
            (50, 12),
        ] {
            let shown = Loupe::region(64, 48, (x + 7) as f64 / 64.0, (y + 7) as f64 / 48.0, 8, 224);
            let crop = Loupe::crop(&mosaic, shown).expect("a crop");
            assert!(crop.channel_count() == 3 && crop.metadata.bayer_pattern.is_none());
            assert!(crop.width() == shown.width && crop.height() == shown.height);
            assert_eq!(
                crop,
                full.cropped(shown.x, shown.y, shown.width, shown.height)
                    .expect("a cut"),
                "{pattern:?} at {x},{y}"
            );
        }
    }
}

#[test]
fn a_region_larger_than_the_frame_is_the_whole_debayered_frame() {
    let mosaic = structured_mosaic(64, 48, BayerPattern::Grbg);
    let shown = Loupe::region(64, 48, 0.3, 0.8, 2, 224);
    assert_eq!(shown, spot(0, 0, 64, 48));
    assert_eq!(
        Loupe::crop(&mosaic, shown).expect("a crop"),
        mosaic.debayered(BayerPattern::Grbg).expect("a debayer")
    );
}

#[test]
fn a_region_at_an_odd_corner_is_debayered_like_the_full_frame() {
    for pattern in BayerPattern::ALL {
        let mosaic = structured_mosaic(64, 48, pattern);
        let full = mosaic.debayered(pattern).expect("a debayer");
        for shown in [spot(21, 13, 14, 14), spot(1, 1, 9, 7), spot(55, 41, 9, 7)] {
            let crop = Loupe::crop(&mosaic, shown).expect("a crop");
            assert_eq!(
                crop,
                full.cropped(shown.x, shown.y, shown.width, shown.height)
                    .expect("a cut"),
                "{pattern:?} {shown:?}"
            );
        }
    }
}

#[test]
fn a_coloured_star_keeps_its_colour_at_an_odd_requested_offset() {
    let mosaic = mosaic_scene(64, 48, BayerPattern::Rggb, (31, 21));
    // A click on an odd pixel next to the star.
    let shown = Loupe::region(64, 48, 33.0 / 64.0, 23.0 / 48.0, 8, 224);
    assert!(shown.x.is_multiple_of(2) && shown.y.is_multiple_of(2));
    let crop = Loupe::crop(&mosaic, shown).expect("a crop");
    let index = (21 - shown.y) * crop.width() + (31 - shown.x);
    let red = crop.pixels()[crop.channel_range(0).start + index];
    let green = crop.pixels()[crop.channel_range(1).start + index];
    let blue = crop.pixels()[crop.channel_range(2).start + index];
    assert!(
        red > 0.7 && green < 0.3 && blue < 0.3,
        "{red} {green} {blue}"
    );
}

// MARK: - ImageBufferCroppingTests

#[test]
fn a_cropped_mosaic_keeps_its_pattern_seen_from_the_new_corner() {
    let mosaic = ImageBuffer::filled(8, 8, 1, 0.5)
        .expect("an image")
        .with_metadata(ImageMetadata {
            bayer_pattern: Some(BayerPattern::Rggb),
            ..ImageMetadata::default()
        });
    let pattern_at = |x: usize, y: usize| {
        mosaic
            .cropped(x, y, 4, 4)
            .expect("a crop")
            .metadata
            .bayer_pattern
    };
    assert_eq!(pattern_at(2, 4), Some(BayerPattern::Rggb));
    assert_eq!(pattern_at(1, 0), Some(BayerPattern::Grbg));
    assert_eq!(pattern_at(0, 1), Some(BayerPattern::Gbrg));
    assert_eq!(pattern_at(1, 1), Some(BayerPattern::Bggr));
}

#[test]
fn cropping_copies_the_rect_of_every_channel_and_keeps_metadata() {
    let pixels: Vec<f32> = (0..5 * 4 * 3).map(|index| index as f32).collect();
    let rgb = ImageBuffer::new(5, 4, 3, pixels)
        .expect("an image")
        .with_metadata(ImageMetadata {
            exposure_time: Some(30.0),
            ..ImageMetadata::default()
        });
    let crop = rgb.cropped(1, 2, 3, 2).expect("a crop");
    assert!(crop.pixels()[0] == 11.0 && crop.pixels()[2] == 13.0 && crop.pixels()[3] == 16.0);
    assert_eq!(crop.pixels()[6], 31.0);
    assert_eq!(crop.metadata.exposure_time, Some(30.0));
}

// MARK: - LoupeStarContrastTests

/// A tiny deterministic generator, so the noise of a test image is the same on every run.
struct TestNoise {
    state: u64,
}

impl TestNoise {
    fn new() -> TestNoise {
        TestNoise {
            state: 0x9E37_79B9_7F4A_7C15,
        }
    }

    fn next(&mut self) -> f32 {
        self.state = self
            .state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.state >> 40) as f32 / (1u32 << 24) as f32
    }
}

/// A mono image of grey sky with bounded noise (+-0.01) and a Gaussian star of `peak` above the sky at (`star_x`, `star_y`).
fn sky_with_star(width: usize, height: usize, peak: f32, star_x: i64, star_y: i64) -> ImageBuffer {
    let mut generator = TestNoise::new();
    let mut pixels = vec![0.0f32; width * height];
    for y in 0..height {
        for x in 0..width {
            let (dx, dy) = (x as i64 - star_x, y as i64 - star_y);
            let distance = (dx * dx + dy * dy) as f32;
            pixels[y * width + x] = 0.1
                + (generator.next() * 2.0 - 1.0) * 0.01
                + peak * (-distance / (2.0 * 1.5 * 1.5)).exp();
        }
    }
    ImageBuffer::new(width, height, 1, pixels).expect("a sky")
}

#[test]
fn a_flat_crop_is_mid_grey_and_never_divides_by_zero() {
    let flat = ImageBuffer::filled(12, 12, 1, 0.2).expect("an image");
    let result = Loupe::star_contrast(&flat, Loupe::DEFAULT_GAMMA).expect("a view");
    assert!(result.pixels().iter().all(|value| *value == 0.5));
    let empty = Loupe::star_contrast(
        &ImageBuffer::filled(4, 4, 1, 0.0).expect("an image"),
        Loupe::DEFAULT_GAMMA,
    )
    .expect("a view");
    assert!(empty.pixels().iter().all(|value| *value == 0.5));
}

#[test]
fn the_star_view_works_on_brightness_only() {
    let rgb = ImageBuffer::filled(4, 4, 3, 0.2).expect("an image");
    assert!(Loupe::star_contrast(&rgb, Loupe::DEFAULT_GAMMA).is_err());
}

#[test]
fn the_sky_stays_dark_and_the_star_core_reaches_white() {
    let scene = sky_with_star(48, 48, 0.8, 24, 24);
    let result = Loupe::star_contrast(&scene, Loupe::DEFAULT_GAMMA).expect("a view");
    assert!(result.channel_count() == 1 && result.width() == 48 && result.height() == 48);
    for y in 0..12 {
        for x in 0..12 {
            assert!(result.pixels()[y * 48 + x] < 0.15);
        }
    }
    assert!(result.pixels()[24 * 48 + 24] > 0.95);
    assert!(
        result
            .pixels()
            .iter()
            .all(|value| (0.0..=1.0).contains(value))
    );
}

#[test]
fn the_median_of_the_crop_maps_to_black_and_the_brightest_pixel_to_white() {
    let scene = sky_with_star(48, 48, 0.8, 24, 24);
    let result = Loupe::star_contrast(&scene, Loupe::DEFAULT_GAMMA).expect("a view");
    let mut sorted = scene.pixels().to_vec();
    let middle = median(&mut sorted).expect("a median");
    let closest = (0..scene.pixels().len())
        .min_by(|&a, &b| {
            (scene.pixels()[a] - middle)
                .abs()
                .total_cmp(&(scene.pixels()[b] - middle).abs())
        })
        .expect("a pixel");
    assert_eq!(result.pixels()[closest], 0.0);
    let brightest = (0..scene.pixels().len())
        .max_by(|&a, &b| scene.pixels()[a].total_cmp(&scene.pixels()[b]))
        .expect("a pixel");
    assert!((result.pixels()[brightest] - 1.0).abs() < 1e-5);
}

#[test]
fn a_brighter_pixel_never_gets_a_darker_result() {
    let scene = sky_with_star(48, 48, 0.8, 20, 30);
    let result = Loupe::star_contrast(&scene, Loupe::DEFAULT_GAMMA).expect("a view");
    let mut order: Vec<usize> = (0..scene.pixels().len()).collect();
    order.sort_by(|&a, &b| scene.pixels()[a].total_cmp(&scene.pixels()[b]));
    for pair in order.windows(2) {
        assert!(result.pixels()[pair[0]] <= result.pixels()[pair[1]]);
    }
}

#[test]
fn the_screen_shows_the_linear_stretch_lifted_by_the_gamma() {
    let scene = sky_with_star(48, 48, 0.8, 24, 24);
    let result = Loupe::star_contrast(&scene, 0.5).expect("a view");
    let statistics = scene.channel_statistics()[0];
    let black = statistics.median + 1.4826 * statistics.mad;
    let white = scene.pixels().iter().copied().fold(f32::MIN, f32::max);
    let encoded = |linear: f32| {
        if linear <= 0.003_130_8 {
            linear * 12.92
        } else {
            1.055 * linear.powf(1.0 / 2.4) - 0.055
        }
    };
    for index in 0..scene.pixels().len() {
        let t = ((scene.pixels()[index] - black) / (white - black)).clamp(0.0, 1.0);
        assert!((encoded(result.pixels()[index]) - t.sqrt()).abs() < 1e-3);
    }
    let top = result.pixels().iter().copied().fold(f32::MIN, f32::max);
    assert!((encoded(top) - 1.0).abs() < 1e-3);
}

// MARK: - LoupeStarsCropTests

/// A mosaic of grey sky with bounded noise, a star of the same size in all colours and hot pixels where `hot` says.
fn hot_mosaic(pattern: BayerPattern, hot: &[(usize, usize)]) -> ImageBuffer {
    let mut scene = sky_with_star(64, 48, 0.6, 32, 24);
    scene.metadata.bayer_pattern = Some(pattern);
    for &(x, y) in hot {
        scene.pixels_mut()[y * 64 + x] = 0.95;
    }
    scene
}

#[test]
fn a_hot_pixel_is_corrected_before_the_debayer_spreads_it() {
    let scene = hot_mosaic(BayerPattern::Rggb, &[(11, 9)]);
    let shown = spot(4, 2, 20, 16);
    let crop = Loupe::stars_crop(&scene, shown).expect("a crop");
    assert!(crop.channel_count() == 1 && crop.metadata.bayer_pattern.is_none());
    assert!(crop.width() == 20 && crop.height() == 16);
    assert!(crop.pixels().iter().copied().fold(f32::MIN, f32::max) < 0.2);
    // The uncorrected preview crop still shows it, as before.
    let preview = Loupe::crop(&scene, shown).expect("a crop");
    assert!(preview.pixels().iter().copied().fold(f32::MIN, f32::max) > 0.3);
}

#[test]
fn the_crop_equals_the_full_frame_corrected_debayered_and_averaged() {
    for pattern in BayerPattern::ALL {
        // Hot pixels inside the region, on its border and just outside it.
        let hot = [(11, 9), (4, 2), (23, 17), (3, 5), (40, 40)];
        let scene = hot_mosaic(pattern, &hot);
        let full = scene
            .correcting_outliers(5.0)
            .debayered(pattern)
            .expect("a debayer");
        let shown = spot(4, 2, 20, 16);
        let crop = Loupe::stars_crop(&scene, shown).expect("a crop");
        let cut = full
            .cropped(shown.x, shown.y, shown.width, shown.height)
            .expect("a cut");
        let count = cut.pixels_per_channel();
        for index in 0..crop.pixels_per_channel() {
            let mean = (cut.pixels()[index]
                + cut.pixels()[count + index]
                + cut.pixels()[2 * count + index])
                / 3.0;
            assert!(
                (crop.pixels()[index] - mean).abs() < 1e-5,
                "{pattern:?} {index}"
            );
        }
    }
}

#[test]
fn a_hot_pixel_does_not_set_the_white_point_of_the_star_view() {
    let scene = hot_mosaic(BayerPattern::Rggb, &[(20, 20)]);
    let shown = spot(16, 12, 32, 24);
    let view = Loupe::star_contrast(
        &Loupe::stars_crop(&scene, shown).expect("a crop"),
        Loupe::DEFAULT_GAMMA,
    )
    .expect("a view");
    // The star's core is white; with the hot pixel as the white point it would stay far below.
    assert!(view.pixels().iter().copied().fold(f32::MIN, f32::max) > 0.99);
    let core = view.pixels()[(24 - shown.y) * shown.width + (32 - shown.x)];
    assert!(core > 0.9, "{core}");
}

#[test]
fn an_rgb_frame_is_averaged_without_correction() {
    let mut rgb = ImageBuffer::filled(8, 8, 3, 0.2).expect("an image");
    rgb.pixels_mut()[27] = 0.9;
    let crop = Loupe::stars_crop(&rgb, spot(0, 0, 8, 8)).expect("a crop");
    assert_eq!(crop.channel_count(), 1);
    assert!((crop.pixels()[27] - (0.9 + 0.2 + 0.2) / 3.0).abs() < 1e-6);
}

// MARK: - LoupeMoveTests

/// A 4000 x 3000 frame, zoom 4, panel 256: the region is 64 pixels, a step 16.
fn moved(x: f64, y: f64, columns: i64, rows: i64) -> (f64, f64) {
    Loupe::moved(x, y, columns, rows, 4000, 3000, 4, 256)
}

#[test]
fn a_step_is_a_quarter_of_the_region() {
    let result = moved(0.5, 0.5, 1, -2);
    assert!((result.0 - 2016.0 / 4000.0).abs() < 1e-9);
    assert!((result.1 - (1500.0 - 32.0) / 3000.0).abs() < 1e-9);
}

#[test]
fn a_higher_zoom_moves_in_smaller_steps() {
    let result = Loupe::moved(0.5, 0.5, 1, 0, 4000, 3000, 8, 256);
    assert!((result.0 - 2008.0 / 4000.0).abs() < 1e-9);
}

#[test]
fn the_move_stays_inside_the_frame() {
    let far = moved(0.5, 0.5, 100_000, -100_000);
    assert_eq!(far.0, 1.0);
    assert_eq!(far.1, 0.0);
}

#[test]
fn the_move_starts_from_where_the_region_is() {
    // Set at the left edge, the region sits at x 0...64 with its middle at 32; one step right goes to 48.
    let result = moved(0.0, 0.5, 1, 0);
    assert!((result.0 - 48.0 / 4000.0).abs() < 1e-9);
}

#[test]
fn an_empty_frame_returns_the_input() {
    assert_eq!(Loupe::moved(0.3, 0.7, 1, 1, 0, 3000, 4, 256), (0.3, 0.7));
    assert_eq!(Loupe::moved(0.3, 0.7, 1, 1, 4000, 0, 4, 256), (0.3, 0.7));
}

#[test]
fn a_tiny_region_still_moves_by_two_pixels() {
    // Panel 16 at zoom 8 shows 2 pixels (middle 1999 / 1499 after the even origin), a quarter of that would be 0: the step is the
    // 2-pixel minimum.
    let result = Loupe::moved(0.5, 0.5, 1, -1, 4000, 3000, 8, 16);
    assert!((result.0 - 2001.0 / 4000.0).abs() < 1e-9);
    assert!((result.1 - 1497.0 / 3000.0).abs() < 1e-9);
    assert!((0.0..=1.0).contains(&result.0) && (0.0..=1.0).contains(&result.1));
}

#[test]
fn a_frame_shorter_than_the_region_moves_along_its_whole_axis() {
    // 4000 x 20 frame: the region (64 px) covers the whole height, so the middle is 10 and the step a quarter of 20.
    let result = Loupe::moved(0.5, 0.1, 0, 1, 4000, 20, 4, 256);
    assert!((result.1 - 15.0 / 20.0).abs() < 1e-9);
    assert_eq!(result.0, 0.5);
    let up = Loupe::moved(0.5, 0.1, 0, -10, 4000, 20, 4, 256);
    assert_eq!(up.1, 0.0);
}
