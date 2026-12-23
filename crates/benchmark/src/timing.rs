//! Timing statistics and the text report of the benchmark (the same format the Swift benchmark printed).

use serde_json::{Value, json};

/// The width the names are padded (and cut) to in the text output, as in the Swift program.
pub const NAME_WIDTH: usize = 44;

/// The seconds of the runs of one benchmark.
#[derive(Debug, Clone, PartialEq)]
pub struct Measurement {
    pub name: String,
    /// What one run processes, for the throughput column.
    pub megapixels: f64,
    pub seconds: Vec<f64>,
}

impl Measurement {
    pub fn minimum(&self) -> f64 {
        self.seconds.iter().copied().fold(f64::INFINITY, f64::min)
    }

    /// The middle run after sorting; the upper one of two (`sorted()[count / 2]`, as in Swift).
    pub fn median(&self) -> f64 {
        let mut sorted = self.seconds.clone();
        sorted.sort_by(f64::total_cmp);
        sorted.get(sorted.len() / 2).copied().unwrap_or(0.0)
    }

    pub fn throughput(&self) -> f64 {
        self.megapixels / self.minimum()
    }

    /// The line of the text report: name padded or cut to 44 characters, then minimum, median and throughput.
    pub fn line(&self) -> String {
        format!(
            "{} {:9.3} s  {:9.3} s  {:9.1} MP/s",
            padded(&self.name),
            self.minimum(),
            self.median(),
            self.throughput()
        )
    }

    pub fn to_json(&self) -> Value {
        json!({
            "name": self.name,
            "megapixels": self.megapixels,
            "min": self.minimum(),
            "median": self.median(),
            "throughputMPps": self.throughput(),
            "seconds": self.seconds,
        })
    }
}

/// `name` padded with spaces, or cut, to [`NAME_WIDTH`] characters.
pub fn padded(name: &str) -> String {
    let mut text: String = name.chars().take(NAME_WIDTH).collect();
    let missing = NAME_WIDTH.saturating_sub(text.chars().count());
    text.extend(std::iter::repeat_n(' ', missing));
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measurement(seconds: &[f64]) -> Measurement {
        Measurement {
            name: "x".into(),
            megapixels: 24.0,
            seconds: seconds.to_vec(),
        }
    }

    #[test]
    fn minimum_and_median_are_taken_like_the_swift_program() {
        let three = measurement(&[3.0, 1.0, 2.0]);
        assert_eq!((three.minimum(), three.median()), (1.0, 2.0));
        // Two runs: `sorted()[count / 2]` is the larger one.
        let two = measurement(&[4.0, 2.0]);
        assert_eq!((two.minimum(), two.median()), (2.0, 4.0));
    }

    #[test]
    fn the_line_has_the_format_of_the_swift_report() {
        let line = Measurement {
            name: "channelStatistics RGB".into(),
            megapixels: 24.0,
            seconds: vec![0.5, 0.75, 1.0],
        }
        .line();
        assert_eq!(
            line,
            "channelStatistics RGB                            0.500 s      0.750 s       48.0 MP/s"
        );
    }

    #[test]
    fn a_long_name_is_cut_to_the_column_like_swift_padding() {
        let cut = padded("Deconvolution.apply mono, elliptical PSF 1.3 (manual)");
        assert_eq!(cut, "Deconvolution.apply mono, elliptical PSF 1.3");
        assert_eq!(cut.chars().count(), NAME_WIDTH);
    }
}
