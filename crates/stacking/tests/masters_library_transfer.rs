//! Swift: `MasterLibraryTransferTests`, `MasterLibraryRemoveAllTests`, `MasterLibraryAdoptTests` and `MasterChoiceReplacementTests`
//! (SIDEREA-219, 221, 223, 224).

mod common;
mod masters_support;

use std::path::{Path, PathBuf};

use common::TempDir;
use masters_support::{MasterFile, entry, index_path, modified_seconds, names_in, set_modified};
use stack_stacking::{
    FrameProject, MasterChoice, MasterKind, MasterLibrary, MasterLibraryError, MasterSlot,
    MasterValidity, ProjectMasters,
};

/// A library "Old" with `count` darks of 1 s, 2 s, ... (Swift: the private `library(in:masters:)`).
fn library_with(directory: &TempDir, folder: &str, prefix: &str, count: usize) -> MasterLibrary {
    let library = MasterLibrary::new(directory.join(folder));
    for index in 0..count {
        let source = MasterFile::dark()
            .exposure(Some((index + 1) as f64))
            .temperature(None)
            .write(directory.path(), &format!("{prefix}{index}.fits"));
        library.add(&source, None).unwrap();
    }
    library
}

fn old_library(directory: &TempDir, count: usize) -> MasterLibrary {
    library_with(directory, "Old", "master-", count)
}

fn sorted_ids(library: &MasterLibrary) -> Vec<String> {
    let mut ids: Vec<String> = library
        .masters()
        .unwrap()
        .into_iter()
        .map(|entry| entry.id)
        .collect();
    ids.sort();
    ids
}

fn ids(library: &MasterLibrary) -> Vec<String> {
    library
        .masters()
        .unwrap()
        .into_iter()
        .map(|entry| entry.id)
        .collect()
}

/// A 99 s dark that is a master, the foreign file of the clash tests.
fn foreign_dark(folder: &Path, name: &str) {
    MasterFile::dark()
        .exposure(Some(99.0))
        .temperature(None)
        .write(folder, name);
}

/// POSIX permissions do not stop root, so the permission tests cannot fail there: they return early.
#[cfg(unix)]
fn is_root(probe: &Path) -> bool {
    let file = probe.join("root-probe");
    let writable = std::fs::write(&file, b"x").is_ok();
    let _ = std::fs::remove_file(&file);
    writable
}

// MARK: - Transfer

#[test]
fn copying_leaves_the_old_library_and_the_new_one_lists_the_same_masters() {
    let directory = TempDir::new();
    let old = old_library(&directory, 2);
    let destination = directory.join("External/Masters");

    let count = MasterLibrary::transfer(old.folder(), &destination, false).unwrap();

    assert_eq!(count, 2);
    assert_eq!(old.masters().unwrap().len(), 2);
    assert!(MasterLibrary::holds_library(&destination));
    assert_eq!(
        sorted_ids(&MasterLibrary::new(&destination)),
        sorted_ids(&old)
    );
}

#[test]
fn moving_empties_the_old_folder_of_masters_and_index_but_keeps_other_files() {
    let directory = TempDir::new();
    let old = old_library(&directory, 2);
    std::fs::write(old.folder().join("notes.txt"), b"note").unwrap();
    let destination = directory.join("New");

    MasterLibrary::transfer(old.folder(), &destination, true).unwrap();

    assert_eq!(MasterLibrary::new(&destination).masters().unwrap().len(), 2);
    assert!(!MasterLibrary::holds_library(old.folder()));
    assert!(
        old.folder().join("notes.txt").exists(),
        "only masters and the index move"
    );
    assert!(
        names_in(old.folder())
            .iter()
            .all(|name| !name.ends_with(".fits"))
    );
}

