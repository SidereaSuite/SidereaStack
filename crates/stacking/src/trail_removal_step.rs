//! Swift: `TrailRemovalStep.swift`. Blanks the satellite and aircraft trails of aligned lights before they are integrated.
//!
//! The sigma clipping of `IntegrationStep` rejects a trail as an outlier, which works only with enough frames: from about ten on,
//! a bright streak in one frame is a lone outlier; with fewer, it pulls the median and the sigma of its pixels with it and a rest
//! stays in the result. This step finds the trails in every frame ([`TrailDetector`]) and sets their pixels to NaN in that frame
//! alone, which the integration ignores. It runs for the lights of a filter with [`AUTOMATIC_FROM_LIGHTS`] to
//! [`AUTOMATIC_BELOW_LIGHTS`]` - 1` lights (`StackingSettings.trail_removal`): with more the sigma clipping does the job and the
//! step is left out, and with fewer there are not enough frames to tell a trail, which is in one frame only, from a line that is in
//! all of them.
//!
//! A line that other frames have at the same place (a bright star's diffraction spike, a hot column) is no satellite, which is in
//! one frame only, and is left alone: blanking it in every frame would leave a hole in the result. So the frames are read twice,
//! once to find the trails (a few at a time, only the trails are kept) and once to blank the ones no other frame has. The progress
//! of the step is the two passes one after the other: the first half is the search, the second the blanking.
//!
//! It reports [`StackingEvent::TrailsMasked`] for every frame, also with no trail, with the number of lines it leaves alone.
//!
//! [`AUTOMATIC_FROM_LIGHTS`]: TrailRemovalStep::AUTOMATIC_FROM_LIGHTS
//! [`AUTOMATIC_BELOW_LIGHTS`]: TrailRemovalStep::AUTOMATIC_BELOW_LIGHTS

use crate::l10n::{tr, tr_en, tr_log};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::error::StackingError;
use crate::step::{
    StackingContext, StackingEvent, StackingStep, StepLabel, StepName, StepTile, StepVariant,
};
use crate::trail_detection::{Trail, TrailDetector, masked_by_trails};

/// Finds the trails of every frame and sets them to NaN in that frame alone.
#[derive(Debug, Clone, Default)]
pub struct TrailRemovalStep {
    /// Tells this run apart from the removal for other lights (the filter); `None` when all lights are done together.
    pub set: Option<String>,
    /// The stack variant whose lights these are; `None` for the project's own.
    pub variant: Option<StepVariant>,
    /// The mosaic tile whose lights these are (SIDEREA-255); `None` for a plain stack.
    pub tile: Option<StepTile>,
    /// Part of the cache key: other settings find other trails.
    pub detector: TrailDetector,
}

impl TrailRemovalStep {
    /// A filter with fewer lights than this has no trails removed: the step tells a trail from a fixed line (a diffraction spike,
    /// a hot column) by the other frames, and with one or two it has nothing to compare with.
    pub const AUTOMATIC_FROM_LIGHTS: usize = 3;

    /// A filter with this many lights or more has no trails removed by this step either: the sigma clipping of the integration
    /// rejects them well enough.
    pub const AUTOMATIC_BELOW_LIGHTS: usize = 10;

    /// Whether the automatic setting removes trails from `for_lights` lights of one filter: from `AUTOMATIC_FROM_LIGHTS` up to
    /// `AUTOMATIC_BELOW_LIGHTS - 1`.
    pub fn runs_automatically(for_lights: usize) -> bool {
        (Self::AUTOMATIC_FROM_LIGHTS..Self::AUTOMATIC_BELOW_LIGHTS).contains(&for_lights)
    }

    /// The trails of each frame that no other frame has at the same place. A satellite crosses one frame; two independent ones
    /// never lie on the same line, so a line that a second frame shows too is part of the sky or of the camera. It is the same
    /// line whichever frame found more of it (a faint spike may be found whole in one frame and in part in another).
    pub fn transient_trails(found: &[Vec<Trail>]) -> Vec<Vec<Trail>> {
        let same = |a: &Trail, b: &Trail| {
            a.coincides(b, 3.0_f64.max(b.width)) || b.coincides(a, 3.0_f64.max(a.width))
        };
        found
            .iter()
            .enumerate()
            .map(|(index, trails)| {
                trails
                    .iter()
                    .filter(|trail| {
                        !found.iter().enumerate().any(|(other, others)| {
                            other != index && others.iter().any(|candidate| same(trail, candidate))
                        })
                    })
                    .cloned()
                    .collect()
            })
            .collect()
    }

