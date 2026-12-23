//! Swift: `RecombineStarsModule`.

// `!(a > b)` is not `a <= b` for NaN: a NaN strength means no effect, as in Swift's `guard strength > 0`.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use crate::l10n::{tr, trf};
use stack_core::{
    ImageBuffer, ModuleCategory, ModuleError, ParameterDescriptor, ParameterOption,
    ParameterValues, ProcessingModule,
};

const IMAGE: &str = "image";
const BLEND: &str = "blend";
const STRENGTH: &str = "strength";
const SCREEN: &str = "screen";
const ADD: &str = "add";

/// Puts a star image back into the active, starless image: the second half of the round trip that starts with Remove Stars.
/// Remove Stars leaves the stars in a window of their own; once the nebula and the stars are edited, this step adds the
/// stars again.
///
/// With `a` the active pixel, `b` the star pixel, and the blend `f(a, b)` of the chosen mode, per sample:
///
/// ```text
/// result = a + Strength * (f(a, b) - a)
/// ```
///
/// - *Screen* (default): `f = 1 - (1 - a)(1 - b)`. Bright stars lift a bright background less than a dark one, and the
///   result of two values in 0...1 stays in 0...1, so a stretched star image does not burn out the nebula.
/// - *Add*: `f = a + b`. The light of the stars is added as it is, the inverse of `stars = original - starless` of Remove
///   Stars: on the linear pair it gives back the original. Values above 1 are not clipped here; only the display and the
///   export clamp.
///
/// Strength 0 changes nothing (the image is returned as it is); 1 is the full effect. Both images need the same size, or
/// the module refuses with a message; it does not resize. A single-channel star image is applied to every channel of a
/// color image; a color star image cannot go onto a single-channel image. A sample that is NaN (no data) in either image
/// stays as it is in the active image. The result keeps the active image's file information.
///
/// The star image arrives through [`ParameterValues::resolved_image`]; the app resolves the user's choice before the module
/// runs, the module itself reads no document.
pub struct RecombineStarsModule {
    parameters: Vec<ParameterDescriptor>,
}

impl RecombineStarsModule {
    pub const ID: &'static str = "builtin.star-recombine";

    pub fn new() -> RecombineStarsModule {
        RecombineStarsModule {
            parameters: vec![
                ParameterDescriptor::image(IMAGE, "Star image"),
                ParameterDescriptor::choice(
                    BLEND,
                    "Blend mode",
                    vec![
                        ParameterOption::new(SCREEN, "Screen"),
                        ParameterOption::new(ADD, "Add"),
                    ],
                    SCREEN,
                ),
                ParameterDescriptor::number(STRENGTH, "Strength", 0.0, 1.0, 1.0),
            ],
        }
    }
}

impl Default for RecombineStarsModule {
    fn default() -> RecombineStarsModule {
        RecombineStarsModule::new()
    }
}

impl ProcessingModule for RecombineStarsModule {
    fn id(&self) -> &str {
        Self::ID
    }

    fn name(&self) -> &str {
        "Recombine Stars"
    }

    fn category(&self) -> ModuleCategory {
        ModuleCategory::Detail
    }

    fn icon(&self) -> &str {
        "star-plus"
    }

    fn parameters(&self) -> &[ParameterDescriptor] {
        &self.parameters
    }

    fn apply(
        &self,
        image: &ImageBuffer,
        parameters: &ParameterValues,
    ) -> Result<ImageBuffer, ModuleError> {
        let Some(stars) = parameters.resolved_image(IMAGE) else {
            return Err(ModuleError::InvalidParameter {
                id: IMAGE.to_string(),
                reason: tr("Choose the open image that holds the stars."),
            });
        };
        if stars.width() != image.width() || stars.height() != image.height() {
            return Err(ModuleError::InvalidParameter {
                id: IMAGE.to_string(),
                reason: trf(
                    "The star image differs in size (%lld × %lld instead of %lld × %lld). Use the stars of this image, or an edit of them that kept the size.",
                    &[
                        &stars.width(),
                        &stars.height(),
                        &image.width(),
                        &image.height(),
                    ],
                ),
            });
        }
        if stars.channel_count() != image.channel_count() && stars.channel_count() != 1 {
            return Err(ModuleError::InvalidParameter {
                id: IMAGE.to_string(),
                reason: tr(
                    "The star image is a color image, but this image is not. A single-channel star image fits a color image, not the other way round.",
                ),
            });
        }
        let strength = parameters.number(STRENGTH)? as f32;
        if !(strength > 0.0) {
            return Ok(image.clone());
        }
        let screen = parameters.choice(BLEND)? != ADD;
        let mut result = image.clone();
        let plane = image.pixels_per_channel();
        // A single-channel star image is read for every channel of the active image.
        let star_planes = if stars.channel_count() == 1 { 0 } else { plane };
        for channel in 0..image.channel_count() {
            let target = channel * plane;
            let source = channel * star_planes;
            for index in 0..plane {
                let a = image.pixels()[target + index];
                let b = stars.pixels()[source + index];
                if a.is_nan() || b.is_nan() {
                    continue;
                }
                let blended = if screen {
                    1.0 - (1.0 - a) * (1.0 - b)
                } else {
                    a + b
                };
                result.pixels_mut()[target + index] = a + strength * (blended - a);
            }
        }
        Ok(result)
    }
}
