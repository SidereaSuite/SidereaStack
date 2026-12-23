//! Swift: `PSFEstimate` and `PSFEstimator`.

use crate::gaussian_psf::GaussianPsf;
use crate::star_detection::Star;
use crate::statistics::median;

/// The point spread function of an image as it is measured on its stars: the width and roundness of a star that was a
/// point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PsfEstimate {
    /// Full width at half maximum in pixels (median of the stars left after sigma clipping).
    pub fwhm: f64,
    /// Ratio of the long to the short axis of a star, median over the same stars; 1 is round.
    pub ellipticity: f64,
    /// How many stars the estimate rests on.
    pub star_count: usize,
    /// Direction of the long axis in radians, `0 ..< pi`, from the +x axis towards +y (rows run down); the circular median
    /// over the same stars. Meaningless for a round PSF.
    pub angle: f64,
}

impl PsfEstimate {
    /// The Gaussian PSF of this measurement (not snapped to round: see [`GaussianPsf::is_round`]).
    pub fn psf(&self) -> GaussianPsf {
        GaussianPsf::new(self.fwhm, self.ellipticity, self.angle)
    }

    /// FWHM along the long axis (pixels).
    pub fn major_fwhm(&self) -> f64 {
        self.psf().major_fwhm()
    }

    /// FWHM along the short axis (pixels).
    pub fn minor_fwhm(&self) -> f64 {
        self.psf().minor_fwhm()
    }

    /// Sigma of the Gaussian with this FWHM.
    pub fn sigma(&self) -> f64 {
        self.fwhm / PsfEstimator::FWHM_PER_SIGMA
    }
}

/// Measures the blur of an image on its own stars, so a restoration needs no knowledge of the optics or the seeing.
///
/// The stars come from `StarDetector`, which already leaves out saturated ones, those touching the border or a pixel
/// without data and merged or very elongated ones. Of those, the ones that measure the *blur* and nothing else are kept:
/// - **bright enough** (SNR of the peak at least the SNR level): the width of a faint star is dominated by noise, and so is
///   its elongation;
/// - **unsaturated**: the peak stays below 0.8, where a sensor or a stack is no longer linear;
/// - **typical in shape**: the elongation (long over short axis) is clipped like the width below, so a galaxy core, a hot
///   pixel pair or one star trailed by a satellite does not count, while an image whose stars are *all* trailed by a
///   tracking error is still measured;
/// - **isolated**: no other detected star within 4 times the larger of the two widths, because the wings of a neighbour add
///   to the second moments.
///
/// The widths and elongations of those stars are then combined robustly: median and scaled MAD (`1.4826 * MAD`, Hampel
/// 1974) give a center and a spread, stars further than 2.5 spreads from the center are dropped, and the median of the
/// rest is the FWHM. A few out-of-focus blobs or unresolved pairs therefore do not move it. The PSF is assumed to be the
/// same everywhere in the image.
pub struct PsfEstimator;

impl PsfEstimator {
    /// `2 * sqrt(2 ln 2)`, the FWHM of a Gaussian of sigma 1.
    pub const FWHM_PER_SIGMA: f64 = 2.3548200450309493;
    /// Fewest stars an estimate may rest on.
    pub const MINIMUM_STARS: usize = 5;
    /// The SNR a star needs, tried in turn: the first level that leaves `MINIMUM_STARS` stars is used.
    const SNR_LEVELS: [f32; 2] = [30.0, 15.0];
    const MAXIMUM_PEAK: f32 = 0.8;
    const ISOLATION_FACTOR: f64 = 4.0;
    const CLIP_SIGMAS: f64 = 2.5;
    /// Widths outside this range (pixels) are not a PSF of any telescope; the lower bound is the detector's own limit.
    const PLAUSIBLE_FWHM: std::ops::RangeInclusive<f32> = 1.0..=25.0;

    /// The stars of `stars` that qualify for the measurement (see above), from the strictest SNR level that leaves enough of
    /// them. Fewer than `MINIMUM_STARS` means the image cannot be measured; the count says how many there were at the
    /// loosest level.
    pub fn usable_stars(stars: &[Star]) -> Vec<Star> {
        let mut best = Vec::new();
        for level in Self::SNR_LEVELS {
            let usable: Vec<Star> = stars
                .iter()
                .filter(|star| {
                    !star.is_large
                        && star.snr >= level
                        && star.peak <= Self::MAXIMUM_PEAK
                        && Self::PLAUSIBLE_FWHM.contains(&star.fwhm)
                        && Self::is_isolated(star, stars)
                })
                .copied()
                .collect();
            let enough = usable.len() >= Self::MINIMUM_STARS;
            best = usable;
            if enough {
                break;
            }
        }
        best
    }

