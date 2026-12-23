//! Swift: `MasterNamingTests` (SIDEREA-246). `StackingPipeline.savedFileName`/`libraryName` are `MasterNaming::saved_file_name` and
//! `library_name` here. `StackingPipeline.builtMasterSlots` of Swift belongs to the pipeline (SIDEREA-247); the provisional
//! `calibration_matrix::built_master_slots` stands in for it in the two tests that need it.

mod common;
mod masters_support;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use common::{FrameSpec, TempDir, add_frames, write_frame};
use masters_support::MasterFile;
use stack_core::FrameType;
use stack_stacking::calibration_matrix::built_master_slots;
use stack_stacking::time::CaptureTime;
use stack_stacking::{MasterKind, MasterLibrary, MasterNaming, MasterSlot, StackingSession};

const KIND_TAIL: &str = " \u{2013} Dark 180 s.fits";

fn write_master(
    directory: &TempDir,
    name: &str,
    frame_type: FrameType,
    exposure: Option<f64>,
    filter: Option<&str>,
) -> PathBuf {
    MasterFile::new(frame_type)
        .exposure(exposure)
        .gain(None)
        .temperature(None)
        .filter(filter)
        .write(directory.path(), name)
}

fn saved(master: &std::path::Path, name: &str) -> String {
    MasterNaming::saved_file_name(master, Some(name), None)
}

// MARK: Names

#[test]
fn replaces_characters_file_names_cannot_hold_and_trims_whitespace() {
    let sanitized = MasterNaming::sanitized_default;
    assert_eq!(sanitized("  NGC 281  "), "NGC 281");
    assert_eq!(sanitized("2026/04/20: M31"), "2026-04-20- M31");
    assert_eq!(sanitized("a\nb"), "a b");
    assert_eq!(sanitized("   "), "");
    // A leading dot would hide the file in Finder.
    assert_eq!(sanitized(".hidden"), "hidden");
    assert_eq!(sanitized("...x"), "x");
    assert_eq!(sanitized(".."), "");
    assert_eq!(sanitized(". ."), "");
    assert_eq!(sanitized(" . x"), "x");
    assert_eq!(sanitized("a\\b"), "a-b");
}

#[test]
fn replaces_the_characters_windows_refuses_and_control_characters() {
    let sanitized = MasterNaming::sanitized_default;
    assert_eq!(sanitized("a*b?c\"d<e>f|g"), "a-b-c-d-e-f-g");
    // NUL, bell, tab and DEL are control characters; a line break stays a space.
    assert_eq!(sanitized("a\u{0}b\u{7}c\td\u{7F}e"), "a-b-c-d-e");
    assert_eq!(sanitized("a\r\nb"), "a b");
    // Several line breaks in a row are one blank; the blanks that were typed stay.
    assert_eq!(sanitized("a\n\r\n\nb"), "a b");
    assert_eq!(sanitized("a  b"), "a  b");
    // Letters of any script, spaces, dashes and dots inside the name stay.
    assert_eq!(
        sanitized("Gr\u{f6}\u{df}e 1.5 \u{2013} \u{c4}pfel (neu)"),
        "Gr\u{f6}\u{df}e 1.5 \u{2013} \u{c4}pfel (neu)"
    );
}

#[test]
fn caps_the_length_without_leaving_trailing_blanks() {
    assert_eq!(
        MasterNaming::sanitized_default(&"x".repeat(500)),
        "x".repeat(MasterNaming::MAX_BYTES)
    );
    // The cut falls on a blank: it does not stay behind.
    let at_the_limit = format!("{} yyyy", "x".repeat(MasterNaming::MAX_BYTES - 1));
    assert_eq!(
        MasterNaming::sanitized_default(&at_the_limit),
        "x".repeat(MasterNaming::MAX_BYTES - 1)
    );
    assert_eq!(MasterNaming::sanitized("abcdef", 3), "abc");
    assert_eq!(MasterNaming::sanitized_default("short"), "short");
}

