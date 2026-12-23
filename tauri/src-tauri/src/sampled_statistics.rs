//! The display stretch of a live preview picture from a fixed sample of its pixels (SIDEREA-263).
//!
//! The exact median and MAD of a 1.7 MP RGB picture cost 14 to 40 ms, more than the module run that made the picture, and the
//! live preview makes a new picture for every slider value. A sample of a fixed number of pixels per channel gives the same median
//! and MAD within a fraction of a percent (the standard error of a median of `n` values is about `1.25 sigma / sqrt(n)`, 0.25 % of
//! sigma for the 262144 values taken here) at a cost that does not grow with the picture. The image itself (the applied state, the
//! export) keeps the exact statistics: only the throw-away picture of the live preview is sampled.

use rayon::prelude::*;
use stack_core::{ChannelStatistics, ImageBuffer, median};

/// How many values per channel the sample holds at most. Pictures with fewer pixels are read completely (the result is exact).
pub const SAMPLE_PER_CHANNEL: usize = 1 << 18;

/// The smallest prime that is at least `minimum`. A prime step cannot line up with a periodic pattern of the picture (the 2x2 of a
/// Bayer mosaic, the 6x6 of X-Trans, a row length), which a step of 2 or 4 would: it would see one colour only.
fn prime_at_least(minimum: usize) -> usize {
    (minimum.max(2)..)
        .find(|candidate| {
            (2..)
                .take_while(|d| d * d <= *candidate)
                .all(|d| candidate % d != 0)
        })
        .unwrap_or(minimum)
}

