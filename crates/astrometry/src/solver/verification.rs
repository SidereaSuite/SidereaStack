//! Swift: `MagnitudeProfile` and `FalseAlarm` (`Verification.swift`).

use crate::star_catalog::StarCatalog;

/// How many catalog stars are brighter than a magnitude, over the whole sky. Turns "I want about N reference stars in this
/// field" into a magnitude limit without looking at the field first.
#[derive(Debug, Clone)]
pub struct MagnitudeProfile {
    /// Cumulative number of stars with magnitude below the upper edge of each bin.
    cumulative: Vec<usize>,
    pub faintest: f64,
}

const BIN_WIDTH: f64 = 0.1;
const LOWEST: f64 = -2.0;

impl MagnitudeProfile {
    pub fn new(catalog: &StarCatalog) -> MagnitudeProfile {
        let mut counts = vec![0usize; 150];
        catalog.for_each_star(|star| {
            let bin = ((star.magnitude - LOWEST) / BIN_WIDTH).floor();
            let bin = (bin.max(0.0) as usize).min(counts.len() - 1);
            counts[bin] += 1;
        });
        let mut total = 0;
        let cumulative = counts
            .iter()
            .map(|count| {
                total += count;
                total
            })
            .collect();
        MagnitudeProfile {
            cumulative,
            faintest: catalog.info.magnitude_limit,
        }
    }

    /// The magnitude limit at which the whole-sky average has `stars` stars in `area_square_degrees`.
    pub fn limit(&self, stars: f64, area_square_degrees: f64) -> f64 {
        let wanted = stars / area_square_degrees.max(1e-6) * 41_253.0;
        for (bin, count) in self.cumulative.iter().enumerate() {
            if *count as f64 >= wanted {
                return LOWEST + (bin + 1) as f64 * BIN_WIDTH;
            }
        }
        self.faintest
    }
}

/// Natural logarithm of the gamma function (Lanczos approximation, g = 7, accurate to about 1e-15 for positive arguments).
fn ln_gamma(x: f64) -> f64 {
    const COEFFICIENTS: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    if x < 0.5 {
        // Reflection formula.
        return (std::f64::consts::PI / (std::f64::consts::PI * x).sin()).ln() - ln_gamma(1.0 - x);
    }
    let x = x - 1.0;
    let mut sum = COEFFICIENTS[0];
    let t = x + 7.5;
    for (i, c) in COEFFICIENTS.iter().enumerate().skip(1) {
        sum += c / (x + i as f64);
    }
    0.5 * (2.0 * std::f64::consts::PI).ln() + (x + 0.5) * t.ln() - t + sum.ln()
}

/// The false-alarm probability of a verified match, a simplified form of the Bayesian test of Lang et al. 2010 (section
/// 3.2).
///
/// Under the hypothesis that the solution is wrong, the detected stars are unrelated to the reference stars: each reference
/// star that falls into the frame lands within the match radius `r` of some detected star with probability
/// `p0 = 1 - exp(-K * pi * r^2 / A)` (K detected stars, frame area A; a uniform background). The number of matches is then
/// binomial(N, p0) for N reference stars in the frame. The false-alarm probability of m matches is the tail
/// `P(X >= m')`, `m' = m - 4` because a fit of an affine model to the matches explains up to the first few for free.
/// Returned as log10; the caller accepts below `PlateSolver::ACCEPTANCE_LOG_FALSE_ALARM`.
pub fn log10_false_alarm(
    matches: usize,
    candidates: usize,
    detected: usize,
    radius: f64,
    area: f64,
) -> f64 {
    let adjusted = matches as i64 - 4;
    if adjusted <= 0 || candidates == 0 {
        return 0.0;
    }
    let adjusted = adjusted as usize;
    let p = (1.0 - (-(detected as f64) * std::f64::consts::PI * radius * radius / area).exp())
        .clamp(1e-12, 0.5);
    let n = candidates as f64;
    // log of one term, then the tail by log-sum-exp (terms fall quickly once m' is above the mean).
    let log_term = |k: usize| {
        let kk = k as f64;
        ln_gamma(n + 1.0) - ln_gamma(kk + 1.0) - ln_gamma(n - kk + 1.0)
            + kk * p.ln()
            + (n - kk) * (-p).ln_1p()
    };
    if adjusted > candidates {
        return f64::NEG_INFINITY;
    }
    // The whole tail, k = m' ... N. Past the mode the terms fall, so the sum stops once they are negligible.
    let mode = ((n + 1.0) * p) as usize;
    let mut terms: Vec<f64> = Vec::new();
    let mut peak = f64::NEG_INFINITY;
    for k in adjusted..=candidates {
        let term = log_term(k);
        terms.push(term);
        peak = peak.max(term);
        if k > mode && term < peak - 40.0 {
            break;
        }
    }
    let sum: f64 = terms.iter().map(|t| (t - peak).exp()).sum();
    (peak + sum.ln()) / std::f64::consts::LN_10
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ln_gamma_matches_known_factorials() {
        // ln(n!) = ln_gamma(n + 1)
        let mut factorial = 1.0_f64;
        for n in 1..=20u32 {
            factorial *= f64::from(n);
            assert!(
                (ln_gamma(f64::from(n) + 1.0) - factorial.ln()).abs() < 1e-11,
                "n = {n}"
            );
        }
        assert!((ln_gamma(0.5) - std::f64::consts::PI.sqrt().ln()).abs() < 1e-12);
    }

    #[test]
    fn false_alarm_falls_with_more_matches_and_is_exact_for_a_small_case() {
        // N = 10, p = 0.5 would give P(X >= 4); with the clamp p = 0.5 and adjusted = 4: sum_{k>=4} C(10,k)/1024 = 848/1024.
        let log_p = log10_false_alarm(
            8,
            10,
            1,
            (std::f64::consts::LN_2 / std::f64::consts::PI).sqrt(),
            1.0,
        );
        assert!(
            (log_p - (848.0_f64 / 1024.0).log10()).abs() < 1e-9,
            "{log_p}"
        );
        let few = log10_false_alarm(12, 50, 60, 3.0, 4_000_000.0);
        let many = log10_false_alarm(25, 50, 60, 3.0, 4_000_000.0);
        assert!(many < few);
        assert_eq!(log10_false_alarm(4, 50, 60, 3.0, 4e6), 0.0);
    }
}
