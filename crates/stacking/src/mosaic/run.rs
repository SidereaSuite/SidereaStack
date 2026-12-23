//! Swift: `Mosaic/StackingPipeline+Mosaic.swift`. The mosaic half of `StackingPipeline` (SIDEREA-156, SIDEREA-255): the plan splits
//! the lights of every filter by tile ([`plan`](super::plan)), the masters are built once from all of them, and each tile of each
//! filter then runs through the same chain as a plain stack (calibrate, debayer, align, remove trails) onto the reference of its own
//! tile and is integrated by [`TileStackStep`](crate::tile_stack_step::TileStackStep), which is cached.
//! [`MosaicComposer`] puts the tile stacks of one filter on the canvas. A run never solves a plate: the solutions of the tiles'
//! references come from the [`MosaicAnalysis`](super::reference_world::MosaicAnalysis) the settings carry.
//!
//! Differences from Swift: the stored assessments are not passed in but asked of `MosaicAnalysis` (`is_usable_reference`,
//! `best_reference`), which `MosaicSettings::analysis` holds. A run with `StackingSettings::analysis` fills it from its own Analyze
//! step (`StackingPipeline::settings_with_assessments`, `StoredAnalysis`); the functions that choose the tiles' references before a
//! run (`tile_references`, `mosaic_reference_tile`) read it from the settings they are given, so the app passes settings made by
//! `settings_with_assessments`. `best_reference` gets the lights of the tile's biggest filter and picks among them itself (Swift:
//! `analysisReference` finds the biggest exposure group first).

use crate::l10n::tr_log;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use stack_io::FitsReader;

use super::TileId;
use super::composer::{MosaicComposer, MosaicTileInput, TilePlacement};
use super::grid::{MosaicError, MosaicGrid, TileFootprint};
use super::reference_world::ReferenceWorld;
use super::settings::{MosaicInfo, MosaicSettings};
use crate::alignment::AlignmentStep;
use crate::error::StackingError;
use crate::integration_step::IntegrationResult;
use crate::log_text::LogText;
use crate::pipeline_masters::RunFiles;
use crate::pipeline_plan::Plan;
use crate::stack_basis::StackBasis;
use crate::stacking_log_header::StackingLogHeader;
use crate::stacking_pipeline::{StackedResult, StackingPipeline, UnitFiles};
use crate::stacking_session::StackingSession;
use crate::stacking_settings::StackingSettings;
use crate::stacking_space::SpaceStep;
use crate::step::{FrameRejection, StackingContext, StackingEvent, StackingStep, StepLabel, trace};

/// What the run log's header says about a mosaic: the tiles with their lights and reference, and the reference tile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MosaicLogSummary {
    pub tiles: Vec<MosaicLogTile>,
    pub reference_tile: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MosaicLogTile {
    pub label: String,
    pub lights: usize,
    pub reference: String,
}

/// The reference a tile is aligned onto: the file the steps made and the file the user added.
struct TileReference {
    file: PathBuf,
    origin: PathBuf,
}

/// One tile's integration: its unit, the stack and the coverage files, and what the integration rejected.
struct TileStack {
    unit: usize,
    stack: PathBuf,
    coverage: PathBuf,
    rejections: Vec<FrameRejection>,
}

fn tile_not_solved(plan: &Plan, tile: &str) -> StackingError {
    StackingError::MosaicTileNotSolved(plan.tile_title(tile))
}

impl StackingPipeline {
    // MARK: Log

