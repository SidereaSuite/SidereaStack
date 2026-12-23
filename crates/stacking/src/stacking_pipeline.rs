//! Swift: `StackingPipeline.swift`. Chains the steps of a stack: read RAW -> masters -> calibrate -> debayer -> align -> remove
//! trails -> integrate. The frames fall into sets (`FrameSets`): one master flat per filter, one master dark per exposure time,
//! one master bias; the lights of each filter are calibrated with the masters that fit them and integrated into a result of their
//! own, and all results are aligned onto the same reference frame, so they register with each other. A filter with
//! `TrailRemovalStep::AUTOMATIC_FROM_LIGHTS` to `AUTOMATIC_BELOW_LIGHTS - 1` lights has the trails of satellites and aircraft
//! blanked before it is integrated. Without lights a run stops after the masters ([`StackingPipeline::build_masters`]).
//!
//! The mosaic half of the run (SIDEREA-255) is `mosaic/run.rs`; this file only branches to it.
//!
//! With `settings.analysis` a run starts with the Analyze step ([`pipeline_analysis`](crate::pipeline_analysis)): the lights that
//! miss a measurement are measured, the reference is the best-scored light of the biggest filter, and the stacks get the world
//! coordinates of the reference from the project's stores. Without it the reference is the user's choice or the best frame by its
//! stars. All texts are English.

use crate::l10n::{tr, tr_log};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use stack_core::ImageBuffer;
use stack_io::ImageFormatRegistry;

use crate::calibration_sets::{FrameSet, MasterSlot};
use crate::cancellation::CancellationFlag;
use crate::error::StackingError;
use crate::frame_assessment::FrameAssessment;
use crate::integration_step::IntegrationResult;
use crate::master_library::MasterKind;
use crate::master_naming::MasterNaming;
use crate::mosaic::reference_world::ReferenceWorld;
use crate::mosaic::settings::MosaicInfo;
use crate::pipeline_masters::{Masters, RunFiles, prepare_masters};
use crate::pipeline_plan::{Plan, Source};
use crate::pipeline_variants::{VariantPass, VariantRawConversion};
use crate::raw_conversion_step::RawConversionStep;
use crate::stack_basis::{StackBasis, StackRunEvents};
use crate::stack_variant::{StackVariantInfo, StackVariantRun};
use crate::stacking_session::{FrameGroup, SessionFrame, StackingSession};
use crate::stacking_settings::StackingSettings;
use crate::stacking_space::{SpacePlan, SpaceStep};
use crate::step::{
    EventSink, StackingContext, StackingEvent, StackingRun, StackingStep, StepName, trace,
};

/// The log name of the step that picks the reference frame all filters are aligned onto (English; the title is `reference_step`).
pub const REFERENCE_STEP_NAME: &str = "Find Reference";

/// The log name of the step that measures the lights still missing a measurement before a stack takes its reference from them
/// (English; the title is `analyze_step`).
pub const ANALYZE_STEP_NAME: &str = "Analyze";

/// The names of the step that picks the reference frame: its title in the language of the interface, its log name.
pub fn reference_step() -> StepName {
    StepName::new(tr("Find Reference"), REFERENCE_STEP_NAME)
}

/// The names of the step that measures the lights.
pub fn analyze_step() -> StepName {
    StepName::new(tr("Analyze"), ANALYZE_STEP_NAME)
}

/// Whether the trail removal runs for the lights of one filter, and the number of lights that decides it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrailRemovalDecision {
    /// The filter; `None` while the lights have one filter only, or none. Lights without a filter among others read "No filter".
    pub filter: Option<String>,
    pub lights: usize,
    pub runs: bool,
    /// The title of the mosaic tile the lights are of ("Tile 3"); `None` for a plain stack.
    pub tile: Option<String>,
}

/// A master a masters-only run built, and where it went.
#[derive(Debug, Clone, PartialEq)]
pub struct BuiltMaster {
    pub kind: MasterKind,
    /// The kind and what tells masters of that kind apart, like "Dark 180 s" or "Flat L", with the session's title.
    pub title: String,
    /// The same with the session's label, for the run log; `None` for a master that was not made by the pipeline.
    pub log_title: Option<String>,
    pub frame_count: usize,
    /// The copy in the project's `masters` folder; `None` when the run had no such folder.
    pub saved_to: Option<PathBuf>,
    pub added_to_library: bool,
}

/// One finished stack: the lights of one filter, integrated.
#[derive(Debug, Clone)]
pub struct StackedResult {
    /// The filter of the lights. `None` when the project has lights of one filter only, or of none: the stack is not told apart
    /// from others then.
    pub filter: Option<String>,
    pub integration: IntegrationResult,
    /// What went into this stack: its lights and how each group of them was calibrated (SIDEREA-112).
    pub basis: Option<StackBasis>,
    /// The stack variant this result is of (SIDEREA-159); `None` for the stack of the project's own assignment. A variant has a
    /// result for the filters whose calibration it changes and none for the others.
    pub variant: Option<StackVariantInfo>,
    /// What the pass of this variant reported about its frames; `None` for the project's own stack, whose events are the run's. The
    /// frame report of a variant reads it, so that a variant never writes over the project's.
    pub pass_events: Option<PassEvents>,
    /// The world coordinates of the image and the frame whose plate solution they come from. Set for a mosaic (the canvas'
    /// coordinates, SIDEREA-255); a plain stack gets those of its reference when the run has a frame analysis whose stores hold a
    /// valid solution of it (`with_world_coordinates`).
    pub world: Option<ReferenceWorld>,
    /// How the tiles of a mosaic lie on its canvas; `None` for a plain stack.
    pub mosaic: Option<MosaicInfo>,
}

/// The events of one variant's pass (`StackRunEvents`), shared by the results of that pass.
#[derive(Clone)]
pub struct PassEvents(pub Arc<StackRunEvents>);

impl std::fmt::Debug for PassEvents {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PassEvents")
    }
}

/// What `stack` made: the results and the file the units were aligned onto (`None` while a single set picked its own).
struct Stacked {
    results: Vec<StackedResult>,
    reference: Option<PathBuf>,
    /// The file of each light as it enters the alignment (calibrated, debayered), by the file the user added, for the project's own
    /// plan: where a variant needs the reference frame but has none of its own (it leaves that frame's session out, SIDEREA-225).
    before_alignment: BTreeMap<PathBuf, PathBuf>,
}

