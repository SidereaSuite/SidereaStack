//! Swift: `DeconvolutionModule`.

use crate::l10n::{tr, trf};
use stack_core::{
    ChannelStatistics, Deconvolution, DeconvolutionError, DeconvolutionSettings, ImageBuffer,
    ModuleCategory, ModuleError, ParameterDescriptor, ParameterOption, ParameterValue,
    ParameterValues, ProcessingModule, PsfEstimator,
};

const EFFECT: &str = "effect";
const STRENGTH: &str = "strength";
const NOISE_DAMPING: &str = "noiseDamping";
const STAR_PROTECTION: &str = "starProtection";
const MANUAL_PSF: &str = "manualPSF";
const FWHM: &str = "fwhm";
const ELLIPTICITY: &str = "ellipticity";
const ANGLE: &str = "angle";
const BRIGHTNESS: &str = "brightness";
const RGB: &str = "rgb";

/// Restores the sharpness the atmosphere, the optics and the tracking took from the stars of a **linear** image, with one
/// click and without knowing the blur: the width of the blur is measured on the stars of the image itself.
///
/// 1. **Measure the PSF.** The stars are found with `StarDetector`; the unsaturated, typically shaped and isolated ones are
///    measured and their FWHM, elongation and direction of the long axis are combined robustly (median after sigma
///    clipping, circular mean of the doubled angles, `PsfEstimator`). The blur is taken as a Gaussian of that width,
///    elongated and turned like the stars (a tracking error trails them all alike), one for the whole image; close to
///    round it is a round Gaussian. *Manual PSF* sets the FWHM, *Ellipticity* and *Angle* by hand instead.
/// 2. **Richardson-Lucy** (W. H. Richardson, JOSA 62, 1972; L. B. Lucy, Astronomical Journal 79, 1974) undoes that blur
///    iteratively, with the damping of Lucy 1994 / White 1994 so that differences within the noise are not chased (*Noise
///    damping*).
/// 3. **Star protection.** Bright and saturated stars have no true Gaussian profile, and sharpening them rings: the
///    correction is held back around them, by *Star protection* (`StarMask`).
///
/// *Strength* sets how many iterations run (up to `Deconvolution::MAXIMUM_ITERATIONS`; a fraction blends the last step in),
/// 0 changes nothing. A color image is sharpened on its luminance and keeps its color (*Brightness*, as in Curves) or
/// channel by channel (*RGB*). Values are not clamped. Pixels without data stay without data; the file information is kept.
/// To sharpen only the stars or only the rest, use the step's **Mask**.
pub struct DeconvolutionModule {
    parameters: Vec<ParameterDescriptor>,
}

impl DeconvolutionModule {
    pub const ID: &'static str = "builtin.deconvolution";

    pub fn new() -> DeconvolutionModule {
        DeconvolutionModule {
            parameters: vec![
                ParameterDescriptor::number(STRENGTH, "Strength", 0.0, 1.0, 0.5),
                ParameterDescriptor::number(NOISE_DAMPING, "Noise damping", 0.0, 1.0, 0.5),
                ParameterDescriptor::number(STAR_PROTECTION, "Star protection", 0.0, 1.0, 0.85),
                ParameterDescriptor::toggle(MANUAL_PSF, "Manual PSF", false),
                ParameterDescriptor::number(FWHM, "FWHM (Manual PSF only)", 1.0, 20.0, 3.0)
                    .logarithmic()
                    .pixels(),
                ParameterDescriptor::number(
                    ELLIPTICITY,
                    "Ellipticity (Manual PSF only)",
                    1.0,
                    Deconvolution::MAXIMUM_ELLIPTICITY,
                    1.0,
                ),
                ParameterDescriptor::number(
                    ANGLE,
                    "Angle in degrees (Manual PSF only)",
                    0.0,
                    180.0,
                    0.0,
                ),
                ParameterDescriptor::choice(
                    EFFECT,
                    "Effect",
                    vec![
                        ParameterOption::new(BRIGHTNESS, "Brightness"),
                        ParameterOption::new(RGB, "RGB"),
                    ],
                    BRIGHTNESS,
                ),
            ],
        }
    }