/// Median and MAD of every channel from at most [`SAMPLE_PER_CHANNEL`] values spread evenly over it (every n-th value of the
/// plane, n prime). NaN values are ignored like `ImageBuffer::channel_statistics` does; a channel without a value gives 0 and 0.
pub fn sampled_channel_statistics(image: &ImageBuffer) -> Vec<ChannelStatistics> {
    let step = prime_at_least(
        image
            .pixels_per_channel()
            .div_ceil(SAMPLE_PER_CHANNEL)
            .max(1),
    );
    // A plane that fits in the sample is read completely.
    let step = if image.pixels_per_channel() <= SAMPLE_PER_CHANNEL {
        1
    } else {
        step
    };
    stack_core::threads::install(|| {
        (0..image.channel_count())
            .into_par_iter()
            .map(|channel| {
                let plane = &image.pixels()[image.channel_range(channel)];
                let mut values: Vec<f32> = plane
                    .iter()
                    .step_by(step)
                    .copied()
                    .filter(|value| !value.is_nan())
                    .collect();
                let Some(center) = median(&mut values) else {
                    return ChannelStatistics {
                        median: 0.0,
                        mad: 0.0,
                    };
                };
                for value in &mut values {
                    *value = (*value - center).abs();
                }
                ChannelStatistics {
                    median: center,
                    mad: median(&mut values).unwrap_or(0.0),
                }
            })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use stack_core::DisplayStretch;

    /// How far the visible result of the sampled stretch may be from the exact one: the largest difference of one 8-bit display value
    /// (0...255, after the stretch and the sRGB conversion) over a whole picture of noise, a gradient and stars. The test
    /// `the_stretch_of_the_sample_stays_within_the_tolerance` holds the value.
    pub const DISPLAY_TOLERANCE_LEVELS: i32 = 2;

    /// xorshift64, like `examples/gen_fits.rs`: the numbers only have to look like noise.
    struct Random(u64);

    impl Random {
        fn next(&mut self) -> f32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 40) as f32 / (1_u64 << 24) as f32
        }
    }

    /// Noise, a gradient and stars: what a live preview picture of a sky looks like after a stretch. `contrast` scales it around the
    /// background so a test can also try a hard stretch.
    fn sky(width: usize, height: usize, channels: usize, contrast: f32) -> ImageBuffer {
        let mut random = Random(0x9E37_79B9_7F4A_7C15);
        let plane = width * height;
        let mut pixels = vec![0.0_f32; plane * channels];
        for (index, value) in pixels.iter_mut().enumerate() {
            let (channel, offset) = (index / plane, index % plane);
            let (x, y) = (
                (offset % width) as f32 / width as f32,
                (offset / width) as f32 / height as f32,
            );
            let background = 0.04 + 0.01 * channel as f32 + 0.02 * x + 0.015 * y;
            *value = background
                + 0.006 * contrast * (random.next() + random.next() + random.next() - 1.5);
        }
        for _ in 0..plane / 400 {
            let (cx, cy) = (
                (random.next() * width as f32) as isize,
                (random.next() * height as f32) as isize,
            );
            let peak = 0.05 + 0.9 * random.next().powi(3);
            for dy in -2_isize..=2 {
                for dx in -2_isize..=2 {
                    let (px, py) = (cx + dx, cy + dy);
                    if px < 0 || py < 0 || px >= width as isize || py >= height as isize {
                        continue;
                    }
                    let amount = peak * (-((dx * dx + dy * dy) as f32) / 3.0).exp();
                    for channel in 0..channels {
                        pixels[channel * plane + py as usize * width + px as usize] += amount;
                    }
                }
            }
        }
        ImageBuffer::new(width, height, channels, pixels).unwrap()
    }

    fn largest_difference(a: &[u8], b: &[u8]) -> i32 {
        a.iter()
            .zip(b)
            .map(|(a, b)| (i32::from(*a) - i32::from(*b)).abs())
            .max()
            .unwrap_or(0)
    }

    #[test]
    fn a_small_picture_is_read_completely() {
        let image = sky(200, 150, 3, 1.0);
        assert_eq!(
            sampled_channel_statistics(&image),
            image.channel_statistics()
        );
    }

    #[test]
    fn the_sample_is_a_fixed_size_however_large_the_picture_is() {
        let image = sky(1600, 1067, 3, 1.0);
        let step = prime_at_least(image.pixels_per_channel().div_ceil(SAMPLE_PER_CHANNEL));
        let taken = image.pixels_per_channel().div_ceil(step);
        assert!(taken <= SAMPLE_PER_CHANNEL, "{taken} values per channel");
        assert!(taken * 2 > SAMPLE_PER_CHANNEL, "{taken} values per channel");
    }

    #[test]
    fn the_step_is_a_prime_so_a_pattern_of_the_picture_cannot_line_up_with_it() {
        assert_eq!(prime_at_least(14), 17);
        assert_eq!(prime_at_least(13), 13);
        assert_eq!(prime_at_least(0), 2);
    }

    #[test]
    fn nan_values_are_left_out() {
        let mut image = sky(700, 500, 1, 1.0);
        let reference = sampled_channel_statistics(&image);
        for value in image.pixels_mut().iter_mut().step_by(5) {
            *value = f32::NAN;
        }
        let statistics = sampled_channel_statistics(&image);
        assert!(statistics[0].median.is_finite() && statistics[0].mad.is_finite());
        assert!((statistics[0].median - reference[0].median).abs() < 0.002);
        let empty = ImageBuffer::new(4, 4, 1, vec![f32::NAN; 16]).unwrap();
        assert_eq!(
            sampled_channel_statistics(&empty),
            vec![ChannelStatistics {
                median: 0.0,
                mad: 0.0
            }]
        );
    }

    #[test]
    fn the_median_and_mad_of_the_sample_are_close_to_the_exact_ones() {
        let image = sky(1600, 1067, 3, 1.0);
        let exact = image.channel_statistics();
        let sampled = sampled_channel_statistics(&image);
        for (exact, sampled) in exact.iter().zip(&sampled) {
            assert!(
                (sampled.median - exact.median).abs() <= 0.01 * exact.mad.max(1e-6) * 1.4826,
                "median {} against {}",
                sampled.median,
                exact.median
            );
            assert!(
                (sampled.mad / exact.mad - 1.0).abs() < 0.02,
                "mad {} against {}",
                sampled.mad,
                exact.mad
            );
        }
    }

    #[test]
    fn the_stretch_of_the_sample_stays_within_the_tolerance() {
        // Three kinds of picture: the sky as it is, one with weak noise (a hard stretch) and one of a single channel.
        for (width, height, channels, contrast) in [
            (1600, 1067, 3, 1.0),
            (1600, 1067, 3, 0.2),
            (1200, 800, 1, 2.0),
        ] {
            let image = sky(width, height, channels, contrast);
            let exact = DisplayStretch::auto(&image.channel_statistics(), true);
            let sampled = DisplayStretch::auto(&sampled_channel_statistics(&image), true);
            let exact_rgba = image.display_rgba8(Some(&exact)).unwrap();
            let sampled_rgba = image.display_rgba8(Some(&sampled)).unwrap();
            let difference = largest_difference(&exact_rgba, &sampled_rgba);
            assert!(
                difference <= DISPLAY_TOLERANCE_LEVELS,
                "{width}x{height}x{channels} contrast {contrast}: the display differs by {difference} of 255"
            );
        }
    }
}