impl StackedResult {
    /// The same result as the stack of this variant.
    pub(crate) fn with_variant(
        mut self,
        variant: StackVariantInfo,
        pass_events: Arc<StackRunEvents>,
    ) -> StackedResult {
        self.variant = Some(variant);
        self.pass_events = Some(PassEvents(pass_events));
        self
    }

    pub fn image(&self) -> &ImageBuffer {
        &self.integration.image
    }

    pub fn rejection_map(&self) -> Option<&ImageBuffer> {
        self.integration.rejection_map.as_ref()
    }

    /// How many frames went into the stack (`NCOMBINE`).
    pub fn frame_count(&self) -> usize {
        self.integration
            .image
            .metadata
            .header_cards
            .get("NCOMBINE")
            .and_then(|text| text.trim().parse().ok())
            .unwrap_or(self.integration.rejections.len())
    }
}

/// The files of one filter at the stage the run has reached, and the files the user added for them.
#[derive(Default, Clone)]
pub(crate) struct UnitFiles {
    pub(crate) origins: Vec<PathBuf>,
    pub(crate) frames: Vec<PathBuf>,
}

pub struct StackingPipeline;

impl StackingPipeline {
    /// The names of the steps this run will go through, in run order: the same `StepName`s `StackingEvent::Progress` carries, so a UI
    /// can list them before the first one starts. Without lights only the master steps ([`build_masters`](Self::build_masters)).
    pub fn step_names(session: &StackingSession, settings: &StackingSettings) -> Vec<StepName> {
        if !Self::has_work(session, settings) {
            return Vec::new();
        }
        let plan = Plan::new(session, settings);
        let passes = Self::variant_passes(&plan, session, settings);
        let mut names: Vec<StepName> = Vec::new();
        if plan.converts_raw() {
            names.push(StepName::of(&RawConversionStep::default()));
        }
        for conversion in Self::variant_raw_conversions(&plan, &passes) {
            names.push(StepName::of(&conversion.step));
        }
        for index in plan.built_bias_indexes() {
            names.push(StepName::of(&plan.bias_step(index)));
        }
        for index in plan.built_dark_indexes() {
            names.push(StepName::of(&plan.dark_step(index, None)));
        }
        for index in plan.built_flat_indexes() {
            names.push(StepName::of(&plan.flat_step(index, None)));
        }
        if plan.groups.is_empty() {
            return names;
        }
        if Self::analyzes(settings) {
            names.insert(0, analyze_step());
        }
        for group in &plan.groups {
            if plan.calibrates(group, settings) {
                names.push(StepName::of(&plan.calibration_step(group)));
            }
        }
        if plan.mosaic.is_some() {
            // The per-light steps of every tile, the tile stacks and the composition of each filter's mosaic.
            names.extend(plan.mosaic_step_names(settings));
            return names;
        }
        if plan.debayers {
            for index in 0..plan.light_sets.len() {
                names.push(StepName::of(&plan.debayer_step(index)));
            }
        }
        if Self::finds_reference(&plan, settings) {
            names.push(reference_step());
        }
        for index in 0..plan.light_sets.len() {
            names.push(StepName::of(&plan.alignment_step(index)));
        }
        for index in 0..plan.light_sets.len() {
            if plan.removes_trails(index, settings) {
                names.push(StepName::of(&plan.trail_removal_step(index)));
            }
        }
        for index in 0..plan.light_sets.len() {
            names.push(StepName::of(&plan.integration_step(index, settings)));
        }
        Self::variant_step_names(&mut names, &passes, settings);
        names
    }

    /// The titles of the steps of the run ([`step_names`](Self::step_names)), in the language of the interface, as `Progress` carries
    /// them in `step`.
    pub fn steps(session: &StackingSession, settings: &StackingSettings) -> Vec<String> {
        Self::step_names(session, settings)
            .into_iter()
            .map(|name| name.title)
            .collect()
    }

    /// The log names of the steps of the run, which a run in progress matches its steps by.
    pub fn log_steps(session: &StackingSession, settings: &StackingSettings) -> Vec<String> {
        Self::step_names(session, settings)
            .into_iter()
            .map(|name| name.log)
            .collect()
    }

    /// What a run of this session puts into the stack of each filter, in the order of the filters' light sets (the biggest first):
    /// the lights and the calibration of every light group, decided from the headers alone.
    pub fn stack_bases(session: &StackingSession, settings: &StackingSettings) -> Vec<StackBasis> {
        let plan = Plan::new(session, settings);
        (0..plan.light_sets.len())
            .map(|index| plan.basis_of_set(index))
            .collect()
    }

    /// What the trail removal does in a run of this session, per filter of the lights (one entry while there is one filter or none):
    /// how many lights it has and whether the step runs for them. Empty without lights.
    pub fn trail_removal(
        session: &StackingSession,
        settings: &StackingSettings,
    ) -> Vec<TrailRemovalDecision> {
        let plan = Plan::new(session, settings);
        plan.units()
            .iter()
            .map(|unit| {
                let set = &plan.light_sets[unit.set_index];
                TrailRemovalDecision {
                    filter: plan.multiple_filters().then(|| {
                        set.filter
                            .clone()
                            .unwrap_or_else(|| StackingSession::NO_FILTER_NAME.to_string())
                    }),
                    lights: plan.lights_of_unit(unit).len(),
                    runs: plan.removes_trails_of(unit, settings),
                    tile: unit.tile.as_deref().map(|tile| plan.tile_title(tile)),
                }
            })
            .collect()
    }

    /// Several filters need one reference for all of them, which the user may have chosen or the analysis found; a single set picks
    /// its own while it aligns.
    fn finds_reference(plan: &Plan, settings: &StackingSettings) -> bool {
        plan.mosaic.is_none()
            && plan.light_sets.len() > 1
            && settings.reference.is_none()
            && settings.analysis.is_none()
    }

    /// Whether a run of this session has anything to do: lights to stack, or a master to build from calibration frames. Only
    /// finished master files (or nothing) mean no work, so a run is neither announced nor started.
    pub fn has_work(session: &StackingSession, settings: &StackingSettings) -> bool {
        let plan = Plan::new(session, settings);
        !plan.groups.is_empty() || plan.builds_any_master()
    }

