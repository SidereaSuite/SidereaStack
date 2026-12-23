//! Swift: `ReferenceWorld.swift` and the stores behind it (`FrameAnalysisStore`, `PlateSolveStore`), reduced to what the mosaic needs.
//!
//! The mosaic asks a [`MosaicAnalysis`] instead of reading the stores itself: a run with `settings.analysis` gets
//! `StoredAnalysis` (the real frame analysis and plate-solve stores, SIDEREA-254), a test can implement the trait with a fake. A run
//! never solves.

use std::fmt::Debug;
use std::path::{Path, PathBuf};

use stack_core::wcs::Wcs;

/// A plate solution as far as the mosaic uses it (Swift: `SolvedPlate`).
#[derive(Debug, Clone, PartialEq)]
pub struct TilePlate {
    pub wcs: Wcs,
    /// The residual of the fit in arcseconds; widens the search radius of the seam stars.
    pub rms_arcsec: f64,
}

/// The world coordinates of the frame a tile was aligned onto: the stored plate solution of that frame (Swift: `ReferenceWorld`).
#[derive(Debug, Clone, PartialEq)]
pub struct ReferenceWorld {
    /// The file the user added (a camera RAW file, not its FITS conversion), whose solution this is.
    pub frame: PathBuf,
    pub plate: TilePlate,
    /// The world coordinates of the image this belongs to: the plate's own for a tile, the canvas' for a mosaic, whose pixel grid
    /// is not the reference frame's.
    pub wcs: Wcs,
}

impl ReferenceWorld {
    pub fn new(frame: PathBuf, plate: TilePlate) -> ReferenceWorld {
        let wcs = plate.wcs.clone();
        ReferenceWorld { frame, plate, wcs }
    }
}

/// A star of a measured frame as the Analyze step stored it (Swift: `StarMark`); coordinates in pixels of the frame.
pub use crate::frame_analysis::StarMark;

/// What the mosaic needs from the frame analysis (Swift: `settings.analysis`, `FrameAnalysisStore`, `PlateSolveStore`,
/// `FrameAssessment`). All answers come from stored data; nothing is measured or solved here.
pub trait MosaicAnalysis: Debug + Send + Sync {
    /// The valid stored plate solution of `frame` (a light as the user added it) for a stack of `width` x `height` pixels
    /// (`ReferenceWorld.stored`): `None` for a frame without a measurement, a failed solve, a file that changed since, or a
    /// solved star list that does not fit the size.
    fn world(&self, frame: &Path, width: usize, height: usize) -> Option<ReferenceWorld>;

    /// Whether `frame` may be a tile's remembered reference: the analysis has no reason against it, or the user keeps it
    /// (`assessments[last].reasons.isEmpty || kept.contains(last)`).
    fn is_usable_reference(&self, frame: &Path) -> bool;

    /// The stored stars of a measured frame, brightest first (`FrameMeasurement.stars`); `None` for a frame without a valid
    /// measurement.
    fn stars(&self, frame: &Path) -> Option<Vec<StarMark>>;

    /// The best-scored of `frames` (all lights of one filter and tile), which the scores compare within (Swift:
    /// `analysisReference`); `None` when none of them has a score.
    fn best_reference(&self, frames: &[PathBuf]) -> Option<PathBuf>;
}
