//! Swift: `Alignment.swift`. Star matching (`StarMatcher`) and the alignment step (`AlignmentStep`) that brings every frame onto
//! the geometry of one reference frame.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use stack_core::{Interpolation, SimilarityTransform, Star, StarDetector};

use crate::alignment_report::{AlignmentGeometry, AlignmentStatus, FrameAlignment};
use crate::error::StackingError;
use crate::l10n::{tr, tr_en};
use crate::step::{
    StackingContext, StackingEvent, StackingStep, StepLabel, StepName, StepTile, StepVariant,
};

// MARK: - Star matching

/// Finds the similarity transform between the star lists of two frames without any prior knowledge of the offset, rotation or
/// which star is which.
///
/// 0. When fewer than `confident_matches` stars agree, the whole search is repeated with more stars (`fallback_star_counts`):
///    frames of another filter show the same stars in another order of brightness, so the brightest few of two lists hardly
///    overlap, while the brightest few hundred do.
/// 1. From the `star_count` brightest stars of each list, triangles are built from every star and pairs of its nearest
///    neighbours (O(n) triangles instead of O(n^3)). A triangle is described by its side ratios (middle / longest, shortest /
///    longest), which do not change under shift, rotation or scale, plus its orientation (a mirror image is no match).
/// 2. Triangles of both lists are matched by those ratios (sorted, binary search; `tolerance` wide). Each matched triangle
///    votes for its three star pairs.
/// 3. RANSAC: two voted pairs give a transform; the score is the number of reference stars that land within `inlier_distance`
///    of a frame star. The best hypothesis is refined by least squares on its inliers.
///
/// Deterministic: the sampling uses a fixed-seed generator.
#[derive(Debug, Clone, PartialEq)]
pub struct StarMatcher {
    /// How many of the brightest stars of each list are used.
    pub star_count: usize,
    /// The larger counts tried, in this order, while a search finds fewer than `confident_matches` stars (never more than the
    /// lists have).
    pub fallback_star_counts: Vec<usize>,
    /// Matches from which a search is trusted without trying more stars.
    pub confident_matches: usize,
    /// How many of the brightest stars of each list take part in the final fit (and in the number of matches reported): the
    /// search finds the transform with few stars, the fit then uses all that both lists have, up to this many.
    pub refinement_star_count: usize,
    /// Largest difference of a side ratio for two triangles to count as equal.
    pub tolerance: f64,
    /// Pixels. A transformed reference star within this distance of a frame star is a match.
    pub inlier_distance: f64,
    pub minimum_matches: usize,
    pub ransac_iterations: usize,
    /// Triangles are formed with this many nearest neighbours of each star.
    pub neighbor_count: usize,
}

impl Default for StarMatcher {
    fn default() -> StarMatcher {
        StarMatcher {
            star_count: 40,
            fallback_star_counts: vec![100, 200],
            confident_matches: 18,
            refinement_star_count: 1500,
            tolerance: 0.015,
            inlier_distance: 2.0,
            minimum_matches: 6,
            ransac_iterations: 500,
            neighbor_count: 6,
        }
    }
}

/// A star of the reference list and a star of the frame list that are backed by `votes` matched triangles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pair {
    pub reference: usize,
    pub frame: usize,
    pub votes: usize,
}

#[derive(Debug, Clone, Copy)]
struct Triangle {
    /// Star indices ordered by the length of the opposite side, longest first.
    vertices: [usize; 3],
    /// Middle and shortest side divided by the longest.
    ratio1: f64,
    ratio2: f64,
    is_clockwise: bool,
}

/// Small deterministic generator for the RANSAC sampling (never the system generator: runs must be repeatable).
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

impl StarMatcher {
    /// The transform from reference to frame coordinates and the number of matched stars, or `None` if fewer than
    /// `minimum_matches` stars agree.
    pub fn transform(
        &self,
        reference: &[Star],
        frame: &[Star],
    ) -> Option<(SimilarityTransform, usize)> {
        self.best_match(reference, frame)
            .filter(|(_, matches)| *matches >= self.minimum_matches)
    }

