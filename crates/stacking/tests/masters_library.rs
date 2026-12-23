//! Swift: `MasterLibraryTests` (SIDEREA-246). The test `aMasterFromAStackingRunGoesInWithOneCall` runs the pipeline's master step and
//! is ported with the pipeline (SIDEREA-247).

mod common;
mod masters_support;

use common::TempDir;
use masters_support::{
    FULL_HEADER, MasterFile, index_path, modified_seconds, moment, names_in, read_index,
    set_modified, write_index,
};
use serde_json::Value;
use stack_io::FitsReader;
use stack_stacking::{MasterKind, MasterLibrary, MasterLibraryError};

fn library_in(directory: &TempDir) -> MasterLibrary {
    MasterLibrary::new(directory.join("Masters"))
}

#[test]
fn stores_a_master_as_a_copy_with_what_its_header_says() {
    let directory = TempDir::new();
    let source = MasterFile::dark()
        .cards(&FULL_HEADER)
        .write(directory.path(), "master-dark.fits");
    let library = library_in(&directory);

    let entry = library.add(&source, None).unwrap();

    assert_eq!(entry.kind, MasterKind::Dark);
    assert_eq!(entry.camera.as_deref(), Some("ZWO ASI294MC"));
    assert_eq!(entry.gain, Some(100.0));
    assert_eq!(entry.temperature, Some(-10.0));
    assert_eq!(entry.exposure_time, Some(120.0));
    assert_eq!((entry.width, entry.height, entry.channel_count), (4, 4, 1));
    assert_eq!(entry.filter, None);
    assert!(entry.is_bias_subtracted);
    assert_eq!(entry.source_frame_count, Some(12));
    // 2026-10-24T22:00:00 UTC, fixed so that reading the value as local time shows up.
    assert_eq!(entry.created_at, 1_792_879_200);
    assert_eq!(entry.name, "master-dark");
    let stored = library.url_for(&entry);
    assert_ne!(stored, source);
    assert_eq!(
        std::fs::read(&stored).unwrap(),
        std::fs::read(&source).unwrap()
    );
    assert!(source.exists());
}

#[test]
fn keeps_the_filter_of_a_flat_and_leaves_legacy_fields_none() {
    let directory = TempDir::new();
    let source = MasterFile::flat().write(directory.path(), "old-flat.fits");
    let library = library_in(&directory);

    let entry = library.add(&source, Some("Flat L")).unwrap();

    assert_eq!(entry.kind, MasterKind::Flat);
    assert_eq!(entry.filter.as_deref(), Some("L"));
    assert_eq!(entry.camera, None);
    assert_eq!(entry.source_frame_count, None);
    assert!(!entry.is_bias_subtracted);
    assert_eq!(entry.name, "Flat L");
}

#[test]
fn finds_stored_masters_again_through_a_new_instance() {
    let directory = TempDir::new();
    let folder = directory.join("Masters");
    let dark = MasterLibrary::new(&folder)
        .add(
            &MasterFile::dark()
                .cards(&FULL_HEADER)
                .write(directory.path(), "dark.fits"),
            None,
        )
        .unwrap();
    let bias = MasterLibrary::new(&folder)
        .add(
            &MasterFile::bias().write(directory.path(), "bias.fits"),
            None,
        )
        .unwrap();

    let reopened = MasterLibrary::new(&folder);

    let ids: std::collections::BTreeSet<String> = reopened
        .masters()
        .unwrap()
        .into_iter()
        .map(|entry| entry.id)
        .collect();
    assert_eq!(
        ids,
        [dark.id.clone(), bias.id.clone()].into_iter().collect()
    );
    assert_eq!(reopened.master(&dark.id).unwrap(), Some(dark));
    assert_eq!(reopened.master("missing").unwrap(), None);
}