    /// What the run log's header says about a mosaic: the tiles with their lights and reference, and the reference tile; `None` for
    /// a plain stack.
    pub fn mosaic_log_summary(
        session: &StackingSession,
        settings: &StackingSettings,
    ) -> Option<MosaicLogSummary> {
        let plan = Plan::new(session, settings);
        plan.mosaic.as_ref()?;
        let filters = Self::mosaic_filters(&plan);
        let tiles_of_plan = plan.tiles();
        let reference_tile = Self::reference_tile(&tiles_of_plan, &filters, &plan, settings);
        let analysis_known = plan
            .mosaic
            .as_ref()
            .is_some_and(|mosaic| mosaic.analysis.is_some())
            || settings.analysis.is_some();
        let tiles = tiles_of_plan
            .iter()
            .map(|tile| {
                let lights: Vec<PathBuf> = plan
                    .groups
                    .iter()
                    .filter(|group| group.tile.as_deref() == Some(tile))
                    .flat_map(|group| group.frames.iter().map(|frame| frame.url.clone()))
                    .collect();
                let name_of = |file: &Path| {
                    file.file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_default()
                };
                let reference = match (&settings.reference, plan.last_reference(tile)) {
                    (Some(chosen), _) if lights.contains(chosen) => {
                        format!("{} (chosen)", name_of(chosen))
                    }
                    (_, Some(last)) if lights.iter().any(|light| light == last) => {
                        format!("{} (as in the last run)", name_of(last))
                    }
                    _ if analysis_known => "chosen by the frame analysis".to_string(),
                    _ => "chosen by the alignment".to_string(),
                };
                MosaicLogTile {
                    label: plan.tile_log_label(tile),
                    lights: lights.len(),
                    reference,
                }
            })
            .collect();
        Some(MosaicLogSummary {
            tiles,
            reference_tile: reference_tile.map(|tile| plan.tile_log_label(&tile)),
        })
    }

    // MARK: Disk space

    /// The tile stacks (a stack and its coverage each, kept in the cache) and the composition of every filter's mosaic, for
    /// `space_plan`. `tail` is the last step before the integration of each unit. The composition holds a resampled box and its
    /// weights of every tile while it runs; the sizes are those of the tiles' frames, since where a tile lies on the canvas is only
    /// known from its solution.
    pub(crate) fn mosaic_space_steps(
        plan: &Plan,
        settings: &StackingSettings,
        channels: Option<usize>,
        tail: &BTreeMap<usize, String>,
    ) -> Vec<SpaceStep> {
        let units = plan.units();
        let mut steps = Vec::new();
        for (index, unit) in units.iter().enumerate() {
            let Some(first) = plan.lights_of_unit(unit).into_iter().next() else {
                continue;
            };
            let pixels = first.info.width as i64 * first.info.height as i64;
            let step = plan.tile_stack_step(unit, settings);
            steps.push(SpaceStep {
                id: step.id(),
                name: step.name(),
                frame_count: None,
                output_bytes: pixels
                    * (channels.unwrap_or(first.info.channel_count) as i64 + 1)
                    * 4,
                depends_on: tail.get(&index).cloned().into_iter().collect(),
                ..SpaceStep::default()
            });
        }
        for set_index in plan.mosaic_set_indexes() {
            let label = plan.set_label(set_index);
            let (pixels, channel_count) = Self::tile_pixels(set_index, plan, channels);
            steps.push(SpaceStep {
                id: StepLabel::id("mosaic", label.as_deref(), None, None),
                name: MosaicComposer::name(label.as_deref()),
                frame_count: None,
                output_bytes: 0,
                transient_bytes: pixels * (channel_count + 1) * 4,
                ..SpaceStep::default()
            });
        }
        steps
    }

    /// The bytes of the mosaics a run saves: all tiles of a filter side by side at most, and never more than the limit.
    pub(crate) fn mosaic_result_bytes(plan: &Plan) -> i64 {
        let Some(limits) = plan.mosaic.as_ref().map(|mosaic| mosaic.limits) else {
            return 0;
        };
        plan.mosaic_set_indexes()
            .into_iter()
            .map(|set_index| {
                let (pixels, channel_count) =
                    Self::tile_pixels(set_index, plan, if plan.debayers { Some(3) } else { None });
                pixels.min(limits.maximum_pixels) * channel_count * 4
            })
            .sum()
    }

    /// The pixels of one frame of every tile of a filter, added up, and the channels of a frame.
    fn tile_pixels(set_index: usize, plan: &Plan, channels: Option<usize>) -> (i64, i64) {
        let mut pixels = 0_i64;
        let mut channel_count = 1_i64;
        for unit in plan
            .units()
            .iter()
            .filter(|unit| unit.set_index == set_index)
        {
            let Some(first) = plan.lights_of_unit(unit).into_iter().next() else {
                continue;
            };
            pixels += first.info.width as i64 * first.info.height as i64;
            channel_count = channels.unwrap_or(first.info.channel_count) as i64;
        }
        (pixels, channel_count)
    }

