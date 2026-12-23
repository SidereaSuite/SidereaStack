//! Swift: `ParkedFrameNotes.swift` (SIDEREA-254). What the last stacking run said about frames that left the project, kept aside so
//! Undo brings the frames back with their skip reason and alignment result (SIDEREA-130) and Redo takes them out again. The live
//! notes (skips, `AlignmentResults`) stay with the store; this only holds the notes of frames that are not in the project right now.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use crate::alignment_report::{AlignmentResults, FrameAlignment};
use crate::step::StackingEvent;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ParkedFrameNotes {
    skips: BTreeMap<PathBuf, String>,
    alignments: BTreeMap<PathBuf, FrameAlignment>,
}

impl ParkedFrameNotes {
    pub fn new() -> ParkedFrameNotes {
        ParkedFrameNotes::default()
    }

    pub fn skips(&self) -> &BTreeMap<PathBuf, String> {
        &self.skips
    }

    pub fn alignments(&self) -> &BTreeMap<PathBuf, FrameAlignment> {
        &self.alignments
    }

    /// Moves the notes of frames that are not in `present` out of the live state and puts back the parked notes of frames that are.
    pub fn reconcile(
        &mut self,
        present: &BTreeSet<PathBuf>,
        skips: &mut BTreeMap<PathBuf, String>,
        alignments: &mut AlignmentResults,
    ) {
        let leaving_skips: Vec<PathBuf> = skips
            .keys()
            .filter(|url| !present.contains(*url))
            .cloned()
            .collect();
        for url in leaving_skips {
            if let Some(reason) = skips.remove(&url) {
                self.skips.insert(url, reason);
            }
        }
        let returning: Vec<PathBuf> = self
            .skips
            .keys()
            .filter(|url| present.contains(*url))
            .cloned()
            .collect();
        for url in returning {
            if let Some(reason) = self.skips.remove(&url) {
                skips.insert(url, reason);
            }
        }

        let leaving: Vec<FrameAlignment> = alignments
            .frames()
            .iter()
            .filter(|alignment| !present.contains(&alignment.frame))
            .cloned()
            .collect();
        for alignment in &leaving {
            self.alignments
                .insert(alignment.frame.clone(), alignment.clone());
        }
        alignments.remove(
            &leaving
                .iter()
                .map(|alignment| alignment.frame.clone())
                .collect(),
        );
        let returning: Vec<PathBuf> = self
            .alignments
            .keys()
            .filter(|url| present.contains(*url))
            .cloned()
            .collect();
        for url in returning {
            if let Some(alignment) = self.alignments.remove(&url) {
                alignments.record(&StackingEvent::Aligned(alignment));
            }
        }
    }

    /// Forgets the parked skip reasons; a new run starts without any.
    pub fn clear_skips(&mut self) {
        self.skips.clear();
    }

    /// Forgets the parked alignment results; a new run starts without any.
    pub fn clear_alignments(&mut self) {
        self.alignments.clear();
    }
}
