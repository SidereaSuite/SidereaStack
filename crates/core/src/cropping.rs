//! Swift: `Cropping.swift`.

use crate::error::ImageError;
use crate::image_buffer::ImageBuffer;

impl ImageBuffer {
    /// A copy of the `width` x `height` pixels whose top-left corner is at (`x`, `y`), in every channel. A Bayer mosaic
    /// keeps its pattern, seen from the new top-left pixel (an odd `x` or `y` swaps the cell's columns or rows). The world
    /// coordinates follow the cut (or go, with the raw cards of a projection that cannot be read: another projection
    /// cannot follow a crop); the rest of the metadata is kept.
    ///
    /// An error if the rectangle is empty or does not lie inside the image (the Swift core stops the program there).
    pub fn cropped(
        &self,
        x: usize,
        y: usize,
        width: usize,
        height: usize,
    ) -> Result<ImageBuffer, ImageError> {
        let fits = |start: usize, length: usize, limit: usize| {
            length > 0 && start.checked_add(length).is_some_and(|end| end <= limit)
        };
        if !fits(x, width, self.width()) || !fits(y, height, self.height()) {
            return Err(ImageError::CropOutsideImage);
        }
        let source = self.pixels();
        let plane = self.pixels_per_channel();
        let mut pixels = Vec::with_capacity(width * height * self.channel_count());
        for channel in 0..self.channel_count() {
            for row in 0..height {
                let start = channel * plane + (y + row) * self.width() + x;
                pixels.extend_from_slice(&source[start..start + width]);
            }
        }
        let mut result = ImageBuffer::new(width, height, self.channel_count(), pixels)?
            .with_metadata(self.metadata.clone());
        if let Some(pattern) = self.metadata.bayer_pattern {
            result.metadata.bayer_pattern = Some(pattern.shifted(x as i64, y as i64));
        }
        match &self.metadata.wcs {
            Some(wcs) => result.metadata.wcs = Some(wcs.cropped(x, y)),
            None => result.metadata.remove_world_coordinates(),
        }
        Ok(result)
    }
}