#[test]
fn deleting_removes_the_file_and_the_entry() {
    let directory = TempDir::new();
    let folder = directory.join("Masters");
    let library = MasterLibrary::new(&folder);
    let kept = library
        .add(
            &MasterFile::bias().write(directory.path(), "bias.fits"),
            None,
        )
        .unwrap();
    let doomed = library
        .add(
            &MasterFile::dark().write(directory.path(), "dark.fits"),
            None,
        )
        .unwrap();

    library.remove(&doomed.id).unwrap();

    assert!(!library.url_for(&doomed).exists());
    let ids: Vec<String> = MasterLibrary::new(&folder)
        .masters()
        .unwrap()
        .into_iter()
        .map(|entry| entry.id)
        .collect();
    assert_eq!(ids, vec![kept.id]);
    assert_eq!(
        library.remove(&doomed.id),
        Err(MasterLibraryError::NotFound(doomed.id.clone()))
    );
}

#[test]
fn renaming_changes_the_display_name_only() {
    let directory = TempDir::new();
    let folder = directory.join("Masters");
    let library = MasterLibrary::new(&folder);
    let entry = library
        .add(
            &MasterFile::dark().write(directory.path(), "master-dark.fits"),
            None,
        )
        .unwrap();
    let before = std::fs::read(library.url_for(&entry)).unwrap();

    library
        .rename(&entry.id, "  Dark 120 s, October  ")
        .unwrap();

    let found = MasterLibrary::new(&folder)
        .master(&entry.id)
        .unwrap()
        .unwrap();
    assert_eq!(found.name, "Dark 120 s, October");
    assert_eq!(found.id, entry.id);
    assert_eq!(std::fs::read(library.url_for(&found)).unwrap(), before);
    assert_eq!(
        library.rename("nope", "x"),
        Err(MasterLibraryError::NotFound("nope".to_string()))
    );
}

#[test]
fn rejects_a_fits_file_that_is_no_master_and_stores_nothing() {
    let directory = TempDir::new();
    let folder = directory.join("Masters");
    let library = MasterLibrary::new(&folder);
    let plain = MasterFile::dark()
        .not_master()
        .write(directory.path(), "dark001.fits");
    let light = MasterFile::light().write(directory.path(), "light.fits");

    assert_eq!(
        library.add(&plain, None),
        Err(MasterLibraryError::NotAMaster("dark001.fits".to_string()))
    );
    assert_eq!(
        library.add(&light, None),
        Err(MasterLibraryError::UnsupportedFrameType(
            "light.fits".to_string()
        ))
    );
    assert!(library.masters().unwrap().is_empty());
    assert!(!folder.join("dark001.fits").exists());
}

#[test]
fn same_file_name_twice_gets_two_entries() {
    let directory = TempDir::new();
    let library = library_in(&directory);
    let first = library
        .add(
            &MasterFile::dark().write(directory.path(), "master-dark.fits"),
            None,
        )
        .unwrap();
    let second = library
        .add(
            &MasterFile::dark().write(directory.path(), "master-dark.fits"),
            None,
        )
        .unwrap();

    assert_ne!(first.id, second.id);
    assert!(library.url_for(&first).exists());
    assert!(library.url_for(&second).exists());
    assert_eq!(library.masters().unwrap().len(), 2);
}

#[test]
fn the_capture_date_is_the_masters_date_obs() {
    let directory = TempDir::new();
    let library = library_in(&directory);

    let entry = library
        .add(
            &MasterFile::dark()
                .cards(&[("DATE-OBS", "'2026-04-20T22:15:03.250'")])
                .write(directory.path(), "master-dark.fits"),
            None,
        )
        .unwrap();
    let undated = library
        .add(
            &MasterFile::dark().write(directory.path(), "undated.fits"),
            None,
        )
        .unwrap();

    assert_eq!(entry.captured_at, Some(moment("2026-04-20T22:15:03Z")));
    assert_eq!(undated.captured_at, None);
}

#[test]
fn a_date_obs_that_is_no_date_gives_no_capture_date() {
    let directory = TempDir::new();
    let library = library_in(&directory);

    for (index, text) in ["not a date", "2026-04", "", "20260420"].iter().enumerate() {
        let entry = library
            .add(
                &MasterFile::dark()
                    .cards(&[("DATE-OBS", &format!("'{text}'"))])
                    .write(directory.path(), &format!("m{index}.fits")),
                None,
            )
            .unwrap();
        assert_eq!(entry.captured_at, None, "{text}");
    }
}

