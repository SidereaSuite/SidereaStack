//! Swift: `DisplayComponents` and `DisplayBytes`: the image prepared for a display surface.

use std::sync::LazyLock;

use crate::error::ImageError;
use crate::image_buffer::ImageBuffer;
use crate::stretch::DisplayStretch;

/// Interleaved Float32 components of an image for a display surface, see [`ImageBuffer::display_components`].
#[derive(Debug, Clone, PartialEq)]
pub struct DisplayComponents {
    pub components: Vec<f32>,
    /// 1 for a mono image, 4 (R, G, B, opaque alpha) for RGB.
    pub components_per_pixel: usize,
}

/// sRGB encoding of 4096 evenly spaced linear values in 0...1, as bytes.
static SRGB_ENCODING_TABLE: LazyLock<Vec<u8>> = LazyLock::new(|| {
    (0..4096)
        .map(|step| {
            let linear = f64::from(step) / 4095.0;
            let encoded = if linear <= 0.003_130_8 {
                12.92 * linear
            } else {
                1.055 * linear.powf(1.0 / 2.4) - 0.055
            };
            (encoded * 255.0).round() as u8
        })
        .collect()
});

impl ImageBuffer {
    fn check_stretch(&self, stretch: Option<&DisplayStretch>) -> Result<(), ImageError> {
        match stretch {
            Some(stretch) if stretch.channels.len() != self.channel_count() => {
                Err(ImageError::StretchChannelCount {
                    expected: self.channel_count(),
                    actual: stretch.channels.len(),
                })
            }
            _ => Ok(()),
        }
    }

    /// The image prepared for a display surface, independent of the platform's image type: interleaved Float32
    /// components, clamped to 0...1, NaN shown as 0. Mono has one component per pixel; RGB has four, the fourth set
    /// to 1 (opaque / skipped alpha). With a `stretch` (display only: export passes none) each value goes through its
    /// channel's transfer function; the image itself is not modified. The stretch must have one entry per channel.
    pub fn display_components(
        &self,
        stretch: Option<&DisplayStretch>,
    ) -> Result<DisplayComponents, ImageError> {
        self.check_stretch(stretch)?;
        let components_per_pixel = if self.channel_count() == 1 { 1 } else { 4 };
        let mut components = vec![1.0_f32; self.pixels_per_channel() * components_per_pixel];
        for channel in 0..self.channel_count() {
            let plane = &self.pixels()[self.channel_range(channel)];
            let curve = stretch.map(|stretch| stretch.channels[channel]);
            for (index, &value) in plane.iter().enumerate() {
                // NaN (no data, e.g. the uncovered border of an aligned stack) shows as black.
                components[index * components_per_pixel + channel] = if value.is_nan() {
                    0.0
                } else {
                    match curve {
                        Some(curve) => curve.apply(value),
                        None => value.clamp(0.0, 1.0),
                    }
                };
            }
        }
        Ok(DisplayComponents {
            components,
            components_per_pixel,
        })
    }

    /// The image as 8-bit sRGB for a display surface: interleaved R, G, B, A with A = 255. Each value goes through
    /// the optional `stretch`, is clamped to 0...1 (NaN becomes 0) and sRGB-encoded, which is how the canvas shows its
    /// linear float image, so both look the same. A mono image fills all three color bytes.
    ///
    /// Compared with `display_components` this needs one byte per component instead of four and no intermediate float
    /// array, which is what a large region of a big image can afford.
    pub fn display_rgba8(&self, stretch: Option<&DisplayStretch>) -> Result<Vec<u8>, ImageError> {
        self.check_stretch(stretch)?;
        let table = &*SRGB_ENCODING_TABLE;
        let last = (table.len() - 1) as f32;
        let mut bytes = vec![255_u8; self.pixels_per_channel() * 4];
        for channel in 0..self.channel_count() {
            let plane = &self.pixels()[self.channel_range(channel)];
            let curve = stretch.map(|stretch| stretch.channels[channel]);
            for (index, &raw) in plane.iter().enumerate() {
                let value = if raw.is_nan() {
                    0.0
                } else {
                    match curve {
                        Some(curve) => curve.apply(raw),
                        None => raw.clamp(0.0, 1.0),
                    }
                };
                let encoded = table[((value * last + 0.5) as usize).min(table.len() - 1)];
                if self.channel_count() == 1 {
                    // A mono image writes channel 0 into all three color bytes.
                    bytes[index * 4..index * 4 + 3].fill(encoded);
                } else {
                    bytes[index * 4 + channel] = encoded;
                }
            }
        }
        Ok(bytes)
    }
}