    // MARK: Choosing references

    /// The tiles of each filter, in the order of `mosaic_set_indexes`.
    fn mosaic_filters(plan: &Plan) -> Vec<Vec<TileId>> {
        let units = plan.units();
        plan.mosaic_set_indexes()
            .into_iter()
            .map(|index| {
                units
                    .iter()
                    .filter(|unit| unit.set_index == index)
                    .filter_map(|unit| unit.tile.clone())
                    .collect()
            })
            .collect()
    }

    /// The light each tile of a mosaic run is aligned onto, from the headers and the stored assessments: the user's reference if the
    /// tile has it, else the one the tile was aligned onto last time (`MosaicTile::last_reference`) as long as it is a light of the
    /// tile and not marked (or kept), else the best-scored light of the tile's biggest filter. A tile without such a light is missing
    /// from the answer: the run then takes the sharpest frame of the alignment, which is very likely not plate solved. This is the
    /// choice `run` makes, so the app solves exactly these files before it starts. Empty for a plain stack.
    pub fn tile_references(
        session: &StackingSession,
        settings: &StackingSettings,
    ) -> BTreeMap<TileId, PathBuf> {
        let plan = Plan::new(session, settings);
        let units = plan.units();
        let mut references = BTreeMap::new();
        for tile in plan.tiles() {
            let indexes: Vec<usize> = (0..units.len())
                .filter(|&index| units[index].tile.as_deref() == Some(tile.as_str()))
                .collect();
            let origins: BTreeMap<usize, Vec<PathBuf>> = indexes
                .iter()
                .map(|&index| {
                    (
                        index,
                        plan.lights_of_unit(&units[index])
                            .into_iter()
                            .map(|frame| frame.url)
                            .collect(),
                    )
                })
                .collect();
            if let Some(reference) =
                Self::choose_tile_reference(&tile, &indexes, &origins, &plan, settings)
            {
                references.insert(tile, reference);
            }
        }
        references
    }

    /// The tile whose raster is the mosaic's canvas for a run of this session: `MosaicSettings::reference_tile`, else the tile of
    /// the reference frame the user chose, else the tile with the most exposure, preferring a tile that has lights in every filter
    /// (the composer needs the reference tile in each filter). `None` for a plain stack.
    pub fn mosaic_reference_tile(
        session: &StackingSession,
        settings: &StackingSettings,
    ) -> Option<TileId> {
        let plan = Plan::new(session, settings);
        let filters = Self::mosaic_filters(&plan);
        Self::reference_tile(&plan.tiles(), &filters, &plan, settings)
    }

    pub(crate) fn reference_tile(
        candidates: &[TileId],
        filters: &[Vec<TileId>],
        plan: &Plan,
        settings: &StackingSettings,
    ) -> Option<TileId> {
        if let Some(chosen) = plan
            .mosaic
            .as_ref()
            .and_then(|mosaic| mosaic.reference_tile.as_ref())
            && candidates.contains(chosen)
        {
            return Some(chosen.clone());
        }
        if let Some(file) = &settings.reference
            && let Some(tile) = plan
                .groups
                .iter()
                .find(|group| group.frames.iter().any(|frame| &frame.url == file))
                .and_then(|group| group.tile.clone())
            && candidates.contains(&tile)
        {
            return Some(tile);
        }
        let shared: Vec<&TileId> = candidates
            .iter()
            .filter(|tile| filters.iter().all(|list| list.contains(tile)))
            .collect();
        let pool: Vec<&TileId> = if shared.is_empty() {
            candidates.iter().collect()
        } else {
            shared
        };
        // Swift's `max(by:)`: the more exposure, of equal ones the lower number; the first of equal elements wins.
        let less = |first: &TileId, second: &TileId| {
            let (a, b) = (plan.seconds_of_tile(first), plan.seconds_of_tile(second));
            if a != b {
                a < b
            } else {
                plan.tile_number(first) > plan.tile_number(second)
            }
        };
        let mut best: Option<&TileId> = None;
        for tile in pool {
            if best.is_none_or(|current| less(current, tile)) {
                best = Some(tile);
            }
        }
        best.cloned()
    }

