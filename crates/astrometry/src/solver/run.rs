//! Swift: `SolveRun.swift`. One solve: the prepared stars, the quads made from them and the search loops.

use std::collections::HashSet;
use std::ops::RangeInclusive;
use std::sync::Arc;

use stack_core::wcs::Wcs;

use super::PlateSolver;
use super::context::SolveContext;
use super::quad::{self, CIRCLE_SLACK, ImageQuad, generate_image_quads};
use super::quad_index::{BAND_COUNT, QuadBand, QuadBandSpec, SkyRegion};
use super::refinement::{
    LinearTan, P2, RefinementResult, fit_distortion, iterate, match_stars, root_mean_square_wcs,
};
use super::types::{DetectedStar, PlateSolution, PlateSolveFailure, SolveHints, SolveOptions};
use super::verification::{MagnitudeProfile, log10_false_alarm};
use crate::coordinate::CatalogCoordinate;
use crate::vec3::Vec3;

/// Radius of a match in pixels at best: three times the centroid error, at least this.
const RADIUS_FLOOR: f64 = 2.0;
/// Quad hits are not equal: the quick test needs `QUICK_REQUIRED` of up to `QUICK_TESTS` stars to land on a catalog star.
const QUICK_TESTS: usize = 10;
const QUICK_REQUIRED: usize = 3;
/// Reference stars for the quick test and the verification, as multiples of the detected stars used.
const QUICK_REFERENCE_FACTOR: f64 = 3.0;
const VERIFY_REFERENCE_FACTOR: f64 = 4.0;
const FINAL_REFERENCE_FACTOR: f64 = 3.0;
/// The quick test's extra radius per pixel of distance from the quad (the quad's code error grows the transform's error with
/// distance).
const SLOPE_BASE: f64 = 0.004;
/// A code match tolerance: base, plus the centroid error relative to the quad size, plus the gnomonic distortion of big quads.
const CODE_TOLERANCE_BASE: f64 = 0.01;
const CODE_TOLERANCE_CAP: f64 = 0.06;
/// Labelling ties: codes this close to the xC <= xD or xC + xD <= 1 border are also looked up with the other labelling.
const TIE_TOLERANCE: f64 = 0.012;

pub struct SolveRun<'a> {
    solver: &'a PlateSolver,
    context: &'a SolveContext<'a>,
    options: &'a SolveOptions,
    hints: &'a SolveHints,
    width: usize,
    height: usize,
    search_stars: Vec<P2>,
    refine_stars: Vec<P2>,
    scale_range: RangeInclusive<f64>,
    image_center: P2,
    diagonal: f64,
    quads: Vec<ImageQuad>,
    quads_tried: usize,
    candidates_checked: usize,
    profile: Option<Arc<MagnitudeProfile>>,
}

