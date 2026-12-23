//! Swift: `CurvesModule`.

use stack_core::{
    CurveChannelSwitch, ImageBuffer, ModuleCategory, ModuleError, ParameterDescriptor,
    ParameterOption, ParameterValues, ProcessingModule, ToneCurveSet,
};

const EFFECT: &str = "effect";
const CURVE: &str = "curve";
const BRIGHTNESS: &str = "brightness";
const RGB: &str = "rgb";
const CHANNELS: &str = "channels";

/// A free-form tone curve that starts as a gentle S-curve: it lifts the contrast of the object without letting the sky
/// sink. The curves come as a `ToneCurveSet`; how they act is the *Effect* choice.
///
/// *Brightness* (default): the master curve is applied to the Rec. 709 luminance `L = 0.2126 R + 0.7152 G + 0.0722 B`
/// and all three channels are scaled by one factor `f(L) / L`, so the color ratios stay
/// (`ImageBuffer::applying_curve_to_luminance`). *RGB*: the master curve acts on every channel alike. *Single
/// channels*: the red, green and blue curve act on their channel each. A mono image has only the master curve, whatever
/// the effect says. Input values outside 0...1 are clamped for the curve, NaN stays NaN, and a straight line leaves the
/// image bit for bit as it is. The interpolation is monotone without overshoot (`ToneCurve`).
pub struct CurvesModule {
    parameters: Vec<ParameterDescriptor>,
}

impl CurvesModule {
    pub const ID: &'static str = "builtin.curves";

    pub fn new() -> CurvesModule {
        CurvesModule {
            parameters: vec![
                ParameterDescriptor::choice(
                    EFFECT,
                    "Effect",
                    vec![
                        ParameterOption::new(BRIGHTNESS, "Brightness"),
                        ParameterOption::new(RGB, "RGB"),
                        ParameterOption::new(CHANNELS, "Single channels"),
                    ],
                    BRIGHTNESS,
                ),
                ParameterDescriptor::curve(
                    CURVE,
                    "Curve",
                    ToneCurveSet::start(),
                    Some(CurveChannelSwitch {
                        parameter_id: EFFECT.to_string(),
                        option_id: CHANNELS.to_string(),
                    }),
                ),
            ],
        }
    }
}

impl Default for CurvesModule {
    fn default() -> CurvesModule {
        CurvesModule::new()
    }
}

impl ProcessingModule for CurvesModule {
    fn id(&self) -> &str {
        Self::ID
    }

    fn name(&self) -> &str {
        "Curves"
    }

    fn category(&self) -> ModuleCategory {
        ModuleCategory::Intensity
    }

    fn icon(&self) -> &str {
        "curve"
    }

    fn parameters(&self) -> &[ParameterDescriptor] {
        &self.parameters
    }

    fn apply(
        &self,
        image: &ImageBuffer,
        parameters: &ParameterValues,
    ) -> Result<ImageBuffer, ModuleError> {
        let curves = parameters.curves(CURVE)?;
        if image.channel_count() != 3 {
            return Ok(image.applying_curve(&curves.master));
        }
        // The image is RGB here, so the helpers below cannot fail on its layout.
        let layout = |error: stack_core::ImageError| ModuleError::InvalidParameter {
            id: CURVE.to_string(),
            reason: error.to_string(),
        };
        match parameters.choice(EFFECT)? {
            RGB => Ok(image.applying_curve(&curves.master)),
            CHANNELS => image
                .applying_curves(&[
                    curves.red.clone(),
                    curves.green.clone(),
                    curves.blue.clone(),
                ])
                .map_err(layout),
            _ => image
                .applying_curve_to_luminance(&curves.master)
                .map_err(layout),
        }
    }
}
