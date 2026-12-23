//! Swift: `MasterChoiceTests` (SIDEREA-246). Not ported: `MasterChoiceStatusTests`, `MasterSourceSummaryTests`, `MasterPanelRowTests`
//! (their types `MasterChoiceStatus`, `MasterSourceSummary` and `MasterPanelRow` belong to `MasterChoiceStatus.swift`, not to the
//! master files of this ticket; the matrix of `calibration_matrix.rs` has the accepted state of the panel row). In
//! `suggestionsComparePerSlot...` the slot titles ("Dark 60 s") are replaced by the slots themselves: `MasterSlot` has no title here.

mod common;
mod masters_support;

use std::collections::BTreeMap;
use std::path::PathBuf;

use common::{FrameSpec, TempDir, add_frames, paths, write_frame};
use masters_support::MasterFile;
use serde_json::Value;
use stack_core::{BayerPattern, FrameType, ImageMetadata};
use stack_stacking::time::Zone;
use stack_stacking::{
    FrameGroup, FrameInfo, FrameProject, MasterChoice, MasterEntry, MasterKind, MasterLibrary,
    MasterSlot, NoBookmarks, PremadeMasters, ProjectFolder, SessionFrame,
};

/// A master entry: gain 100, -10 °C, 4 x 4, mono, the filter L for a flat only, created 1 000 000 s.
fn entry(
    kind: MasterKind,
    id: &str,
    exposure: Option<f64>,
    bias_subtracted: bool,
    filter: &str,
    gain: f64,
) -> MasterEntry {
    let mut master = MasterEntry::new(id, kind);
    master.gain = Some(gain);
    master.temperature = Some(-10.0);
    master.exposure_time = exposure;
    master.width = 4;
    master.height = 4;
    master.filter = (kind == MasterKind::Flat).then(|| filter.to_string());
    master.is_bias_subtracted = bias_subtracted;
    master.created_at = 1_000_000;
    master
}

fn simple(kind: MasterKind, id: &str) -> MasterEntry {
    entry(kind, id, Some(120.0), false, "L", 100.0)
}

fn slot(kind: MasterKind, label: Option<&str>) -> MasterSlot {
    MasterSlot::new(kind, label, None)
}

fn utc() -> Zone {
    Zone::utc()
}

fn frame_spec(frame_type: FrameType) -> FrameSpec {
    let mut spec = FrameSpec::new(Some(frame_type))
        .exposure(120.0)
        .gain(100.0)
        .temperature(-10.0)
        .size(4, 4)
        .bayer(BayerPattern::Rggb);
    if matches!(frame_type, FrameType::Flat | FrameType::Light) {
        spec = spec.filter("L");
    }
    spec
}

fn write_master(directory: &TempDir, name: &str, frame_type: FrameType) -> PathBuf {
    MasterFile::new(frame_type).write(directory.path(), name)
}

/// A project with one light plus frames of the given extra types (`extra0.fits`, ...).
fn project_in(root: &TempDir, extra: &[FrameType]) -> FrameProject {
    let mut project = FrameProject::new("Choices");
    let mut files = vec![write_frame(
        root.path(),
        "light.fits",
        &frame_spec(FrameType::Light),
    )];
    for (index, frame_type) in extra.iter().enumerate() {
        files.push(write_frame(
            root.path(),
            &format!("extra{index}.fits"),
            &frame_spec(*frame_type),
        ));
    }
    add_frames(&mut project.session, &files);
    project
}

#[test]
fn accepting_and_declining_are_remembered_per_kind() {
    let mut project = FrameProject::new("Choices");
    assert!(project.master_choices.is_empty());

    let dark = slot(MasterKind::Dark, None);
    let flat = slot(MasterKind::Flat, None);
    project.accept(&simple(MasterKind::Dark, "dark-1"), &dark);
    project.decline_master(&flat);
    assert_eq!(
        project.master_choices,
        BTreeMap::from([
            (dark.clone(), MasterChoice::Accepted("dark-1".into())),
            (flat.clone(), MasterChoice::Declined),
        ])
    );

    // Accepting another master for the same slot replaces the first; resetting makes a slot undecided again.
    project.accept(&simple(MasterKind::Dark, "dark-2"), &dark);
    project.reset_master_choice(&flat);
    assert_eq!(
        project.master_choices,
        BTreeMap::from([(dark, MasterChoice::Accepted("dark-2".into()))])
    );
}

