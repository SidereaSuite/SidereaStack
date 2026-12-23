//! Swift: `NoiseReductionModule`.

// `!(a > b)` is not `a <= b` for NaN: a NaN strength or sigma means no smoothing, as in Swift's `guard strength > 0`.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use crate::l10n::tr;
use stack_core::{
    ImageBuffer, ModuleCategory, ModuleError, ParameterDescriptor, ParameterOption,
    ParameterValues, ProcessingModule, StarletTransform, median,
};

const STRENGTH: &str = "strength";
const LAYERS: &str = "layers";
const TARGET: &str = "target";
const ALL: &str = "all";
const LUMINANCE: &str = "luminance";
const CHROMINANCE: &str = "chrominance";

/// Scale factor that turns the median of |w| of zero-mean normal data into its sigma (the 75 % quantile of N(0, 1)).
const MEDIAN_TO_SIGMA: f32 = 1.0 / 0.6745;
/// Threshold in units of the layer's noise sigma at strength 1.
const THRESHOLD_SIGMAS: f32 = 3.0;

/// Reduces noise while keeping stars and edges: the image is split into detail layers of increasing size by the starlet
/// (a trous) wavelet transform, the small coefficients of every layer, which are mostly noise, are shrunk towards zero,
/// and the layers are added up again. Large coefficients belong to stars and edges and are hardly touched, so those stay
/// sharp and keep their flux.
///
/// Method: wavelet shrinkage as described in J.-L. Starck & F. Murtagh, "Astronomical Image and Data Analysis" (Springer,
/// 2nd ed. 2006), on the undecimated B3-spline decomposition of J.-L. Starck, J. Fadili & F. Murtagh, "The undecimated
/// wavelet decomposition and its reconstruction", IEEE Trans. Image Processing 16(2), 2007.
///
/// 1. The noise sigma of a plane is read off its finest layer as median(|w1|) / 0.6745 (the MAD of a zero-mean normal
///    distribution), which stars and nebulae hardly disturb.
/// 2. White noise of deviation sigma has a known deviation in every layer, `sigma * k(j)`
///    ([`StarletTransform::NOISE_RATIOS`]).
/// 3. Every coefficient w of layer j goes through the non-negative garrote of L. Breiman, "Better subset regression using
///    the nonnegative garrote", Technometrics 37(4), 1995 (in wavelet shrinkage: H.-Y. Gao, "Wavelet shrinkage denoising
///    using the non-negative garrote", J. Comput. Graph. Stat. 7(4), 1998): `w -> w - t^2 / w` for `|w| > t`, else 0, with
///    `t = strength * 3 * sigma(j)`. At strength 1 this is the classical 3 sigma rule, at which pure noise almost never
///    survives. Unlike soft thresholding (`w -> w - sign(w) t`), which takes the full t off every large coefficient and so
///    lifts the faint rim of stars and flattens edges, the garrote shrinks large coefficients by only `t^2 / |w|`. All
///    layers use the same factor: the statistical meaning of "3 sigma of this layer's noise" is the same at every scale,
///    and the *Layers* parameter decides how coarse the denoised structures may get.
pub struct NoiseReductionModule {
    parameters: Vec<ParameterDescriptor>,
}

impl NoiseReductionModule {
    pub const ID: &'static str = "builtin.noise-reduction";

    pub fn new() -> NoiseReductionModule {
        NoiseReductionModule {
            parameters: vec![
                ParameterDescriptor::number(STRENGTH, "Strength", 0.0, 1.0, 0.5),
                ParameterDescriptor::number(LAYERS, "Layers", 1.0, 6.0, 4.0).step(1.0),
                ParameterDescriptor::choice(
                    TARGET,
                    "Target",
                    vec![
                        ParameterOption::new(ALL, "All channels"),
                        ParameterOption::new(LUMINANCE, "Luminance only"),
                        ParameterOption::new(CHROMINANCE, "Chrominance only"),
                    ],
                    ALL,
                ),
            ],
        }
    }