    /// The best hypothesis found, even if it has fewer than `minimum_matches` matches (so a caller can report how close it was).
    pub fn best_match(
        &self,
        reference: &[Star],
        frame: &[Star],
    ) -> Option<(SimilarityTransform, usize)> {
        let mut best = self.best_match_with(reference, frame, self.star_count);
        let available = reference.len().min(frame.len());
        let mut tried = self.star_count.min(available);
        for &count in &self.fallback_star_counts {
            let matches = best.map_or(0, |(_, matches)| matches);
            if !(matches < self.confident_matches && tried < available && count > tried) {
                continue;
            }
            tried = count.min(available);
            if let Some(more) = self.best_match_with(reference, frame, count)
                && more.1 > matches
            {
                best = Some(more);
            }
        }
        best
    }

    fn best_match_with(
        &self,
        reference: &[Star],
        frame: &[Star],
        star_count: usize,
    ) -> Option<(SimilarityTransform, usize)> {
        let reference_stars = brightest(reference, star_count);
        let target = brightest(frame, star_count);
        if reference_stars.len() < 3 || target.len() < 3 {
            return None;
        }

        let candidates = self.voted_pairs(&reference_stars, &target);
        if candidates.len() < 2 {
            return None;
        }
        // True pairs appear in many triangles; prefer them as sampling pool, falling back to all pairs.
        let mut pool: Vec<Pair> = candidates
            .iter()
            .copied()
            .filter(|pair| pair.votes >= 2)
            .collect();
        if pool.len() < 2 {
            pool = candidates;
        }
        pool.truncate(100);

        let minimum_separation = 4.0 * self.inlier_distance;
        let mut random = SplitMix64 {
            state: 0x5DEE_CE66D,
        };
        let mut best_transform: Option<SimilarityTransform> = None;
        let mut best_count = 0;
        for _ in 0..self.ransac_iterations {
            let first = pool[(random.next() % pool.len() as u64) as usize];
            let second = pool[(random.next() % pool.len() as u64) as usize];
            if first.reference == second.reference || first.frame == second.frame {
                continue;
            }
            let a = reference_stars[first.reference];
            let b = reference_stars[second.reference];
            if (a.x - b.x).hypot(a.y - b.y) <= minimum_separation {
                continue;
            }
            let Some(hypothesis) = SimilarityTransform::fit(
                &[(a.x, a.y), (b.x, b.y)],
                &[
                    (target[first.frame].x, target[first.frame].y),
                    (target[second.frame].x, target[second.frame].y),
                ],
            ) else {
                continue;
            };
            if !(0.5..=2.0).contains(&hypothesis.scale) {
                continue;
            }
            let count = self.inliers(&hypothesis, &reference_stars, &target).len();
            if count > best_count {
                best_count = count;
                best_transform = Some(hypothesis);
            }
        }
        let mut transform = best_transform?;

        // Least-squares refinement on the inliers; the set can grow as the transform gets more exact.
        for _ in 0..3 {
            let Some(refined) = self.refined(&transform, &reference_stars, &target) else {
                break;
            };
            transform = refined;
        }

        // The final fit uses every star the lists have (up to `refinement_star_count`), not only the brightest ones the search
        // used: more stars average the position errors out, and the matches reported say how well the frames really agree.
        let all_reference = brightest(reference, self.refinement_star_count);
        let all_frame = brightest(frame, self.refinement_star_count);
        for _ in 0..3 {
            let Some(refined) = self.refined(&transform, &all_reference, &all_frame) else {
                break;
            };
            transform = refined;
        }
        let count = self.inliers(&transform, &all_reference, &all_frame).len();
        Some((transform, count))
    }

