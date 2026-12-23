//! Swift: `PlateSolver.swift`. Solves an image against the star catalog: finds the `Wcs` that says which sky position each
//! pixel shows, from the detected stars alone, offline.
//!
//! Method: Lang, Hogg, Mierle, Blanton & Roweis 2010, "Astrometry.net: Blind astrometric calibration of arbitrary
//! astronomical images", AJ 139, 1782. Implemented from the paper's description:
//!
//! 1. **Quads.** Four stars, the farthest pair AB and two stars inside the circle with diameter AB, make a similarity
//!    invariant 4-number code ([`quad`]).
//! 2. **Index.** For each scale band (quad diameter 0.35 degrees doubling up to 47 degrees) the solver builds, on the fly and
//!    not shipped, a uniform subset of the bright catalog stars and the quads of bright neighbours among them
//!    ([`quad_index::QuadBand`]). A band is built when a solve first needs it and kept for the lifetime of the solver, so a
//!    second solve of the same part of the sky is fast. With a pointing hint only the cone around it is built.
//! 3. **Search.** The brightest detected stars make quads in the progressive order of the paper; each is looked up in the band
//!    whose scale it can belong to, in both mirror states. A hit gives a similarity transform; a quick test (do the next
//!    detected stars have a catalog star where the transform puts them?) throws out nearly all wrong hits.
//! 4. **Verification.** The hit is fitted and refined with all stars, and accepted only when the number of matched stars is so
//!    high that a wrong solution would produce it with a probability below `10^ACCEPTANCE_LOG_FALSE_ALARM`.
//! 5. **Refinement.** TAN least squares with the reference pixel at the image centre, 3-sigma clipping, then an optional
//!    second-order SIP fit when at least 25 stars matched and the residual drops by more than 10 %.
//!
//! ## Limits
//!
//! The catalog (Tycho-2, V <= 11, about 23 stars per square degree) sets the smallest field that can be solved: a quad needs
//! four catalog stars, and the quads of the smallest band are 0.35 degrees across, so a field narrower than about 0.6 degrees
//! can be solved only in a rich Milky Way region, and in an average one the field should be about 1 degree. Fewer than 8
//! usable stars are refused outright.
//!
//! The solver is thread safe (`&self`); `solve` blocks the calling thread and checks for cancellation and the time limit every
//! few milliseconds (see [`SolveControl`]).

mod context;
pub mod quad;
pub mod quad_index;
pub mod refinement;
mod run;
mod types;
pub mod verification;

use std::collections::HashMap;
use std::ops::RangeInclusive;
use std::sync::{Arc, Mutex};

pub use types::{
    DetectedStar, PlateSolution, PlateSolveFailure, SolveControl, SolveHints, SolveOptions,
};

use crate::catalogs::AstrometryCatalogs;
use crate::coordinate::CatalogCoordinate;
use crate::star_catalog::StarCatalog;
use context::SolveContext;
use quad_index::{QuadBand, QuadBandSpec, SkyRegion};
use run::SolveRun;
use verification::MagnitudeProfile;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct PatchKey {
    band: usize,
    ra_step: i64,
    dec_step: i64,
    radius_step: i64,
}

#[derive(Default)]
struct Caches {
    whole_sky: HashMap<usize, Arc<QuadBand>>,
    patches: HashMap<PatchKey, Arc<QuadBand>>,
    patch_order: Vec<PatchKey>,
    profile: Option<Arc<MagnitudeProfile>>,
    built_count: usize,
}

pub struct PlateSolver {
    pub(crate) catalog: Arc<StarCatalog>,
    caches: Mutex<Caches>,
}

const PATCH_CACHE_CAPACITY: usize = 12;

impl PlateSolver {
    /// Fewer detected stars than this are refused with `NotEnoughStars`.
    pub const MINIMUM_STARS: usize = 8;
    /// The pixel scale range tried when the hints give none, in arcseconds per pixel.
    pub const DEFAULT_SCALE_RANGE: RangeInclusive<f64> = 0.5..=30.0;
    /// A solution is accepted when the base-10 logarithm of its false-alarm probability is at most this.
    pub const ACCEPTANCE_LOG_FALSE_ALARM: f64 = -10.0;
    /// ... and at least this many detected stars matched.
    pub const MINIMUM_MATCHES: usize = 8;
    /// Quads shorter than this fraction of the image diagonal are not looked up (their code is too noisy to be selective).
    pub(crate) const SMALLEST_QUAD_FRACTION: f64 = 0.2;
    /// Upper bound on the quads made from the detected stars.
    pub(crate) const MAXIMUM_IMAGE_QUADS: usize = 30_000;