    /// One plane denoised. NaN pixels are missing data: they are filled with the median of the rest for the transform, left
    /// out of the noise estimate and put back as NaN at the end.
    fn denoised(
        plane: &[f32],
        width: usize,
        height: usize,
        layers: usize,
        strength: f32,
    ) -> Result<Vec<f32>, ModuleError> {
        let mut valid: Vec<f32> = plane.iter().copied().filter(|v| !v.is_nan()).collect();
        let has_gaps = valid.len() != plane.len();
        let Some(level) = median(&mut valid) else {
            return Ok(plane.to_vec());
        };
        let filled: Vec<f32> = if has_gaps {
            plane
                .iter()
                .map(|&v| if v.is_nan() { level } else { v })
                .collect()
        } else {
            plane.to_vec()
        };

        let mut transform =
            StarletTransform::new(&filled, width, height, layers).map_err(|_| {
                ModuleError::InvalidParameter {
                    id: LAYERS.to_string(),
                    reason: "The image cannot be decomposed into wavelet layers.".to_string(),
                }
            })?;

        // Sigma of the finest layer from the median of |w1| over the pixels that have data. A plane without any fine
        // structure (constant) has nothing to remove.
        let mut magnitudes: Vec<f32> = plane
            .iter()
            .zip(&transform.details[0])
            .filter(|(original, _)| !original.is_nan())
            .map(|(_, coefficient)| coefficient.abs())
            .collect();
        let finest_sigma = median(&mut magnitudes).unwrap_or(0.0) * MEDIAN_TO_SIGMA;
        if !(finest_sigma > 0.0) {
            return Ok(plane.to_vec());
        }

        let ratios = StarletTransform::NOISE_RATIOS;
        for layer in 0..layers {
            let threshold = strength * THRESHOLD_SIGMAS * finest_sigma * ratios[layer] / ratios[0];
            for value in &mut transform.details[layer] {
                let coefficient = *value;
                // |value| > threshold > 0 here, so the division is safe.
                *value = if coefficient.abs() > threshold {
                    coefficient - threshold * threshold / coefficient
                } else {
                    0.0
                };
            }
        }

        let mut result = transform.reconstructed();
        if has_gaps {
            for (value, original) in result.iter_mut().zip(plane) {
                if original.is_nan() {
                    *value = f32::NAN;
                }
            }
        }
        Ok(result)
    }
}

impl Default for NoiseReductionModule {
    fn default() -> NoiseReductionModule {
        NoiseReductionModule::new()
    }
}

impl ProcessingModule for NoiseReductionModule {
    fn id(&self) -> &str {
        Self::ID
    }

    fn name(&self) -> &str {
        "Noise Reduction"
    }

    fn category(&self) -> ModuleCategory {
        ModuleCategory::Detail
    }

    fn icon(&self) -> &str {
        "noise"
    }

    fn parameters(&self) -> &[ParameterDescriptor] {
        &self.parameters
    }

    fn apply(
        &self,
        image: &ImageBuffer,
        parameters: &ParameterValues,
    ) -> Result<ImageBuffer, ModuleError> {
        // Smoothing a Bayer mosaic would blend the neighbouring pixels of different colors.
        if image.channel_count() == 1 && image.metadata.bayer_pattern.is_some() {
            return Err(ModuleError::InvalidParameter {
                id: TARGET.to_string(),
                reason: tr(
                    "The image is an undebayered mosaic; noise reduction would blend its colors. Debayer it first.",
                ),
            });
        }
        let target = parameters.choice(TARGET)?;
        if target == CHROMINANCE && image.channel_count() == 1 {
            return Err(ModuleError::InvalidParameter {
                id: TARGET.to_string(),
                reason: tr(
                    "A mono image has no color to denoise. Choose All channels or Luminance only.",
                ),
            });
        }
        let strength = parameters.number(STRENGTH)? as f32;
        let layers = (parameters.number(LAYERS)?.round().max(1.0) as usize)
            .min(StarletTransform::NOISE_RATIOS.len());
        if !(strength > 0.0) {
            return Ok(image.clone());
        }
        let (width, height) = (image.width(), image.height());

        let mut result = image.clone();
        if image.channel_count() == 1 || target == ALL {
            for channel in 0..image.channel_count() {
                let range = image.channel_range(channel);
                let plane = Self::denoised(
                    &image.pixels()[range.clone()],
                    width,
                    height,
                    layers,
                    strength,
                )?;
                result.pixels_mut()[range].copy_from_slice(&plane);
            }
            return Ok(result);
        }

        // RGB, luminance or chrominance only. The planes are L = (R + G + B) / 3, c1 = R - L and c2 = B - L, which convert
        // back exactly: R = L + c1, B = L + c2, G = L - c1 - c2. A pixel with no data in some channel gets NaN in all three
        // planes and is left as it was.
        let count = image.pixels_per_channel();
        let pixels = image.pixels();
        let mut luminance = vec![0.0_f32; count];
        let mut chroma_red = vec![0.0_f32; count];
        let mut chroma_blue = vec![0.0_f32; count];
        for index in 0..count {
            let red = pixels[index];
            let green = pixels[count + index];
            let blue = pixels[2 * count + index];
            let mean = (red + green + blue) / 3.0;
            luminance[index] = mean;
            chroma_red[index] = red - mean;
            chroma_blue[index] = blue - mean;
        }
        if target == LUMINANCE {
            luminance = Self::denoised(&luminance, width, height, layers, strength)?;
        } else {
            chroma_red = Self::denoised(&chroma_red, width, height, layers, strength)?;
            chroma_blue = Self::denoised(&chroma_blue, width, height, layers, strength)?;
        }
        let output = result.pixels_mut();
        for index in 0..count {
            if luminance[index].is_nan() {
                continue;
            }
            output[index] = luminance[index] + chroma_red[index];
            output[count + index] = luminance[index] - chroma_red[index] - chroma_blue[index];
            output[2 * count + index] = luminance[index] + chroma_blue[index];
        }
        Ok(result)
    }
}
