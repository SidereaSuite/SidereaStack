//! Synthetic skies of the analysis tests (Swift: the private helpers of `FrameAnalysisTests`). The same seeded generator as the
//! Swift tests and `AnalysisCases.swift`, so a scene is the same pixel for pixel on every run and in both languages.
#![allow(dead_code)]

use stack_core::ImageBuffer;

/// Deterministic uniform numbers in 0..<1 (seeded LCG).
pub struct Random {
    state: u64,
}

impl Random {
    pub fn new(seed: u64) -> Random {
        Random { state: seed }
    }

    pub fn next(&mut self) -> f64 {
        self.state = self
            .state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.state >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    }

    pub fn gaussian(&mut self) -> f32 {
        let radius = (-2.0 * self.next().ln()).sqrt();
        (radius * (2.0 * std::f64::consts::PI * self.next()).cos()) as f32
    }
}

#[derive(Clone, Copy)]
pub struct Placement {
    pub x: f64,
    pub y: f64,
    pub sigma_x: f64,
    pub sigma_y: f64,
    pub amplitude: f32,
}

impl Placement {
    pub fn round(x: f64, y: f64, sigma: f64, amplitude: f32) -> Placement {
        Placement {
            x,
            y,
            sigma_x: sigma,
            sigma_y: sigma,
            amplitude,
        }
    }
}

/// A mono sky at `background` with noise (sigma 0.002) and Gaussian stars at `placements`.
pub fn sky(width: usize, height: usize, placements: &[Placement], background: f32) -> ImageBuffer {
    let mut random = Random::new(7);
    let mut pixels: Vec<f32> = (0..width * height)
        .map(|_| background + 0.002 * random.gaussian())
        .collect();
    for star in placements {
        let reach = (star.sigma_x.max(star.sigma_y) * 5.0).ceil() as i64;
        let (star_x, star_y) = (star.x as i64, star.y as i64);
        for y in (star_y - reach).max(0)..=(star_y + reach).min(height as i64 - 1) {
            for x in (star_x - reach).max(0)..=(star_x + reach).min(width as i64 - 1) {
                let dx = x as f64 - star.x;
                let dy = y as f64 - star.y;
                let exponent = dx * dx / (2.0 * star.sigma_x * star.sigma_x)
                    + dy * dy / (2.0 * star.sigma_y * star.sigma_y);
                pixels[y as usize * width + x as usize] +=
                    star.amplitude * (-exponent).exp() as f32;
            }
        }
    }
    ImageBuffer::new(width, height, 1, pixels).expect("a sky")
}

pub fn star_field(
    width: usize,
    height: usize,
    columns: usize,
    rows: usize,
    sigma: f64,
    sigma_y: Option<f64>,
    amplitude: f32,
) -> ImageBuffer {
    let mut placements = Vec::new();
    for row in 0..rows {
        for column in 0..columns {
            placements.push(Placement {
                x: width as f64 * (column as f64 + 0.5) / columns as f64 + 0.3,
                y: height as f64 * (row as f64 + 0.5) / rows as f64 + 0.2,
                sigma_x: sigma,
                sigma_y: sigma_y.unwrap_or(sigma),
                amplitude,
            });
        }
    }
    sky(width, height, &placements, 0.05)
}

/// RGGB cells of 0.1 / 0.2 / 0.4 under six white stars, without any pattern in the header (a mono FITS from an OSC camera).
pub fn unlabelled_mosaic() -> ImageBuffer {
    let stars: Vec<Placement> = [
        (60.0, 50.0),
        (150.0, 50.0),
        (240.0, 50.0),
        (60.0, 150.0),
        (150.0, 150.0),
        (240.0, 150.0),
    ]
    .iter()
    .map(|&(x, y)| Placement::round(x, y, 2.5, 0.5))
    .collect();
    let mut mosaic = sky(300, 200, &stars, 0.0);
    for y in 0..200 {
        for x in 0..300 {
            let level = match (y % 2 == 0, x % 2 == 0) {
                (true, true) => 0.1,
                (true, false) | (false, true) => 0.2,
                (false, false) => 0.4,
            };
            mosaic.pixels_mut()[y * 300 + x] += level;
        }
    }
    mosaic
}