#[test]
fn a_file_already_in_the_destination_is_not_replaced_and_same_folder_does_nothing() {
    let directory = TempDir::new();
    let old = old_library(&directory, 1);
    let destination = directory.join("New");
    std::fs::create_dir_all(&destination).unwrap();
    let id = ids(&old).remove(0);
    std::fs::write(destination.join(format!("{id}.fits")), b"keep").unwrap();

    MasterLibrary::transfer(old.folder(), &destination, false).unwrap();

    assert_eq!(
        std::fs::read(destination.join(format!("{id}.fits"))).unwrap(),
        b"keep"
    );
    assert_eq!(
        MasterLibrary::transfer(old.folder(), old.folder(), true).unwrap(),
        0
    );
    assert_eq!(
        old.masters().unwrap().len(),
        1,
        "moving a library onto itself changes nothing"
    );
}

#[test]
fn moving_keeps_a_source_master_whose_name_clashes_with_a_different_file_in_the_destination() {
    let directory = TempDir::new();
    let old = old_library(&directory, 2);
    let all = sorted_ids(&old);
    let (clashing, other) = (all[0].clone(), all[1].clone());
    let destination = directory.join("New");
    std::fs::create_dir_all(&destination).unwrap();
    std::fs::write(destination.join(format!("{clashing}.fits")), b"different").unwrap();

    let count = MasterLibrary::transfer(old.folder(), &destination, true).unwrap();

    assert_eq!(count, 1, "only the master that really came across counts");
    assert_eq!(
        std::fs::read(destination.join(format!("{clashing}.fits"))).unwrap(),
        b"different"
    );
    assert!(
        old.folder().join(format!("{clashing}.fits")).exists(),
        "the clashing master stays in the old folder"
    );
    assert!(
        !old.folder().join(format!("{other}.fits")).exists(),
        "the copied master moved"
    );
    assert!(destination.join(format!("{other}.fits")).exists());
    assert!(
        MasterLibrary::holds_library(old.folder()),
        "the old index stays while a master remains in the old folder"
    );
    assert_eq!(ids(&old), vec![clashing]);
    // The destination index lists only what arrived; the other file with the name of the clashing master is no master.
    assert_eq!(ids(&MasterLibrary::new(&destination)), vec![other]);
}

#[test]
fn a_clashing_master_of_the_destination_keeps_its_own_metadata_and_is_not_listed_with_the_source_ones()
 {
    let directory = TempDir::new();
    let old = old_library(&directory, 1); // master-0, a dark of 1 s
    let id = ids(&old).remove(0);
    let destination = directory.join("New");
    // The destination's own master has the same file name but is a dark of 99 s.
    foreign_dark(&destination, &format!("{id}.fits"));

    let count = MasterLibrary::transfer(old.folder(), &destination, false).unwrap();

    assert_eq!(count, 0);
    let listed = MasterLibrary::new(&destination).masters().unwrap();
    assert_eq!(
        listed
            .iter()
            .map(|entry| entry.id.clone())
            .collect::<Vec<_>>(),
        vec![id]
    );
    assert_eq!(
        listed[0].exposure_time,
        Some(99.0),
        "the file in the destination is listed with its own header, not with the metadata of the source master"
    );
}

#[test]
fn moving_removes_an_identical_file_already_in_the_destination() {
    let directory = TempDir::new();
    let old = old_library(&directory, 1);
    let id = ids(&old).remove(0);
    let destination = directory.join("New");
    std::fs::create_dir_all(&destination).unwrap();
    std::fs::copy(
        old.folder().join(format!("{id}.fits")),
        destination.join(format!("{id}.fits")),
    )
    .unwrap();

    let count = MasterLibrary::transfer(old.folder(), &destination, true).unwrap();

    assert_eq!(count, 0, "nothing was copied");
    assert!(
        !old.folder().join(format!("{id}.fits")).exists(),
        "the destination holds the same bytes"
    );
    assert_eq!(ids(&MasterLibrary::new(&destination)), vec![id]);
}