/// The index rewritten without the `capturedAt` of its masters, as an older build wrote it.
fn strip_captured_at(folder: &std::path::Path) {
    let mut index = read_index(folder);
    for master in index["masters"].as_array_mut().unwrap() {
        master.as_object_mut().unwrap().remove("capturedAt");
    }
    write_index(folder, &index);
}

fn masters_of(folder: &std::path::Path) -> Vec<Value> {
    read_index(folder)["masters"].as_array().unwrap().clone()
}

#[test]
fn migrating_an_old_index_fills_in_what_headers_have_and_writes_it_back() {
    let directory = TempDir::new();
    let folder = directory.join("Masters");
    let library = MasterLibrary::new(&folder);
    let dated = library
        .add(
            &MasterFile::dark()
                .cards(&[("DATE-OBS", "'2026-04-20T22:15:03'")])
                .write(directory.path(), "dated.fits"),
            None,
        )
        .unwrap();
    let undated = library
        .add(
            &MasterFile::dark().write(directory.path(), "undated.fits"),
            None,
        )
        .unwrap();
    // An index written by an older build has no capture dates at all.
    strip_captured_at(&folder);
    assert!(
        masters_of(&folder)
            .iter()
            .all(|master| master.get("capturedAt").is_none())
    );

    let listed = MasterLibrary::new(&folder).masters().unwrap();

    assert_eq!(
        listed
            .iter()
            .find(|entry| entry.id == dated.id)
            .unwrap()
            .captured_at,
        Some(moment("2026-04-20T22:15:03Z"))
    );
    // A master whose header has no DATE-OBS stays without a capture date; the list falls back to DATE then.
    assert_eq!(
        listed
            .iter()
            .find(|entry| entry.id == undated.id)
            .unwrap()
            .captured_at,
        None
    );
    // The index on disk now holds the capture date of the first, so the next look needs no header for it.
    let written = masters_of(&folder);
    let find = |id: &str| {
        written
            .iter()
            .find(|master| master["id"] == id)
            .unwrap()
            .clone()
    };
    assert!(find(&dated.id).get("capturedAt").is_some());
    assert!(find(&undated.id).get("capturedAt").is_none());
}

#[test]
fn an_index_entry_from_before_capture_dates_gets_it_from_the_header() {
    let directory = TempDir::new();
    let folder = directory.join("Masters");
    let entry = MasterLibrary::new(&folder)
        .add(
            &MasterFile::dark()
                .cards(&[("DATE-OBS", "'2026-04-20'")])
                .write(directory.path(), "master-dark.fits"),
            None,
        )
        .unwrap();
    // Strip the field, as an index written by an older build lacks it.
    strip_captured_at(&folder);

    let found = MasterLibrary::new(&folder)
        .master(&entry.id)
        .unwrap()
        .unwrap();

    assert_eq!(found.captured_at, Some(moment("2026-04-20T00:00:00Z")));
}

#[test]
fn rebuilds_from_the_fits_headers_when_the_index_is_damaged() {
    let directory = TempDir::new();
    let folder = directory.join("Masters");
    let library = MasterLibrary::new(&folder);
    let entry = library
        .add(
            &MasterFile::dark()
                .cards(&FULL_HEADER)
                .write(directory.path(), "master-dark.fits"),
            None,
        )
        .unwrap();
    std::fs::write(index_path(&folder), b"not json").unwrap();

    let found = MasterLibrary::new(&folder)
        .master(&entry.id)
        .unwrap()
        .unwrap();

    assert_eq!(found.kind, MasterKind::Dark);
    assert_eq!(found.source_frame_count, Some(12));
    // The repaired index is written back, so a second look does not need the headers.
    let index = std::fs::read_to_string(index_path(&folder)).unwrap();
    assert!(index.contains(&entry.id));
}