#[test]
fn suggestions_cover_bias_dark_and_flat_in_that_order_and_carry_the_projects_choice() {
    let root = TempDir::new();
    let mut project = project_in(&root, &[]);
    let masters = [
        simple(MasterKind::Bias, "bias"),
        simple(MasterKind::Dark, "dark"),
        simple(MasterKind::Flat, "flat"),
    ];

    let fresh = project.master_suggestions(&masters);
    assert_eq!(
        fresh.iter().map(|found| found.kind()).collect::<Vec<_>>(),
        vec![MasterKind::Bias, MasterKind::Dark, MasterKind::Flat]
    );
    assert_eq!(
        fresh
            .iter()
            .map(|found| found.proposal().map(|proposal| proposal.entry.id.as_str()))
            .collect::<Vec<_>>(),
        vec![Some("bias"), Some("dark"), Some("flat")]
    );

    // The light is a 120 s exposure through filter L: those are what tells its dark and flat apart.
    project.accept(&masters[1], &slot(MasterKind::Dark, Some("120")));
    project.decline_master(&slot(MasterKind::Flat, Some("L")));
    let decided = project.master_suggestions(&masters);
    assert_eq!(decided.len(), 3);
    assert_eq!(
        decided
            .iter()
            .map(|found| found.proposal().map(|proposal| proposal.entry.id.as_str()))
            .collect::<Vec<_>>(),
        vec![Some("bias"), None, None]
    );
    assert_eq!(
        decided[1].choice,
        Some(MasterChoice::Accepted("dark".into()))
    );
    assert_eq!(
        decided[1].assigned.as_ref().map(|found| found.fits()),
        Some(true)
    );
    assert_eq!(decided[2].choice, Some(MasterChoice::Declined));
}

#[test]
fn a_bias_master_or_bias_frames_let_a_dark_with_the_bias_removed_fit() {
    let root = TempDir::new();
    let masters = [
        simple(MasterKind::Bias, "bias"),
        entry(MasterKind::Dark, "dark", Some(60.0), true, "L", 100.0),
    ];
    let dark_proposal = |project: &FrameProject| -> Option<String> {
        project
            .master_suggestions(&masters)
            .into_iter()
            .find(|found| found.kind() == MasterKind::Dark)
            .and_then(|found| found.proposal().map(|proposal| proposal.entry.id.clone()))
    };

    // A proposed bias does not count yet: the dark waits for the decision.
    let mut project = project_in(&root, &[]);
    assert_eq!(dark_proposal(&project), None);
    project.accept(&masters[0], &slot(MasterKind::Bias, None));
    assert_eq!(dark_proposal(&project).as_deref(), Some("dark"));
    project.decline_master(&slot(MasterKind::Bias, None));
    assert_eq!(dark_proposal(&project), None);

    // Bias frames of the project itself do.
    let with_bias = TempDir::new();
    assert_eq!(
        dark_proposal(&project_in(&with_bias, &[FrameType::Bias])).as_deref(),
        Some("dark")
    );
}

#[test]
fn excluded_frames_do_not_count_for_the_suggestions() {
    let root = TempDir::new();
    let masters = [
        simple(MasterKind::Bias, "bias"),
        entry(MasterKind::Dark, "dark", Some(60.0), true, "L", 100.0),
    ];

    // Excluded bias frames do not let a dark with the bias removed fit.
    let mut with_bias = project_in(&root, &[FrameType::Bias]);
    with_bias.set_excluded(&paths(&[root.join("extra0.fits")]), true);
    let dark = with_bias
        .master_suggestions(&masters)
        .into_iter()
        .find(|found| found.kind() == MasterKind::Dark)
        .expect("a dark suggestion");
    assert!(dark.proposal().is_none());

    // Without a light that is stacked there is nothing to match against.
    let other = TempDir::new();
    let mut only_excluded = project_in(&other, &[]);
    only_excluded.set_excluded(&paths(&[other.join("light.fits")]), true);
    assert!(only_excluded.master_suggestions(&masters).is_empty());
}