#[test]
fn a_copy_that_fails_throws_and_leaves_the_old_library_whole() {
    let directory = TempDir::new();
    let old = old_library(&directory, 2);
    let blocker = directory.join("NotAFolder");
    std::fs::write(&blocker, b"file").unwrap();

    assert!(MasterLibrary::transfer(old.folder(), &blocker, true).is_err());

    assert_eq!(old.masters().unwrap().len(), 2);
    assert!(MasterLibrary::holds_library(old.folder()));
}

#[cfg(unix)]
#[test]
fn a_read_only_destination_throws_and_leaves_the_old_library_whole() {
    use std::os::unix::fs::PermissionsExt;

    let directory = TempDir::new();
    let old = old_library(&directory, 2);
    let destination = directory.join("ReadOnly");
    std::fs::create_dir_all(&destination).unwrap();
    std::fs::set_permissions(&destination, std::fs::Permissions::from_mode(0o555)).unwrap();
    let skip = is_root(&destination);

    let result = (!skip).then(|| MasterLibrary::transfer(old.folder(), &destination, true));

    std::fs::set_permissions(&destination, std::fs::Permissions::from_mode(0o755)).unwrap();
    if let Some(result) = result {
        assert!(result.is_err());
        assert_eq!(old.masters().unwrap().len(), 2);
        assert!(MasterLibrary::holds_library(old.folder()));
    }
}

/// The first master is copied, the second cannot be: a dangling symbolic link stands in its place in the destination.
#[cfg(unix)]
#[test]
fn a_copy_that_fails_after_another_one_succeeded_leaves_every_master_and_the_index_in_the_old_folder()
 {
    let directory = TempDir::new();
    let old = old_library(&directory, 2);
    let all = sorted_ids(&old); // the files are copied in this order
    let destination = directory.join("New");
    std::fs::create_dir_all(&destination).unwrap();
    std::os::unix::fs::symlink(
        directory.join("nowhere"),
        destination.join(format!("{}.fits", all[1])),
    )
    .unwrap();

    assert!(MasterLibrary::transfer(old.folder(), &destination, true).is_err());

    assert!(
        destination.join(format!("{}.fits", all[0])).exists(),
        "the first master was copied before the failure"
    );
    for id in &all {
        assert!(
            old.folder().join(format!("{id}.fits")).exists(),
            "{id} is still in the old folder"
        );
    }
    assert!(MasterLibrary::holds_library(old.folder()));
    assert_eq!(sorted_ids(&old), all);
}

#[test]
fn a_destination_that_holds_a_different_library_is_refused_and_nothing_changes() {
    let directory = TempDir::new();
    let old = old_library(&directory, 2);
    let other = MasterLibrary::new(directory.join("Other"));
    let foreign = MasterFile::flat()
        .exposure(Some(7.0))
        .write(directory.path(), "foreign.fits");
    other.add(&foreign, None).unwrap();
    let index_before = std::fs::read(index_path(other.folder())).unwrap();

    assert_eq!(
        MasterLibrary::transfer(old.folder(), other.folder(), true),
        Err(MasterLibraryError::DestinationHoldsOtherLibrary)
    );

    assert_eq!(
        std::fs::read(index_path(other.folder())).unwrap(),
        index_before,
        "the other library's index is untouched"
    );
    assert_eq!(
        ids(&other),
        vec!["foreign".to_string()],
        "no master was copied into it"
    );
    assert_eq!(old.masters().unwrap().len(), 2);
}

#[test]
fn a_destination_that_holds_the_same_index_is_not_refused() {
    let directory = TempDir::new();
    let old = old_library(&directory, 1);
    let destination = directory.join("New");
    MasterLibrary::transfer(old.folder(), &destination, false).unwrap();

    // A second run, for instance after the first was interrupted before the old files went: same index, same files.
    let count = MasterLibrary::transfer(old.folder(), &destination, true).unwrap();

    assert_eq!(count, 0);
    assert!(!MasterLibrary::holds_library(old.folder()));
    assert_eq!(MasterLibrary::new(&destination).masters().unwrap().len(), 1);
}

