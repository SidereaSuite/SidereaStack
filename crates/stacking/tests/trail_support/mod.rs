//! Synthetic frames of the trail tests (Swift: the `scene` of `TrailDetectionTests`): a sky with a gradient and noise, Gaussian stars
//! and straight trails with a Gaussian cross-section, all from a seeded generator so every run sees the same frames.
#![allow(dead_code)]

use std::f64::consts::PI;
use std::ops::Range;

use stack_core::ImageBuffer;

/// The seeded generator of the Swift tests (a 64-bit LCG).
pub struct Noise {
    state: u64,
}

impl Noise {
    pub fn new(seed: u64) -> Noise {
        Noise { state: seed }
    }

    pub fn uniform(&mut self) -> f64 {
        self.state = self
            .state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.state >> 11) as f64 + 0.5) / (1_u64 << 53) as f64
    }

    pub fn gaussian(&mut self) -> f32 {
        let first = self.uniform();
        let second = self.uniform();
        ((-2.0 * first.ln()).sqrt() * (2.0 * PI * second).cos()) as f32
    }
}

#[derive(Clone, Copy)]
pub struct Star {
    pub x: f64,
    pub y: f64,
    pub amplitude: f32,
}

#[derive(Clone)]
pub struct Streak {
    pub from: (f64, f64),
    pub to: (f64, f64),
    pub amplitude: f32,
    pub sigma: f64,
    /// Per-channel multiplier of the amplitude.
    pub gains: [f32; 3],
    /// A streak that stops at its ends instead of rounding off, so where the light ends is known to the pixel.
    pub flat_ends: bool,
}

impl Streak {
    /// A streak through `center` at `degrees` (against the x axis, y down) that is long enough to cross any test frame.
    pub fn through(center: (f64, f64), degrees: f64) -> Streak {
        let (dx, dy) = ((degrees * PI / 180.0).cos(), (degrees * PI / 180.0).sin());
        Streak::between(
            (center.0 - 2000.0 * dx, center.1 - 2000.0 * dy),
            (center.0 + 2000.0 * dx, center.1 + 2000.0 * dy),
        )
    }

    pub fn between(from: (f64, f64), to: (f64, f64)) -> Streak {
        Streak {
            from,
            to,
            amplitude: 0.04,
            sigma: 1.3,
            gains: [1.0; 3],
            flat_ends: false,
        }
    }

    pub fn amplitude(mut self, amplitude: f32) -> Streak {
        self.amplitude = amplitude;
        self
    }

    pub fn sigma(mut self, sigma: f64) -> Streak {
        self.sigma = sigma;
        self
    }

    pub fn gains(mut self, gains: [f32; 3]) -> Streak {
        self.gains = gains;
        self
    }

    pub fn flat_ends(mut self) -> Streak {
        self.flat_ends = true;
        self
    }

    /// Distance of a point from the segment, which has round ends (or none at all: beyond them infinite).
    pub fn distance(&self, x: f64, y: f64) -> f64 {
        let (ex, ey) = (self.to.0 - self.from.0, self.to.1 - self.from.1);
        let along = ((x - self.from.0) * ex + (y - self.from.1) * ey) / (ex * ex + ey * ey);
        if self.flat_ends && !(0.0..=1.0).contains(&along) {
            return f64::INFINITY;
        }
        let t = along.clamp(0.0, 1.0);
        (x - (self.from.0 + t * ex)).hypot(y - (self.from.1 + t * ey))
    }
}

/// What a frame is made of; `Scene::new(256, 192).build()` is the Swift default (one channel, 20 stars, seed 7, a gentle gradient).
pub struct Scene {
    pub width: usize,
    pub height: usize,
    pub channels: usize,
    pub stars: usize,
    pub seed: u64,
    pub slope: f32,
    pub extra_stars: Vec<Star>,
    pub streaks: Vec<Streak>,
    pub nan: Vec<(Range<usize>, Range<usize>)>,
}

const NOISE_SIGMA: f32 = 0.004;

impl Scene {
    pub fn new(width: usize, height: usize) -> Scene {
        Scene {
            width,
            height,
            channels: 1,
            stars: 20,
            seed: 7,
            slope: 1.0,
            extra_stars: Vec::new(),
            streaks: Vec::new(),
            nan: Vec::new(),
        }
    }

