//! Swift: `ExportPixels` (the quantization half): 8- and 16-bit samples of a prepared image.

use stack_core::ImageBuffer;

pub use crate::raster::{srgb_decode, srgb_encode};

/// 16-bit samples, interleaved (R G B per pixel, or one per pixel for mono): clamped to 0...1 (NaN is 0) and sRGB-encoded,
/// because integer files are read as sRGB by everything.
pub fn samples16(image: &ImageBuffer) -> Vec<u16> {
    quantized(image, 65535.0, |value| value as u16)
}

/// 8-bit samples, same layout and encoding as [`samples16`].
pub fn samples8(image: &ImageBuffer) -> Vec<u8> {
    quantized(image, 255.0, |value| value as u8)
}

fn quantized<T: Copy + Default>(
    image: &ImageBuffer,
    maximum: f32,
    convert: impl Fn(f32) -> T,
) -> Vec<T> {
    let channels = image.channel_count();
    let plane = image.pixels_per_channel();
    let mut samples = vec![T::default(); plane * channels];
    for channel in 0..channels {
        for (index, &value) in image.pixels()[channel * plane..(channel + 1) * plane]
            .iter()
            .enumerate()
        {
            if value.is_nan() {
                continue;
            }
            samples[index * channels + channel] =
                convert((srgb_encode(value.clamp(0.0, 1.0)) * maximum).round());
        }
    }
    samples
}
