//! Port of the parts of `StackReferenceTests.swift` that do not need the frame analysis (SIDEREA-247): the role of a reference and
//! why a frame cannot be made one. Not ported, because they ask the analysis (`FrameProject.stackReference(assessments:)`,
//! `StackingPipeline.canBeReference/automaticReference`, `project.assessments(metrics:)`): theAutomaticReferenceIsTheBestScoredLight…,
//! aFrameTheUserChoseWinsOverTheBestScore, aChosenFrameNeedsNoMeasurement, withoutMeasurementsThereIsNoAutomaticReference (its
//! `role == nil` line is ported below), aChosenFrameThatLeftTheStack…, excludingTheBestLight…, aMarkedLightIsPassedOver…,
//! anotherSizeThanTheFirstLight…, theAutomaticChoiceComesFromTheBiggestFilter…, theChartMarksTheReferencePoint (chart),
//! choosingFromAnalyzeIsWhatTheStackStepReads… and choosingAReferenceChangesNothingElse… (the settings' `choosing(reference:)`); and the
//! app's texts (badge, VoiceOver line, blocker messages).

use std::collections::BTreeSet;
use std::path::PathBuf;

use stack_core::ImageMetadata;
use stack_stacking::frame_table::{FrameTableMetrics, ReferenceRole};
use stack_stacking::stack_reference::{ReferenceBlocker, StackReference};
use stack_stacking::{
    FrameGroup, FrameInfo, FrameProject, FrameTable, FrameTableInputs, FrameTableRow, MissingFrame,
    SessionFrame,
};

fn url(name: &str) -> PathBuf {
    PathBuf::from(format!("/frames/{name}.fits"))
}

fn frame(name: &str, minute: usize) -> SessionFrame {
    SessionFrame::new(
        url(name),
        FrameInfo {
            width: 100,
            height: 80,
            channel_count: 1,
            metadata: ImageMetadata {
                exposure_time: Some(180.0),
                filter: Some("CL".to_string()),
                date_obs: Some(format!("2026-04-20T22:{minute:02}:00")),
                ..ImageMetadata::default()
            },
        },
    )
}

fn measured() -> FrameTableMetrics {
    FrameTableMetrics {
        stars: 200,
        fwhm: Some(2.4),
        background: 0.05,
        roundness: Some(1.1),
    }
}

#[test]
fn the_role_names_who_chose_the_frame_and_is_none_without_one() {
    assert_eq!(
        StackReference::new(Some(url("l4")), false).role(),
        Some(ReferenceRole::Automatic)
    );
    assert_eq!(
        StackReference::new(Some(url("l2")), true).role(),
        Some(ReferenceRole::Manual)
    );
    assert_eq!(StackReference::new(None, false).role(), None);
    assert_eq!(
        StackReference::new(Some(url("l4")), false),
        StackReference {
            url: Some(url("l4")),
            is_manual: false
        }
    );
}

#[test]
fn the_menu_item_is_off_for_a_frame_that_cannot_be_the_reference_and_says_why() {
    let mut project = FrameProject::new("Reference");
    for index in 1..=6 {
        project
            .session
            .restore(frame(&format!("l{index}"), index), FrameGroup::Lights);
    }
    project
        .session
        .restore(frame("flat1", 0), FrameGroup::Flats);
    project
        .missing
        .push(MissingFrame::new(url("gone"), FrameGroup::Lights));
    project.set_excluded(&BTreeSet::from([url("l3")]), true);
    let mut inputs = FrameTableInputs::default();
    for index in [1, 2, 3, 4, 6] {
        inputs.metrics.insert(url(&format!("l{index}")), measured());
    }
    let all: Vec<FrameTableRow> = FrameTable::rows_of(&project, &inputs);
    let blocker = |name: &str| -> Option<ReferenceBlocker> {
        let row = all
            .iter()
            .find(|row| row.url == url(name))
            .unwrap_or_else(|| panic!("no row {name}"));
        ReferenceBlocker::of(row)
    };

    assert_eq!(blocker("l1"), None);
    assert_eq!(blocker("gone"), Some(ReferenceBlocker::Missing));
    assert_eq!(blocker("flat1"), Some(ReferenceBlocker::NotALight));
    assert_eq!(blocker("l3"), Some(ReferenceBlocker::Excluded));
    assert_eq!(blocker("l5"), Some(ReferenceBlocker::NotMeasured));
}

#[test]
fn a_light_of_an_excluded_session_is_blocked_like_an_excluded_one() {
    let mut project = FrameProject::new("Reference");
    project.session.restore(frame("l1", 1), FrameGroup::Lights);
    project.session.restore(frame("l2", 2), FrameGroup::Lights);
    let mut inputs = FrameTableInputs::default();
    inputs.metrics.insert(url("l1"), measured());
    inputs.metrics.insert(url("l2"), measured());
    // Both lights are of the one night, so excluding its session blocks both.
    project.set_session_excluded("night-2026-04-20", true);
    let all = FrameTable::rows_of(&project, &inputs);
    assert!(
        all.iter()
            .all(|row| ReferenceBlocker::of(row) == Some(ReferenceBlocker::Excluded))
    );
}
