//! Swift: `NoiseEstimate` and `RichardsonLucy` (Richardson-Lucy deconvolution of one plane with a Gaussian PSF).

// `!(a > b)` is not `a <= b` for NaN: a NaN strength or iteration count means no work, as in Swift's `guard`.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use rayon::prelude::*;

use crate::error::ImageError;
use crate::gaussian_blur::{GaussianBlur, blurred_complete_into, check_plane};
use crate::gaussian_psf::{EllipticalKernel, GaussianPsf};
use crate::statistics::median;

/// Elements per parallel work item of the element-wise passes.
const CHUNK: usize = 1 << 16;

/// Noise level of an image without a model of its content.
pub struct NoiseEstimate;

impl NoiseEstimate {
    /// Sigma of the noise of `plane` (`width` x `height`, row by row), robust against stars and structure: the plane is
    /// filtered with the 3 x 3 mask `[1 -2 1; -2 4 -2; 1 -2 1]`, which cancels everything that is smooth (constants, ramps,
    /// the slow structure of a nebula) and turns white noise of sigma into a response of sigma * 6 (J. Immerkaer, "Fast
    /// Noise Variance Estimation", Computer Vision and Image Understanding 64, 1996). The scaled median of the absolute
    /// response (`1.4826 * median / 6`) replaces the mean of the original, so the few pixels at a star's edge do not count.
    /// Every second pixel of every second row is used; pixels with a non-finite neighbour are skipped. 0 when no pixel
    /// qualifies (or the plane does not match its dimensions).
    pub fn sigma(plane: &[f32], width: usize, height: usize) -> f32 {
        if width < 3 || height < 3 || plane.len() != width * height {
            return 0.0;
        }
        let mut responses: Vec<f32> = Vec::with_capacity((width / 2) * (height / 2));
        for y in (1..height - 1).step_by(2) {
            let (above, here, below) = ((y - 1) * width, y * width, (y + 1) * width);
            for x in (1..width - 1).step_by(2) {
                let (a, b, c) = (plane[above + x - 1], plane[above + x], plane[above + x + 1]);
                let (d, e, f) = (plane[here + x - 1], plane[here + x], plane[here + x + 1]);
                let (g, h, i) = (plane[below + x - 1], plane[below + x], plane[below + x + 1]);
                let response = (a + c + g + i) - 2.0 * (b + d + f + h) + 4.0 * e;
                if response.is_finite() {
                    responses.push(response.abs());
                }
            }
        }
        match median(&mut responses) {
            Some(middle) => 1.4826 * middle / 6.0,
            None => 0.0,
        }
    }
}

/// Richardson-Lucy deconvolution of one plane with a Gaussian PSF.
///
/// Richardson-Lucy (W. H. Richardson, "Bayesian-based iterative method of image restoration", JOSA 62, 1972; L. B. Lucy,
/// "An iterative technique for the rectification of observed distributions", Astronomical Journal 79, 1974) finds the
/// image `u` that, blurred with the PSF `H`, is most likely to have produced the observed image `d` under Poisson
/// statistics. Starting from `u = d` it repeats
///
/// ```text
/// u <- u * H^T( d / (H u) )
/// ```
///
/// which keeps `u` positive and its total flux constant. A Gaussian PSF is point-symmetric, so `H` equals its own
/// transpose: the second convolution uses the same kernel as the first. A round PSF is separable and both convolutions are
/// the [`GaussianBlur`] (mirrored border): O(pixels * kernel width), no FFT. An elongated PSF ([`GaussianPsf`], ellipticity
/// from [`GaussianPsf::ROUND_ELLIPTICITY`] on) is not separable at an arbitrary angle and runs as the two-dimensional
/// [`EllipticalKernel`].
///
/// The iteration fits the noise too and so amplifies it. Following Lucy ("Optimum strategies for inverse problems in
/// statistical astronomy", Astronomy & Astrophysics 289, 1994) and R. L. White ("Image restoration using the damped
/// Richardson-Lucy method", SPIE 2198, 1994), the correction is damped where the data agree with the model within the
/// noise: with `D = d - H u`, the ratio `d / (H u) = 1 + D / (H u)` becomes `1 + w * D / (H u)`,
/// `w = D^2 / (D^2 + (T s)^2)`, `s` the noise of the data and `T = 3 * damping`. A difference well above the noise passes
/// (w -> 1), one below it is held back (w -> 0), so flat sky stays calm.
pub struct RichardsonLucy;

