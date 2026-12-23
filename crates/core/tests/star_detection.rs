//! Port of `StarDetectionTests` (without `LargeStarDetectionTests`: the large-star option is not ported yet).

use std::f64::consts::PI;

use stack_core::{ImageBuffer, Star, StarDetector};

#[derive(Clone)]
struct Spec {
    x: f64,
    y: f64,
    amplitude: f32,
    sigma: f64,
    /// Second sigma of an anisotropic star (`sigma` is the one along the axis at `angle`); `None` = round.
    sigma_y: Option<f64>,
    /// Rotation of the star's `sigma` axis from the x axis, in radians (y points down).
    angle: f64,
    /// Per-channel multiplier of the amplitude (RGB scenes; a mono scene uses the first entry).
    gains: [f32; 3],
}

impl Spec {
    fn new(x: f64, y: f64, amplitude: f32, sigma: f64) -> Spec {
        Spec {
            x,
            y,
            amplitude,
            sigma,
            sigma_y: None,
            angle: 0.0,
            gains: [1.0, 1.0, 1.0],
        }
    }

    fn flux(&self) -> f64 {
        2.0 * PI * self.sigma * self.sigma_y.unwrap_or(self.sigma) * f64::from(self.amplitude)
    }
}

/// Deterministic noise: a seeded LCG feeding Box-Muller, so the scene is identical on every run and platform.
struct Noise(u64);

impl Noise {
    fn new() -> Noise {
        Noise(0x2545F4914F6CDD1D)
    }

    fn uniform(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 11) as f64 + 0.5) / (1_u64 << 53) as f64
    }

    fn gaussian(&mut self) -> f32 {
        let radius = (-2.0 * self.uniform().ln()).sqrt();
        (radius * (2.0 * PI * self.uniform()).cos()) as f32
    }
}

const WIDTH: usize = 200;
const HEIGHT: usize = 150;
const NOISE_SIGMA: f32 = 0.004;

struct Scene {
    stars: Vec<Spec>,
    channel_count: usize,
    gradient: bool,
    hot_pixel: Option<(usize, usize, f32)>,
    clip: f32,
    nan: Vec<(std::ops::Range<usize>, std::ops::Range<usize>)>,
}

fn scene(stars: Vec<Spec>) -> Scene {
    Scene {
        stars,
        channel_count: 1,
        gradient: true,
        hot_pixel: None,
        clip: f32::INFINITY,
        nan: Vec::new(),
    }
}

/// Gradient (0.10 ... 0.19) or a flat 0.12, noise and Gaussian stars in every channel (scaled by `Spec::gains`). `clip`
/// flattens the top of everything above it; `nan` blanks rectangles in all channels.
impl Scene {
    fn build(&self) -> ImageBuffer {
        let mut noise = Noise::new();
        let mut image = ImageBuffer::filled(WIDTH, HEIGHT, self.channel_count, 0.0).unwrap();
        let plane = WIDTH * HEIGHT;
        for channel in 0..self.channel_count {
            let offset = channel * plane;
            for y in 0..HEIGHT {
                for x in 0..WIDTH {
                    let level = if self.gradient {
                        0.10 + 0.06 * x as f32 / WIDTH as f32 + 0.03 * y as f32 / HEIGHT as f32
                    } else {
                        0.12
                    };
                    image.pixels_mut()[offset + y * WIDTH + x] =
                        level + NOISE_SIGMA * noise.gaussian();
                }
            }
            for star in &self.stars {
                let sigma_y = star.sigma_y.unwrap_or(star.sigma);
                let reach = (5.0 * star.sigma.max(sigma_y)).ceil() as usize;
                let (cos_a, sin_a) = (star.angle.cos(), star.angle.sin());
                for y in (star.y as usize).saturating_sub(reach)
                    ..=(HEIGHT - 1).min(star.y as usize + reach)
                {
                    for x in (star.x as usize).saturating_sub(reach)
                        ..=(WIDTH - 1).min(star.x as usize + reach)
                    {
                        let (dx, dy) = (x as f64 - star.x, y as f64 - star.y);
                        // Coordinates along and across the star's sigma axis.
                        let along = dx * cos_a + dy * sin_a;
                        let across = -dx * sin_a + dy * cos_a;
                        let profile = (-(along * along) / (2.0 * star.sigma * star.sigma)
                            - (across * across) / (2.0 * sigma_y * sigma_y))
                            .exp() as f32;
                        image.pixels_mut()[offset + y * WIDTH + x] +=
                            star.amplitude * star.gains[channel] * profile;
                    }
                }
            }
            if let Some((x, y, value)) = self.hot_pixel {
                image.pixels_mut()[offset + y * WIDTH + x] = value;
            }
            for (columns, rows) in &self.nan {
                for y in rows.clone() {
                    for x in columns.clone() {
                        image.pixels_mut()[offset + y * WIDTH + x] = f32::NAN;
                    }
                }
            }
        }
        for value in image.pixels_mut() {
            if !value.is_nan() {
                *value = value.min(self.clip);
            }
        }
        image
    }
}

