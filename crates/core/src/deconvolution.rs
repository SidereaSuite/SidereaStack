//! Swift: `Deconvolution`, `DeconvolutionSettings` and `DeconvolutionError`.

// `!(a > b)` is not `a <= b` for NaN: a NaN strength or iteration count means no work, as in Swift's `guard`.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use std::fmt;

use rayon::prelude::*;

use crate::gaussian_psf::GaussianPsf;
use crate::image_buffer::ImageBuffer;
use crate::psf_estimation::{PsfEstimate, PsfEstimator};
use crate::richardson_lucy::{NoiseEstimate, RichardsonLucy};
use crate::star_detection::{Star, StarDetector};
use crate::star_mask::StarMask;
use crate::statistics::ChannelStatistics;

/// What a deconvolution is told: no PSF, no iteration count - the PSF is measured, the rest is a few sliders.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeconvolutionSettings {
    /// 0...1: how many Richardson-Lucy iterations run (`Deconvolution::MAXIMUM_ITERATIONS` at 1); 0 changes nothing.
    pub strength: f64,
    /// 0...1: how far differences within the noise are held back ([`RichardsonLucy`]).
    pub noise_damping: f64,
    /// 0...1: how much of the correction is withheld around bright and saturated stars.
    pub star_protection: f64,
    /// FWHM in pixels that replaces the measurement; `None` measures the PSF on the stars.
    pub manual_fwhm: Option<f64>,
    /// Long over short axis of the manual PSF (1 is round), used only with `manual_fwhm`; `manual_fwhm` is the mean width of
    /// the two axes.
    pub manual_ellipticity: f64,
    /// Direction of the long axis of the manual PSF in radians from the +x axis towards +y (rows run down), used only with
    /// `manual_fwhm`.
    pub manual_angle: f64,
    /// A color image is restored on its luminance (the color stays) when true, channel by channel when false. Mono is the
    /// same either way.
    pub on_luminance: bool,
}

impl Default for DeconvolutionSettings {
    fn default() -> DeconvolutionSettings {
        DeconvolutionSettings {
            strength: 0.5,
            noise_damping: 0.5,
            star_protection: 0.85,
            manual_fwhm: None,
            manual_ellipticity: 1.0,
            manual_angle: 0.0,
            on_luminance: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DeconvolutionError {
    /// The image has fewer usable stars than a measurement needs; `found` is how many qualified.
    TooFewStars { found: usize, needed: usize },
    /// The stars are no wider than the pixels allow, there is no blur to undo.
    AlreadySharp { fwhm: f64 },
}

impl fmt::Display for DeconvolutionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DeconvolutionError::TooFewStars { found, needed } => {
                write!(f, "only {found} usable stars found, {needed} are needed")
            }
            DeconvolutionError::AlreadySharp { fwhm } => {
                write!(
                    f,
                    "the stars are already as sharp as the pixels allow (FWHM {fwhm:.1} px)"
                )
            }
        }
    }
}

impl std::error::Error for DeconvolutionError {}

/// Restores the sharpness of a linear image with a Richardson-Lucy deconvolution whose PSF is measured on the image itself.
///
/// 1. The stars are detected once ([`StarDetector`], saturated large stars included). [`PsfEstimator`] measures FWHM,
///    ellipticity and the direction of the long axis on the unsaturated, isolated, typically shaped ones; the PSF is the
///    Gaussian of that width, elongated and turned like the stars (a tracking error trails every star the same way), the
///    same everywhere. Below an ellipticity of [`GaussianPsf::ROUND_ELLIPTICITY`] it is taken as round, which keeps the fast
///    separable kernel and the exact result of a round image. A manual FWHM (with its own ellipticity and angle) replaces
///    the measurement.
/// 2. [`RichardsonLucy`] restores the plane (the Rec. 709 luminance, or every channel), with the noise level from
///    [`NoiseEstimate`].
/// 3. Around bright stars the restoration rings: their profile is no Gaussian, and a saturated one is cut off. Where
///    [`StarMask`] of those stars is 1 the correction is withheld by `star_protection`:
///    `out = in + (1 - protection * mask) * (restored - in)`.
///
/// A color image restored on its luminance gets `L' = restored L` back with all channels scaled by `L' / L`, so the color
/// ratios stay; where `L` is too small for a ratio the same difference `L' - L` is added to every channel. Pixels that are
/// not finite are no data and come back as they were; values are not clamped.
pub struct Deconvolution;

