//! Writes a synthetic star field as a FITS file, for the measurements of `tauri/PERFORMANCE.md`:
//!
//!   cargo run -p stack-app --example gen_fits -- <file.fits> <width> <height> <channels 1|3>
//!
//! Noise, a smooth gradient and a few thousand stars, so the median and MAD of the automatic stretch and the sampling see data that
//! looks like a sky. Deterministic: the same arguments give the same file.

use std::path::PathBuf;

use stack_core::ImageBuffer;
use stack_io::{FitsWriter, ImageWriter};

/// xorshift64: a few lines instead of a dependency, the numbers only have to look like noise.
struct Random(u64);

impl Random {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1_u64 << 24) as f32
    }
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [path, width, height, channels] = arguments.as_slice() else {
        eprintln!("usage: gen_fits <file.fits> <width> <height> <channels 1|3>");
        std::process::exit(2);
    };
    let (width, height, channels): (usize, usize, usize) = (
        width.parse().expect("width"),
        height.parse().expect("height"),
        channels.parse().expect("channels"),
    );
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
        *value = background + 0.006 * (random.next() + random.next() + random.next() - 1.5);
    }
    // About one star per 8000 pixels, a Gaussian of 1.5 to 3.5 pixels sigma.
    for _ in 0..plane / 8000 {
        let (cx, cy) = (
            (random.next() * width as f32) as isize,
            (random.next() * height as f32) as isize,
        );
        let sigma = 1.5 + 2.0 * random.next();
        let peak = 0.05 + 0.9 * random.next().powi(3);
        let reach = (sigma * 4.0) as isize;
        for dy in -reach..=reach {
            for dx in -reach..=reach {
                let (x, y) = (cx + dx, cy + dy);
                if x < 0 || y < 0 || x >= width as isize || y >= height as isize {
                    continue;
                }
                let amount = peak * (-((dx * dx + dy * dy) as f32) / (2.0 * sigma * sigma)).exp();
                for channel in 0..channels {
                    pixels[channel * plane + y as usize * width + x as usize] +=
                        amount * (1.0 - 0.15 * channel as f32);
                }
            }
        }
    }
    let image = ImageBuffer::new(width, height, channels, pixels).expect("a valid image");
    FitsWriter
        .write(&image, &PathBuf::from(path))
        .expect("the file is written");
    println!("{path}: {width} x {height}, {channels} channel(s)");
}
