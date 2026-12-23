//! Swift: `ReferenceSolver.swift` (SIDEREA-254). Solves the stack's reference frame from the stars the Analyze step found in it, with
//! the stored answer consulted first (SIDEREA-115). The solver itself is injected, so the logic around it — the cache, the hints,
//! what is stored and what is not — is tested without a sky.
//!
//! ## The stars
//!
//! The Analyze step measures the light at full resolution, debayered when it is a mosaic, so its star list (`FrameMeasurement::stars`,
//! the brightest 200, brightest first) is in the pixel space of the frame as the file holds it: 0-based, rows top-down, the centre of
//! the top-left pixel at (0, 0), the very space `Wcs` and `StarDetector` use. Nothing is cropped or scaled, so the list goes to the
//! solver as it is; [`ReferenceSolver::detected_stars`] only turns the order into a flux (the solver compares brightnesses, not units).
//!
//! Swift's `async` solve is a blocking call here and its task cancellation is a [`CancellationFlag`].

use std::path::PathBuf;
use std::sync::Arc;

use stack_astrometry::{
    DetectedStar, PlateSolution, PlateSolveFailure, PlateSolver, SolveControl, SolveHints,
    SolveOptions,
};
use stack_core::ImageMetadata;

use crate::cancellation::CancellationFlag;
use crate::error::StackingError;
use crate::frame_analysis::StarMark;
use crate::frame_analysis_store::AnalysisStamp;
use crate::plate_solve_store::{
    PlateSolveOutcome, PlateSolveStore, SolveFailureRecord, SolveUserHints, SolvedPlate,
};

/// What the solver does: stars, image size and hints in, a solution out (progress 0...1 on the side).
pub type SolveFunction = Arc<
    dyn Fn(
            &[DetectedStar],
            usize,
            usize,
            &SolveHints,
            &CancellationFlag,
            &dyn Fn(f64),
        ) -> Result<PlateSolution, PlateSolveFailure>
        + Send
        + Sync,
>;

/// One image to solve.
#[derive(Debug, Clone)]
pub struct SolveRequest {
    pub path: PathBuf,
    pub stars: Vec<StarMark>,
    pub width: usize,
    pub height: usize,
    pub metadata: ImageMetadata,
    /// What the user entered. `None`: the file's own values, or whatever the stored answer was made with.
    pub user_hints: Option<SolveUserHints>,
    /// Solve again whatever is stored ("Try again").
    pub retry: bool,
}

impl SolveRequest {
    pub fn new(
        path: impl Into<PathBuf>,
        stars: Vec<StarMark>,
        width: usize,
        height: usize,
        metadata: ImageMetadata,
    ) -> SolveRequest {
        SolveRequest {
            path: path.into(),
            stars,
            width,
            height,
            metadata,
            user_hints: None,
            retry: false,
        }
    }

    fn star_identity(&self) -> String {
        PlateSolveStore::star_identity(&self.stars)
    }
}

/// How a request ended. `from_cache` is true when the stored answer was used and no solve ran.
#[derive(Debug, Clone, PartialEq)]
pub struct SolveAnswer {
    pub outcome: PlateSolveOutcome,
    pub user_hints: Option<SolveUserHints>,
    pub from_cache: bool,
}

/// Swift: `ReferenceSolver`.
#[derive(Clone)]
pub struct ReferenceSolver {
    pub store: PlateSolveStore,
    run: SolveFunction,
}

impl ReferenceSolver {
    pub fn new(store: PlateSolveStore, solve: SolveFunction) -> ReferenceSolver {
        ReferenceSolver { store, run: solve }
    }

    /// A reference solver over a real [`PlateSolver`].
    pub fn with_solver(
        store: PlateSolveStore,
        solver: Arc<PlateSolver>,
        options: SolveOptions,
    ) -> ReferenceSolver {
        ReferenceSolver::new(
            store,
            Arc::new(move |stars, width, height, hints, cancel, progress| {
                solver.solve(
                    stars,
                    width,
                    height,
                    hints,
                    &options,
                    &SolveControl {
                        cancel: Some(cancel.as_atomic()),
                        progress: Some(progress),
                    },
                )
            }),
        )
    }

