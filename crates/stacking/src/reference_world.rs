//! Swift: `ReferenceWorld.swift` (SIDEREA-254, SIDEREA-115 stage 4c). The world coordinates of the frame a stack was aligned onto: the
//! stored plate solution of that frame, if the Analyze step solved it and the answer is still valid.
//!
//! Why the reference's solution is the stack's: every frame of a run is resampled into the geometry of the reference (the alignment
//! returns the frame in the reference's pixel grid, same width, height and orientation), and the integration keeps that grid. No step
//! of the pipeline crops, scales or trims, so pixel (x, y) of the stack shows what pixel (x, y) of the reference shows and the
//! reference's `Wcs` applies unchanged. All stacks of one run (one per filter) are aligned onto the same reference, so they share it.
//!
//! A run never solves anything by itself: the solution is looked up in the project's [`PlateSolveStore`], with the same validity rule
//! as the Analyze step (file stamp, version, star list). No stored solution, a failed one, a file that changed since or another
//! measurement (a different Bayer override) mean no world coordinates.
//!
//! There is one `ReferenceWorld`, the one of `mosaic::reference_world` (what a tile and a stack need: the file, the plate's wcs and
//! residual, the image's wcs); this module re-exports it and adds the lookup in the stores.

use std::path::Path;

use stack_core::BayerPattern;

use crate::frame_analysis::FrameAnalysisOutcome;
use crate::frame_analysis_store::FrameAnalysisStore;
use crate::plate_solve_store::{PlateSolveOutcome, PlateSolveStore, SolvedPlate};

pub use crate::mosaic::reference_world::{ReferenceWorld, TilePlate};

impl From<&SolvedPlate> for TilePlate {
    fn from(plate: &SolvedPlate) -> TilePlate {
        TilePlate {
            wcs: plate.wcs.clone(),
            rms_arcsec: plate.rms_arcsec,
        }
    }
}

impl ReferenceWorld {
    /// The valid stored solution of `frame`, for a stack of `width` x `height` pixels.
    ///
    /// The solved star list is the Analyze step's measurement of the same file, in the file's own pixel space. A stack of another size
    /// than that space cannot use the solution as it is (no step makes one today, see the module's description), which shows as a
    /// star of the measurement outside the stack; in that case the answer is `None` rather than a guess.
    pub fn stored(
        frame: &Path,
        analysis: &FrameAnalysisStore,
        solves: &PlateSolveStore,
        bayer_override: Option<BayerPattern>,
        width: usize,
        height: usize,
    ) -> Option<ReferenceWorld> {
        let Some(FrameAnalysisOutcome::Measured(measurement)) =
            analysis.outcome(frame, bayer_override)
        else {
            return None;
        };
        let Some(PlateSolveOutcome::Solved(plate)) = solves
            .stored(frame, &PlateSolveStore::star_identity(&measurement.stars))
            .map(|stored| stored.outcome)
        else {
            return None;
        };
        let (max_x, max_y) = (width as f64 - 0.5, height as f64 - 0.5);
        let inside = measurement
            .stars
            .iter()
            .all(|star| star.x >= -0.5 && star.x < max_x && star.y >= -0.5 && star.y < max_y);
        inside.then(|| ReferenceWorld::new(frame.to_path_buf(), TilePlate::from(&plate)))
    }
}
