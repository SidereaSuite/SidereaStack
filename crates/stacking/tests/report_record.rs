//! Port of `StackBasisTests` and `FrameReportRecordTests` (SIDEREA-112): the plan's basis, and the record made from a project and the
//! run's events.

mod report_support;

use std::collections::BTreeMap;
use std::path::PathBuf;

use report_support::*;
use stack_stacking::alignment_report::{AlignmentStatus, FrameAlignment};
use stack_stacking::master_matching::PremadeMasters;
use stack_stacking::project_masters::{MasterOrigin, ProjectMasters};
use stack_stacking::report::PremadeMasterInfo;
use stack_stacking::report::record::{
    CalibrationSource, CalibrationUse, FrameReportError, FrameReportRecord, MasterUse,
    RecordSource, SessionInfo, Status,
};
use stack_stacking::step::StackingEvent;
use stack_stacking::{
    BasisCalibration, FrameGroup, LogText, MasterKind, MasterLibrary, MasterSlot, StackRunEvents,
    StackingSettings,
};

fn names(record: &FrameReportRecord, group: FrameGroup) -> Vec<String> {
    record
        .files
        .iter()
        .filter(|file| file.group == group)
        .map(|file| file.name.clone())
        .collect()
}

fn status_of(record: &FrameReportRecord, name: &str) -> Status {
    record
        .files
        .iter()
        .find(|file| file.name == name)
        .unwrap_or_else(|| panic!("no file {name}"))
        .status
}

// MARK: - The plan's basis

#[test]
fn the_basis_holds_the_lights_and_the_calibration_of_each_filter() {
    let mut frames = lights(
        "la",
        &[
            "2026-04-20T22:00:00",
            "2026-04-20T22:05:00",
            "2026-04-20T22:10:00",
        ],
    );
    frames.extend(lights_of(
        "lb",
        &["2026-04-20T23:00:00", "2026-04-20T23:05:00"],
        Some("DB"),
        60.0,
    ));
    frames.extend(flats("fc", &["2026-04-20T18:00:00", "2026-04-20T18:05:00"]));
    frames.extend(darks("d", &["2026-04-19T10:00:00"]));
    let all = project(frames);

    let bases = stack_stacking::StackingPipeline::stack_bases(
        &all.stacked_session(),
        &StackingSettings::default(),
    );

    // The biggest filter first.
    assert_eq!(
        bases
            .iter()
            .map(|basis| basis.filter.clone())
            .collect::<Vec<_>>(),
        vec![Some("CL".to_string()), Some("DB".to_string())]
    );
    assert_eq!(
        bases
            .iter()
            .map(|basis| basis.is_only_filter)
            .collect::<Vec<_>>(),
        vec![false, false]
    );
    assert_eq!(
        bases[0].lights(),
        vec![file_url("la0"), file_url("la1"), file_url("la2")]
    );
    assert_eq!(bases[1].lights(), vec![file_url("lb0"), file_url("lb1")]);
    let cl = &bases[0].groups[0];
    assert_eq!(
        cl.flat,
        BasisCalibration::Frames(
            MasterSlot::new(MasterKind::Flat, Some("CL"), None),
            vec![file_url("fc0"), file_url("fc1")]
        )
    );
    assert_eq!(
        cl.dark,
        BasisCalibration::Frames(
            MasterSlot::new(MasterKind::Dark, Some("60"), None),
            vec![file_url("d0")]
        )
    );
    assert_eq!(cl.bias, BasisCalibration::None);
    // No flat is named after the DB lights: they run without one, and the report says so by not naming a flat.
    assert_eq!(bases[1].groups[0].flat, BasisCalibration::None);
}

#[test]
fn a_finished_master_is_named_instead_of_its_frames() {
    let mut frames = lights("la", &["2026-04-20T22:00:00"]);
    frames.extend(darks("d", &["2026-04-19T10:00:00"]));
    let all = project(frames);
    let master = PathBuf::from("/masters/Dark 60 s.fits");
    let settings = StackingSettings {
        premade_masters: PremadeMasters::new(BTreeMap::from([(
            MasterSlot::new(MasterKind::Dark, Some("60"), None),
            master.clone(),
        )])),
        ..StackingSettings::default()
    };

    let basis = first_basis(&all, &settings);

    assert_eq!(
        basis.groups[0].dark,
        BasisCalibration::Premade(MasterSlot::new(MasterKind::Dark, Some("60"), None), master)
    );
}