#[test]
fn drops_entries_whose_file_is_gone_and_picks_up_files_the_index_lacks() {
    let directory = TempDir::new();
    let folder = directory.join("Masters");
    let library = MasterLibrary::new(&folder);
    let gone = library
        .add(
            &MasterFile::dark().write(directory.path(), "gone.fits"),
            None,
        )
        .unwrap();
    let stays = library
        .add(
            &MasterFile::dark().write(directory.path(), "stays.fits"),
            None,
        )
        .unwrap();
    std::fs::remove_file(library.url_for(&gone)).unwrap();
    // Dropped into the folder by hand: one master, one plain frame.
    MasterFile::flat().write(&folder, "manual.fits");
    MasterFile::dark().not_master().write(&folder, "frame.fits");

    let ids: std::collections::BTreeSet<String> = MasterLibrary::new(&folder)
        .masters()
        .unwrap()
        .into_iter()
        .map(|entry| entry.id)
        .collect();

    assert_eq!(ids, [stays.id, "manual".to_string()].into_iter().collect());
}

/// The library's index file, rewritten as a version this build does not know. Returns its bytes.
fn make_index_newer(folder: &std::path::Path) -> Vec<u8> {
    let path = index_path(folder);
    let text = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\"version\" : 1", "\"version\" : 99");
    assert!(text.contains("\"version\" : 99"));
    std::fs::write(&path, text.as_bytes()).unwrap();
    std::fs::read(&path).unwrap()
}

#[test]
fn an_index_of_a_newer_version_is_not_overwritten_but_its_masters_are_listed() {
    let directory = TempDir::new();
    let folder = directory.join("Masters");
    let library = MasterLibrary::new(&folder);
    let entry = library
        .add(
            &MasterFile::dark().write(directory.path(), "master-dark.fits"),
            Some("My own name"),
        )
        .unwrap();
    let newer_index = make_index_newer(&folder);

    // The masters come from the FITS headers; the display name lives only in the index, which stays as it is.
    let listed = MasterLibrary::new(&folder).masters().unwrap();
    assert_eq!(
        listed
            .iter()
            .map(|entry| entry.id.clone())
            .collect::<Vec<_>>(),
        vec![entry.id.clone()]
    );
    assert_eq!(
        listed.iter().map(|entry| entry.kind).collect::<Vec<_>>(),
        vec![MasterKind::Dark]
    );
    assert_eq!(std::fs::read(index_path(&folder)).unwrap(), newer_index);

    // Changing the library would write that index, so it is refused instead.
    assert_eq!(
        library.rename(&entry.id, "x"),
        Err(MasterLibraryError::IndexFromNewerVersion)
    );
    assert_eq!(
        library.remove(&entry.id),
        Err(MasterLibraryError::IndexFromNewerVersion)
    );
    assert_eq!(
        library.add(
            &MasterFile::dark().write(directory.path(), "another.fits"),
            None
        ),
        Err(MasterLibraryError::IndexFromNewerVersion)
    );
    assert!(!folder.join("another.fits").exists());
    assert!(library.url_for(&entry).exists());
    assert_eq!(std::fs::read(index_path(&folder)).unwrap(), newer_index);
}

#[test]
fn a_file_that_is_no_fits_file_throws_and_stores_nothing() {
    let directory = TempDir::new();
    let folder = directory.join("Masters");
    let library = MasterLibrary::new(&folder);
    let garbage = directory.join("master-dark.fits");
    std::fs::write(&garbage, b"definitely not FITS").unwrap();
    let missing = directory.join("nowhere.fits");

    assert!(library.add(&garbage, None).is_err());
    assert!(library.add(&missing, None).is_err());

    assert!(library.masters().unwrap().is_empty());
    assert!(names_in(&folder).is_empty());
}

#[test]
fn an_empty_name_falls_back_to_the_file_stem_on_add_and_to_the_id_on_rename() {
    let directory = TempDir::new();
    let library = library_in(&directory);

    let blank = library
        .add(
            &MasterFile::dark().write(directory.path(), "blank.fits"),
            Some("   \n"),
        )
        .unwrap();
    let empty = library
        .add(
            &MasterFile::dark().write(directory.path(), "empty.fits"),
            Some(""),
        )
        .unwrap();
    assert_eq!(blank.name, "blank");
    assert_eq!(empty.name, "empty");

    library.rename(&blank.id, "Named").unwrap();
    assert_eq!(library.master(&blank.id).unwrap().unwrap().name, "Named");
    library.rename(&blank.id, " \t ").unwrap();
    assert_eq!(library.master(&blank.id).unwrap().unwrap().name, blank.id);
    library.rename(&empty.id, "").unwrap();
    assert_eq!(library.master(&empty.id).unwrap().unwrap().name, empty.id);
}