    /// The master slots a run of this session builds from its frames, in build order (the bias, the darks by exposure time, the
    /// flats by filter, each set of a session on its own): not those a finished master replaces, a dark or flat no light needs, or a
    /// set that already is a single master file. `premade` are the slots the project has a finished master for (a slot without
    /// label serves every slot of its kind); without lights they play no part and every set is built. The names of these masters
    /// are `StackingSettings::built_master_names`.
    pub fn built_master_slots(
        session: &StackingSession,
        premade: &BTreeSet<MasterSlot>,
    ) -> Vec<MasterSlot> {
        // The plan only asks whether a slot has a file, never which.
        let files = premade
            .iter()
            .map(|slot| (slot.clone(), PathBuf::from("/")))
            .collect();
        let settings = StackingSettings {
            premade_masters: crate::master_matching::PremadeMasters::new(files),
            ..StackingSettings::default()
        };
        let plan = Plan::new(session, &settings);
        let mut slots: Vec<MasterSlot> = plan
            .built_bias_indexes()
            .into_iter()
            .map(|index| {
                MasterSlot::new(
                    MasterKind::Bias,
                    None,
                    plan.sets.bias_sets[index].session().as_deref(),
                )
            })
            .collect();
        slots.extend(plan.built_dark_indexes().into_iter().map(|index| {
            let set = &plan.sets.darks[index];
            MasterSlot::new(
                MasterKind::Dark,
                set.label.as_deref(),
                set.session().as_deref(),
            )
        }));
        slots.extend(plan.built_flat_indexes().into_iter().map(|index| {
            let set = &plan.sets.flats[index];
            MasterSlot::new(
                MasterKind::Flat,
                set.label.as_deref(),
                set.session().as_deref(),
            )
        }));
        slots
    }

    /// Whether a run of `session` (the project's `stacked_session`) can align onto `url`: it is one of the lights the plan hands to
    /// a filter's stack. A light that is excluded, in an excluded session (neither is in `stacked_session`) or of another size
    /// than the first light is not, and the run would pick the reference automatically instead.
    pub fn can_be_reference(url: &Path, session: &StackingSession) -> bool {
        Plan::new(session, &StackingSettings::default())
            .light_sets
            .iter()
            .any(|set| set.frames().iter().any(|frame| frame.url == url))
    }

    /// What the plan of a run (without finished masters) calibrates each light group with. The calibration matrix is compared with
    /// this in tests, so the window shows what the pipeline takes.
    pub fn planned_calibrations(session: &StackingSession) -> Vec<PlannedCalibration> {
        let plan = Plan::new(session, &StackingSettings::default());
        let frames =
            |source: &Option<Source>, sets: &[crate::calibration_sets::FrameSet]| match source {
                Some(Source::Set(index)) => Some(
                    sets[*index]
                        .frames
                        .iter()
                        .map(|frame| frame.url.clone())
                        .collect::<Vec<_>>(),
                ),
                _ => None,
            };
        plan.groups
            .iter()
            .map(|group| PlannedCalibration {
                session: group.session.clone(),
                filter: group.filter.clone(),
                exposure_label: group.exposure_label.clone(),
                bias_slot: group.bias_slot.clone(),
                dark_slot: group.dark_slot.clone(),
                flat_slot: group.flat_slot.clone(),
                bias: frames(&group.bias, &plan.sets.bias_sets),
                dark: frames(&group.dark, &plan.sets.darks),
                flat: frames(&group.flat, &plan.sets.flats),
            })
            .collect()
    }

    // MARK: - Disk space

