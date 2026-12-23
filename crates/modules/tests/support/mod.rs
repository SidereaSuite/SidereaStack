//! Helpers shared by the module tests: small images, parameter values and the synthetic star field of
//! `SyntheticStarField` (ColorModuleTests.swift).
#![allow(dead_code)]
// Indexed channel loops read like the Swift tests they are ported from.
#![allow(clippy::needless_range_loop)]

use stack_core::{ImageBuffer, ModuleError, ParameterValue, ParameterValues, ProcessingModule};

/// An RGB image of one row, one pixel per `[r, g, b]` triple.
pub fn row_image(pixels: &[[f32; 3]]) -> ImageBuffer {
    let count = pixels.len();
    let mut values = vec![0.0; count * 3];
    for (index, pixel) in pixels.iter().enumerate() {
        for channel in 0..3 {
            values[channel * count + index] = pixel[channel];
        }
    }
    ImageBuffer::new(count, 1, 3, values).unwrap()
}

/// The values of one pixel of an image, one per channel.
pub fn pixel(image: &ImageBuffer, index: usize) -> Vec<f32> {
    (0..image.channel_count())
        .map(|channel| image.pixels()[channel * image.pixels_per_channel() + index])
        .collect()
}

/// The defaults of `module` with the numbers of `numbers` and the choices of `choices` set.
pub fn values_of(
    module: &dyn ProcessingModule,
    numbers: &[(&str, f64)],
    choices: &[(&str, &str)],
) -> ParameterValues {
    let mut values = ParameterValues::from_defaults(module.parameters());
    for (id, value) in numbers {
        values.set(*id, ParameterValue::Number(*value));
    }
    for (id, option) in choices {
        values.set(*id, ParameterValue::Choice((*option).to_string()));
    }
    values
}

/// The parameter id of an `InvalidParameter` error, panics on any other result.
pub fn invalid_parameter_id<T: std::fmt::Debug>(result: Result<T, ModuleError>) -> String {
    match result {
        Err(ModuleError::InvalidParameter { id, .. }) => id,
        other => panic!("expected an InvalidParameter error, got {other:?}"),
    }
}

/// The reason of an `InvalidParameter` error, panics on any other result.
pub fn invalid_parameter_reason<T: std::fmt::Debug>(result: Result<T, ModuleError>) -> String {
    match result {
        Err(ModuleError::InvalidParameter { reason, .. }) => reason,
        other => panic!("expected an InvalidParameter error, got {other:?}"),
    }
}

/// A deterministic synthetic RGB star field. The sky is a flat level with a little noise, the stars are round Gaussians of
/// varying brightness on a 40-pixel grid with a seeded jitter, so no two stars touch each other or the border.
pub struct SyntheticStarField {
    /// Multipliers of the red, green and blue channel applied to the whole scene (stars and sky): the color cast the
    /// calibration has to find.
    pub cast: [f32; 3],
    /// Stars with the cast and no clipping.
    pub normal_stars: usize,
    /// Stars that clip in every channel, and stars that clip in the red channel only.
    pub saturated_stars: usize,
    pub red_clipped_stars: usize,
    /// Unsaturated stars far from the average color, alternately very red and very blue.
    pub odd_colored_stars: usize,
    /// Stars that are darker than the sky in blue (no positive blue flux), so they cannot be measured.
    pub stars_without_blue: usize,
}

pub const CELL: usize = 40;
pub const COLUMNS: usize = 6;
pub const ROWS: usize = 5;

/// A linear congruential generator, uniform in 0..<1.
pub struct Random(pub u64);

impl Random {
    pub fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 40) as f64 / f64::from(1_u32 << 24)
    }
}

impl SyntheticStarField {
    pub fn new() -> SyntheticStarField {
        SyntheticStarField {
            cast: [1.3, 1.0, 0.7],
            normal_stars: 20,
            saturated_stars: 0,
            red_clipped_stars: 0,
            odd_colored_stars: 0,
            stars_without_blue: 0,
        }
    }

    pub fn make(&self) -> ImageBuffer {
        let (width, height) = (CELL * COLUMNS, CELL * ROWS);
        let mut generator = Random(11);
        let count = width * height;
        let mut image = ImageBuffer::filled(width, height, 3, 0.0).unwrap();
        // Sky and noise: the same noise pattern scaled by the cast, as a real cast scales the whole signal.
        for index in 0..count {
            let noise = (generator.next() - 0.5) as f32 * 0.004;
            for channel in 0..3 {
                image.pixels_mut()[channel * count + index] = (0.05 + noise) * self.cast[channel];
            }
        }
        let first_odd = self.normal_stars + self.saturated_stars + self.red_clipped_stars;
        let first_without_blue = first_odd + self.odd_colored_stars;
        let total = first_without_blue + self.stars_without_blue;
        assert!(
            total <= COLUMNS * ROWS,
            "The grid has no room for that many stars"
        );
        for star in 0..total {
            let center_x =
                ((star % COLUMNS) * CELL + CELL / 2) as f64 + (generator.next() - 0.5) * 8.0;
            let center_y =
                ((star / COLUMNS) * CELL + CELL / 2) as f64 + (generator.next() - 0.5) * 8.0;
            let sigma = 1.4 + generator.next() * 0.4;
            let mut amplitude = 0.1 + generator.next() as f32 * 0.5;
            let mut star_cast = self.cast;
            let mut clip = false;
            if star >= first_without_blue {
                star_cast = [self.cast[0], self.cast[1], -0.3];
            } else if star >= first_odd {
                // At most 0.24 x 3 above the sky, so even the red ones stay below the saturation level.
                amplitude *= 0.4;
                star_cast = if (star - first_odd).is_multiple_of(2) {
                    [3.0, 1.0, 0.3]
                } else {
                    [0.4, 1.0, 2.5]
                };
            } else if star >= self.normal_stars + self.saturated_stars {
                amplitude = 0.5;
                star_cast = [2.2, 1.0, 0.5];
                clip = true;
            } else if star >= self.normal_stars {
                amplitude = 2.0;
                star_cast = [2.0, 1.0, 0.4];
                clip = true;
            }
            for y in (center_y as i64 - 12)..=(center_y as i64 + 12) {
                for x in (center_x as i64 - 12)..=(center_x as i64 + 12) {
                    let (dx, dy) = (x as f64 - center_x, y as f64 - center_y);
                    let profile = (-(dx * dx + dy * dy) / (2.0 * sigma * sigma)).exp() as f32;
                    for channel in 0..3 {
                        let offset = channel * count + y as usize * width + x as usize;
                        image.pixels_mut()[offset] += amplitude * star_cast[channel] * profile;
                    }
                }
            }
            if clip {
                for value in image.pixels_mut() {
                    if *value > 1.0 {
                        *value = 1.0;
                    }
                }
            }
        }
        image
    }
}