    /// `origins` are the lights (as the user added them) of each unit of the tile, by unit index.
    pub(crate) fn choose_tile_reference(
        tile: &str,
        unit_indexes: &[usize],
        origins: &BTreeMap<usize, Vec<PathBuf>>,
        plan: &Plan,
        settings: &StackingSettings,
    ) -> Option<PathBuf> {
        let all: BTreeSet<&PathBuf> = unit_indexes
            .iter()
            .flat_map(|index| origins.get(index).into_iter().flatten())
            .collect();
        if let Some(chosen) = &settings.reference
            && all.contains(chosen)
        {
            return Some(chosen.clone());
        }
        let analysis = plan
            .mosaic
            .as_ref()
            .and_then(|mosaic| mosaic.analysis.as_deref());
        if let Some(last) = plan.last_reference(tile)
            && all.contains(&last.to_path_buf())
            && analysis.is_none_or(|analysis| analysis.is_usable_reference(last))
        {
            return Some(last.to_path_buf());
        }
        // The scores only compare within a filter, so the filter with the most lights of the tile decides; of equal ones the first.
        let mut biggest: Option<usize> = None;
        for &index in unit_indexes {
            let count = |unit: usize| origins.get(&unit).map_or(0, Vec::len);
            if biggest.is_none_or(|current| count(current) < count(index)) {
                biggest = Some(index);
            }
        }
        let among = origins.get(&biggest?)?;
        analysis?.best_reference(among)
    }

    // MARK: Before the run

    /// What can be known about a mosaic run before its first step, and would otherwise only show after hours of calibrating: the
    /// tiles' references have solutions (a run never solves; without a frame analysis there is none) and the canvas of the tiles that
    /// have one is neither too far apart nor too large. A tile whose reference is only found by the alignment (no light assessed) is
    /// checked by `mosaic_tail` once it is known, as is the canvas of all tiles.
    pub(crate) fn check_mosaic(
        plan: &Plan,
        mosaic: &MosaicSettings,
        settings: &StackingSettings,
    ) -> Result<(), StackingError> {
        let (Some(first_light), Some(first_tile)) = (
            plan.groups.first().and_then(|group| group.frames.first()),
            plan.tiles().into_iter().next(),
        ) else {
            return Err(StackingError::NoFrames);
        };
        let Some(analysis) = mosaic.analysis.as_deref() else {
            return Err(tile_not_solved(plan, &first_tile));
        };
        let units = plan.units();
        let mut footprints: Vec<TileFootprint> = Vec::new();
        for tile in plan.tiles() {
            let indexes: Vec<usize> = (0..units.len())
                .filter(|&index| units[index].tile.as_deref() == Some(tile.as_str()))
                .collect();
            let origins: BTreeMap<usize, Vec<PathBuf>> = indexes
                .iter()
                .map(|&index| {
                    (
                        index,
                        plan.lights_of_unit(&units[index])
                            .into_iter()
                            .map(|frame| frame.url)
                            .collect(),
                    )
                })
                .collect();
            let Some(reference) =
                Self::choose_tile_reference(&tile, &indexes, &origins, plan, settings)
            else {
                continue;
            };
            let Some(world) =
                analysis.world(&reference, first_light.info.width, first_light.info.height)
            else {
                return Err(tile_not_solved(plan, &tile));
            };
            footprints.push(TileFootprint {
                tile: tile.clone(),
                width: first_light.info.width,
                height: first_light.info.height,
                wcs: world.wcs,
            });
        }
        let set_indexes = plan.mosaic_set_indexes();
        let filters = Self::mosaic_filters(plan);
        let candidates: Vec<TileId> = footprints
            .iter()
            .map(|footprint| footprint.tile.clone())
            .collect();
        let Some(reference_tile) = Self::reference_tile(&candidates, &filters, plan, settings)
        else {
            return Ok(());
        };
        let channel_counts: Vec<usize> = set_indexes
            .iter()
            .filter_map(|&index| {
                let unit = units.iter().find(|unit| unit.set_index == index)?;
                let light = plan.lights_of_unit(unit).into_iter().next()?;
                Some(if plan.debayers {
                    3
                } else {
                    light.info.channel_count
                })
            })
            .collect();
        Self::mosaic_canvas(&footprints, &reference_tile, &channel_counts, plan, mosaic)?;
        Ok(())
    }