#[test]
fn the_dark_slots_and_their_proposal_follow_the_lights_that_are_still_stacked() {
    let root = TempDir::new();
    // Two lights of different exposure; leaving the 120 s one out leaves only the 60 s dark to find.
    let lights: Vec<PathBuf> = [60.0, 120.0]
        .iter()
        .map(|exposure| {
            write_frame(
                root.path(),
                &format!("light-{}.fits", *exposure as i64),
                &frame_spec(FrameType::Light).exposure(*exposure),
            )
        })
        .collect();
    let mut project = FrameProject::new("Mixed");
    add_frames(&mut project.session, &lights);
    let masters = [
        entry(MasterKind::Dark, "dark-60", Some(60.0), false, "L", 100.0),
        entry(MasterKind::Dark, "dark-120", Some(120.0), false, "L", 100.0),
    ];
    let dark_labels = |project: &FrameProject| -> Vec<Option<String>> {
        project
            .master_slots()
            .into_iter()
            .filter(|found| found.kind == MasterKind::Dark)
            .map(|found| found.label)
            .collect()
    };
    assert_eq!(
        dark_labels(&project),
        vec![Some("60".to_string()), Some("120".to_string())]
    );

    project.set_excluded(&paths(&[lights[1].clone()]), true);

    assert_eq!(dark_labels(&project), vec![Some("60".to_string())]);
    let dark = project
        .master_suggestions(&masters)
        .into_iter()
        .find(|found| found.kind() == MasterKind::Dark)
        .expect("a dark suggestion");
    assert_eq!(
        dark.proposal().map(|found| found.entry.id.as_str()),
        Some("dark-60")
    );
}

#[test]
fn the_matching_reference_comes_from_the_stacked_lights_only() {
    let root = TempDir::new();
    // Same exposure, different gain: with both lights the reference gain is 100, without the first it is 200.
    let lights: Vec<PathBuf> = [100.0, 200.0]
        .iter()
        .map(|gain| {
            write_frame(
                root.path(),
                &format!("light-gain{}.fits", *gain as i64),
                &frame_spec(FrameType::Light).gain(*gain),
            )
        })
        .collect();
    let mut project = FrameProject::new("Gain");
    add_frames(&mut project.session, &lights);
    let dark = entry(
        MasterKind::Dark,
        "dark-gain200",
        Some(120.0),
        false,
        "L",
        200.0,
    );
    let proposal = |project: &FrameProject| {
        project
            .master_suggestions(std::slice::from_ref(&dark))
            .into_iter()
            .find(|found| found.kind() == MasterKind::Dark)
            .expect("a dark suggestion")
            .proposal()
            .map(|found| found.entry.id.clone())
    };
    assert_eq!(proposal(&project), None);

    project.set_excluded(&paths(&[lights[0].clone()]), true);

    assert_eq!(proposal(&project).as_deref(), Some("dark-gain200"));
}

#[test]
fn the_choices_survive_the_project_file() {
    let root = TempDir::new();
    let mut project = project_in(&root, &[]);
    project.accept(
        &simple(MasterKind::Dark, "dark-1"),
        &slot(MasterKind::Dark, None),
    );
    project.decline_master(&slot(MasterKind::Flat, None));

    let folder = ProjectFolder::new(root.join("Choices"));
    project.write(&folder, &NoBookmarks).unwrap();
    let loaded = FrameProject::open(&folder, &NoBookmarks, &utc()).unwrap();
    assert_eq!(
        loaded.master_choices,
        BTreeMap::from([
            (
                slot(MasterKind::Dark, None),
                MasterChoice::Accepted("dark-1".into())
            ),
            (slot(MasterKind::Flat, None), MasterChoice::Declined),
        ])
    );
    assert_eq!(loaded, project);

    // Additive: the file format stays at version 1.
    let json: Value = common::read_json(&folder.manifest_url());
    assert_eq!(json["version"], 1);
    assert!(json.get("masterChoices").is_some());
}

