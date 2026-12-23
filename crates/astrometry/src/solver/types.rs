//! Swift: `PlateSolverTypes.swift`. What goes into a solve and what comes out.

use std::fmt;
use std::ops::RangeInclusive;
use std::sync::atomic::AtomicBool;

use stack_core::wcs::Wcs;
use stack_core::{ImageMetadata, SkyCoordinate};

/// A star found in an image: the centroid in the pixel space of an `ImageBuffer` (0-based, rows top-down, the centre of the
/// top-left pixel is (0, 0)) and a brightness. Only the order of the fluxes matters, not their unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DetectedStar {
    pub x: f64,
    pub y: f64,
    pub flux: f64,
}

/// What is known about the image before solving. Everything is optional; a good hint makes the solve much faster, a wrong
/// one costs the time of the hinted search (the solver then falls back to the blind search, see `SolveOptions`).
#[derive(Debug, Clone, PartialEq)]
pub struct SolveHints {
    /// Where the telescope pointed, e.g. from `ImageMetadata::pointing` or a typed-in object.
    pub pointing: Option<SkyCoordinate>,
    /// How far the image centre may lie from `pointing`, in degrees.
    pub pointing_radius_degrees: f64,
    /// The range the pixel scale lies in, in arcseconds per pixel. Without it the solver tries
    /// `PlateSolver::DEFAULT_SCALE_RANGE`.
    pub pixel_scale_arcsec: Option<RangeInclusive<f64>>,
}

impl Default for SolveHints {
    fn default() -> SolveHints {
        SolveHints {
            pointing: None,
            pointing_radius_degrees: 15.0,
            pixel_scale_arcsec: None,
        }
    }
}

impl SolveHints {
    /// Hints from what the file knows: the pointing, and the pixel scale from pixel size, binning and focal length, widened
    /// by `scale_factor` in both directions (capture programs differ in how they write the pixel size and the binning).
    /// Swift defaults: `scale_factor` 2, `pointing_radius_degrees` 15.
    pub fn from_metadata(
        metadata: &ImageMetadata,
        scale_factor: f64,
        pointing_radius_degrees: f64,
    ) -> SolveHints {
        let factor = scale_factor.max(1.0);
        let range = metadata
            .approximate_pixel_scale()
            .filter(|scale| *scale > 0.0)
            .map(|scale| (scale / factor)..=(scale * factor));
        SolveHints {
            pointing: metadata.pointing,
            pointing_radius_degrees,
            pixel_scale_arcsec: range,
        }
    }
}

/// Knobs of a solve. The defaults suit the app; tests turn some of them.
#[derive(Debug, Clone, PartialEq)]
pub struct SolveOptions {
    /// Wall-clock budget for the whole solve in seconds, index builds included. When it runs out the solve fails with
    /// `TimedOut`.
    pub time_limit: f64,
    /// How many of the brightest detected stars the search uses (the final fit uses `refinement_stars`).
    pub maximum_stars: usize,
    /// How many of the brightest detected stars the final fit uses.
    pub refinement_stars: usize,
    /// A typical (1 sigma) centroid error in pixels. It sets the match radii (3 sigma, never below 2 pixels).
    pub centroid_error_pixels: f64,
    /// Search the whole sky when the hinted search found nothing.
    pub blind_fallback: bool,
    /// Fit a second-order SIP distortion when enough stars matched and it lowers the residual clearly.
    pub fit_distortion: bool,
}

impl Default for SolveOptions {
    fn default() -> SolveOptions {
        SolveOptions {
            time_limit: 30.0,
            maximum_stars: 60,
            refinement_stars: 300,
            centroid_error_pixels: 1.0,
            blind_fallback: true,
            fit_distortion: true,
        }
    }
}

/// The result of a successful solve.
#[derive(Debug, Clone, PartialEq)]
pub struct PlateSolution {
    /// Pixel to sky, in the pixel space of the image (crpix at the image centre; SIP only when it helped).
    pub wcs: Wcs,
    /// Detected stars paired with a catalog star in the final fit.
    pub matched_stars: usize,
    /// Detected stars the final fit looked at.
    pub used_stars: usize,
    /// Root mean square of the position differences of the matched stars, in arcseconds.
    pub rms_arcsec: f64,
    /// Arcseconds per pixel.
    pub pixel_scale: f64,
    pub solve_seconds: f64,
    /// True when the hinted search found the solution, false for the blind search.
    pub used_hints: bool,
    /// How many image quads were looked up before the solution turned up.
    pub quads_tried: usize,
    /// How many catalog quads the index offered for those image quads and the solver tested. A hinted search looks into a
    /// small patch of sky, so it is offered far fewer than a blind one: the work a hint saves, counted rather than timed.
    pub candidates_checked: usize,
}

/// Why a solve did not produce a solution. `reason()` is a stable machine-readable code for localisation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlateSolveFailure {
    /// Fewer than `PlateSolver::MINIMUM_STARS` usable stars were given.
    NotEnoughStars {
        found: usize,
    },
    /// Nothing verified: wrong hints, a field the catalog is too sparse for, or no real stars.
    NoMatch {
        quads_tried: usize,
    },
    TimedOut,
    Cancelled,
}

impl PlateSolveFailure {
    pub fn reason(&self) -> &'static str {
        match self {
            PlateSolveFailure::NotEnoughStars { .. } => "not-enough-stars",
            PlateSolveFailure::NoMatch { .. } => "no-match",
            PlateSolveFailure::TimedOut => "timed-out",
            PlateSolveFailure::Cancelled => "cancelled",
        }
    }
}

impl fmt::Display for PlateSolveFailure {
    /// Developer-facing English; the app maps `reason()` to localized text.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PlateSolveFailure::NotEnoughStars { found } => write!(
                f,
                "Plate solving needs at least {} stars, found {found}.",
                super::PlateSolver::MINIMUM_STARS
            ),
            PlateSolveFailure::NoMatch { quads_tried } => {
                write!(
                    f,
                    "No catalog match found ({quads_tried} star patterns tried)."
                )
            }
            PlateSolveFailure::TimedOut => write!(f, "The plate solve ran out of time."),
            PlateSolveFailure::Cancelled => write!(f, "The plate solve was cancelled."),
        }
    }
}

impl std::error::Error for PlateSolveFailure {}

/// Cancellation and progress of one solve. A blocking call has no task to cancel: the caller sets `cancel` from another
/// thread and the solve stops at its next checkpoint (every few milliseconds); `progress` receives values rising from 0 to
/// 1 on the thread that runs the solve.
#[derive(Default, Clone, Copy)]
pub struct SolveControl<'a> {
    pub cancel: Option<&'a AtomicBool>,
    pub progress: Option<&'a dyn Fn(f64)>,
}