impl Deconvolution {
    /// The iterations at a strength of 1; the default strength of 0.5 runs half of them.
    pub const MAXIMUM_ITERATIONS: usize = 30;
    /// Stars narrower than this (pixels) are too sharp to restore: sampling, not blur, decides their width.
    pub const MINIMUM_FWHM: f64 = 1.5;
    /// The widest PSF accepted, measured or manual (pixels).
    pub const MAXIMUM_FWHM: f64 = 20.0;
    /// The most elongated PSF accepted, measured or manual (long over short axis).
    pub const MAXIMUM_ELLIPTICITY: f64 = 2.0;
    /// A star peak (above the sky) from this value on counts as bright: its ringing is visible.
    const BRIGHT_PEAK: f32 = 0.6;
    /// ... or from this many noise sigma, whichever is lower, so a deep stack of faint stars is protected too.
    const BRIGHT_PEAK_SIGMAS: f32 = 600.0;
    /// The star mask reaches this many PSF widths beyond the bright star's disc, where the ripples are.
    const PROTECTION_GROWTH_IN_FWHM: f64 = 2.0;
    /// The image looks stretched when the median of its channels, averaged, is above this (0...1 scale).
    const STRETCHED_MEDIAN: f32 = 0.1;

    /// The PSF of `image` measured on its stars, `None` when too few usable ones are found.
    pub fn measure_psf(image: &ImageBuffer) -> Option<PsfEstimate> {
        PsfEstimator::measure(&Self::detect_stars(image))
    }

    /// Whether the open image's channel medians say it is already stretched: a linear image keeps its sky near 0, a
    /// stretched one puts it at 0.1 to 0.3. Deconvolution on a stretched image sharpens the wrong brightness curve; only a
    /// hint, never a block.
    pub fn looks_stretched(statistics: &[ChannelStatistics]) -> bool {
        if statistics.is_empty() {
            return false;
        }
        let sum: f32 = statistics.iter().map(|channel| channel.median).sum();
        sum / statistics.len() as f32 > Self::STRETCHED_MEDIAN
    }

    fn detect_stars(image: &ImageBuffer) -> Vec<Star> {
        StarDetector {
            max_stars: 1000,
            include_large_stars: true,
            ..StarDetector::default()
        }
        .detect(image)
    }