    /// The least-squares fit on the inliers of `transform`; `None` with fewer than two of them.
    fn refined(
        &self,
        transform: &SimilarityTransform,
        reference: &[Star],
        frame: &[Star],
    ) -> Option<SimilarityTransform> {
        let pairs = self.inliers(transform, reference, frame);
        if pairs.len() < 2 {
            return None;
        }
        let from: Vec<(f64, f64)> = pairs
            .iter()
            .map(|&(star, _)| (reference[star].x, reference[star].y))
            .collect();
        let to: Vec<(f64, f64)> = pairs
            .iter()
            .map(|&(_, other)| (frame[other].x, frame[other].y))
            .collect();
        SimilarityTransform::fit(&from, &to)
    }

    /// Star pairs backed by at least one matched triangle, most votes first (ties by index, so the order is stable).
    pub fn voted_pairs(&self, reference: &[Star], frame: &[Star]) -> Vec<Pair> {
        let reference_triangles = self.triangles(reference);
        let mut frame_triangles = self.triangles(frame);
        frame_triangles.sort_by(|a, b| a.ratio1.total_cmp(&b.ratio1));
        let mut votes: HashMap<usize, usize> = HashMap::new();
        for triangle in &reference_triangles {
            // First frame triangle whose ratio1 is not below the window.
            let (mut low, mut high) = (0, frame_triangles.len());
            while low < high {
                let middle = (low + high) / 2;
                if frame_triangles[middle].ratio1 < triangle.ratio1 - self.tolerance {
                    low = middle + 1;
                } else {
                    high = middle;
                }
            }
            let mut index = low;
            while index < frame_triangles.len()
                && frame_triangles[index].ratio1 <= triangle.ratio1 + self.tolerance
            {
                let other = frame_triangles[index];
                index += 1;
                if (other.ratio2 - triangle.ratio2).abs() > self.tolerance
                    || other.is_clockwise != triangle.is_clockwise
                {
                    continue;
                }
                for corner in 0..3 {
                    *votes
                        .entry(triangle.vertices[corner] * frame.len() + other.vertices[corner])
                        .or_insert(0) += 1;
                }
            }
        }
        let mut pairs: Vec<Pair> = votes
            .into_iter()
            .map(|(key, votes)| Pair {
                reference: key / frame.len(),
                frame: key % frame.len(),
                votes,
            })
            .collect();
        pairs.sort_by(|a, b| {
            b.votes
                .cmp(&a.votes)
                .then(a.reference.cmp(&b.reference))
                .then(a.frame.cmp(&b.frame))
        });
        pairs
    }

    fn triangles(&self, stars: &[Star]) -> Vec<Triangle> {
        let count = stars.len();
        let neighbors = self.neighbor_count.min(count.saturating_sub(1));
        if neighbors < 2 {
            return Vec::new();
        }
        let mut seen = std::collections::HashSet::new();
        let mut result = Vec::new();
        for center in 0..count {
            let mut by_distance: Vec<(f64, usize)> = (0..count)
                .filter(|&index| index != center)
                .map(|index| (squared_distance(&stars[center], &stars[index]), index))
                .collect();
            by_distance.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            let nearest: Vec<usize> = by_distance
                .iter()
                .take(neighbors)
                .map(|&(_, index)| index)
                .collect();
            for first in 0..nearest.len() {
                for second in (first + 1)..nearest.len() {
                    let mut sorted = [center, nearest[first], nearest[second]];
                    sorted.sort_unstable();
                    if !seen.insert((sorted[0] * count + sorted[1]) * count + sorted[2]) {
                        continue;
                    }
                    if let Some(triangle) = triangle(stars, sorted[0], sorted[1], sorted[2]) {
                        result.push(triangle);
                    }
                }
            }
        }
        result
    }

