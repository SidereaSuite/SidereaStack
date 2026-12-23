//! Swift: `CatalogColorFit`.

use std::fmt;

use crate::star_color_model::StarColorRatios;

/// Fewest usable stars the fit accepts; as in the Stars mode of Color Calibration, fewer give an estimate one odd star can
/// decide.
pub const MINIMUM_STARS: usize = 5;

/// Rounds of sigma clipping at most; a clean sample converges in one or two.
const CLIPPING_ROUNDS: usize = 5;
const CLIPPING_SIGMAS: f64 = 3.0;
/// A floor for σ in log space (0.01 %), so a field whose stars agree to the last digit does not clip on rounding noise.
const MINIMUM_SIGMA: f64 = 1e-4;

/// One star of the fit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CatalogFitStar {
    /// The star's flux (background subtracted, e.g. from `ImageBuffer::aperture_photometry`) in each channel.
    pub measured_red: f64,
    pub measured_green: f64,
    pub measured_blue: f64,
    /// What the catalog and the camera model say the ratios should be ([`crate::StarColorModel::expected_ratios`]).
    pub expected: StarColorRatios,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CatalogFitResult {
    /// Multipliers for the red and the blue channel; the green channel stays as it is (factor 1).
    pub red_factor: f64,
    pub blue_factor: f64,
    /// Stars that decided the result, and stars clipped as outliers.
    pub stars_used: usize,
    pub stars_rejected: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogFitError {
    /// `count` stars had a usable measurement and expectation, `needed` is [`MINIMUM_STARS`].
    TooFewStars { count: usize, needed: usize },
}

impl fmt::Display for CatalogFitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let CatalogFitError::TooFewStars { count, needed } = self;
        write!(f, "Only {count} usable stars, {needed} are needed.")
    }
}

impl std::error::Error for CatalogFitError {}

/// The channel factors that turn the measured colors of stars into the colors the catalog says they have.
///
/// A camera with a color cast, a filter or a sensor that does not match the model measures every star with its red and
/// blue signal scaled by the same factors against the green signal. For one star the needed correction is therefore
/// `expected ratio / measured ratio`, once for red over green and once for blue over green; all stars should agree,
/// whatever their temperature. The estimate is robust against stars that do not: a blend, a mismatched catalog star or a
/// variable star. The corrections are taken in log space (so 2× and ½× are equally far from 1), stars whose correction
/// lies more than 3 σ from the median in either channel are clipped (σ is 1.4826 times the median absolute deviation, which
/// the outliers themselves cannot inflate) in up to 5 rounds, and the result is the median of what is left.
///
/// Stars with a flux or an expected ratio that is not a positive finite number are left out and not counted.
pub fn fit_catalog_colors(stars: &[CatalogFitStar]) -> Result<CatalogFitResult, CatalogFitError> {
    let mut corrections: Vec<(f64, f64)> = Vec::new();
    for star in stars {
        let values = [
            star.measured_red,
            star.measured_green,
            star.measured_blue,
            star.expected.red_over_green,
            star.expected.blue_over_green,
        ];
        if !values.iter().all(|value| value.is_finite() && *value > 0.0) {
            continue;
        }
        corrections.push((
            (star.expected.red_over_green * star.measured_green / star.measured_red).ln(),
            (star.expected.blue_over_green * star.measured_green / star.measured_blue).ln(),
        ));
    }
    if corrections.len() < MINIMUM_STARS {
        return Err(CatalogFitError::TooFewStars {
            count: corrections.len(),
            needed: MINIMUM_STARS,
        });
    }

    let mut kept: Vec<usize> = (0..corrections.len()).collect();
    for _ in 0..CLIPPING_ROUNDS {
        let red: Vec<f64> = kept.iter().map(|&index| corrections[index].0).collect();
        let blue: Vec<f64> = kept.iter().map(|&index| corrections[index].1).collect();
        let (red_median, red_sigma) = median_and_sigma(&red);
        let (blue_median, blue_sigma) = median_and_sigma(&blue);
        let next: Vec<usize> = kept
            .iter()
            .copied()
            .filter(|&index| {
                (corrections[index].0 - red_median).abs() <= CLIPPING_SIGMAS * red_sigma
                    && (corrections[index].1 - blue_median).abs() <= CLIPPING_SIGMAS * blue_sigma
            })
            .collect();
        // Clipping that would leave too few stars is not trusted: keep the stars of the last round.
        if next.len() == kept.len() || next.len() < MINIMUM_STARS {
            break;
        }
        kept = next;
    }
    let red: Vec<f64> = kept.iter().map(|&index| corrections[index].0).collect();
    let blue: Vec<f64> = kept.iter().map(|&index| corrections[index].1).collect();
    Ok(CatalogFitResult {
        red_factor: median(&red).exp(),
        blue_factor: median(&blue).exp(),
        stars_used: kept.len(),
        stars_rejected: corrections.len() - kept.len(),
    })
}

fn median(values: &[f64]) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let middle = sorted.len() / 2;
    if sorted.len().is_multiple_of(2) {
        (sorted[middle - 1] + sorted[middle]) / 2.0
    } else {
        sorted[middle]
    }
}

fn median_and_sigma(values: &[f64]) -> (f64, f64) {
    let center = median(values);
    let deviations: Vec<f64> = values.iter().map(|value| (value - center).abs()).collect();
    (center, (1.4826 * median(&deviations)).max(MINIMUM_SIGMA))
}
