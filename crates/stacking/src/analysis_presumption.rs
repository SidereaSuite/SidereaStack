//! Swift: `AnalysisPresumption.swift` (SIDEREA-254). Which lights count as analyzed for the Analyze step's check mark while a just
//! opened project's stored measurements are read (SIDEREA-206). Reading every record takes a moment for a big project; until it is
//! done, a light that has a record file (`FrameAnalysisStore::lights_with_record`) counts as analyzed, so the check is there at once
//! instead of showing the step open and then jumping to done. Once the read is done only the real outcomes count. A changed Bayer
//! override presumes nothing: the stored records were mostly measured with the other one and would read as missing.

use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::frame_analysis_store::FrameAnalysisStore;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AnalysisPresumption {
    /// The lights presumed analyzed; `None` while nothing is presumed.
    presumed: Option<BTreeSet<PathBuf>>,
}

impl AnalysisPresumption {
    pub fn new() -> AnalysisPresumption {
        AnalysisPresumption::default()
    }

    pub fn presumed(&self) -> Option<&BTreeSet<PathBuf>> {
        self.presumed.as_ref()
    }

    /// A project opened and its stored outcomes of `lights` are about to be read from `store`.
    pub fn start_reading(&mut self, store: &FrameAnalysisStore, lights: &[PathBuf]) {
        self.presumed = Some(store.lights_with_record(lights));
    }

    /// The stored outcomes are read: from now on only they count.
    pub fn finish_reading(&mut self) {
        self.presumed = None;
    }

    /// The Bayer override changed and the outcomes are read again with the new one.
    pub fn bayer_override_changed(&mut self) {
        self.presumed = None;
    }

    /// The lights to count as analyzed: those with an outcome and, while the read runs, those presumed.
    pub fn analyzed(&self, outcomes: impl IntoIterator<Item = PathBuf>) -> BTreeSet<PathBuf> {
        let mut result: BTreeSet<PathBuf> = outcomes.into_iter().collect();
        if let Some(presumed) = &self.presumed {
            result.extend(presumed.iter().cloned());
        }
        result
    }
}
