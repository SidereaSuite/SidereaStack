//! Swift: `MasterListingTests` (SIDEREA-246). The `th_TH` test (Gregorian dates under a Buddhist-calendar locale) is a locale test and
//! is not ported: the Rust core writes English only (localization is SIDEREA-252) and always the Gregorian calendar.

mod masters_support;

use std::collections::BTreeMap;

use masters_support::entry;
use stack_stacking::time::{TextStyle, Zone};
use stack_stacking::{
    MasterChoice, MasterEntry, MasterKind, MasterListSection, MasterListing, MasterSlot,
};

/// The Swift `master(...)` helper: gain 120, -10.1 °C, 180 s, 40 frames, created 2001-09-09 01:46:40 UTC.
fn master(kind: MasterKind, id: &str) -> MasterEntry {
    let mut master = entry(id, kind);
    master.gain = Some(120.0);
    master.temperature = Some(-10.1);
    master.exposure_time = Some(180.0);
    master.source_frame_count = Some(40);
    master.created_at = 1_000_000_000;
    master
}

fn sections(
    masters: &[MasterEntry],
    choices: &BTreeMap<MasterSlot, MasterChoice>,
    zone: &Zone,
) -> Vec<MasterListSection> {
    MasterListing::sections(masters, choices, zone, TextStyle::Us)
}

fn plain(masters: &[MasterEntry]) -> Vec<MasterListSection> {
    sections(masters, &BTreeMap::new(), &Zone::utc())
}

fn slot(kind: MasterKind) -> MasterSlot {
    MasterSlot::new(kind, None, None)
}

#[test]
fn groups_by_kind_in_bias_dark_flat_order_and_skips_kinds_without_masters() {
    let masters = [
        master(MasterKind::Flat, "f1"),
        master(MasterKind::Bias, "b1"),
        master(MasterKind::Flat, "f2"),
    ];

    let sections = plain(&masters);

    assert_eq!(
        sections
            .iter()
            .map(|section| section.kind)
            .collect::<Vec<_>>(),
        vec![MasterKind::Bias, MasterKind::Flat]
    );
    assert_eq!(
        sections
            .iter()
            .map(MasterListSection::count)
            .collect::<Vec<_>>(),
        vec![1, 2]
    );
    // The library's order (newest first) is kept inside a section.
    assert_eq!(
        sections[1]
            .rows
            .iter()
            .map(|row| row.id())
            .collect::<Vec<_>>(),
        vec!["f1", "f2"]
    );
}

#[test]
fn shows_exposure_gain_and_temperature_with_a_real_minus() {
    let row = plain(&[master(MasterKind::Dark, "d")])
        .remove(0)
        .rows
        .remove(0);

    assert_eq!(row.values, "180 s · g120 · \u{2212}10.1 °C");
}

#[test]
fn leaves_out_what_the_header_does_not_say_instead_of_showing_dashes() {
    let mut bare = master(MasterKind::Dark, "d");
    bare.gain = None;
    bare.temperature = None;
    bare.exposure_time = Some(0.5);

    let row = plain(&[bare]).remove(0).rows.remove(0);

    assert_eq!(row.values, "0.5 s");
}

#[test]
fn details_name_filter_camera_and_source_frames_but_not_missing_parts() {
    let mut full = master(MasterKind::Flat, "f");
    full.camera = Some("ASI2600MC".to_string());
    full.filter = Some("Ha".to_string());
    full.source_frame_count = Some(30);
    let full_row = plain(&[full]).remove(0).rows.remove(0);
    let parts: Vec<&str> = full_row.details.split(" · ").collect();

    assert_eq!(parts.len(), 4);
    assert_eq!(parts[0], "Ha");
    assert_eq!(parts[1], "ASI2600MC");
    assert!(parts[2].contains("30"));
    assert_eq!(parts[3], "Created Sep 9, 2001"); // 1 000 000 000 s is 2001-09-09 01:46:40 UTC

    let mut sparse = master(MasterKind::Dark, "d");
    sparse.source_frame_count = None;
    let details = plain(&[sparse]).remove(0).rows.remove(0).details;
    assert_eq!(details.split(" · ").count(), 1); // only the creation day
}

#[test]
fn marks_only_the_master_the_project_accepted() {
    let masters = [
        master(MasterKind::Dark, "d1"),
        master(MasterKind::Dark, "d2"),
        master(MasterKind::Flat, "f1"),
    ];
    let choices = BTreeMap::from([
        (slot(MasterKind::Dark), MasterChoice::Accepted("d2".into())),
        (slot(MasterKind::Flat), MasterChoice::Declined),
    ]);

    let used: Vec<String> = sections(&masters, &choices, &Zone::utc())
        .iter()
        .flat_map(|section| section.rows.iter())
        .filter(|row| row.is_used_by_project)
        .map(|row| row.id().to_string())
        .collect();

    assert_eq!(used, vec!["d2"]);
}

