//! Swift: `StackReference.swift`. The frame the stack aligns onto, as the Analyze step shows and sets it (SIDEREA-115). There is
//! one setting, `StackingSettings::reference`; Analyze reads and writes the same field.
//!
//! `FrameProject::stack_reference` (SIDEREA-254) is the reference of the project's stack from the stored assessments; the pipeline's
//! `analysis_reference` and `automatic_reference` are the choice a run makes from them. Not ported here: the texts of the badge, the
//! VoiceOver line and the blocker, which are the app's.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use crate::frame_assessment::FrameAssessment;
use crate::frame_project::FrameProject;
use crate::frame_table::FrameTableRow;
pub use crate::frame_table::ReferenceRole;
use crate::pipeline_plan::Plan;
use crate::stacking_pipeline::StackingPipeline;
use crate::stacking_session::{FrameGroup, StackingSession};
use crate::stacking_settings::StackingSettings;

/// The frame a stack of the project would align onto. `url` is `None` while no light has been measured, so the automatic choice
/// has nothing to go by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackReference {
    pub url: Option<PathBuf>,
    pub is_manual: bool,
}

impl StackReference {
    pub fn new(url: Option<PathBuf>, is_manual: bool) -> StackReference {
        StackReference { url, is_manual }
    }

    /// Who chose the frame; `None` without one.
    pub fn role(&self) -> Option<ReferenceRole> {
        self.url.as_ref().map(|_| {
            if self.is_manual {
                ReferenceRole::Manual
            } else {
                ReferenceRole::Automatic
            }
        })
    }
}

/// Why "Use as Reference" is not offered for a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReferenceBlocker {
    Missing,
    NotALight,
    Excluded,
    NotMeasured,
}

impl ReferenceBlocker {
    /// Why this frame cannot be made the reference; `None` when it can. A light that is measured and still in the stack can
    /// (Swift: `FrameTableRow.referenceBlocker`).
    pub fn of(row: &FrameTableRow) -> Option<ReferenceBlocker> {
        if row.is_missing {
            Some(ReferenceBlocker::Missing)
        } else if row.group != FrameGroup::Lights {
            Some(ReferenceBlocker::NotALight)
        } else if row.is_excluded_from_stack() {
            Some(ReferenceBlocker::Excluded)
        } else if row.metrics.is_none() {
            Some(ReferenceBlocker::NotMeasured)
        } else {
            None
        }
    }
}

impl FrameProject {
    /// The reference of the project's stack: the frame the user chose in the Stack step's picker or in Analyze if a run could still
    /// align onto it, else the automatic choice from `assessments` (`FrameProject::assessments`). A chosen frame that is excluded, in
    /// an excluded session, of another size than the first light or gone from the project counts as not chosen, which is how the
    /// Stack step's picker shows it ("Automatic").
    pub fn stack_reference(
        &self,
        assessments: &BTreeMap<PathBuf, FrameAssessment>,
    ) -> StackReference {
        let stacked = self.stacked_session();
        if let Some(chosen) = &self.stack_settings.reference
            && StackingPipeline::can_be_reference(chosen, &stacked)
        {
            return StackReference::new(Some(chosen.clone()), true);
        }
        StackReference::new(
            StackingPipeline::automatic_reference(&stacked, assessments, &self.kept),
            false,
        )
    }
}

impl StackingPipeline {
    /// The best-scored light among `origins`, the lights of one filter that are in the stack, as the user added them. Scores only
    /// compare within one filter and exposure time, so only the biggest exposure group takes part: the one with most lights in the
    /// stack, then the one with most measured lights, then the first. A lone light of another exposure time (never marked, scoring
    /// about 1 over its roundness) cannot win against the frames of the main group that way. `None` when none of them was assessed.
    pub fn analysis_reference(
        origins: &[PathBuf],
        plan: &Plan,
        set_index: usize,
        assessments: &BTreeMap<PathBuf, FrameAssessment>,
        kept: &BTreeSet<PathBuf>,
    ) -> Option<PathBuf> {
        // "" = lights without an exposure time.
        let mut label_of: BTreeMap<PathBuf, String> = BTreeMap::new();
        for group in plan
            .groups
            .iter()
            .filter(|group| group.set_index == set_index)
        {
            for frame in &group.frames {
                label_of.insert(
                    frame.url.clone(),
                    group.exposure_label.clone().unwrap_or_default(),
                );
            }
        }
        Self::reference_of_main_group(origins, &label_of, assessments, kept)
    }

    /// `analysis_reference` with the exposure label of each light given (a light without one reads as "").
    pub(crate) fn reference_of_main_group(
        origins: &[PathBuf],
        label_of: &BTreeMap<PathBuf, String>,
        assessments: &BTreeMap<PathBuf, FrameAssessment>,
        kept: &BTreeSet<PathBuf>,
    ) -> Option<PathBuf> {
        let mut groups: Vec<(&str, Vec<PathBuf>)> = Vec::new();
        for url in origins {
            let label = label_of.get(url).map_or("", String::as_str);
            match groups.iter_mut().find(|(existing, _)| *existing == label) {
                Some((_, lights)) => lights.push(url.clone()),
                None => groups.push((label, vec![url.clone()])),
            }
        }
        let measured = |lights: &[PathBuf]| {
            lights
                .iter()
                .filter(|url| assessments.contains_key(*url))
                .count()
        };
        let mut main: Option<&(&str, Vec<PathBuf>)> = None;
        for group in &groups {
            match main {
                None => main = Some(group),
                Some(current)
                    if (group.1.len(), measured(&group.1))
                        > (current.1.len(), measured(&current.1)) =>
                {
                    main = Some(group);
                }
                _ => {}
            }
        }
        main.and_then(|(_, lights)| FrameAssessment::reference(lights, assessments, kept))
    }

    /// The reference a run of `session` picks by itself from the stored assessments, with no `settings.reference`: the very choice
    /// `run` makes (`analysis_reference`, on the first light set, which has most frames), so the Analyze step and the stack never
    /// disagree. `None` when no light of the biggest exposure group of that set has been measured yet; the run then falls back to
    /// the stars the alignment finds, which a stored measurement cannot tell.
    pub fn automatic_reference(
        session: &StackingSession,
        assessments: &BTreeMap<PathBuf, FrameAssessment>,
        kept: &BTreeSet<PathBuf>,
    ) -> Option<PathBuf> {
        let plan = Plan::new(session, &StackingSettings::default());
        if plan.light_sets.is_empty() {
            return None;
        }
        let origins: Vec<PathBuf> = plan
            .groups
            .iter()
            .filter(|group| group.set_index == 0)
            .flat_map(|group| group.frames.iter().map(|frame| frame.url.clone()))
            .collect();
        Self::analysis_reference(&origins, &plan, 0, assessments, kept)
    }
}