    /// For every reference star that, transformed, lands within `inlier_distance` of a frame star: the pair (reference index,
    /// frame index) with the nearest one.
    fn inliers(
        &self,
        transform: &SimilarityTransform,
        reference: &[Star],
        frame: &[Star],
    ) -> Vec<(usize, usize)> {
        let limit = self.inlier_distance * self.inlier_distance;
        let mut result = Vec::new();
        for (index, star) in reference.iter().enumerate() {
            let (moved_x, moved_y) = transform.apply(star.x, star.y);
            let mut nearest: Option<usize> = None;
            let mut nearest_distance = limit;
            for (candidate, other) in frame.iter().enumerate() {
                let distance = (moved_x - other.x) * (moved_x - other.x)
                    + (moved_y - other.y) * (moved_y - other.y);
                if distance <= nearest_distance {
                    nearest_distance = distance;
                    nearest = Some(candidate);
                }
            }
            if let Some(nearest) = nearest {
                result.push((index, nearest));
            }
        }
        result
    }
}

/// The `count` brightest stars, brightest first (equal fluxes keep their order).
fn brightest(stars: &[Star], count: usize) -> Vec<Star> {
    let mut sorted = stars.to_vec();
    sorted.sort_by(|a, b| b.flux.total_cmp(&a.flux));
    sorted.truncate(count);
    sorted
}

fn squared_distance(a: &Star, b: &Star) -> f64 {
    (a.x - b.x) * (a.x - b.x) + (a.y - b.y) * (a.y - b.y)
}

/// `None` for degenerate triangles, nearly collinear or with two almost coincident stars, whose ratios are too unstable.
fn triangle(stars: &[Star], i: usize, j: usize, k: usize) -> Option<Triangle> {
    // Each vertex with the length of the side opposite to it.
    let mut vertices = [
        (i, squared_distance(&stars[j], &stars[k]).sqrt()),
        (j, squared_distance(&stars[i], &stars[k]).sqrt()),
        (k, squared_distance(&stars[i], &stars[j]).sqrt()),
    ];
    vertices.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let longest = vertices[0].1;
    if longest <= 0.0 {
        return None;
    }
    let (a, b, c) = (
        stars[vertices[0].0],
        stars[vertices[1].0],
        stars[vertices[2].0],
    );
    let cross = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    if !(cross.abs() / (longest * longest) > 0.1 && vertices[2].1 / longest > 0.1) {
        return None;
    }
    Some(Triangle {
        vertices: [vertices[0].0, vertices[1].0, vertices[2].0],
        ratio1: vertices[1].1 / longest,
        ratio2: vertices[2].1 / longest,
        is_clockwise: cross < 0.0,
    })
}

// MARK: - Step

/// Brings every frame onto the geometry of one reference frame: stars are detected ([`StarDetector`]), matched against the
/// reference's stars by triangles ([`StarMatcher`]) and the frame is resampled with the found shift, rotation and scale. Runs
/// after debayering, on the RGB frames; the stars are found on their luminance.
///
/// The reference is the user's choice (`reference`, which may be one of the frames or any other file of the same size) or,
/// without one, picked automatically: among the frames with at least half as many stars as the richest one, the one with the
/// smallest median FWHM, i.e. the sharpest. The reference comes out unchanged. Areas of a result that the frame did not cover
/// are NaN, which the integration ignores.
///
/// A frame that cannot be matched (`StackingError::AlignmentFailed`) or differs in size from the reference is reported as
/// skipped and left out. The result lists the aligned files in input order.
///
/// Every frame is read twice, once to find the stars (one frame at a time, only the star list is kept), once to resample, so
/// the memory use stays at `max_concurrent_frames` frames. Progress runs through the frames twice.
///
/// It reports what it found: the stars of each frame while it looks for the reference (`StarsDetected`), the reference
/// (`ReferenceChosen`) and for every frame in the second pass its stars, the stars matched and the transform (`Aligned`), also
/// for a frame it cannot match, with the counts that were not enough.
#[derive(Debug, Clone)]
pub struct AlignmentStep {
    /// Tells this run apart from the alignment of other lights (the filter); `None` when all lights are aligned together.
    pub set: Option<String>,
    /// The stack variant whose lights these are (SIDEREA-159); `None` for the project's own.
    pub variant: Option<StepVariant>,
    /// The mosaic tile whose lights these are (SIDEREA-255); `None` for a plain stack.
    pub tile: Option<StepTile>,
    /// Overrides the automatic choice.
    pub reference: Option<PathBuf>,
    pub detector: StarDetector,
    pub matcher: StarMatcher,
    pub interpolation: Interpolation,
}