#[test]
fn an_accepted_id_of_another_kind_marks_nothing() {
    let choices = BTreeMap::from([(slot(MasterKind::Flat), MasterChoice::Accepted("x".into()))]);

    let sections = sections(&[master(MasterKind::Dark, "x")], &choices, &Zone::utc());

    assert!(
        sections
            .iter()
            .flat_map(|section| section.rows.iter())
            .all(|row| !row.is_used_by_project)
    );
}

#[test]
fn an_empty_library_has_no_sections() {
    assert!(plain(&[]).is_empty());
}

#[test]
fn the_date_is_the_day_and_the_abbreviated_month_of_the_creation_time() {
    // Noon UTC, so the day is the same in every time zone: 9 September 2001.
    let mut noon = master(MasterKind::Dark, "d");
    noon.source_frame_count = None;
    noon.created_at = 1_000_036_800;

    let row = plain(&[noon]).remove(0).rows.remove(0);

    assert_eq!(row.details, "Created Sep 9, 2001");
}

#[test]
fn the_date_follows_the_given_time_zone() {
    // 2001-09-09 23:30 UTC is already the 10th in Berlin (UTC+2 in summer).
    let mut late_evening = master(MasterKind::Dark, "d");
    late_evening.source_frame_count = None;
    late_evening.created_at = 1_000_078_200;
    let entries = [late_evening];

    let in_utc = sections(&entries, &BTreeMap::new(), &Zone::utc())
        .remove(0)
        .rows
        .remove(0);
    let in_berlin = sections(
        &entries,
        &BTreeMap::new(),
        &Zone::from_identifier("Europe/Berlin").unwrap(),
    )
    .remove(0)
    .rows
    .remove(0);

    assert_eq!(in_utc.details, "Created Sep 9, 2001");
    assert_eq!(in_berlin.details, "Created Sep 10, 2001");
}

#[test]
fn the_capture_night_wins_over_the_creation_date() {
    // Built on 9 September 2001, captured 2026-04-20 23:30 UTC: the night of the 20th in UTC, and in Berlin (01:30 on the 21st) too.
    let mut flat = master(MasterKind::Flat, "f");
    flat.source_frame_count = None;
    flat.created_at = 1_000_036_800;
    flat.captured_at = Some(1_776_727_800);

    let row = sections(
        &[flat],
        &BTreeMap::new(),
        &Zone::from_identifier("Europe/Berlin").unwrap(),
    )
    .remove(0)
    .rows
    .remove(0);

    assert_eq!(row.details, "Night of Apr 20, 2026");
}

#[test]
fn a_single_source_frame_is_not_pluralized() {
    let with = |frames: i64| {
        let mut dark = master(MasterKind::Dark, "d");
        dark.source_frame_count = Some(frames);
        plain(&[dark]).remove(0).rows.remove(0)
    };

    assert_eq!(with(1).details.split(" · ").next(), Some("1 frame"));
    assert_eq!(with(2).details.split(" · ").next(), Some("2 frames"));
}

#[test]
fn sections_are_titled_bias_darks_and_flats() {
    let sections = plain(&[
        master(MasterKind::Flat, "f"),
        master(MasterKind::Dark, "d"),
        master(MasterKind::Bias, "b"),
    ]);

    assert_eq!(
        sections
            .iter()
            .map(MasterListSection::title)
            .collect::<Vec<_>>(),
        vec!["Bias", "Darks", "Flats"]
    );
}

#[test]
fn a_master_is_used_by_the_project_only_when_its_kind_accepted_exactly_it() {
    let dark = master(MasterKind::Dark, "d1");
    let accepted = |id: &str| (slot(MasterKind::Dark), MasterChoice::Accepted(id.into()));

    assert!(dark.is_accepted_in(&BTreeMap::from([accepted("d1")])));
    assert!(dark.is_accepted_in(&BTreeMap::from([
        accepted("d1"),
        (slot(MasterKind::Flat), MasterChoice::Declined),
    ])));
    assert!(!dark.is_accepted_in(&BTreeMap::from([accepted("d2")])));
    assert!(!dark.is_accepted_in(&BTreeMap::from([(
        slot(MasterKind::Dark),
        MasterChoice::Declined
    )])));
    assert!(!dark.is_accepted_in(&BTreeMap::new()));
    // The id alone does not count; the choice has to be the one of the master's own kind.
    assert!(!dark.is_accepted_in(&BTreeMap::from([(
        slot(MasterKind::Flat),
        MasterChoice::Accepted("d1".into())
    )])));
}
