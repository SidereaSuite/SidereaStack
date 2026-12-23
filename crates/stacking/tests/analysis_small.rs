//! Swift: `FrameReviewTests`, `AnalysisPresumptionTests`, `ParkedFrameNotesTests`, `UndoHistoryTests` (SIDEREA-254).

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use common::TempDir;
use stack_core::{BayerPattern, ImageBuffer};
use stack_io::{ImageFileError, ImageFormatRegistry};
use stack_stacking::alignment_report::{AlignmentResults, AlignmentStatus, FrameAlignment};
use stack_stacking::step::StackingEvent;
use stack_stacking::{
    AnalysisPresumption, FrameAnalysisOutcome, FrameAnalysisStore, FrameReview, ParkedFrameNotes,
    UndoHistory,
};

// MARK: FrameReview

#[test]
fn step_wraps_around_and_skips_excluded_frames() {
    let none = BTreeSet::new();
    assert_eq!(FrameReview::step(4, 1, 5, &none), 0);
    assert_eq!(FrameReview::step(0, -1, 5, &none), 4);
    assert_eq!(FrameReview::step(0, 1, 5, &BTreeSet::from([1, 2])), 3);
    assert_eq!(FrameReview::step(3, -1, 5, &BTreeSet::from([1, 2])), 0);
    // Everything else excluded: it stays where it is.
    assert_eq!(FrameReview::step(2, 1, 3, &BTreeSet::from([0, 1])), 2);
    assert_eq!(FrameReview::step(0, 1, 0, &none), 0);
}

#[test]
fn a_mosaic_larger_than_the_preview_shrinks_with_its_aspect_ratio_and_is_debayered() {
    let mut mosaic = ImageBuffer::filled(400, 300, 1, 0.2).unwrap();
    mosaic.metadata.bayer_pattern = Some(BayerPattern::Rggb);
    let preview = FrameReview::make_preview(&mosaic, 100).unwrap();
    assert_eq!(preview.channel_count(), 3);
    assert_eq!((preview.width(), preview.height()), (100, 75));
}

#[test]
fn reading_a_file_of_an_unknown_type_fails_with_unsupported_format() {
    let error = FrameReview::read(
        Path::new("/tmp/frame.xyz"),
        &ImageFormatRegistry::raw_sensor(),
    )
    .unwrap_err();
    assert_eq!(error, ImageFileError::UnsupportedFormat("xyz".into()));
}

// MARK: AnalysisPresumption

fn outcome() -> FrameAnalysisOutcome {
    FrameAnalysisOutcome::Failed("unreadable".into())
}

/// A project folder with three lights and a store in its `cache/analysis`.
fn fixture() -> (TempDir, Vec<PathBuf>, FrameAnalysisStore) {
    let root = TempDir::new();
    let lights: Vec<PathBuf> = (0..3)
        .map(|i| root.join(&format!("light-{i}.fits")))
        .collect();
    for light in &lights {
        fs::write(light, [0u8; 4]).unwrap();
    }
    let store = FrameAnalysisStore::new(root.join("cache/analysis"));
    (root, lights, store)
}

#[test]
fn while_the_records_are_read_the_lights_with_a_record_count_as_analyzed() {
    let (_root, lights, store) = fixture();
    store.save(&outcome(), &lights[0], None).unwrap();
    store.save(&outcome(), &lights[1], None).unwrap();
    let mut presumption = AnalysisPresumption::new();

    presumption.start_reading(&store, &lights);

    assert_eq!(
        presumption.analyzed([]),
        BTreeSet::from([lights[0].clone(), lights[1].clone()])
    );
    // A light measured meanwhile counts too.
    assert_eq!(
        presumption.analyzed([lights[2].clone()]),
        lights.iter().cloned().collect()
    );
}

#[test]
fn once_the_records_are_read_only_the_outcomes_count() {
    let (_root, lights, store) = fixture();
    store.save(&outcome(), &lights[0], None).unwrap();
    let mut presumption = AnalysisPresumption::new();
    presumption.start_reading(&store, &lights);

    presumption.finish_reading();

    assert!(presumption.presumed().is_none());
    assert!(presumption.analyzed([]).is_empty());
    assert_eq!(
        presumption.analyzed([lights[1].clone()]),
        BTreeSet::from([lights[1].clone()])
    );
}

