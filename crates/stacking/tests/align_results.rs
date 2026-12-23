//! Port of `AlignmentResultsTests.swift` (SIDEREA-247). Not ported: `textsForTheApp`, `aRowIsReadWithItsColumnsAndItsTransform` and
//! `aRowWithoutMatchesIsReadWithoutATransform`, which check the app's texts (status words, the detail line, VoiceOver labels);
//! the Rust core delivers the numbers only.

use std::collections::BTreeSet;
use std::path::PathBuf;

use stack_core::SimilarityTransform;
use stack_stacking::alignment_report::{
    AlignmentGeometry, AlignmentResults, AlignmentStatus, FrameAlignment, ReferenceChoice,
};
use stack_stacking::log_text::LogText;
use stack_stacking::step::StackingEvent;

fn url(name: &str) -> PathBuf {
    PathBuf::from(format!("/frames/{name}.fits"))
}

fn aligned(name: &str, stars: usize, matched: usize) -> FrameAlignment {
    FrameAlignment::new(
        url(name),
        stars,
        Some(matched),
        Some(AlignmentGeometry {
            shift_x: 12.46,
            shift_y: -3.1,
            rotation: 0.2134,
            scale: 1.00021,
        }),
        AlignmentStatus::Aligned,
    )
}

fn detected(name: &str, stars: usize) -> StackingEvent {
    StackingEvent::StarsDetected {
        frame: url(name),
        stars,
    }
}

#[test]
fn collects_the_frames_in_the_order_they_were_first_heard_of() {
    let mut results = AlignmentResults::new();
    results.record(&detected("b", 90));
    results.record(&detected("a", 95));
    results.record(&StackingEvent::Aligned(aligned("a", 100, 40)));
    results.record(&StackingEvent::ReferenceChosen {
        frame: url("a"),
        stars: 95,
        fwhm: 3.1,
    });
    results.record(&StackingEvent::Message(LogText::new("ignored")));

    let order: Vec<&PathBuf> = results.frames().iter().map(|frame| &frame.frame).collect();
    assert_eq!(order, vec![&url("b"), &url("a")]);
    assert_eq!(
        results.get(&url("b")).map(|frame| frame.status),
        Some(AlignmentStatus::Detected)
    );
    assert_eq!(
        results.get(&url("a")).map(|frame| frame.status),
        Some(AlignmentStatus::Aligned)
    );
    assert_eq!(
        results.reference(),
        Some(&ReferenceChoice {
            frame: url("a"),
            stars: 95,
            fwhm: 3.1
        })
    );
    assert!(results.get(&url("c")).is_none());
}

#[test]
fn a_star_count_never_replaces_the_result_of_the_matching() {
    let mut results = AlignmentResults::new();
    results.record(&StackingEvent::Aligned(aligned("a", 100, 40)));
    results.record(&detected("a", 7));
    assert_eq!(results.get(&url("a")).map(|frame| frame.stars), Some(100));

    results.record(&detected("b", 5));
    results.record(&detected("b", 6));
    assert_eq!(results.get(&url("b")).map(|frame| frame.stars), Some(6));
}

#[test]
fn removing_frames_keeps_the_others_findable() {
    let mut results = AlignmentResults::new();
    for name in ["a", "b", "c"] {
        results.record(&StackingEvent::Aligned(aligned(name, 100, 40)));
    }

    results.remove(&BTreeSet::from([url("a"), url("zzz")]));

    let order: Vec<&PathBuf> = results.frames().iter().map(|frame| &frame.frame).collect();
    assert_eq!(order, vec![&url("b"), &url("c")]);
    assert_eq!(
        results.get(&url("c")).map(|frame| frame.frame.clone()),
        Some(url("c"))
    );
    assert!(results.get(&url("a")).is_none());
}

#[test]
fn the_geometry_is_the_movement_of_the_image_center() {
    // A pure rotation about the corner (0, 0) moves the center of a 101 x 101 frame, which a corner shift would hide.
    let rotated = AlignmentGeometry::new(
        &SimilarityTransform {
            rotation: std::f64::consts::FRAC_PI_2,
            ..SimilarityTransform::IDENTITY
        },
        101,
        101,
    );
    assert!((rotated.shift_x - -100.0).abs() < 1e-9 && rotated.shift_y.abs() < 1e-9);
    assert!((rotated.rotation - 90.0).abs() < 1e-9 && rotated.scale == 1.0);
    let shifted = AlignmentGeometry::new(
        &SimilarityTransform {
            tx: 4.0,
            ty: -2.0,
            ..SimilarityTransform::IDENTITY
        },
        101,
        101,
    );
    assert_eq!(
        shifted,
        AlignmentGeometry {
            shift_x: 4.0,
            shift_y: -2.0,
            rotation: 0.0,
            scale: 1.0
        }
    );
}
