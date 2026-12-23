//! Swift: `Report/StackBasis.swift` (SIDEREA-112). What went into one stack, as the run's plan decided it: the lights of a filter and
//! the calibration of each group of them. The frame report is built from this, so it names exactly the lights and the calibration the
//! pipeline used. Also `StackRunEvents`, the events of a run the frame report needs.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

use crate::alignment_report::AlignmentResults;
use crate::calibration_sets::MasterSlot;
use crate::stacking_pipeline::StackedResult;
use crate::step::StackingEvent;

/// Where the bias, dark or flat of a light group comes from.
#[derive(Debug, Clone, PartialEq)]
pub enum BasisCalibration {
    /// Nothing: no master of this kind (a flat the lights run without, a project without bias).
    None,
    /// Built from these frames of the slot's set (a set of one file that already is a master is used as it is).
    Frames(MasterSlot, Vec<PathBuf>),
    /// A finished master of the project or the library, used instead of building.
    Premade(MasterSlot, PathBuf),
}

/// The lights of one filter and exposure time in one session, which are calibrated together.
#[derive(Debug, Clone, PartialEq)]
pub struct BasisGroup {
    /// The `CaptureSession::id`; `None` while the project counts as one session.
    pub session: Option<String>,
    pub filter: Option<String>,
    /// The exposure label (`StackingSession::exposure_label`), `None` for lights without an exposure time.
    pub exposure_label: Option<String>,
    pub lights: Vec<PathBuf>,
    pub bias: BasisCalibration,
    pub dark: BasisCalibration,
    pub flat: BasisCalibration,
    /// The bias a flat or dark that is built from frames is corrected with: that of its own session(s), else the one of All
    /// Sessions. `None` for a master that is not built (finished, or a single master file) and without bias.
    pub flat_bias: BasisCalibration,
    pub dark_bias: BasisCalibration,
}

/// The lights of one filter and the calibration each group of them was given.
#[derive(Debug, Clone, PartialEq)]
pub struct StackBasis {
    /// The filter of the stack's lights as the headers name it; `None` for lights without one.
    pub filter: Option<String>,
    /// The run has one filter only, so its stack holds every light (the result is not told apart by a filter then).
    pub is_only_filter: bool,
    pub groups: Vec<BasisGroup>,
}

impl StackBasis {
    /// Every light the plan handed to the stack, before any step left one out.
    pub fn lights(&self) -> Vec<PathBuf> {
        self.groups
            .iter()
            .flat_map(|group| group.lights.iter().cloned())
            .collect()
    }

    /// The bases of the tiles of one filter as the basis of the filter's mosaic (SIDEREA-156): a group of one tile that is calibrated
    /// like a group of another (same session, filter, exposure and masters) is one group of the mosaic, with the lights of both.
    /// Filter and `is_only_filter` are the first basis'. No bases give an empty one.
    pub fn merged(bases: &[StackBasis]) -> StackBasis {
        let Some((first, rest)) = bases.split_first() else {
            return StackBasis {
                filter: None,
                is_only_filter: true,
                groups: Vec::new(),
            };
        };
        let without_lights = |group: &BasisGroup| BasisGroup {
            lights: Vec::new(),
            ..group.clone()
        };
        let mut result = first.clone();
        for basis in rest {
            for group in &basis.groups {
                let position = result
                    .groups
                    .iter()
                    .position(|existing| without_lights(existing) == without_lights(group));
                match position {
                    Some(index) => result.groups[index]
                        .lights
                        .extend(group.lights.iter().cloned()),
                    None => result.groups.push(group.clone()),
                }
            }
        }
        result
    }
}

#[derive(Default)]
struct RunEventsState {
    skipped: BTreeMap<PathBuf, String>,
    alignments: AlignmentResults,
}

/// The events of a run that the frame report needs: which frames the run left out and why, and what the alignment made of each. It is
/// fed with every `StackingEvent` ([`record`](StackRunEvents::record)), from any thread, and read once the run is over. The paths
/// are the user's files: the pipeline reports them under their original names.
#[derive(Default)]
pub struct StackRunEvents {
    state: Mutex<RunEventsState>,
}

impl StackRunEvents {
    pub fn new() -> StackRunEvents {
        StackRunEvents::default()
    }

    pub fn record(&self, event: &StackingEvent) {
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        match event {
            StackingEvent::Skipped { frame, reason } => {
                // The first reason is the one that took the frame out; later steps never meet it.
                state
                    .skipped
                    .entry(frame.clone())
                    .or_insert_with(|| reason.english().to_string());
            }
            StackingEvent::StarsDetected { .. }
            | StackingEvent::ReferenceChosen { .. }
            | StackingEvent::Aligned(_) => state.alignments.record(event),
            _ => {}
        }
    }

    /// The frames the run left out, with the reason.
    pub fn skipped(&self) -> BTreeMap<PathBuf, String> {
        self.state
            .lock()
            .map(|state| state.skipped.clone())
            .unwrap_or_default()
    }

    pub fn alignments(&self) -> AlignmentResults {
        self.state
            .lock()
            .map(|state| state.alignments.clone())
            .unwrap_or_default()
    }

    /// The frames left out in the stack of `result` (SIDEREA-159): what the run reported, and for the stack of a variant also what its
    /// own pass left out (the run's reason wins for a frame both name).
    pub fn skipped_for(&self, result: &StackedResult) -> BTreeMap<PathBuf, String> {
        let mut skipped = self.skipped();
        if let Some(pass) = &result.pass_events {
            for (frame, reason) in pass.0.skipped() {
                skipped.entry(frame).or_insert(reason);
            }
        }
        skipped
    }

    /// What the alignment made of each frame in the stack of `result`: the run's for the project's own stack, the pass's own for a
    /// variant's, so a variant's alignment never replaces the project's in its report.
    pub fn alignments_for(&self, result: &StackedResult) -> AlignmentResults {
        result
            .pass_events
            .as_ref()
            .map_or_else(|| self.alignments(), |pass| pass.0.alignments())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::log_text::LogText;

    #[test]
    fn the_first_reason_of_a_skipped_frame_is_kept() {
        let events = StackRunEvents::new();
        for reason in ["Size differs", "Unreadable"] {
            events.record(&StackingEvent::Skipped {
                frame: PathBuf::from("/a.fits"),
                reason: LogText::new(reason),
            });
        }
        events.record(&StackingEvent::Message(LogText::new("noise")));
        assert_eq!(
            events.skipped().get(&PathBuf::from("/a.fits")),
            Some(&"Size differs".to_string())
        );
    }

    #[test]
    fn alignment_events_are_collected() {
        let events = StackRunEvents::new();
        events.record(&StackingEvent::StarsDetected {
            frame: PathBuf::from("/a.fits"),
            stars: 40,
        });
        assert_eq!(events.alignments().frames().len(), 1);
    }
}