#[test]
fn a_changed_bayer_override_stops_the_presumption() {
    let (_root, lights, store) = fixture();
    store.save(&outcome(), &lights[0], None).unwrap();
    let mut presumption = AnalysisPresumption::new();
    presumption.start_reading(&store, &lights);

    presumption.bayer_override_changed();

    assert!(presumption.presumed().is_none());
    assert!(presumption.analyzed([]).is_empty());
}

#[test]
fn a_record_that_is_no_longer_valid_is_presumed_until_the_read_says_otherwise() {
    // The cheap check only looks for the file: a light that changed on disk, or a record of another Bayer override, is presumed
    // analyzed while the read runs, and the read then finds no outcome for it.
    let (_root, lights, store) = fixture();
    store.save(&outcome(), &lights[0], None).unwrap();
    store
        .save(&outcome(), &lights[1], Some(BayerPattern::Rggb))
        .unwrap();
    fs::write(&lights[0], [0u8; 9]).unwrap();

    let with_record: BTreeSet<PathBuf> = store.lights_with_record(&lights);
    assert_eq!(
        with_record,
        BTreeSet::from([lights[0].clone(), lights[1].clone()])
    );
    assert!(store.outcomes(&lights, None).is_empty());
    let mut presumption = AnalysisPresumption::new();
    presumption.start_reading(&store, &lights);
    let read: Vec<PathBuf> = store.outcomes(&lights, None).into_keys().collect();
    assert_eq!(presumption.analyzed(read.clone()), with_record);
    presumption.finish_reading();
    assert!(presumption.analyzed(read).is_empty());
}

// MARK: ParkedFrameNotes

fn url(name: &str) -> PathBuf {
    PathBuf::from(format!("/frames/{name}.fits"))
}

fn aligned(name: &str) -> FrameAlignment {
    FrameAlignment::new(url(name), 100, Some(40), None, AlignmentStatus::Aligned)
}

fn present(names: &[&str]) -> BTreeSet<PathBuf> {
    names.iter().map(|name| url(name)).collect()
}

fn skips_of(entries: &[(&str, &str)]) -> BTreeMap<PathBuf, String> {
    entries
        .iter()
        .map(|(name, reason)| (url(name), (*reason).to_string()))
        .collect()
}

#[test]
fn removed_frames_come_back_with_their_skip_reason_and_alignment() {
    let mut notes = ParkedFrameNotes::new();
    let mut skips = skips_of(&[("a", "Too few stars"), ("b", "Trailed")]);
    let mut alignments = AlignmentResults::new();
    alignments.record(&StackingEvent::Aligned(aligned("a")));
    alignments.record(&StackingEvent::Aligned(aligned("b")));

    // Remove "a": its notes leave the live state but are not lost.
    notes.reconcile(&present(&["b"]), &mut skips, &mut alignments);
    assert_eq!(skips, skips_of(&[("b", "Trailed")]));
    assert_eq!(
        alignments
            .frames()
            .iter()
            .map(|f| f.frame.clone())
            .collect::<Vec<_>>(),
        vec![url("b")]
    );

    // Undo: "a" is back.
    notes.reconcile(&present(&["a", "b"]), &mut skips, &mut alignments);
    assert_eq!(skips, skips_of(&[("a", "Too few stars"), ("b", "Trailed")]));
    assert_eq!(alignments.get(&url("a")), Some(&aligned("a")));
    assert_eq!(alignments.get(&url("b")), Some(&aligned("b")));
}

#[test]
fn redo_takes_the_notes_out_again() {
    let mut notes = ParkedFrameNotes::new();
    let mut skips = skips_of(&[("a", "Too few stars")]);
    let mut alignments = AlignmentResults::new();
    alignments.record(&StackingEvent::Aligned(aligned("a")));

    notes.reconcile(&present(&[]), &mut skips, &mut alignments);
    notes.reconcile(&present(&["a"]), &mut skips, &mut alignments);
    notes.reconcile(&present(&[]), &mut skips, &mut alignments);

    assert!(skips.is_empty());
    assert!(alignments.frames().is_empty());
    assert_eq!(notes.skips(), &skips_of(&[("a", "Too few stars")]));
    assert_eq!(
        notes.alignments(),
        &BTreeMap::from([(url("a"), aligned("a"))])
    );
}