    /// `image` restored as described above. An error when the PSF cannot be measured or there is nothing to restore.
    pub fn apply(
        image: &ImageBuffer,
        settings: &DeconvolutionSettings,
    ) -> Result<ImageBuffer, DeconvolutionError> {
        let strength = if settings.strength.is_nan() {
            0.0
        } else {
            settings.strength.clamp(0.0, 1.0)
        };
        if !(strength > 0.0) {
            return Ok(image.clone());
        }

        let stars = Self::detect_stars(image);
        let psf = match settings.manual_fwhm {
            Some(manual) => GaussianPsf::new(
                (if manual.is_nan() {
                    Self::MINIMUM_FWHM
                } else {
                    manual
                })
                .clamp(0.5, Self::MAXIMUM_FWHM),
                settings.manual_ellipticity.min(Self::MAXIMUM_ELLIPTICITY),
                settings.manual_angle,
            ),
            None => {
                let Some(estimate) = PsfEstimator::measure(&stars) else {
                    return Err(DeconvolutionError::TooFewStars {
                        found: PsfEstimator::usable_stars(&stars).len(),
                        needed: PsfEstimator::MINIMUM_STARS,
                    });
                };
                if estimate.fwhm < Self::MINIMUM_FWHM {
                    return Err(DeconvolutionError::AlreadySharp {
                        fwhm: estimate.fwhm,
                    });
                }
                GaussianPsf::new(
                    estimate.fwhm.min(Self::MAXIMUM_FWHM),
                    estimate.ellipticity.min(Self::MAXIMUM_ELLIPTICITY),
                    estimate.angle,
                )
            }
        };
        let iterations = strength * Self::MAXIMUM_ITERATIONS as f64;
        let damping = if settings.noise_damping.is_nan() {
            0.5
        } else {
            settings.noise_damping.clamp(0.0, 1.0)
        };
        let protection = if settings.star_protection.is_nan() {
            0.0
        } else {
            settings.star_protection.clamp(0.0, 1.0)
        } as f32;

        let (width, height) = (image.width(), image.height());

        // Restores one plane and withholds the correction around the bright stars.
        let restored = |plane: &[f32], protection_mask: Option<&[f32]>| -> Vec<f32> {
            let noise = NoiseEstimate::sigma(plane, width, height);
            let mut result = RichardsonLucy::restore_psf_unchecked(
                plane, width, height, &psf, iterations, noise, damping,
            );
            if let Some(mask) = protection_mask {
                crate::threads::install(|| {
                    result
                        .par_iter_mut()
                        .zip(plane.par_iter())
                        .zip(mask.par_iter())
                        .for_each(|((value, &original), &weight)| {
                            if weight > 0.0 && value.is_finite() {
                                *value =
                                    original + (1.0 - protection * weight) * (*value - original);
                            }
                        });
                });
            }
            result
        };

        // The brightness limit is the lower of an absolute level and a multiple of the noise (of the first channel's plane).
        let mut protection_mask: Option<Vec<f32>> = None;
        if protection > 0.0 {
            let noise = NoiseEstimate::sigma(image.channel(0).unwrap_or(&[]), width, height);
            let limit = Self::BRIGHT_PEAK.min(Self::BRIGHT_PEAK_SIGMAS * noise);
            let bright: Vec<Star> = stars
                .iter()
                .filter(|star| star.is_large || star.peak >= limit)
                .copied()
                .collect();
            if !bright.is_empty() {
                protection_mask = Some(StarMask::build(
                    &bright,
                    width,
                    height,
                    Self::PROTECTION_GROWTH_IN_FWHM
                        * if psf.is_round() {
                            psf.fwhm
                        } else {
                            psf.major_fwhm()
                        },
                    StarMask::DEFAULT_SOFTNESS,
                ));
            }
        }

        let mut result = image.clone();
        if image.channel_count() == 3 && settings.on_luminance {
            let plane = luminance_plane(image);
            let target = restored(&plane, protection_mask.as_deref());
            apply_luminance(&mut result, &target, &plane);
        } else {
            for channel in 0..image.channel_count() {
                let range = image.channel_range(channel);
                let plane = restored(&image.pixels()[range.clone()], protection_mask.as_deref());
                result.pixels_mut()[range].copy_from_slice(&plane);
            }
        }
        Ok(result)
    }
}

/// The Rec. 709 luminance of a color image; NaN where any channel is not finite.
fn luminance_plane(image: &ImageBuffer) -> Vec<f32> {
    let (red, green, blue) = ImageBuffer::LUMINANCE_WEIGHTS;
    let count = image.pixels_per_channel();
    let pixels = image.pixels();
    crate::threads::install(|| {
        (0..count)
            .into_par_iter()
            .map(|index| {
                let (r, g, b) = (
                    pixels[index],
                    pixels[count + index],
                    pixels[2 * count + index],
                );
                if r.is_finite() && g.is_finite() && b.is_finite() {
                    red * r + green * g + blue * b
                } else {
                    f32::NAN
                }
            })
            .collect()
    })
}

/// Replaces the luminance `original` by `target` (a restored copy of it): all channels are scaled by `target / original`, so
/// the color ratios stay; where `original` is at or below the minimum color luminance the difference is added instead, and
/// a target below 0 scales to black rather than inverting the color. A pixel whose luminance is not finite stays as it is.
fn apply_luminance(image: &mut ImageBuffer, target: &[f32], original: &[f32]) {
    let count = image.pixels_per_channel();
    let (first, rest) = image.pixels_mut().split_at_mut(count);
    let (second, third) = rest.split_at_mut(count);
    crate::threads::install(|| {
        first
            .par_iter_mut()
            .zip(second.par_iter_mut())
            .zip(third.par_iter_mut())
            .zip(target.par_iter().zip(original.par_iter()))
            .for_each(|(((a, b), c), (&target, &original))| {
                if !(original.is_finite() && target.is_finite()) {
                    return;
                }
                if original > ImageBuffer::MINIMUM_COLOR_LUMINANCE {
                    let factor = (target / original).max(0.0);
                    *a *= factor;
                    *b *= factor;
                    *c *= factor;
                } else {
                    let difference = target - original;
                    *a += difference;
                    *b += difference;
                    *c += difference;
                }
            });
    });
}