#[test]
fn a_second_run_over_masters_of_different_ages_finds_the_same_index_and_is_not_refused() {
    // The index lists the masters in the order they were added (oldest first), while reading it sorts them newest first. The
    // first run must still leave an index byte-identical to the source's, or the second run takes it for another library.
    let directory = TempDir::new();
    let library = MasterLibrary::new(directory.join("Old"));
    for (index, seconds) in [1_700_000_000_u64, 1_700_000_600].into_iter().enumerate() {
        let source = MasterFile::dark()
            .exposure(Some((index + 1) as f64))
            .temperature(None)
            .write(directory.path(), &format!("master-{index}.fits"));
        set_modified(&source, seconds);
        library.add(&source, None).unwrap();
    }
    let destination = directory.join("New");
    MasterLibrary::transfer(library.folder(), &destination, false).unwrap();

    let count = MasterLibrary::transfer(library.folder(), &destination, true).unwrap();

    assert_eq!(count, 0);
    assert_eq!(MasterLibrary::new(&destination).masters().unwrap().len(), 2);
}

#[test]
fn a_source_index_from_a_newer_version_is_refused_before_anything_is_copied() {
    let directory = TempDir::new();
    let old = old_library(&directory, 2);
    let index = index_path(old.folder());
    std::fs::write(&index, br#"{"version":99,"masters":[{"future":true}]}"#).unwrap();
    let index_before = std::fs::read(&index).unwrap();
    let names_before = names_in(old.folder());
    let destination = directory.join("New");

    assert_eq!(
        MasterLibrary::transfer(old.folder(), &destination, true),
        Err(MasterLibraryError::SourceIndexFromNewerVersion)
    );

    assert!(!destination.exists(), "nothing was created or copied");
    assert_eq!(
        std::fs::read(&index).unwrap(),
        index_before,
        "the source index is untouched"
    );
    assert_eq!(
        names_in(old.folder()),
        names_before,
        "every master is still in the source"
    );
}

#[test]
fn a_pure_copy_does_not_repair_the_source_index() {
    let directory = TempDir::new();
    let old = old_library(&directory, 2);
    let all = sorted_ids(&old);
    // The index lists a master whose file is gone; reading the library would drop that entry and write the index back.
    std::fs::remove_file(old.folder().join(format!("{}.fits", all[1]))).unwrap();
    let index = index_path(old.folder());
    let index_before = std::fs::read(&index).unwrap();
    let destination = directory.join("New");

    let count = MasterLibrary::transfer(old.folder(), &destination, false).unwrap();

    assert_eq!(count, 1);
    assert_eq!(
        std::fs::read(&index).unwrap(),
        index_before,
        "copying only reads the old library"
    );
    assert_eq!(ids(&MasterLibrary::new(&destination)), vec![all[0].clone()]);
}

#[test]
fn a_clash_after_an_identical_index_rewrites_the_destination_index_without_the_foreign_file() {
    let directory = TempDir::new();
    let old = old_library(&directory, 2); // darks of 1 s and 2 s
    let all = sorted_ids(&old);
    let destination = directory.join("New");
    MasterLibrary::transfer(old.folder(), &destination, false).unwrap();
    // Afterwards another program puts a different file under the name of the first master: a dark of 99 s.
    std::fs::remove_file(destination.join(format!("{}.fits", all[0]))).unwrap();
    foreign_dark(&destination, &format!("{}.fits", all[0]));

    let count = MasterLibrary::transfer(old.folder(), &destination, false).unwrap();

    assert_eq!(count, 0);
    let listed = MasterLibrary::new(&destination).masters().unwrap();
    assert_eq!(sorted_ids(&MasterLibrary::new(&destination)), all);
    assert_eq!(
        listed
            .iter()
            .find(|entry| entry.id == all[0])
            .unwrap()
            .exposure_time,
        Some(99.0),
        "the foreign file is listed with its own header, not with the metadata of the source master"
    );
    assert_eq!(
        listed
            .iter()
            .find(|entry| entry.id == all[1])
            .unwrap()
            .exposure_time,
        Some(2.0)
    );
}

/// A retry after a clash is refused: the first run left a destination index that lists only what arrived, so it no longer equals the
/// source index. Nothing changes on either side; the person resolves the clash (renames the file) and starts over from a fresh folder.
#[test]
fn a_retry_after_a_name_clash_is_refused_and_changes_nothing() {
    let directory = TempDir::new();
    let old = old_library(&directory, 2);
    let all = sorted_ids(&old);
    let destination = directory.join("New");
    std::fs::create_dir_all(&destination).unwrap();
    std::fs::write(destination.join(format!("{}.fits", all[0])), b"different").unwrap();
    MasterLibrary::transfer(old.folder(), &destination, true).unwrap();
    let destination_index = index_path(&destination);
    let source_index = index_path(old.folder());
    let destination_index_before = std::fs::read(&destination_index).unwrap();
    let source_index_before = std::fs::read(&source_index).unwrap();

    assert_eq!(
        MasterLibrary::transfer(old.folder(), &destination, true),
        Err(MasterLibraryError::DestinationHoldsOtherLibrary)
    );

    assert_eq!(
        std::fs::read(&destination_index).unwrap(),
        destination_index_before
    );
    assert_eq!(std::fs::read(&source_index).unwrap(), source_index_before);
    assert!(
        old.folder().join(format!("{}.fits", all[0])).exists(),
        "the clashing master is still in the old folder"
    );
    assert_eq!(
        std::fs::read(destination.join(format!("{}.fits", all[0]))).unwrap(),
        b"different"
    );
}

#[test]
fn an_empty_source_library_transfers_nothing() {
    let directory = TempDir::new();
    let source = directory.join("Empty");
    std::fs::create_dir_all(&source).unwrap();

    assert_eq!(
        MasterLibrary::transfer(&source, &directory.join("New"), true).unwrap(),
        0
    );
    assert!(
        MasterLibrary::new(directory.join("New"))
            .masters()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn an_upper_case_extension_is_transferred_too() {
    let directory = TempDir::new();
    let old = old_library(&directory, 1);
    let id = ids(&old).remove(0);
    std::fs::rename(
        old.folder().join(format!("{id}.fits")),
        old.folder().join(format!("{id}.FITS")),
    )
    .unwrap();
    let destination = directory.join("New");

    let count = MasterLibrary::transfer(old.folder(), &destination, true).unwrap();

    assert_eq!(count, 1);
    assert!(names_in(&destination).contains(&format!("{id}.FITS")));
    assert!(!names_in(old.folder()).contains(&format!("{id}.FITS")));
}

#[test]
fn a_destination_inside_the_source_folder_works() {
    let directory = TempDir::new();
    let old = old_library(&directory, 2);
    let destination = old.folder().join("Moved");

    let count = MasterLibrary::transfer(old.folder(), &destination, true).unwrap();

    assert_eq!(count, 2);
    assert_eq!(MasterLibrary::new(&destination).masters().unwrap().len(), 2);
    assert!(!MasterLibrary::holds_library(old.folder()));
}

#[test]
fn a_missing_source_transfers_nothing() {
    let directory = TempDir::new();
    assert_eq!(
        MasterLibrary::transfer(&directory.join("none"), &directory.join("dest"), true).unwrap(),
        0
    );
}

// MARK: - Remove all (SIDEREA-221)

fn make_library(directory: &TempDir, count: usize) -> MasterLibrary {
    library_with(directory, "Masters", "m", count)
}

#[test]
fn remove_all_deletes_masters_and_index_and_keeps_other_files() {
    let directory = TempDir::new();
    let library = make_library(&directory, 2);
    std::fs::write(library.folder().join("notes.txt"), b"note").unwrap();
    assert!(MasterLibrary::holds_library(library.folder()));

    let removed = library.remove_all().unwrap();

    assert_eq!(removed, 2);
    assert!(library.masters().unwrap().is_empty());
    assert!(!MasterLibrary::holds_library(library.folder()));
    assert_eq!(names_in(library.folder()), vec!["notes.txt".to_string()]);
}

/// `<id>.fits` and `<id>.FITS` can lie side by side on a case-sensitive file system. The listing has no fixed order, so the choice must not
/// depend on it, or `remove(id)` could delete the other file. Tested on a listing, so it can fail on every volume.
#[test]
fn the_usual_spelling_wins_when_two_spellings_of_one_master_lie_side_by_side() {
    let folder = PathBuf::from("/library");
    let usual = folder.join("dark.fits");
    let upper = folder.join("dark.FITS");
    let mixed = folder.join("dark.Fits");
    let name = |listing: &[PathBuf]| {
        MasterLibrary::files_by_id(listing)
            .get("dark")
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().into_owned())
    };

    for listing in [
        vec![usual.clone(), upper.clone()],
        vec![upper.clone(), usual.clone()],
    ] {
        assert_eq!(name(&listing).as_deref(), Some("dark.fits"));
    }
    // Without the usual spelling the choice is still the same one for every order.
    for listing in [
        vec![upper.clone(), mixed.clone()],
        vec![mixed.clone(), upper.clone()],
    ] {
        assert_eq!(name(&listing).as_deref(), Some("dark.FITS"));
    }
}

#[test]
fn remove_all_keeps_a_fits_file_that_is_no_master_and_counts_only_the_masters_it_removed() {
    let directory = TempDir::new();
    let library = make_library(&directory, 2);
    // A light frame of the person in the same folder: a FITS file without MASTER = T is not a master of the library.
    let light = MasterFile::light()
        .not_master()
        .exposure(Some(30.0))
        .write(library.folder(), "light.fits");
    let light_bytes = std::fs::read(&light).unwrap();

    let removed = library.remove_all().unwrap();

    assert_eq!(
        removed, 2,
        "the light is not a master, so it is not counted"
    );
    assert_eq!(
        std::fs::read(&light).unwrap(),
        light_bytes,
        "the light frame stays untouched"
    );
    assert!(!MasterLibrary::holds_library(library.folder()));
    assert_eq!(names_in(library.folder()), vec!["light.fits".to_string()]);
}

/// A file name with an upper-case extension. On a case-sensitive file system `Name.fits` does not find `Name.FITS`, so the real path
/// from the folder listing has to be used (on a case-insensitive volume such as the default APFS both spellings reach the file).
#[test]
fn remove_all_deletes_a_master_whose_file_has_an_upper_case_extension() {
    let directory = TempDir::new();
    let library = make_library(&directory, 2);
    let upper = library.masters().unwrap().remove(0);
    let upper_file = library.folder().join(format!("{}.FITS", upper.id));
    std::fs::rename(
        library.folder().join(format!("{}.fits", upper.id)),
        &upper_file,
    )
    .unwrap();
    assert_eq!(
        library.masters().unwrap().len(),
        2,
        "the master is still listed under its upper-case file name"
    );
    assert_eq!(
        library
            .url_for(&upper)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned()),
        Some(format!("{}.FITS", upper.id)),
        "the path is the real file name from the listing, not <id>.fits"
    );

    let removed = library.remove_all().unwrap();

    assert_eq!(removed, 2);
    assert!(
        !names_in(library.folder()).contains(&format!("{}.FITS", upper.id)),
        "the .FITS file is gone"
    );
    assert!(names_in(library.folder()).is_empty());
}

#[test]
fn remove_id_deletes_a_master_whose_file_has_an_upper_case_extension() {
    let directory = TempDir::new();
    let library = make_library(&directory, 1);
    let id = ids(&library).remove(0);
    let upper_file = library.folder().join(format!("{id}.FITS"));
    std::fs::rename(library.folder().join(format!("{id}.fits")), &upper_file).unwrap();
    let entry = library.masters().unwrap().remove(0);
    assert_eq!(
        library
            .url_for(&entry)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned()),
        Some(format!("{id}.FITS")),
        "the path is the real file name from the listing, not <id>.fits"
    );

    library.remove(&id).unwrap();

    assert!(
        !names_in(library.folder()).contains(&format!("{id}.FITS")),
        "the .FITS file is gone, not left behind as an unlisted master"
    );
    assert!(library.masters().unwrap().is_empty());
}