/// How the plane is blurred: the separable Gaussian of a round PSF, or the kernel of an elongated one.
enum Blur {
    Round { sigma: f64 },
    Elliptical(EllipticalKernel),
}

impl Blur {
    /// `plane` blurred into `output`; `scratch` is the round blur's buffer for its horizontal pass. The iteration only holds
    /// finite values, so the round blur takes the path without gaps.
    fn apply_into(
        &self,
        plane: &[f32],
        output: &mut [f32],
        scratch: &mut [f32],
        width: usize,
        height: usize,
    ) {
        match self {
            Blur::Round { sigma } => {
                let kernel = GaussianBlur::kernel(*sigma);
                blurred_complete_into(
                    plane,
                    output,
                    scratch,
                    width,
                    height,
                    &kernel,
                    kernel.len() / 2,
                );
            }
            Blur::Elliptical(kernel) => {
                output.copy_from_slice(&kernel.apply_unchecked(plane, width, height));
            }
        }
    }
}

impl RichardsonLucy {
    /// Damping 1 holds back differences up to three times the noise.
    const DAMPING_SIGMAS: f64 = 3.0;

    /// `plane` restored with a Gaussian PSF of standard deviation `sigma` pixels after `iterations` steps; a fraction blends
    /// the next step in (`iterations = 2.5` is the midway between the second and the third step), so a slider moves the
    /// result smoothly. With `iterations <= 0`, `sigma <= 0` or no finite pixel the plane is returned as it is.
    /// `noise_sigma` is the noise of the plane ([`NoiseEstimate`]), `damping` is 0 (plain Richardson-Lucy) to 1.
    ///
    /// Pixels that are not finite are no data: they stay as they are, and during the iteration they hold the median of the
    /// others so that they neither spread nor leave a hole. Values may be negative: the plane is shifted so its minimum is
    /// a small positive number, as the multiplicative update needs, and shifted back afterwards.
    pub fn restore(
        plane: &[f32],
        width: usize,
        height: usize,
        sigma: f64,
        iterations: f64,
        noise_sigma: f32,
        damping: f64,
    ) -> Result<Vec<f32>, ImageError> {
        Self::restore_with(
            plane,
            width,
            height,
            &Blur::Round { sigma },
            iterations,
            noise_sigma,
            damping,
        )
    }

    /// `restore` with a PSF that may be elongated and turned: a round one ([`GaussianPsf::is_round`]) takes the separable
    /// path with the same sigma as [`RichardsonLucy::restore`], so a round image gets exactly the same result; any other
    /// runs the two-dimensional kernel.
    pub fn restore_psf(
        plane: &[f32],
        width: usize,
        height: usize,
        psf: &GaussianPsf,
        iterations: f64,
        noise_sigma: f32,
        damping: f64,
    ) -> Result<Vec<f32>, ImageError> {
        let blur = if psf.is_round() {
            Blur::Round { sigma: psf.sigma() }
        } else {
            Blur::Elliptical(EllipticalKernel::new(psf))
        };
        Self::restore_with(
            plane,
            width,
            height,
            &blur,
            iterations,
            noise_sigma,
            damping,
        )
    }

    fn restore_with(
        plane: &[f32],
        width: usize,
        height: usize,
        blur: &Blur,
        iterations: f64,
        noise_sigma: f32,
        damping: f64,
    ) -> Result<Vec<f32>, ImageError> {
        check_plane(plane, width, height)?;
        Ok(Self::restore_unchecked(
            plane,
            width,
            height,
            blur,
            iterations,
            noise_sigma,
            damping,
        ))
    }

    pub(crate) fn restore_psf_unchecked(
        plane: &[f32],
        width: usize,
        height: usize,
        psf: &GaussianPsf,
        iterations: f64,
        noise_sigma: f32,
        damping: f64,
    ) -> Vec<f32> {
        let blur = if psf.is_round() {
            Blur::Round { sigma: psf.sigma() }
        } else {
            Blur::Elliptical(EllipticalKernel::new(psf))
        };
        Self::restore_unchecked(
            plane,
            width,
            height,
            &blur,
            iterations,
            noise_sigma,
            damping,
        )
    }

