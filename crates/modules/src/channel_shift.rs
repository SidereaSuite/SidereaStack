//! Swift: `ChannelShiftModule`.

use crate::l10n::{tr, trf};
use stack_core::{
    ChannelOffset, ChannelShift, ImageBuffer, MAX_MATCH_DISTANCE, MINIMUM_MATCHES, ModuleCategory,
    ModuleError, ParameterCondition, ParameterDescriptor, ParameterOption, ParameterValue,
    ParameterValues, ProcessingModule,
};

const MODE: &str = "mode";
const REFERENCE: &str = "reference";
const AUTOMATIC: &str = "automatic";
const MANUAL: &str = "manual";

/// The channels in image order; their ids are permanent (history entries carry them).
const CHANNELS: [&str; 3] = ["red", "green", "blue"];

/// The largest manual shift in either direction, in pixels (what Automatic can find).
const MAX_SHIFT: f64 = MAX_MATCH_DISTANCE;

fn shift_id(channel: &str, axis: &str) -> String {
    format!("{channel}{axis}")
}

/// Moves the red, green and blue channels against each other by fractions of a pixel, so the colored fringes at stars
/// (atmospheric dispersion, lateral chromatic aberration) fall on top of each other again. Translation only.
///
/// *Automatic* finds the stars of every channel and moves the other two channels onto the reference channel's
/// ([`ChannelShift`]); the measured values show in the step's note. *Manual* takes a shift in pixels for each channel:
/// positive X moves the content of the channel to the right, positive Y downwards. The shift is whole-channel resampling
/// (Lanczos), so it is best done on the linear image, before the background and the colors are calibrated.
pub struct ChannelShiftModule {
    parameters: Vec<ParameterDescriptor>,
}

impl ChannelShiftModule {
    pub const ID: &'static str = "builtin.channel-shift";

    pub fn new() -> ChannelShiftModule {
        let automatic = ParameterCondition::new(MODE, AUTOMATIC);
        let manual = ParameterCondition::new(MODE, MANUAL);
        let mut parameters = vec![
            ParameterDescriptor::choice(
                MODE,
                "Mode",
                vec![
                    ParameterOption::new(AUTOMATIC, "Automatic"),
                    ParameterOption::new(MANUAL, "Manual"),
                ],
                AUTOMATIC,
            ),
            ParameterDescriptor::choice(
                REFERENCE,
                "Reference channel",
                vec![
                    ParameterOption::new("red", "Red"),
                    ParameterOption::new("green", "Green"),
                    ParameterOption::new("blue", "Blue"),
                ],
                "green",
            )
            .shown_when(Some(automatic)),
        ];
        let labels = [
            "Red X shift",
            "Red Y shift",
            "Green X shift",
            "Green Y shift",
            "Blue X shift",
            "Blue Y shift",
        ];
        for (index, channel) in CHANNELS.iter().enumerate() {
            for (axis_index, axis) in ["X", "Y"].iter().enumerate() {
                parameters.push(
                    ParameterDescriptor::number(
                        &shift_id(channel, axis),
                        labels[index * 2 + axis_index],
                        -MAX_SHIFT,
                        MAX_SHIFT,
                        0.0,
                    )
                    .step(0.01)
                    .shown_when(Some(manual.clone())),
                );
            }
        }
        ChannelShiftModule { parameters }
    }

    fn reference_index(parameters: &ParameterValues) -> Result<usize, ModuleError> {
        let reference = parameters.choice(REFERENCE)?;
        Ok(CHANNELS
            .iter()
            .position(|channel| *channel == reference)
            .unwrap_or(1))
    }

    fn measure(image: &ImageBuffer, reference: usize) -> Result<Vec<ChannelOffset>, ModuleError> {
        ChannelShift::measure(image, reference, &ChannelShift::default_detector()).ok_or_else(|| {
            ModuleError::InvalidParameter {
                id: MODE.to_string(),
                reason: trf(
                    "Too few stars found in all three channels to measure the shift, at least %d are needed. Use Manual and type the shifts in.",
                    &[&MINIMUM_MATCHES],
                ),
            }
        })
    }

    /// "Automatic: R +0.42 / −0.10 px, B −0.31 / +0.05 px": the shift of each moved channel (X / Y).
    fn note(offsets: &[ChannelOffset], reference: usize) -> String {
        let letters = ["R", "G", "B"];
        let parts: Vec<String> = offsets
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != reference)
            .map(|(index, offset)| {
                format!(
                    "{} {} / {} px",
                    letters[index],
                    formatted_offset(-offset.x),
                    formatted_offset(-offset.y)
                )
            })
            .collect();
        trf("Automatic: %@", &[&parts.join(", ")])
    }
}