/// An index without a master (a library that was emptied by hand, or one written by a newer version) is still deleted.
#[test]
fn remove_all_deletes_an_index_that_lists_no_master() {
    for index in [
        r#"{"version":1,"masters":[]}"#,
        r#"{"version":99,"masters":[{"future":true}]}"#,
    ] {
        let directory = TempDir::new();
        let folder = directory.join("Masters");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(index_path(&folder), index.as_bytes()).unwrap();
        assert!(MasterLibrary::holds_library(&folder));

        assert_eq!(MasterLibrary::new(&folder).remove_all().unwrap(), 0);

        assert!(!MasterLibrary::holds_library(&folder), "{index}");
        assert!(names_in(&folder).is_empty(), "{index}");
    }
}

/// A master that cannot be deleted: its path is a folder whose inner folder is read-only, so removing it fails while the library folder
/// and the index stay writable. The rest of the masters go, but the index stays, with the names and settings of the masters that remain.
/// POSIX permissions do not stop root, so this test does nothing there.
#[cfg(unix)]
#[test]
fn remove_all_that_fails_on_one_master_keeps_the_index_and_the_masters_left() {
    use std::os::unix::fs::PermissionsExt;

    let directory = TempDir::new();
    let library = make_library(&directory, 3);
    let locked = library.masters().unwrap().remove(0);
    library.rename(&locked.id, "My Dark").unwrap();
    let locked_file = library.url_for(&locked);
    let inner = locked_file.join("inner");
    std::fs::remove_file(&locked_file).unwrap();
    std::fs::create_dir_all(&inner).unwrap();
    std::fs::write(inner.join("x"), b"x").unwrap();
    std::fs::set_permissions(&inner, std::fs::Permissions::from_mode(0o555)).unwrap();
    let skip = is_root(&inner);

    let result = (!skip).then(|| library.remove_all());

    std::fs::set_permissions(&inner, std::fs::Permissions::from_mode(0o755)).unwrap();
    if let Some(result) = result {
        assert!(result.is_err());
        assert!(
            MasterLibrary::holds_library(library.folder()),
            "the index goes last, and not at all when a master stayed"
        );
        let left = library.masters().unwrap();
        assert_eq!(
            left.iter()
                .map(|entry| entry.id.clone())
                .collect::<Vec<_>>(),
            vec![locked.id.clone()],
            "the other masters are gone, the locked one is still listed"
        );
        assert_eq!(left[0].name, "My Dark", "its display name survived");
    }
}