    /// Pass 1: the trails of every frame, `max_concurrent_frames` at a time. A frame that cannot be read has none here; the second
    /// pass reports it as skipped. Counts for the first half of the step's progress.
    fn find_trails(
        &self,
        frames: &[PathBuf],
        context: &StackingContext,
    ) -> Result<Vec<Vec<Trail>>, StackingError> {
        struct Search {
            found: Vec<Vec<Trail>>,
            completed: usize,
            failure: Option<StackingError>,
        }
        let name = StepName::of(self);
        let total = 2 * frames.len();
        context.report(name.progress(0, total));
        let next = AtomicUsize::new(0);
        let state = Mutex::new(Search {
            found: vec![Vec::new(); frames.len()],
            completed: 0,
            failure: None,
        });
        let workers = context.max_concurrent_frames.min(frames.len()).max(1);
        std::thread::scope(|scope| {
            for _ in 0..workers {
                scope.spawn(|| {
                    loop {
                        let index = next.fetch_add(1, Ordering::SeqCst);
                        if index >= frames.len() {
                            return;
                        }
                        if state.lock().is_ok_and(|state| state.failure.is_some()) {
                            return;
                        }
                        let outcome = context.cancellation.check().map(|()| {
                            // A frame that cannot be read has no trails here.
                            context
                                .read(&frames[index])
                                .map(|image| self.detector.detect(&image))
                                .unwrap_or_default()
                        });
                        let Ok(mut state) = state.lock() else {
                            return;
                        };
                        match outcome {
                            Ok(trails) => {
                                state.found[index] = trails;
                                state.completed += 1;
                                context.report(name.progress(state.completed, total));
                            }
                            Err(error) => {
                                state.failure.get_or_insert(error);
                                return;
                            }
                        }
                    }
                });
            }
        });
        let state = state
            .into_inner()
            .map_err(|_| StackingError::Other("A frame worker panicked.".to_string()))?;
        match state.failure {
            Some(error) => Err(error),
            None => Ok(state.found),
        }
    }
}

impl StackingStep for TrailRemovalStep {
    type Output = Vec<PathBuf>;

    fn id(&self) -> String {
        StepLabel::id_tiled(
            "remove-trails",
            self.set.as_deref(),
            None,
            self.tile.as_ref().map(|tile| tile.id.as_str()),
            self.variant.as_ref().map(|variant| variant.tag.as_str()),
        )
    }

    fn name(&self) -> String {
        StepLabel::name_tiled(
            &tr("Remove Trails"),
            self.set.as_deref().map(StepLabel::display_set).as_deref(),
            None,
            self.tile.as_ref().map(|tile| tile.title.as_str()),
            self.variant.as_ref().map(|variant| variant.title.as_str()),
        )
    }

    fn log_name(&self) -> String {
        StepLabel::name_tiled(
            &tr_en("Remove Trails"),
            self.set.as_deref(),
            None,
            self.tile.as_ref().map(|tile| tile.id.as_str()),
            self.variant.as_ref().map(|variant| variant.title.as_str()),
        )
    }

    fn run(
        &self,
        frames: &[PathBuf],
        context: &StackingContext,
    ) -> Result<Vec<PathBuf>, StackingError> {
        let mut found: Vec<Vec<Trail>> = vec![Vec::new(); frames.len()];
        if frames.len() >= Self::AUTOMATIC_FROM_LIGHTS || frames.is_empty() {
            found = self.find_trails(frames, context)?;
        } else {
            // The run counted the lights from the headers; frames that were left out on the way (an alignment that failed) may
            // have brought it below the least number the step can work with. Nothing is blanked then, the frames pass on as
            // they are.
            let text = if frames.len() == 1 {
                tr_log(
                    "Only 1 light left, too few to tell a trail from a fixed line: nothing is blanked",
                    &[],
                )
            } else {
                tr_log(
                    "Only %lld lights left, too few to tell a trail from a fixed line: nothing is blanked",
                    &[&frames.len()],
                )
            };
            context.report(StackingEvent::Message(text));
            context.report(StepName::of(self).progress(frames.len(), 2 * frames.len()));
        }
        let transient = Self::transient_trails(&found);
        let mut masks: HashMap<PathBuf, Vec<Trail>> = HashMap::new();
        let mut left_alone: HashMap<PathBuf, usize> = HashMap::new();
        for (index, frame) in frames.iter().enumerate() {
            left_alone.insert(frame.clone(), found[index].len() - transient[index].len());
            masks.insert(frame.clone(), transient[index].clone());
        }

        // The second pass is the second half of the step's progress.
        let step_name = StepName::of(self);
        let (frame_count, total) = (frames.len(), 2 * frames.len());
        let report = context.sink();
        let blanking = context.rerouted(Arc::new(move |event| match event {
            StackingEvent::Progress {
                log_name,
                completed,
                ..
            } if log_name == step_name.log => {
                report(step_name.progress(frame_count + completed, total))
            }
            other => report(other),
        }));
        blanking.process_frames(frames, self, |frame, image| {
            let own: &[Trail] = masks.get(frame).map_or(&[], Vec::as_slice);
            let (masked, pixels) = masked_by_trails(&image, own);
            blanking.report(StackingEvent::TrailsMasked {
                frame: frame.to_path_buf(),
                count: own.len(),
                pixels,
                left_alone: left_alone.get(frame).copied().unwrap_or(0),
            });
            Ok(masked)
        })
    }
}