    /// The files a run of this session writes into its working directory, step by step in run order (the same steps and folders
    /// `steps` lists and `run` makes), with the bytes each leaves there, from the sizes in the frames' headers alone: every frame is
    /// `width x height x channels x 4` bytes, mono until the debayer makes it three channels. Empty when the run has nothing to do.
    /// Skipped frames are not subtracted, so the estimate errs on the large side.
    pub fn space_plan(session: &StackingSession, settings: &StackingSettings) -> SpacePlan {
        let plan = Plan::new(session, settings);
        if plan.groups.is_empty() && !plan.builds_any_master() {
            return SpacePlan::default();
        }
        let bytes = |frames: &[SessionFrame], channels: Option<usize>| -> i64 {
            frames
                .iter()
                .map(|frame| {
                    (frame.info.width as i64)
                        * (frame.info.height as i64)
                        * (channels.unwrap_or(frame.info.channel_count) as i64)
                        * 4
                })
                .sum()
        };
        // The master a set makes: one frame of its size.
        let master_bytes = |set: &FrameSet| bytes(&set.frames[..set.frames.len().min(1)], None);

        let mut steps: Vec<SpaceStep> = Vec::new();
        let mut master_copies: i64 = 0;
        let mut after: Vec<String> = Vec::new();
        if plan.converts_raw() {
            let raw: Vec<SessionFrame> = plan
                .used_frames()
                .into_iter()
                .filter(|frame| !StackingSession::is_fits(&frame.url))
                .collect();
            let step = RawConversionStep::default();
            steps.push(SpaceStep {
                id: step.id(),
                name: step.name(),
                frame_count: Some(raw.len()),
                output_bytes: bytes(&raw, None),
                ..SpaceStep::default()
            });
            after = vec![step.id()];
        }

        for index in plan.built_bias_indexes() {
            let set = &plan.sets.bias_sets[index];
            let step = plan.bias_step(index);
            steps.push(SpaceStep {
                id: step.id(),
                name: step.name(),
                frame_count: Some(set.frames.len()),
                output_bytes: master_bytes(set),
                depends_on: after.clone(),
                ..SpaceStep::default()
            });
            master_copies += master_bytes(set);
        }
        // A dark or flat built with a bias holds a bias-subtracted copy of each frame while it runs; a flat always holds the
        // normalized copies (`MasterFrameStep::subtracting_bias`).
        let bias_step_id = |set: &FrameSet| -> (Option<String>, bool) {
            let Some(index) = plan.sets.bias_set_for_sessions(&set.sessions) else {
                return (
                    None,
                    plan.premade
                        .files
                        .contains_key(&MasterSlot::new(MasterKind::Bias, None, None)),
                );
            };
            (
                plan.built_bias_indexes()
                    .contains(&index)
                    .then(|| plan.bias_step(index).id()),
                true,
            )
        };
        for index in plan.built_dark_indexes() {
            let set = &plan.sets.darks[index];
            let step = plan.dark_step(index, None);
            let (bias_id, bias_exists) = bias_step_id(set);
            steps.push(SpaceStep {
                id: step.id(),
                name: step.name(),
                frame_count: Some(set.frames.len()),
                output_bytes: master_bytes(set),
                transient_bytes: if bias_exists {
                    bytes(&set.frames, None)
                } else {
                    0
                },
                depends_on: after.iter().cloned().chain(bias_id).collect(),
                ..SpaceStep::default()
            });
            master_copies += master_bytes(set);
        }
        for index in plan.built_flat_indexes() {
            let set = &plan.sets.flats[index];
            let step = plan.flat_step(index, None);
            let (bias_id, _) = bias_step_id(set);
            steps.push(SpaceStep {
                id: step.id(),
                name: step.name(),
                frame_count: Some(set.frames.len()),
                output_bytes: master_bytes(set),
                transient_bytes: bytes(&set.frames, None),
                depends_on: after.iter().cloned().chain(bias_id).collect(),
                ..SpaceStep::default()
            });
            master_copies += master_bytes(set);
        }
        let saved_masters = if settings.project_masters.is_none() {
            0
        } else {
            master_copies
        };
        if plan.groups.is_empty() {
            return SpacePlan {
                steps,
                final_bytes: saved_masters,
            };
        }

        let channels = plan.debayers.then_some(3);
        // The steps whose files the lights of each filter are in when they reach the alignment.
        let mut calibrations: BTreeMap<usize, Vec<String>> = BTreeMap::new();
        // What the calibration leaves for each unit: the frames the next step deletes as it goes, when Save Disk Space is on.
        let mut calibrated_bytes: BTreeMap<usize, i64> = BTreeMap::new();
        for group in &plan.groups {
            if !plan.calibrates(group, settings) {
                continue;
            }
            let step = plan.calibration_step(group);
            let mut masters: Vec<String> = Vec::new();
            if let Some(Source::Set(index)) = &group.bias
                && plan.built_bias_indexes().contains(index)
            {
                masters.push(plan.bias_step(*index).id());
            }
            if let Some(Source::Set(index)) = &group.dark
                && plan.built_dark_indexes().contains(index)
            {
                masters.push(plan.dark_step(*index, None).id());
            }
            if let Some(Source::Set(index)) = &group.flat
                && plan.built_flat_indexes().contains(index)
            {
                masters.push(plan.flat_step(*index, None).id());
            }
            steps.push(SpaceStep {
                id: step.id(),
                name: step.name(),
                frame_count: Some(group.frames.len()),
                output_bytes: bytes(&group.frames, None),
                depends_on: after.iter().cloned().chain(masters).collect(),
                ..SpaceStep::default()
            });
            let unit_index = plan.unit_position(group);
            calibrations.entry(unit_index).or_default().push(step.id());
            *calibrated_bytes.entry(unit_index).or_default() += bytes(&group.frames, None);
        }
        // One entry per unit: per filter, and in a mosaic per tile of a filter.
        let run_units = plan.units();
        let units: Vec<usize> = (0..run_units.len()).collect();
        let mut feeders = calibrations.clone();
        if plan.debayers {
            for &index in &units {
                let step = plan.debayer_step_of(&run_units[index]);
                steps.push(SpaceStep {
                    id: step.id(),
                    name: step.name(),
                    frame_count: None,
                    output_bytes: bytes(&plan.lights_of_unit(&run_units[index]), Some(3)),
                    consumed_bytes: if settings.saves_disk_space {
                        calibrated_bytes.get(&index).copied().unwrap_or(0)
                    } else {
                        0
                    },
                    depends_on: after
                        .iter()
                        .cloned()
                        .chain(calibrations.get(&index).cloned().unwrap_or_default())
                        .collect(),
                    ..SpaceStep::default()
                });
                feeders.insert(index, vec![step.id()]);
            }
        }
        // Several filters are aligned onto one reference, which any of them may supply; in a mosaic the filters of one tile share theirs.
        let every_feeder: Vec<String> = feeders.values().flatten().cloned().collect();
        let mut aligned: BTreeMap<usize, String> = BTreeMap::new();
        for &index in &units {
            let step = plan.alignment_step_of(&run_units[index]);
            let sources = if plan.mosaic.is_some() {
                units
                    .iter()
                    .filter(|&&other| run_units[other].tile == run_units[index].tile)
                    .flat_map(|other| feeders.get(other).cloned().unwrap_or_default())
                    .collect()
            } else if plan.light_sets.len() > 1 {
                every_feeder.clone()
            } else {
                feeders.get(&index).cloned().unwrap_or_default()
            };
            // The frames the alignment reads: the debayered ones, or the calibrated ones without a debayer.
            let read = if plan.debayers {
                bytes(&plan.lights_of_unit(&run_units[index]), Some(3))
            } else {
                calibrated_bytes.get(&index).copied().unwrap_or(0)
            };
            steps.push(SpaceStep {
                id: step.id(),
                name: step.name(),
                frame_count: None,
                output_bytes: bytes(&plan.lights_of_unit(&run_units[index]), channels),
                consumed_bytes: if settings.saves_disk_space { read } else { 0 },
                depends_on: after.iter().cloned().chain(sources).collect(),
                ..SpaceStep::default()
            });
            aligned.insert(index, step.id());
        }
        // The step each unit ends with before its integration.
        let mut last_step: BTreeMap<usize, String> = aligned.clone();
        for &index in &units {
            if !plan.removes_trails_of(&run_units[index], settings) {
                continue;
            }
            let step = plan.trail_removal_step_of(&run_units[index]);
            let frames = bytes(&plan.lights_of_unit(&run_units[index]), channels);
            last_step.insert(index, step.id());
            steps.push(SpaceStep {
                id: step.id(),
                name: step.name(),
                frame_count: None,
                output_bytes: frames,
                consumed_bytes: if settings.saves_disk_space { frames } else { 0 },
                depends_on: aligned.get(&index).cloned().into_iter().collect(),
                ..SpaceStep::default()
            });
        }
        if plan.mosaic.is_some() {
            steps.extend(Self::mosaic_space_steps(
                &plan, settings, channels, &last_step,
            ));
            return SpacePlan {
                steps,
                final_bytes: Self::mosaic_result_bytes(&plan) + saved_masters,
            };
        }
        // One stacked image per filter, saved to the project's results.
        let result_bytes: i64 = units
            .iter()
            .map(|&index| {
                let lights = plan.lights_of(index);
                bytes(&lights[..lights.len().min(1)], channels)
            })
            .sum();
        let mut final_bytes = result_bytes + saved_masters;
        // The variants (SIDEREA-159): the masters and steps of their own, under the tags of their ids, and their results.
        Self::add_variant_space(
            &plan,
            session,
            settings,
            &after,
            channels,
            &mut steps,
            &mut final_bytes,
        );
        SpacePlan { steps, final_bytes }
    }

