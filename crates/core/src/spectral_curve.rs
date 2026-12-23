//! Swift: `SpectralCurve` (a curve over the wavelength, read by linear interpolation) and `ImportedSpectralCurve` (the value
//! of a spectral curve parameter: a name and such a curve, stored as `{"name": "…", "samples": [[nm, value], …]}`).

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::core_texts::trf;

/// Why samples are not a spectral curve. `line` is the 1-based position of the sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpectralCurveError {
    TooFewPoints { count: usize },
    NotNumeric { line: usize },
    Negative { line: usize },
    NotIncreasing { line: usize },
}

impl fmt::Display for SpectralCurveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&match self {
            SpectralCurveError::TooFewPoints { count } => trf(
                "A spectral curve needs at least 2 points (found: %d).",
                &[count],
            ),
            SpectralCurveError::NotNumeric { line } => trf(
                "Line %d is not a \"wavelength,value\" pair of finite numbers.",
                &[line],
            ),
            SpectralCurveError::Negative { line } => {
                trf("Line %d has a negative wavelength or value.", &[line])
            }
            SpectralCurveError::NotIncreasing { line } => trf(
                "The wavelengths must increase strictly; line %d does not.",
                &[line],
            ),
        })
    }
}

impl std::error::Error for SpectralCurveError {}

/// A curve over the wavelength, given by samples and read by linear interpolation: the quantum efficiency of a sensor, the
/// transmission of a filter, or their product. Wavelengths are in nanometres and strictly increasing, values are not
/// negative. Outside the sampled range the curve is zero, so a filter that is only measured over 400...700 nm lets nothing
/// through beyond it.
#[derive(Debug, Clone, PartialEq)]
pub struct SpectralCurve {
    /// `(wavelength in nanometres, value)`, strictly ascending in the wavelength.
    samples: Vec<(f64, f64)>,
}

impl SpectralCurve {
    /// An error when there are fewer than 2 samples, a value is not finite or negative, or the wavelengths do not increase
    /// strictly. `line` in the error is the 1-based position of the sample.
    pub fn new(samples: Vec<(f64, f64)>) -> Result<SpectralCurve, SpectralCurveError> {
        let rows: Vec<(usize, (f64, f64))> = samples
            .into_iter()
            .enumerate()
            .map(|(index, sample)| (index + 1, sample))
            .collect();
        SpectralCurve::from_rows(rows)
    }

    /// Reads lines of `wavelength,value` (comma or semicolon, spaces around the numbers allowed). Blank lines and lines
    /// starting with `#` are skipped, and so is one header line: the first line with data if its wavelength is not a number.
    /// `line` in the error is the 1-based line of the text.
    pub fn from_csv(text: &str) -> Result<SpectralCurve, SpectralCurveError> {
        let mut rows: Vec<(usize, (f64, f64))> = Vec::new();
        let mut saw_header_candidate = false;
        // "\r\n" is one line break, as it is for Swift's `Character`.
        let text = text.replace("\r\n", "\n");
        let is_newline = |c: char| {
            matches!(
                c,
                '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}'
            )
        };
        for (offset, raw_line) in text.split(is_newline).enumerate() {
            let line = offset + 1;
            let line_text = raw_line.trim();
            if line_text.is_empty() || line_text.starts_with('#') {
                continue;
            }
            let fields: Vec<&str> = line_text.split([',', ';']).map(str::trim).collect();
            if rows.is_empty() && !saw_header_candidate && fields[0].parse::<f64>().is_err() {
                saw_header_candidate = true;
                continue;
            }
            saw_header_candidate = true;
            let parsed = match fields.as_slice() {
                [wavelength, value] => wavelength
                    .parse::<f64>()
                    .ok()
                    .zip(value.parse::<f64>().ok()),
                _ => None,
            };
            let Some(sample) = parsed else {
                return Err(SpectralCurveError::NotNumeric { line });
            };
            rows.push((line, sample));
        }
        SpectralCurve::from_rows(rows)
    }

    fn from_rows(rows: Vec<(usize, (f64, f64))>) -> Result<SpectralCurve, SpectralCurveError> {
        for (index, &(line, (wavelength, value))) in rows.iter().enumerate() {
            if !wavelength.is_finite() || !value.is_finite() {
                return Err(SpectralCurveError::NotNumeric { line });
            }
            if wavelength < 0.0 || value < 0.0 {
                return Err(SpectralCurveError::Negative { line });
            }
            if index > 0 && wavelength <= rows[index - 1].1.0 {
                return Err(SpectralCurveError::NotIncreasing { line });
            }
        }
        if rows.len() < 2 {
            return Err(SpectralCurveError::TooFewPoints { count: rows.len() });
        }
        Ok(SpectralCurve {
            samples: rows.into_iter().map(|(_, sample)| sample).collect(),
        })
    }

