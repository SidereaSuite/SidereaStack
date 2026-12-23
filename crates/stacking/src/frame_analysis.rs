//! Swift: `FrameAnalysis.swift` (`StarMark`, `FrameMeasurement`, `FrameAnalysis`) and the `FrameMetrics` of `FrameReview.swift`
//! (SIDEREA-254). Measures one light at full resolution (the Analyze step): every star without a cap, and FWHM, roundness and signal
//! from the brightest ones. The frame is the raw light, debayered when it is a mosaic, no master applied.
//!
//! The types serialize to the JSON the Swift app stores (`FrameAnalysisStore`): an absent optional is left out, a `Float` is written
//! with the digits of its shortest text.

use std::path::Path;

use serde::{Deserialize, Serialize, Serializer};
use stack_core::{BayerPattern, ImageBuffer, StarDetector, median};
use stack_io::{ImageFileError, ImageFormatRegistry};

use crate::calibration_math::CalibrationMath;
use crate::frame_review::FrameReview;

/// A `Float` as the f64 with the same shortest decimal text, which is how Swift's `JSONEncoder` writes a `Float` (3.1, not
/// 3.0999999046325684).
fn shortest_f32<S: Serializer>(value: &f32, serializer: S) -> Result<S::Ok, S::Error> {
    match format!("{value}").parse::<f64>() {
        Ok(number) if value.is_finite() => serializer.serialize_f64(number),
        _ => serializer.serialize_none(),
    }
}

/// A star of a measured frame, for the preview's circles. Coordinates and width are in pixels of the frame.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StarMark {
    pub x: f64,
    pub y: f64,
    #[serde(serialize_with = "shortest_f32")]
    pub fwhm: f32,
    #[serde(serialize_with = "shortest_f32")]
    pub elongation: f32,
}

/// What a frame looks like in numbers, to spot the bad ones among many: how many stars, how sharp and round they are, how bright
/// they are and how bright the sky is. `FrameAnalysis::measure` fills all of it from the full frame.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FrameMetrics {
    /// Stars the detector found: every star, no cap. Clouds and haze lower it.
    pub stars: usize,
    /// Median FWHM of the brightest stars in pixels of the frame; `None` without stars. Trailing, wind and focus raise it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fwhm: Option<f64>,
    /// Median of the frame's values (the mean over the channels' medians), 0...1. Moon, dawn and clouds raise it.
    pub background: f64,
    /// Median elongation (long axis / short axis, 1 = round) of the bright stars; `None` without enough bright stars
    /// (`FrameAnalysis::MINIMUM_ROUNDNESS_STARS`) or when it has not been measured. Tracking errors raise it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roundness: Option<f64>,
    /// Median flux of the brightest stars in raw units (background-subtracted sum); `None` without stars or when not measured.
    /// Clouds and haze lower it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signal: Option<f64>,
}

impl FrameMetrics {
    pub fn new(stars: usize, fwhm: Option<f64>, background: f64) -> FrameMetrics {
        FrameMetrics {
            stars,
            fwhm,
            background,
            roundness: None,
            signal: None,
        }
    }
}

/// The result of measuring one light: the numbers and the brightest stars for the preview.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FrameMeasurement {
    pub metrics: FrameMetrics,
    /// The brightest `FrameAnalysis::SHAPE_STARS` stars, brightest first.
    pub stars: Vec<StarMark>,
}

/// What the Analyze step found out about one light: its measurement, or why it could not be measured.
#[derive(Debug, Clone, PartialEq)]
pub enum FrameAnalysisOutcome {
    Measured(FrameMeasurement),
    Failed(String),
}

/// Measures one light at full resolution (Swift: `FrameAnalysis`).
pub struct FrameAnalysis;

impl FrameAnalysis {
    /// Version of what `measure` computes; a stored measurement of another version is measured again.
    /// 2 (SIDEREA-123): the stack's Bayer override reaches the measurement, so a mono frame without BAYERPAT is debayered like the
    /// stack does.
    pub const VERSION: i64 = 2;