    // MARK: - The run

    /// Runs the whole chain in a private working directory (removed afterwards, also on error and cancellation; the project's
    /// cache when the settings name one) and returns one integrated image per filter of the lights (a single one if they have one
    /// filter or none). Frames that cannot be used are reported as `Skipped`, masters as `Message`. Cancelling `cancellation` stops
    /// the run within one frame and returns `StackingError::Cancelled`.
    pub fn run(
        session: &StackingSession,
        settings: &StackingSettings,
        formats: Arc<ImageFormatRegistry>,
        cancellation: &CancellationFlag,
        report: EventSink,
    ) -> Result<Vec<StackedResult>, StackingError> {
        let plan = Plan::new(session, settings);
        if plan.mosaic.is_some() && !settings.variants.is_empty() {
            return Err(StackingError::VariantsInMosaic);
        }
        if plan.groups.is_empty() {
            return Err(StackingError::NoFrames);
        }
        let variant_plans: Vec<(&StackVariantRun, Plan)> = settings
            .variants
            .iter()
            .map(|run| (run, Plan::for_variant(session, settings, run, &plan)))
            .collect();
        let passes: Vec<VariantPass> = variant_plans
            .iter()
            .filter(|(_, variant_plan)| variant_plan.variant_runs_anything())
            .map(|(run, variant_plan)| VariantPass {
                run: (*run).clone(),
                plan: variant_plan.clone(),
            })
            .collect();
        // A cell of a variant that found nothing is said once, up front, also for a variant that changes nothing and so makes no
        // stack.
        for (run, variant_plan) in &variant_plans {
            for unmet in variant_plan.unmet_choices() {
                report(StackingEvent::Message(tr_log(
                    "%1$@: nothing found for %2$@, the project's calibration is used there",
                    &[
                        &run.variant.name,
                        &unmet.master_slot().title_with_session(None),
                    ],
                )));
            }
        }
        let assessments = Self::analyze(&plan, settings, cancellation, &report)?;
        // A mosaic reads the stores of the run's analysis through the plan: the settings of this run carry it, the plan is made again.
        let with_analysis = Self::with_stored_analysis(&plan, settings, assessments.clone());
        let analyzed_plan;
        let (settings, plan) = match &with_analysis {
            Some(analyzed) => {
                analyzed_plan = Plan::new(session, analyzed);
                (analyzed, &analyzed_plan)
            }
            None => (settings, &plan),
        };
        if let Some(mosaic) = &plan.mosaic {
            Self::check_mosaic(plan, mosaic, settings)?;
        }
        // The frame all stacks of the run were aligned onto, as the user added it: the run's own `ReferenceChosen` events name it
        // (also when an earlier run's alignment came from the cache).
        let chosen_reference: Arc<Mutex<Option<PathBuf>>> = Arc::default();
        let project_reference_cell: Arc<Mutex<Option<PathBuf>>> = Arc::default();
        let watching: EventSink = {
            let (chosen, report) = (Arc::clone(&chosen_reference), Arc::clone(&report));
            Arc::new(move |event| {
                if let StackingEvent::ReferenceChosen { frame, .. } = &event
                    && let Ok(mut chosen) = chosen.lock()
                {
                    *chosen = Some(frame.clone());
                }
                report(event);
            })
        };
        let conversions = Self::variant_raw_conversions(plan, &passes);
        let attempt = |report: EventSink| {
            Self::perform(
                plan,
                settings,
                Arc::clone(&formats),
                cancellation,
                report,
                &conversions,
                |masters, context, files| {
                    let project = Self::stack(
                        plan,
                        settings,
                        masters,
                        context,
                        files,
                        &assessments,
                        None,
                        None,
                    )?;
                    let project_reference = chosen_reference
                        .lock()
                        .ok()
                        .and_then(|chosen| chosen.clone());
                    if let Ok(mut cell) = project_reference_cell.lock() {
                        cell.clone_from(&project_reference);
                    }
                    let mut results = project.results;
                    for pass in &passes {
                        results.extend(Self::stack_variant(
                            pass,
                            settings,
                            context,
                            files,
                            &project.reference,
                            &project.before_alignment,
                            &project_reference,
                        )?);
                    }
                    Ok(results)
                },
            )
        };
        let results = match attempt(Arc::clone(&watching)) {
            Err(StackingError::IntermediatesRemoved) => {
                // A step has to run again whose files were deleted to save disk space: the saved steps are of no use then, so the
                // run starts over from the frames of the user, which no step ever deletes.
                watching(StackingEvent::Message(tr_log(
                    "A step result deleted to save disk space is needed again, so the saved steps are removed and the stack starts over",
                    &[],
                )));
                if let Some(directory) = &settings.cache_directory {
                    Self::remove_saved_steps(directory);
                }
                attempt(watching)
            }
            other => other,
        }?;
        // A mosaic's world is its canvas' and was set when it was composed.
        if plan.mosaic.is_some() {
            return Ok(results);
        }
        let reference = if passes.is_empty() {
            chosen_reference
                .lock()
                .ok()
                .and_then(|chosen| chosen.clone())
        } else {
            project_reference_cell
                .lock()
                .ok()
                .and_then(|chosen| chosen.clone())
        };
        Ok(Self::with_world_coordinates(
            results,
            reference.as_ref(),
            settings,
        ))
    }