#[test]
fn the_file_name_is_the_name_followed_by_the_kind_like_the_library_name() {
    let root = TempDir::new();
    let dark = write_master(
        &root,
        "master-dark.fits",
        FrameType::Dark,
        Some(180.0),
        None,
    );
    let flat = write_master(&root, "master-flat.fits", FrameType::Flat, None, Some("CL"));
    let bias = write_master(&root, "master-bias.fits", FrameType::Bias, None, None);

    assert_eq!(
        saved(&dark, "2026-04-20 NGC281"),
        "2026-04-20 NGC281 \u{2013} Dark 180 s.fits"
    );
    assert_eq!(
        saved(&flat, "2026-04-20 NGC281"),
        "2026-04-20 NGC281 \u{2013} Flat CL.fits"
    );
    assert_eq!(
        saved(&bias, "2026-04-20 NGC281"),
        "2026-04-20 NGC281 \u{2013} Bias.fits"
    );
    // The file and the library show the same name.
    assert_eq!(
        MasterNaming::library_name(&dark, Some("2026-04-20 NGC281"), None).as_deref(),
        Some("2026-04-20 NGC281 \u{2013} Dark 180 s")
    );
}

#[test]
fn the_file_name_has_no_characters_a_file_system_refuses() {
    let root = TempDir::new();
    let flat = write_master(
        &root,
        "master-flat.fits",
        FrameType::Flat,
        None,
        Some("L/R"),
    );
    let dark = write_master(&root, "master-dark.fits", FrameType::Dark, Some(60.0), None);

    assert_eq!(
        saved(&flat, " 04/20: M31 "),
        "04-20- M31 \u{2013} Flat L-R.fits"
    );
    assert_eq!(
        saved(&dark, "Core \"A\"? <b>|c*"),
        "Core -A-- -b--c- \u{2013} Dark 60 s.fits"
    );
    // The library shows the same sanitized prefix.
    assert_eq!(
        MasterNaming::library_name(&dark, Some("M31: Core/Halo"), None).as_deref(),
        Some("M31- Core-Halo \u{2013} Dark 60 s")
    );
}

#[test]
fn a_long_name_is_cut_but_the_kind_stays_at_the_end() {
    let root = TempDir::new();
    let dark = write_master(
        &root,
        "master-dark.fits",
        FrameType::Dark,
        Some(180.0),
        None,
    );

    let file_name = saved(&dark, &"n".repeat(400));

    // The name takes all the room the kind leaves: the whole file name is the 255 bytes a file system allows.
    assert_eq!(file_name, format!("{}{KIND_TAIL}", "n".repeat(235)));
    assert_eq!(file_name.len(), MasterNaming::MAX_FILE_NAME_BYTES);
}

#[test]
fn a_long_name_of_umlauts_stays_within_the_bytes_of_a_file_name_and_the_file_can_be_written() {
    let root = TempDir::new();
    let dark = write_master(
        &root,
        "master-dark.fits",
        FrameType::Dark,
        Some(180.0),
        None,
    );
    // 300 characters, but 600 bytes: a file name holds 255 bytes, not 255 characters.
    let name = "\u{e4}".repeat(300);

    let file_name = saved(&dark, &name);

    assert!(file_name.len() <= 255);
    assert!(file_name.ends_with(KIND_TAIL));
    let typed = &file_name[..file_name.len() - KIND_TAIL.len()];
    // Only whole characters are left of the name, as many as fit next to the kind.
    assert_eq!(typed.chars().count(), 117);
    assert!(typed.chars().all(|character| character == '\u{e4}'));
    // The library shows the same text as the file.
    assert_eq!(
        MasterNaming::library_name(&dark, Some(&name), None).map(|name| format!("{name}.fits")),
        Some(file_name.clone())
    );
    let copy = root.join("masters").join(&file_name);
    std::fs::create_dir_all(copy.parent().unwrap()).unwrap();
    assert!(std::fs::copy(&dark, &copy).is_ok());
    assert!(copy.exists());
}