/// Fluxes (2 pi sigma^2 A) differ by at least ~25 % from one star to the next, so the order is unambiguous.
fn regular_stars() -> Vec<Spec> {
    vec![
        Spec::new(30.3, 25.7, 0.50, 1.8),
        Spec::new(95.6, 40.2, 0.40, 1.6),
        Spec::new(160.2, 30.8, 0.35, 1.5),
        Spec::new(60.8, 90.4, 0.28, 1.9),
        Spec::new(130.5, 85.1, 0.22, 1.7),
        Spec::new(25.1, 125.9, 0.16, 1.8),
        Spec::new(100.4, 120.6, 0.13, 1.6),
        Spec::new(170.9, 125.3, 0.10, 1.5),
    ]
}

fn by_flux(stars: &[Spec]) -> Vec<Spec> {
    let mut sorted = stars.to_vec();
    sorted.sort_by(|a, b| b.flux().total_cmp(&a.flux()));
    sorted
}

/// The four brightest regular stars (faint ones are too noisy for a tight axis ratio) with an anisotropic profile.
fn field(sigma_x: f64, sigma_y: f64, angle: f64) -> ImageBuffer {
    scene(
        regular_stars()
            .iter()
            .take(4)
            .map(|star| Spec {
                sigma: sigma_x,
                sigma_y: Some(sigma_y),
                angle,
                ..Spec::new(star.x, star.y, star.amplitude, sigma_x)
            })
            .collect(),
    )
    .build()
}

/// A regular grid of round stars, 10 px apart on a flat noisy sky.
fn grid(columns: usize, rows: usize) -> ImageBuffer {
    let mut noise = Noise::new();
    let (width, height) = (columns * 10 + 10, rows * 10 + 10);
    let mut image = ImageBuffer::filled(width, height, 1, 0.0).unwrap();
    for value in image.pixels_mut() {
        *value = 0.12 + NOISE_SIGMA * noise.gaussian();
    }
    for row in 0..rows {
        for column in 0..columns {
            let center_x = (column * 10 + 10) as f64 + 0.3;
            let center_y = (row * 10 + 10) as f64 + 0.4;
            for y in (row * 10 + 3)..=(row * 10 + 17) {
                for x in (column * 10 + 3)..=(column * 10 + 17) {
                    let (dx, dy) = (x as f64 - center_x, y as f64 - center_y);
                    image.pixels_mut()[y * width + x] +=
                        0.3 * (-(dx * dx + dy * dy) / (2.0 * 1.5 * 1.5)).exp() as f32;
                }
            }
        }
    }
    image
}

fn near(star: &Star, x: f64, y: f64, tolerance: f64) -> bool {
    (star.x - x).abs() < tolerance && (star.y - y).abs() < tolerance
}

fn permissive() -> StarDetector {
    StarDetector {
        max_stars: usize::MAX,
        max_elongation: 3.0,
        ..StarDetector::default()
    }
}

#[test]
fn a_round_star_has_an_elongation_of_one() {
    let stars = StarDetector::default().detect(&field(2.0, 2.0, 0.0));
    assert!(!stars.is_empty());
    assert!(
        stars
            .iter()
            .all(|star| (star.elongation - 1.0).abs() < 0.05)
    );
}

#[test]
fn an_elongated_star_reports_its_axis_ratio() {
    // sigma x 3, sigma y 1.8: ratio 1.67, beyond the alignment's 1.6.
    assert!(
        StarDetector::default()
            .detect(&field(3.0, 1.8, 0.0))
            .is_empty()
    );
    let stars = permissive().detect(&field(3.0, 1.8, 0.0));
    assert!(!stars.is_empty());
    assert!(
        stars
            .iter()
            .all(|star| (star.elongation - 1.67).abs() < 0.1)
    );
}

