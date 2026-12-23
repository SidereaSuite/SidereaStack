//! Swift: `DebayerModule`.

use crate::l10n::tr;
use stack_core::{
    BayerPattern, ImageBuffer, ModuleCategory, ModuleError, ParameterDescriptor, ParameterOption,
    ParameterValues, ProcessingModule,
};

const PATTERN: &str = "pattern";

/// Option id that means "use `ImageMetadata::bayer_pattern`".
const AUTOMATIC: &str = "auto";

/// Turns a mono Bayer mosaic from a one-shot-color camera into an RGB image (bilinear interpolation, see
/// [`ImageBuffer::debayered`]). The pattern comes from the file header unless the user picks one.
pub struct DebayerModule {
    parameters: Vec<ParameterDescriptor>,
}

impl DebayerModule {
    pub const ID: &'static str = "builtin.debayer";

    pub fn new() -> DebayerModule {
        let mut options = vec![ParameterOption::new(AUTOMATIC, "From file header")];
        options.extend(
            [
                (BayerPattern::Rggb, "RGGB"),
                (BayerPattern::Bggr, "BGGR"),
                (BayerPattern::Grbg, "GRBG"),
                (BayerPattern::Gbrg, "GBRG"),
            ]
            .map(|(pattern, label)| ParameterOption::new(pattern.as_str(), label)),
        );
        DebayerModule {
            parameters: vec![ParameterDescriptor::choice(
                PATTERN,
                "Bayer pattern",
                options,
                AUTOMATIC,
            )],
        }
    }
}

impl Default for DebayerModule {
    fn default() -> DebayerModule {
        DebayerModule::new()
    }
}

impl ProcessingModule for DebayerModule {
    fn id(&self) -> &str {
        Self::ID
    }

    fn name(&self) -> &str {
        "Debayer"
    }

    fn category(&self) -> ModuleCategory {
        ModuleCategory::Calibration
    }

    fn icon(&self) -> &str {
        "grid"
    }

    /// One mosaic channel becomes three: there is no original to blend the result into.
    fn supports_mask(&self) -> bool {
        false
    }

    fn parameters(&self) -> &[ParameterDescriptor] {
        &self.parameters
    }

    fn apply(
        &self,
        image: &ImageBuffer,
        parameters: &ParameterValues,
    ) -> Result<ImageBuffer, ModuleError> {
        if image.channel_count() != 1 {
            return Err(ModuleError::InvalidParameter {
                id: PATTERN.to_string(),
                reason: tr("The image is already in color."),
            });
        }
        let choice = parameters.choice(PATTERN)?;
        let pattern = if choice == AUTOMATIC {
            image.metadata.bayer_pattern
        } else {
            BayerPattern::ALL
                .into_iter()
                .find(|pattern| pattern.as_str() == choice)
        };
        let Some(pattern) = pattern else {
            return Err(ModuleError::InvalidParameter {
                id: PATTERN.to_string(),
                reason: tr("The file header names no Bayer pattern. Choose one."),
            });
        };
        Ok(image
            .debayered(pattern)
            .expect("the image was checked to be mono"))
    }
}
