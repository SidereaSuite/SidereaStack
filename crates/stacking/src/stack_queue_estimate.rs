//! Swift: `Queue/StackQueueEstimate.swift`. How long the queue will take, from what is known: the running entry's pace so far, and
//! the measured seconds per light of earlier runs.

use std::fs;

use crate::frame_project::FrameProject;
use crate::project_folder::ProjectFolder;
use crate::stack_queue::{EntryStatus, StackQueue};
use crate::time::Moment;

pub struct StackQueueEstimate;

/// What the runs of this session took, so the waiting entries can be priced by their lights. Each run counts by its lights: ten runs
/// of five frames do not weigh like one of a thousand.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Measurement {
    total_seconds: f64,
    total_lights: usize,
}

impl Measurement {
    /// A run faster than this many seconds per light was mostly cache hits (its steps came from the project's cache), which says
    /// nothing about a fresh run: one second per 100 lights.
    const FASTEST_SECONDS_PER_LIGHT: f64 = 0.01;

    pub fn new() -> Measurement {
        Measurement::default()
    }

    pub fn total_seconds(&self) -> f64 {
        self.total_seconds
    }

    pub fn total_lights(&self) -> usize {
        self.total_lights
    }

    /// Adds a finished run. A run without lights (it only built masters) or without time says nothing about lights and is ignored,
    /// and so is one that was mostly cache hits (under one second per 100 lights).
    pub fn record(&mut self, seconds: f64, lights: usize) {
        if lights > 0 && seconds > 0.0 && seconds >= lights as f64 * Self::FASTEST_SECONDS_PER_LIGHT
        {
            self.total_seconds += seconds;
            self.total_lights += lights;
        }
    }

    /// `None` until a run has been recorded.
    pub fn seconds_per_light(&self) -> Option<f64> {
        (self.total_lights > 0).then(|| self.total_seconds / self.total_lights as f64)
    }
}

impl StackQueueEstimate {
    /// Seconds until the queue is through, `None` when it cannot be said.
    ///
    /// The running entry leaves `elapsed / fraction - elapsed`; before it has made progress it is priced like a waiting one, its
    /// lights times `seconds_per_light`. The waiting entries are their lights times `seconds_per_light`. Anything that is not known
    /// makes the whole estimate unknown rather than silently low: no `seconds_per_light` with something waiting, or an entry whose
    /// lights are unknown.
    pub fn remaining_seconds(
        queue: &StackQueue,
        seconds_per_light: Option<f64>,
        now: Moment,
    ) -> Option<f64> {
        let waiting = queue.waiting();
        let running = queue.running();
        if running.is_none() && waiting.is_empty() {
            return None;
        }
        let mut total = 0.0;
        if let Some(entry) = running
            && let EntryStatus::Running { fraction, .. } = &entry.status
        {
            match entry.started_at {
                Some(started) if *fraction > 0.0 => {
                    let elapsed = (now - started).max(0) as f64;
                    total += elapsed / fraction - elapsed;
                }
                _ => total += entry.light_count? as f64 * seconds_per_light?,
            }
        }
        if !waiting.is_empty() {
            let seconds_per_light = seconds_per_light?;
            for entry in waiting {
                total += entry.light_count? as f64 * seconds_per_light;
            }
        }
        Some(total)
    }

    /// How many lights a run of the project would stack, read from the manifest alone (no frame is opened, so it is quick); `None`
    /// when the folder holds no readable manifest.
    pub fn light_count(folder: &ProjectFolder) -> Option<usize> {
        fs::read(folder.manifest_url())
            .ok()
            .and_then(|data| FrameProject::stacked_light_count_in_manifest(&data))
    }
}
