//! The synthetic star field of `SidereaBenchmark` (`StarField`): a background with a gentle gradient, Gaussian stars
//! (sigma 1.5 px) shifted by a frame's offset, and uniform noise.

use stack_core::{ImageBuffer, ImageError};

use crate::random::SeededGenerator;

#[derive(Debug, Clone, Copy)]
struct Source {
    x: f64,
    y: f64,
    peak: f32,
}

#[derive(Debug, Clone)]
pub struct StarField {
    sources: Vec<Source>,
}

/// The star radius that is drawn, in pixels, and twice the sigma squared of the Gaussian.
const RADIUS: i64 = 7;
const TWO_SIGMA_SQUARED: f64 = 2.0 * 1.5 * 1.5;

impl StarField {
    /// `count` stars at random places at least 20 px from the border, peaks 0.05...0.8. Needs a width and height above 40.
    pub fn new(width: usize, height: usize, count: usize) -> StarField {
        let mut generator = SeededGenerator::new(42);
        let (width, height) = (width as f64, height as f64);
        let sources = (0..count)
            .map(|_| {
                let x = generator.double_half_open(20.0, width - 20.0);
                let y = generator.double_half_open(20.0, height - 20.0);
                let peak = generator.float_closed(0.05, 0.8);
                Source { x, y, peak }
            })
            .collect();
        StarField { sources }
    }

    /// The field as an image of `channels` channels (1 or 3). Other channels are the same field at a slightly different
    /// level, so color modules have something to do. `dx`, `dy` shift the stars; `seed` decides the noise.
    pub fn render(
        &self,
        width: usize,
        height: usize,
        channels: usize,
        dx: f64,
        dy: f64,
        seed: u64,
    ) -> Result<ImageBuffer, ImageError> {
        let mut generator = SeededGenerator::new(seed);
        let mut plane = vec![0f32; width * height];
        for y in 0..height {
            let background = 0.08 + 0.02 * y as f32 / height as f32;
            for value in &mut plane[y * width..(y + 1) * width] {
                *value = background + generator.float_closed(-0.01, 0.01);
            }
        }
        for source in &self.sources {
            let (cx, cy) = (source.x + dx, source.y + dy);
            let (x0, y0) = (cx as i64 - RADIUS, cy as i64 - RADIUS);
            let rows = y0.max(0)..=(y0 + 2 * RADIUS).min(height as i64 - 1);
            for y in rows {
                for x in x0.max(0)..=(x0 + 2 * RADIUS).min(width as i64 - 1) {
                    let distance_squared =
                        (x as f64 - cx) * (x as f64 - cx) + (y as f64 - cy) * (y as f64 - cy);
                    plane[y as usize * width + x as usize] +=
                        source.peak * (-distance_squared / TWO_SIGMA_SQUARED).exp() as f32;
                }
            }
        }
        let mut pixels = plane.clone();
        for channel in 1..channels.max(1) {
            let factor = if channel == 1 { 1.05_f32 } else { 0.9 };
            pixels.extend(plane.iter().map(|value| value * factor));
        }
        ImageBuffer::new(width, height, channels, pixels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_field_and_seed_render_the_same_pixels() {
        let field = StarField::new(120, 80, 10);
        let first = field.render(120, 80, 1, 0.0, 0.0, 1).unwrap();
        let second = field.render(120, 80, 1, 0.0, 0.0, 1).unwrap();
        assert_eq!(first.pixels(), second.pixels());
        let other_noise = field.render(120, 80, 1, 0.0, 0.0, 2).unwrap();
        assert_ne!(first.pixels(), other_noise.pixels());
    }

    #[test]
    fn a_star_makes_its_place_brighter_and_the_shift_moves_it() {
        let field = StarField::new(120, 80, 1);
        let source = field.sources[0];
        let at = |image: &ImageBuffer, x: f64, y: f64| {
            image.pixels()[y.round() as usize * 120 + x.round() as usize]
        };
        let plain = field.render(120, 80, 1, 0.0, 0.0, 1).unwrap();
        assert!(at(&plain, source.x, source.y) > 0.12 + source.peak * 0.5);
        // Shifted by whole pixels the peak follows, while the old place falls back to the background.
        let shifted = field.render(120, 80, 1, 0.0, 3.0, 1).unwrap();
        assert!(at(&shifted, source.x, source.y + 3.0) > 0.12 + source.peak * 0.5);
        assert!(at(&shifted, source.x, source.y) < at(&shifted, source.x, source.y + 3.0));
    }

    #[test]
    fn the_other_channels_are_scaled_copies_of_the_first() {
        let field = StarField::new(60, 40, 3);
        let rgb = field.render(60, 40, 3, 0.0, 0.0, 2).unwrap();
        let pixels = rgb.pixels();
        let plane = 60 * 40;
        assert_eq!(pixels.len(), 3 * plane);
        for index in [0, 17, plane - 1] {
            assert_eq!(pixels[plane + index], pixels[index] * 1.05);
            assert_eq!(pixels[2 * plane + index], pixels[index] * 0.9);
        }
    }
}