impl Default for AlignmentStep {
    fn default() -> AlignmentStep {
        AlignmentStep {
            set: None,
            variant: None,
            tile: None,
            reference: None,
            detector: StarDetector {
                max_stars: 1500,
                ..StarDetector::default()
            },
            matcher: StarMatcher::default(),
            interpolation: Interpolation::Bilinear,
        }
    }
}

/// What the star search keeps of a frame.
struct Analysis {
    stars: Vec<Star>,
    width: usize,
    height: usize,
    channel_count: usize,
}

/// Results of the parallel star search, written from several threads.
struct PassState {
    analyses: Vec<Option<Analysis>>,
    done: usize,
    error: Option<StackingError>,
}

/// The outcome of the first pass.
struct Choice {
    index: usize,
    analyses: Vec<Option<Analysis>>,
}

impl AlignmentStep {
    /// Stars of one frame; `Ok(None)` for a frame that cannot be read (the resampling pass reports it as skipped).
    fn analyze(
        &self,
        frame: &Path,
        context: &StackingContext,
    ) -> Result<Option<Analysis>, StackingError> {
        let image = match context.read(frame) {
            Ok(image) => image,
            Err(StackingError::IntermediatesRemoved) => {
                return Err(StackingError::IntermediatesRemoved);
            }
            Err(_) => return Ok(None),
        };
        Ok(Some(Analysis {
            stars: self.detector.detect(&image),
            width: image.width(),
            height: image.height(),
            channel_count: image.channel_count(),
        }))
    }

    /// Stars of every frame, reporting progress under `step_name`. Unreadable frames are `None` here and reported as skipped by
    /// the resampling pass. Fails with `NoFrames` when none can be read and `AlignmentFailed` when none has enough stars. The
    /// frames are measured on all cores, at most `max_concurrent_frames` of them in memory at once; `analyses` holds the result
    /// of every frame in input order so the resampling pass need not look for the stars again.
    fn automatic_choice(
        &self,
        frames: &[PathBuf],
        context: &StackingContext,
        step_name: &StepName,
    ) -> Result<Choice, StackingError> {
        context.report(step_name.progress(0, frames.len()));
        let state = Mutex::new(PassState {
            analyses: (0..frames.len()).map(|_| None).collect(),
            done: 0,
            error: None,
        });
        let next = AtomicUsize::new(0);
        let workers = context.max_concurrent_frames.min(frames.len()).max(1);
        std::thread::scope(|scope| {
            for _ in 0..workers {
                scope.spawn(|| {
                    loop {
                        if context.cancellation.is_cancelled()
                            || state.lock().is_ok_and(|state| state.error.is_some())
                        {
                            return;
                        }
                        let index = next.fetch_add(1, Ordering::SeqCst);
                        if index >= frames.len() {
                            return;
                        }
                        match self.analyze(&frames[index], context) {
                            Ok(analysis) => {
                                let stars = analysis.as_ref().map(|analysis| analysis.stars.len());
                                let Ok(mut state) = state.lock() else {
                                    return;
                                };
                                state.analyses[index] = analysis;
                                state.done += 1;
                                let completed = state.done;
                                drop(state);
                                if let Some(stars) = stars {
                                    context.report(StackingEvent::StarsDetected {
                                        frame: frames[index].clone(),
                                        stars,
                                    });
                                }
                                context.report(step_name.progress(completed, frames.len()));
                            }
                            Err(error) => {
                                if let Ok(mut state) = state.lock() {
                                    state.error.get_or_insert(error);
                                }
                                return;
                            }
                        }
                    }
                });
            }
        });
        context.cancellation.check()?;
        let state = state
            .into_inner()
            .map_err(|_| StackingError::Other("A frame worker panicked.".to_string()))?;
        if let Some(error) = state.error {
            return Err(error);
        }
        let analyses = state.analyses;
        // Only a run where no frame could be read at all is "no frames"; readable frames without enough stars are an alignment
        // failure, reported with the highest star count found.
        if analyses.iter().all(Option::is_none) {
            return Err(StackingError::NoFrames);
        }
        let lists: Vec<Option<&[Star]>> = analyses
            .iter()
            .map(|analysis| analysis.as_ref().map(|analysis| analysis.stars.as_slice()))
            .collect();
        let Some(best) = Self::best_reference(&lists, self.matcher.minimum_matches) else {
            let most = analyses
                .iter()
                .flatten()
                .map(|analysis| analysis.stars.len())
                .max()
                .unwrap_or(0);
            return Err(StackingError::AlignmentFailed { matched: most });
        };
        let Some(analysis) = &analyses[best] else {
            return Err(StackingError::AlignmentFailed { matched: 0 });
        };
        context.report(StackingEvent::ReferenceChosen {
            frame: frames[best].clone(),
            stars: analysis.stars.len(),
            fwhm: Self::median_fwhm(&analysis.stars),
        });
        Ok(Choice {
            index: best,
            analyses,
        })
    }

