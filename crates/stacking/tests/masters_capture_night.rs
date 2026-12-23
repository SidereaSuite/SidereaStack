//! Swift: `MasterCaptureNightTests` (SIDEREA-218, 246). Not ported, because they build a master with the pipeline's master step
//! (SIDEREA-247): `aMasterFromCameraClockFramesCarriesTheLocalTimeMarkerAndTheLibraryReadsItBack`,
//! `aMasterFromFITSFramesHasNoMarkerAndIsReadInTheProjectsZone` (their library halves are ported below with hand-written masters),
//! `aMasterFromFitsAndRawFramesTakesTheDateAndTheClockOfTheFrameTakenFirst`,
//! `aMasterWhoseRawFrameWasTakenFirstCarriesTheCameraClockAndItsMarker` and `theProjectsZoneReachesThePlanAndItsMasterStep`
//! (the rule they check, which frame is the earliest, is `StackingSession::earliest_frame_uses_camera_clock` and
//! `earliest_date_obs`, tested here directly).

mod common;
mod masters_support;
mod session_support;

use std::collections::BTreeMap;

use common::TempDir;
use masters_support::{MasterFile, index_path};
use session_support::frame_with_extension;
use stack_core::FrameType;
use stack_stacking::time::{TextStyle, Zone};
use stack_stacking::{
    FrameGroup, MasterKind, MasterLibrary, MasterListing, MasterSlot, ProjectMasters, SessionFrame,
    StackingSession,
};

fn utc() -> Zone {
    Zone::utc()
}

fn berlin() -> Zone {
    Zone::from_identifier("Europe/Berlin").unwrap()
}

fn new_york() -> Zone {
    Zone::from_identifier("America/New_York").unwrap()
}

/// A CL flat of 1 s; `name` carries the extension ("f.fits", "IMG_0001.CR2").
fn frame(name: &str, date_obs: Option<&str>) -> SessionFrame {
    let (stem, extension) = name
        .rsplit_once('.')
        .expect("a file name with an extension");
    frame_with_extension(
        stem,
        extension,
        FrameType::Flat,
        Some("CL"),
        Some(1.0),
        date_obs,
    )
}

fn session(frames: Vec<SessionFrame>, zone: Zone) -> StackingSession {
    let mut session = StackingSession::default();
    for frame in frames {
        session.restore(frame, FrameGroup::Flats);
    }
    session.time_zone = zone;
    session
}

fn slot() -> MasterSlot {
    MasterSlot::new(MasterKind::Flat, Some("CL"), None)
}

fn capture_date(frames: Vec<SessionFrame>, zone: Zone) -> Option<String> {
    session(frames, zone).master_capture_date(&slot())
}

#[test]
fn flats_taken_in_the_evening_in_new_york_are_named_after_that_evening_not_the_utc_day() {
    // 20:30 EDT on 20 April is 00:30 UTC on the 21st: the name used to say 2026-04-21, the session label says 2026-04-20.
    assert_eq!(
        capture_date(
            vec![frame("f.fits", Some("2026-04-21T00:30:00"))],
            new_york()
        )
        .as_deref(),
        Some("2026-04-20")
    );
}

#[test]
fn a_morning_flat_belongs_to_the_night_before() {
    // 08:00 in Berlin (CEST) on the 21st is the night of the 20th, though it is the 21st in UTC too.
    assert_eq!(
        capture_date(vec![frame("f.fits", Some("2026-04-21T06:00:00"))], berlin()).as_deref(),
        Some("2026-04-20")
    );
}

#[test]
fn the_projects_zone_decides_where_the_night_ends_for_fits() {
    // 10:30 UTC is 12:30 in Berlin, after noon, so the next night starts; in UTC it is still the night before.
    let frames = || vec![frame("f.fits", Some("2026-04-21T10:30:00"))];

    assert_eq!(
        capture_date(frames(), berlin()).as_deref(),
        Some("2026-04-21")
    );
    assert_eq!(capture_date(frames(), utc()).as_deref(), Some("2026-04-20"));
}

#[test]
fn a_camera_raw_frame_is_read_in_utc_whatever_the_projects_zone() {
    // The same 11:00 value: a FITS frame's is UTC (13:00 in Berlin, the 21st's night), a RAW frame's is the camera's clock.
    assert_eq!(
        capture_date(vec![frame("f.fits", Some("2026-04-21T11:00:00"))], berlin()).as_deref(),
        Some("2026-04-21")
    );
    assert_eq!(
        capture_date(
            vec![frame("IMG_0001.CR2", Some("2026-04-21T11:00:00"))],
            berlin()
        )
        .as_deref(),
        Some("2026-04-20")
    );
}

