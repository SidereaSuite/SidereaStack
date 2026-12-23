//! Swift: `ImageBuffer`, the one pixel format.

use std::ops::Range;

use crate::error::ImageError;
use crate::metadata::ImageMetadata;

/// A linear Float32 image: the single pixel format every module and every file format works on.
///
/// Layout is planar: all pixels of channel 0 row by row (top row first), then channel 1, and so on. Values are
/// nominally in 0...1, but intermediate results may leave that range; only display and export clamp. `metadata` rides
/// along: operations that start from a clone of the image pass it on unchanged.
///
/// The size and the number of pixel values cannot disagree: width, height, channel count and the pixel vector are only
/// set together by the constructors, and `pixels_mut` gives access to the values, not to the length.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageBuffer {
    width: usize,
    height: usize,
    /// 1 for mono, 3 for RGB.
    channel_count: usize,
    pixels: Vec<f32>,
    pub metadata: ImageMetadata,
}

/// `width * height * channel_count` after checking that all three describe an image.
fn value_count(width: usize, height: usize, channel_count: usize) -> Result<usize, ImageError> {
    if width == 0 || height == 0 {
        return Err(ImageError::EmptyImage { width, height });
    }
    if channel_count != 1 && channel_count != 3 {
        return Err(ImageError::UnsupportedChannelCount(channel_count));
    }
    width
        .checked_mul(height)
        .and_then(|pixels| pixels.checked_mul(channel_count))
        .ok_or(ImageError::TooLarge {
            width,
            height,
            channel_count,
        })
}

impl ImageBuffer {
    /// An image from planar pixel values with empty metadata. An error if width or height is 0, the channel count is
    /// not 1 or 3, or `pixels` does not hold exactly `width * height * channel_count` values.
    pub fn new(
        width: usize,
        height: usize,
        channel_count: usize,
        pixels: Vec<f32>,
    ) -> Result<ImageBuffer, ImageError> {
        let expected = value_count(width, height, channel_count)?;
        if pixels.len() != expected {
            return Err(ImageError::SizeMismatch {
                expected,
                actual: pixels.len(),
            });
        }
        Ok(ImageBuffer {
            width,
            height,
            channel_count,
            pixels,
            metadata: ImageMetadata::default(),
        })
    }

    /// An image with every value set to `value` (Swift: `init(repeating:)`).
    pub fn filled(
        width: usize,
        height: usize,
        channel_count: usize,
        value: f32,
    ) -> Result<ImageBuffer, ImageError> {
        let count = value_count(width, height, channel_count)?;
        ImageBuffer::new(width, height, channel_count, vec![value; count])
    }

    /// The same image with `metadata` instead of its own.
    pub fn with_metadata(mut self, metadata: ImageMetadata) -> ImageBuffer {
        self.metadata = metadata;
        self
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    /// 1 for mono, 3 for RGB.
    pub fn channel_count(&self) -> usize {
        self.channel_count
    }

    /// All values, planar.
    pub fn pixels(&self) -> &[f32] {
        &self.pixels
    }

    /// All values for changing, not for resizing.
    pub fn pixels_mut(&mut self) -> &mut [f32] {
        &mut self.pixels
    }

    pub fn into_pixels(self) -> Vec<f32> {
        self.pixels
    }

    pub fn pixels_per_channel(&self) -> usize {
        self.width * self.height
    }

    /// The range of `pixels` that holds one channel.
    pub fn channel_range(&self, channel: usize) -> Range<usize> {
        let start = channel * self.pixels_per_channel();
        start..start + self.pixels_per_channel()
    }

    /// The values of one channel, `None` for a channel the image does not have.
    pub fn channel(&self, channel: usize) -> Option<&[f32]> {
        (channel < self.channel_count).then(|| &self.pixels[self.channel_range(channel)])
    }

    /// A copy shrunk by the smallest whole factor that brings the longer side to `max_dimension` or below: every
    /// output pixel is the plain average of a factor x factor box (edge boxes average what exists). Aspect ratio and
    /// channel layout are kept; an image that already fits is returned unchanged. A mono image with a `bayer_pattern`
    /// keeps its mosaic: whole 2x2 cells are picked instead of averaged.
    pub fn downsampled(&self, max_dimension: usize) -> Result<ImageBuffer, ImageError> {
        if max_dimension == 0 {
            return Err(ImageError::ZeroParameter("max_dimension"));
        }
        let longest = self.width.max(self.height);
        if longest <= max_dimension {
            return Ok(self.clone());
        }
        self.downsampled_by(longest.div_ceil(max_dimension))
    }

    /// A copy shrunk by exactly `factor` (see [`ImageBuffer::downsampled`]); a factor of 1 returns the image unchanged.
    /// The world coordinates are binned along, or removed when there are none to follow.
    pub fn downsampled_by(&self, factor: usize) -> Result<ImageBuffer, ImageError> {
        if factor == 0 {
            return Err(ImageError::ZeroParameter("factor"));
        }
        if factor == 1 {
            return Ok(self.clone());
        }
        let new_width = self.width.div_ceil(factor);
        let new_height = self.height.div_ceil(factor);

        let mut result = ImageBuffer::filled(new_width, new_height, self.channel_count, 0.0)?;
        result.metadata = self.metadata.clone();
        match self
            .metadata
            .wcs
            .as_ref()
            .and_then(|wcs| wcs.binned(factor))
        {
            Some(wcs) => result.metadata.wcs = Some(wcs),
            None => result.metadata.remove_world_coordinates(),
        }

        if self.metadata.bayer_pattern.is_some() && self.channel_count == 1 {
            // Averaging a Bayer mosaic mixes its colors. Pick whole 2x2 cells instead, so the result is still a
            // mosaic with the same pattern (aliased, which is fine for a preview).
            let source = |position: usize, limit: usize| {
                let index = (position / 2) * 2 * factor + position % 2;
                if index < limit {
                    index
                } else {
                    index.saturating_sub(2).min(limit - 1)
                }
            };
            for y in 0..new_height {
                let row = source(y, self.height) * self.width;
                for x in 0..new_width {
                    result.pixels[y * new_width + x] = self.pixels[row + source(x, self.width)];
                }
            }
            return Ok(result);
        }

        for channel in 0..self.channel_count {
            let plane = &self.pixels[self.channel_range(channel)];
            let target = channel * new_width * new_height;
            for y in 0..new_height {
                let rows = (y * factor)..((y + 1) * factor).min(self.height);
                for x in 0..new_width {
                    let columns = (x * factor)..((x + 1) * factor).min(self.width);
                    let mut sum: f32 = 0.0;
                    for row in rows.clone() {
                        let start = row * self.width;
                        for &value in &plane[start + columns.start..start + columns.end] {
                            sum += value;
                        }
                    }
                    result.pixels[target + y * new_width + x] =
                        sum / (rows.len() * columns.len()) as f32;
                }
            }
        }
        Ok(result)
    }
}