#[test]
fn a_file_without_choices_still_loads_as_undecided() {
    let old = br#"{"version": 1, "name": "Old", "frames": []}"#;
    let loaded = FrameProject::decode(old, &NoBookmarks, &utc()).unwrap();
    assert_eq!(loaded.name, "Old");
    assert!(loaded.master_choices.is_empty());
}

#[test]
fn a_kind_this_version_does_not_know_is_dropped_and_the_known_ones_stay() {
    let manifest = br#"
        {"version": 1, "name": "Mixed", "frames": [], "masterChoices": [
            {"kind": "flat", "master": "flat-1"},
            {"kind": "sigma", "master": "sigma-1"},
            {"kind": "dark"}
        ]}"#;

    let loaded = FrameProject::decode(manifest, &NoBookmarks, &utc()).unwrap();

    assert_eq!(
        loaded.master_choices,
        BTreeMap::from([
            (
                slot(MasterKind::Flat, None),
                MasterChoice::Accepted("flat-1".into())
            ),
            (slot(MasterKind::Dark, None), MasterChoice::Declined),
        ])
    );
}

#[test]
fn a_project_without_choices_writes_no_choices_field() {
    let data = FrameProject::new("Plain").encoded(&NoBookmarks).unwrap();
    let json: Value = serde_json::from_slice(&data).unwrap();
    assert!(json.get("masterChoices").is_none());
}

#[test]
fn premade_masters_are_the_library_files_of_the_accepted_masters_only() {
    let root = TempDir::new();
    let library = MasterLibrary::new(root.join("Masters"));
    let bias = library
        .add(&write_master(&root, "bias.fits", FrameType::Bias), None)
        .unwrap();
    let dark = library
        .add(&write_master(&root, "dark.fits", FrameType::Dark), None)
        .unwrap();
    let flat = library
        .add(&write_master(&root, "flat.fits", FrameType::Flat), None)
        .unwrap();

    let mut project = FrameProject::new("Premade");
    assert!(project.premade_masters(&library, None).unwrap().is_empty());

    project.accept(&dark, &slot(MasterKind::Dark, None));
    project.decline_master(&slot(MasterKind::Flat, None));
    let premade = project.premade_masters(&library, None).unwrap();
    assert_eq!(
        premade,
        PremadeMasters::of_kinds(None, Some(library.url_for(&dark)), None)
    );

    // Accepted, each kind brings its own library file.
    project.accept(&bias, &slot(MasterKind::Bias, None));
    project.accept(&flat, &slot(MasterKind::Flat, None));
    assert_eq!(
        project.premade_masters(&library, None).unwrap(),
        PremadeMasters::of_kinds(
            Some(library.url_for(&bias)),
            Some(library.url_for(&dark)),
            Some(library.url_for(&flat))
        )
    );

    // A master that left the library is not assigned any more; the others stay.
    library.remove(&bias.id).unwrap();
    assert_eq!(
        project.premade_masters(&library, None).unwrap(),
        PremadeMasters::of_kinds(
            None,
            Some(library.url_for(&dark)),
            Some(library.url_for(&flat))
        )
    );
}

// MARK: One decision per slot

/// A project whose lights have these filters and exposure times, from headers alone.
fn lights_project(lights: &[(Option<&str>, f64)]) -> FrameProject {
    let mut project = FrameProject::new("Slots");
    for (index, (filter, exposure)) in lights.iter().enumerate() {
        project.session.restore(
            SessionFrame::new(
                PathBuf::from(format!("/frames/l{index}.fits")),
                FrameInfo {
                    width: 4,
                    height: 4,
                    channel_count: 1,
                    metadata: ImageMetadata {
                        bayer_pattern: Some(BayerPattern::Rggb),
                        exposure_time: Some(*exposure),
                        frame_type: Some(FrameType::Light),
                        gain: Some(100.0),
                        sensor_temperature: Some(-10.0),
                        filter: filter.map(str::to_string),
                        ..ImageMetadata::default()
                    },
                },
            ),
            FrameGroup::Lights,
        );
    }
    project
}

fn flat_entry(id: &str, filter: &str) -> MasterEntry {
    entry(MasterKind::Flat, id, Some(120.0), false, filter, 100.0)
}

