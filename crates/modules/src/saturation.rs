//! Swift: `SaturationModule`.

use crate::l10n::tr;
use stack_core::{
    ImageBuffer, ModuleCategory, ModuleError, ParameterDescriptor, ParameterValues,
    ProcessingModule,
};

const SATURATION: &str = "saturation";
const BACKGROUND_PROTECTION: &str = "backgroundProtection";

/// Changes the color saturation of a stretched RGB image and keeps the brightness of every pixel.
///
/// The luminance of a pixel is the mean of its channels, `L = (R + G + B) / 3`, the same definition the noise reduction
/// uses. Each channel moves along the line through the gray value `L`: `c' = L + s * (c - L)`. A factor of 1 changes
/// nothing, 0 turns the pixel into the gray `L`, and 2 doubles every channel's distance to gray. The mean of the new
/// channels is `L` again, so the luminance does not change.
///
/// Noise in the dark background is mostly colored, so boosting saturation also boosts the color noise. *Background
/// protection* weakens the boost where the pixel is dark: the effective factor is `s_eff = 1 + (s - 1) * w(L)`, with
/// the weight `w` rising from 0 at `L = 0` to 1 at the knee `0.5 * protection` along a smoothstep curve (`t = L / knee`,
/// `w = t^2 (3 - 2t)`, 1 above the knee). With protection 0 the weight is 1 everywhere. The weight applies to
/// reductions of saturation (`s < 1`) in the same way, so dark pixels keep more of their color then.
///
/// Sources: saturation as interpolation towards and extrapolation away from the gray image, P. Haeberli & D. Voorhies,
/// "Image Processing by Linear Interpolation and Extrapolation", IRIS Universe 28 (Silicon Graphics, 1994), here with
/// the plain channel mean as gray; the smoothstep curve as defined in the Khronos OpenGL Shading Language
/// specification (`smoothstep`).
///
/// Values are not clamped: a strong boost can push a channel below 0 or above 1. Only display and export clamp.
/// A pixel with no data in any channel is left as it is.
pub struct SaturationModule {
    parameters: Vec<ParameterDescriptor>,
}

impl SaturationModule {
    pub const ID: &'static str = "builtin.saturation";

    /// The knee of the protection curve in luminance, per unit of protection.
    const KNEE_PER_PROTECTION: f32 = 0.5;

    pub fn new() -> SaturationModule {
        SaturationModule {
            parameters: vec![
                ParameterDescriptor::number(SATURATION, "Saturation", 0.0, 3.0, 1.0),
                ParameterDescriptor::number(
                    BACKGROUND_PROTECTION,
                    "Background protection",
                    0.0,
                    1.0,
                    0.0,
                ),
            ],
        }
    }
}

impl Default for SaturationModule {
    fn default() -> SaturationModule {
        SaturationModule::new()
    }
}

impl ProcessingModule for SaturationModule {
    fn id(&self) -> &str {
        Self::ID
    }

    fn name(&self) -> &str {
        "Saturation"
    }

    fn category(&self) -> ModuleCategory {
        ModuleCategory::Color
    }

    fn icon(&self) -> &str {
        "sliders"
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
                id: SATURATION.to_string(),
                reason: tr(
                    "Saturation needs a color image. If this is an undebayered mosaic, debayer it first.",
                ),
            });
        }
        let saturation = parameters.number(SATURATION)? as f32;
        let knee = parameters.number(BACKGROUND_PROTECTION)? as f32 * Self::KNEE_PER_PROTECTION;
        let count = image.pixels_per_channel();
        let source = image.pixels();

        let mut result = image.clone();
        let pixels = result.pixels_mut();
        for index in 0..count {
            let r = source[index];
            let g = source[count + index];
            let b = source[2 * count + index];
            let luminance = (r + g + b) / 3.0;
            // Any NaN channel makes the luminance NaN: the pixel stays as it is.
            if luminance.is_nan() {
                continue;
            }

            let mut factor = saturation;
            if knee > 0.0 {
                let t = (luminance / knee).clamp(0.0, 1.0);
                factor = 1.0 + (saturation - 1.0) * (t * t * (3.0 - 2.0 * t));
            }
            // A factor of exactly 1 would only add rounding noise: leave the pixel bit-identical.
            if factor == 1.0 {
                continue;
            }

            pixels[index] = luminance + factor * (r - luminance);
            pixels[count + index] = luminance + factor * (g - luminance);
            pixels[2 * count + index] = luminance + factor * (b - luminance);
        }
        Ok(result)
    }
}
