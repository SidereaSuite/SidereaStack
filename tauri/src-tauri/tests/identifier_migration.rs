//! The one-time take-over of the folders of the former identifier (SIDEREA-260), on temp folders only.

use std::fs;
use std::path::{Path, PathBuf};

use stack_app_lib::identifier_migration::{OLD_IDENTIFIER, copy_if_new, old_folder_of};

fn folder(name: &str) -> PathBuf {
    let path = std::env::temp_dir()
        .join(format!("siderea-identifier-{}", std::process::id()))
        .join(name);
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn old_with_files(root: &Path) -> PathBuf {
    let old = root.join(OLD_IDENTIFIER);
    fs::create_dir_all(old.join("Masters/2026")).unwrap();
    fs::write(old.join("settings.json"), b"{\"language\":\"de\"}").unwrap();
    fs::write(old.join("recent-projects.json"), b"[]").unwrap();
    fs::write(old.join("swift-import.done"), b"").unwrap();
    fs::write(old.join("Masters/2026/dark.fits"), b"SIMPLE").unwrap();
    old
}

#[test]
fn the_old_folder_sits_next_to_the_new_one() {
    let new = Path::new("/support/de.kuhlmay.siderea.stack");
    assert_eq!(
        old_folder_of(new, "de.kuhlmay.siderea.stack"),
        Some(PathBuf::from("/support").join(OLD_IDENTIFIER))
    );
}

#[test]
fn a_folder_not_named_after_the_identifier_has_no_old_one() {
    assert_eq!(
        old_folder_of(Path::new("/support/Siderea"), "de.kuhlmay.siderea.stack"),
        None
    );
}

#[test]
fn the_old_folder_is_copied_with_everything_in_it_and_kept() {
    let root = folder("copy");
    let old = old_with_files(&root);
    let new = root.join("de.kuhlmay.siderea.stack");
    assert!(copy_if_new(&old, &new).unwrap());
    assert_eq!(
        fs::read(new.join("settings.json")).unwrap(),
        b"{\"language\":\"de\"}"
    );
    assert_eq!(fs::read(new.join("recent-projects.json")).unwrap(), b"[]");
    assert!(new.join("swift-import.done").exists());
    assert_eq!(
        fs::read(new.join("Masters/2026/dark.fits")).unwrap(),
        b"SIMPLE"
    );
    // The old folder stays as it was.
    assert_eq!(
        fs::read(old.join("settings.json")).unwrap(),
        b"{\"language\":\"de\"}"
    );
    assert!(old.join("Masters/2026/dark.fits").exists());
}

#[test]
fn an_existing_new_folder_is_left_alone() {
    let root = folder("existing");
    let old = old_with_files(&root);
    let new = root.join("de.kuhlmay.siderea.stack");
    fs::create_dir_all(&new).unwrap();
    fs::write(new.join("settings.json"), b"{\"language\":\"en\"}").unwrap();
    assert!(!copy_if_new(&old, &new).unwrap());
    assert_eq!(
        fs::read(new.join("settings.json")).unwrap(),
        b"{\"language\":\"en\"}"
    );
    assert!(!new.join("recent-projects.json").exists());
}

#[test]
fn an_empty_new_folder_counts_as_existing() {
    let root = folder("empty-new");
    let old = old_with_files(&root);
    let new = root.join("de.kuhlmay.siderea.stack");
    fs::create_dir_all(&new).unwrap();
    assert!(!copy_if_new(&old, &new).unwrap());
    assert!(!new.join("settings.json").exists());
}

#[test]
fn without_an_old_folder_nothing_happens() {
    let root = folder("no-old");
    let new = root.join("de.kuhlmay.siderea.stack");
    assert!(!copy_if_new(&root.join(OLD_IDENTIFIER), &new).unwrap());
    assert!(!new.exists());
}

#[test]
fn a_file_in_place_of_the_old_folder_is_not_copied() {
    let root = folder("old-is-file");
    let old = root.join(OLD_IDENTIFIER);
    fs::write(&old, b"not a folder").unwrap();
    let new = root.join("de.kuhlmay.siderea.stack");
    assert!(!copy_if_new(&old, &new).unwrap());
    assert!(!new.exists());
}

#[test]
fn a_leftover_of_an_interrupted_copy_does_not_block_the_next_one() {
    let root = folder("interrupted");
    let old = old_with_files(&root);
    let new = root.join("de.kuhlmay.siderea.stack");
    let leftover = root.join("de.kuhlmay.siderea.stack.migrating");
    fs::create_dir_all(&leftover).unwrap();
    fs::write(leftover.join("stale.json"), b"x").unwrap();
    assert!(copy_if_new(&old, &new).unwrap());
    assert!(new.join("settings.json").exists());
    assert!(!new.join("stale.json").exists());
    assert!(!leftover.exists());
}

#[cfg(unix)]
#[test]
fn symbolic_links_are_skipped() {
    let root = folder("symlink");
    let old = old_with_files(&root);
    std::os::unix::fs::symlink(&root, old.join("loop")).unwrap();
    let new = root.join("de.kuhlmay.siderea.stack");
    assert!(copy_if_new(&old, &new).unwrap());
    assert!(new.join("settings.json").exists());
    assert!(!new.join("loop").exists());
}
