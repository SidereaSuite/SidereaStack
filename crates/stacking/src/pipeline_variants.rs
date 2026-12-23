//! Swift: the stack-variant functions of `StackingPipeline` (SIDEREA-159): which variants a run stacks (`variant_passes`), what they
//! do to the lights from the headers alone (`variant_effects`), the camera RAW frames only a variant reads, the bases of their
//! stacks and the space their steps need. The run itself is `StackingPipeline::run`, which calls these.

use crate::l10n::tr_log;
use crate::pipeline_plan::{Plan, Source};
use crate::raw_conversion_step::RawConversionStep;
use crate::stack_basis::StackBasis;
use crate::stack_variant::{StackVariantInfo, StackVariantRun, VariantSlot};
use crate::stacking_pipeline::StackingPipeline;
use crate::stacking_session::{SessionFrame, StackingSession};
use crate::stacking_settings::StackingSettings;
use crate::stacking_space::SpaceStep;
use crate::step::{StackingStep, StepName};
use std::collections::BTreeSet;

/// One stack variant a run stacks besides the project's own assignment: its plan, where only the units whose calibration differs
/// run.
#[derive(Debug, Clone)]
pub struct VariantPass {
    pub run: StackVariantRun,
    pub plan: Plan,
}

impl VariantPass {
    pub fn info(&self) -> StackVariantInfo {
        self.run.variant.info()
    }
}

/// What a stack variant does to the lights of a run, from the headers alone (`StackingPipeline::variant_effects`).
#[derive(Debug, Clone, PartialEq)]
pub struct VariantEffect {
    pub variant: StackVariantInfo,
    /// The variant calibrates some lights otherwise than the project: a run stacks it. Without this it adds no steps and no result.
    pub changes: bool,
    /// The filters (`None` for lights without one) the variant makes a result for, in the order of the project's results.
    pub filters: Vec<Option<String>>,
    /// The cells whose choice found nothing to apply (a master that is gone, frames the session does not have); the project's
    /// calibration stands there.
    pub unmet: Vec<VariantSlot>,
    /// The filters of the project (`None` for lights without one) that the variant has no lights for, so it makes no result there
    /// (SIDEREA-225).
    pub without_lights: Vec<Option<String>>,
}

/// A camera RAW conversion of the frames only one variant reads.
#[derive(Debug, Clone)]
pub struct VariantRawConversion {
    pub step: RawConversionStep,
    pub frames: Vec<SessionFrame>,
}

impl StackingPipeline {
    /// The passes of the variants in `settings` that change something for these lights: a variant whose cells all equal the
    /// project's (or find nothing to apply) adds no steps and no result. Empty in a mosaic run and without lights.
    pub fn variant_passes(
        plan: &Plan,
        session: &StackingSession,
        settings: &StackingSettings,
    ) -> Vec<VariantPass> {
        if plan.mosaic.is_some() || plan.groups.is_empty() {
            return Vec::new();
        }
        settings
            .variants
            .iter()
            .filter_map(|run| {
                let variant_plan = Plan::for_variant(session, settings, run, plan);
                variant_plan.variant_runs_anything().then(|| VariantPass {
                    run: run.clone(),
                    plan: variant_plan,
                })
            })
            .collect()
    }

    /// The camera RAW frames only a variant reads, converted in a step of its own under its tag, so which variants are switched on
    /// never changes the project's conversion (its frames, so its saved result). A frame two variants read is converted with the
    /// first.
    pub fn variant_raw_conversions(
        plan: &Plan,
        passes: &[VariantPass],
    ) -> Vec<VariantRawConversion> {
        let mut seen: BTreeSet<_> = plan
            .used_frames()
            .into_iter()
            .map(|frame| frame.url)
            .collect();
        let mut conversions = Vec::new();
        for pass in passes {
            let Some(variant) = pass.plan.step_variant() else {
                continue;
            };
            let own: Vec<SessionFrame> = pass
                .plan
                .used_frames()
                .into_iter()
                .filter(|frame| {
                    !StackingSession::is_fits(&frame.url) && seen.insert(frame.url.clone())
                })
                .collect();
            if !own.is_empty() {
                conversions.push(VariantRawConversion {
                    step: RawConversionStep {
                        variant: Some(variant.clone()),
                    },
                    frames: own,
                });
            }
        }
        conversions
    }