    fn is_isolated(star: &Star, stars: &[Star]) -> bool {
        for other in stars {
            if other == star {
                continue;
            }
            let reach = Self::ISOLATION_FACTOR * f64::from(star.fwhm.max(other.fwhm));
            let (dx, dy) = (other.x - star.x, other.y - star.y);
            if dx * dx + dy * dy < reach * reach {
                return false;
            }
        }
        true
    }

    /// The values within the clip range of the median of `values`. A floor on the spread (2 % of the center) keeps a field of
    /// near-identical values from clipping everything over rounding noise.
    fn clip_limits(values: &[f32]) -> (f32, f32) {
        let mut copy = values.to_vec();
        let center = median(&mut copy).unwrap_or(0.0);
        let mut deviations: Vec<f32> = values.iter().map(|value| (value - center).abs()).collect();
        let spread = (1.4826 * median(&mut deviations).unwrap_or(0.0)).max(0.02 * center);
        let limit = Self::CLIP_SIGMAS as f32 * spread;
        (center - limit, center + limit)
    }

    /// The PSF measured on `stars` (as `StarDetector` returns them, large stars included), or `None` with fewer than
    /// `MINIMUM_STARS` usable ones.
    pub fn measure(stars: &[Star]) -> Option<PsfEstimate> {
        let mut usable = Self::usable_stars(stars);
        if usable.len() < Self::MINIMUM_STARS {
            return None;
        }
        // Sigma clipping on width and elongation: center and spread from the median and MAD, so the outliers do not drag them.
        for _ in 0..5 {
            let widths: Vec<f32> = usable.iter().map(|star| star.fwhm).collect();
            let elongations: Vec<f32> = usable.iter().map(|star| star.elongation).collect();
            let (width_low, width_high) = Self::clip_limits(&widths);
            let (elongation_low, elongation_high) = Self::clip_limits(&elongations);
            let kept: Vec<Star> = usable
                .iter()
                .filter(|star| {
                    (width_low..=width_high).contains(&star.fwhm)
                        && (elongation_low..=elongation_high).contains(&star.elongation)
                })
                .copied()
                .collect();
            if kept.len() == usable.len() || kept.len() < Self::MINIMUM_STARS {
                break;
            }
            usable = kept;
        }
        let mut widths: Vec<f32> = usable.iter().map(|star| star.fwhm).collect();
        let mut elongations: Vec<f32> = usable.iter().map(|star| star.elongation).collect();
        Some(PsfEstimate {
            fwhm: f64::from(median(&mut widths)?),
            ellipticity: f64::from(median(&mut elongations)?),
            star_count: usable.len(),
            angle: Self::axis_direction(&usable),
        })
    }

    /// The common direction of the long axes of `stars`, in radians 0 ..< pi. An axis is only defined modulo pi (a star
    /// elongated at 1 degree and one at 179 degrees point almost the same way), so the angles are doubled and averaged as
    /// vectors, which closes the wrap at pi; the vectors are weighted by how far each star is from round
    /// (`elongation - 1`), because the direction of a nearly round star is noise. The result is then refined to the median
    /// of the stars' deviations from that mean direction, so a few stars trailed in a different direction (a satellite, a
    /// pair) do not pull it, as they do not pull the median width.
    pub fn axis_direction(stars: &[Star]) -> f64 {
        if stars.is_empty() {
            return 0.0;
        }
        let (mut cosine, mut sine, mut weight_sum) = (0.0_f64, 0.0_f64, 0.0_f64);
        for star in stars {
            let weight = f64::from((star.elongation - 1.0).max(0.0));
            cosine += weight * (2.0 * f64::from(star.angle)).cos();
            sine += weight * (2.0 * f64::from(star.angle)).sin();
            weight_sum += weight;
        }
        if weight_sum <= 0.0 {
            // All round: any direction is as good as another; plain average of the unit vectors.
            for star in stars {
                cosine += (2.0 * f64::from(star.angle)).cos();
                sine += (2.0 * f64::from(star.angle)).sin();
            }
        }
        let mean = 0.5 * sine.atan2(cosine);
        let mut deviations: Vec<f32> = stars
            .iter()
            .map(|star| {
                let mut difference = f64::from(star.angle) - mean;
                // Fold into (-pi/2, pi/2]: the smallest signed turn between two axes.
                difference -= std::f64::consts::PI * (difference / std::f64::consts::PI).round();
                difference as f32
            })
            .collect();
        let mut angle = mean + f64::from(median(&mut deviations).unwrap_or(0.0));
        angle %= std::f64::consts::PI;
        if angle < 0.0 {
            angle + std::f64::consts::PI
        } else {
            angle
        }
    }
}