#[test]
fn the_slots_are_the_bias_a_dark_per_exposure_time_and_a_flat_per_filter_of_the_lights() {
    let project = lights_project(&[
        (Some("DB"), 180.0),
        (Some("CL"), 60.0),
        (Some("CL"), 180.0),
        (Some("db"), 60.0),
    ]);

    assert_eq!(
        project.master_slots(),
        vec![
            slot(MasterKind::Bias, None),
            slot(MasterKind::Dark, Some("60")),
            slot(MasterKind::Dark, Some("180")),
            slot(MasterKind::Flat, Some("CL")),
            slot(MasterKind::Flat, Some("DB")),
        ]
    );
    // Without lights nothing tells the sets apart: the three kinds.
    assert_eq!(
        FrameProject::new("Empty").master_slots(),
        vec![
            slot(MasterKind::Bias, None),
            slot(MasterKind::Dark, None),
            slot(MasterKind::Flat, None)
        ]
    );
}

#[test]
fn each_slot_has_its_own_decision() {
    let mut project = lights_project(&[(Some("CL"), 60.0), (Some("DB"), 180.0)]);
    let clear = slot(MasterKind::Flat, Some("CL"));
    let blue = slot(MasterKind::Flat, Some("DB"));

    project.accept(&flat_entry("flat-cl", "CL"), &clear);
    project.decline_master(&blue);

    assert_eq!(
        project.master_choice(&clear),
        Some(MasterChoice::Accepted("flat-cl".into()))
    );
    assert_eq!(project.master_choice(&blue), Some(MasterChoice::Declined));
    assert_eq!(
        project.master_choice(&slot(MasterKind::Dark, Some("60"))),
        None
    );

    project.reset_master_choice(&blue);
    assert_eq!(project.master_choice(&blue), None);
    assert_eq!(
        project.master_choices,
        BTreeMap::from([(clear, MasterChoice::Accepted("flat-cl".into()))])
    );
}

#[test]
fn the_accepted_slots_are_the_ones_a_master_was_chosen_for() {
    let mut project = lights_project(&[(Some("CL"), 60.0), (Some("DB"), 180.0)]);
    let clear = slot(MasterKind::Flat, Some("CL"));
    let blue = slot(MasterKind::Flat, Some("DB"));
    let dark60 = slot(MasterKind::Dark, Some("60"));
    assert!(project.accepted_master_slots().is_empty());

    project.accept(&flat_entry("flat-cl", "CL"), &clear);
    project.decline_master(&blue);
    // Declined and undecided slots are built from the frames.
    assert_eq!(
        project.accepted_master_slots(),
        [clear.clone()].into_iter().collect()
    );

    project.accept(
        &entry(MasterKind::Dark, "dark-60", Some(60.0), false, "L", 100.0),
        &dark60,
    );
    assert_eq!(
        project.accepted_master_slots(),
        [clear.clone(), dark60.clone()].into_iter().collect()
    );

    // A slot of excluded lights is no slot of the stack any more, whatever was chosen for it.
    project.accept(&flat_entry("flat-db", "DB"), &blue);
    assert_eq!(
        project.accepted_master_slots(),
        [clear.clone(), blue, dark60.clone()].into_iter().collect()
    );
    project.excluded.insert(PathBuf::from("/frames/l1.fits"));
    assert_eq!(
        project.accepted_master_slots(),
        [clear, dark60].into_iter().collect()
    );
}

#[test]
fn deleting_a_master_takes_it_out_of_every_slot_that_used_it() {
    let mut project = lights_project(&[(Some("CL"), 60.0), (Some("DB"), 180.0)]);
    let shared = simple(MasterKind::Flat, "flat-any");
    project.accept(&shared, &slot(MasterKind::Flat, Some("CL")));
    project.accept(&shared, &slot(MasterKind::Flat, Some("DB")));
    project.accept(
        &simple(MasterKind::Flat, "flat-other"),
        &slot(MasterKind::Dark, Some("60")),
    );

    project.reset_master_choices_using(&shared);

    assert_eq!(
        project.master_choices,
        BTreeMap::from([(
            slot(MasterKind::Dark, Some("60")),
            MasterChoice::Accepted("flat-other".into())
        )])
    );
}

