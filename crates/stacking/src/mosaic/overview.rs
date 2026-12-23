//! Swift: `Mosaic/MosaicOverview.swift` (SIDEREA-255, SIDEREA-254): the tile of each light for the Frames table, the map of the tiles
//! on the canvas, the lights that do not match the stars of their tile's reference, and [`MosaicOverview::load`], which reads all of
//! it from the project and the stores. `TileExposure::typical_seconds` lives in `tile_exposure.rs`.
//!
//! Differences from Swift: the checks speak English only, and `load` runs through where Swift stops at a cancelled task.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use stack_core::wcs::PixelPoint;

use super::TileId;
use super::checks::{MosaicCheck, MosaicCheckTile, MosaicChecks, SolveFailure, TileSolveState};
use super::frame_positions::{FramePositions, stars_of};
use super::grid::{MosaicGrid, TileFootprint};
use super::reference_world::{MosaicAnalysis, ReferenceWorld};
use super::settings::{MosaicLimits, MosaicSettings};
use super::tile_exposure::TileExposure;
use super::tile_layout::{TileLayout, TileSource};
use crate::alignment::StarMatcher;
use crate::analysis_settings::StoredAnalysis;
use crate::frame_analysis::{FrameAnalysisOutcome, FrameMetrics};
use crate::frame_analysis_store::FrameAnalysisStore;
use crate::frame_project::FrameProject;
use crate::frame_table::FrameTile;
use crate::pipeline_plan::Plan;
use crate::plate_solve_store::{PlateSolveOutcome, PlateSolveStore, SolveFailureRecord};
use crate::stacking_pipeline::StackingPipeline;
use crate::stacking_session::SessionFrame;
use crate::stacking_settings::StackingSettings;
use std::sync::Arc;

impl TileLayout {
    /// The tile of each placed light as the Frames table shows it, with whether the user chose it (Swift: `frameTiles`).
    pub fn frame_tiles(&self) -> BTreeMap<PathBuf, FrameTile> {
        let titles: BTreeMap<&str, String> = self
            .tiles
            .iter()
            .map(|tile| (tile.id.as_str(), tile.title()))
            .collect();
        self.tile_of
            .iter()
            .filter_map(|(url, id)| {
                Some((
                    url.clone(),
                    FrameTile {
                        id: id.clone(),
                        title: titles.get(id.as_str())?.clone(),
                        is_manual: self.source.get(url) == Some(&TileSource::Manual),
                    },
                ))
            })
            .collect()
    }
}