    pub fn channels(mut self, channels: usize) -> Scene {
        self.channels = channels;
        self
    }

    pub fn stars(mut self, stars: usize) -> Scene {
        self.stars = stars;
        self
    }

    pub fn seed(mut self, seed: u64) -> Scene {
        self.seed = seed;
        self
    }

    pub fn slope(mut self, slope: f32) -> Scene {
        self.slope = slope;
        self
    }

    pub fn extra_stars(mut self, stars: Vec<Star>) -> Scene {
        self.extra_stars = stars;
        self
    }

    pub fn streaks(mut self, streaks: Vec<Streak>) -> Scene {
        self.streaks = streaks;
        self
    }

    pub fn nan(mut self, regions: Vec<(Range<usize>, Range<usize>)>) -> Scene {
        self.nan = regions;
        self
    }

    pub fn build(&self) -> ImageBuffer {
        let (width, height) = (self.width, self.height);
        let mut noise = Noise::new(self.seed);
        let mut image = ImageBuffer::filled(width, height, self.channels, 0.0).unwrap();
        let plane = width * height;
        let mut field: Vec<Star> = (0..self.stars)
            .map(|_| Star {
                x: 6.0 + noise.uniform() * (width as f64 - 12.0),
                y: 6.0 + noise.uniform() * (height as f64 - 12.0),
                amplitude: (0.05 + 0.3 * noise.uniform()) as f32,
            })
            .collect();
        field.extend(&self.extra_stars);
        for channel in 0..self.channels {
            for y in 0..height {
                for x in 0..width {
                    let level: f32 = 0.10
                        + self.slope
                            * (0.02 * x as f32 / width as f32 + 0.01 * y as f32 / height as f32);
                    image.pixels_mut()[channel * plane + y * width + x] =
                        level + NOISE_SIGMA * noise.gaussian();
                }
            }
            add_stars(&mut image, &field, channel);
            for streak in &self.streaks {
                let gain = streak.gains[channel];
                for y in 0..height {
                    for x in 0..width {
                        let d = streak.distance(x as f64, y as f64);
                        if d < 5.0 * streak.sigma {
                            image.pixels_mut()[channel * plane + y * width + x] += streak.amplitude
                                * gain
                                * (-d * d / (2.0 * streak.sigma * streak.sigma)).exp() as f32;
                        }
                    }
                }
            }
            for (columns, rows) in &self.nan {
                for y in rows.clone() {
                    for x in columns.clone() {
                        image.pixels_mut()[channel * plane + y * width + x] = f32::NAN;
                    }
                }
            }
        }
        image
    }
}

/// Adds Gaussian stars (sigma 1.5) to one channel.
pub fn add_stars(image: &mut ImageBuffer, stars: &[Star], channel: usize) {
    let (width, height) = (image.width(), image.height());
    let plane = width * height;
    for star in stars {
        let y_low = (star.y as i64 - 7).max(0) as usize;
        let y_high = ((star.y as i64 + 7).min(height as i64 - 1)) as usize;
        let x_low = (star.x as i64 - 7).max(0) as usize;
        let x_high = ((star.x as i64 + 7).min(width as i64 - 1)) as usize;
        for y in y_low..=y_high {
            for x in x_low..=x_high {
                let (dx, dy) = (x as f64 - star.x, y as f64 - star.y);
                image.pixels_mut()[channel * plane + y * width + x] +=
                    star.amplitude * (-(dx * dx + dy * dy) / (2.0 * 1.5 * 1.5)).exp() as f32;
            }
        }
    }
}

/// The smaller difference of two line directions in degrees (they repeat every 180).
pub fn angle_difference(a: f64, b: f64) -> f64 {
    let difference = (a - b).abs() % 180.0;
    difference.min(180.0 - difference)
}

// MARK: Lights written to disk (the `Night` of `TrailRemovalTests.swift`)

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use stack_core::{FrameType, ImageMetadata};
use stack_io::{FitsWriter, ImageWriter};

/// A streak of the step tests: amplitude 0.25 unless said otherwise (the satellite of the Swift tests).
pub fn bright(from: (f64, f64), to: (f64, f64)) -> Streak {
    Streak::between(from, to).amplitude(0.25)
}