#[test]
fn a_choice_of_an_older_file_counts_for_the_only_set_of_its_kind() {
    let manifest = br#"
        {"version": 1, "name": "Old", "frames": [], "masterChoices": [
            {"kind": "flat", "master": "flat-1"}, {"kind": "dark"}
        ]}"#;
    let mut project = FrameProject::decode(manifest, &NoBookmarks, &utc()).unwrap();
    project.session = lights_project(&[(Some("CL"), 60.0)]).session;

    // One filter, one exposure time: the old decisions apply to them.
    assert_eq!(
        project.master_choice(&slot(MasterKind::Flat, Some("CL"))),
        Some(MasterChoice::Accepted("flat-1".into()))
    );
    assert_eq!(
        project.master_choice(&slot(MasterKind::Dark, Some("60"))),
        Some(MasterChoice::Declined)
    );
    assert_eq!(project.master_choice(&slot(MasterKind::Bias, None)), None);

    // A second filter makes it ambiguous: neither gets the old decision, the darks still do.
    project.session = lights_project(&[(Some("CL"), 60.0), (Some("DB"), 60.0)]).session;
    assert_eq!(
        project.master_choice(&slot(MasterKind::Flat, Some("CL"))),
        None
    );
    assert_eq!(
        project.master_choice(&slot(MasterKind::Flat, Some("DB"))),
        None
    );
    assert_eq!(
        project.master_choice(&slot(MasterKind::Dark, Some("60"))),
        Some(MasterChoice::Declined)
    );
}

#[test]
fn a_new_decision_replaces_the_old_kind_wide_one() {
    let manifest = br#"{"version": 1, "name": "Old", "frames": [], "masterChoices": [{"kind": "flat", "master": "flat-1"}]}"#;
    let mut project = FrameProject::decode(manifest, &NoBookmarks, &utc()).unwrap();
    project.session = lights_project(&[(Some("CL"), 60.0)]).session;

    project.reset_master_choice(&slot(MasterKind::Flat, Some("CL")));

    // Reset means undecided; the old decision does not come back through the fallback.
    assert_eq!(
        project.master_choice(&slot(MasterKind::Flat, Some("CL"))),
        None
    );
    assert!(project.master_choices.is_empty());
}

#[test]
fn choices_per_slot_survive_the_project_file_with_their_set_and_the_format_stays_at_version_one() {
    let mut project = lights_project(&[(Some("CL"), 60.0), (Some("DB"), 180.0)]);
    project.accept(
        &flat_entry("flat-cl", "CL"),
        &slot(MasterKind::Flat, Some("CL")),
    );
    project.decline_master(&slot(MasterKind::Flat, Some("DB")));
    project.accept(
        &simple(MasterKind::Dark, "dark-180"),
        &slot(MasterKind::Dark, Some("180")),
    );
    project.decline_master(&slot(MasterKind::Bias, None));

    let data = project.encoded(&NoBookmarks).unwrap();
    let json: Value = serde_json::from_slice(&data).unwrap();
    assert_eq!(json["version"], 1);
    let texts: Vec<String> = json["masterChoices"]
        .as_array()
        .expect("masterChoices")
        .iter()
        .map(|choice| {
            format!(
                "{}/{}",
                choice["kind"].as_str().unwrap_or(""),
                choice.get("set").and_then(Value::as_str).unwrap_or("-")
            )
        })
        .collect();
    assert_eq!(texts, vec!["bias/-", "dark/180", "flat/CL", "flat/DB"]);

    let loaded = FrameProject::decode(&data, &NoBookmarks, &utc()).unwrap();
    assert_eq!(loaded.master_choices, project.master_choices);
}