    /// Which of the variants in `settings` change the calibration of these lights, so a run stacks them (and which a run skips
    /// because they are the project's assignment again), and the cells that found nothing to apply. The app tells the user about
    /// the ones that do not.
    pub fn variant_effects(
        session: &StackingSession,
        settings: &StackingSettings,
    ) -> Vec<VariantEffect> {
        let plan = Plan::new(session, settings);
        if plan.mosaic.is_some() || plan.groups.is_empty() {
            return Vec::new();
        }
        settings
            .variants
            .iter()
            .map(|run| {
                let variant_plan = Plan::for_variant(session, settings, run, &plan);
                let units = variant_plan.active_units().cloned().unwrap_or_default();
                // The filters of the project the variant has no lights for (it chooses sessions that have none of them).
                let without = plan
                    .light_sets
                    .iter()
                    .map(|set| set.filter.clone())
                    .filter(|filter| {
                        !variant_plan.light_sets.iter().any(|set| {
                            StackingSession::same_filter(set.filter.as_deref(), filter.as_deref())
                        })
                    })
                    .collect();
                VariantEffect {
                    variant: run.variant.info(),
                    changes: !units.is_empty(),
                    filters: units
                        .iter()
                        .map(|&index| variant_plan.light_sets[index].filter.clone())
                        .collect(),
                    unmet: variant_plan.unmet_choices().to_vec(),
                    without_lights: without,
                }
            })
            .collect()
    }

    /// What a stack variant puts into its stacks (SIDEREA-159): the lights and the calibration of every light group, for the
    /// filters the variant changes, in the order of the project's results. Empty for a variant that changes nothing here. The
    /// project's own stacks are `stack_bases`.
    pub fn stack_bases_of_variant(
        session: &StackingSession,
        settings: &StackingSettings,
        run: &StackVariantRun,
    ) -> Vec<StackBasis> {
        let plan = Plan::new(session, settings);
        if plan.mosaic.is_some() || plan.groups.is_empty() {
            return Vec::new();
        }
        let variant_plan = Plan::for_variant(session, settings, run, &plan);
        variant_plan
            .active_unit_indexes()
            .into_iter()
            .map(|index| variant_plan.basis_of_set(index))
            .collect()
    }

    // MARK: Steps

    /// The steps of each variant after the project's: the masters it builds that the project does not, then its own calibrations
    /// (those the project shares are listed already), debayers, alignments, trail removals and integrations.
    pub(crate) fn variant_step_names(
        names: &mut Vec<StepName>,
        passes: &[VariantPass],
        settings: &StackingSettings,
    ) {
        for pass in passes {
            let variant = &pass.plan;
            let mut own: Vec<StepName> = Vec::new();
            for index in variant.built_bias_indexes() {
                own.push(StepName::of(&variant.bias_step(index)));
            }
            for index in variant.built_dark_indexes() {
                own.push(StepName::of(&variant.dark_step(index, None)));
            }
            for index in variant.built_flat_indexes() {
                own.push(StepName::of(&variant.flat_step(index, None)));
            }
            for group in variant.active_groups() {
                if variant.calibrates(group, settings) {
                    own.push(StepName::of(&variant.calibration_step(group)));
                }
            }
            let units = variant.active_unit_indexes();
            if variant.debayers {
                for &index in &units {
                    own.push(StepName::of(&variant.debayer_step(index)));
                }
            }
            for &index in &units {
                own.push(StepName::of(&variant.alignment_step(index)));
            }
            for &index in &units {
                if variant.removes_trails(index, settings) {
                    own.push(StepName::of(&variant.trail_removal_step(index)));
                }
            }
            for &index in &units {
                own.push(StepName::of(&variant.integration_step(index, settings)));
            }
            let known: BTreeSet<String> = names.iter().map(|name| name.log.clone()).collect();
            names.extend(own.into_iter().filter(|name| !known.contains(&name.log)));
        }
    }