#[test]
fn a_tilted_star_reports_the_same_axis_ratio() {
    // The same ellipse turned by 45 degrees: the x and y variances are equal, only the covariance shows it.
    let stars = permissive().detect(&field(3.0, 1.8, PI / 4.0));
    assert!(!stars.is_empty());
    assert!(
        stars
            .iter()
            .all(|star| (star.elongation - 1.67).abs() < 0.1)
    );
    // The long axis runs along +x rotated by 45 degrees.
    assert!(
        stars
            .iter()
            .all(|star| (f64::from(star.angle) - PI / 4.0).abs() < 0.1)
    );
}

#[test]
fn the_angle_of_a_star_leaning_the_other_way_is_folded_into_zero_to_pi() {
    // The long axis at 135 degrees (rows run down) has a negative atan2 that is folded into 0 ..< pi.
    let stars = permissive().detect(&field(3.0, 1.8, 3.0 * PI / 4.0));
    assert!(!stars.is_empty());
    assert!(
        stars
            .iter()
            .all(|star| (f64::from(star.angle) - 3.0 * PI / 4.0).abs() < 0.1)
    );
}

#[test]
fn a_bright_star_has_a_clearly_higher_snr_than_a_faint_one() {
    let stars = StarDetector::default().detect(&scene(regular_stars()).build());
    let (bright, faint) = (stars[0], stars[stars.len() - 1]);
    assert!(faint.snr > 5.0);
    assert!(bright.snr > 40.0);
    assert!(bright.snr > 3.0 * faint.snr);
}

#[test]
fn max_stars_usize_max_returns_every_star() {
    // 30 x 20 grid = 600 stars, more than the default cap of 200.
    assert_eq!(StarDetector::default().detect(&grid(30, 20)).len(), 200);
    let all = StarDetector {
        max_stars: usize::MAX,
        ..StarDetector::default()
    };
    assert_eq!(all.detect(&grid(30, 20)).len(), 600);
}

#[test]
fn finds_gaussian_stars_with_sub_pixel_position_and_fwhm() {
    let image = scene(regular_stars()).build();
    let stars = StarDetector::default().detect(&image);

    assert_eq!(stars.len(), regular_stars().len());
    for (star, truth) in stars.iter().zip(by_flux(&regular_stars())) {
        assert!((star.x - truth.x).abs() < 0.1, "{} vs {}", star.x, truth.x);
        assert!((star.y - truth.y).abs() < 0.1);
        let true_fwhm = 2.3548 * truth.sigma;
        assert!((f64::from(star.fwhm) / true_fwhm - 1.0).abs() < 0.1);
        // The brightest pixel is the one nearest to the true center; its value is the Gaussian sampled there plus noise.
        let (nearest_x, nearest_y) = (truth.x.round(), truth.y.round());
        let distance2 = (nearest_x - truth.x).powi(2) + (nearest_y - truth.y).powi(2);
        let sampled_peak =
            f64::from(truth.amplitude) * (-distance2 / (2.0 * truth.sigma * truth.sigma)).exp();
        assert!((f64::from(star.peak) - sampled_peak).abs() < 3.0 * f64::from(NOISE_SIGMA));
    }
    assert!(stars.windows(2).all(|pair| pair[0].flux > pair[1].flux));
    let three = StarDetector {
        max_stars: 3,
        ..StarDetector::default()
    }
    .detect(&image);
    assert_eq!(three, stars[..3]);
}

#[test]
fn rejects_hot_pixel_saturated_star_and_merged_pair() {
    // Clipped at 0.95: a flat top.
    let saturated = Spec::new(70.5, 55.5, 3.0, 2.0);
    // 5 px apart, about 3 sigma: one elongated blob.
    let pair_a = Spec::new(120.0, 60.0, 0.5, 1.7);
    let pair_b = Spec::new(125.0, 60.0, 0.5, 1.7);
    let mut all = regular_stars();
    all.extend([saturated, pair_a, pair_b]);
    let image = Scene {
        hot_pixel: Some((10, 80, 0.9)),
        clip: 0.95,
        ..scene(all)
    }
    .build();

    let stars = StarDetector::default().detect(&image);

    assert_eq!(stars.len(), regular_stars().len());
    for truth in regular_stars() {
        assert!(stars.iter().any(|star| near(star, truth.x, truth.y, 0.1)));
    }
    for (x, y) in [
        (70.5, 55.5),
        (10.0, 80.0),
        (120.0, 60.0),
        (122.5, 60.0),
        (125.0, 60.0),
    ] {
        assert!(
            !stars.iter().any(|star| near(star, x, y, 4.0)),
            "({x}, {y})"
        );
    }
}