#[test]
fn a_long_filter_and_session_title_keep_the_kind_and_only_the_typed_name_gives_way() {
    let root = TempDir::new();
    // A FITS card holds about 68 characters, so a filter is never longer; the session's title is the user's.
    let filter = "F".repeat(50);
    let flat = write_master(
        &root,
        "master-flat.fits",
        FrameType::Flat,
        None,
        Some(&filter),
    );
    let session = "\u{fc}".repeat(40);
    let tail = format!(" \u{2013} Flat {filter} \u{b7} {session}.fits");

    let file_name =
        MasterNaming::saved_file_name(&flat, Some(&"\u{e4}".repeat(100)), Some(&session));

    assert!(file_name.len() <= 255);
    assert!(file_name.ends_with(&tail));
    let typed = &file_name[..file_name.len() - tail.len()];
    assert!(!typed.is_empty() && typed.chars().all(|character| character == '\u{e4}'));
    let copy = root.join(&file_name);
    assert!(std::fs::copy(&flat, &copy).is_ok());
    assert!(copy.exists());
}

#[test]
fn a_title_that_fills_the_whole_file_name_leaves_no_room_for_the_typed_name() {
    let root = TempDir::new();
    let flat = write_master(&root, "master-flat.fits", FrameType::Flat, None, Some("CL"));

    let file_name = MasterNaming::saved_file_name(&flat, Some("nnn"), Some(&"\u{fc}".repeat(300)));

    assert!(file_name.len() <= 255);
    // The kind stays at the start of what is left, the file keeps its extension, and the name gave way.
    assert!(
        file_name.starts_with("Flat CL \u{b7} \u{fc}\u{fc}\u{fc}")
            && file_name.ends_with("\u{fc}.fits")
    );
    assert!(!file_name.contains("nnn"));
}

#[test]
fn the_cap_counts_utf8_bytes_and_never_cuts_inside_a_character() {
    // "ä" is two bytes: three fit in 7 bytes, not a half of the fourth.
    assert_eq!(
        MasterNaming::sanitized("\u{e4}\u{e4}\u{e4}\u{e4}", 7),
        "\u{e4}\u{e4}\u{e4}"
    );
    assert_eq!(
        MasterNaming::sanitized("\u{e4}\u{e4}\u{e4}\u{e4}", 8),
        "\u{e4}\u{e4}\u{e4}\u{e4}"
    );
    // "e" + combining acute is one character of three bytes; a family emoji is one character of 18 bytes.
    let accents = "e\u{301}".repeat(10);
    assert_eq!(MasterNaming::sanitized(&accents, 10).chars().count(), 6);
    let family = "ab\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    assert_eq!(MasterNaming::sanitized(family, 19), "ab");
    assert_eq!(MasterNaming::sanitized(family, 20), family);
    assert_eq!(MasterNaming::sanitized("abc", 0), "");
}

#[test]
fn without_a_name_the_master_keeps_its_fixed_file_name() {
    let root = TempDir::new();
    let dark = write_master(
        &root,
        "master-dark.fits",
        FrameType::Dark,
        Some(180.0),
        None,
    );

    assert_eq!(
        MasterNaming::saved_file_name(&dark, None, None),
        "master-dark.fits"
    );
    assert_eq!(
        MasterNaming::saved_file_name(&dark, Some(""), None),
        "master-dark.fits"
    );
    assert_eq!(
        MasterNaming::saved_file_name(&dark, Some("   "), None),
        "master-dark.fits"
    );
}

// MARK: Slots and capture dates

fn frame(folder: &TempDir, group: &str, name: &str, spec: FrameSpec, date_obs: Option<&str>) {
    let spec = match date_obs {
        Some(date) => spec.date_obs(date),
        None => spec,
    };
    write_frame(&folder.join(group), name, &spec);
}

fn session_of(paths: &[PathBuf]) -> StackingSession {
    let mut session = StackingSession::default();
    add_frames(&mut session, paths);
    session
}

fn session_in(root: &TempDir) -> StackingSession {
    session_of(&[root.path().to_path_buf()])
}

fn slot(kind: MasterKind, label: Option<&str>) -> MasterSlot {
    MasterSlot::new(kind, label, None)
}