    fn module_error(error: DeconvolutionError) -> ModuleError {
        let reason = match error {
            DeconvolutionError::TooFewStars { found, needed } => match found {
                0 => trf(
                    "No usable star found, at least %d are needed to measure the blur. Turn on Manual PSF and set the FWHM yourself.",
                    &[&needed],
                ),
                1 => trf(
                    "Only 1 usable star found, at least %d are needed to measure the blur. Turn on Manual PSF and set the FWHM yourself.",
                    &[&needed],
                ),
                _ => trf(
                    "Only %d usable stars found, at least %d are needed to measure the blur. Turn on Manual PSF and set the FWHM yourself.",
                    &[&found, &needed],
                ),
            },
            DeconvolutionError::AlreadySharp { fwhm } => trf(
                "The stars are already as sharp as the pixels allow (FWHM %.1f px), so there is no blur to undo. Turn on Manual PSF to restore anyway.",
                &[&format!("{fwhm:.1}")],
            ),
        };
        ModuleError::InvalidParameter {
            id: MANUAL_PSF.to_string(),
            reason,
        }
    }
}

impl Default for DeconvolutionModule {
    fn default() -> DeconvolutionModule {
        DeconvolutionModule::new()
    }
}

impl ProcessingModule for DeconvolutionModule {
    fn id(&self) -> &str {
        Self::ID
    }

    fn name(&self) -> &str {
        "Deconvolution"
    }

    fn category(&self) -> ModuleCategory {
        ModuleCategory::Detail
    }

    fn icon(&self) -> &str {
        "fit"
    }

    fn parameters(&self) -> &[ParameterDescriptor] {
        &self.parameters
    }

    fn previews_full_resolution_region(&self) -> bool {
        true
    }

    fn apply(
        &self,
        image: &ImageBuffer,
        parameters: &ParameterValues,
    ) -> Result<ImageBuffer, ModuleError> {
        // Deconvolving a Bayer mosaic would treat the color pattern as detail.
        if image.channel_count() == 1 && image.metadata.bayer_pattern.is_some() {
            return Err(ModuleError::InvalidParameter {
                id: STRENGTH.to_string(),
                reason: tr(
                    "The image is an undebayered mosaic; deconvolution would treat its color pattern as detail. Debayer it first.",
                ),
            });
        }
        let settings = DeconvolutionSettings {
            strength: parameters.number(STRENGTH)?,
            noise_damping: parameters.number(NOISE_DAMPING)?,
            star_protection: parameters.number(STAR_PROTECTION)?,
            manual_fwhm: if parameters.bool(MANUAL_PSF)? {
                Some(parameters.number(FWHM)?)
            } else {
                None
            },
            manual_ellipticity: parameters.number(ELLIPTICITY)?,
            manual_angle: parameters.number(ANGLE)? * std::f64::consts::PI / 180.0,
            on_luminance: parameters.choice(EFFECT)? != RGB,
        };
        Deconvolution::apply(image, &settings).map_err(Self::module_error)
    }

    fn hint(&self, statistics: &[ChannelStatistics]) -> Option<String> {
        Deconvolution::looks_stretched(statistics).then(|| {
            tr("The image already looks stretched. Deconvolution belongs on the linear image, before the stretch; on stretched data it sharpens the wrong brightness curve.")
        })
    }

    /// The PSF of the whole image, written into the manual PSF parameters: a crop of the visible area may hold no star, and
    /// its result should be the one `apply` gives for the whole image.
    fn parameters_for_region_preview(
        &self,
        image: &ImageBuffer,
        parameters: &ParameterValues,
    ) -> Result<ParameterValues, ModuleError> {
        if parameters.bool(MANUAL_PSF)? {
            return Ok(parameters.clone());
        }
        let Some(estimate) = Deconvolution::measure_psf(image) else {
            return Err(Self::module_error(DeconvolutionError::TooFewStars {
                found: 0,
                needed: PsfEstimator::MINIMUM_STARS,
            }));
        };
        if estimate.fwhm < Deconvolution::MINIMUM_FWHM {
            return Err(Self::module_error(DeconvolutionError::AlreadySharp {
                fwhm: estimate.fwhm,
            }));
        }
        let mut measured = parameters.clone();
        measured.set(MANUAL_PSF, ParameterValue::Toggle(true));
        measured.set(
            FWHM,
            ParameterValue::Number(estimate.fwhm.min(Deconvolution::MAXIMUM_FWHM)),
        );
        // The shape settles on the whole image as well, so a crop and Apply restore with the same kernel.
        measured.set(
            ELLIPTICITY,
            ParameterValue::Number(estimate.ellipticity.min(Deconvolution::MAXIMUM_ELLIPTICITY)),
        );
        measured.set(
            ANGLE,
            ParameterValue::Number(estimate.angle * 180.0 / std::f64::consts::PI),
        );
        Ok(measured)
    }
}