#[test]
fn rgb_with_equal_channels_finds_the_same_stars_as_mono() {
    let mono = StarDetector::default().detect(&scene(regular_stars()).build());
    let rgb = StarDetector::default().detect(
        &Scene {
            channel_count: 3,
            ..scene(regular_stars())
        }
        .build(),
    );

    assert_eq!(rgb.len(), regular_stars().len());
    for (star, truth) in rgb.iter().zip(by_flux(&regular_stars())) {
        assert!(near(star, truth.x, truth.y, 0.1));
    }
    // The noise differs between the two scenes, so each can sit up to 0.1 off the truth on its own side.
    for (rgb_star, mono_star) in rgb.iter().zip(&mono) {
        assert!(near(rgb_star, mono_star.x, mono_star.y, 0.2));
    }
}

#[test]
fn rgb_luminance_is_the_mean_of_the_channels() {
    // Flat background: the luminance noise is NOISE_SIGMA / sqrt(3), the detection threshold about 0.0115.
    let everywhere = Spec::new(60.4, 60.6, 0.021, 1.8);
    let green_only = Spec {
        gains: [0.0, 1.0, 0.0],
        ..Spec::new(140.3, 90.7, 0.021, 1.8)
    };
    let red_only = Spec {
        gains: [1.0, 0.0, 0.0],
        ..Spec::new(100.2, 40.5, 0.9, 1.7)
    };

    let image = Scene {
        channel_count: 3,
        gradient: false,
        ..scene(vec![
            everywhere.clone(),
            green_only.clone(),
            red_only.clone(),
        ])
    }
    .build();
    let stars = StarDetector::default().detect(&image);

    assert_eq!(stars.len(), 2);
    assert!(
        stars
            .iter()
            .any(|star| near(star, everywhere.x, everywhere.y, 0.2))
    );
    assert!(
        !stars
            .iter()
            .any(|star| near(star, green_only.x, green_only.y, 4.0))
    );
    let red = stars
        .iter()
        .find(|star| near(star, red_only.x, red_only.y, 0.1))
        .unwrap();
    // One channel at 0.9 and two at 0 average to 0.3 (the pixel nearest to the center: dx = 0.2, dy = 0.5).
    let sampled = 0.3 * (-(0.2 * 0.2 + 0.5 * 0.5) / (2.0 * 1.7 * 1.7_f64)).exp();
    assert!((f64::from(red.peak) - sampled).abs() < 0.01);
}

#[test]
fn rejects_stars_touching_nan() {
    // Blob reaches x = 10, next to the NaN columns.
    let at_border = Spec::new(12.0, 70.2, 0.4, 1.6);
    // Blob reaches x = 100, next to the NaN block.
    let at_block = Spec::new(102.5, 105.2, 0.4, 1.6);
    // Blob starts at about x = 110, 10 px away.
    let clear = Spec::new(114.0, 105.0, 0.4, 1.6);
    let mut all = regular_stars();
    all.extend([at_border.clone(), at_block.clone(), clear.clone()]);
    let image = Scene {
        nan: vec![(0..10, 0..HEIGHT), (90..100, 100..110)],
        ..scene(all)
    }
    .build();

    let stars = StarDetector::default().detect(&image);

    assert_eq!(stars.len(), regular_stars().len() + 1);
    let mut expected = regular_stars();
    expected.push(clear);
    for truth in expected {
        // The NaN pixels drop out of the tile statistics, which moves the background a little.
        assert!(stars.iter().any(|star| near(star, truth.x, truth.y, 0.2)));
    }
    assert!(
        !stars
            .iter()
            .any(|star| near(star, at_border.x, at_border.y, 4.0))
    );
    assert!(
        !stars
            .iter()
            .any(|star| near(star, at_block.x, at_block.y, 4.0))
    );
}