/// Bias from night 1, darks of 60 s and 180 s from night 2 and 3, flats CL and DB from night 4 and 5; lights of 180 s in CL and DB.
fn several_nights(root: &TempDir) {
    for index in 0..2 {
        frame(
            root,
            "bias",
            &format!("b{index}.fits"),
            FrameSpec::bias().exposure(0.0),
            Some(&format!("2026-04-1{}T22:00:00", index + 8)),
        );
        frame(
            root,
            "darks",
            &format!("d60-{index}.fits"),
            FrameSpec::dark().exposure(60.0),
            Some(&format!("2026-04-2{index}T22:00:00")),
        );
        frame(
            root,
            "darks",
            &format!("d180-{index}.fits"),
            FrameSpec::dark().exposure(180.0),
            Some(&format!("2026-04-2{}T22:00:00", index + 5)),
        );
        frame(
            root,
            "flats",
            &format!("fcl{index}.fits"),
            FrameSpec::flat().exposure(1.0).filter("CL"),
            Some(&format!("2026-05-0{}T10:00:00", index + 1)),
        );
        frame(
            root,
            "flats",
            &format!("fdb{index}.fits"),
            FrameSpec::flat().exposure(1.0).filter("DB"),
            Some(&format!("2026-05-1{index}T10:00:00")),
        );
    }
    frame(
        root,
        "lights",
        "lcl.fits",
        FrameSpec::light().exposure(180.0).filter("CL"),
        Some("2026-06-01T22:00:00"),
    );
    frame(
        root,
        "lights",
        "ldb.fits",
        FrameSpec::light().exposure(180.0).filter("DB"),
        Some("2026-06-01T23:00:00"),
    );
}

#[test]
fn each_slot_has_the_capture_date_of_its_own_frames() {
    let root = TempDir::new();
    several_nights(&root);
    let session = session_in(&root);

    // The night of the earliest frame of the set, not of all calibration frames (the flats are taken at 10:00, the morning of the night before).
    assert_eq!(
        session
            .master_capture_date(&slot(MasterKind::Bias, None))
            .as_deref(),
        Some("2026-04-18")
    );
    assert_eq!(
        session
            .master_capture_date(&slot(MasterKind::Dark, Some("60")))
            .as_deref(),
        Some("2026-04-20")
    );
    assert_eq!(
        session
            .master_capture_date(&slot(MasterKind::Dark, Some("180")))
            .as_deref(),
        Some("2026-04-25")
    );
    assert_eq!(
        session
            .master_capture_date(&slot(MasterKind::Flat, Some("CL")))
            .as_deref(),
        Some("2026-04-30")
    );
    // Filters compare ignoring case, like the sets do.
    assert_eq!(
        session
            .master_capture_date(&slot(MasterKind::Flat, Some("db")))
            .as_deref(),
        Some("2026-05-09")
    );
    // No such set, and lights are not masters.
    assert_eq!(
        session.master_capture_date(&slot(MasterKind::Dark, Some("300"))),
        None
    );
    assert_eq!(
        session.master_capture_date(&slot(MasterKind::Flat, Some("Ha"))),
        None
    );
}