    // MARK: Disk space

    /// The variants' share of `space_plan`: the masters and steps of their own, under the tags of their ids, and their results.
    pub(crate) fn add_variant_space(
        plan: &Plan,
        session: &StackingSession,
        settings: &StackingSettings,
        after: &[String],
        channels: Option<usize>,
        steps: &mut Vec<SpaceStep>,
        final_bytes: &mut i64,
    ) {
        let passes = Self::variant_passes(plan, session, settings);
        if passes.is_empty() {
            return;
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
        let master_bytes = |set: &crate::calibration_sets::FrameSet| {
            bytes(&set.frames[..set.frames.len().min(1)], None)
        };
        let mut known: BTreeSet<String> = steps.iter().map(|step| step.id.clone()).collect();
        // The camera RAW frames only a variant reads are converted in steps of their own, which the variant's steps wait for.
        let mut variant_after: Vec<String> = after.to_vec();
        for conversion in Self::variant_raw_conversions(plan, &passes) {
            let step = &conversion.step;
            steps.push(SpaceStep {
                id: step.id(),
                name: step.name(),
                frame_count: Some(conversion.frames.len()),
                output_bytes: bytes(&conversion.frames, None),
                ..SpaceStep::default()
            });
            variant_after.push(step.id());
        }
        for pass in &passes {
            let variant = &pass.plan;
            // The bias a master built from `set` is corrected with, and whether there is one.
            let bias_of = |set: &crate::calibration_sets::FrameSet| -> (Option<String>, bool) {
                let Some(index) = variant.sets.bias_set_for_sessions(&set.sessions) else {
                    return (
                        None,
                        variant.premade.files.contains_key(
                            &crate::calibration_sets::MasterSlot::new(
                                crate::master_library::MasterKind::Bias,
                                None,
                                None,
                            ),
                        ),
                    );
                };
                (
                    variant
                        .built_bias_indexes()
                        .contains(&index)
                        .then(|| variant.bias_step(index).id()),
                    true,
                )
            };
            for index in variant.built_bias_indexes() {
                let set = &variant.sets.bias_sets[index];
                let step = variant.bias_step(index);
                if !known.insert(step.id()) {
                    continue;
                }
                steps.push(SpaceStep {
                    id: step.id(),
                    name: step.name(),
                    frame_count: Some(set.frames.len()),
                    output_bytes: master_bytes(set),
                    depends_on: variant_after.clone(),
                    ..SpaceStep::default()
                });
            }
            for index in variant.built_dark_indexes() {
                let set = &variant.sets.darks[index];
                let step = variant.dark_step(index, None);
                let (bias_id, bias_exists) = bias_of(set);
                if !known.insert(step.id()) {
                    continue;
                }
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
                    depends_on: variant_after.iter().cloned().chain(bias_id).collect(),
                    ..SpaceStep::default()
                });
            }
            for index in variant.built_flat_indexes() {
                let set = &variant.sets.flats[index];
                let step = variant.flat_step(index, None);
                let (bias_id, _) = bias_of(set);
                if !known.insert(step.id()) {
                    continue;
                }
                steps.push(SpaceStep {
                    id: step.id(),
                    name: step.name(),
                    frame_count: Some(set.frames.len()),
                    output_bytes: master_bytes(set),
                    transient_bytes: bytes(&set.frames, None),
                    depends_on: variant_after.iter().cloned().chain(bias_id).collect(),
                    ..SpaceStep::default()
                });
            }
            for step in Self::light_space_steps(variant, settings, &variant_after) {
                if known.insert(step.id.clone()) {
                    steps.push(step);
                }
            }
            for index in variant.active_unit_indexes() {
                let lights = variant.lights_of(index);
                *final_bytes += bytes(&lights[..lights.len().min(1)], channels);
            }
        }
    }

    /// The steps that follow the masters for the lights a plan runs: calibration per group, debayer, alignment and trail removal per
    /// unit, in run order, with the files each leaves. A variant's plan runs the units it changes only, under the tags of its ids.
    fn light_space_steps(
        plan: &Plan,
        settings: &StackingSettings,
        after: &[String],
    ) -> Vec<SpaceStep> {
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
        let mut steps: Vec<SpaceStep> = Vec::new();
        let mut calibrations: std::collections::BTreeMap<usize, Vec<String>> = Default::default();
        let mut calibrated_bytes: std::collections::BTreeMap<usize, i64> = Default::default();
        for group in plan.active_groups() {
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
            let unit = plan.unit_index_of(group);
            calibrations.entry(unit).or_default().push(step.id());
            *calibrated_bytes.entry(unit).or_default() += bytes(&group.frames, None);
        }
        let channels = plan.debayers.then_some(3);
        let units = plan.active_unit_indexes();
        let mut feeders = calibrations.clone();
        if plan.debayers {
            for &index in &units {
                let step = plan.debayer_step(index);
                steps.push(SpaceStep {
                    id: step.id(),
                    name: step.name(),
                    frame_count: None,
                    output_bytes: bytes(&plan.lights_of(index), Some(3)),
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
        // Several filters are aligned onto one reference, which any of them may supply.
        let every_feeder: Vec<String> = feeders.values().flatten().cloned().collect();
        let mut aligned: std::collections::BTreeMap<usize, String> = Default::default();
        for &index in &units {
            let step = plan.alignment_step(index);
            let sources = if plan.light_sets.len() > 1 {
                every_feeder.clone()
            } else {
                feeders.get(&index).cloned().unwrap_or_default()
            };
            // The frames the alignment reads: the debayered ones, or the calibrated ones without a debayer.
            let read = if plan.debayers {
                bytes(&plan.lights_of(index), Some(3))
            } else {
                calibrated_bytes.get(&index).copied().unwrap_or(0)
            };
            steps.push(SpaceStep {
                id: step.id(),
                name: step.name(),
                frame_count: None,
                output_bytes: bytes(&plan.lights_of(index), channels),
                consumed_bytes: if settings.saves_disk_space { read } else { 0 },
                depends_on: after.iter().cloned().chain(sources).collect(),
                ..SpaceStep::default()
            });
            aligned.insert(index, step.id());
        }
        for &index in &units {
            if !plan.removes_trails(index, settings) {
                continue;
            }
            let step = plan.trail_removal_step(index);
            let frames = bytes(&plan.lights_of(index), channels);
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
        steps
    }
}

impl crate::step::StackingContext {
    /// The context of a stack variant's pass (SIDEREA-159): `events` records everything the pass reports, for the frame report of its
    /// results; what the project's own report reads from the run's events (the alignment of each frame, the frames left out) stays
    /// the project's, so the pass does not pass those on. A frame it leaves out is a line of the log instead.
    pub(crate) fn for_variant_pass(
        &self,
        events: std::sync::Arc<crate::stack_basis::StackRunEvents>,
        files: std::sync::Arc<crate::pipeline_masters::RunFiles>,
    ) -> crate::step::StackingContext {
        use crate::step::StackingEvent;
        let report = self.sink();
        let recorder: crate::step::EventSink = std::sync::Arc::new(move |event| {
            events.record(&event);
            match event {
                StackingEvent::StarsDetected { .. }
                | StackingEvent::ReferenceChosen { .. }
                | StackingEvent::Aligned(_) => {}
                StackingEvent::Skipped { frame, reason } => {
                    let name = frame
                        .file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    report(StackingEvent::Message(tr_log(
                        "Skipped %1$@: %2$@",
                        &[&name, &reason.english()],
                    )));
                }
                other => report(other),
            }
        });
        // The events are recorded under the user's files, like the project's own.
        self.rerouted(recorder).reporting_originals(files)
    }
}