    /// The canvas of the tiles, or the error that says why there is none: tiles too far apart to share a raster, or a mosaic above
    /// the limits (`MosaicChecks` blocks the start for both already; this is the check the run itself makes). `channel_counts` has
    /// one entry per filter.
    pub(crate) fn mosaic_canvas(
        footprints: &[TileFootprint],
        reference_tile: &str,
        channel_counts: &[usize],
        plan: &Plan,
        mosaic: &MosaicSettings,
    ) -> Result<MosaicGrid, StackingError> {
        let grid = match MosaicGrid::make(footprints, reference_tile) {
            Ok(grid) => grid,
            Err(MosaicError::TooFarApart(tile)) => {
                return Err(StackingError::MosaicTooFarApart(plan.tile_title(&tile)));
            }
            Err(MosaicError::UnknownReference(_)) => return Err(StackingError::NoFrames),
        };
        let result_bytes: i64 = channel_counts
            .iter()
            .map(|&count| grid.pixel_count() as i64 * count as i64 * 4)
            .sum();
        if grid.pixel_count() as i64 > mosaic.limits.maximum_pixels
            || result_bytes > mosaic.limits.maximum_result_bytes
        {
            return Err(StackingError::MosaicTooLarge {
                width: grid.width as i64,
                height: grid.height as i64,
            });
        }
        Ok(grid)
    }

    // MARK: The run