impl<'a> SolveRun<'a> {
    pub fn new(
        solver: &'a PlateSolver,
        context: &'a SolveContext<'a>,
        stars: &[DetectedStar],
        width: usize,
        height: usize,
        hints: &'a SolveHints,
        options: &'a SolveOptions,
    ) -> Result<SolveRun<'a>, PlateSolveFailure> {
        // Brightest first; a star within 3 pixels of a brighter one is a blend and dropped.
        let mut usable: Vec<DetectedStar> = stars
            .iter()
            .copied()
            .filter(|s| s.x.is_finite() && s.y.is_finite() && s.flux.is_finite())
            .collect();
        usable.sort_by(|a, b| {
            b.flux
                .total_cmp(&a.flux)
                .then(b.x.total_cmp(&a.x))
                .then(b.y.total_cmp(&a.y))
        });
        let wanted = options.refinement_stars.max(options.maximum_stars);
        let mut kept: Vec<P2> = Vec::new();
        for star in usable {
            let p = [star.x, star.y];
            if kept.iter().any(|k| {
                let d = [k[0] - p[0], k[1] - p[1]];
                d[0] * d[0] + d[1] * d[1] < 9.0
            }) {
                continue;
            }
            kept.push(p);
            if kept.len() == wanted {
                break;
            }
        }
        if kept.len() < PlateSolver::MINIMUM_STARS || width == 0 || height == 0 {
            return Err(PlateSolveFailure::NotEnoughStars { found: kept.len() });
        }
        let search_stars = kept[..options.maximum_stars.min(kept.len())].to_vec();
        let refine_stars = kept[..options.refinement_stars.min(kept.len())].to_vec();
        Ok(SolveRun {
            solver,
            context,
            options,
            hints,
            width,
            height,
            search_stars,
            refine_stars,
            scale_range: hints
                .pixel_scale_arcsec
                .clone()
                .unwrap_or(PlateSolver::DEFAULT_SCALE_RANGE),
            image_center: [(width as f64 - 1.0) / 2.0, (height as f64 - 1.0) / 2.0],
            diagonal: ((width * width + height * height) as f64).sqrt(),
            quads: Vec::new(),
            quads_tried: 0,
            candidates_checked: 0,
            profile: None,
        })
    }

    // MARK: Phases

    pub fn run(&mut self) -> Result<PlateSolution, PlateSolveFailure> {
        self.context.checkpoint()?;
        let points = self.search_stars.clone();
        self.quads = generate_image_quads(
            &points,
            PlateSolver::SMALLEST_QUAD_FRACTION * self.diagonal,
            self.diagonal,
            10,
            PlateSolver::MAXIMUM_IMAGE_QUADS,
        );
        let field_radius_degrees =
            (0.5 * self.diagonal * self.scale_range.end() / 3600.0).min(90.0);
        if let Some(pointing) = self.hints.pointing {
            let reach = self.hints.pointing_radius_degrees + field_radius_degrees;
            let region = if reach >= 85.0 {
                SkyRegion::WholeSky
            } else {
                SkyRegion::Cone {
                    center: CatalogCoordinate::new(pointing.ra, pointing.dec),
                    radius_degrees: reach,
                }
            };
            let upper = if self.options.blind_fallback {
                0.4
            } else {
                1.0
            };
            if let Some(solution) = self.search_region(region, true, 0.0..=upper)? {
                return Ok(solution);
            }
            if !self.options.blind_fallback {
                return Err(PlateSolveFailure::NoMatch {
                    quads_tried: self.quads_tried,
                });
            }
        }
        let lower = if self.hints.pointing.is_none() {
            0.0
        } else {
            0.4
        };
        if let Some(solution) = self.search_region(SkyRegion::WholeSky, false, lower..=1.0)? {
            return Ok(solution);
        }
        Err(PlateSolveFailure::NoMatch {
            quads_tried: self.quads_tried,
        })
    }

    /// Looks every image quad up in every band the scale range allows, cheap bands first. `None` when nothing verified.
    fn search_region(
        &mut self,
        region: SkyRegion,
        used_hints: bool,
        progress_range: RangeInclusive<f64>,
    ) -> Result<Option<PlateSolution>, PlateSolveFailure> {
        let smallest = PlateSolver::SMALLEST_QUAD_FRACTION * self.diagonal;
        let lowest = self.scale_range.start() * smallest / 3600.0 * 0.95;
        let highest = self.scale_range.end() * self.diagonal / 3600.0 * 1.05;
        let mut specs: Vec<QuadBandSpec> = (0..BAND_COUNT)
            .map(|index| QuadBandSpec { index })
            .filter(|spec| spec.max_diameter() >= lowest && spec.min_diameter() <= highest)
            .collect();
        specs.sort_by_key(|spec| std::cmp::Reverse(spec.index));
        if specs.is_empty() {
            return Ok(None);
        }
        let slice = (progress_range.end() - progress_range.start()) / specs.len() as f64;
        for (n, spec) in specs.iter().enumerate() {
            let start = progress_range.start() + slice * n as f64;
            self.context.checkpoint()?;
            let (band, _) = self.solver.band(*spec, region, self.context)?;
            self.context.report(start + slice * 0.5);
            if let Some(solution) = self.search_band(
                &band,
                region,
                used_hints,
                (start + slice * 0.5, slice * 0.5),
            )? {
                return Ok(Some(solution));
            }
        }
        Ok(None)
    }

    fn search_band(
        &mut self,
        band: &QuadBand,
        region: SkyRegion,
        used_hints: bool,
        progress: (f64, f64),
    ) -> Result<Option<PlateSolution>, PlateSolveFailure> {
        let spec = band.spec;
        let scale_low = self.scale_range.start() * 0.8;
        let scale_high = self.scale_range.end() * 1.25;
        let theta = spec.max_diameter().to_radians();
        let projection_tolerance =
            (CODE_TOLERANCE_CAP - CODE_TOLERANCE_BASE).min(0.4 * theta * theta);
        for n in 0..self.quads.len() {
            let quad = self.quads[n];
            self.context.checkpoint()?;
            if n & 1023 == 0 {
                self.context
                    .report(progress.0 + progress.1 * n as f64 / self.quads.len().max(1) as f64);
            }
            // Scales this quad could have in this band.
            let scale_of_band_low = spec.min_diameter() * 3600.0 / quad.diameter * 0.97;
            let scale_of_band_high = spec.max_diameter() * 3600.0 / quad.diameter * 1.03;
            if !(scale_of_band_high >= scale_low && scale_of_band_low <= scale_high) {
                continue;
            }
            self.quads_tried += 1;
            let tolerance = CODE_TOLERANCE_BASE
                + projection_tolerance
                + 3.0 * self.options.centroid_error_pixels / quad.diameter;
            let points: Vec<P2> = (0..4).map(|k| self.search_stars[quad.stars[k]]).collect();
            for mirrored in [false, true] {
                let p: Vec<P2> = if mirrored {
                    points.iter().map(|q| [-q[0], q[1]]).collect()
                } else {
                    points.clone()
                };
                let Some((c, d)) = quad::frame_coordinates(p[0], p[1], p[2], p[3], CIRCLE_SLACK)
                else {
                    continue;
                };
                for labelled in quad::labellings(c, d, TIE_TOLERANCE) {
                    let mut found: Option<PlateSolution> = None;
                    band.for_each_candidate(labelled.code, tolerance, &mut |ids| -> Result<
                        (),
                        PlateSolveFailure,
                    > {
                        if found.is_some() {
                            return Ok(());
                        }
                        self.context.checkpoint()?;
                        found = self.evaluate(
                            band,
                            region,
                            ids,
                            &quad,
                            labelled.order,
                            mirrored,
                            used_hints,
                        )?;
                        Ok(())
                    })?;
                    if found.is_some() {
                        return Ok(found);
                    }
                }
            }
        }
        Ok(None)
    }

    // MARK: Hit evaluation

    #[allow(clippy::too_many_arguments)]
    fn evaluate(
        &mut self,
        band: &QuadBand,
        region: SkyRegion,
        ids: [u32; 4],
        quad: &ImageQuad,
        order: [u8; 4],
        mirrored: bool,
        used_hints: bool,
    ) -> Result<Option<PlateSolution>, PlateSolveFailure> {
        self.candidates_checked += 1;
        // The catalog quad's star k pairs with the image quad's star order[k].
        let sky: Vec<Vec3> = (0..4).map(|k| band.vectors[ids[k] as usize]).collect();
        if let SkyRegion::Cone {
            center,
            radius_degrees,
        } = region
        {
            // The patch is rounded outward from the hinted cone; hits outside the hinted cone are not interesting.
            if sky[0].separation_degrees(center.unit_vector()) > radius_degrees {
                return Ok(None);
            }
        }
        let image_points: Vec<P2> = (0..4)
            .map(|k| self.search_stars[quad.stars[order[k] as usize]])
            .collect();
        let Some(model) = LinearTan::from_quad(&image_points, &sky, mirrored, self.image_center)
        else {
            return Ok(None);
        };
        let scale = model.pixel_scale_arcsec();
        if !(scale >= self.scale_range.start() * 0.85 && scale <= self.scale_range.end() * 1.18) {
            return Ok(None);
        }
        let mut anchor = [0.0, 0.0];
        for p in &image_points {
            anchor[0] += p[0] / 4.0;
            anchor[1] += p[1] / 4.0;
        }
        let members: HashSet<usize> = quad.stars.iter().copied().collect();
        if !self.quick_check(&model, anchor, &members) {
            return Ok(None);
        }
        let Some(verified) = self.verify(&model, anchor) else {
            return Ok(None);
        };
        self.finalize(verified, used_hints).map(Some)
    }

    fn match_radius(&self) -> f64 {
        RADIUS_FLOOR.max(3.0 * self.options.centroid_error_pixels)
    }

    fn profile(&mut self) -> Arc<MagnitudeProfile> {
        if let Some(profile) = &self.profile {
            return Arc::clone(profile);
        }
        let profile = self.solver.magnitude_profile();
        self.profile = Some(Arc::clone(&profile));
        profile
    }

    /// The radius slope per pixel of distance from the quad: the code tolerance plus the gnomonic mismatch of a big field.
    fn slope(&self, model: &LinearTan) -> f64 {
        let half_field = (0.5 * self.diagonal * model.pixel_scale_arcsec() / 3600.0).to_radians();
        SLOPE_BASE + 0.5 * half_field * half_field
    }

    fn footprint_area(&self, model: &LinearTan) -> f64 {
        let degrees = model.pixel_scale_arcsec() / 3600.0;
        (self.width * self.height) as f64 * degrees * degrees
    }

    fn quick_check(&mut self, model: &LinearTan, anchor: P2, members: &HashSet<usize>) -> bool {
        let profile = self.profile();
        let limit = profile.limit(
            QUICK_REFERENCE_FACTOR * self.search_stars.len() as f64,
            self.footprint_area(model),
        );
        let degrees = model.pixel_scale_arcsec() / 3600.0;
        let slope = self.slope(model);
        let mut tested = 0;
        let mut hits = 0;
        for (j, p) in self.search_stars.iter().enumerate() {
            if members.contains(&j) {
                continue;
            }
            if tested == QUICK_TESTS {
                break;
            }
            tested += 1;
            let offset = [p[0] - anchor[0], p[1] - anchor[1]];
            let radius = (self.match_radius()
                + slope * (offset[0] * offset[0] + offset[1] * offset[1]).sqrt())
                * degrees;
            let mut found = false;
            self.solver.catalog.for_each_star_in_cone(
                CatalogCoordinate::from_unit_vector(model.sky_vector(*p)),
                radius,
                limit,
                |_| found = true,
            );
            if found {
                hits += 1;
                if hits >= QUICK_REQUIRED {
                    return true;
                }
            } else if hits + (QUICK_TESTS - tested) < QUICK_REQUIRED {
                return false;
            }
        }
        false
    }

    /// Catalog stars around the model's field, brightest first: about `factor` per detected star in the frame.
    fn references(&mut self, model: &LinearTan, star_count: usize, factor: f64) -> Vec<Vec3> {
        let profile = self.profile();
        let degrees = model.pixel_scale_arcsec() / 3600.0;
        let radius = (0.5 * self.diagonal * degrees * 1.15).min(90.0);
        let frame_area = self.footprint_area(model);
        let target = ((factor * star_count as f64 * std::f64::consts::PI * radius * radius
            / frame_area)
            .round() as usize)
            .max(8);
        let mut limit = profile.limit(factor * star_count as f64, frame_area);
        let center = CatalogCoordinate::from_unit_vector(model.frame.center);
        let mut found = Vec::new();
        for _ in 0..4 {
            found = self.solver.catalog.stars_in_cone(center, radius, limit);
            if found.len() >= target || limit >= profile.faintest {
                break;
            }
            limit += 1.5;
        }
        found.sort_by(|a, b| a.magnitude.total_cmp(&b.magnitude));
        found
            .iter()
            .take(target)
            .map(|s| Vec3::from_degrees(s.ra_degrees, s.dec_degrees))
            .collect()
    }

    fn verify(&mut self, model: &LinearTan, anchor: P2) -> Option<RefinementResult> {
        let count = self.search_stars.len();
        let refs = self.references(model, count, VERIFY_REFERENCE_FACTOR);
        if refs.len() < PlateSolver::MINIMUM_MATCHES {
            return None;
        }
        let slope = self.slope(model);
        let base = self.match_radius();
        let result = iterate(
            model,
            &refs,
            &self.search_stars,
            self.width,
            self.height,
            3,
            |p| {
                let d = [p[0] - anchor[0], p[1] - anchor[1]];
                base + slope * (d[0] * d[0] + d[1] * d[1]).sqrt()
            },
            base,
            base + slope * self.diagonal / 2.0,
        )?;
        if result.matches.len() < PlateSolver::MINIMUM_MATCHES {
            return None;
        }
        let log_p = log10_false_alarm(
            result.matches.len(),
            result.in_frame,
            self.search_stars.len(),
            result.radius,
            (self.width * self.height) as f64,
        );
        (log_p <= PlateSolver::ACCEPTANCE_LOG_FALSE_ALARM).then_some(result)
    }

    // MARK: Final fit

    fn finalize(
        &mut self,
        verified: RefinementResult,
        used_hints: bool,
    ) -> Result<PlateSolution, PlateSolveFailure> {
        self.context.checkpoint()?;
        let floor = self.match_radius();
        let refine_count = self.refine_stars.len();
        let refs = self.references(&verified.model, refine_count, FINAL_REFERENCE_FACTOR);
        let tight = floor.max(3.0 * verified.rms_pixels);
        let better = iterate(
            &verified.model,
            &refs,
            &self.refine_stars,
            self.width,
            self.height,
            6,
            |_| tight,
            floor,
            tight,
        );
        if let Some(better) = better
            && better.matches.len() >= verified.matches.len()
        {
            let stars = self.refine_stars.clone();
            return self.solution(better, &refs, &stars, used_hints, floor);
        }
        let count = self.search_stars.len();
        let search_refs = self.references(&verified.model, count, VERIFY_REFERENCE_FACTOR);
        let stars = self.search_stars.clone();
        self.solution(verified, &search_refs, &stars, used_hints, floor)
    }

    fn solution(
        &self,
        result: RefinementResult,
        references: &[Vec3],
        stars: &[P2],
        used_hints: bool,
        floor: f64,
    ) -> Result<PlateSolution, PlateSolveFailure> {
        let mut wcs: Wcs = result.model.wcs();
        let mut matches = result.matches.clone();
        let mut rms = root_mean_square_wcs(&wcs, &matches, references, stars);
        if self.options.fit_distortion
            && matches.len() >= 25
            && let Some(mut with_sip) = fit_distortion(
                &result.model,
                &matches,
                references,
                stars,
                self.width,
                self.height,
            )
        {
            let mut sip_rms = root_mean_square_wcs(&with_sip, &matches, references, stars);
            // Stars the plain TAN fit lost to its own distortion may match now: one more round with the distorted model.
            if sip_rms < 0.9 * rms {
                let radius = floor.max(3.0 * sip_rms);
                let again = match_stars(
                    |v| with_sip.pixel(v.sky_coordinate()).map(|p| [p.x, p.y]),
                    references,
                    stars,
                    self.width,
                    self.height,
                    |_| radius,
                );
                if again.matches.len() >= matches.len()
                    && let Some(refit) = fit_distortion(
                        &result.model,
                        &again.matches,
                        references,
                        stars,
                        self.width,
                        self.height,
                    )
                {
                    let refit_rms = root_mean_square_wcs(&refit, &again.matches, references, stars);
                    if refit_rms < 1.15 * sip_rms {
                        with_sip = refit;
                        sip_rms = refit_rms;
                        matches = again.matches;
                    }
                }
                wcs = with_sip;
                rms = sip_rms;
            }
        }
        let scale = wcs.pixel_scale();
        Ok(PlateSolution {
            wcs,
            matched_stars: matches.len(),
            used_stars: stars.len(),
            rms_arcsec: rms * scale,
            pixel_scale: scale,
            solve_seconds: self.context.elapsed(),
            used_hints,
            quads_tried: self.quads_tried,
            candidates_checked: self.candidates_checked,
        })
    }
}