#[test]
fn a_finished_masters_name_and_origin_are_found_among_the_candidates() {
    let library = MasterLibrary::new("/library");
    let project_masters = ProjectMasters {
        url: PathBuf::from("/project/masters"),
    };
    let mut from_project = entry(
        MasterKind::Dark,
        "project:2026 – Dark 60 s",
        "CL",
        Some(60.0),
    );
    from_project.origin = MasterOrigin::Project;
    let from_library = entry(MasterKind::Flat, "lib-flat", "CL", Some(60.0));
    let unused = entry(MasterKind::Bias, "lib-bias", "CL", Some(60.0));
    let premade = PremadeMasters::new(BTreeMap::from([
        (
            MasterSlot::new(MasterKind::Dark, Some("60"), None),
            project_masters.url_for(&from_project),
        ),
        (
            MasterSlot::new(MasterKind::Flat, Some("CL"), None),
            library.url_for(&from_library),
        ),
    ]));

    let infos = premade.infos(
        &[from_project.clone(), from_library.clone(), unused],
        Some(&project_masters),
        &library,
        &[],
    );

    assert_eq!(
        infos.get(&project_masters.url_for(&from_project)),
        Some(&PremadeMasterInfo {
            name: "project:2026 – Dark 60 s".to_string(),
            origin: MasterOrigin::Project
        })
    );
    assert_eq!(
        infos.get(&library.url_for(&from_library)),
        Some(&PremadeMasterInfo {
            name: "lib-flat".to_string(),
            origin: MasterOrigin::Library
        })
    );
    assert_eq!(infos.len(), 2);
}

#[test]
fn the_run_events_keep_the_first_reason_and_the_reference() {
    let events = StackRunEvents::new();
    events.record(&StackingEvent::Skipped {
        frame: file_url("la1"),
        reason: LogText::new("Not enough stars"),
    });
    events.record(&StackingEvent::Skipped {
        frame: file_url("la1"),
        reason: LogText::new("later"),
    });
    events.record(&StackingEvent::Aligned(FrameAlignment::new(
        file_url("la0"),
        90,
        None,
        None,
        AlignmentStatus::Reference,
    )));
    events.record(&StackingEvent::Message(LogText::new("x")));

    assert_eq!(
        events.skipped(),
        BTreeMap::from([(file_url("la1"), "Not enough stars".to_string())])
    );
    assert_eq!(
        events.alignments().get(&file_url("la0")).map(|a| a.status),
        Some(AlignmentStatus::Reference)
    );
}

// MARK: - The record

#[test]
fn every_light_gets_the_status_the_run_gave_it() {
    let mut all = fixture();
    all.set_excluded(&[file_url("la3")].into(), true);
    let made = record_with(
        &all,
        RecordParts {
            skipped: BTreeMap::from([(file_url("la1"), "Too few stars".to_string())]),
            alignments: reference("la0"),
            ..RecordParts::default()
        },
    );

    assert_eq!(status_of(&made, "la0.fits"), Status::Reference);
    assert_eq!(status_of(&made, "la1.fits"), Status::Skipped);
    let la1 = made
        .files
        .iter()
        .find(|file| file.name == "la1.fits")
        .unwrap();
    assert_eq!(la1.reason.as_deref(), Some("Too few stars"));
    assert_eq!(status_of(&made, "la2.fits"), Status::Used);
    assert_eq!(status_of(&made, "la3.fits"), Status::Excluded);
    assert_eq!(made.reference_file.as_deref(), Some("la0.fits"));
    // Only the lights in the stack count: 60 s for la0 and la2.
    assert_eq!(made.total_exposure, 120.0);
}

#[test]
fn a_light_of_an_excluded_session_is_told_apart_from_one_excluded_by_hand() {
    let mut all = fixture();
    all.set_session_excluded(NIGHT_B, true);

    let made = record(&all);

    // la2 (03:00 on the 21st) is still the night of the 20th; la3 (13:00) is the night of the 21st.
    assert_eq!(status_of(&made, "la2.fits"), Status::Used);
    assert_eq!(status_of(&made, "la3.fits"), Status::ExcludedBySession);
}

#[test]
fn each_file_carries_its_header_values_and_its_night() {
    let made = record(&project(vec![(
        frame(
            "la0",
            stack_core::FrameType::Light,
            Some("CL"),
            Some(180.0),
            Some("2026-04-21T03:00:00"),
            Some(120.0),
        ),
        FrameGroup::Lights,
    )]));

    let light = &made.files[0];
    assert_eq!(light.path, "/frames/la0.fits");
    assert_eq!(light.group, FrameGroup::Lights);
    assert_eq!(light.session, NIGHT_A);
    assert_eq!(light.night.as_deref(), Some("2026-04-20"));
    assert_eq!(light.filter.as_deref(), Some("CL"));
    assert_eq!(light.exposure, Some(180.0));
    assert_eq!(light.gain, Some(120.0));
    assert_eq!(light.date_obs.as_deref(), Some("2026-04-21T03:00:00"));
    assert!(!light.uses_camera_clock);
    assert_eq!(made.time_zone, "UTC");
    assert_eq!(
        made.sessions,
        vec![SessionInfo {
            id: NIGHT_A.to_string(),
            night: Some("2026-04-20".to_string()),
            name: None
        }]
    );
}

