use serde::Deserialize;

/// How far a value may be from the reference: `|actual - expected| <= abs + rel * |expected|`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tolerance {
    pub abs: f64,
    pub rel: f64,
}

impl Tolerance {
    /// The largest difference allowed at the reference value `expected`.
    pub fn allowed(&self, expected: f64) -> f64 {
        self.abs + self.rel * expected.abs()
    }
}

/// The tolerance classes of the README: what kind of arithmetic decides how far a second implementation may differ.
/// A case names its class; the numbers live only here (and in the README table, which a test keeps in step).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ToleranceClass {
    /// Copies, clamping, counts: no rounding is involved, the values must be identical.
    Exact,
    /// One to three Float32 operations per value (inversion, levels, curves, transcendental functions).
    Pointwise,
    /// Weighted sums of a neighbourhood in Float32 (blur, debayer, unsharp mask, wavelets).
    Convolution,
    /// Sums, medians and fits over a whole plane or many frames (statistics, gradient, integration).
    Accumulation,
    /// Resampling: weights from sin/cos, positions in Double, one weighted sum per value.
    Interpolation,
    /// Iterations that feed their rounding errors back (Richardson-Lucy).
    Iterative,
    /// Measured quantities of detected objects (centroids, fluxes, transforms); counts are compared exactly.
    Measured,
}

impl ToleranceClass {
    pub const ALL: [ToleranceClass; 7] = [
        ToleranceClass::Exact,
        ToleranceClass::Pointwise,
        ToleranceClass::Convolution,
        ToleranceClass::Accumulation,
        ToleranceClass::Interpolation,
        ToleranceClass::Iterative,
        ToleranceClass::Measured,
    ];

    /// The name used in the case files and the README.
    pub fn name(self) -> &'static str {
        match self {
            ToleranceClass::Exact => "exact",
            ToleranceClass::Pointwise => "pointwise",
            ToleranceClass::Convolution => "convolution",
            ToleranceClass::Accumulation => "accumulation",
            ToleranceClass::Interpolation => "interpolation",
            ToleranceClass::Iterative => "iterative",
            ToleranceClass::Measured => "measured",
        }
    }

    pub fn tolerance(self) -> Tolerance {
        let (abs, rel) = match self {
            ToleranceClass::Exact => (0.0, 0.0),
            ToleranceClass::Pointwise => (1e-6, 1e-5),
            ToleranceClass::Convolution => (1e-5, 1e-5),
            ToleranceClass::Accumulation => (1e-5, 1e-4),
            ToleranceClass::Interpolation => (2e-5, 1e-4),
            ToleranceClass::Iterative => (1e-4, 1e-3),
            ToleranceClass::Measured => (1e-3, 1e-4),
        };
        Tolerance { abs, rel }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowed_grows_with_the_reference_value() {
        let tolerance = Tolerance {
            abs: 1e-6,
            rel: 1e-5,
        };
        assert_eq!(tolerance.allowed(0.0), 1e-6);
        assert!((tolerance.allowed(-2.0) - (1e-6 + 2e-5)).abs() < 1e-15);
    }

    #[test]
    fn exact_allows_nothing_and_looser_classes_are_ordered() {
        assert_eq!(ToleranceClass::Exact.tolerance().allowed(123.0), 0.0);
        assert!(
            ToleranceClass::Pointwise.tolerance().abs < ToleranceClass::Convolution.tolerance().abs
        );
        assert!(
            ToleranceClass::Convolution.tolerance().abs < ToleranceClass::Iterative.tolerance().abs
        );
    }

    #[test]
    fn every_class_name_parses_back() {
        for class in ToleranceClass::ALL {
            let parsed: ToleranceClass =
                serde_json::from_str(&format!("\"{}\"", class.name())).unwrap();
            assert_eq!(parsed, class);
        }
    }
}