#[test]
fn remove_all_on_a_missing_folder_removes_nothing() {
    let directory = TempDir::new();
    assert_eq!(
        MasterLibrary::new(directory.join("none"))
            .remove_all()
            .unwrap(),
        0
    );
}

// MARK: - Adopt (SIDEREA-223)

/// A master without a DATE card takes its creation time from the file's modification time, and two entries are the same master only with
/// the same time. So the copy has to keep it.
#[test]
fn the_library_copy_keeps_the_creation_time_of_a_master_without_a_date_card() {
    let root = TempDir::new();
    let source = MasterFile::dark()
        .exposure(Some(60.0))
        .write(root.path(), "dark.fits");
    set_modified(&source, 1_776_700_000);

    let added = MasterLibrary::new(root.join("Library"))
        .add(&source, None)
        .unwrap();

    assert_eq!(added.created_at, modified_seconds(&source));
    assert_eq!(added.created_at, 1_776_700_000);
}

#[test]
fn a_project_master_comes_into_the_library_with_its_name_and_validity_and_is_recognized_as_the_same()
 {
    let root = TempDir::new();
    let folder = root.join("masters");
    MasterFile::dark()
        .exposure(Some(60.0))
        .temperature(None)
        .date_obs("2026-04-20T22:00:00")
        .cards(&[("NCOMBINE", "12")])
        .write(&folder, "2026-04-20 \u{2013} Dark 60 s.fits");
    let project_masters = ProjectMasters::new(&folder);
    let mut master = project_masters.masters().remove(0);
    project_masters
        .set_validity(Some(MasterValidity::new(None, Some("2026-12-31"))), &master)
        .unwrap();
    master = project_masters.masters().remove(0);
    let library = MasterLibrary::new(root.join("Library"));
    assert!(
        !library
            .masters()
            .unwrap()
            .iter()
            .any(|found| found.is_same_master(&master))
    );

    let added = library
        .adopt(&master, &project_masters.url_for(&master))
        .unwrap();

    assert_eq!(added.name, master.name);
    assert_eq!(
        added.validity,
        Some(MasterValidity::new(None, Some("2026-12-31")))
    );
    assert!(added.is_same_master(&master));
    assert!(
        library
            .masters()
            .unwrap()
            .iter()
            .any(|found| found.is_same_master(&master))
    );
    assert_eq!(library.masters().unwrap().len(), 1);
    assert_eq!(
        library
            .master(&added.id)
            .unwrap()
            .and_then(|found| found.validity)
            .and_then(|validity| validity.until),
        Some("2026-12-31".to_string())
    );
}