#[test]
fn the_library_and_the_master_name_read_a_date_obs_like_the_capture_nights_do() {
    // (DATE-OBS, the UTC day it stands for, the night it belongs to; None where it is no date). One reader decides for all three: the
    // capture night, the library's capture date and the name a master gets.
    let samples: [(&str, Option<&str>, Option<&str>); 13] = [
        (
            "2026-04-20T22:15:03.250",
            Some("2026-04-20"),
            Some("2026-04-20"),
        ),
        (
            "2026-04-20T23:59:59Z",
            Some("2026-04-20"),
            Some("2026-04-20"),
        ),
        (
            "2026-04-20 22:15:03",
            Some("2026-04-20"),
            Some("2026-04-20"),
        ),
        ("2026-04-20", Some("2026-04-20"), Some("2026-04-19")),
        (
            " 2026-04-20T22:15:03 ",
            Some("2026-04-20"),
            Some("2026-04-20"),
        ),
        (
            "2028-02-29T00:00:00",
            Some("2028-02-29"),
            Some("2028-02-28"),
        ),
        ("2026-04-20T22:15:03+02:00", None, None),
        ("2026-04-20T22:15:03-05:00", None, None),
        ("2026-13-45", None, None),
        ("2026-04-31", None, None),
        ("2026-04-20T25:00:00", None, None),
        ("not a date", None, None),
        ("2026-04", None, None),
    ];
    for (index, (text, day, night)) in samples.into_iter().enumerate() {
        let root = TempDir::new();
        frame(
            &root,
            "darks",
            "d.fits",
            FrameSpec::dark().exposure(60.0),
            Some(text),
        );
        let master = MasterFile::dark()
            .exposure(Some(60.0))
            .date_obs(text)
            .write(&root.join("library"), &format!("m{index}.fits"));
        let library = MasterLibrary::new(root.join("Masters"));
        let entry = library.add(&master, None).unwrap();

        assert_eq!(
            session_in(&root)
                .master_capture_date(&slot(MasterKind::Dark, Some("60")))
                .as_deref(),
            night,
            "name of {text}"
        );
        assert_eq!(
            entry.captured_at,
            CaptureTime::parse(text),
            "library date of {text}"
        );
        assert_eq!(
            entry.captured_at.map(CaptureTime::utc_day).as_deref(),
            day,
            "library day of {text}"
        );
    }
}

#[test]
fn a_slot_whose_frames_have_no_readable_date_has_none() {
    let root = TempDir::new();
    frame(
        &root,
        "darks",
        "d0.fits",
        FrameSpec::dark().exposure(60.0),
        None,
    );
    frame(
        &root,
        "darks",
        "d1.fits",
        FrameSpec::dark().exposure(60.0),
        Some("not a date"),
    );
    frame(
        &root,
        "darks",
        "d2.fits",
        FrameSpec::dark().exposure(180.0),
        Some("2026-04-20T22:00:00"),
    );

    let session = session_in(&root);

    assert_eq!(
        session.master_capture_date(&slot(MasterKind::Dark, Some("60"))),
        None
    );
    assert_eq!(
        session
            .master_capture_date(&slot(MasterKind::Dark, Some("180")))
            .as_deref(),
        Some("2026-04-20")
    );
    assert_eq!(
        StackingSession::default().master_capture_date(&slot(MasterKind::Bias, None)),
        None
    );
}

#[test]
fn the_slots_a_run_builds_are_the_ones_the_lights_need_and_no_finished_master_replaces() {
    let root = TempDir::new();
    several_nights(&root);
    // A dark that no light needs (the lights are 180 s; the 60 s dark is not the nearest one) is not built.
    let session = session_in(&root);
    let bias = slot(MasterKind::Bias, None);
    let dark180 = slot(MasterKind::Dark, Some("180"));
    let dark60 = slot(MasterKind::Dark, Some("60"));
    let cl = slot(MasterKind::Flat, Some("CL"));
    let db = slot(MasterKind::Flat, Some("DB"));
    let premade = |slots: &[&MasterSlot]| -> BTreeSet<MasterSlot> {
        slots.iter().map(|slot| (*slot).clone()).collect()
    };

    assert_eq!(
        built_master_slots(&session, &BTreeSet::new()),
        vec![bias.clone(), dark180.clone(), cl.clone(), db.clone()]
    );
    assert_eq!(
        built_master_slots(&session, &premade(&[&dark180, &db])),
        vec![bias.clone(), cl.clone()]
    );
    assert!(built_master_slots(&session, &premade(&[&bias, &dark180, &cl, &db])).is_empty());
    // A kind-wide finished master serves every slot of its kind.
    assert_eq!(
        built_master_slots(&session, &premade(&[&slot(MasterKind::Flat, None)])),
        vec![bias.clone(), dark180.clone()]
    );

    // Without lights nothing is replaced and every set is built.
    let no_lights = session_of(&[root.join("bias"), root.join("darks"), root.join("flats")]);
    assert_eq!(
        built_master_slots(&no_lights, &premade(&[&bias])),
        vec![bias, dark60, dark180, cl, db]
    );
    assert!(built_master_slots(&StackingSession::default(), &BTreeSet::new()).is_empty());
}

