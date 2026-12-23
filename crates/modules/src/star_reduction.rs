//! Swift: `StarReductionModule`.

// `!(a > b)` is not `a <= b` for NaN: a NaN strength means no effect, as in Swift's `guard strength > 0`.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use crate::l10n::tr;
use stack_core::{
    ImageBuffer, ModuleCategory, ModuleError, ParameterDescriptor, ParameterValues,
    ProcessingModule, StarDetector, StarMask,
};

const STRENGTH: &str = "strength";
const MASK_GROWTH: &str = "maskGrowth";
const EROSION_SIZE: &str = "erosionSize";

/// Makes the stars smaller by grayscale erosion inside a mask that covers only the stars, so the rest of the image is not
/// touched. Erosion is the minimum filter of mathematical morphology: every pixel takes the smallest value within a disc
/// of the structuring element around it (J. Serra, "Image Analysis and Mathematical Morphology", Academic Press, 1982; R.
/// C. Gonzalez & R. E. Woods, "Digital Image Processing", chapter on morphological image processing). The profile of a
/// star falls off steadily from its center, so the minimum over a disc of radius *r* at distance *d* from the center is the
/// value at distance *d + r*: the star shrinks by about *r* pixels all around and loses height.
///
/// 1. **Find the stars** with `StarDetector` on the image as it is (an RGB image by the mean of its channels, so all
///    channels share one mask). Saturated stars with a flat top, stars that merge with a neighbour and stars touching the
///    border or a pixel without data are not detected and so stay as they are.
/// 2. **Mask**: a disc per star with radius `1.5 * FWHM + Mask growth`, feathered with a Gaussian blur (`StarMask`). The
///    mask is exactly 0 away from the stars.
/// 3. **Erode** every channel inside the mask with a disc of *Erosion size* pixels, ignoring pixels without data.
/// 4. **Blend**: `result = pixel + Strength * mask * (eroded - pixel)`. Where the mask is 0, or at a Strength of 0, the
///    pixel is not computed at all and stays bit for bit as it was.
///
/// Erosion works on linear and on stretched data alike, since it only compares values. Pixels without data (NaN) stay
/// without data and are left out of the minimum.
pub struct StarReductionModule {
    parameters: Vec<ParameterDescriptor>,
}

impl StarReductionModule {
    pub const ID: &'static str = "builtin.star-reduction";

    pub fn new() -> StarReductionModule {
        StarReductionModule {
            parameters: vec![
                ParameterDescriptor::number(STRENGTH, "Strength", 0.0, 1.0, 0.5),
                ParameterDescriptor::number(MASK_GROWTH, "Mask growth", 0.0, 10.0, 2.0)
                    .step(1.0)
                    .pixels(),
                ParameterDescriptor::number(EROSION_SIZE, "Erosion size", 1.0, 3.0, 1.0)
                    .step(1.0)
                    .pixels(),
            ],
        }
    }
}

impl Default for StarReductionModule {
    fn default() -> StarReductionModule {
        StarReductionModule::new()
    }
}

impl ProcessingModule for StarReductionModule {
    fn id(&self) -> &str {
        Self::ID
    }

    fn name(&self) -> &str {
        "Star Reduction"
    }

    fn category(&self) -> ModuleCategory {
        ModuleCategory::Detail
    }

    fn icon(&self) -> &str {
        "star"
    }

    fn parameters(&self) -> &[ParameterDescriptor] {
        &self.parameters
    }

    fn apply(
        &self,
        image: &ImageBuffer,
        parameters: &ParameterValues,
    ) -> Result<ImageBuffer, ModuleError> {
        // Eroding a Bayer mosaic would pull the pixels of one color towards the darkest neighbour of another.
        if image.channel_count() == 1 && image.metadata.bayer_pattern.is_some() {
            return Err(ModuleError::InvalidParameter {
                id: STRENGTH.to_string(),
                reason: tr(
                    "The image is an undebayered mosaic; star reduction would mix its colors. Debayer it first.",
                ),
            });
        }
        let strength = parameters.number(STRENGTH)? as f32;
        let growth = parameters.number(MASK_GROWTH)?;
        let radius = parameters.number(EROSION_SIZE)?.round() as i64;
        if !(strength > 0.0) {
            return Ok(image.clone());
        }

        let detector = StarDetector {
            max_stars: 1000,
            ..StarDetector::default()
        };
        let stars = detector.detect(image);
        if stars.is_empty() {
            return Ok(image.clone());
        }
        let (width, height) = (image.width(), image.height());
        let mask = StarMask::make(&stars, width, height, growth, StarMask::DEFAULT_SOFTNESS)
            .map_err(|error| ModuleError::InvalidParameter {
                id: MASK_GROWTH.to_string(),
                reason: error.to_string(),
            })?;

        // Offsets of the structuring element: all whole-pixel steps within the radius.
        let mut offsets: Vec<(i64, i64)> = Vec::new();
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                if dx * dx + dy * dy <= radius * radius {
                    offsets.push((dx, dy));
                }
            }
        }

        let mut result = image.clone();
        for channel in 0..image.channel_count() {
            let start = channel * image.pixels_per_channel();
            for y in 0..height {
                for x in 0..width {
                    let weight = mask[y * width + x];
                    if !(weight > 0.0) {
                        continue;
                    }
                    let original = image.pixels()[start + y * width + x];
                    if original.is_nan() {
                        continue;
                    }
                    let mut lowest = original;
                    for &(dx, dy) in &offsets {
                        let (nx, ny) = (x as i64 + dx, y as i64 + dy);
                        if nx < 0 || ny < 0 || nx >= width as i64 || ny >= height as i64 {
                            continue;
                        }
                        let neighbour = image.pixels()[start + ny as usize * width + nx as usize];
                        if neighbour < lowest {
                            lowest = neighbour;
                        }
                    }
                    result.pixels_mut()[start + y * width + x] =
                        original + strength * weight * (lowest - original);
                }
            }
        }
        Ok(result)
    }
}