/// Where one tile lies on the canvas.
#[derive(Debug, Clone, PartialEq)]
pub struct TileOutline {
    pub tile: TileId,
    /// The corners of the tile's rectangle, clockwise from the top left, in canvas pixels (the canvas' top left corner is
    /// (-0.5, -0.5)).
    pub corners: Vec<PixelPoint>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MosaicMap {
    pub width: usize,
    pub height: usize,
    pub outlines: Vec<TileOutline>,
}

impl MosaicMap {
    /// The outlines of `footprints` on the canvas of `MosaicGrid::make`; `None` when no canvas can be made (no footprint, an unknown
    /// reference, a tile too far from the others).
    pub fn make(footprints: &[TileFootprint], reference: &str) -> Option<MosaicMap> {
        let grid = MosaicGrid::make(footprints, reference).ok()?;
        let outlines = footprints
            .iter()
            .filter_map(|footprint| {
                let right = footprint.width as f64 - 0.5;
                let bottom = footprint.height as f64 - 0.5;
                let corners: Vec<PixelPoint> =
                    [(-0.5, -0.5), (right, -0.5), (right, bottom), (-0.5, bottom)]
                        .into_iter()
                        .filter_map(|(x, y)| {
                            grid.wcs
                                .pixel(footprint.wcs.sky_coordinate(PixelPoint { x, y }))
                        })
                        .collect();
                (corners.len() == 4).then(|| TileOutline {
                    tile: footprint.tile.clone(),
                    corners,
                })
            })
            .collect();
        Some(MosaicMap {
            width: grid.width,
            height: grid.height,
            outlines,
        })
    }
}

/// The lights of each tile whose stars do not match the tile's reference frame: they were measured but cannot be aligned onto it.
/// `references` names one frame per tile; a tile without one, or whose reference has no stars, is skipped, and so is a light
/// without a measurement. Swift stops at a cancelled task; this runs through.
pub fn unmatched_frames(
    layout: &TileLayout,
    references: &BTreeMap<TileId, PathBuf>,
    lights: &[SessionFrame],
    analysis: &dyn MosaicAnalysis,
    matcher: &StarMatcher,
) -> BTreeMap<TileId, Vec<PathBuf>> {
    let mut result: BTreeMap<TileId, Vec<PathBuf>> = BTreeMap::new();
    for tile in &layout.tiles {
        let Some(reference) = references.get(&tile.id) else {
            continue;
        };
        let Some(anchor) = stars_of(reference, analysis) else {
            continue;
        };
        for light in lights {
            if layout.tile_of.get(&light.url) != Some(&tile.id) || &light.url == reference {
                continue;
            }
            let Some(own) = stars_of(&light.url, analysis) else {
                continue;
            };
            if matcher.transform(&anchor, &own).is_none() {
                result
                    .entry(tile.id.clone())
                    .or_default()
                    .push(light.url.clone());
            }
        }
    }
    result
}

impl From<&SolveFailureRecord> for SolveFailure {
    fn from(record: &SolveFailureRecord) -> SolveFailure {
        SolveFailure {
            reason: record.reason.clone(),
            stars: record.stars,
            quads_tried: record.quads_tried,
        }
    }
}

/// Everything the mosaic mode shows before a start, read from the project and the stores (SIDEREA-156): the tiles and their exposure,
/// where each tile's reference stands in the plate solving, the map, and the checks that decide whether Start is allowed. It reads
/// stored data only and never measures or solves; run `load` off the main thread, the star matching of the checks takes a moment.
#[derive(Debug, Clone)]
pub struct MosaicOverview {
    pub layout: TileLayout,
    /// The light each tile is aligned onto and solved by (`StackingPipeline::tile_references`); a tile without a usable light has
    /// none.
    pub references: BTreeMap<TileId, PathBuf>,
    /// The tile whose raster the canvas takes; `None` while no tile has lights.
    pub reference_tile: Option<TileId>,
    /// How far the solving of each tile's reference has come.
    pub solves: BTreeMap<TileId, TileSolveState>,
    /// The tiles whose reference is measured but has no stored answer yet: the app solves these before the start.
    pub unsolved: BTreeMap<TileId, PathBuf>,
    /// The lights of the stack that are in no tile and stay out of the mosaic.
    pub unplaced: Vec<PathBuf>,
    /// One table per filter, each tile a row.
    pub exposures: Vec<TileExposure>,
    /// The median exposure time per filter and tile (`TileExposure::typical_seconds`).
    pub typical_seconds: BTreeMap<Option<String>, BTreeMap<TileId, f64>>,
    /// The solved tiles on the canvas; `None` while fewer than one tile is solved.
    pub map: Option<MosaicMap>,
    /// Errors first (`MosaicChecks::run`).
    pub checks: Vec<MosaicCheck>,
}

impl MosaicOverview {
    /// The message that stops Start, `None` when nothing does.
    pub fn blocking_message(&self) -> Option<String> {
        MosaicChecks::blocking_message(&self.checks)
    }

