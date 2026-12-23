//! `SyntheticSky` (DeconvolutionTests.swift): Gaussian stars of a given observed width on a flat sky with Gaussian noise, all
//! deterministic.

use stack_core::ImageBuffer;

#[derive(Debug, Clone, Copy)]
pub struct Source {
    pub x: f64,
    pub y: f64,
    pub peak: f32,
}

pub struct SyntheticSky {
    pub width: usize,
    pub height: usize,
    pub sky: f32,
    pub noise: f32,
    /// Sigma of the stars as they appear (the true star convolved with the PSF).
    pub sigma: f64,
    pub sources: Vec<Source>,
    pub seed: u64,
}

impl SyntheticSky {
    pub fn new(sigma: f64) -> SyntheticSky {
        SyntheticSky::sized(160, 160, sigma)
    }

    pub fn sized(width: usize, height: usize, sigma: f64) -> SyntheticSky {
        SyntheticSky {
            width,
            height,
            sky: 0.05,
            noise: 0.002,
            sigma,
            sources: SyntheticSky::grid(width, height, 40),
            seed: 7,
        }
    }

    /// Stars on a regular grid, with peaks between 0.15 and 0.6, none within 20 px of the border.
    pub fn grid(width: usize, height: usize, spacing: usize) -> Vec<Source> {
        let mut sources = Vec::new();
        let mut index = 0_usize;
        let mut gy = spacing;
        while gy < height - spacing / 2 {
            let mut gx = spacing;
            while gx < width - spacing / 2 {
                let jitter_x = ((index * 7) % 5) as f64 - 2.3;
                let jitter_y = ((index * 11) % 5) as f64 - 2.1;
                sources.push(Source {
                    x: gx as f64 + jitter_x,
                    y: gy as f64 + jitter_y,
                    peak: 0.15 + 0.45 * ((index * 13) % 10) as f32 / 9.0,
                });
                index += 1;
                gx += spacing;
            }
            gy += spacing;
        }
        sources
    }

    pub fn image(&self, channels: usize) -> ImageBuffer {
        let (width, height) = (self.width, self.height);
        let mut generator = Generator::new(self.seed);
        let mut plane = vec![self.sky; width * height];
        let reach = (5.0 * self.sigma).ceil() as i64;
        for source in &self.sources {
            let (sx, sy) = (source.x as i64, source.y as i64);
            for y in (sy - reach).max(0)..=(sy + reach).min(height as i64 - 1) {
                for x in (sx - reach).max(0)..=(sx + reach).min(width as i64 - 1) {
                    let (dx, dy) = (x as f64 - source.x, y as f64 - source.y);
                    plane[y as usize * width + x as usize] += source.peak
                        * ((-(dx * dx + dy * dy) / (2.0 * self.sigma * self.sigma)).exp() as f32);
                }
            }
        }
        let mut pixels = Vec::with_capacity(plane.len() * channels);
        for channel in 0..channels {
            let scale = 1.0 - 0.15 * channel as f32;
            for &value in &plane {
                pixels.push(value * scale + self.noise * generator.gaussian());
            }
        }
        ImageBuffer::new(width, height, channels, pixels).unwrap()
    }
}

/// SplitMix64 with Box-Muller on top, the same sequence as the Swift tests.
pub struct Generator(u64);

impl Generator {
    pub fn new(seed: u64) -> Generator {
        Generator(seed)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn uniform(&mut self) -> f64 {
        ((self.next() >> 11) as f64 + 0.5) / (1_u64 << 53) as f64
    }

    pub fn gaussian(&mut self) -> f32 {
        let radius = (-2.0 * self.uniform().ln()).sqrt();
        (radius * (2.0 * std::f64::consts::PI * self.uniform()).cos()) as f32
    }
}