#[test]
fn the_calibration_frames_of_the_stack_are_listed_and_the_ones_no_light_needs_are_not() {
    let mut frames = lights("la", &["2026-04-20T22:00:00"]);
    frames.extend(flats("fc", &["2026-04-20T18:00:00"]));
    frames.extend(flats_of("fd", &["2026-04-20T18:10:00"], Some("DB")));
    frames.extend(darks("d", &["2026-04-19T10:00:00"]));
    let made = record(&project(frames));

    assert_eq!(
        made.files
            .iter()
            .map(|file| file.name.as_str())
            .collect::<Vec<_>>(),
        vec!["la0.fits", "fc0.fits", "d0.fits"]
    );
    assert_eq!(
        made.files.iter().map(|file| file.group).collect::<Vec<_>>(),
        vec![FrameGroup::Lights, FrameGroup::Flats, FrameGroup::Darks]
    );
    assert_eq!(made.assignments.len(), 1);
    assert_eq!(
        made.assignments[0].flat,
        CalibrationUse {
            source: CalibrationSource::Frames,
            frame_count: 1,
            master_name: None,
            master_origin: None
        }
    );
    assert_eq!(made.assignments[0].bias.source, CalibrationSource::None);
    assert_eq!(made.assignments[0].bias.frame_count, 0);
}

#[test]
fn a_finished_master_is_recorded_with_its_name_and_origin() {
    let mut frames = lights("la", &["2026-04-20T22:00:00"]);
    frames.extend(darks("d", &["2026-04-19T10:00:00"]));
    let all = project(frames);
    let master = PathBuf::from("/masters/Dark 60 s.fits");
    let settings = StackingSettings {
        premade_masters: PremadeMasters::new(BTreeMap::from([(
            MasterSlot::new(MasterKind::Dark, Some("60"), None),
            master.clone(),
        )])),
        ..StackingSettings::default()
    };

    let made = record_with(
        &all,
        RecordParts {
            premade: BTreeMap::from([(
                master.clone(),
                PremadeMasterInfo {
                    name: "Dark 60 s".to_string(),
                    origin: MasterOrigin::Library,
                },
            )]),
            settings,
            ..RecordParts::default()
        },
    );

    assert_eq!(
        made.masters,
        vec![MasterUse {
            kind: MasterKind::Dark,
            label: Some("60".to_string()),
            session: None,
            name: "Dark 60 s".to_string(),
            file_name: "Dark 60 s.fits".to_string(),
            path: "/masters/Dark 60 s.fits".to_string(),
            origin: Some("library".to_string())
        }]
    );
    assert_eq!(
        made.assignments[0].dark,
        CalibrationUse {
            source: CalibrationSource::Premade,
            frame_count: 0,
            master_name: Some("Dark 60 s".to_string()),
            master_origin: Some("library".to_string())
        }
    );
    // The master replaces the frames, which the stack never read.
    assert!(names(&made, FrameGroup::Darks).is_empty());
}

#[test]
fn the_lights_of_other_filters_are_not_in_the_stack_of_one() {
    let mut frames = lights("la", &["2026-04-20T22:00:00", "2026-04-20T22:05:00"]);
    frames.extend(lights_of("lb", &["2026-04-20T23:00:00"], Some("DB"), 60.0));
    let mut excluded = project(frames);
    excluded.set_excluded(&[file_url("lb0")].into(), true);
    let bases = stack_stacking::StackingPipeline::stack_bases(
        &excluded.stacked_session(),
        &StackingSettings::default(),
    );
    // The excluded DB light leaves no DB set behind.
    assert_eq!(bases.len(), 1);

    let skipped = BTreeMap::new();
    let alignments = Default::default();
    let mut source = RecordSource::new(&excluded, &bases[0], "x.fits", &skipped, &alignments);
    source.filter = Some("CL".to_string());
    let made = FrameReportRecord::new(source);

    // A project with one filter left holds every light, the excluded one included.
    assert_eq!(
        made.files
            .iter()
            .map(|file| file.name.as_str())
            .collect::<Vec<_>>(),
        vec!["la0.fits", "la1.fits", "lb0.fits"]
    );
    assert_eq!(
        made.files.last().map(|file| file.status),
        Some(Status::Excluded)
    );
}

#[test]
fn the_record_survives_the_round_trip_through_json() {
    let mut all = fixture();
    all.set_excluded(&[file_url("la3")].into(), true);
    let matrix = matrix_of(&all, &[]);
    let made = record_with(
        &all,
        RecordParts {
            skipped: BTreeMap::from([(file_url("la1"), "Too few stars".to_string())]),
            alignments: reference("la0"),
            matrix: Some(matrix),
            ..RecordParts::default()
        },
    );

    let decoded = FrameReportRecord::decoding(made.encoded().as_bytes()).unwrap();

    assert_eq!(decoded, made);
    assert_eq!(decoded.version, FrameReportRecord::CURRENT_VERSION);
}