    /// FWHM, roundness and signal are medians over this many of the brightest stars; the star count is over all of them.
    pub const SHAPE_STARS: usize = 200;

    /// A star needs at least this `Star::snr` to count towards `FrameMetrics::roundness`. The elongation of a faint star is biased
    /// by noise (round stars at an SNR of 7-10 measure 1.2-1.7), which would mark every hazy frame as "stars elongated"; the bright
    /// stars are not affected.
    pub const MINIMUM_ROUNDNESS_SNR: f32 = 25.0;

    /// Fewer stars than this above `MINIMUM_ROUNDNESS_SNR` and the frame has no roundness (`None`), not a guess.
    pub const MINIMUM_ROUNDNESS_STARS: usize = 10;

    /// Threshold of the hot-pixel correction of a mosaic, in noise sigma (`CalibrationStep`'s default cosmetic sigma).
    pub const HOT_PIXEL_SIGMA: f32 = 5.0;

    /// No cap on the star count, and elongated stars are kept (their axis ratio is what roundness reports).
    pub fn detector() -> StarDetector {
        StarDetector {
            max_stars: usize::MAX,
            max_elongation: 3.0,
            ..StarDetector::default()
        }
    }

    /// `bayer_override` is `StackingSettings::bayer_override`, applied as the stack's `DebayerStep` does: it takes precedence over
    /// the pattern in the frame's header, and a mono frame with neither is measured as it is.
    pub fn measure(frame: &ImageBuffer, bayer_override: Option<BayerPattern>) -> FrameMeasurement {
        let mut image = frame.clone();
        if image.channel_count() == 1
            && let Some(pattern) = bayer_override.or(image.metadata.bayer_pattern)
        {
            // An uncalibrated mosaic has hot pixels, and the debayer would spread each into a small round blob that passes for a
            // sharp star. The same correction the calibration applies, with its default sigma.
            let corrected = image.correcting_outliers(Self::HOT_PIXEL_SIGMA);
            image = corrected.debayered(pattern).unwrap_or(corrected);
        }
        let stars = Self::detector().detect(&image);
        let medians: Vec<f32> = image
            .channel_statistics()
            .iter()
            .map(|statistics| statistics.median)
            .collect();
        let background = if medians.is_empty() {
            0.0
        } else {
            f64::from(medians.iter().sum::<f32>()) / medians.len() as f64
        };

        let brightest = &stars[..stars.len().min(Self::SHAPE_STARS)];
        let mut metrics = FrameMetrics::new(stars.len(), None, background);
        if !brightest.is_empty() {
            metrics.fwhm = Some(median_of(brightest.iter().map(|star| star.fwhm)));
            metrics.signal = Some(median_of(brightest.iter().map(|star| star.flux)));
            let sharp: Vec<f32> = brightest
                .iter()
                .filter(|star| star.snr >= Self::MINIMUM_ROUNDNESS_SNR)
                .map(|star| star.elongation)
                .collect();
            if sharp.len() >= Self::MINIMUM_ROUNDNESS_STARS {
                metrics.roundness = Some(median_of(sharp.into_iter()));
            }
        }
        let marks = brightest
            .iter()
            .map(|star| StarMark {
                x: star.x,
                y: star.y,
                fwhm: star.fwhm,
                elongation: star.elongation,
            })
            .collect();
        FrameMeasurement {
            metrics,
            stars: marks,
        }
    }

    /// Reads a light the way the stacking steps do (RAW as undeveloped sensor data) and measures it.
    pub fn analyze(
        path: &Path,
        bayer_override: Option<BayerPattern>,
        formats: &ImageFormatRegistry,
    ) -> Result<FrameMeasurement, ImageFileError> {
        Ok(Self::measure(
            &FrameReview::read(path, formats)?,
            bayer_override,
        ))
    }
}

fn median_of(values: impl Iterator<Item = f32>) -> f64 {
    let mut values: Vec<f32> = values.collect();
    f64::from(median(&mut values).unwrap_or(0.0))
}