    /// Deletes the folder of every saved step (the ones with a `cache.json`) in `directory`, and nothing else.
    pub fn remove_saved_steps(directory: &Path) {
        let Ok(entries) = std::fs::read_dir(directory) else {
            return;
        };
        for entry in entries.flatten() {
            let folder = entry.path();
            if folder
                .join(crate::step_cache::StepRecord::FILE_NAME)
                .exists()
            {
                let _ = std::fs::remove_dir_all(&folder);
            }
        }
    }

    /// Builds the masters of a project without lights and keeps them as the settings ask (save folder, library); library masters
    /// assigned to the project are ignored. Fails with `NoFrames` when the session has lights or nothing to build. The masters are
    /// gone with the working directory unless they were saved or added to the library.
    pub fn build_masters(
        session: &StackingSession,
        settings: &StackingSettings,
        formats: Arc<ImageFormatRegistry>,
        cancellation: &CancellationFlag,
        report: EventSink,
    ) -> Result<Vec<BuiltMaster>, StackingError> {
        let plan = Plan::new(session, settings);
        if !plan.groups.is_empty() || !plan.builds_any_master() {
            return Err(StackingError::NoFrames);
        }
        Self::perform(
            &plan,
            settings,
            formats,
            cancellation,
            report,
            &[],
            |masters, _, _| {
                Ok(masters
                    .built
                    .iter()
                    .map(|built| {
                        let label = |key: &str| plan.session_map.label_of_key(key);
                        let session_label = built.slot.session.as_deref().and_then(label);
                        BuiltMaster {
                            kind: built.slot.kind,
                            title: MasterNaming::library_name(
                                &built.url,
                                None,
                                plan.title_of(&built.slot).as_deref(),
                            )
                            .unwrap_or_else(|| {
                                built
                                    .slot
                                    .title_with_session(plan.title_of(&built.slot).as_deref())
                            }),
                            log_title: Some(
                                MasterNaming::library_name(
                                    &built.url,
                                    None,
                                    session_label.as_deref(),
                                )
                                .unwrap_or_else(|| {
                                    built.slot.title_with_session(session_label.as_deref())
                                }),
                            ),
                            frame_count: built.frame_count,
                            saved_to: masters.saved_to.get(&built.url).cloned(),
                            added_to_library: masters.added_to_library.contains(&built.url),
                        }
                    })
                    .collect())
            },
        )
    }

    /// The part a stack and a masters-only run share, in a private working directory: camera RAW to FITS, then the masters (built,
    /// or finished ones as they are), saved and added to the library as the settings ask. `body` runs in the same working directory.
    fn perform<T>(
        plan: &Plan,
        settings: &StackingSettings,
        formats: Arc<ImageFormatRegistry>,
        cancellation: &CancellationFlag,
        report: EventSink,
        also_converting: &[VariantRawConversion],
        body: impl FnOnce(&Masters, &StackingContext, &Arc<RunFiles>) -> Result<T, StackingError>,
    ) -> Result<T, StackingError> {
        let context = StackingContext::new(PathBuf::new(), formats)
            .with_consumes_inputs(settings.saves_disk_space)
            .with_cancellation(cancellation.clone())
            .with_sink(report);
        StackingRun::perform(
            &std::env::temp_dir(),
            settings.cache_directory.as_deref(),
            context,
            |base| {
                let files = Arc::new(RunFiles::new());
                let context = base.reporting_originals(Arc::clone(&files));
                for (frame, reason) in &plan.skipped {
                    context.report(StackingEvent::Skipped {
                        frame: frame.clone(),
                        reason: reason.clone(),
                    });
                }
                // Camera RAW becomes FITS before anything else; a frame that cannot be read is reported and left out.
                let mut seen = BTreeSet::new();
                let raw: Vec<PathBuf> = plan
                    .used_frames()
                    .into_iter()
                    .map(|frame| frame.url)
                    .filter(|url| !StackingSession::is_fits(url) && seen.insert(url.clone()))
                    .collect();
                if !raw.is_empty() {
                    let output = context.cached_files(&RawConversionStep::default(), &raw)?;
                    files.register_conversion(&output, &trace(&raw, &output));
                }
                // The camera RAW frames only a variant reads, each variant converting its own in a step of its own.
                for conversion in also_converting {
                    let urls: Vec<PathBuf> = conversion
                        .frames
                        .iter()
                        .map(|frame| frame.url.clone())
                        .collect();
                    let output = context.cached_files(&conversion.step, &urls)?;
                    files.register_conversion(&output, &trace(&urls, &output));
                }
                context.cancellation.check()?;
                let masters = prepare_masters(plan, settings, &context, &files)?;
                body(&masters, &context, &files)
            },
        )
    }

