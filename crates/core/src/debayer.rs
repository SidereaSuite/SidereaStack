//! Swift: `Debayer.swift`.

use crate::error::ImageError;
use crate::image_buffer::ImageBuffer;
use crate::metadata::BayerPattern;

impl ImageBuffer {
    /// Turns a mono Bayer mosaic into a planar RGB image of the same size by bilinear interpolation.
    ///
    /// `pattern` names the 2x2 cell at this buffer's top-left pixel (see [`BayerPattern`]). Every pixel keeps its
    /// measured value in its own color; each missing color is the mean of the samples of that color in the 3x3
    /// neighbourhood, at the edges of the ones that exist. The metadata is kept, but `bayer_pattern` is cleared because
    /// the result is no mosaic any more.
    ///
    /// An error if the image is not mono (the Swift core stops the program there).
    pub fn debayered(&self, pattern: BayerPattern) -> Result<ImageBuffer, ImageError> {
        if self.channel_count() != 1 {
            return Err(ImageError::NeedsMonoImage);
        }
        // Channel (0 = R, 1 = G, 2 = B) of the cell at [row parity * 2 + column parity].
        let mut cell = [0_usize; 4];
        for (slot, letter) in cell.iter_mut().zip(pattern.as_str().bytes()) {
            *slot = match letter {
                b'r' => 0,
                b'g' => 1,
                _ => 2,
            };
        }

        let (width, height) = (self.width(), self.height());
        let per_channel = self.pixels_per_channel();
        let source = self.pixels();
        let mut pixels = vec![0.0_f32; per_channel * 3];
        for channel in 0..3 {
            let target = &mut pixels[channel * per_channel..(channel + 1) * per_channel];
            for y in 0..height {
                let row_start = y.saturating_sub(1);
                let row_end = (y + 1).min(height - 1);
                for x in 0..width {
                    let index = y * width + x;
                    if cell[(y & 1) * 2 + (x & 1)] == channel {
                        target[index] = source[index];
                        continue;
                    }
                    let column_start = x.saturating_sub(1);
                    let column_end = (x + 1).min(width - 1);
                    let mut sum = 0.0_f32;
                    let mut count = 0.0_f32;
                    for row in row_start..=row_end {
                        for column in column_start..=column_end {
                            if cell[(row & 1) * 2 + (column & 1)] == channel {
                                sum += source[row * width + column];
                                count += 1.0;
                            }
                        }
                    }
                    // Every 3x3 window of a Bayer mosaic with at least 2x2 pixels holds every color; a 1-pixel-wide
                    // image can miss one, then the pixel stays 0.
                    target[index] = if count > 0.0 { sum / count } else { 0.0 };
                }
            }
        }
        let mut result =
            ImageBuffer::new(width, height, 3, pixels)?.with_metadata(self.metadata.clone());
        result.metadata.bayer_pattern = None;
        Ok(result)
    }
}