#[test]
fn the_earliest_frame_by_moment_gives_the_night() {
    // In file order the later frame comes first; the earlier one (evening of the 20th in New York) names the master.
    let frames = vec![
        frame("b.fits", Some("2026-04-21T16:00:00")),
        frame("a.fits", Some("2026-04-21T00:30:00")),
        frame("c.fits", None),
    ];

    assert_eq!(
        capture_date(frames, new_york()).as_deref(),
        Some("2026-04-20")
    );
}

#[test]
fn a_set_knows_whether_its_earliest_frame_is_on_the_camera_clock() {
    assert!(StackingSession::earliest_frame_uses_camera_clock(
        &[
            frame("a.CR2", Some("2026-04-20T22:00:00")),
            frame("b.fits", Some("2026-04-20T23:00:00")),
        ],
        &utc()
    ));
    assert!(!StackingSession::earliest_frame_uses_camera_clock(
        &[
            frame("a.CR2", Some("2026-04-20T23:00:00")),
            frame("b.fits", Some("2026-04-20T22:00:00")),
        ],
        &utc()
    ));
    assert!(!StackingSession::earliest_frame_uses_camera_clock(
        &[frame("a.CR2", None)],
        &utc()
    ));
}

#[test]
fn the_date_obs_and_the_clock_of_a_mixed_set_come_from_the_frame_taken_first() {
    // The rule of `aMasterFromFitsAndRawFramesTakesTheDateAndTheClockOfTheFrameTakenFirst` and its Berlin twin, without the
    // pipeline. New York is UTC-4 in April. The FITS frame is 2026-04-21T15:00Z = 11:00 EDT; the RAW wall clock 13:00 is 13:00 local. By
    // the local clock the FITS frame is first: its UTC text is the DATE-OBS and there is no camera-clock marker. Compared as raw texts
    // (13:00 < 15:00) the RAW frame would give its wall clock as DATE-OBS without a TIMESYS, four hours off.
    let mixed = [
        frame("a.cr2", Some("2026-04-21T13:00:00")),
        frame("b.fits", Some("2026-04-21T15:00:00")),
    ];
    assert_eq!(
        StackingSession::earliest_date_obs(&mixed, &new_york()).as_deref(),
        Some("2026-04-21T15:00:00")
    );
    assert!(!StackingSession::earliest_frame_uses_camera_clock(
        &mixed,
        &new_york()
    ));
    // The same two frames in UTC: the RAW one (13:00 against 15:00) is first.
    assert_eq!(
        StackingSession::earliest_date_obs(&mixed, &utc()).as_deref(),
        Some("2026-04-21T13:00:00")
    );
    assert!(StackingSession::earliest_frame_uses_camera_clock(
        &mixed,
        &utc()
    ));

    // Berlin is UTC+2 in April. The FITS frame is 2026-04-21T10:00Z = 12:00 CEST; the RAW wall clock 11:00 is 11:00 local, so the RAW
    // frame is first although its text (11:00) is later than the FITS text (10:00).
    let berlin_mixed = [
        frame("a.cr2", Some("2026-04-21T11:00:00")),
        frame("b.fits", Some("2026-04-21T10:00:00")),
    ];
    assert_eq!(
        StackingSession::earliest_date_obs(&berlin_mixed, &berlin()).as_deref(),
        Some("2026-04-21T11:00:00")
    );
    assert!(StackingSession::earliest_frame_uses_camera_clock(
        &berlin_mixed,
        &berlin()
    ));
}

// MARK: Marker in the master

/// A bias master as the pipeline writes it: from camera RAW frames it carries `TIMESYS = 'LOCAL'`.
fn bias_master(directory: &TempDir, name: &str, camera_clock: bool) -> std::path::PathBuf {
    let file = MasterFile::bias()
        .exposure(None)
        .gain(None)
        .temperature(None)
        .date_obs("2026-04-20T22:00:00");
    let file = if camera_clock {
        file.cards(&[("TIMESYS", "'LOCAL'")])
    } else {
        file
    };
    file.write(directory.path(), name)
}