#[test]
fn lists_the_newest_master_first() {
    let directory = TempDir::new();
    let library = library_in(&directory);
    // Added out of order on purpose.
    let dark = |name: &str, date: &str| {
        library
            .add(
                &MasterFile::dark()
                    .cards(&[("DATE", date)])
                    .write(directory.path(), name),
                None,
            )
            .unwrap()
    };
    let middle = dark("b.fits", "'2026-05-01T20:00:00'");
    let oldest = dark("a.fits", "'2025-12-24T20:00:00'");
    let newest = dark("c.fits", "'2026-10-24T20:00:00'");

    let expected = vec![newest.id, middle.id, oldest.id];
    let ids = |library: &MasterLibrary| -> Vec<String> {
        library
            .masters()
            .unwrap()
            .into_iter()
            .map(|entry| entry.id)
            .collect()
    };
    assert_eq!(ids(&library), expected);
    assert_eq!(ids(&MasterLibrary::new(library.folder())), expected);
}

#[test]
fn masters_with_the_same_date_are_listed_by_ascending_id() {
    let directory = TempDir::new();
    let library = library_in(&directory);
    let date = [("DATE", "'2026-10-24T20:00:00'")];
    // Added in descending id order on purpose.
    let second = library
        .add(
            &MasterFile::dark()
                .cards(&date)
                .write(directory.path(), "b.fits"),
            None,
        )
        .unwrap();
    let first = library
        .add(
            &MasterFile::dark()
                .cards(&date)
                .write(directory.path(), "a.fits"),
            None,
        )
        .unwrap();

    let expected = vec![first.id, second.id];
    let ids = |library: &MasterLibrary| -> Vec<String> {
        library
            .masters()
            .unwrap()
            .into_iter()
            .map(|entry| entry.id)
            .collect()
    };
    assert_eq!(ids(&library), expected);
    assert_eq!(ids(&MasterLibrary::new(library.folder())), expected);
}

#[test]
fn a_master_without_a_date_takes_the_modification_date_of_its_file() {
    let directory = TempDir::new();
    let folder = directory.join("Masters");
    // Dropped into the library folder by hand, so the index reads the file's own date.
    let file = MasterFile::dark().write(&folder, "undated.fits");
    set_modified(&file, 1_577_836_800); // 2020-01-01
    let modified = modified_seconds(&file);

    let entry = MasterLibrary::new(&folder)
        .masters()
        .unwrap()
        .into_iter()
        .next()
        .unwrap();

    assert!((entry.created_at - modified).abs() < 2);
    assert!((entry.created_at - 1_577_836_800).abs() < 2);
}

#[test]
fn a_name_taken_by_a_file_without_an_index_entry_gets_a_suffix() {
    let directory = TempDir::new();
    let folder = directory.join("Masters");
    // A plain frame in the library folder is not a master, so the index never lists it, but its name is taken.
    let squatter = MasterFile::dark()
        .not_master()
        .write(&folder, "master-dark.fits");
    let squatter_bytes = std::fs::read(&squatter).unwrap();
    let library = MasterLibrary::new(&folder);
    assert!(library.masters().unwrap().is_empty());

    let entry = library
        .add(
            &MasterFile::dark().write(directory.path(), "master-dark.fits"),
            None,
        )
        .unwrap();

    assert_eq!(entry.id, "master-dark-2");
    assert_eq!(entry.name, "master-dark");
    assert_eq!(std::fs::read(&squatter).unwrap(), squatter_bytes);
    assert!(library.url_for(&entry).exists());
}

