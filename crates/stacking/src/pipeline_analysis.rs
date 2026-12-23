//! Swift: the frame analysis in `StackingPipeline.swift` (`analyzes`, `analyze`, `withWorldCoordinates`) and `ReferenceWorld.swift`
//! (`StackedResult.withWorldCoordinates`), SIDEREA-254. A stack with an analysis (`StackingSettings::analysis`) measures the lights that
//! miss a measurement first (the Analyze step) and takes its reference from the score; the stack of a run gets the world coordinates
//! of that reference when the project's stores hold a valid plate solution of it. A run never measures twice and never solves.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

use crate::analysis_settings::StoredAnalysis;
use crate::cancellation::CancellationFlag;
use crate::error::StackingError;
use crate::frame_analysis::{FrameAnalysisOutcome, FrameMetrics};
use crate::frame_assessment::FrameAssessment;
use crate::mosaic::reference_world::ReferenceWorld;
use crate::pipeline_plan::Plan;
use crate::plate_solve_store::PlateSolveStore;
use crate::stacking_pipeline::{ANALYZE_STEP_NAME, StackedResult, StackingPipeline, analyze_step};
use crate::stacking_settings::StackingSettings;
use crate::step::{EventSink, StackingEvent};

impl StackingPipeline {
    /// A stack with an analysis measures the lights that miss a measurement first and takes its reference from the score. A reference
    /// the user chose needs neither. A mosaic needs the analysis whatever the user chose: a reference frame names the reference of one
    /// tile only, the others take the best-scored light.
    pub(crate) fn analyzes(settings: &StackingSettings) -> bool {
        settings.analysis.is_some() && (settings.reference.is_none() || settings.mosaic.is_some())
    }

    /// Measures the lights of the run that have no measurement yet (the Analyze step, which finishes at once when none is missing) and
    /// assesses all lights of the project with every measurement stored. Empty without an analysis or with a reference the user
    /// chose. The analyzer shares its work: a light the Analyze step of the app is measuring is awaited, not measured twice.
    pub(crate) fn analyze(
        plan: &Plan,
        settings: &StackingSettings,
        cancellation: &CancellationFlag,
        report: &EventSink,
    ) -> Result<BTreeMap<PathBuf, FrameAssessment>, StackingError> {
        let Some(analysis) = settings
            .analysis
            .as_ref()
            .filter(|_| Self::analyzes(settings))
        else {
            return Ok(BTreeMap::new());
        };
        // The lights that are stacked, once: a light of another size than the first is skipped by the run and needs no measurement.
        let mut seen = BTreeSet::new();
        let urls: Vec<PathBuf> = plan
            .groups
            .iter()
            .flat_map(|group| group.frames.iter().map(|frame| frame.url.clone()))
            .filter(|url| seen.insert(url.clone()))
            .collect();
        let store = analysis.analyzer.store();
        // The analysis is made the way the stack debayers: with the run's Bayer override.
        let bayer_override = settings.bayer_override;
        let missing: BTreeSet<PathBuf> = urls
            .iter()
            .filter(|url| store.outcome(url, bayer_override).is_none())
            .cloned()
            .collect();
        // The progress counts all lights of the step, those that were measured before included, so a step that finds nothing missing
        // still ends at N of N like a reused cached step: the run's progress reads only that.
        let total = urls.len();
        report(StackingEvent::StepStarted {
            step: ANALYZE_STEP_NAME.to_string(),
            frame_count: total,
        });
        let analyze = analyze_step();
        report(analyze.progress(total - missing.len(), total));
        if !missing.is_empty() {
            let mut done = total - missing.len();
            analysis
                .analyzer
                .analyze(&urls, bayer_override, cancellation, &mut |path, _| {
                    if !missing.contains(path) {
                        return;
                    }
                    done += 1;
                    report(analyze.progress(done, total));
                })?;
        }
        report(StackingEvent::StepFinished {
            step: ANALYZE_STEP_NAME.to_string(),
            reused: missing.is_empty(),
        });

        let lights: Vec<PathBuf> = analysis
            .lights
            .iter()
            .map(|frame| frame.url.clone())
            .collect();
        let mut metrics: BTreeMap<PathBuf, FrameMetrics> = BTreeMap::new();
        for (url, outcome) in store.outcomes(&lights, bayer_override) {
            if let FrameAnalysisOutcome::Measured(measurement) = outcome {
                metrics.insert(url, measurement.metrics);
            }
        }
        Ok(FrameAssessment::assess(&analysis.lights, &metrics))
    }

    /// The settings of a mosaic that carry the stored analysis of `settings.analysis` (its stores, with `assessments` as the Analyze
    /// step makes them: `FrameProject::assessments`), which `tile_references` and the run's checks read through `MosaicSettings`.
    /// Settings without an analysis or without a mosaic come back as they are.
    pub fn settings_with_assessments(
        session: &crate::stacking_session::StackingSession,
        settings: &StackingSettings,
        assessments: BTreeMap<PathBuf, FrameAssessment>,
    ) -> StackingSettings {
        Self::with_stored_analysis(&Plan::new(session, settings), settings, assessments)
            .unwrap_or_else(|| settings.clone())
    }

    /// The settings a mosaic run reads its analysis from: the run's own (`settings.analysis`, with the assessments of its Analyze
    /// step) when there is one, else `None` and whatever `MosaicSettings::analysis` already holds counts.
    pub(crate) fn with_stored_analysis(
        plan: &Plan,
        settings: &StackingSettings,
        assessments: BTreeMap<PathBuf, FrameAssessment>,
    ) -> Option<StackingSettings> {
        let analysis = settings.analysis.as_ref()?;
        let mut with = settings.clone();
        let mosaic = with.mosaic.as_mut()?;
        mosaic.analysis = Some(Arc::new(StoredAnalysis::of_run(
            analysis,
            settings.bayer_override,
            plan,
            assessments,
        )));
        Some(with)
    }

    /// Gives the stacks the world coordinates of the reference, when the project's stores hold a valid solution of it
    /// (`ReferenceWorld::stored`). The stores are the ones of the run's frame analysis (`settings.analysis`); without one, or without
    /// a stored, solved and still valid answer, the results stay as they are. Nothing is solved here.
    pub(crate) fn with_world_coordinates(
        results: Vec<StackedResult>,
        reference: Option<&PathBuf>,
        settings: &StackingSettings,
    ) -> Vec<StackedResult> {
        let (Some(reference), Some(analysis)) = (reference, settings.analysis.as_ref()) else {
            return results;
        };
        let store = analysis.analyzer.store();
        let solves = PlateSolveStore::new(store.folder.clone());
        results
            .into_iter()
            .map(|result| {
                let world = ReferenceWorld::stored(
                    reference,
                    store,
                    &solves,
                    settings.bayer_override,
                    result.image().width(),
                    result.image().height(),
                );
                match world {
                    Some(world) => result.with_world_coordinates(world),
                    None => result,
                }
            })
            .collect()
    }
}

impl StackedResult {
    /// The same result with the world coordinates of `world` on its image and as its `world`.
    pub fn with_world_coordinates(mut self, world: ReferenceWorld) -> StackedResult {
        self.integration.image.metadata.wcs = Some(world.wcs.clone());
        self.world = Some(world);
        self
    }
}