#[test]
fn suggestions_compare_per_slot_with_the_filter_and_exposure_time_of_the_lights_that_need_it() {
    let project = lights_project(&[(Some("CL"), 60.0), (Some("DB"), 180.0)]);
    let masters = [
        entry(MasterKind::Flat, "flat-cl", Some(120.0), false, "CL", 100.0),
        entry(MasterKind::Flat, "flat-db", Some(120.0), false, "DB", 100.0),
        entry(MasterKind::Dark, "dark-60", Some(60.0), false, "L", 100.0),
        entry(MasterKind::Dark, "dark-180", Some(180.0), false, "L", 100.0),
    ];

    let suggestions = project.master_suggestions(&masters);

    assert_eq!(
        suggestions
            .iter()
            .map(|found| found.slot.clone())
            .collect::<Vec<_>>(),
        vec![
            slot(MasterKind::Bias, None),
            slot(MasterKind::Dark, Some("60")),
            slot(MasterKind::Dark, Some("180")),
            slot(MasterKind::Flat, Some("CL")),
            slot(MasterKind::Flat, Some("DB")),
        ]
    );
    let proposals: BTreeMap<MasterSlot, Option<String>> = suggestions
        .iter()
        .map(|found| {
            (
                found.slot.clone(),
                found.proposal().map(|proposal| proposal.entry.id.clone()),
            )
        })
        .collect();
    assert_eq!(
        proposals[&slot(MasterKind::Dark, Some("60"))].as_deref(),
        Some("dark-60")
    );
    assert_eq!(
        proposals[&slot(MasterKind::Dark, Some("180"))].as_deref(),
        Some("dark-180")
    );
    assert_eq!(
        proposals[&slot(MasterKind::Flat, Some("CL"))].as_deref(),
        Some("flat-cl")
    );
    assert_eq!(
        proposals[&slot(MasterKind::Flat, Some("DB"))].as_deref(),
        Some("flat-db")
    );
    // The flat of the other filter is named as the reason it does not fit.
    let clear = suggestions
        .iter()
        .find(|found| found.slot == slot(MasterKind::Flat, Some("CL")))
        .expect("the CL flat slot");
    assert_eq!(
        clear
            .rejected
            .iter()
            .map(|found| found.entry.id.as_str())
            .collect::<Vec<_>>(),
        vec!["flat-db"]
    );
    assert_eq!(
        clear.rejected[0]
            .failures()
            .first()
            .map(|reason| reason.criterion),
        Some(stack_stacking::MatchCriterion::Filter)
    );
}

#[test]
fn premade_masters_are_resolved_per_slot() {
    let root = TempDir::new();
    let library = MasterLibrary::new(root.join("Masters"));
    let flat_clear = library
        .add(&write_master(&root, "flat-cl.fits", FrameType::Flat), None)
        .unwrap();
    let flat_blue = library
        .add(&write_master(&root, "flat-db.fits", FrameType::Flat), None)
        .unwrap();
    let mut project = lights_project(&[(Some("CL"), 120.0), (Some("DB"), 120.0)]);
    let clear = slot(MasterKind::Flat, Some("CL"));
    let blue = slot(MasterKind::Flat, Some("DB"));

    project.accept(&flat_clear, &clear);
    project.accept(&flat_blue, &blue);
    project.decline_master(&slot(MasterKind::Dark, Some("120")));
    let premade = project.premade_masters(&library, None).unwrap();

    assert_eq!(
        premade.files,
        BTreeMap::from([
            (clear.clone(), library.url_for(&flat_clear)),
            (blue, library.url_for(&flat_blue)),
        ])
    );
    assert_eq!(
        premade.file_for(&clear, true),
        Some(&library.url_for(&flat_clear))
    );
    assert_eq!(
        premade.file_for(&slot(MasterKind::Dark, Some("120")), true),
        None
    );
    // A master without label stands for the sets that have none of their own.
    let kind_wide = PremadeMasters::of_kinds(None, Some(library.url_for(&flat_clear)), None);
    assert_eq!(
        kind_wide.file_for(&slot(MasterKind::Dark, Some("60")), true),
        Some(&library.url_for(&flat_clear))
    );
    // ... except where lights without a filter have a slot without label of their own: the master is theirs alone.
    let own = PremadeMasters::new(BTreeMap::from([(
        slot(MasterKind::Flat, None),
        library.url_for(&flat_clear),
    )]));
    assert_eq!(
        own.file_for(&slot(MasterKind::Flat, Some("CL")), false),
        None
    );
    assert_eq!(
        own.file_for(&slot(MasterKind::Flat, None), false),
        Some(&library.url_for(&flat_clear))
    );
    assert_eq!(
        own.file_for(&slot(MasterKind::Flat, Some("CL")), true),
        Some(&library.url_for(&flat_clear))
    );
}