    /// The stars as the solver wants them: `StarMark`s come brightest first, so the flux falls with the position in the list.
    pub fn detected_stars(marks: &[StarMark]) -> Vec<DetectedStar> {
        marks
            .iter()
            .enumerate()
            .map(|(index, mark)| DetectedStar {
                x: mark.x,
                y: mark.y,
                flux: (marks.len() - index) as f64,
            })
            .collect()
    }

    /// The solver's hints for an image: what the file says (pointing, and a scale from pixel size, binning and focal length), with the
    /// user's focal length and pixel size taking the place of the file's.
    pub fn hints(metadata: &ImageMetadata, user_hints: Option<&SolveUserHints>) -> SolveHints {
        let mut metadata = metadata.clone();
        if let Some(focal_length) = user_hints
            .and_then(|hints| hints.focal_length_millimeters)
            .filter(|value| *value > 0.0)
        {
            metadata.focal_length = Some(focal_length);
        }
        if let Some(pixel_size) = user_hints
            .and_then(|hints| hints.pixel_size_microns)
            .filter(|value| *value > 0.0)
        {
            metadata.pixel_size = Some(pixel_size);
        }
        SolveHints::from_metadata(&metadata, 2.0, 15.0)
    }

    /// The stored answer to `request`, if it is one: nothing for a retry, and for a request with hints only an answer made with the
    /// same hints. A request without hints takes the stored answer whatever hints it was made with (the user's earlier entry stays
    /// valid).
    pub fn cached(&self, request: &SolveRequest) -> Option<SolveAnswer> {
        if request.retry {
            return None;
        }
        let stored = self.store.stored(&request.path, &request.star_identity())?;
        if let Some(hints) = request.user_hints.and_then(|hints| hints.normalized())
            && Some(hints) != stored.user_hints
        {
            return None;
        }
        Some(SolveAnswer {
            outcome: stored.outcome,
            user_hints: stored.user_hints,
            from_cache: true,
        })
    }

    /// The answer for `request`: the stored one, else a solve whose outcome is stored. A solve that fails for a reason of the image
    /// (too few stars, no match, out of time) is an outcome, not an error. Fails with `Cancelled` when `cancel` is set, in which case
    /// nothing is stored.
    pub fn solve(
        &self,
        request: &SolveRequest,
        cancel: &CancellationFlag,
        progress: &dyn Fn(f64),
    ) -> Result<SolveAnswer, StackingError> {
        if let Some(cached) = self.cached(request) {
            return Ok(cached);
        }
        cancel.check()?;
        // The stamp from before the solve: an image that changes while it is solved then does not match its record.
        let stamp = AnalysisStamp::of(&request.path);
        let identity = request.star_identity();
        let user_hints = request.user_hints.and_then(|hints| hints.normalized());
        let stars = Self::detected_stars(&request.stars);
        let hints = Self::hints(&request.metadata, user_hints.as_ref());
        let outcome = match (self.run)(
            &stars,
            request.width,
            request.height,
            &hints,
            cancel,
            progress,
        ) {
            Ok(solution) => PlateSolveOutcome::Solved(SolvedPlate::from(&solution)),
            Err(PlateSolveFailure::Cancelled) => return Err(StackingError::Cancelled),
            Err(failure) => PlateSolveOutcome::Failed(SolveFailureRecord::from(failure)),
        };
        // A store that cannot be written (full disk, read-only folder) costs the cache, not the answer.
        let _ = self
            .store
            .save_with_stamp(&outcome, &request.path, &stamp, &identity, user_hints);
        Ok(SolveAnswer {
            outcome,
            user_hints,
            from_cache: false,
        })
    }
}
