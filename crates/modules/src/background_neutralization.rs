//! Swift: `BackgroundNeutralizationModule`.

use crate::l10n::tr;
use stack_core::{
    ImageBuffer, ModuleCategory, ModuleError, ParameterDescriptor, ParameterOption, ParameterValue,
    ParameterValues, ProcessingModule, median,
};

const LIMIT: &str = "limit";
const TARGET: &str = "target";
const AVERAGE: &str = "average";
const DARKEST: &str = "darkest";
/// Not controls: the offset of a channel, set by `parameters_for_region_preview` so a part of the picture is moved by
/// what the whole image needs. Without them `apply` measures the image it gets.
const SETTLED_OFFSETS: [&str; 3] = [
    "settledOffsetRed",
    "settledOffsetGreen",
    "settledOffsetBlue",
];

/// Scale factor that turns a MAD into the sigma of a normal distribution.
const MAD_TO_SIGMA: f32 = 1.4826;

/// Makes the sky background neutral gray: it measures the background level of each color channel and shifts the
/// channels by a constant so that all three background levels coincide. A tinted sky (a green or red cast from airglow,
/// light pollution or an uneven white balance) turns gray, and the color calibration that follows starts from a neutral
/// background.
///
/// The background of a channel is the median of that channel over the pixels that are dark in luminance: those whose
/// mean over the three channels lies at most `limit` x 1.4826 x MAD above the median luminance. Median and MAD are
/// robust against stars and nebulae, which fill only a small part of a deep-sky frame (F. R. Hampel, "The influence
/// curve and its role in robust estimation", JASA 69, 383, 1974). This is the clipped-median background estimate of
/// Bertin & Arnouts, "SExtractor: Software for source extraction", A&AS 117, 393 (1996), applied to a luminance cut so
/// that all channels are measured on the same pixels.
///
/// The correction is additive, `result = pixel + (target - background)` per channel. A star keeps exactly the flux
/// above the background it had in every channel, so star colors are not changed, only their zero point.
pub struct BackgroundNeutralizationModule {
    parameters: Vec<ParameterDescriptor>,
}

impl BackgroundNeutralizationModule {
    pub const ID: &'static str = "builtin.background-neutralization";

    pub fn new() -> BackgroundNeutralizationModule {
        BackgroundNeutralizationModule {
            parameters: vec![
                ParameterDescriptor::number(LIMIT, "Background limit", 0.0, 5.0, 1.0).step(0.1),
                ParameterDescriptor::choice(
                    TARGET,
                    "Target level",
                    vec![
                        ParameterOption::new(AVERAGE, "Average of channels"),
                        ParameterOption::new(DARKEST, "Darkest channel"),
                    ],
                    AVERAGE,
                ),
            ],
        }
    }

    /// The offset every channel is moved by, measured on the whole of `image`.
    fn offsets(image: &ImageBuffer, parameters: &ParameterValues) -> Result<[f32; 3], ModuleError> {
        let count = image.pixels_per_channel();
        let pixels = image.pixels();

        // Luminance of every pixel that has data in all three channels; the others are not measured.
        let mut measured = Vec::with_capacity(count);
        let mut luminance = Vec::with_capacity(count);
        for index in 0..count {
            let (r, g, b) = (
                pixels[index],
                pixels[count + index],
                pixels[2 * count + index],
            );
            if r.is_nan() || g.is_nan() || b.is_nan() {
                continue;
            }
            measured.push(index);
            luminance.push((r + g + b) / 3.0);
        }
        if measured.is_empty() {
            return Err(ModuleError::InvalidParameter {
                id: LIMIT.to_string(),
                reason: tr(
                    "The image has no pixels with data in all three channels, so there is no background to measure.",
                ),
            });
        }

        // The luminance holds no NaN here: `measured` skipped them.
        let plane =
            ImageBuffer::new(luminance.len(), 1, 1, luminance.clone()).map_err(|error| {
                ModuleError::InvalidParameter {
                    id: LIMIT.to_string(),
                    reason: error.to_string(),
                }
            })?;
        let statistics = plane.channel_statistics()[0];
        let limit: f32 =
            statistics.median + parameters.number(LIMIT)? as f32 * MAD_TO_SIGMA * statistics.mad;
        let background: Vec<usize> = measured
            .iter()
            .zip(&luminance)
            .filter(|&(_, &value)| value <= limit)
            .map(|(&index, _)| index)
            .collect();

        // The median luminance is below or at the limit, so at least one pixel always qualifies.
        let mut levels = [0.0_f32; 3];
        for (channel, level) in levels.iter_mut().enumerate() {
            let mut values: Vec<f32> = background
                .iter()
                .map(|&index| pixels[channel * count + index])
                .collect();
            *level = median(&mut values).unwrap_or(0.0);
        }
        let target: f32 = if parameters.choice(TARGET)? == DARKEST {
            levels.iter().copied().fold(f32::INFINITY, f32::min)
        } else {
            levels.iter().sum::<f32>() / 3.0
        };
        Ok(levels.map(|level| target - level))
    }
}

impl Default for BackgroundNeutralizationModule {
    fn default() -> BackgroundNeutralizationModule {
        BackgroundNeutralizationModule::new()
    }
}

impl ProcessingModule for BackgroundNeutralizationModule {
    fn id(&self) -> &str {
        Self::ID
    }

    fn name(&self) -> &str {
        "Background Neutralization"
    }

    fn category(&self) -> ModuleCategory {
        ModuleCategory::Color
    }

    fn icon(&self) -> &str {
        "pick"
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
                id: LIMIT.to_string(),
                reason: tr(
                    "Background neutralization needs a color image. If this is an undebayered mosaic, debayer it first.",
                ),
            });
        }
        let offsets = if parameters.get(SETTLED_OFFSETS[0]).is_none() {
            Self::offsets(image, parameters)?
        } else {
            let mut settled = [0.0_f32; 3];
            for (offset, id) in settled.iter_mut().zip(SETTLED_OFFSETS) {
                *offset = parameters.number(id)? as f32;
            }
            settled
        };
        let mut result = image.clone();
        for (channel, offset) in offsets.into_iter().enumerate() {
            let range = image.channel_range(channel);
            for (value, original) in result.pixels_mut()[range.clone()]
                .iter_mut()
                .zip(&image.pixels()[range])
            {
                *value = original + offset;
            }
        }
        Ok(result)
    }

    fn previews_zoomed_region(&self) -> bool {
        true
    }

    /// The offsets of the whole image go into the parameters, so a part of the picture is moved like the whole one: the
    /// background of a crop that holds a nebula would give other levels.
    fn parameters_for_region_preview(
        &self,
        image: &ImageBuffer,
        parameters: &ParameterValues,
    ) -> Result<ParameterValues, ModuleError> {
        if image.channel_count() != 3 {
            return Ok(parameters.clone());
        }
        let mut settled = parameters.clone();
        for (id, offset) in SETTLED_OFFSETS
            .into_iter()
            .zip(Self::offsets(image, parameters)?)
        {
            settled.set(id, ParameterValue::Number(f64::from(offset)));
        }
        Ok(settled)
    }
}
