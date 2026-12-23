//! Swift: `GreenRemovalModule`.

use crate::l10n::tr;
use stack_core::{
    ImageBuffer, ModuleCategory, ModuleError, ParameterDescriptor, ParameterOption,
    ParameterValues, ProcessingModule,
};

const METHOD: &str = "method";
const STRENGTH: &str = "strength";
const AVERAGE: &str = "average";
const MAXIMUM: &str = "maximum";

/// Removes a green cast by neutral clamping: where a pixel is greener than a neutral reference built from its red and
/// blue values, the green value is pulled down to that reference. Pixels that are not too green are not touched, and
/// red and blue never change.
///
/// Two references are offered. *Average neutral* clamps green to the mean of red and blue, `G' = min(G, (R + B) / 2)`;
/// *maximum neutral* clamps it to the larger of the two, `G' = min(G, max(R, B))`, which removes less. `strength`
/// blends between the original and the clamped green, `G'' = G * (1 - strength) + G' * strength`.
///
/// A color camera has twice as many green as red or blue pixels and no real astronomical source is green, so a green
/// excess in a color image is noise or a cast, not signal. Neutral clamping is a common technique in astronomical image
/// processing without a published paper of its own; the two formulas above are the whole method.
///
/// A pixel with no data in red or blue has no reference and stays as it is; a pixel with no data in green stays without
/// data.
pub struct GreenRemovalModule {
    parameters: Vec<ParameterDescriptor>,
}

impl GreenRemovalModule {
    pub const ID: &'static str = "builtin.green-removal";

    pub fn new() -> GreenRemovalModule {
        GreenRemovalModule {
            parameters: vec![
                ParameterDescriptor::choice(
                    METHOD,
                    "Method",
                    vec![
                        ParameterOption::new(AVERAGE, "Average neutral"),
                        ParameterOption::new(MAXIMUM, "Maximum neutral"),
                    ],
                    AVERAGE,
                ),
                ParameterDescriptor::number(STRENGTH, "Strength", 0.0, 1.0, 1.0),
            ],
        }
    }
}

impl Default for GreenRemovalModule {
    fn default() -> GreenRemovalModule {
        GreenRemovalModule::new()
    }
}

impl ProcessingModule for GreenRemovalModule {
    fn id(&self) -> &str {
        Self::ID
    }

    fn name(&self) -> &str {
        "Green Removal"
    }

    fn category(&self) -> ModuleCategory {
        ModuleCategory::Color
    }

    fn icon(&self) -> &str {
        "sat"
    }

    fn parameters(&self) -> &[ParameterDescriptor] {
        &self.parameters
    }

    fn apply(
        &self,
        image: &ImageBuffer,
        parameters: &ParameterValues,
    ) -> Result<ImageBuffer, ModuleError> {
        if image.channel_count() != 3 {
            return Err(ModuleError::InvalidParameter {
                id: METHOD.to_string(),
                reason: tr(
                    "Green removal needs a color image. If this is an undebayered mosaic, debayer it first.",
                ),
            });
        }
        let use_maximum = parameters.choice(METHOD)? == MAXIMUM;
        let strength = parameters.number(STRENGTH)? as f32;
        let count = image.pixels_per_channel();
        let source = image.pixels();

        let mut result = image.clone();
        let pixels = result.pixels_mut();
        for index in 0..count {
            let r = source[index];
            let g = source[count + index];
            let b = source[2 * count + index];
            // Without red or blue there is no reference (and max would silently ignore the NaN), so the pixel stays.
            if r.is_nan() || b.is_nan() {
                continue;
            }
            let reference = if use_maximum { r.max(b) } else { (r + b) / 2.0 };
            // A NaN green fails the comparison and stays NaN; a pixel that is not too green is left bit-identical.
            if g > reference {
                pixels[count + index] = g * (1.0 - strength) + reference * strength;
            }
        }
        Ok(result)
    }
}
