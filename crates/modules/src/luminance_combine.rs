//! Swift: `LuminanceCombineModule`.

use crate::l10n::{tr, trf};
use stack_core::{
    ImageBuffer, ModuleCategory, ModuleError, ParameterDescriptor, ParameterOption,
    ParameterValues, ProcessingModule,
};

const IMAGE: &str = "image";
const METHOD: &str = "method";
const AMOUNT: &str = "amount";
const LUMINANCE_COLOR: &str = "luminanceColor";
const MIX: &str = "mix";

/// Combines the active image with a second open image, for the results of one stack that came out per filter (all
/// aligned onto one reference, so they have the same size).
///
/// *Luminance + color* (default): the second image supplies the brightness, the active image keeps its color. Per pixel
/// the Rec. 709 luminance `L = 0.2126 R + 0.7152 G + 0.0722 B` of both images is taken, the target is
/// `L_c + amount * (L_s - L_c)`, and the pixel's three channels are scaled by one factor so the luminance becomes the
/// target while the ratios between the channels stay (`ImageBuffer::replacing_luminance`). It needs two color images.
/// *Mix*: `(1 - amount) * active + amount * second` per sample, for any pair of images with the same number of channels
/// (`ImageBuffer::mixed`). Amount 0 changes nothing, 1 is the full effect.
///
/// Both images must have the same size and number of channels, or the module refuses with a message; it does not
/// resize. The result keeps the active image's file information. Rec. 709: ITU-R Recommendation BT.709.
///
/// The second image arrives through `ParameterValues::resolved_image`; the app resolves the user's choice before the
/// module runs, the module itself reads no document.
pub struct LuminanceCombineModule {
    parameters: Vec<ParameterDescriptor>,
}

impl LuminanceCombineModule {
    pub const ID: &'static str = "builtin.luminance-combine";

    pub fn new() -> LuminanceCombineModule {
        LuminanceCombineModule {
            parameters: vec![
                ParameterDescriptor::image(IMAGE, "Second image"),
                ParameterDescriptor::choice(
                    METHOD,
                    "Method",
                    vec![
                        ParameterOption::new(LUMINANCE_COLOR, "Luminance + color"),
                        ParameterOption::new(MIX, "Mix"),
                    ],
                    LUMINANCE_COLOR,
                ),
                ParameterDescriptor::number(AMOUNT, "Amount", 0.0, 1.0, 1.0),
            ],
        }
    }
}

impl Default for LuminanceCombineModule {
    fn default() -> LuminanceCombineModule {
        LuminanceCombineModule::new()
    }
}

fn invalid(id: &str, reason: impl Into<String>) -> ModuleError {
    ModuleError::InvalidParameter {
        id: id.to_string(),
        reason: reason.into(),
    }
}

impl ProcessingModule for LuminanceCombineModule {
    fn id(&self) -> &str {
        Self::ID
    }

    fn name(&self) -> &str {
        "Luminance Combine"
    }

    fn category(&self) -> ModuleCategory {
        ModuleCategory::Color
    }

    fn icon(&self) -> &str {
        "layers"
    }

    fn parameters(&self) -> &[ParameterDescriptor] {
        &self.parameters
    }

    fn apply(
        &self,
        image: &ImageBuffer,
        parameters: &ParameterValues,
    ) -> Result<ImageBuffer, ModuleError> {
        let Some(other) = parameters.resolved_image(IMAGE) else {
            return Err(invalid(
                IMAGE,
                tr("Choose the open image to combine this one with."),
            ));
        };
        if other.width() != image.width() || other.height() != image.height() {
            return Err(invalid(
                IMAGE,
                trf(
                    "The images differ in size (%lld \u{d7} %lld and %lld \u{d7} %lld). Combine images of the same size, for example the results of one stack.",
                    &[
                        &image.width(),
                        &image.height(),
                        &other.width(),
                        &other.height(),
                    ],
                ),
            ));
        }
        if other.channel_count() != image.channel_count() {
            return Err(invalid(
                IMAGE,
                tr(
                    "One image is a color image and the other is not. Both need the same number of channels.",
                ),
            ));
        }
        let amount = parameters.number(AMOUNT)? as f32;
        // Size and channels are equal and checked above, so the blending cannot refuse the layout.
        let layout = |error: stack_core::ImageError| invalid(IMAGE, error.to_string());
        match parameters.choice(METHOD)? {
            LUMINANCE_COLOR => {
                if image.channel_count() != 3 {
                    return Err(invalid(
                        METHOD,
                        tr(
                            "Luminance + color needs two color images. Use Mix for single-channel images, or debayer a mosaic first.",
                        ),
                    ));
                }
                image.replacing_luminance(other, amount).map_err(layout)
            }
            _ => image.mixed(other, amount).map_err(layout),
        }
    }
}
