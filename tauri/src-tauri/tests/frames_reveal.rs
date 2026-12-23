//! "Show in Finder" and "Show File Header…" of a frame (SIDEREA-257): what the context menu offers for the selected files and what the
//! platforms start. The file managers themselves are never started here.

mod frames_support;

use std::ffi::OsString;
use std::path::PathBuf;

use frames_support::{Events, Spec, TempDir, add_and_wait, project, write_frame};
use stack_app_lib::frames::reveal::{Platform, header_of, open_folder_command, reveal_command};
use stack_app_lib::frames::table::TableRequest;

#[test]
fn the_menu_offers_the_files_that_exist_and_a_header_only_for_one_fits_frame() {
    let root = TempDir::new();
    let (_, state) = project(&root, "Project");
    let folder = root.join("frames");
    let kept = write_frame(&folder, "a.fits", &Spec::light().filter("L"));
    let gone = write_frame(&folder, "b.fits", &Spec::light().filter("L"));
    add_and_wait(&state, vec![folder], &Events::default());
    std::fs::remove_file(&gone).unwrap();
    let text = |path: &PathBuf| path.to_string_lossy().into_owned();
    let request = TableRequest::default();

    let one = state.menu(&[text(&kept)], &request).unwrap();
    assert_eq!(one.existing, [text(&kept)]);
    assert!(one.can_show_header);

    let missing = state.menu(&[text(&gone)], &request).unwrap();
    assert!(missing.existing.is_empty());
    assert!(
        !missing.can_show_header,
        "a file that is gone has no header"
    );

    let both = state.menu(&[text(&kept), text(&gone)], &request).unwrap();
    assert_eq!(both.existing, [text(&kept)]);
    assert!(!both.can_show_header, "the header window shows one file");
}

#[test]
fn the_header_of_a_frame_lists_its_cards_and_a_file_without_a_header_is_refused() {
    let root = TempDir::new();
    let frame = write_frame(
        &root.join("frames"),
        "a.fits",
        &Spec::light().filter("L").exposure(30.0),
    );
    let header = header_of(&frame).unwrap();
    assert_eq!(header.format, "FITS");
    assert_eq!(header.name, "a.fits");
    assert!(
        header.cards.iter().any(|card| card.keyword == "FILTER"),
        "{:?}",
        header.cards
    );

    let raw = root.join("frames").join("a.cr2");
    std::fs::write(&raw, b"not a header").unwrap();
    assert!(header_of(&raw).is_err());
    assert!(!stack_app_lib::frames::reveal::has_header(&raw));
}

#[test]
fn each_platform_starts_its_own_file_manager() {
    let files = [PathBuf::from("/data/b.fits"), PathBuf::from("/data/a.fits")];
    let args = |list: &[&str]| list.iter().map(OsString::from).collect::<Vec<_>>();
    assert_eq!(
        reveal_command(Platform::Mac, &files),
        Some(("open", args(&["-R", "/data/b.fits", "/data/a.fits"])))
    );
    assert_eq!(
        reveal_command(Platform::Windows, &files),
        Some(("explorer", args(&["/select,/data/b.fits"])))
    );
    assert_eq!(
        reveal_command(Platform::Linux, &files),
        Some(("xdg-open", args(&["/data"])))
    );
    assert_eq!(reveal_command(Platform::Mac, &[]), None);
}

#[test]
fn each_platform_opens_the_logs_folder_in_its_own_file_manager() {
    let logs = PathBuf::from("/data/Project/logs");
    let args = |text: &str| vec![OsString::from(text)];
    assert_eq!(
        open_folder_command(Platform::Mac, &logs),
        ("open", args("/data/Project/logs"))
    );
    assert_eq!(
        open_folder_command(Platform::Windows, &logs),
        ("explorer", args("/data/Project/logs"))
    );
    assert_eq!(
        open_folder_command(Platform::Linux, &logs),
        ("xdg-open", args("/data/Project/logs"))
    );
}