    /// The stacking inside a working directory whose masters are ready: calibrate, debayer, align, remove trails, integrate.
    #[allow(clippy::too_many_arguments)]
    fn stack(
        plan: &Plan,
        settings: &StackingSettings,
        masters: &Masters,
        context: &StackingContext,
        files: &RunFiles,
        assessments: &BTreeMap<PathBuf, FrameAssessment>,
        forced_reference: Option<PathBuf>,
        reference_outside: Option<PathBuf>,
    ) -> Result<Stacked, StackingError> {
        // `origins` follows the files through the steps, because a step may drop frames and the reference frame has to be found
        // again under its new name. One entry per filter, in the order of `light_sets`.
        // One entry per unit: per filter, and in a mosaic per tile of a filter (a plain stack has one unit per light set).
        let units = plan.units();
        let mut sets = vec![UnitFiles::default(); units.len()];

        // Lights, calibrated per filter and exposure time with the masters that fit them.
        for group in plan.active_groups() {
            let mut origins: Vec<PathBuf> = group
                .frames
                .iter()
                .map(|frame| frame.url.clone())
                .filter(|url| files.resolved(url).is_some())
                .collect();
            let mut frames: Vec<PathBuf> = origins
                .iter()
                .filter_map(|url| files.resolved(url))
                .collect();
            if frames.is_empty() {
                continue;
            }
            context.cancellation.check()?;
            if plan.calibrates(group, settings) {
                let mut step = plan.calibration_step(group);
                step.master_bias = masters.file_for(group.bias.as_ref(), &masters.biases);
                step.master_dark = masters.file_for(group.dark.as_ref(), &masters.darks);
                step.master_flat = masters.file_for(group.flat.as_ref(), &masters.flats);
                step.corrects_cosmetics = settings.corrects_cosmetics;
                // The calibration the variant shares with the project is the project's saved step: it is not announced again.
                let output = if plan.variant.is_some() && step.variant.is_none() {
                    context.silent().cached_files(&step, &frames)?
                } else {
                    context.cached_files(&step, &frames)?
                };
                origins = trace(&origins, &output);
                files.register(&output, &origins);
                frames = output;
            }
            let unit = &mut sets[plan.unit_position(group)];
            unit.origins.extend(origins);
            unit.frames.extend(frames);
        }
        let active: Vec<usize> = (0..sets.len())
            .filter(|&index| !sets[index].frames.is_empty())
            .collect();
        if active.is_empty() {
            return Err(StackingError::NoFrames);
        }

        if plan.debayers {
            for &index in &active {
                context.cancellation.check()?;
                let mut step = plan.debayer_step_of(&units[index]);
                step.pattern_override = settings.bayer_override;
                let output = context.cached_files(&step, &sets[index].frames)?;
                sets[index].origins = trace(&sets[index].origins, &output);
                files.register(&output, &sets[index].origins);
                sets[index].frames = output;
            }
        }

        if let Some(mosaic) = &plan.mosaic {
            return Ok(Stacked {
                results: Self::mosaic_tail(plan, mosaic, settings, context, files, &mut sets)?,
                reference: None,
                before_alignment: BTreeMap::new(),
            });
        }

        // One reference for every filter: the user's choice, else the best-scored light of the analysis, else the sharpest frame of
        // the biggest set. A single set without an analysis picks its own while it aligns.
        let mut reference: Option<PathBuf> = forced_reference;
        if reference.is_none()
            && let Some(chosen) = &settings.reference
        {
            for &index in &active {
                if let Some(position) = sets[index]
                    .origins
                    .iter()
                    .position(|origin| origin == chosen)
                {
                    reference = Some(sets[index].frames[position].clone());
                }
            }
            // A variant that leaves out the session of the project's reference aligns onto the project's file of it.
            if reference.is_none() {
                reference = reference_outside;
            }
            if reference.is_none() {
                context.report(StackingEvent::Message(tr_log(
                    "The chosen reference frame was skipped, a reference is picked automatically",
                    &[],
                )));
            }
        }
        // The best-scored light of the biggest filter, found under its calibrated, debayered file.
        if reference.is_none()
            && Self::analyzes(settings)
            && let Some(&first) = active.first()
        {
            let kept = settings
                .analysis
                .as_ref()
                .map(|analysis| analysis.kept.clone())
                .unwrap_or_default();
            reference =
                Self::analysis_reference(&sets[first].origins, plan, first, assessments, &kept)
                    .and_then(|best| {
                        let position = sets[first]
                            .origins
                            .iter()
                            .position(|origin| *origin == best)?;
                        Some(sets[first].frames[position].clone())
                    });
            // Treated like the manual reference that was skipped: the run goes on with the old automatic choice below, which `steps`
            // did not announce (a single set picks its own while it aligns), so the run's progress has no row for it.
            if reference.is_none() {
                context.report(StackingEvent::Message(tr_log(
                    "No light could be assessed, the reference is picked by its stars",
                    &[],
                )));
            }
        }
        if reference.is_none()
            && active.len() > 1
            && let Some(&first) = active.first()
        {
            context.report(StackingEvent::StepStarted {
                step: REFERENCE_STEP_NAME.to_string(),
                frame_count: sets[first].frames.len(),
            });
            reference = Some(
                crate::alignment::AlignmentStep::default().automatic_reference(
                    &sets[first].frames,
                    context,
                    &reference_step(),
                )?,
            );
            context.report(StackingEvent::StepFinished {
                step: REFERENCE_STEP_NAME.to_string(),
                reused: false,
            });
        }

        let mut before_alignment = BTreeMap::new();
        if plan.variant.is_none() {
            for &index in &active {
                for (origin, file) in sets[index].origins.iter().zip(&sets[index].frames) {
                    before_alignment.insert(origin.clone(), file.clone());
                }
            }
        }
        for &index in &active {
            context.cancellation.check()?;
            let mut step = plan.alignment_step(index);
            step.reference = reference.clone();
            let aligned = context.cached_files(&step, &sets[index].frames)?;
            files.register(&aligned, &trace(&sets[index].origins, &aligned));
            sets[index].frames = aligned;
        }
        // A filter none of whose frames could be aligned onto the shared reference (no stars in common) is left out with a
        // message; the others are still stacked. Only a run with nothing left fails.
        let integrable: Vec<usize> = active
            .iter()
            .copied()
            .filter(|&index| !sets[index].frames.is_empty())
            .collect();
        for &index in active.iter().filter(|index| !integrable.contains(index)) {
            context.report(StackingEvent::Message(tr_log("No frame of %@ could be aligned onto the reference, so it is left out of the result", &[&Self::set_name(plan, index)])));
        }
        if integrable.is_empty() {
            return Err(StackingError::NoFrames);
        }
        // Trails first, in every filter whose number of lights asks for it; the others leave them to the sigma clipping.
        for &index in &integrable {
            if !plan.removes_trails(index, settings) {
                continue;
            }
            context.cancellation.check()?;
            let output =
                context.cached_files(&plan.trail_removal_step(index), &sets[index].frames)?;
            sets[index].origins = trace(&sets[index].origins, &output);
            files.register(&output, &sets[index].origins);
            sets[index].frames = output;
            // Like a filter that cannot be aligned: the others are still stacked, but this one is not left out unnoticed.
            if sets[index].frames.is_empty() {
                context.report(StackingEvent::Message(tr_log("No frame of %@ could be read for the trail removal, so it is left out of the result", &[&Self::set_name(plan, index)])));
            }
        }
        if !integrable
            .iter()
            .any(|&index| !sets[index].frames.is_empty())
        {
            return Err(StackingError::NoFrames);
        }
        let mut results = Vec::new();
        for &index in &integrable {
            if sets[index].frames.is_empty() {
                continue;
            }
            context.cancellation.check()?;
            let set = &plan.light_sets[index];
            let integration = plan.integration_step(index, settings);
            let name = integration.log_name();
            context.report(StackingEvent::StepStarted {
                step: name.clone(),
                frame_count: sets[index].frames.len(),
            });
            let result = integration.run(&sets[index].frames, context)?;
            context.report(StackingEvent::StepFinished {
                step: name,
                reused: false,
            });
            results.push(StackedResult {
                filter: plan
                    .multiple_filters()
                    .then(|| set.filter.clone())
                    .flatten(),
                integration: result,
                basis: Some(plan.basis_of_set(index)),
                variant: None,
                pass_events: None,
                world: None,
                mosaic: None,
            });
        }
        Ok(Stacked {
            results,
            reference,
            before_alignment,
        })
    }

