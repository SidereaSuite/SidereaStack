//! Swift: `ImageBlending.swift` (`ImageBuffer.mixed(with:amount:)`, `replacingLuminance(with:amount:)`).

use crate::{ImageBuffer, ImageError};

impl ImageBuffer {
    /// Rec. 709 luminance weights (ITU-R BT.709) for red, green and blue.
    pub const LUMINANCE_WEIGHTS: (f32, f32, f32) = (0.2126, 0.7152, 0.0722);

    /// A pixel whose luminance is not above this has no usable color to scale; it turns gray instead.
    pub const MINIMUM_COLOR_LUMINANCE: f32 = 1e-4;

    fn same_layout_as(&self, other: &ImageBuffer) -> bool {
        self.width() == other.width()
            && self.height() == other.height()
            && self.channel_count() == other.channel_count()
    }

    /// Linear blend with `other`: `(1 - amount) * self + amount * other`, sample by sample. Both images need the same
    /// size and channel count. A sample that is NaN in either image stays as it is in `self`. An `amount` of 0 returns
    /// `self` unchanged.
    pub fn mixed(&self, other: &ImageBuffer, amount: f32) -> Result<ImageBuffer, ImageError> {
        if !self.same_layout_as(other) {
            return Err(ImageError::LayoutMismatch);
        }
        let mut result = self.clone();
        if amount == 0.0 {
            return Ok(result);
        }
        for ((value, &a), &b) in result
            .pixels_mut()
            .iter_mut()
            .zip(self.pixels())
            .zip(other.pixels())
        {
            if a.is_nan() || b.is_nan() {
                continue;
            }
            *value = (1.0 - amount) * a + amount * b;
        }
        Ok(result)
    }

    /// Replaces the luminance of this color image with that of `luminance_source`, keeping each pixel's chromaticity.
    /// Both images need three channels and the same size.
    ///
    /// The luminance of a pixel is `L = 0.2126 R + 0.7152 G + 0.0722 B` (Rec. 709 weights, applied to the channels as
    /// they are, so the images should be stretched already). With `L_c` of this image and `L_s` of the source the target
    /// is `L_t = L_c + amount * (L_s - L_c)`, and the pixel is scaled by `L_t / L_c`: all three channels by one factor,
    /// so the ratios between them (the color) stay and the luminance becomes `L_t`. Where `L_c` is at or below
    /// `MINIMUM_COLOR_LUMINANCE` there is no color to keep; the pixel becomes the gray `L_t` instead (which has luminance
    /// `L_t`, the weights sum to 1). An `amount` of 0 returns `self` unchanged. A pixel with NaN in any channel of either
    /// image stays as it is. Values are not clamped.
    pub fn replacing_luminance(
        &self,
        luminance_source: &ImageBuffer,
        amount: f32,
    ) -> Result<ImageBuffer, ImageError> {
        if self.channel_count() != 3 {
            return Err(ImageError::NeedsColorImage);
        }
        if !self.same_layout_as(luminance_source) {
            return Err(ImageError::LayoutMismatch);
        }
        let mut result = self.clone();
        if amount == 0.0 {
            return Ok(result);
        }
        let weights = Self::LUMINANCE_WEIGHTS;
        let count = self.pixels_per_channel();
        let own_pixels = self.pixels();
        let other_pixels = luminance_source.pixels();
        let pixels = result.pixels_mut();
        for index in 0..count {
            let (r, g, b) = (
                own_pixels[index],
                own_pixels[count + index],
                own_pixels[2 * count + index],
            );
            let own = weights.0 * r + weights.1 * g + weights.2 * b;
            let source = weights.0 * other_pixels[index]
                + weights.1 * other_pixels[count + index]
                + weights.2 * other_pixels[2 * count + index];
            if own.is_nan() || source.is_nan() {
                continue;
            }
            let target = own + amount * (source - own);
            if own > Self::MINIMUM_COLOR_LUMINANCE {
                let factor = target / own;
                pixels[index] = r * factor;
                pixels[count + index] = g * factor;
                pixels[2 * count + index] = b * factor;
            } else {
                pixels[index] = target;
                pixels[count + index] = target;
                pixels[2 * count + index] = target;
            }
        }
        Ok(result)
    }
}
