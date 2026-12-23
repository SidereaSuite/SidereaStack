//! Swift: `HistogramStretchModule`.

use crate::l10n::tr;
use stack_core::{
    ChannelLinking, HistogramMarker, ImageBuffer, ModuleCategory, ModuleError, ParameterChannel,
    ParameterCondition, ParameterDescriptor, ParameterOption, ParameterValues, ProcessingModule,
    TransferCurveProviding, midtones_transfer,
};

const SHADOWS: &str = "shadows";
const MIDTONES: &str = "midtones";
const HIGHLIGHTS: &str = "highlights";

/// Clips shadows and highlights, rescales the rest to 0...1 and bends it with the midtones curve
/// ([`midtones_transfer`], a bias function). A midtones value below 0.5 brightens, above 0.5 darkens.
pub struct HistogramStretchModule {
    parameters: Vec<ParameterDescriptor>,
}

impl HistogramStretchModule {
    pub const ID: &'static str = "builtin.histogram-stretch";

    pub fn new() -> HistogramStretchModule {
        HistogramStretchModule {
            parameters: Self::make_parameters(),
        }
    }

    fn make_parameters() -> Vec<ParameterDescriptor> {
        let separate =
            ParameterCondition::new(ChannelLinking::PARAMETER_ID, ChannelLinking::SEPARATE);
        let mut parameters = vec![ParameterDescriptor::choice(
            ChannelLinking::PARAMETER_ID,
            "Channels",
            vec![
                ParameterOption::new(ChannelLinking::LINKED, "Linked"),
                ParameterOption::new(ChannelLinking::SEPARATE, "Separate"),
            ],
            ChannelLinking::LINKED,
        )];
        // The linked set first, then one set per channel (shown only while the channels are separate).
        let channels = std::iter::once(None).chain(ParameterChannel::ALL.map(Some));
        for channel in channels {
            let condition = channel.map(|_| separate.clone());
            let level = |base: &str, label: &str, min: f64, max: f64, default: f64, marker| {
                ParameterDescriptor::number(
                    &ParameterChannel::parameter_id(base, channel),
                    label,
                    min,
                    max,
                    default,
                )
                .histogram_marker(marker)
                .for_channel(channel)
                .shown_when(condition.clone())
            };
            parameters.extend([
                level(SHADOWS, "Shadows", 0.0, 1.0, 0.0, HistogramMarker::Shadows),
                level(
                    MIDTONES,
                    "Midtones",
                    0.001,
                    0.999,
                    0.5,
                    HistogramMarker::Midtones,
                ),
                level(
                    HIGHLIGHTS,
                    "Highlights",
                    0.0,
                    1.0,
                    1.0,
                    HistogramMarker::Highlights,
                ),
            ]);
        }
        parameters
    }
}

impl Default for HistogramStretchModule {
    fn default() -> HistogramStretchModule {
        HistogramStretchModule::new()
    }
}

/// The shadows, midtones and highlights of one parameter set: the linked one for `channel == None`.
struct Levels {
    shadows: f32,
    midtones: f32,
    highlights: f32,
    scale: f32,
}

impl Levels {
    fn read(
        parameters: &ParameterValues,
        channel: Option<ParameterChannel>,
    ) -> Result<Levels, ModuleError> {
        let number = |base: &str| parameters.number(&ParameterChannel::parameter_id(base, channel));
        let (shadows, midtones, highlights) = (
            number(SHADOWS)? as f32,
            number(MIDTONES)? as f32,
            number(HIGHLIGHTS)? as f32,
        );
        Ok(Levels {
            shadows,
            midtones,
            highlights,
            scale: 1.0 / (highlights - shadows),
        })
    }

    fn validated(self, channel: Option<ParameterChannel>) -> Result<Levels, ModuleError> {
        if self.highlights > self.shadows {
            return Ok(self);
        }
        Err(ModuleError::InvalidParameter {
            id: ParameterChannel::parameter_id(HIGHLIGHTS, channel),
            reason: tr("Highlights must be greater than shadows."),
        })
    }

    fn apply(&self, value: f32) -> f32 {
        midtones_transfer(self.midtones, (value - self.shadows) * self.scale)
    }
}

impl ProcessingModule for HistogramStretchModule {
    fn id(&self) -> &str {
        Self::ID
    }

    fn name(&self) -> &str {
        "Histogram Stretch"
    }

    fn category(&self) -> ModuleCategory {
        ModuleCategory::Intensity
    }

    fn icon(&self) -> &str {
        "hist"
    }

    fn parameters(&self) -> &[ParameterDescriptor] {
        &self.parameters
    }

    fn apply(
        &self,
        image: &ImageBuffer,
        parameters: &ParameterValues,
    ) -> Result<ImageBuffer, ModuleError> {
        let mut result = image.clone();
        if !ChannelLinking::uses_separate_values(parameters, image.channel_count()) {
            let levels = Levels::read(parameters, None)?.validated(None)?;
            for value in result.pixels_mut() {
                *value = levels.apply(*value);
            }
            return Ok(result);
        }
        for channel in ParameterChannel::ALL {
            let levels = Levels::read(parameters, Some(channel))?.validated(Some(channel))?;
            let range = image.channel_range(channel.index());
            for (value, original) in result.pixels_mut()[range.clone()]
                .iter_mut()
                .zip(&image.pixels()[range])
            {
                *value = levels.apply(*original);
            }
        }
        Ok(result)
    }

    fn transfer_curve(&self) -> Option<&dyn TransferCurveProviding> {
        Some(self)
    }
}

impl TransferCurveProviding for HistogramStretchModule {
    fn transfer(
        &self,
        x: f32,
        channel: usize,
        channel_count: usize,
        parameters: &ParameterValues,
    ) -> Result<f32, ModuleError> {
        let separate = ChannelLinking::uses_separate_values(parameters, channel_count);
        let levels = Levels::read(
            parameters,
            if separate {
                ParameterChannel::from_index(channel)
            } else {
                None
            },
        )?;
        // A set the module would reject has no curve; the step function keeps the plot finite.
        if levels.highlights <= levels.shadows {
            return Ok(if x >= levels.highlights { 1.0 } else { 0.0 });
        }
        Ok(levels.apply(x))
    }
}