#[test]
fn returns_nothing_for_empty_or_tiny_images() {
    let all_nan = ImageBuffer::filled(100, 80, 1, f32::NAN).unwrap();
    assert!(StarDetector::default().detect(&all_nan).is_empty());

    // 15 pixels: fewer than the 16 a tile needs for its statistics, so there is no background to compare against.
    let mut tiny = ImageBuffer::filled(5, 3, 1, 0.1).unwrap();
    for x in 1..=3 {
        tiny.pixels_mut()[5 + x] = 0.9;
    }
    assert!(StarDetector::default().detect(&tiny).is_empty());
}

#[test]
fn rejects_stars_on_the_image_border() {
    // Centered on the first column/row (a half Gaussian) and just inside it (cut off at the border, mild elongation).
    let mut all = regular_stars();
    all.extend([
        Spec::new(0.0, 40.0, 0.5, 2.2),
        Spec::new(1.5, 100.0, 0.5, 2.2),
        Spec::new(120.0, 0.0, 0.5, 2.2),
        Spec::new(180.0, 1.5, 0.5, 2.2),
    ]);
    let stars = StarDetector::default().detect(&scene(all).build());

    assert_eq!(stars.len(), regular_stars().len());
    assert!(stars.iter().all(|star| star.x > 10.0 && star.y > 10.0));
}

#[test]
fn rejects_blobs_larger_than_max_pixels() {
    // Pixels above the threshold (about 0.02) lie within r = sigma sqrt(2 ln(A / 0.02)): the wide star covers about 325
    // pixels, the small one about 38.
    let wide = Spec::new(100.0, 76.0, 0.5, 4.0);
    let small = Spec::new(40.2, 40.4, 0.3, 1.5);
    let image = scene(vec![wide.clone(), small.clone()]).build();

    let all = StarDetector::default().detect(&image);
    let limited = StarDetector {
        max_pixels: 100,
        ..StarDetector::default()
    }
    .detect(&image);

    assert_eq!(all.len(), 2);
    assert!(all.iter().any(|star| near(star, wide.x, wide.y, 0.2)));
    assert_eq!(limited.len(), 1);
    assert!(limited.iter().all(|star| near(star, small.x, small.y, 0.1)));
}

#[test]
fn returns_nothing_for_zero_max_stars() {
    let detector = StarDetector {
        max_stars: 0,
        ..StarDetector::default()
    };
    assert!(detector.detect(&scene(regular_stars()).build()).is_empty());
}

#[test]
fn measures_fwhm_of_faint_stars() {
    // Amplitudes of 7-8x the pixel noise on a flat background: only the core pixels clear the 5 sigma threshold, so the raw
    // moments see a fraction of the profile and the ratio-based correction has to undo it.
    let faint = vec![
        Spec::new(100.7, 70.2, 0.032, 2.4),
        Spec::new(150.4, 110.5, 0.028, 2.4),
        Spec::new(40.3, 30.6, 0.032, 2.4),
    ];
    let stars = StarDetector::default().detect(
        &Scene {
            gradient: false,
            ..scene(faint.clone())
        }
        .build(),
    );

    assert_eq!(stars.len(), faint.len());
    for truth in &faint {
        let star = stars
            .iter()
            .find(|star| near(star, truth.x, truth.y, 1.0))
            .unwrap();
        let true_fwhm = 2.3548 * truth.sigma;
        assert!((f64::from(star.fwhm) / true_fwhm - 1.0).abs() < 0.2);
    }
}

#[test]
fn caps_the_fwhm_correction_at_the_detection_limit() {
    // Amplitude 6x the noise: the peak sits barely above the threshold and the cut-off correction would have to divide by
    // almost zero. It is floored instead, so the star reads low rather than absurdly wide.
    let limit = Spec::new(100.7, 70.2, 0.024, 2.4);
    let stars = StarDetector::default().detect(
        &Scene {
            gradient: false,
            ..scene(vec![limit.clone()])
        }
        .build(),
    );

    assert_eq!(stars.len(), 1);
    let ratio = f64::from(stars[0].fwhm) / (2.3548 * limit.sigma);
    assert!(ratio > 0.55 && ratio < 0.85, "{ratio}");
}

#[test]
fn a_detector_with_a_tile_below_eight_pixels_finds_nothing() {
    // Swift refuses to make this detector.
    let detector = StarDetector {
        tile_size: 4,
        ..StarDetector::default()
    };
    assert!(detector.detect(&scene(regular_stars()).build()).is_empty());
}
