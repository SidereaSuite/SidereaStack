//! Swift: `GaussianPSF` and `EllipticalKernel`.

use rayon::prelude::*;

use crate::error::ImageError;
use crate::gaussian_blur::{GaussianBlur, check_plane};
use crate::psf_estimation::PsfEstimator;

/// The point spread function of a restoration: a Gaussian that may be elongated and turned, as stars are when the tracking
/// drifts or the optics are tilted.
///
/// `fwhm` is the width of the *mean* of the two axes, the same quantity `Star::fwhm` and `PsfEstimate::fwhm` report (sigma^2
/// is the mean of the two axis variances), so a round PSF of this FWHM and an elongated one share their blur area.
/// `ellipticity` is the long over the short sigma (`Star::elongation`), `angle` the direction of the long axis in radians
/// from the +x axis towards +y (rows run down). From sigma^2 = (smajor^2 + sminor^2) / 2 and e = smajor / sminor follow
/// smajor^2 = 2 e^2 sigma^2 / (1 + e^2) and sminor^2 = 2 sigma^2 / (1 + e^2).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GaussianPsf {
    pub fwhm: f64,
    pub ellipticity: f64,
    pub angle: f64,
}

impl GaussianPsf {
    /// An ellipticity below this counts as round and runs the fast separable kernel with the mean sigma. 1.05 is a sigma
    /// difference of 2.4 % from the mean per axis, far below the few percent the measurement itself scatters by (stars of
    /// a round field measure 1.00 to 1.03 at an SNR of 15 and more), so nothing is lost and a round image keeps its speed
    /// and its exact result.
    pub const ROUND_ELLIPTICITY: f64 = 1.05;

    /// A PSF; an ellipticity below 1 (or NaN) becomes 1, an angle that is not finite becomes 0.
    pub fn new(fwhm: f64, ellipticity: f64, angle: f64) -> GaussianPsf {
        GaussianPsf {
            fwhm,
            ellipticity: if ellipticity.is_nan() {
                1.0
            } else {
                ellipticity.max(1.0)
            },
            angle: if angle.is_finite() { angle } else { 0.0 },
        }
    }

    /// A round PSF of this FWHM.
    pub fn round(fwhm: f64) -> GaussianPsf {
        GaussianPsf::new(fwhm, 1.0, 0.0)
    }

    /// Sigma of the Gaussian of `fwhm`: the sigma of a round PSF, the mean sigma of an elongated one.
    pub fn sigma(&self) -> f64 {
        self.fwhm / PsfEstimator::FWHM_PER_SIGMA
    }

    /// True when the PSF is close enough to round for the separable kernel ([`GaussianPsf::ROUND_ELLIPTICITY`]).
    pub fn is_round(&self) -> bool {
        self.ellipticity < Self::ROUND_ELLIPTICITY
    }

    pub fn sigma_major(&self) -> f64 {
        self.sigma()
            * (2.0 * self.ellipticity * self.ellipticity
                / (1.0 + self.ellipticity * self.ellipticity))
                .sqrt()
    }

    pub fn sigma_minor(&self) -> f64 {
        self.sigma() * (2.0 / (1.0 + self.ellipticity * self.ellipticity)).sqrt()
    }

    pub fn major_fwhm(&self) -> f64 {
        self.sigma_major() * PsfEstimator::FWHM_PER_SIGMA
    }

    pub fn minor_fwhm(&self) -> f64 {
        self.sigma_minor() * PsfEstimator::FWHM_PER_SIGMA
    }
}

/// One tap of the kernel: offset and weight.
#[derive(Debug, Clone, Copy)]
struct Tap {
    dx: i64,
    dy: i64,
    weight: f32,
}

/// The two-dimensional kernel of an elongated, turned Gaussian, applied by direct convolution.
///
/// A Gaussian whose axes do not run along the pixel rows and columns is not separable, so the cheap blur of
/// [`GaussianBlur`] does not serve it. The kernel is `w(d) ~ exp(-1/2 d^T S^-1 d)` with the covariance
/// `S = R diag(smajor^2, sminor^2) R^T`, cut at 3 sigma of its marginal along x and along y (the same cut as
/// [`GaussianBlur::kernel`], 97 % of the variance kept), taps below 1e-5 of the center left out (the corners of the box of
/// a turned ellipse) and normalized to sum 1. The radius follows the long axis, so the cost per pixel is about
/// (6 smajor)^2 / 2 multiply-adds per pass, bounded by the widest PSF accepted.
///
/// The kernel is point-symmetric, `w(-d) = w(d)`, which has two uses: only half of the taps are stored and applied in
/// pairs (`in(x + d) + in(x - d)`), and its transpose, the flipped kernel Richardson-Lucy needs for its second
/// convolution, is the kernel itself. The border is mirrored like in [`GaussianBlur`]; the plane must have no gaps (NaN),
/// `RichardsonLucy` fills them first.
#[derive(Debug, Clone)]
pub struct EllipticalKernel {
    /// The half of the taps that lie before the center in reading order are left out: `dy > 0`, or `dy == 0 && dx > 0`.
    taps: Vec<Tap>,
    center: f32,
    radius_x: usize,
    radius_y: usize,
}