#[test]
fn a_single_finished_master_file_is_used_as_it_is_and_has_no_slot_to_name() {
    let root = TempDir::new();
    MasterFile::bias()
        .exposure(Some(10.0))
        .date_obs("2020-01-01T00:00:00")
        .write(&root.join("bias"), "b.fits");
    frame(
        &root,
        "darks",
        "d0.fits",
        FrameSpec::dark().exposure(10.0).size(4, 4),
        Some("2026-04-20T22:00:00"),
    );
    frame(
        &root,
        "darks",
        "d1.fits",
        FrameSpec::dark().exposure(10.0).size(4, 4),
        Some("2026-04-20T22:01:00"),
    );

    assert_eq!(
        built_master_slots(&session_in(&root), &BTreeSet::new()),
        vec![slot(MasterKind::Dark, Some("10"))]
    );
}

#[test]
fn a_name_that_leaves_nothing_once_sanitized_counts_as_not_typed() {
    let root = TempDir::new();
    several_nights(&root);
    let session = session_in(&root);
    let dark = slot(MasterKind::Dark, Some("180"));
    let cl = slot(MasterKind::Flat, Some("CL"));
    let db = slot(MasterKind::Flat, Some("DB"));
    let overrides = BTreeMap::from([
        (dark.clone(), ".".to_string()),
        (cl.clone(), " ... ".to_string()),
        (db.clone(), "/".to_string()),
    ]);

    let names = session.built_master_names(&[dark.clone(), cl.clone(), db.clone()], &overrides);

    // Dots alone would make no file name; the capture date takes their place. A slash becomes "-", which is a name.
    assert_eq!(names[&dark], "2026-04-25");
    assert_eq!(names[&cl], "2026-04-30");
    assert_eq!(names[&db], "/");
    assert_eq!(MasterNaming::sanitized_default(&names[&db]), "-");
}

#[test]
fn the_name_of_a_slot_is_what_the_user_typed_else_its_capture_date_else_nothing() {
    let root = TempDir::new();
    several_nights(&root);
    // The bias has no date at all.
    std::fs::remove_dir_all(root.join("bias")).unwrap();
    frame(
        &root,
        "bias",
        "b.fits",
        FrameSpec::bias().exposure(0.0),
        None,
    );
    frame(
        &root,
        "bias",
        "b2.fits",
        FrameSpec::bias().exposure(0.0),
        None,
    );
    let session = session_in(&root);
    let bias = slot(MasterKind::Bias, None);
    let dark = slot(MasterKind::Dark, Some("180"));
    let cl = slot(MasterKind::Flat, Some("CL"));
    let db = slot(MasterKind::Flat, Some("DB"));
    let overrides = BTreeMap::from([
        (dark.clone(), "  My dark ".to_string()),
        (cl.clone(), "   ".to_string()),
        (bias.clone(), "Bias night".to_string()),
    ]);

    let names = session.built_master_names(
        &[bias.clone(), dark.clone(), cl.clone(), db.clone()],
        &overrides,
    );

    assert_eq!(names[&dark], "My dark");
    assert_eq!(names[&bias], "Bias night");
    // Blank counts as not typed.
    assert_eq!(names[&cl], "2026-04-30");
    assert_eq!(names[&db], "2026-05-09");
    // No override and no date: no name, so the master keeps its fixed file name.
    assert!(
        !session
            .built_master_names(std::slice::from_ref(&bias), &BTreeMap::new())
            .contains_key(&bias)
    );
    // A slot that is not asked for gets nothing, even with an override.
    let other = BTreeMap::from([(db.clone(), "x".to_string())]);
    assert!(
        !session
            .built_master_names(std::slice::from_ref(&cl), &other)
            .contains_key(&db)
    );
}