#[test]
fn a_master_from_camera_clock_frames_carries_the_local_time_marker_and_the_library_reads_it_back() {
    let directory = TempDir::new();
    let url = bias_master(&directory, "kept.fits", true);

    let info = stack_io::FitsReader.read_info(&url).unwrap();
    assert_eq!(
        info.metadata
            .header_cards
            .get("TIMESYS")
            .map(|text| text.trim_matches(|c| c == '\'' || c == ' ')),
        Some("LOCAL")
    );
    // The DATE-OBS text stays as the frames wrote it.
    assert_eq!(
        info.metadata.date_obs.as_deref(),
        Some("2026-04-20T22:00:00")
    );

    let library = MasterLibrary::new(directory.join("Masters"));
    let entry = library.add(&url, None).unwrap();
    assert!(entry.uses_camera_clock);
    assert!(library.masters().unwrap()[0].uses_camera_clock);
}

#[test]
fn a_master_from_fits_frames_has_no_marker_and_is_read_in_the_projects_zone() {
    let directory = TempDir::new();
    let url = bias_master(&directory, "kept.fits", false);

    assert!(
        !stack_io::FitsReader
            .read_info(&url)
            .unwrap()
            .metadata
            .header_cards
            .contains_key("TIMESYS")
    );
    let entry = MasterLibrary::new(directory.join("Masters"))
        .add(&url, None)
        .unwrap();
    assert!(!entry.uses_camera_clock);
}

#[test]
fn project_masters_read_the_marker_too() {
    let directory = TempDir::new();
    let url = bias_master(&directory, "kept.fits", true);
    let folder = directory.join("masters");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::copy(&url, folder.join("2026-04-20 \u{2013} Bias.fits")).unwrap();

    assert!(ProjectMasters::new(&folder).masters()[0].uses_camera_clock);
}

#[test]
fn a_library_index_without_the_flag_still_loads() {
    let directory = TempDir::new();
    let source = MasterFile::bias()
        .exposure(None)
        .date_obs("2026-04-20T22:00:00")
        .write(directory.path(), "m.fits");
    let library = MasterLibrary::new(directory.join("Masters"));
    library.add(&source, None).unwrap();
    let index = index_path(library.folder());
    let text = std::fs::read_to_string(&index)
        .unwrap()
        .replace("\"usesCameraClock\" : false,", "");
    assert!(!text.contains("usesCameraClock"));
    std::fs::write(&index, text).unwrap();

    assert_eq!(library.masters().unwrap().len(), 1);
    assert!(!library.masters().unwrap()[0].uses_camera_clock);
}

// MARK: Master list

fn master(captured_at: Option<i64>, uses_camera_clock: bool) -> stack_stacking::MasterEntry {
    let mut master = stack_stacking::MasterEntry::new("f", MasterKind::Flat);
    master.exposure_time = Some(1.0);
    master.width = 4;
    master.height = 4;
    master.filter = Some("CL".to_string());
    master.created_at = 1_000_036_800;
    master.captured_at = captured_at;
    master.uses_camera_clock = uses_camera_clock;
    master
}

fn details(entry: stack_stacking::MasterEntry, zone: &Zone) -> String {
    MasterListing::sections(&[entry], &BTreeMap::new(), zone, TextStyle::Us)
        .remove(0)
        .rows
        .remove(0)
        .details
}

#[test]
fn the_list_shows_the_night_of_capture_in_the_projects_zone() {
    // 2026-04-21 00:30 UTC is the evening of the 20th in New York.
    assert_eq!(
        details(master(Some(1_776_731_400), false), &new_york()),
        "CL \u{b7} Night of Apr 20, 2026"
    );
}

#[test]
fn a_master_from_camera_clock_frames_shows_its_night_in_utc() {
    // The same value, but the camera's clock: 00:30 on the 21st is the night of the 20th whatever zone the project has.
    let captured = Some(1_776_731_400);
    assert_eq!(
        details(master(captured, true), &berlin()),
        "CL \u{b7} Night of Apr 20, 2026"
    );
    assert_eq!(
        details(master(captured, true), &new_york()),
        "CL \u{b7} Night of Apr 20, 2026"
    );
    // At 10:30 UTC, after noon in Berlin, a FITS master starts the next night; one from camera RAW frames does not.
    let noon = Some(1_776_767_400); // 2026-04-21 10:30 UTC
    assert_eq!(
        details(master(noon, false), &berlin()),
        "CL \u{b7} Night of Apr 21, 2026"
    );
    assert_eq!(
        details(master(noon, true), &berlin()),
        "CL \u{b7} Night of Apr 20, 2026"
    );
}

#[test]
fn without_a_capture_date_the_list_says_it_shows_the_creation_day() {
    assert_eq!(
        details(master(None, false), &utc()),
        "CL \u{b7} Created Sep 9, 2001"
    );
}