    /// The frame the others should be aligned onto when the user chose none (see the type's description for the rule), for runs
    /// that align several sets of frames and so need one reference for all of them. Progress is reported under `step_name`.
    pub fn automatic_reference(
        &self,
        frames: &[PathBuf],
        context: &StackingContext,
        step_name: &StepName,
    ) -> Result<PathBuf, StackingError> {
        let choice = self.automatic_choice(frames, context, step_name)?;
        Ok(frames[choice.index].clone())
    }

    /// Median FWHM of the stars, in pixels; 0 without stars.
    pub fn median_fwhm(stars: &[Star]) -> f64 {
        let mut sorted: Vec<f32> = stars.iter().map(|star| star.fwhm).collect();
        sorted.sort_by(f32::total_cmp);
        sorted
            .get(sorted.len() / 2)
            .map_or(0.0, |&fwhm| f64::from(fwhm))
    }

    /// Index of the frame to use as reference: among those with at least half the star count of the richest, the one with the
    /// smallest median FWHM. `None` if no frame has `minimum_stars` stars.
    pub fn best_reference<L: AsRef<[Star]>>(
        star_lists: &[Option<L>],
        minimum_stars: usize,
    ) -> Option<usize> {
        let richest = star_lists
            .iter()
            .map(|stars| stars.as_ref().map_or(0, |stars| stars.as_ref().len()))
            .max()?;
        if richest < minimum_stars.max(1) {
            return None;
        }
        let mut best: Option<(usize, f32)> = None;
        for (index, stars) in star_lists.iter().enumerate() {
            let Some(stars) = stars else { continue };
            let stars = stars.as_ref();
            if stars.len() < minimum_stars || 2 * stars.len() < richest {
                continue;
            }
            let mut sorted: Vec<f32> = stars.iter().map(|star| star.fwhm).collect();
            sorted.sort_by(f32::total_cmp);
            let median = sorted[sorted.len() / 2];
            if best.is_none_or(|(_, fwhm)| median < fwhm) {
                best = Some((index, median));
            }
        }
        best.map(|(index, _)| index)
    }
}

impl StackingStep for AlignmentStep {
    type Output = Vec<PathBuf>;

    fn id(&self) -> String {
        StepLabel::id_tiled(
            "align",
            self.set.as_deref(),
            None,
            self.tile.as_ref().map(|tile| tile.id.as_str()),
            self.variant.as_ref().map(|variant| variant.tag.as_str()),
        )
    }