    fn restore_unchecked(
        plane: &[f32],
        width: usize,
        height: usize,
        blur: &Blur,
        iterations: f64,
        noise_sigma: f32,
        damping: f64,
    ) -> Vec<f32> {
        if let Blur::Round { sigma } = blur
            && !(*sigma > 0.0)
        {
            return plane.to_vec();
        }
        if !(iterations > 0.0) {
            return plane.to_vec();
        }
        let mut valid: Vec<f32> = plane.iter().copied().filter(|v| v.is_finite()).collect();
        if valid.is_empty() {
            return plane.to_vec();
        }
        let lowest = valid.iter().copied().fold(f32::INFINITY, f32::min);
        let fill = median(&mut valid).unwrap_or(0.0);
        // The floor keeps H u away from 0 where the data are at the floor; it is a fraction of the noise.
        let floor = noise_sigma.max(1e-4);
        let shift: f32 = if lowest < floor { floor - lowest } else { 0.0 };

        let observed: Vec<f32> = plane
            .iter()
            .map(|&value| {
                if value.is_finite() {
                    value + shift
                } else {
                    fill + shift
                }
            })
            .collect();
        let mut estimate = observed.clone();

        let threshold = (Self::DAMPING_SIGMAS * damping.clamp(0.0, 1.0)) as f32 * noise_sigma;
        let whole = iterations.floor() as usize;
        let fraction = (iterations - whole as f64) as f32;
        // The buffers of the iteration, allocated once: the next estimate, the ratio and the blur's horizontal pass.
        let mut buffers = Buffers {
            next: vec![0.0_f32; estimate.len()],
            ratio: vec![0.0_f32; estimate.len()],
            scratch: vec![0.0_f32; estimate.len()],
        };
        for _ in 0..whole {
            Self::step(
                &estimate,
                &observed,
                &mut buffers,
                width,
                height,
                blur,
                threshold,
            );
            std::mem::swap(&mut estimate, &mut buffers.next);
        }
        if fraction > 0.0 {
            Self::step(
                &estimate,
                &observed,
                &mut buffers,
                width,
                height,
                blur,
                threshold,
            );
            for (value, &after) in estimate.iter_mut().zip(&buffers.next) {
                *value += fraction * (after - *value);
            }
        }

        let mut result = plane.to_vec();
        for (value, &restored) in result.iter_mut().zip(&estimate) {
            if value.is_finite() {
                *value = restored - shift;
            }
        }
        result
    }

    /// One damped Richardson-Lucy update of `estimate` towards `observed`, into `buffers.next`.
    fn step(
        estimate: &[f32],
        observed: &[f32],
        buffers: &mut Buffers,
        width: usize,
        height: usize,
        blur: &Blur,
        threshold: f32,
    ) {
        let Buffers {
            next,
            ratio,
            scratch,
        } = buffers;
        blur.apply_into(estimate, ratio, scratch, width, height);
        let squared_threshold = threshold * threshold;
        crate::threads::install(|| {
            ratio
                .par_chunks_mut(CHUNK)
                .zip(observed.par_chunks(CHUNK))
                .for_each(|(ratio_chunk, observed_chunk)| {
                    for (value, &data) in ratio_chunk.iter_mut().zip(observed_chunk) {
                        let model = value.max(1e-12);
                        let difference = data - model;
                        let squared = difference * difference;
                        let weight = if squared_threshold > 0.0 {
                            squared / (squared + squared_threshold)
                        } else {
                            1.0
                        };
                        *value = 1.0 + weight * difference / model;
                    }
                });
        });
        // H^T is H for a symmetric PSF (see above).
        blur.apply_into(ratio, next, scratch, width, height);
        crate::threads::install(|| {
            next.par_chunks_mut(CHUNK)
                .zip(estimate.par_chunks(CHUNK))
                .for_each(|(next_chunk, estimate_chunk)| {
                    for (value, &current) in next_chunk.iter_mut().zip(estimate_chunk) {
                        *value = current * value.max(0.0);
                    }
                });
        });
    }
}

/// The planes one iteration works in, so the loop allocates nothing.
struct Buffers {
    next: Vec<f32>,
    ratio: Vec<f32>,
    scratch: Vec<f32>,
}
