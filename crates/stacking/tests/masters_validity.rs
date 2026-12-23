//! Swift: `MasterValidityTests` (all but the `isNight` calendar table, which `tests/time.rs` covers), `MasterValidityWiringTests`,
//! `MasterValidityTextTests`, `MasterCaptureNightClockTests`, `ProjectMasterValidityKeyTests` (SIDEREA-217, 246).
//!
//! Not ported: the German text tests (`aGermanLocaleWritesTheDatesOfTheReasonInGerman`, `theGermanSummaryIsWrittenOutInFull`,
//! `theGermanReasonIsBuiltFromTheGermanSummary`, `theGermanReasonNamesTheEveningOfTheNight`: the Rust core writes English only,
//! localization is SIDEREA-252) and `ProjectMasterValidityResetTests`, which builds masters with `StackingPipeline.saveMasters`
//! (SIDEREA-247); `a_master_written_again_under_the_same_name_loses_the_validity_of_its_predecessor` below does what `saveMasters` does
//! for the validity (`ProjectMasters::clear_validity`) by hand.

mod common;
mod masters_support;
mod session_support;

use common::TempDir;
use masters_support::{MasterFile, entry};
use serde_json::json;
use session_support::frame_with_extension;
use stack_core::FrameType;
use stack_stacking::time::{CaptureTime, TextStyle, Zone};
use stack_stacking::{
    FrameGroup, FrameProject, MasterEntry, MasterKind, MasterLibrary, MasterLibraryError,
    MasterListing, MasterMatchReference, MasterMatcher, MasterSlot, MasterValidity, MatchCriterion,
    MatchOutcome, ProjectMasters,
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

fn validity(from: Option<&str>, until: Option<&str>) -> MasterValidity {
    MasterValidity::new(from, until)
}

/// The master of the validity tests: gain 100, -10 °C, 120 s, 4 x 4, the filter L for a flat, created 1 000 000 s.
fn master(
    kind: MasterKind,
    captured_at: Option<i64>,
    validity: Option<MasterValidity>,
) -> MasterEntry {
    let mut master = entry("master", kind);
    master.name = "master".to_string();
    master.gain = Some(100.0);
    master.temperature = Some(-10.0);
    master.exposure_time = Some(120.0);
    master.filter = (kind == MasterKind::Flat).then(|| "L".to_string());
    master.created_at = 1_000_000;
    master.captured_at = captured_at;
    master.validity = validity;
    master
}

fn reference(nights: &[&str]) -> MasterMatchReference {
    let mut reference = MasterMatchReference::new(4, 4, 1);
    reference.gain = Some(100.0);
    reference.exposure_time = Some(120.0);
    reference.temperature = Some(-10.0);
    reference.filter = Some("L".to_string());
    reference.nights = nights.iter().map(|night| night.to_string()).collect();
    reference.time_zone = utc();
    reference.style = TextStyle::Us;
    reference
}

/// 20:00 UTC of the night.
fn night(text: &str) -> i64 {
    CaptureTime::parse(&format!("{text}T20:00:00")).expect("a night")
}

#[test]
fn a_night_is_checked_against_both_ends_and_open_ends_are_unlimited() {
    let range = validity(Some("2026-04-10"), Some("2026-05-01"));
    assert!(
        range.contains_night("2026-04-10")
            && range.contains_night("2026-05-01")
            && range.contains_night("2026-04-20")
    );
    assert!(!range.contains_night("2026-04-09") && !range.contains_night("2026-05-02"));
    assert!(validity(Some("2026-04-10"), None).contains_night("2030-01-01"));
    assert!(validity(None, Some("2026-04-10")).contains_night("2001-01-01"));
    assert!(
        MasterValidity::unlimited().is_unlimited()
            && MasterValidity::unlimited().contains_night("1999-12-31")
    );
}

#[test]
fn only_real_nights_count_and_a_reversed_range_is_put_in_order() {
    assert!(MasterValidity::is_night("2026-04-30") && MasterValidity::is_night("2028-02-29"));
    assert!(
        !MasterValidity::is_night("2026-02-29")
            && !MasterValidity::is_night("2026-13-01")
            && !MasterValidity::is_night("26-04-10")
    );
    assert!(
        !MasterValidity::is_night("2026-4-10")
            && !MasterValidity::is_night("")
            && !MasterValidity::is_night("2026-04-31")
    );
    assert_eq!(
        validity(Some("2026-06-01"), Some("2026-04-01")).normalized(),
        validity(Some("2026-04-01"), Some("2026-06-01"))
    );
    assert_eq!(
        validity(Some("soon"), Some("2026-04-01")).normalized(),
        validity(None, Some("2026-04-01"))
    );
}

#[test]
fn darks_and_bias_are_unlimited_and_a_flat_starts_with_its_night() {
    let captured = Some(night("2026-04-20"));
    assert_eq!(
        master(MasterKind::Dark, captured, None).effective_validity(&utc()),
        MasterValidity::unlimited()
    );
    assert_eq!(
        master(MasterKind::Bias, captured, None).effective_validity(&utc()),
        MasterValidity::unlimited()
    );
    assert_eq!(
        master(MasterKind::Flat, captured, None).effective_validity(&utc()),
        validity(Some("2026-04-20"), None)
    );
    assert_eq!(
        master(MasterKind::Flat, None, None).effective_validity(&utc()),
        MasterValidity::unlimited(),
        "a flat whose header names no date has no start"
    );
    let set = validity(None, Some("2026-09-01"));
    assert_eq!(
        master(MasterKind::Flat, captured, Some(set.clone())).effective_validity(&utc()),
        set,
        "what the person set wins"
    );
}

#[test]
fn a_master_without_limit_is_not_judged_by_nights() {
    let result = MasterMatcher::match_entry(
        &master(MasterKind::Dark, None, None),
        &reference(&["2026-04-20"]),
        false,
    );
    assert!(result.fits());
    assert!(
        !result
            .reasons
            .iter()
            .any(|reason| reason.criterion == MatchCriterion::Validity)
    );
}

#[test]
fn a_master_that_ended_before_the_night_does_not_fit_and_says_why() {
    let ended = master(
        MasterKind::Dark,
        None,
        Some(validity(None, Some("2026-03-31"))),
    );
    let result = MasterMatcher::match_entry(&ended, &reference(&["2026-04-20"]), false);
    assert!(!result.fits());
    let failures = result.failures();
    let reason = failures
        .iter()
        .find(|reason| reason.criterion == MatchCriterion::Validity)
        .expect("a validity reason");
    assert!(reason.message.contains("2026") && reason.message.contains("Valid until"));
    let valid = MasterMatcher::match_entry(
        &master(
            MasterKind::Dark,
            None,
            Some(validity(None, Some("2026-04-20"))),
        ),
        &reference(&["2026-04-20"]),
        false,
    );
    assert!(
        valid.fits()
            && valid
                .reasons
                .iter()
                .any(|reason| reason.criterion == MatchCriterion::Validity
                    && reason.outcome == MatchOutcome::Fits)
    );
}

#[test]
fn one_night_outside_is_enough_to_rule_the_master_out() {
    let range = master(
        MasterKind::Flat,
        None,
        Some(validity(Some("2026-04-10"), Some("2026-04-20"))),
    );
    assert!(
        MasterMatcher::match_entry(&range, &reference(&["2026-04-10", "2026-04-20"]), false).fits()
    );
    assert!(
        !MasterMatcher::match_entry(&range, &reference(&["2026-04-10", "2026-04-21"]), false)
            .fits()
    );
}

#[test]
fn a_flat_is_not_offered_for_nights_before_it_was_taken() {
    let flat = master(MasterKind::Flat, Some(night("2026-04-20")), None);
    assert!(!MasterMatcher::match_entry(&flat, &reference(&["2026-04-19"]), false).fits());
    assert!(
        MasterMatcher::match_entry(&flat, &reference(&["2026-04-20", "2026-05-02"]), false).fits()
    );
    assert!(
        MasterMatcher::match_entry(&flat, &reference(&[]), false).fits(),
        "lights without a date leave validity out"
    );
}

#[test]
fn an_expired_master_is_not_proposed_but_ranked_among_the_rejected() {
    let mut expired = master(
        MasterKind::Dark,
        None,
        Some(validity(None, Some("2026-01-01"))),
    );
    expired.id = "old".to_string();
    expired.name = "old".to_string();
    expired.created_at = 2_000_000;
    let current = master(MasterKind::Dark, None, None);

    let suggestion = MasterMatcher::suggestion(
        &MasterSlot::new(MasterKind::Dark, Some("120"), None),
        &[expired, current],
        &reference(&["2026-04-20"]),
        false,
        None,
    );

    assert_eq!(
        suggestion.proposal().map(|found| found.entry.id.as_str()),
        Some("master")
    );
    assert_eq!(
        suggestion
            .rejected
            .iter()
            .map(|found| found.entry.id.as_str())
            .collect::<Vec<_>>(),
        vec!["old"]
    );
}

#[test]
fn the_summary_names_both_ends_or_says_without_limit() {
    let style = TextStyle::Us;
    assert_eq!(
        MasterValidity::unlimited().summary(style),
        "Valid without limit"
    );
    assert!(
        validity(Some("2026-04-20"), None)
            .summary(style)
            .starts_with("Valid from ")
    );
    assert!(
        validity(None, Some("2026-04-20"))
            .summary(style)
            .starts_with("Valid until ")
    );
    assert!(
        validity(Some("2026-04-01"), Some("2026-04-20"))
            .summary(style)
            .contains(" until ")
    );
}

#[test]
fn the_library_keeps_the_validity_and_goes_back_to_the_standard() {
    let directory = TempDir::new();
    let source = MasterFile::flat()
        .exposure(Some(1.0))
        .temperature(None)
        .date_obs("2026-04-20T22:00:00")
        .write(directory.path(), "master-flat.fits");
    let library = MasterLibrary::new(directory.join("Masters"));
    let added = library.add(&source, None).unwrap();
    assert_eq!(added.validity, None);

    library
        .set_validity(
            &added.id,
            Some(validity(Some("2026-04-20"), Some("2026-08-01"))),
        )
        .unwrap();
    assert_eq!(
        library.master(&added.id).unwrap().unwrap().validity,
        Some(validity(Some("2026-04-20"), Some("2026-08-01")))
    );
    // A second instance over the same folder reads it from the index.
    assert_eq!(
        MasterLibrary::new(library.folder())
            .master(&added.id)
            .unwrap()
            .and_then(|found| found.validity)
            .and_then(|found| found.until)
            .as_deref(),
        Some("2026-08-01")
    );

    library.set_validity(&added.id, None).unwrap();
    assert_eq!(library.master(&added.id).unwrap().unwrap().validity, None);
    assert!(matches!(
        library.set_validity("missing", Some(MasterValidity::unlimited())),
        Err(MasterLibraryError::NotFound(_))
    ));
}

#[test]
fn an_index_written_before_validity_still_loads() {
    let json = json!({
        "id": "a", "name": "a", "kind": "dark", "gain": 100, "width": 4, "height": 4, "channelCount": 1,
        "isBiasSubtracted": false, "createdAt": "2026-04-20T22:00:00Z"
    });

    let decoded = MasterEntry::from_json(&json).expect("an entry without validity decodes");

    assert_eq!(decoded.validity, None);
}

#[test]
fn project_masters_keep_their_validity_in_a_sidecar_file() {
    let root = TempDir::new();
    let folder = root.join("masters");
    for name in [
        "2026-04-20 \u{2013} Dark 60 s.fits",
        "2026-04-21 \u{2013} Dark 60 s.fits",
    ] {
        MasterFile::dark()
            .exposure(Some(60.0))
            .temperature(None)
            .write(&folder, name);
    }
    let masters = ProjectMasters::new(&folder);
    let find = |prefix: &str| {
        masters
            .masters()
            .into_iter()
            .find(|found| found.name.starts_with(prefix))
    };
    let first = find("2026-04-20").unwrap();
    assert_eq!(first.validity, None);

    masters
        .set_validity(Some(validity(None, Some("2026-06-01"))), &first)
        .unwrap();
    assert_eq!(
        find("2026-04-20").unwrap().validity,
        Some(validity(None, Some("2026-06-01")))
    );
    assert_eq!(find("2026-04-21").unwrap().validity, None);
    assert_eq!(
        masters.masters().len(),
        2,
        "the sidecar file is not listed as a master"
    );

    masters.set_validity(None, &first).unwrap();
    assert!(!folder.join(ProjectMasters::VALIDITY_FILE_NAME).exists());
    masters
        .set_validity(Some(validity(None, Some("2026-06-01"))), &first)
        .unwrap();
    masters.remove(&first).unwrap();
    assert!(!folder.join(ProjectMasters::VALIDITY_FILE_NAME).exists());
}

#[test]
fn the_listing_shows_the_effective_validity() {
    let rows: Vec<_> = MasterListing::sections(
        &[
            master(MasterKind::Flat, Some(night("2026-04-20")), None),
            master(MasterKind::Dark, None, None),
        ],
        &Default::default(),
        &utc(),
        TextStyle::Us,
    )
    .into_iter()
    .flat_map(|section| section.rows)
    .collect();

    let flat = rows
        .iter()
        .find(|row| row.entry.kind == MasterKind::Flat)
        .unwrap();
    assert!(
        flat.validity == validity(Some("2026-04-20"), None)
            && flat.validity_text.starts_with("Valid from")
    );
    assert_eq!(
        rows.iter()
            .find(|row| row.entry.kind == MasterKind::Dark)
            .map(|row| row.validity_text.as_str()),
        Some("Valid without limit")
    );
}

// MARK: - Wiring (MasterValidityWiringTests)

fn light(name: &str, extension: &str, date_obs: Option<&str>) -> stack_stacking::SessionFrame {
    frame_with_extension(
        name,
        extension,
        FrameType::Light,
        Some("CL"),
        Some(60.0),
        date_obs,
    )
}

fn flat_master(id: &str, created_at: i64, validity: Option<MasterValidity>) -> MasterEntry {
    let mut flat = entry(id, MasterKind::Flat);
    flat.width = 10;
    flat.height = 10;
    flat.filter = Some("CL".to_string());
    flat.created_at = created_at;
    flat.validity = validity;
    flat
}

/// The project zone is Berlin, UTC+2 in April (CEST). A night runs from local noon to local noon and is named after its evening.
///
/// Night of 2026-04-20 (session `night-2026-04-20`):
/// - a1 FITS 2026-04-20T15:00Z = 17:00 on the 20th in Berlin: evening of the 20th.
/// - a2 FITS 2026-04-20T23:30Z = 01:30 on the 21st in Berlin: before local noon, so it belongs to the evening before, the 20th.
/// - a3 FITS 2026-04-20T23:45Z = 01:45 on the 21st: the 20th again (a repeat that must not be listed twice).
/// - a4 RAW (.cr2) DATE-OBS 2026-04-21T10:30:00 is the camera's wall clock and is read in UTC: 10:30 is before noon, so the 20th.
///   (Read in Berlin it would be 12:30, after noon, and give the 21st, so the zone choice shows.)
///
/// Night of 2026-04-21 (session `night-2026-04-21`):
/// - b1 FITS 2026-04-21T20:00Z = 22:00 on the 21st in Berlin: the 21st.
/// - b2 FITS 2026-04-21T10:30Z = 12:30 on the 21st in Berlin: after local noon, so the 21st. (Read as UTC it is 10:30 and gives the
///   20th, so the zone choice shows for FITS as well.)
///
/// A light without DATE-OBS adds no night.
fn two_night_project() -> FrameProject {
    let mut project = FrameProject::new("Nights");
    project.time_zone = berlin();
    for frame in [
        light("a1", "fits", Some("2026-04-20T15:00:00")),
        light("a2", "fits", Some("2026-04-20T23:30:00")),
        light("a3", "fits", Some("2026-04-20T23:45:00")),
        light("a4", "cr2", Some("2026-04-21T10:30:00")),
        light("b1", "fits", Some("2026-04-21T20:00:00")),
        light("b2", "fits", Some("2026-04-21T10:30:00")),
        light("u", "fits", None),
    ] {
        project.session.restore(frame, FrameGroup::Lights);
    }
    project
}

const SESSION_A: &str = "night-2026-04-20";
const SESSION_B: &str = "night-2026-04-21";

#[test]
fn the_lights_nights_are_read_in_the_project_zone_and_camera_raw_in_utc() {
    let project = two_night_project();
    // The whole project: the 20th and the 21st, once each, nothing for the light without a date.
    assert_eq!(
        project.stacked_session().master_reference().unwrap().nights,
        vec!["2026-04-20", "2026-04-21"]
    );
    // Per session slot: only the lights of that session count; the RAW frame sits in the 20th because it is read in UTC.
    let slot_a = MasterSlot::new(MasterKind::Flat, Some("CL"), Some(SESSION_A));
    let slot_b = MasterSlot::new(MasterKind::Flat, Some("CL"), Some(SESSION_B));
    let slots = project.master_slots();
    assert!(slots.contains(&slot_a) && slots.contains(&slot_b));
    assert_eq!(
        project
            .stacked_session()
            .master_reference_for(&slot_a)
            .unwrap()
            .nights,
        vec!["2026-04-20"]
    );
    assert_eq!(
        project
            .stacked_session()
            .master_reference_for(&slot_b)
            .unwrap()
            .nights,
        vec!["2026-04-21"]
    );
}

#[test]
fn a_light_without_a_date_leaves_the_validity_out_of_the_match() {
    let mut project = FrameProject::new("Undated");
    project.time_zone = berlin();
    project
        .session
        .restore(light("u", "fits", None), FrameGroup::Lights);
    let reference = project.stacked_session().master_reference().unwrap();
    assert!(reference.nights.is_empty());
    let ended = flat_master("ended", 1, Some(validity(None, Some("2020-01-01"))));
    assert!(MasterMatcher::match_entry(&ended, &reference, false).fits());
}

#[test]
fn a_limited_master_is_proposed_only_for_the_session_it_covers() {
    let project = two_night_project();
    // `limited` is valid until the 20th and is newer, so it would rank first wherever it fits.
    let limited = flat_master(
        "limited",
        2_000_000,
        Some(validity(None, Some("2026-04-20"))),
    );
    let open = flat_master("open", 1_000_000, None);

    let suggestions = project.master_suggestions(&[limited, open]);

    let for_session = |session: &str| {
        suggestions
            .iter()
            .find(|found| {
                found.slot == MasterSlot::new(MasterKind::Flat, Some("CL"), Some(session))
            })
            .expect("a suggestion for the session")
    };
    let for_a = for_session(SESSION_A);
    let for_b = for_session(SESSION_B);
    assert_eq!(
        for_a.proposal().map(|found| found.entry.id.as_str()),
        Some("limited")
    );
    assert!(for_a.rejected.is_empty());
    assert_eq!(
        for_b.proposal().map(|found| found.entry.id.as_str()),
        Some("open")
    );
    assert_eq!(
        for_b
            .matches
            .iter()
            .map(|found| found.entry.id.as_str())
            .collect::<Vec<_>>(),
        vec!["open"]
    );
    assert_eq!(
        for_b
            .rejected
            .iter()
            .map(|found| found.entry.id.as_str())
            .collect::<Vec<_>>(),
        vec!["limited"]
    );
    assert_eq!(
        for_b.rejected[0]
            .failures()
            .iter()
            .map(|reason| reason.criterion)
            .collect::<Vec<_>>(),
        vec![MatchCriterion::Validity]
    );
}

#[test]
fn a_flat_is_valid_from_the_night_it_was_taken_in() {
    // A flat taken on the 21st at 18:00 UTC (20:00 in Berlin, night of the 21st) fits the 21st and not the 20th.
    let mut flat = flat_master("flat", 1, None);
    flat.captured_at = CaptureTime::parse("2026-04-21T18:00:00");
    let suggestions = two_night_project().master_suggestions(&[flat]);
    let proposal = |session: &str| {
        suggestions
            .iter()
            .find(|found| found.slot.session.as_deref() == Some(session))
            .and_then(|found| found.proposal().map(|proposal| proposal.entry.id.clone()))
    };
    assert_eq!(proposal(SESSION_A), None);
    assert_eq!(proposal(SESSION_B).as_deref(), Some("flat"));
}

// MARK: - Text (MasterValidityTextTests)

fn text_reference(nights: &[&str]) -> MasterMatchReference {
    let mut reference = MasterMatchReference::new(10, 10, 1);
    reference.nights = nights.iter().map(|night| night.to_string()).collect();
    reference.time_zone = utc();
    reference.style = TextStyle::Us;
    reference
}

fn flat_with(validity: MasterValidity) -> MasterEntry {
    flat_master("m", 1, Some(validity))
}

#[test]
fn the_summary_is_written_out_in_full() {
    let style = TextStyle::Us;
    let both = validity(Some("2026-04-20"), Some("2026-05-01"));
    assert_eq!(
        both.summary(style),
        "Valid from Apr 20, 2026 until May 1, 2026"
    );
    assert_eq!(
        validity(Some("2026-04-20"), None).summary(style),
        "Valid from Apr 20, 2026"
    );
    assert_eq!(
        validity(None, Some("2026-05-01")).summary(style),
        "Valid until May 1, 2026"
    );
    assert_eq!(
        both.summary(TextStyle::Gb),
        "Valid from 20 Apr 2026 until 1 May 2026"
    );
}

#[test]
fn the_reason_names_the_period_and_the_nights_outside_it() {
    let result = MasterMatcher::match_entry(
        &flat_with(validity(None, Some("2026-03-31"))),
        &text_reference(&["2026-04-20", "2026-04-21"]),
        false,
    );
    let failures = result.failures();
    let reason = failures
        .iter()
        .find(|reason| reason.criterion == MatchCriterion::Validity)
        .expect("a validity reason");
    assert_eq!(
        reason.message,
        "Valid until Mar 31, 2026, the lights are from the night of Apr 20, 2026, Apr 21, 2026"
    );
    // The nights inside the period are not named.
    let partly = MasterMatcher::match_entry(
        &flat_with(validity(None, Some("2026-04-20"))),
        &text_reference(&["2026-04-20", "2026-04-22"]),
        false,
    );
    assert_eq!(
        partly.failures()[0].message,
        "Valid until Apr 20, 2026, the lights are from the night of Apr 22, 2026"
    );
}

#[test]
fn more_than_three_nights_outside_end_with_an_ellipsis() {
    let nights = ["2026-04-20", "2026-04-21", "2026-04-22", "2026-04-23"];
    let result = MasterMatcher::match_entry(
        &flat_with(validity(None, Some("2026-03-31"))),
        &text_reference(&nights),
        false,
    );
    assert_eq!(
        result.failures()[0].message,
        "Valid until Mar 31, 2026, the lights are from the night of Apr 20, 2026, Apr 21, 2026, Apr 22, 2026, \u{2026}"
    );
    // Exactly three get no ellipsis.
    let three = MasterMatcher::match_entry(
        &flat_with(validity(None, Some("2026-03-31"))),
        &text_reference(&nights[..3]),
        false,
    );
    assert_eq!(
        three.failures()[0].message,
        "Valid until Mar 31, 2026, the lights are from the night of Apr 20, 2026, Apr 21, 2026, Apr 22, 2026"
    );
}

// MARK: - Clock (MasterCaptureNightClockTests)

fn flat_at(date_obs: &str, camera_clock: bool) -> MasterEntry {
    let mut flat = flat_master("f", 1, None);
    flat.captured_at = CaptureTime::parse(date_obs);
    flat.uses_camera_clock = camera_clock;
    flat
}

#[test]
fn the_capture_night_of_a_fits_master_is_read_in_the_project_zone() {
    // 2026-04-20T14:00Z is 10:00 on the 20th in New York (EDT, UTC-4): before local noon, so the night of the 19th.
    assert_eq!(
        flat_at("2026-04-20T14:00:00", false)
            .captured_night(&new_york())
            .as_deref(),
        Some("2026-04-19")
    );
    // 2026-04-20T23:30Z is 19:30 on the 20th in New York: the evening of the 20th.
    assert_eq!(
        flat_at("2026-04-20T23:30:00", false)
            .captured_night(&new_york())
            .as_deref(),
        Some("2026-04-20")
    );
}

#[test]
fn the_capture_night_of_a_camera_raw_master_is_read_in_utc_whatever_the_project_zone() {
    // The reading is the camera's wall clock: 14:00 is after noon, the night of the 20th, in any project zone.
    assert_eq!(
        flat_at("2026-04-20T14:00:00", true)
            .captured_night(&new_york())
            .as_deref(),
        Some("2026-04-20")
    );
    assert_eq!(
        flat_at("2026-04-20T23:30:00", true)
            .captured_night(&new_york())
            .as_deref(),
        Some("2026-04-20")
    );
}

#[test]
fn a_flat_starts_its_validity_with_the_night_read_the_same_way() {
    assert_eq!(
        flat_at("2026-04-20T14:00:00", false).effective_validity(&new_york()),
        validity(Some("2026-04-19"), None)
    );
    assert_eq!(
        flat_at("2026-04-20T14:00:00", true).effective_validity(&new_york()),
        validity(Some("2026-04-20"), None)
    );
}

// MARK: - Sidecar keys (ProjectMasterValidityKeyTests)

#[test]
fn a_master_written_again_under_the_same_name_loses_the_validity_of_its_predecessor() {
    let root = TempDir::new();
    let folder = root.join("masters");
    MasterFile::dark()
        .exposure(Some(60.0))
        .write(&folder, "master-dark.fits");
    MasterFile::flat()
        .exposure(Some(60.0))
        .write(&folder, "master-flat.fits");
    let masters = ProjectMasters::new(&folder);
    let find = |id: &str| {
        masters
            .masters()
            .into_iter()
            .find(|found| found.id == id)
            .unwrap()
    };
    masters
        .set_validity(
            Some(validity(None, Some("2026-03-01"))),
            &find("project:master-dark"),
        )
        .unwrap();
    masters
        .set_validity(
            Some(validity(None, Some("2026-03-02"))),
            &find("project:master-flat"),
        )
        .unwrap();

    // A later run builds the dark again under the same name; the flat is not touched.
    masters.clear_validity("master-dark.fits").unwrap();

    assert_eq!(
        find("project:master-dark").validity,
        None,
        "the new file does not inherit the old period"
    );
    assert_eq!(
        find("project:master-flat").validity,
        Some(validity(None, Some("2026-03-02")))
    );
}

#[test]
fn clearing_the_validity_compares_the_name_without_regard_to_letter_case() {
    let root = TempDir::new();
    // A file renamed by hand ("Master-Dark.fits") and a run that now writes "master-dark.fits" name the same file on a case-insensitive disk.
    let text = r#"{"Master-Dark": {"until": "2026-03-01"}, "master-dark": {"until": "2026-03-02"}, "master-flat": {"until": "2026-03-03"}}"#;
    let path = root.join(ProjectMasters::VALIDITY_FILE_NAME);
    std::fs::write(&path, text).unwrap();

    ProjectMasters::new(root.path())
        .clear_validity("master-dark.fits")
        .unwrap();

    assert_eq!(
        common::read_json(&path),
        json!({"master-flat": {"until": "2026-03-03"}})
    );
}