    /// `(wavelength in nanometres, value)`, sorted by the wavelength.
    pub fn samples(&self) -> &[(f64, f64)] {
        &self.samples
    }

    /// The value at `wavelength` nanometres: linear between the neighbouring samples, 0 outside the first and the last.
    pub fn value_at_nm(&self, wavelength: f64) -> f64 {
        let (Some(first), Some(last)) = (self.samples.first(), self.samples.last()) else {
            return 0.0;
        };
        // Written so that NaN is outside, as in Swift.
        if !(wavelength >= first.0 && wavelength <= last.0) {
            return 0.0;
        }
        // First sample at or above the wavelength.
        let upper_index = self.samples.partition_point(|sample| sample.0 < wavelength);
        let upper = self.samples[upper_index];
        if upper.0 == wavelength || upper_index == 0 {
            return upper.1;
        }
        let lower = self.samples[upper_index - 1];
        let fraction = (wavelength - lower.0) / (upper.0 - lower.0);
        lower.1 + fraction * (upper.1 - lower.1)
    }

    /// The product of two curves, e.g. a sensor's quantum efficiency times a filter's transmission, sampled at the sample
    /// wavelengths of both curves that lie within the range both are defined on (a curve is zero outside its own range, so
    /// the product is too). Between the samples the result is linear, which is not the exact product of two linear pieces:
    /// the interpolation is off by at most `Δa · Δb / 4` in a segment where the curves change by `Δa` and `Δb`.
    ///
    /// `None` if the ranges overlap in less than a whole interval (disjoint, or touching in one wavelength): nothing passes.
    pub fn multiplied_by(&self, other: &SpectralCurve) -> Option<SpectralCurve> {
        let (first, last) = (self.samples.first()?.0, self.samples.last()?.0);
        let (other_first, other_last) = (other.samples.first()?.0, other.samples.last()?.0);
        let from = first.max(other_first);
        let to = last.min(other_last);
        if from >= to {
            return None;
        }
        let mut wavelengths: Vec<f64> = self
            .samples
            .iter()
            .chain(&other.samples)
            .map(|sample| sample.0)
            .filter(|&wavelength| wavelength >= from && wavelength <= to)
            .collect();
        wavelengths.sort_by(f64::total_cmp);
        let mut product: Vec<(f64, f64)> = Vec::with_capacity(wavelengths.len());
        for wavelength in wavelengths {
            if product.last().is_some_and(|last| last.0 == wavelength) {
                continue;
            }
            product.push((
                wavelength,
                self.value_at_nm(wavelength) * other.value_at_nm(wavelength),
            ));
        }
        // The wavelengths are strictly increasing and the values finite and not negative, and there are at least `from`
        // and `to`.
        SpectralCurve::new(product).ok()
    }
}

/// A curve over the wavelength that the user imported from a file, with the name to show. The samples are stored with
/// the step (`{"name": "…", "samples": [[nm, value], …]}`), so replaying a history needs no file. A file with samples that
/// do not make a curve is refused when read.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    try_from = "ImportedSpectralCurveFile",
    into = "ImportedSpectralCurveFile"
)]
pub struct ImportedSpectralCurve {
    /// Shown in the inspector, usually the file name without its extension.
    name: String,
    curve: SpectralCurve,
}

#[derive(Serialize, Deserialize)]
struct ImportedSpectralCurveFile {
    name: String,
    samples: Vec<(f64, f64)>,
}

impl TryFrom<ImportedSpectralCurveFile> for ImportedSpectralCurve {
    type Error = SpectralCurveError;

    fn try_from(file: ImportedSpectralCurveFile) -> Result<Self, SpectralCurveError> {
        ImportedSpectralCurve::new(file.name, file.samples)
    }
}

impl From<ImportedSpectralCurve> for ImportedSpectralCurveFile {
    fn from(imported: ImportedSpectralCurve) -> ImportedSpectralCurveFile {
        ImportedSpectralCurveFile {
            name: imported.name,
            samples: imported.curve.samples,
        }
    }
}

impl ImportedSpectralCurve {
    /// An error when there are fewer than 2 samples, a value is not finite or negative, or the wavelengths do not
    /// increase strictly.
    pub fn new(
        name: impl Into<String>,
        samples: Vec<(f64, f64)>,
    ) -> Result<ImportedSpectralCurve, SpectralCurveError> {
        Ok(ImportedSpectralCurve::with_curve(
            name,
            SpectralCurve::new(samples)?,
        ))
    }

    pub fn with_curve(name: impl Into<String>, curve: SpectralCurve) -> ImportedSpectralCurve {
        ImportedSpectralCurve {
            name: name.into(),
            curve,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn curve(&self) -> &SpectralCurve {
        &self.curve
    }

    pub fn samples(&self) -> &[(f64, f64)] {
        self.curve.samples()
    }
}
