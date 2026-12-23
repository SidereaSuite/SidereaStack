//! Swift: `RemoveStarsModule`.

// `!(a > b)` is not `a <= b` for NaN: a NaN strength means no effect, as in Swift's `guard strength > 0`.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use crate::l10n::tr;
use stack_core::{
    CompanionImage, ImageBuffer, ModuleCategory, ModuleError, ParameterDescriptor, ParameterValues,
    ProcessingModule, StarDetector, StarRemoval,
};

const STRENGTH: &str = "strength";
const MASK_GROWTH: &str = "maskGrowth";
const INCLUDE_LARGE: &str = "includeLarge";

/// Separates the stars from the rest of the picture: the step leaves the starless image in the image it runs on, and hands
/// the stars over as a second image ([`ProcessingModule::companion`]), so everything but the stars can be edited and the
/// stars on their own later.
///
/// 1. **Find the stars** with `StarDetector` on the image as it is (an RGB image by the mean of its channels, so all
///    channels share one mask), a little more sensitive than for alignment and tolerant of close pairs, and keep what
///    looks like a star ([`StarRemoval::removable`]: nebula knots are not). Saturated stars with a halo are only found
///    with *Include large stars*: such a group is covered by a disc of its own area.
/// 2. **Mask** every star with a disc of `1.5 * FWHM + Mask growth`, feathered (`StarMask`).
/// 3. **Fill** the masked pixels from their surroundings by multi-scale normalized convolution with the starlet's
///    smoothing, plus the grain of the surrounding sky ([`StarRemoval`] explains the method and cites it).
/// 4. **Blend** `starless = pixel + Strength * mask * (fill - pixel)`; away from the stars the pixel is bit for bit as it
///    was.
///
/// The stars are `max(original - starless, 0)`, with the metadata of the original. The step runs through a mask like any
/// other: the companion is made from the image before the step and its masked result, so the stars image holds exactly
/// what the step took away. Works on linear and stretched data, mono and RGB; pixels without data stay without data.
pub struct RemoveStarsModule {
    parameters: Vec<ParameterDescriptor>,
}

impl RemoveStarsModule {
    pub const ID: &'static str = "builtin.remove-stars";

    pub fn new() -> RemoveStarsModule {
        RemoveStarsModule {
            parameters: vec![
                ParameterDescriptor::number(STRENGTH, "Strength", 0.0, 1.0, 1.0),
                ParameterDescriptor::number(MASK_GROWTH, "Mask growth", 0.0, 20.0, 3.0)
                    .step(1.0)
                    .pixels(),
                ParameterDescriptor::toggle(INCLUDE_LARGE, "Include large stars", false),
            ],
        }
    }
}

impl Default for RemoveStarsModule {
    fn default() -> RemoveStarsModule {
        RemoveStarsModule::new()
    }
}

impl ProcessingModule for RemoveStarsModule {
    fn id(&self) -> &str {
        Self::ID
    }

    fn name(&self) -> &str {
        "Remove Stars"
    }

    fn category(&self) -> ModuleCategory {
        ModuleCategory::Detail
    }

    fn icon(&self) -> &str {
        "star-off"
    }

    fn parameters(&self) -> &[ParameterDescriptor] {
        &self.parameters
    }

    fn apply(
        &self,
        image: &ImageBuffer,
        parameters: &ParameterValues,
    ) -> Result<ImageBuffer, ModuleError> {
        // Smoothing a Bayer mosaic would mix the pixels of different colors.
        if image.channel_count() == 1 && image.metadata.bayer_pattern.is_some() {
            return Err(ModuleError::InvalidParameter {
                id: STRENGTH.to_string(),
                reason: tr(
                    "The image is an undebayered mosaic; removing stars would mix its colors. Debayer it first.",
                ),
            });
        }
        let strength = parameters.number(STRENGTH)? as f32;
        if !(strength > 0.0) {
            return Ok(image.clone());
        }
        let growth = parameters.number(MASK_GROWTH)?;
        let detector = StarDetector {
            detection_sigma: 4.0,
            max_stars: 20_000,
            max_elongation: 5.0,
            include_large_stars: parameters.bool(INCLUDE_LARGE)?,
            ..StarDetector::default()
        };
        let stars = StarRemoval::removable(&detector.detect(image));
        Ok(StarRemoval::starless(image, &stars, growth, strength))
    }

    fn companion(
        &self,
        input: &ImageBuffer,
        result: &ImageBuffer,
        _parameters: &ParameterValues,
    ) -> Option<CompanionImage> {
        if result.width() != input.width()
            || result.height() != input.height()
            || result.channel_count() != input.channel_count()
        {
            return None;
        }
        let stars = StarRemoval::stars(input, result).ok()?;
        // Nothing was taken away (no star found, strength 0): an all-black image would only be in the way.
        if !stars.pixels().iter().any(|&value| value > 0.0) {
            return None;
        }
        Some(CompanionImage {
            image: stars,
            title_suffix: "Stars".to_string(),
        })
    }
}
