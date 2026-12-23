//! Swift: `StarMask`, the soft mask that covers detected stars.

// `!(softness > 0.0)` is not `softness <= 0.0` for NaN: a NaN softness counts as 0, as in Swift's `guard softness > 0`.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use crate::error::ImageError;
use crate::gaussian_blur::GaussianBlur;
use crate::star_detection::Star;

/// A soft mask that covers detected stars: 1 on a star, 0 away from it, a smooth ramp in between.
///
/// Every star becomes a disc around its centroid with radius `FWHM_MULTIPLE * FWHM + growth`; a Gaussian profile has fallen
/// to about 0.2 % of its peak at 1.5 FWHM, so the disc takes in the whole visible star and `growth` adds a safety margin
/// for halos and for stars that are wider than their detection suggests. The binary union of the discs is then feathered
/// with the Gaussian blur of [`GaussianBlur`], so the edge of the mask is a ramp instead of a hard ring: the blurred mask
/// is 0.5 on the rim of a disc, close to 1 inside and exactly 0 beyond the reach of the kernel (3 sigma, rounded up),
/// where the blur sums only zeros.
///
/// The feather sigma follows the stars, `softness * 0.6 * median FWHM` with a floor of 1 pixel, so the mask looks the same
/// at any scale of the same image. The default softness of 0.5 gives `0.3 * median FWHM`; a softness of 0 skips the blur
/// and leaves the hard edge of the discs.
pub struct StarMask;

impl StarMask {
    /// Disc radius in units of the star's FWHM.
    pub const FWHM_MULTIPLE: f64 = 1.5;

    /// Softness that gives the feather the star modules always used (`0.3 * median FWHM`).
    pub const DEFAULT_SOFTNESS: f64 = 0.5;

    /// The sigma in pixels of the Gaussian that feathers the edge: `softness * 0.6 * median FWHM`, at least 1 pixel. `None`
    /// for no stars.
    pub fn feather_sigma(stars: &[Star], softness: f64) -> Option<f64> {
        if stars.is_empty() {
            return None;
        }
        let mut widths: Vec<f64> = stars.iter().map(|star| f64::from(star.fwhm)).collect();
        widths.sort_by(f64::total_cmp);
        Some((softness * 0.6 * widths[widths.len() / 2]).max(1.0))
    }

    /// Plane of `width` x `height` mask values (row by row) in 0...1 for `stars`, with `growth` extra pixels on every disc
    /// radius and an edge feathered by `softness` (0 = hard edge, see above; negative or NaN counts as 0). Without stars the
    /// plane is all zeros. An error for an empty image.
    pub fn make(
        stars: &[Star],
        width: usize,
        height: usize,
        growth: f64,
        softness: f64,
    ) -> Result<Vec<f32>, ImageError> {
        if width == 0 || height == 0 {
            return Err(ImageError::EmptyImage { width, height });
        }
        Ok(Self::build(stars, width, height, growth, softness))
    }

    /// [`StarMask::make`] for an image that has pixels.
    pub(crate) fn build(
        stars: &[Star],
        width: usize,
        height: usize,
        growth: f64,
        softness: f64,
    ) -> Vec<f32> {
        let mut mask = vec![0.0_f32; width * height];
        if stars.is_empty() {
            return mask;
        }
        for star in stars {
            let radius = Self::FWHM_MULTIPLE * f64::from(star.fwhm) + growth.max(0.0);
            let squared_radius = radius * radius;
            let min_y = (star.y - radius).ceil().max(0.0) as usize;
            let max_y = ((star.y + radius).floor().min(height as f64 - 1.0)) as i64;
            let min_x = (star.x - radius).ceil().max(0.0) as usize;
            let max_x = ((star.x + radius).floor().min(width as f64 - 1.0)) as i64;
            if min_y as i64 > max_y || min_x as i64 > max_x {
                continue;
            }
            for y in min_y..=max_y as usize {
                let dy = y as f64 - star.y;
                for x in min_x..=max_x as usize {
                    let dx = x as f64 - star.x;
                    if dx * dx + dy * dy <= squared_radius {
                        mask[y * width + x] = 1.0;
                    }
                }
            }
        }
        if !(softness > 0.0) {
            return mask;
        }
        let feather = Self::feather_sigma(stars, softness).unwrap_or(1.0);
        let mut feathered = GaussianBlur::blurred_unchecked(&mask, width, height, feather);
        // The normalized kernel can sum to a hair below 1 in Float; a pixel in the middle of a disc is a full 1.
        for value in &mut feathered {
            if *value > 0.9999 {
                *value = 1.0;
            }
        }
        feathered
    }
}