// MARK: - Replacing choices (SIDEREA-224)

#[test]
fn every_slot_that_used_the_old_master_uses_the_new_one() {
    let master = |id: &str, kind: MasterKind| {
        let mut master = entry(id, kind);
        master.gain = Some(100.0);
        master
    };
    let mut project = FrameProject::new("Test");
    let old = master("project:a", MasterKind::Dark);
    let other = master("project:b", MasterKind::Dark);
    let bias = master("project:a", MasterKind::Bias);
    let slot = |kind, label: Option<&str>| MasterSlot::new(kind, label, None);
    project.master_choices = [
        (
            slot(MasterKind::Dark, Some("60")),
            MasterChoice::Accepted(old.id.clone()),
        ),
        (
            slot(MasterKind::Dark, Some("120")),
            MasterChoice::Accepted(other.id.clone()),
        ),
        (
            slot(MasterKind::Bias, None),
            MasterChoice::Accepted(bias.id.clone()),
        ),
        (slot(MasterKind::Flat, Some("L")), MasterChoice::Declined),
    ]
    .into_iter()
    .collect();

    project.replace_master_choices(&old, &master("library-a", MasterKind::Dark));

    assert_eq!(
        project.master_choices[&slot(MasterKind::Dark, Some("60"))],
        MasterChoice::Accepted("library-a".to_string())
    );
    assert_eq!(
        project.master_choices[&slot(MasterKind::Dark, Some("120"))],
        MasterChoice::Accepted("project:b".to_string()),
        "another master stays"
    );
    assert_eq!(
        project.master_choices[&slot(MasterKind::Bias, None)],
        MasterChoice::Accepted("project:a".to_string()),
        "another kind with the same id stays"
    );
    assert_eq!(
        project.master_choices[&slot(MasterKind::Flat, Some("L"))],
        MasterChoice::Declined
    );
}