impl EllipticalKernel {
    pub fn new(psf: &GaussianPsf) -> EllipticalKernel {
        let major = psf.sigma_major() * psf.sigma_major();
        let minor = psf.sigma_minor() * psf.sigma_minor();
        let (c, s) = (psf.angle.cos(), psf.angle.sin());
        let xx = major * c * c + minor * s * s;
        let yy = major * s * s + minor * c * c;
        let xy = (major - minor) * c * s;
        let determinant = major * minor;
        let radius_x = ((3.0 * xx.sqrt()).ceil() as i64).max(1);
        let radius_y = ((3.0 * yy.sqrt()).ceil() as i64).max(1);

        // exp(-1/2 d^T S^-1 d), S^-1 = [yy -xy; -xy xx] / det.
        let weight = |dx: i64, dy: i64| -> f64 {
            let (x, y) = (dx as f64, dy as f64);
            (-0.5 * (yy * x * x - 2.0 * xy * x * y + xx * y * y) / determinant).exp()
        };
        let mut sum = 1.0_f64;
        let mut kept: Vec<(i64, i64, f64)> = Vec::new();
        for dy in 0..=radius_y {
            for dx in -radius_x..=radius_x {
                if dy > 0 || dx > 0 {
                    let w = weight(dx, dy);
                    if w >= 1e-5 {
                        kept.push((dx, dy, w));
                        sum += 2.0 * w;
                    }
                }
            }
        }
        EllipticalKernel {
            center: (1.0 / sum) as f32,
            taps: kept
                .into_iter()
                .map(|(dx, dy, w)| Tap {
                    dx,
                    dy,
                    weight: (w / sum) as f32,
                })
                .collect(),
            radius_x: radius_x as usize,
            radius_y: radius_y as usize,
        }
    }

    /// `plane` (`width` x `height`, row by row) convolved with the kernel. An error if the plane does not match its
    /// dimensions.
    pub fn apply(
        &self,
        plane: &[f32],
        width: usize,
        height: usize,
    ) -> Result<Vec<f32>, ImageError> {
        check_plane(plane, width, height)?;
        Ok(self.apply_unchecked(plane, width, height))
    }

    pub(crate) fn apply_unchecked(&self, plane: &[f32], width: usize, height: usize) -> Vec<f32> {
        let (rx, ry) = (self.radius_x, self.radius_y);
        // The plane with a mirrored margin of the kernel's radius, so the loops need no border test.
        let padded_width = width + 2 * rx;
        let padded_height = height + 2 * ry;
        let mut padded = vec![0.0_f32; padded_width * padded_height];
        for py in 0..padded_height {
            let row = GaussianBlur::mirrored(py as i64 - ry as i64, height) * width;
            let line = py * padded_width;
            for px in 0..rx {
                padded[line + px] =
                    plane[row + GaussianBlur::mirrored(px as i64 - rx as i64, width)];
                padded[line + rx + width + px] =
                    plane[row + GaussianBlur::mirrored((width + px) as i64, width)];
            }
            padded[line + rx..line + rx + width].copy_from_slice(&plane[row..row + width]);
        }
        let mut output = vec![0.0_f32; plane.len()];
        crate::threads::install(|| {
            output
                .par_chunks_mut(width)
                .enumerate()
                .for_each(|(y, out)| {
                    let middle = (y + ry) * padded_width + rx;
                    for (value, &source) in out.iter_mut().zip(&padded[middle..middle + width]) {
                        *value = self.center * source;
                    }
                    for tap in &self.taps {
                        let offset = tap.dy * padded_width as i64 + tap.dx;
                        let ahead = (middle as i64 + offset) as usize;
                        let behind = (middle as i64 - offset) as usize;
                        let weight = tap.weight;
                        let (ahead, behind) = (
                            &padded[ahead..ahead + width],
                            &padded[behind..behind + width],
                        );
                        for ((value, &a), &b) in out.iter_mut().zip(ahead).zip(behind) {
                            *value += weight * (a + b);
                        }
                    }
                });
        });
        output
    }
}