#[test]
fn a_non_numeric_frame_count_is_left_out_instead_of_failing() {
    let directory = TempDir::new();
    let library = library_in(&directory);

    let entry = library
        .add(
            &MasterFile::dark()
                .cards(&[("NCOMBINE", "'abc'")])
                .write(directory.path(), "master-dark.fits"),
            None,
        )
        .unwrap();

    assert_eq!(entry.source_frame_count, None);
}

#[test]
fn an_empty_camera_name_is_no_camera() {
    let directory = TempDir::new();
    let library = library_in(&directory);

    let entry = library
        .add(
            &MasterFile::dark()
                .cards(&[("INSTRUME", "''")])
                .write(directory.path(), "master-dark.fits"),
            None,
        )
        .unwrap();

    assert_eq!(entry.camera, None);
}

/// The formatter ignores what follows the seconds, so a fraction and a zone suffix still give the date.
#[test]
fn a_date_with_fraction_and_zone_suffix_is_read_up_to_the_seconds() {
    let directory = TempDir::new();
    let library = library_in(&directory);

    let entry = library
        .add(
            &MasterFile::dark()
                .cards(&[("DATE", "'2026-10-24T22:00:00.5Z'")])
                .write(directory.path(), "master-dark.fits"),
            None,
        )
        .unwrap();

    // 2026-10-24T22:00:00 UTC, fixed so that reading the value as local time shows up.
    assert_eq!(entry.created_at, 1_792_879_200);
}

#[test]
fn a_date_that_is_no_date_falls_back_to_the_modification_date_of_the_file() {
    let directory = TempDir::new();
    let folder = directory.join("Masters");
    let file = MasterFile::dark()
        .cards(&[("DATE", "'last Tuesday'")])
        .write(&folder, "garbled.fits");
    set_modified(&file, 1_577_836_800); // 2020-01-01

    let entry = MasterLibrary::new(&folder)
        .masters()
        .unwrap()
        .into_iter()
        .next()
        .unwrap();

    assert!((entry.created_at - 1_577_836_800).abs() < 2);
}

#[test]
fn files_placed_by_hand_that_are_no_usable_masters_are_not_listed() {
    let directory = TempDir::new();
    let folder = directory.join("Masters");
    MasterFile::bias().write(&folder, "good.fits");
    // MASTER = T, but a light frame is neither bias, dark nor flat.
    MasterFile::light().write(&folder, "stacked-light.fits");
    // Right extension, not FITS.
    std::fs::write(folder.join("broken.fits"), b"this is not a FITS file").unwrap();
    let library = MasterLibrary::new(&folder);

    let masters = library.masters().unwrap();

    assert_eq!(
        masters
            .iter()
            .map(|entry| entry.id.as_str())
            .collect::<Vec<_>>(),
        vec!["good"]
    );
}

#[test]
fn keeps_size_and_channel_count_of_an_rgb_master() {
    let directory = TempDir::new();
    let library = library_in(&directory);
    let source = MasterFile::flat()
        .size(6, 5, 3)
        .write(directory.path(), "rgb-flat.fits");

    let entry = library.add(&source, None).unwrap();

    assert_eq!(entry.channel_count, 3);
    assert_eq!(entry.width, 6);
    assert_eq!(entry.height, 5);
    assert_eq!(
        MasterLibrary::new(library.folder())
            .master(&entry.id)
            .unwrap(),
        Some(entry)
    );
}

#[test]
fn the_fits_reader_still_reads_the_stored_copy() {
    // Added for the Rust port: the copy in the library is a plain FITS file the readers open, header cards intact.
    let directory = TempDir::new();
    let library = library_in(&directory);
    let entry = library
        .add(
            &MasterFile::dark()
                .cards(&FULL_HEADER)
                .write(directory.path(), "master-dark.fits"),
            None,
        )
        .unwrap();

    let info = FitsReader.read_info(&library.url_for(&entry)).unwrap();

    assert_eq!(
        info.metadata.header_cards.get("MASTER").map(String::as_str),
        Some("T")
    );
    assert_eq!(
        info.metadata
            .header_cards
            .get("NCOMBINE")
            .map(String::as_str),
        Some("12")
    );
}
