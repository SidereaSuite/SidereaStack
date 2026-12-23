//! Speed note of the integration (SIDEREA-247): 12 synthetic 24 MP mono frames, integrated with and without normalization.
//! Ignored in a normal run; the frames (about 1.1 GB) are written to the folder in `INTEG_BENCH_DIR` (default: the system's
//! temporary folder) and deleted afterwards.
//!
//!   INTEG_BENCH_DIR=<folder> cargo test --release -p stack-stacking --test integ_bench -- --ignored --nocapture

mod integ_support;

use std::path::PathBuf;
use std::time::Instant;

use integ_support::{integrate, write_frames};
use stack_core::ImageBuffer;
use stack_stacking::integration_step::IntegrationStep;

const WIDTH: usize = 6000;
const HEIGHT: usize = 4000;
const FRAMES: usize = 12;

/// A sky ramp with noise and one hot pixel per frame, from a fixed seed (a linear congruential generator).
fn frame(index: usize) -> ImageBuffer {
    let mut state = 0x9E37_79B9_7F4A_7C15_u64 ^ (index as u64 + 1);
    let mut pixels = Vec::with_capacity(WIDTH * HEIGHT);
    for y in 0..HEIGHT {
        let ramp = 0.05 + 0.1 * y as f32 / HEIGHT as f32 + 0.002 * index as f32;
        for _ in 0..WIDTH {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let noise = ((state >> 40) as f32 / (1u64 << 24) as f32 - 0.5) * 0.02;
            pixels.push(ramp + noise);
        }
    }
    pixels[(index * 7919) % (WIDTH * HEIGHT)] = 0.95;
    ImageBuffer::new(WIDTH, HEIGHT, 1, pixels).expect("an image")
}

#[test]
#[ignore = "writes 1.1 GB of frames; run on purpose"]
fn integrating_twelve_24_megapixel_frames_takes() {
    let parent = std::env::var_os("INTEG_BENCH_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let directory = parent.join(format!("integ-bench-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a folder");
    let images: Vec<ImageBuffer> = (0..FRAMES).map(frame).collect();
    let urls = write_frames(&images, &directory);
    drop(images);

    for (label, normalizes) in [("normalized", true), ("not normalized", false)] {
        let step = IntegrationStep {
            normalizes,
            makes_rejection_map: true,
            ..IntegrationStep::default()
        };
        let started = Instant::now();
        let result = integrate(&urls, &step);
        let seconds = started.elapsed().as_secs_f64();
        let result = result.expect("an integrated image");
        let rejected: usize = result.rejections.iter().map(|r| r.low + r.high).sum();
        println!(
            "integration of {FRAMES} frames of {WIDTH}x{HEIGHT} ({label}): {seconds:.2} s, {rejected} values rejected"
        );
    }
    let _ = std::fs::remove_dir_all(&directory);
}
