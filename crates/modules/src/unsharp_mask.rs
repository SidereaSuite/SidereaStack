//! Swift: `UnsharpMaskModule`.

// `!(a > b)` is not `a <= b` for NaN: a NaN amount means no sharpening, as in Swift's `guard amount > 0`.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use crate::l10n::tr;
use stack_core::{
    ImageBuffer, ModuleCategory, ModuleError, ParameterDescriptor, ParameterValues,
    ProcessingModule,
};

const RADIUS: &str = "radius";
const AMOUNT: &str = "amount";
const THRESHOLD: &str = "threshold";

/// Sharpens by adding back the fine detail: each channel is blurred with a Gaussian, the difference between the pixel and
/// its blur is the detail the blur removed, and a multiple of it is added to the pixel. The classic unsharp mask of
/// photographic darkrooms and image editors:
///
/// ```text
/// result = pixel + amount * gain(|pixel - blurred|) * (pixel - blurred)
/// ```
///
/// The *radius* is the sigma of the Gaussian and decides how large a structure counts as detail; the *amount* is how much
/// of it is added back. The *threshold* keeps noise from being lifted together with the detail: differences below it are
/// left alone, differences above twice the threshold are amplified in full, and in between the gain rises smoothly
/// (smoothstep, `gain = s^2 (3 - 2s)` with `s = (|d| - t) / t` clamped to 0...1), so there is no visible step in the result
/// where the noise crosses the threshold. A threshold of 0 amplifies every difference.
///
/// Values are not clamped, so the result may leave 0...1 next to bright edges (the overshoot of the sharpening); only
/// display and export clamp. Pixels without data (NaN) stay without data and are left out of their neighbours' blur.
pub struct UnsharpMaskModule {
    parameters: Vec<ParameterDescriptor>,
}

impl UnsharpMaskModule {
    pub const ID: &'static str = "builtin.unsharp-mask";

    pub fn new() -> UnsharpMaskModule {
        UnsharpMaskModule {
            parameters: vec![
                ParameterDescriptor::number(RADIUS, "Radius", 0.3, 20.0, 1.5)
                    .logarithmic()
                    .pixels(),
                ParameterDescriptor::number(AMOUNT, "Amount", 0.0, 3.0, 0.8),
                ParameterDescriptor::number(THRESHOLD, "Threshold", 0.0, 0.1, 0.0).step(0.001),
            ],
        }
    }
}

impl Default for UnsharpMaskModule {
    fn default() -> UnsharpMaskModule {
        UnsharpMaskModule::new()
    }
}

impl ProcessingModule for UnsharpMaskModule {
    fn id(&self) -> &str {
        Self::ID
    }

    fn name(&self) -> &str {
        "Unsharp Mask"
    }

    fn category(&self) -> ModuleCategory {
        ModuleCategory::Detail
    }

    fn icon(&self) -> &str {
        "eye"
    }

    fn parameters(&self) -> &[ParameterDescriptor] {
        &self.parameters
    }

    fn apply(
        &self,
        image: &ImageBuffer,
        parameters: &ParameterValues,
    ) -> Result<ImageBuffer, ModuleError> {
        // Sharpening a Bayer mosaic would exaggerate the difference between neighbouring pixels of different colors.
        if image.channel_count() == 1 && image.metadata.bayer_pattern.is_some() {
            return Err(ModuleError::InvalidParameter {
                id: RADIUS.to_string(),
                reason: tr(
                    "The image is an undebayered mosaic; sharpening would exaggerate its color pattern. Debayer it first.",
                ),
            });
        }
        let radius = parameters.number(RADIUS)?;
        let amount = parameters.number(AMOUNT)? as f32;
        let threshold = parameters.number(THRESHOLD)? as f32;
        if !(amount > 0.0) {
            return Ok(image.clone());
        }

        let blurred = image.gaussian_blurred(radius);
        let mut result = image.clone();
        for (pixel, &blur) in result.pixels_mut().iter_mut().zip(blurred.pixels()) {
            let difference: f32 = *pixel - blur;
            let mut gain: f32 = 1.0;
            if threshold > 0.0 {
                let ramp = ((difference.abs() - threshold) / threshold).clamp(0.0, 1.0);
                gain = ramp * ramp * (3.0 - 2.0 * ramp);
            }
            *pixel += amount * gain * difference;
        }
        Ok(result)
    }
}
