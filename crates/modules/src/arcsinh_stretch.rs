//! Swift: `ArcsinhStretchModule`.
// `!(a > b)` is not `a <= b` for NaN: pixels without data (NaN) must fail every test the way they do in Swift.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use crate::l10n::tr;
use stack_core::{
    ChannelLinking, HistogramMarker, ImageBuffer, ModuleCategory, ModuleError, ParameterChannel,
    ParameterCondition, ParameterDescriptor, ParameterOption, ParameterValues, ProcessingModule,
    TransferCurveProviding,
};

const BLACK_POINT: &str = "blackPoint";
const STRETCH: &str = "stretch";

/// Stretches faint signal with the inverse hyperbolic sine, which is linear near black and logarithmic towards white,
/// so bright stars burn out less than with a plain gain.
///
/// Mono images are mapped directly. RGB images are stretched through their intensity (the mean of the three channels)
/// and all channels are multiplied by the same factor, which keeps the colour ratios and so the hue of stars; if a
/// channel would exceed 1, all three are divided by the largest one instead of clipping per channel. With separate
/// channels each one loses its own black point, and one scale for all of them keeps their ratios.
/// After R. Lupton et al., PASP 116, 133 (2004) and Lupton, Gunn & Szalay, AJ 118, 1406 (1999).
pub struct ArcsinhStretchModule {
    parameters: Vec<ParameterDescriptor>,
}

impl ArcsinhStretchModule {
    pub const ID: &'static str = "builtin.arcsinh-stretch";

    pub fn new() -> ArcsinhStretchModule {
        ArcsinhStretchModule {
            parameters: Self::make_parameters(),
        }
    }

    fn make_parameters() -> Vec<ParameterDescriptor> {
        let separate =
            ParameterCondition::new(ChannelLinking::PARAMETER_ID, ChannelLinking::SEPARATE);
        let black_point = |channel: Option<ParameterChannel>| {
            ParameterDescriptor::number(
                &ParameterChannel::parameter_id(BLACK_POINT, channel),
                "Black point",
                0.0,
                1.0,
                0.0,
            )
            .histogram_marker(HistogramMarker::Shadows)
            .for_channel(channel)
            .shown_when(channel.map(|_| separate.clone()))
        };
        let mut parameters = vec![
            ParameterDescriptor::choice(
                ChannelLinking::PARAMETER_ID,
                "Channels",
                vec![
                    ParameterOption::new(ChannelLinking::LINKED, "Linked"),
                    ParameterOption::new(ChannelLinking::SEPARATE, "Separate"),
                ],
                ChannelLinking::LINKED,
            ),
            black_point(None),
            // The stretch factor stays shared: separate factors would break the colour ratios the intensity stretch keeps.
            ParameterDescriptor::number(STRETCH, "Stretch", 1.0, 1000.0, 100.0).logarithmic(),
        ];
        parameters.extend(ParameterChannel::ALL.map(|channel| black_point(Some(channel))));
        parameters
    }

    /// The black point of `channel`, or of the linked set for `None`.
    fn black_point(
        parameters: &ParameterValues,
        channel: Option<ParameterChannel>,
    ) -> Result<f32, ModuleError> {
        Ok(parameters.number(&ParameterChannel::parameter_id(BLACK_POINT, channel))? as f32)
    }

    fn validated(black_point: f32, channel: Option<ParameterChannel>) -> Result<f32, ModuleError> {
        // Written as a negation so that NaN is refused as well.
        if !(black_point < 1.0) {
            return Err(ModuleError::InvalidParameter {
                id: ParameterChannel::parameter_id(BLACK_POINT, channel),
                reason: tr("Black point must be below 1."),
            });
        }
        Ok(black_point)
    }
}

impl Default for ArcsinhStretchModule {
    fn default() -> ArcsinhStretchModule {
        ArcsinhStretchModule::new()
    }
}

/// Swift's `max(x, 0)`: `y >= x ? y : x`, so a NaN `x` stays NaN (`f32::max` would turn it into 0).
fn at_least_zero(x: f32) -> f32 {
    if 0.0 >= x { 0.0 } else { x }
}

impl ProcessingModule for ArcsinhStretchModule {
    fn id(&self) -> &str {
        Self::ID
    }

    fn name(&self) -> &str {
        "Arcsinh Stretch"
    }

    fn category(&self) -> ModuleCategory {
        ModuleCategory::Intensity
    }