    /// The stack of one variant, in the working directory of the run: its own masters (never saved to the project or the library)
    /// and the steps of the units it changes. Every variant aligns onto the frame the project did, so the results lie pixel for pixel
    /// on each other. A variant that fails (not the project) is reported as a message and left out; a cancel, a full disk and
    /// intermediates that are gone end the run.
    fn stack_variant(
        pass: &VariantPass,
        settings: &StackingSettings,
        context: &StackingContext,
        files: &Arc<RunFiles>,
        project_reference: &Option<PathBuf>,
        before_alignment: &BTreeMap<PathBuf, PathBuf>,
        chosen_reference: &Option<PathBuf>,
    ) -> Result<Vec<StackedResult>, StackingError> {
        // Where the project picked its reference itself, the user's file of it is what a variant is given; a variant that has not got
        // that frame (it leaves its session out) is aligned onto the project's own file of it.
        let mut variant_settings = settings.clone();
        variant_settings.reference = if project_reference.is_none() {
            chosen_reference.clone()
        } else {
            None
        };
        variant_settings.project_masters = None;
        variant_settings.add_built_masters_to = None;
        // A run holds every stack until it is over; a rejection map per variant would double that (`StackedResult` documents it).
        variant_settings.makes_rejection_map = false;
        let events = Arc::new(StackRunEvents::new());
        let pass_context = context.for_variant_pass(Arc::clone(&events), Arc::clone(files));
        let outside = if project_reference.is_none() {
            chosen_reference
                .as_ref()
                .and_then(|reference| before_alignment.get(reference).cloned())
        } else {
            None
        };
        let outcome = prepare_masters(&pass.plan, &variant_settings, &pass_context, files)
            .and_then(|masters| {
                Self::stack(
                    &pass.plan,
                    &variant_settings,
                    &masters,
                    &pass_context,
                    files,
                    &BTreeMap::new(),
                    project_reference.clone(),
                    outside,
                )
            });
        match outcome {
            Ok(stacked) => Ok(stacked
                .results
                .into_iter()
                .map(|result| result.with_variant(pass.info(), Arc::clone(&events)))
                .collect()),
            Err(error) if error.is_fatal_for_run() => Err(error),
            Err(error) => {
                // The project's stacks are made; one variant that cannot be is left out, the others still run.
                context.report(StackingEvent::Message(tr_log(
                    "%1$@ could not be stacked and is left out: %2$@",
                    &[&pass.run.variant.name, &error.english_description()],
                )));
                Ok(Vec::new())
            }
        }
    }

    fn set_name(plan: &Plan, index: usize) -> String {
        plan.set_label(index)
            .unwrap_or_else(|| StackingSession::NO_FILTER_NAME.to_string())
    }
}

/// What the plan of a run calibrates each light group with, for the comparison with the calibration matrix.
#[derive(Debug, Clone, PartialEq)]
pub struct PlannedCalibration {
    pub session: Option<String>,
    pub filter: Option<String>,
    pub exposure_label: Option<String>,
    pub bias_slot: MasterSlot,
    pub dark_slot: MasterSlot,
    pub flat_slot: MasterSlot,
    pub bias: Option<Vec<PathBuf>>,
    pub dark: Option<Vec<PathBuf>>,
    pub flat: Option<Vec<PathBuf>>,
}

/// How many frames the groups of a session have in all, for "the run begins on this many frames" (Swift: `FrameGroup.stackable`).
pub fn stackable_frame_count(session: &StackingSession) -> usize {
    FrameGroup::STACKABLE
        .iter()
        .map(|&group| session.frames_of(group).len())
        .sum()
}

impl crate::stacking_log::Outcome {
    /// The results of a stack, one per filter: how many frames went in and the size of the image.
    pub fn stacked(results: &[StackedResult]) -> crate::stacking_log::Outcome {
        crate::stacking_log::Outcome::Finished(
            results
                .iter()
                .map(|result| {
                    let image = result.image();
                    let channels = if image.channel_count() == 1 {
                        "Mono"
                    } else {
                        "RGB"
                    };
                    let filter = result
                        .filter
                        .as_ref()
                        .map_or_else(String::new, |filter| format!(", filter {filter}"));
                    let variant = result
                        .variant
                        .as_ref()
                        .map_or_else(String::new, |variant| format!(", variant {}", variant.name));
                    format!(
                        "Stack of {} frames, {}×{}, {channels}{filter}{variant}",
                        result.frame_count(),
                        image.width(),
                        image.height()
                    )
                })
                .collect(),
        )
    }

    /// The masters of a run without lights, each with where it went.
    pub fn masters_built(masters: &[BuiltMaster]) -> crate::stacking_log::Outcome {
        crate::stacking_log::Outcome::Finished(
            masters
                .iter()
                .map(|master| {
                    let mut line = format!(
                        "{}: {} frames",
                        master.log_title.as_ref().unwrap_or(&master.title),
                        master.frame_count
                    );
                    if let Some(saved) = &master.saved_to {
                        line.push_str(&format!(
                            ", saved to {}",
                            saved
                                .file_name()
                                .map(|name| name.to_string_lossy().into_owned())
                                .unwrap_or_default()
                        ));
                    }
                    if master.added_to_library {
                        line.push_str(", added to the library");
                    }
                    line
                })
                .collect(),
        )
    }
}
