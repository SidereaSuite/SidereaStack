//! Swift: `MaskOverlay`, the picture that shows a step's mask on the image.

use crate::error::ImageError;

/// The tint of the overlay: `red`, `green` and `blue` in 0...1 (sRGB), `opacity` in 0...1 is the alpha of a fully protected
/// pixel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaskTint {
    pub red: f32,
    pub green: f32,
    pub blue: f32,
    pub opacity: f32,
}

/// The picture that shows a step's mask on the image: a tint laid over the parts the mask **protects**, so the user can
/// check what the step will leave alone. Display only; it never reaches a result or an export.
///
/// A mask value is how much of the step's effect applies (`result = original + mask * (processed - original)`), so the
/// protected amount of a pixel is `1 - mask`: where the mask is 1 the step works in full and the image shows untouched,
/// where it is 0 the pixel stays as it was and carries the full tint, and the ramps of a soft edge come out as gradations
/// of the tint. A mask value outside 0...1 is clamped, and NaN counts as 0: [`crate::ImageBuffer::blended`] leaves such a
/// pixel unchanged, which is what "protected" means.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaskOverlay {
    width: usize,
    height: usize,
    /// `width x height` pixels, row by row, top row first, four bytes each: red, green, blue, alpha. The colour is
    /// **premultiplied** (`red = round(tint.red * alpha)`), the form most compositors take.
    rgba: Vec<u8>,
}

fn unit(value: f32) -> f32 {
    if value > 0.0 { value.min(1.0) } else { 0.0 }
}

fn byte(value: f32) -> u8 {
    (value * 255.0).round() as u8
}

impl MaskOverlay {
    /// The overlay for `mask` (`width x height` values, row by row). Alpha is `(1 - mask) * tint.opacity`. An error for an
    /// empty image or a mask that does not cover it once.
    pub fn new(
        mask: &[f32],
        width: usize,
        height: usize,
        tint: MaskTint,
    ) -> Result<MaskOverlay, ImageError> {
        if width == 0 || height == 0 {
            return Err(ImageError::EmptyImage { width, height });
        }
        if mask.len() != width * height {
            return Err(ImageError::SizeMismatch {
                expected: width * height,
                actual: mask.len(),
            });
        }
        let opacity = unit(tint.opacity);
        let colour = [unit(tint.red), unit(tint.green), unit(tint.blue)];
        let mut rgba = vec![0_u8; width * height * 4];
        for (index, &weight) in mask.iter().enumerate() {
            // NaN is not above 0 either: no effect there, so the pixel is fully protected.
            let protected = if weight.is_nan() || weight <= 0.0 {
                1.0
            } else if weight >= 1.0 {
                0.0
            } else {
                1.0 - weight
            };
            let alpha = protected * opacity;
            if alpha <= 0.0 {
                continue;
            }
            let offset = index * 4;
            rgba[offset] = byte(colour[0] * alpha);
            rgba[offset + 1] = byte(colour[1] * alpha);
            rgba[offset + 2] = byte(colour[2] * alpha);
            rgba[offset + 3] = byte(alpha);
        }
        Ok(MaskOverlay {
            width,
            height,
            rgba,
        })
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }
}