    /// The rest of a mosaic run, once the lights of every unit are calibrated and debayered: a reference per tile, alignment, trail
    /// removal and the cached integration of every tile, then the composition of the mosaic of each filter.
    pub(crate) fn mosaic_tail(
        plan: &Plan,
        mosaic: &MosaicSettings,
        settings: &StackingSettings,
        context: &StackingContext,
        files: &RunFiles,
        sets: &mut [UnitFiles],
    ) -> Result<Vec<StackedResult>, StackingError> {
        let units = plan.units();
        let active: Vec<usize> = (0..units.len())
            .filter(|&index| !sets[index].frames.is_empty())
            .collect();

        // One reference per tile; all filters of the tile are aligned onto it, so they share its raster and its solution.
        let mut references: BTreeMap<TileId, TileReference> = BTreeMap::new();
        for tile in plan.tiles() {
            let tile_units: Vec<usize> = active
                .iter()
                .copied()
                .filter(|&index| units[index].tile.as_deref() == Some(tile.as_str()))
                .collect();
            if tile_units.is_empty() {
                continue;
            }
            let origins: BTreeMap<usize, Vec<PathBuf>> = tile_units
                .iter()
                .map(|&index| (index, sets[index].origins.clone()))
                .collect();
            let mut origin =
                Self::choose_tile_reference(&tile, &tile_units, &origins, plan, settings);
            let mut file = origin.as_ref().and_then(|chosen| {
                tile_units.iter().find_map(|&unit| {
                    sets[unit]
                        .origins
                        .iter()
                        .position(|candidate| candidate == chosen)
                        .map(|position| sets[unit].frames[position].clone())
                })
            });
            if file.is_none() {
                // Nothing chosen, or the choice did not survive the steps before: the sharpest frame of the tile's biggest filter.
                // Very likely not solved, which the check below turns into an error naming the tile.
                let mut biggest: Option<usize> = None;
                for &unit in &tile_units {
                    if biggest
                        .is_none_or(|current| sets[current].frames.len() < sets[unit].frames.len())
                    {
                        biggest = Some(unit);
                    }
                }
                let Some(biggest) = biggest else {
                    continue;
                };
                let reference_names = plan.find_reference_step_name(&tile);
                let log_name = reference_names.log.clone();
                context.report(StackingEvent::StepStarted {
                    step: log_name.clone(),
                    frame_count: sets[biggest].frames.len(),
                });
                let picked = AlignmentStep::default().automatic_reference(
                    &sets[biggest].frames,
                    context,
                    &reference_names,
                )?;
                context.report(StackingEvent::StepFinished {
                    step: log_name,
                    reused: false,
                });
                origin = sets[biggest]
                    .frames
                    .iter()
                    .position(|candidate| candidate == &picked)
                    .map(|position| sets[biggest].origins[position].clone());
                file = Some(picked);
            }
            if let (Some(file), Some(origin)) = (file, origin) {
                references.insert(tile, TileReference { file, origin });
            }
        }

        // Where each tile lies on the sky is the plate solution of its reference. Nothing is solved here, so a tile without one stops
        // the run before the hours of aligning and stacking.
        let first_light = plan
            .groups
            .first()
            .and_then(|group| group.frames.first())
            .ok_or(StackingError::NoFrames)?;
        let analysis = mosaic.analysis.as_deref();
        let mut worlds: BTreeMap<TileId, ReferenceWorld> = BTreeMap::new();
        for tile in plan.tiles() {
            let Some(reference) = references.get(&tile) else {
                // A tile without a reference cannot be placed; its frames must not be stacked unaligned either.
                if active
                    .iter()
                    .any(|&index| units[index].tile.as_deref() == Some(tile.as_str()))
                {
                    return Err(tile_not_solved(plan, &tile));
                }
                continue;
            };
            let Some(world) = analysis.and_then(|analysis| {
                analysis.world(
                    &reference.origin,
                    first_light.info.width,
                    first_light.info.height,
                )
            }) else {
                return Err(tile_not_solved(plan, &tile));
            };
            worlds.insert(tile, world);
        }

        // Align, every unit onto the reference of its tile.
        for &index in &active {
            context.cancellation.check()?;
            let reference = units[index]
                .tile
                .as_ref()
                .and_then(|tile| references.get(tile))
                .ok_or(StackingError::NoFrames)?;
            let mut step = plan.alignment_step_of(&units[index]);
            step.reference = Some(reference.file.clone());
            let output = context.cached_files(&step, &sets[index].frames)?;
            let origins = trace(&sets[index].origins, &output);
            files.register(&output, &origins);
            sets[index].origins = origins;
            sets[index].frames = output;
        }
        // A unit none of whose frames could be aligned is left out with a message; the others are still stacked.
        for &index in active
            .iter()
            .filter(|&&index| sets[index].frames.is_empty())
        {
            context.report(StackingEvent::Message(tr_log("No frame of %@ could be aligned onto the reference, so it is left out of the result", &[&plan.unit_label(&units[index])])));
        }
        if !active.iter().any(|&index| !sets[index].frames.is_empty()) {
            return Err(StackingError::NoFrames);
        }

        // Trails, in every unit whose number of lights asks for it.
        for &index in &active {
            if sets[index].frames.is_empty() || !plan.removes_trails_of(&units[index], settings) {
                continue;
            }
            context.cancellation.check()?;
            let output = context.cached_files(
                &plan.trail_removal_step_of(&units[index]),
                &sets[index].frames,
            )?;
            let origins = trace(&sets[index].origins, &output);
            files.register(&output, &origins);
            sets[index].origins = origins;
            sets[index].frames = output;
            if sets[index].frames.is_empty() {
                context.report(StackingEvent::Message(tr_log("No frame of %@ could be read for the trail removal, so it is left out of the result", &[&plan.unit_label(&units[index])])));
            }
        }

        // The cached integration of every tile.
        let mut stacks: Vec<TileStack> = Vec::new();
        for &index in &active {
            if sets[index].frames.is_empty() {
                continue;
            }
            context.cancellation.check()?;
            let rejections: Arc<Mutex<Vec<FrameRejection>>> = Arc::default();
            let forward = context.sink();
            let capturing = {
                let rejections = Arc::clone(&rejections);
                context.rerouted(Arc::new(move |event| {
                    if let StackingEvent::Rejections { counts, .. } = &event
                        && let Ok(mut held) = rejections.lock()
                    {
                        *held = counts.clone();
                    }
                    forward(event);
                }))
            };
            let output = capturing.cached_files(
                &plan.tile_stack_step(&units[index], settings),
                &sets[index].frames,
            )?;
            let [stack, coverage] =
                <[PathBuf; 2]>::try_from(output).map_err(|_| StackingError::NoFrames)?;
            let rejected = rejections
                .lock()
                .map(|held| held.clone())
                .unwrap_or_default();
            stacks.push(TileStack {
                unit: index,
                stack,
                coverage,
                rejections: rejected,
            });
        }
        if stacks.is_empty() {
            return Err(StackingError::NoFrames);
        }

        // The canvas: the raster of the reference tile, grown to every tile that has a stack.
        let reader = FitsReader;
        let tile_of = |stack: &TileStack| units[stack.unit].tile.clone();
        let stacked_tiles: Vec<TileId> = plan
            .tiles()
            .into_iter()
            .filter(|tile| {
                stacks
                    .iter()
                    .any(|stack| tile_of(stack).as_ref() == Some(tile))
            })
            .collect();
        let mut footprints: Vec<TileFootprint> = Vec::new();
        for tile in &stacked_tiles {
            let (Some(world), Some(first)) = (
                worlds.get(tile),
                stacks
                    .iter()
                    .find(|stack| tile_of(stack).as_ref() == Some(tile)),
            ) else {
                continue;
            };
            let info = reader.read_info(&first.stack)?;
            footprints.push(TileFootprint {
                tile: tile.clone(),
                width: info.width,
                height: info.height,
                wcs: world.wcs.clone(),
            });
        }
        let set_indexes: Vec<usize> = plan
            .mosaic_set_indexes()
            .into_iter()
            .filter(|&index| {
                stacks
                    .iter()
                    .any(|stack| units[stack.unit].set_index == index)
            })
            .collect();
        let mut channel_count: BTreeMap<usize, usize> = BTreeMap::new();
        for &index in &set_indexes {
            if let Some(stack) = stacks
                .iter()
                .find(|stack| units[stack.unit].set_index == index)
            {
                channel_count.insert(index, reader.read_info(&stack.stack)?.channel_count);
            }
        }
        let tiles_of_set: Vec<Vec<TileId>> = set_indexes
            .iter()
            .map(|&index| {
                stacks
                    .iter()
                    .filter(|stack| units[stack.unit].set_index == index)
                    .filter_map(tile_of)
                    .collect()
            })
            .collect();
        let reference_tile = Self::reference_tile(&stacked_tiles, &tiles_of_set, plan, settings)
            .ok_or(StackingError::NoFrames)?;
        let counts: Vec<usize> = channel_count.values().copied().collect();
        let grid = Self::mosaic_canvas(&footprints, &reference_tile, &counts, plan, mosaic)?;
        let canvas_world = worlds
            .get(&grid.reference_tile)
            .ok_or(StackingError::NoFrames)?;
        let world = ReferenceWorld {
            frame: canvas_world.frame.clone(),
            plate: canvas_world.plate.clone(),
            wcs: grid.wcs.clone(),
        };

        // One mosaic per filter.
        let mut exposure: BTreeMap<&Path, f64> = BTreeMap::new();
        for group in &plan.groups {
            for frame in &group.frames {
                exposure.insert(
                    frame.url.as_path(),
                    frame.info.metadata.exposure_time.unwrap_or(0.0),
                );
            }
        }
        let mut results: Vec<StackedResult> = Vec::new();
        for &index in &set_indexes {
            let set = &plan.light_sets[index];
            let label = plan.set_label(index);
            let of_set: Vec<&TileStack> = stacks
                .iter()
                .filter(|stack| units[stack.unit].set_index == index)
                .collect();
            if !of_set
                .iter()
                .any(|stack| tile_of(stack).as_deref() == Some(grid.reference_tile.as_str()))
            {
                context.report(StackingEvent::Message(tr_log("%1$@ has no lights in the reference tile (%2$@), so it is left out of the mosaic", &[&plan.filter_name(index), &plan.tile_title(&grid.reference_tile)])));
                continue;
            }
            let inputs: Vec<MosaicTileInput> = of_set
                .iter()
                .filter_map(|stack| {
                    let tile = tile_of(stack)?;
                    let tile_world = worlds.get(&tile)?;
                    let lights = &sets[stack.unit].origins;
                    Some(MosaicTileInput {
                        title: plan.tile_title(&tile),
                        tile,
                        stack: stack.stack.clone(),
                        coverage: stack.coverage.clone(),
                        world: tile_world.clone(),
                        frames: lights.len(),
                        seconds: lights
                            .iter()
                            .map(|light| exposure.get(light.as_path()).copied().unwrap_or(0.0))
                            .sum(),
                    })
                })
                .collect();
            let log_name = MosaicComposer::log_name(label.as_deref());
            context.report(StackingEvent::StepStarted {
                step: log_name.clone(),
                frame_count: inputs.len(),
            });
            let composed =
                MosaicComposer::default().compose(&inputs, &grid, label.as_deref(), context)?;
            for line in Self::mosaic_log(&composed.placements, label.as_deref(), &grid, plan) {
                context.report(StackingEvent::Message(LogText::new(line)));
            }
            context.report(StackingEvent::StepFinished {
                step: log_name,
                reused: false,
            });

            let info = MosaicInfo {
                reference_tile: grid.reference_tile.clone(),
                placements: composed.placements,
                width: grid.width,
                height: grid.height,
            };
            let bases: Vec<StackBasis> = of_set
                .iter()
                .map(|stack| plan.basis_of_unit(&units[stack.unit]))
                .collect();
            let mut image = composed.image;
            image.metadata.wcs = Some(world.wcs.clone());
            results.push(StackedResult {
                filter: plan
                    .multiple_filters()
                    .then(|| set.filter.clone())
                    .flatten(),
                integration: IntegrationResult {
                    image,
                    rejection_map: None,
                    rejections: of_set
                        .iter()
                        .flat_map(|stack| stack.rejections.iter().cloned())
                        .collect(),
                    coverage: None,
                },
                basis: Some(StackBasis::merged(&bases)),
                variant: None,
                pass_events: None,
                world: Some(world.clone()),
                mosaic: Some(info),
            });
        }
        if results.is_empty() {
            return Err(StackingError::NoFrames);
        }
        Ok(results)
    }

