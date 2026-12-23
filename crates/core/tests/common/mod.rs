//! Helpers shared by the integration tests of the core crate.
#![allow(dead_code)]

pub mod sky;

use stack_core::{ImageBuffer, ImageMetadata};

/// An image from literal pixels; the tests only build valid ones (the invalid ones are tested on `ImageBuffer::new`).
pub fn image(width: usize, height: usize, channels: usize, pixels: &[f32]) -> ImageBuffer {
    ImageBuffer::new(width, height, channels, pixels.to_vec()).expect("a valid test image")
}

pub fn image_with(
    width: usize,
    height: usize,
    channels: usize,
    pixels: &[f32],
    metadata: ImageMetadata,
) -> ImageBuffer {
    image(width, height, channels, pixels).with_metadata(metadata)
}

/// `pixels` of every row of an image of one row: a mono image `values.len()` pixels wide.
pub fn mono_row(values: &[f32]) -> ImageBuffer {
    image(values.len(), 1, 1, values)
}

pub fn close(actual: f64, expected: f64, tolerance: f64) -> bool {
    (actual - expected).abs() < tolerance
}