/// An offset in pixels as the step note shows it: signed (U+2212, a true minus sign, for minus), two decimals, a point as the decimal
/// separator (Swift: `ChannelProfile.formattedOffset`, which uses the locale of the text language): +0.42, −0.10.
/// The sign follows the rounded value, so a value that rounds to zero reads +0.00.
pub fn formatted_offset(value: f64) -> String {
    let rounded = (value * 100.0).round() / 100.0;
    let sign = if rounded < 0.0 { "\u{2212}" } else { "+" };
    format!("{sign}{:.2}", rounded.abs())
}

impl Default for ChannelShiftModule {
    fn default() -> ChannelShiftModule {
        ChannelShiftModule::new()
    }
}

impl ProcessingModule for ChannelShiftModule {
    fn id(&self) -> &str {
        Self::ID
    }

    fn name(&self) -> &str {
        "Channel Shift"
    }

    fn category(&self) -> ModuleCategory {
        ModuleCategory::Calibration
    }

    fn icon(&self) -> &str {
        "channels"
    }

    fn parameters(&self) -> &[ParameterDescriptor] {
        &self.parameters
    }

    fn apply(
        &self,
        image: &ImageBuffer,
        parameters: &ParameterValues,
    ) -> Result<ImageBuffer, ModuleError> {
        Ok(self.apply_noting(image, parameters)?.0)
    }

    fn apply_noting(
        &self,
        image: &ImageBuffer,
        parameters: &ParameterValues,
    ) -> Result<(ImageBuffer, Option<String>), ModuleError> {
        if image.channel_count() != 3 {
            return Err(ModuleError::InvalidParameter {
                id: MODE.to_string(),
                reason: tr(
                    "Channel Shift needs a color image. If this is an undebayered mosaic, debayer it first.",
                ),
            });
        }
        // Three shifts for three channels, so the layout cannot be refused.
        let shifted = |shifts: &[ChannelOffset]| {
            ChannelShift::shifted(image, shifts).map_err(|error| ModuleError::InvalidParameter {
                id: MODE.to_string(),
                reason: error.to_string(),
            })
        };
        if parameters.choice(MODE)? == MANUAL {
            let mut shifts = Vec::with_capacity(3);
            for channel in CHANNELS {
                shifts.push(ChannelOffset {
                    x: parameters.number(&shift_id(channel, "X"))?,
                    y: parameters.number(&shift_id(channel, "Y"))?,
                });
            }
            return Ok((shifted(&shifts)?, None));
        }
        let reference = Self::reference_index(parameters)?;
        let offsets = Self::measure(image, reference)?;
        // The stars of a channel lie `offset` from the reference's, so the channel moves by the opposite.
        let opposite: Vec<ChannelOffset> = offsets
            .iter()
            .map(|offset| ChannelOffset {
                x: -offset.x,
                y: -offset.y,
            })
            .collect();
        Ok((shifted(&opposite)?, Some(Self::note(&offsets, reference))))
    }

    /// The region preview runs on a part of the picture, which may hold too few stars: the measurement of the whole image
    /// goes into the manual shifts, so the part gets what the whole image would.
    fn previews_full_resolution_region(&self) -> bool {
        true
    }

    /// The panel shows the three channels apart, before and after, so the shift can be judged on a star.
    fn shows_channel_tiles(&self) -> bool {
        true
    }

    fn parameters_for_region_preview(
        &self,
        image: &ImageBuffer,
        parameters: &ParameterValues,
    ) -> Result<ParameterValues, ModuleError> {
        if parameters.choice(MODE)? != AUTOMATIC || image.channel_count() != 3 {
            return Ok(parameters.clone());
        }
        let reference = Self::reference_index(parameters)?;
        let offsets = Self::measure(image, reference)?;
        let mut settled = parameters.clone();
        settled.set(MODE, ParameterValue::Choice(MANUAL.to_string()));
        for (channel, offset) in CHANNELS.iter().zip(&offsets) {
            settled.set(shift_id(channel, "X"), ParameterValue::Number(-offset.x));
            settled.set(shift_id(channel, "Y"), ParameterValue::Number(-offset.y));
        }
        Ok(settled)
    }
}