#[test]
fn a_new_run_forgets_the_parked_notes() {
    let mut notes = ParkedFrameNotes::new();
    let mut skips = skips_of(&[("a", "Too few stars")]);
    let mut alignments = AlignmentResults::new();
    alignments.record(&StackingEvent::Aligned(aligned("a")));
    notes.reconcile(&present(&[]), &mut skips, &mut alignments);

    notes.clear_skips();
    notes.clear_alignments();
    notes.reconcile(&present(&["a"]), &mut skips, &mut alignments);

    assert!(skips.is_empty());
    assert!(alignments.frames().is_empty());
}

// MARK: UndoHistory

#[test]
fn undo_returns_the_value_from_before_the_edit_and_names_it() {
    let mut history = UndoHistory::<i32>::new();
    history.record("Exclude Frames", 1);

    assert!(history.can_undo());
    assert_eq!(history.undo_name(), Some("Exclude Frames"));
    assert_eq!(history.undo(2), Some(1));
    assert!(!history.can_undo());
}

#[test]
fn undo_names_list_the_undoable_edits_oldest_first_and_follow_undo_and_redo() {
    let mut history = UndoHistory::<i32>::new();
    history.record("First", 0);
    history.record("Second", 1);
    assert_eq!(history.undo_names(), vec!["First", "Second"]);

    history.undo(2);
    assert_eq!(history.undo_names(), vec!["First"]);

    history.redo(1);
    assert_eq!(history.undo_names(), vec!["First", "Second"]);

    history.clear();
    assert!(history.undo_names().is_empty());
}

#[test]
fn nothing_to_undo_or_redo_returns_none() {
    let mut history = UndoHistory::<i32>::new();

    assert_eq!(history.undo(1), None);
    assert_eq!(history.redo(1), None);
    assert_eq!(history.undo_name(), None);
    assert_eq!(history.redo_name(), None);
}

#[test]
fn redo_puts_back_the_value_the_undo_replaced() {
    let mut history = UndoHistory::<i32>::new();
    history.record("Move Frames", 1);

    assert_eq!(history.undo(2), Some(1));
    assert!(history.can_redo());
    assert_eq!(history.redo_name(), Some("Move Frames"));
    assert_eq!(history.redo(1), Some(2));
    assert!(history.can_undo());
    assert!(!history.can_redo());
    assert_eq!(history.undo_name(), Some("Move Frames"));
}

#[test]
fn undo_walks_back_through_edits_newest_first() {
    let mut history = UndoHistory::<i32>::new();
    history.record("First", 0);
    history.record("Second", 1);
    history.record("Third", 2);

    assert_eq!(history.undo_name(), Some("Third"));
    assert_eq!(history.undo(3), Some(2));
    assert_eq!(history.undo_name(), Some("Second"));
    assert_eq!(history.undo(2), Some(1));
    assert_eq!(history.undo_name(), Some("First"));
    assert_eq!(history.undo(1), Some(0));
    assert_eq!(history.undo(0), None);
}

#[test]
fn a_new_edit_ends_what_could_be_redone() {
    let mut history = UndoHistory::<i32>::new();
    history.record("First", 0);
    history.undo(1);
    assert!(history.can_redo());

    history.record("Other", 0);

    assert!(!history.can_redo());
    assert_eq!(history.redo(0), None);
}

#[test]
fn keeps_only_the_newest_edits_up_to_the_limit() {
    let mut history = UndoHistory::<i32>::with_limit(2);
    history.record("A", 0);
    history.record("B", 1);
    history.record("C", 2);

    assert_eq!(history.undo(3), Some(2));
    assert_eq!(history.undo(2), Some(1));
    assert_eq!(history.undo(1), None);
}

#[test]
fn clear_forgets_undo_and_redo() {
    let mut history = UndoHistory::<i32>::new();
    history.record("A", 0);
    history.record("B", 1);
    history.undo(2);

    history.clear();

    assert!(!history.can_undo());
    assert!(!history.can_redo());
    assert_eq!(history.undo_name(), None);
}

#[test]
fn a_limit_below_one_still_keeps_the_newest_edit() {
    let mut history = UndoHistory::<i32>::with_limit(0);
    history.record("A", 0);

    assert_eq!(history.limit(), 1);
    assert_eq!(history.undo(1), Some(0));
}