    fn icon(&self) -> &str {
        "asinh"
    }

    fn parameters(&self) -> &[ParameterDescriptor] {
        &self.parameters
    }

    fn apply(
        &self,
        image: &ImageBuffer,
        parameters: &ParameterValues,
    ) -> Result<ImageBuffer, ModuleError> {
        let stretch = parameters.number(STRETCH)? as f32;
        // One black point per channel; all equal (the linked one) unless the channels are separate.
        let black_points: Vec<f32> =
            if ChannelLinking::uses_separate_values(parameters, image.channel_count()) {
                ParameterChannel::ALL
                    .iter()
                    .map(|&channel| {
                        Self::validated(
                            Self::black_point(parameters, Some(channel))?,
                            Some(channel),
                        )
                    })
                    .collect::<Result<_, _>>()?
            } else {
                let linked = Self::validated(Self::black_point(parameters, None)?, None)?;
                vec![linked; image.channel_count()]
            };
        if !(stretch > 0.0) {
            return Err(ModuleError::InvalidParameter {
                id: STRETCH.to_string(),
                reason: tr("Stretch must be greater than 0."),
            });
        }

        // One scale for all channels: the largest black point sets the white, so the channels keep the ratios of
        // their background-subtracted values (separate scales would tint the picture; all black points equal, the
        // linked case, is the plain 1 / (1 - black)).
        let largest = black_points.iter().copied().reduce(f32::max).unwrap_or(0.0);
        let scale = 1.0 / (1.0 - largest);
        let normalization = 1.0 / stretch.asinh();
        let mut result = image.clone();

        if image.channel_count() == 1 {
            for (value, &original) in result.pixels_mut().iter_mut().zip(image.pixels()) {
                let level = at_least_zero(original - black_points[0]) * scale;
                *value = (stretch * level).asinh() * normalization;
            }
            return Ok(result);
        }

        let count = image.pixels_per_channel();
        let source = image.pixels();
        let pixels = result.pixels_mut();
        for index in 0..count {
            let red = at_least_zero(source[index] - black_points[0]) * scale;
            let green = at_least_zero(source[count + index] - black_points[1]) * scale;
            let blue = at_least_zero(source[2 * count + index] - black_points[2]) * scale;
            let intensity = (red + green + blue) / 3.0;
            if !(intensity > 0.0) {
                pixels[index] = 0.0;
                pixels[count + index] = 0.0;
                pixels[2 * count + index] = 0.0;
                continue;
            }
            // One factor for all channels keeps their ratios; dividing by the largest keeps them when > 1.
            let mut factor = (stretch * intensity).asinh() * normalization / intensity;
            let peak = red.max(green).max(blue) * factor;
            if peak > 1.0 {
                factor /= peak;
            }
            pixels[index] = red * factor;
            pixels[count + index] = green * factor;
            pixels[2 * count + index] = blue * factor;
        }
        Ok(result)
    }

    fn transfer_curve(&self) -> Option<&dyn TransferCurveProviding> {
        Some(self)
    }
}

impl TransferCurveProviding for ArcsinhStretchModule {
    /// The curve of one channel (of the intensity, for a linked colour image): the same expression `apply` uses.
    fn transfer(
        &self,
        x: f32,
        channel: usize,
        channel_count: usize,
        parameters: &ParameterValues,
    ) -> Result<f32, ModuleError> {
        let separate = ChannelLinking::uses_separate_values(parameters, channel_count);
        let black = Self::black_point(
            parameters,
            if separate {
                ParameterChannel::from_index(channel)
            } else {
                None
            },
        )?;
        // The scale is shared by the channels of a separate image (see `apply`).
        let largest_black = if separate {
            let mut largest = black;
            for channel in ParameterChannel::ALL {
                largest = largest.max(Self::black_point(parameters, Some(channel))?);
            }
            largest
        } else {
            black
        };
        let stretch = parameters.number(STRETCH)? as f32;
        // Like the module, a black point of 1 or more has no curve.
        if !(black < 1.0 && largest_black < 1.0 && stretch > 0.0) {
            return Ok(if x > black { 1.0 } else { 0.0 });
        }
        let level = at_least_zero(x - black) * (1.0 / (1.0 - largest_black));
        Ok(((stretch * level).asinh() * (1.0 / stretch.asinh())).clamp(0.0, 1.0))
    }
}