#[test]
fn a_record_of_a_newer_version_is_refused() {
    let mut made = record(&fixture());
    made.version = FrameReportRecord::CURRENT_VERSION + 1;

    assert_eq!(
        FrameReportRecord::decoding(made.encoded().as_bytes()),
        Err(FrameReportError::UnsupportedVersion(
            FrameReportRecord::CURRENT_VERSION + 1
        ))
    );
}

#[test]
fn the_matrix_snapshot_is_the_windows_matrix_for_the_sessions_and_columns_of_the_stack() {
    let mut frames = lights("la", &["2026-04-20T22:00:00"]);
    frames.extend(lights_of("lb", &["2026-04-21T22:00:00"], Some("DB"), 120.0));
    frames.extend(lights_of(
        "lc",
        &["2026-04-21T22:10:00", "2026-04-21T22:20:00"],
        Some("CL"),
        120.0,
    ));
    frames.extend(flats("fc", &["2026-04-20T18:00:00"]));
    frames.extend(flats_of("fd", &["2026-04-21T18:00:00"], Some("DB")));
    frames.extend(darks("d", &["2026-04-19T10:00:00"]));
    frames.extend(darks_of("e", &["2026-04-19T11:00:00"], 120.0));
    let all = project(frames);
    let matrix = matrix_of(
        &all,
        &[entry(MasterKind::Dark, "lib-dark", "CL", Some(60.0))],
    );
    let basis = stack_stacking::StackingPipeline::stack_bases(
        &all.stacked_session(),
        &StackingSettings::default(),
    )
    .into_iter()
    .find(|basis| basis.filter.as_deref() == Some("CL"))
    .unwrap();

    let skipped = BTreeMap::new();
    let alignments = Default::default();
    let mut source = RecordSource::new(&all, &basis, "x.fits", &skipped, &alignments);
    source.filter = Some("CL".to_string());
    source.matrix = Some(&matrix);
    let made = FrameReportRecord::new(source);
    let snapshot = made.matrix.expect("a matrix snapshot");

    // The CL lights have 60 s in the first session and 120 s in the second; the DB flat column is not part of the CL stack.
    assert_eq!(
        snapshot
            .columns
            .iter()
            .map(|c| c.id.as_str())
            .collect::<Vec<_>>(),
        vec!["flat:cl", "dark:60", "dark:120", "bias"]
    );
    assert_eq!(
        snapshot
            .rows
            .iter()
            .map(|r| r.session.as_str())
            .collect::<Vec<_>>(),
        vec![NIGHT_A, NIGHT_B]
    );
    for row in &snapshot.rows {
        for (index, column) in snapshot.columns.iter().enumerate() {
            let cell = matrix
                .cell(&stack_stacking::CellId {
                    session: row.session.clone(),
                    column: column.id.clone(),
                })
                .expect("the matrix cell");
            let saved = &row.cells[index];
            if saved.origin == "notNeeded" && column.kind == MasterKind::Dark {
                continue; // a dark of an exposure time the CL lights of that session do not have
            }
            assert_eq!(
                saved.origin,
                cell.origin.raw_value(),
                "{} {}",
                row.session,
                column.id
            );
            assert_eq!(
                saved.frame_count, cell.frame_count,
                "{} {}",
                row.session, column.id
            );
            assert_eq!(saved.warns, cell.warns, "{} {}", row.session, column.id);
        }
    }
    // The CL lights of the second night are 120 s only: they need no 60 s dark.
    let second = snapshot
        .rows
        .iter()
        .find(|row| row.session == NIGHT_B)
        .unwrap();
    assert_eq!(second.cells[1].origin, "notNeeded");
    assert_ne!(second.cells[2].origin, "notNeeded");
}

#[test]
fn a_record_written_by_swift_keeps_its_keys() {
    // The key spelling of the Swift sidecar: camelCase, `runID`, a master kind as its raw value, dates as ISO 8601 text.
    let made = record(&fixture());
    let text = made.encoded();
    for key in [
        "\"projectName\"",
        "\"resultFile\"",
        "\"createdAt\" : \"2026-04-12T",
        "\"timeZone\"",
        "\"totalExposure\"",
        "\"usesCameraClock\"",
        "\"capturedAt\"",
        "\"exposureLabel\"",
        "\"lightCount\"",
        "\"frameCount\"",
        "\"source\" : \"frames\"",
    ] {
        assert!(text.contains(key), "missing {key} in {text}");
    }
    assert!(
        !text.contains("null"),
        "an absent value is left out, not null"
    );
}