    fn name(&self) -> String {
        StepLabel::name_tiled(
            &tr("Align"),
            self.set.as_deref().map(StepLabel::display_set).as_deref(),
            None,
            self.tile.as_ref().map(|tile| tile.title.as_str()),
            self.variant.as_ref().map(|variant| variant.title.as_str()),
        )
    }

    fn log_name(&self) -> String {
        StepLabel::name_tiled(
            &tr_en("Align"),
            self.set.as_deref(),
            None,
            self.tile.as_ref().map(|tile| tile.id.as_str()),
            self.variant.as_ref().map(|variant| variant.title.as_str()),
        )
    }

    /// The reference is a file of its own when the frames of several filters are aligned onto the same one, so a change to it
    /// makes this run stale although it is not among the frames.
    fn cache_inputs(&self) -> Vec<PathBuf> {
        self.reference.iter().cloned().collect()
    }

    fn run(
        &self,
        frames: &[PathBuf],
        context: &StackingContext,
    ) -> Result<Vec<PathBuf>, StackingError> {
        // Pass 1: stars of every frame (or just the manual reference).
        let chosen: Analysis;
        let mut known: HashMap<PathBuf, Vec<Star>> = HashMap::new();
        if let Some(reference) = &self.reference {
            chosen = self
                .analyze(reference, context)?
                .ok_or(StackingError::NoFrames)?;
            context.report(StackingEvent::ReferenceChosen {
                frame: reference.clone(),
                stars: chosen.stars.len(),
                fwhm: Self::median_fwhm(&chosen.stars),
            });
        } else {
            let choice = self.automatic_choice(frames, context, &StepName::of(self))?;
            for (frame, analysis) in frames.iter().zip(&choice.analyses) {
                if let Some(analysis) = analysis {
                    known.insert(frame.clone(), analysis.stars.clone());
                }
            }
            chosen = choice
                .analyses
                .into_iter()
                .nth(choice.index)
                .flatten()
                .ok_or(StackingError::NoFrames)?;
        }
        if chosen.stars.len() < self.matcher.minimum_matches {
            return Err(StackingError::AlignmentFailed {
                matched: chosen.stars.len(),
            });
        }

        // Pass 2: match and resample, frame by frame.
        let reference_stars = &chosen.stars;
        let (width, height, channel_count) = (chosen.width, chosen.height, chosen.channel_count);
        context.process_frames(frames, self, |path, frame| {
            if frame.width() != width
                || frame.height() != height
                || frame.channel_count() != channel_count
            {
                return Err(StackingError::FrameSizeMismatch {
                    width,
                    height,
                    channel_count,
                });
            }
            let stars = match known.get(path) {
                Some(stars) => stars.clone(),
                None => self.detector.detect(&frame),
            };
            // The reference itself.
            if stars == *reference_stars {
                context.report(StackingEvent::Aligned(FrameAlignment::new(
                    path,
                    stars.len(),
                    None,
                    None,
                    AlignmentStatus::Reference,
                )));
                return Ok(frame);
            }
            let found = self.matcher.best_match(reference_stars, &stars);
            let Some((transform, matches)) =
                found.filter(|(_, matches)| *matches >= self.matcher.minimum_matches)
            else {
                let matched = found.map_or(0, |(_, matches)| matches);
                context.report(StackingEvent::Aligned(FrameAlignment::new(
                    path,
                    stars.len(),
                    Some(matched),
                    None,
                    AlignmentStatus::NotMatched,
                )));
                return Err(StackingError::AlignmentFailed { matched });
            };
            context.report(StackingEvent::Aligned(FrameAlignment::new(
                path,
                stars.len(),
                Some(matches),
                Some(AlignmentGeometry::new(&transform, width, height)),
                AlignmentStatus::Aligned,
            )));
            Ok(frame.resampled(transform, self.interpolation, None, false)?)
        })
    }
}