/// One star field, seen by every light with its own pointing offset and noise.
pub struct Night {
    pub width: usize,
    pub height: usize,
    stars: Vec<Star>,
}

impl Night {
    pub fn new(width: usize, height: usize, count: usize) -> Night {
        let mut random = Noise::new(3);
        let stars = (0..count)
            .map(|_| Star {
                x: 12.0 + random.uniform() * (width as f64 - 24.0),
                y: 12.0 + random.uniform() * (height as f64 - 24.0),
                amplitude: (0.2 + 0.5 * random.uniform()) as f32,
            })
            .collect();
        Night {
            width,
            height,
            stars,
        }
    }

    /// The 192 x 144 field with 24 stars.
    pub fn standard() -> Night {
        Night::new(192, 144, 24)
    }

    /// `streaks` are in the pixels of the frame (a satellite: it is where it is in this frame only), `sky_streaks` move with the
    /// stars (a diffraction spike).
    pub fn light(
        &self,
        shift: (f64, f64),
        seed: u64,
        streaks: &[Streak],
        sky_streaks: &[Streak],
        filter: Option<&str>,
    ) -> ImageBuffer {
        let (width, height) = (self.width, self.height);
        let mut random = Noise::new(seed);
        let mut image = ImageBuffer::filled(width, height, 1, 0.0).unwrap();
        image.metadata = ImageMetadata {
            exposure_time: Some(60.0),
            frame_type: Some(FrameType::Light),
            filter: filter.map(str::to_string),
            ..ImageMetadata::default()
        };
        for value in image.pixels_mut() {
            *value = 0.12 + 0.01 * random.gaussian();
        }
        for star in &self.stars {
            let (cx, cy) = (star.x + shift.0, star.y + shift.1);
            let (y_low, y_high) = (
                (cy as i64 - 8).max(0),
                (cy as i64 + 8).min(height as i64 - 1),
            );
            let (x_low, x_high) = (
                (cx as i64 - 8).max(0),
                (cx as i64 + 8).min(width as i64 - 1),
            );
            for y in y_low..=y_high {
                for x in x_low..=x_high {
                    let (dx, dy) = (x as f64 - cx, y as f64 - cy);
                    image.pixels_mut()[y as usize * width + x as usize] +=
                        star.amplitude * (-(dx * dx + dy * dy) / (2.0 * 1.5 * 1.5)).exp() as f32;
                }
            }
        }
        let mut drawn: Vec<Streak> = streaks.to_vec();
        for sky_streak in sky_streaks {
            let mut moved = sky_streak.clone();
            moved.from = (moved.from.0 + shift.0, moved.from.1 + shift.1);
            moved.to = (moved.to.0 + shift.0, moved.to.1 + shift.1);
            drawn.push(moved);
        }
        for streak in &drawn {
            for y in 0..height {
                for x in 0..width {
                    let d = streak.distance(x as f64, y as f64);
                    if d < 5.0 * streak.sigma {
                        image.pixels_mut()[y * width + x] += streak.amplitude
                            * (-d * d / (2.0 * streak.sigma * streak.sigma)).exp() as f32;
                    }
                }
            }
        }
        image
    }

    /// `count` lights with small pointing offsets, written into `directory`; the ones in `trails` carry the streaks given for their
    /// index.
    pub fn write_lights(
        &self,
        count: usize,
        directory: &Path,
        trails: &BTreeMap<usize, Vec<Streak>>,
        sky_streaks: &[Streak],
        filter: Option<&str>,
    ) -> Vec<PathBuf> {
        std::fs::create_dir_all(directory).expect("a folder");
        let mut random = Noise::new(99);
        let none = Vec::new();
        (0..count)
            .map(|index| {
                let shift = if index == 0 {
                    (0.0, 0.0)
                } else {
                    (6.0 * random.uniform() - 3.0, 6.0 * random.uniform() - 3.0)
                };
                let image = self.light(
                    shift,
                    10 + index as u64,
                    trails.get(&index).unwrap_or(&none),
                    sky_streaks,
                    filter,
                );
                let path = directory.join(format!("light{index}.fits"));
                FitsWriter.write(&image, &path).expect("a light");
                path
            })
            .collect()
    }
}
