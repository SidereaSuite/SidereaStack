//! Swift: `AnalysisSettings` (in `StackingPipeline.swift`). What a stack needs to take its reference frame from the frame analysis: the
//! analyzer that measures the lights still missing a measurement (and shares the work with the Analyze step), all lights of the
//! project for the group medians, and the lights the user keeps although they are marked.
//!
//! [`StoredAnalysis`] is the same thing read as a [`MosaicAnalysis`]: what the mosaic half of a run asks of the stores, answered from
//! the stored measurements and plate solutions and the assessments the run's Analyze step made. A run never solves a plate.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};

use stack_core::BayerPattern;

use crate::frame_analysis::FrameAnalysisOutcome;
use crate::frame_analysis_store::FrameAnalysisStore;
use crate::frame_analyzer::FrameAnalyzer;
use crate::frame_assessment::FrameAssessment;
use crate::mosaic::reference_world::{MosaicAnalysis, ReferenceWorld, StarMark};
use crate::pipeline_plan::Plan;
use crate::plate_solve_store::PlateSolveStore;
use crate::stacking_pipeline::StackingPipeline;
use crate::stacking_session::SessionFrame;

#[derive(Clone)]
pub struct AnalysisSettings {
    pub analyzer: FrameAnalyzer,
    /// Every light of the project, excluded ones too: the medians of a group count all of its measured lights.
    pub lights: Vec<SessionFrame>,
    pub kept: BTreeSet<PathBuf>,
}

impl AnalysisSettings {
    pub fn new(
        analyzer: FrameAnalyzer,
        lights: Vec<SessionFrame>,
        kept: BTreeSet<PathBuf>,
    ) -> AnalysisSettings {
        AnalysisSettings {
            analyzer,
            lights,
            kept,
        }
    }
}

impl fmt::Debug for AnalysisSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AnalysisSettings")
            .field("store", self.analyzer.store())
            .field("lights", &self.lights.len())
            .field("kept", &self.kept.len())
            .finish()
    }
}

/// The stored side of a run's frame analysis, as the mosaic reads it (`settings.analysis` in Swift's `StackingPipeline+Mosaic`).
#[derive(Debug)]
pub(crate) struct StoredAnalysis {
    store: FrameAnalysisStore,
    solves: PlateSolveStore,
    bayer_override: Option<BayerPattern>,
    assessments: BTreeMap<PathBuf, FrameAssessment>,
    kept: BTreeSet<PathBuf>,
    /// The exposure label of every light the run stacks ("" = no exposure time), which the scores compare within.
    labels: BTreeMap<PathBuf, String>,
}

impl StoredAnalysis {
    pub(crate) fn new(
        store: FrameAnalysisStore,
        solves: PlateSolveStore,
        bayer_override: Option<BayerPattern>,
        kept: BTreeSet<PathBuf>,
        plan: &Plan,
        assessments: BTreeMap<PathBuf, FrameAssessment>,
    ) -> StoredAnalysis {
        let mut labels = BTreeMap::new();
        for group in &plan.groups {
            for frame in &group.frames {
                labels.insert(
                    frame.url.clone(),
                    group.exposure_label.clone().unwrap_or_default(),
                );
            }
        }
        StoredAnalysis {
            store,
            solves,
            bayer_override,
            assessments,
            kept,
            labels,
        }
    }

    /// The analysis of a run: the stores of its analyzer (the plate solutions live in the same folder).
    pub(crate) fn of_run(
        analysis: &AnalysisSettings,
        bayer_override: Option<BayerPattern>,
        plan: &Plan,
        assessments: BTreeMap<PathBuf, FrameAssessment>,
    ) -> StoredAnalysis {
        let store = analysis.analyzer.store().clone();
        let solves = PlateSolveStore::new(store.folder.clone());
        StoredAnalysis::new(
            store,
            solves,
            bayer_override,
            analysis.kept.clone(),
            plan,
            assessments,
        )
    }
}

impl MosaicAnalysis for StoredAnalysis {
    fn world(&self, frame: &Path, width: usize, height: usize) -> Option<ReferenceWorld> {
        ReferenceWorld::stored(
            frame,
            &self.store,
            &self.solves,
            self.bayer_override,
            width,
            height,
        )
    }

    fn is_usable_reference(&self, frame: &Path) -> bool {
        self.assessments
            .get(frame)
            .is_none_or(|assessment| assessment.reasons.is_empty())
            || self.kept.contains(frame)
    }

    fn stars(&self, frame: &Path) -> Option<Vec<StarMark>> {
        match self.store.outcome(frame, self.bayer_override)? {
            FrameAnalysisOutcome::Measured(measurement) => Some(measurement.stars),
            FrameAnalysisOutcome::Failed(_) => None,
        }
    }

    fn best_reference(&self, frames: &[PathBuf]) -> Option<PathBuf> {
        StackingPipeline::reference_of_main_group(
            frames,
            &self.labels,
            &self.assessments,
            &self.kept,
        )
    }
}