    pub fn new(stars: Arc<StarCatalog>) -> PlateSolver {
        PlateSolver {
            catalog: stars,
            caches: Mutex::new(Caches::default()),
        }
    }

    pub fn from_catalogs(catalogs: &AstrometryCatalogs) -> PlateSolver {
        PlateSolver::new(Arc::clone(&catalogs.stars))
    }

    /// Solves the image. Fails with a [`PlateSolveFailure`] when it cannot.
    pub fn solve(
        &self,
        stars: &[DetectedStar],
        image_width: usize,
        image_height: usize,
        hints: &SolveHints,
        options: &SolveOptions,
        control: &SolveControl,
    ) -> Result<PlateSolution, PlateSolveFailure> {
        let context = SolveContext::new(options.time_limit, control);
        context.report(0.0);
        let mut run = SolveRun::new(
            self,
            &context,
            stars,
            image_width,
            image_height,
            hints,
            options,
        )?;
        let solution = run.run()?;
        context.report(1.0);
        Ok(solution)
    }

    // MARK: Caches (used by SolveRun)

    pub(crate) fn magnitude_profile(&self) -> Arc<MagnitudeProfile> {
        if let Some(profile) = self.lock().profile.as_ref() {
            return Arc::clone(profile);
        }
        let built = Arc::new(MagnitudeProfile::new(&self.catalog));
        self.lock().profile = Some(Arc::clone(&built));
        built
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Caches> {
        // A panic while the lock was held leaves plain caches behind, which are still valid.
        self.caches.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The band over `region`, from the cache or built. A cone is rounded outward to a grid so slightly different hints share
    /// a patch.
    pub(crate) fn band(
        &self,
        spec: QuadBandSpec,
        region: SkyRegion,
        context: &SolveContext,
    ) -> Result<(Arc<QuadBand>, bool), PlateSolveFailure> {
        let mut snapped = region;
        let mut key: Option<PatchKey> = None;
        {
            let caches = self.lock();
            // A thin whole-sky index serves a whole-sky search only; a hinted search builds its own dense patch.
            if region == SkyRegion::WholeSky
                && let Some(whole) = caches.whole_sky.get(&spec.index)
            {
                return Ok((Arc::clone(whole), false));
            }
            if let SkyRegion::Cone {
                center,
                radius_degrees,
            } = region
            {
                let ra_step = center.ra_degrees.round() as i64;
                let dec_step = center.dec_degrees.round() as i64;
                let radius_step = (((radius_degrees + 0.75) / 2.0).ceil() as i64).max(1);
                snapped = SkyRegion::Cone {
                    center: CatalogCoordinate::new(ra_step as f64, dec_step as f64),
                    radius_degrees: radius_step as f64 * 2.0,
                };
                let patch_key = PatchKey {
                    band: spec.index,
                    ra_step,
                    dec_step,
                    radius_step,
                };
                if let Some(cached) = caches.patches.get(&patch_key) {
                    return Ok((Arc::clone(cached), false));
                }
                key = Some(patch_key);
            }
        }

        let built = Arc::new(QuadBand::build(spec, snapped, &self.catalog, context)?);
        let mut caches = self.lock();
        caches.built_count += 1;
        if let Some(key) = key {
            if let std::collections::hash_map::Entry::Vacant(slot) = caches.patches.entry(key) {
                slot.insert(Arc::clone(&built));
                caches.patch_order.push(key);
                while caches.patch_order.len() > PATCH_CACHE_CAPACITY {
                    let oldest = caches.patch_order.remove(0);
                    caches.patches.remove(&oldest);
                }
            }
        } else {
            caches.whole_sky.insert(spec.index, Arc::clone(&built));
        }
        Ok((built, true))
    }

    /// How many indexes this solver has built so far (a cache hit does not count); tests use it to see that a second solve
    /// reuses them.
    pub fn bands_built(&self) -> usize {
        self.lock().built_count
    }

    /// Drops every built index (the memory of a blind search is a few hundred megabytes).
    pub fn clear_caches(&self) {
        let mut caches = self.lock();
        caches.whole_sky.clear();
        caches.patches.clear();
        caches.patch_order.clear();
    }
}