    /// `settings` are the run's settings (reference, Bayer override, analysis); their `mosaic` is replaced by the layout read here.
    /// `pending` holds the tiles the app is waiting for or solving at this moment; every other state comes from the stores.
    pub fn load(
        project: &FrameProject,
        settings: &StackingSettings,
        analysis: &FrameAnalysisStore,
        solves: &PlateSolveStore,
        pending: &BTreeMap<TileId, TileSolveState>,
        limits: MosaicLimits,
    ) -> MosaicOverview {
        let bayer_override = settings.bayer_override;
        let kept = settings
            .analysis
            .as_ref()
            .map(|analysis| analysis.kept.clone())
            .unwrap_or_default();
        let stores = |plan: &Plan, assessments| {
            StoredAnalysis::new(
                analysis.clone(),
                solves.clone(),
                bayer_override,
                kept.clone(),
                plan,
                assessments,
            )
        };
        let session = project.stacked_session();
        let own_plan = Plan::new(&session, &StackingSettings::default());
        let layout = FramePositions::layout_of(project, &stores(&own_plan, BTreeMap::new()));

        let lights = session.frames_of(crate::stacking_session::FrameGroup::Lights);
        let all_lights: Vec<PathBuf> = project
            .session
            .frames_of(crate::stacking_session::FrameGroup::Lights)
            .iter()
            .map(|frame| frame.url.clone())
            .collect();
        let outcomes = analysis.outcomes(&all_lights, bayer_override);
        let mut metrics: BTreeMap<PathBuf, FrameMetrics> = BTreeMap::new();
        for (url, outcome) in &outcomes {
            if let FrameAnalysisOutcome::Measured(measurement) = outcome {
                metrics.insert(url.clone(), measurement.metrics);
            }
        }
        let assessments = project.assessments(&metrics);
        let mut run = settings.clone();
        let mut mosaic = MosaicSettings::new(layout.clone());
        mosaic.limits = limits;
        run.mosaic = Some(mosaic);
        let run_plan = Plan::new(&session, &run);
        if let Some(mosaic) = run.mosaic.as_mut() {
            mosaic.analysis = Some(Arc::new(stores(&run_plan, assessments)));
        }
        let references = StackingPipeline::tile_references(&session, &run);

        // How each tile's reference stands: the stored solution makes the footprint, a stored failure is the reason, and a measured
        // reference without an answer waits for the app's queue.
        let mut states: BTreeMap<TileId, TileSolveState> = BTreeMap::new();
        let mut unsolved: BTreeMap<TileId, PathBuf> = BTreeMap::new();
        let mut footprints: Vec<TileFootprint> = Vec::new();
        // A tile whose lights are all gone (removed or excluded) stays stored, but it is no part of the mosaic: it has no reference to
        // solve and must not stop the start or count as an uncovered tile.
        let stacked_lights: BTreeSet<&PathBuf> = lights.iter().map(|light| &light.url).collect();
        let occupied: BTreeSet<&TileId> = layout
            .tile_of
            .iter()
            .filter(|(url, _)| stacked_lights.contains(url))
            .map(|(_, tile)| tile)
            .collect();
        let active_tiles: Vec<_> = layout
            .tiles
            .iter()
            .filter(|tile| occupied.contains(&tile.id))
            .collect();
        for tile in &active_tiles {
            let measured = references.get(&tile.id).and_then(|url| {
                let light = lights.iter().find(|light| &light.url == url)?;
                match outcomes.get(url)? {
                    FrameAnalysisOutcome::Measured(measurement) => Some((url, light, measurement)),
                    FrameAnalysisOutcome::Failed(_) => None,
                }
            });
            let Some((url, light, measurement)) = measured else {
                states.insert(tile.id.clone(), TileSolveState::NotMeasured);
                continue;
            };
            let identity = PlateSolveStore::star_identity(&measurement.stars);
            match solves.stored(url, &identity).map(|stored| stored.outcome) {
                Some(PlateSolveOutcome::Solved(_)) => {
                    let world = ReferenceWorld::stored(
                        url,
                        analysis,
                        solves,
                        bayer_override,
                        light.info.width,
                        light.info.height,
                    );
                    match world {
                        Some(world) => {
                            states.insert(tile.id.clone(), TileSolveState::Solved);
                            footprints.push(TileFootprint {
                                tile: tile.id.clone(),
                                width: light.info.width,
                                height: light.info.height,
                                wcs: world.wcs,
                            });
                        }
                        None => {
                            states.insert(
                                tile.id.clone(),
                                TileSolveState::Failed(SolveFailure::new("error")),
                            );
                        }
                    }
                }
                Some(PlateSolveOutcome::Failed(failure)) => {
                    states.insert(
                        tile.id.clone(),
                        TileSolveState::Failed(SolveFailure::from(&failure)),
                    );
                }
                None => {
                    states.insert(
                        tile.id.clone(),
                        pending
                            .get(&tile.id)
                            .cloned()
                            .unwrap_or(TileSolveState::Waiting),
                    );
                    unsolved.insert(tile.id.clone(), url.clone());
                }
            }
        }

        let reference_tile = StackingPipeline::mosaic_reference_tile(&session, &run);
        let exposures = TileExposure::of(project, &layout);

        let sets = session.frame_sets();
        let mut filter_tiles: BTreeMap<Option<String>, BTreeSet<TileId>> = BTreeMap::new();
        let mut channels: BTreeMap<Option<String>, BTreeSet<usize>> = BTreeMap::new();
        for set in &sets.lights {
            filter_tiles.insert(
                set.filter.clone(),
                set.frames()
                    .iter()
                    .filter_map(|frame| layout.tile_of.get(&frame.url).cloned())
                    .collect(),
            );
            channels.insert(
                set.filter.clone(),
                set.frames()
                    .iter()
                    .map(|frame| {
                        // A mosaic of the sensor is debayered by the run, so it ends up with three channels.
                        if frame.info.channel_count == 3
                            || bayer_override
                                .or(frame.info.metadata.bayer_pattern)
                                .is_some()
                        {
                            3
                        } else {
                            1
                        }
                    })
                    .collect(),
            );
        }
        let unplaced: Vec<PathBuf> = layout
            .unplaced
            .iter()
            .filter(|url| stacked_lights.contains(url))
            .cloned()
            .collect();

        let checks = MosaicChecks::run(
            &active_tiles
                .iter()
                .map(|tile| MosaicCheckTile {
                    id: tile.id.clone(),
                    title: tile.title(),
                })
                .collect::<Vec<_>>(),
            reference_tile.as_deref(),
            &states,
            &footprints,
            &filter_tiles,
            &channels,
            &unplaced,
            &unmatched_frames(
                &layout,
                &references,
                lights,
                &stores(&own_plan, BTreeMap::new()),
                &StarMatcher::default(),
            ),
            limits,
        );
        let map = reference_tile
            .as_deref()
            .and_then(|reference| MosaicMap::make(&footprints, reference))
            .or_else(|| {
                footprints
                    .first()
                    .and_then(|first| MosaicMap::make(&footprints, &first.tile))
            });
        MosaicOverview {
            typical_seconds: TileExposure::typical_seconds(project, &layout),
            layout,
            references,
            reference_tile,
            solves: states,
            unsolved,
            unplaced,
            exposures,
            map,
            checks,
        }
    }
}