    /// What the log says after a mosaic is composed: its size, and for every tile how it was placed and leveled and how much it
    /// weighs.
    fn mosaic_log(
        placements: &[TilePlacement],
        set: Option<&str>,
        grid: &MosaicGrid,
        plan: &Plan,
    ) -> Vec<String> {
        let number = StackingLogHeader::number;
        let mut lines = vec![format!(
            "Mosaic{} : {} \u{d7} {} px",
            set.map_or_else(String::new, |set| format!(" {set}")),
            grid.width,
            grid.height
        )];
        let weights: Vec<f64> = placements
            .iter()
            .map(|placement| {
                1.0 / (placement.background.noise * placement.background.noise)
                    .max(f64::MIN_POSITIVE)
            })
            .collect();
        let total: f64 = weights.iter().sum();
        for (placement, weight) in placements.iter().zip(&weights) {
            let correction = placement.correction;
            let offsets = placement
                .background
                .planes
                .iter()
                .map(|plane| number(plane.offset, 5))
                .collect::<Vec<_>>()
                .join(" / ");
            lines.push(format!(
                "{} : {} lights, shift {}, {} px, rotation {}\u{b0}, scale {}, brightness \u{d7}{}, offset {offsets}, weight {} %",
                plan.tile_log_label(&placement.tile),
                placement.frames,
                number(correction.dx, 2),
                number(correction.dy, 2),
                number(correction.rotation * 180.0 / std::f64::consts::PI, 4),
                number(correction.scale, 5),
                number(placement.background.scale, 4),
                number(if total > 0.0 { 100.0 * weight / total } else { 0.0 }, 1),
            ));
        }
        lines
    }
}
