//! Port of `SnapshotFileTests`.

mod common;

use std::path::Path;

#[cfg(unix)]
use common::TempDir;
use stack_io::snapshot_file::{base_name, file_extension, file_name, next_name, silent_directory};

fn p(path: &str) -> Option<&Path> {
    Some(Path::new(path))
}

#[test]
fn fits_and_xisf_keep_their_format_everything_else_becomes_fits() {
    assert_eq!(file_extension(p("/a/M31.fits")), "fits");
    assert_eq!(file_extension(p("/a/M31.FIT")), "fit");
    assert_eq!(file_extension(p("/a/M31.xisf")), "xisf");
    assert_eq!(file_extension(p("/a/M31.tif")), "fits");
    assert_eq!(file_extension(p("/a/IMG_0001.CR2")), "fits");
    assert_eq!(file_extension(None), "fits");
}

#[test]
fn the_base_name_loses_an_earlier_snapshot_number_only() {
    assert_eq!(base_name(p("/a/M31.fits"), None), "M31");
    assert_eq!(base_name(p("/a/M31_v02.fits"), None), "M31");
    // A camera's own counter is not a snapshot number.
    assert_eq!(base_name(p("/a/IMG_0123.fits"), None), "IMG_0123");
    assert_eq!(base_name(p("/a/_v01.fits"), None), "_v01");
    assert_eq!(base_name(None, Some("Stack: M31/1")), "Stack- M31-1");
    assert_eq!(base_name(None, None), "Untitled");
}

#[test]
fn a_typed_name_gets_the_formats_extension_once() {
    assert_eq!(
        file_name("M31 clean", "fits").as_deref(),
        Some("M31 clean.fits")
    );
    assert_eq!(
        file_name("  M31_v02.FITS ", "fits").as_deref(),
        Some("M31_v02.fits")
    );
    assert_eq!(file_name("M31.v2", "xisf").as_deref(), Some("M31.v2.xisf"));
    assert_eq!(file_name("", "fits"), None);
    assert_eq!(file_name(" .fits", "fits"), None);
    assert_eq!(file_name(".hidden", "fits"), None);
    assert_eq!(file_name("a/b", "fits"), None);
    assert_eq!(file_name("a:b", "fits"), None);
}

#[test]
fn a_typed_name_with_a_character_windows_forbids_is_refused() {
    for typed in ["a\\b", "a*b", "a?b", "a\"b", "a<b", "a>b", "a|b"] {
        assert_eq!(file_name(typed, "fits"), None, "{typed}");
    }
}

#[test]
fn a_typed_name_with_a_control_character_is_refused() {
    for typed in ["a\tb", "a\u{0}b", "a\u{7F}b"] {
        assert_eq!(file_name(typed, "fits"), None, "{typed:?}");
    }
}

#[test]
fn a_title_with_a_control_character_becomes_a_dash() {
    assert_eq!(base_name(None, Some("a\tb")), "a-b");
    assert_eq!(base_name(None, Some("a\u{0}b")), "a-b");
    assert_eq!(base_name(None, Some("a\u{7F}b")), "a-b");
}

#[test]
fn a_file_outside_the_results_folder_gets_its_copy_next_to_itself() {
    let results = p("/p/Project/results");
    let directory = |source: &str, folder| {
        silent_directory(p(source), folder).map(|path| path.display().to_string())
    };
    assert_eq!(
        directory("/data/M31.fits", results).as_deref(),
        Some("/data")
    );
    assert_eq!(directory("/data/M31.fits", None).as_deref(), Some("/data"));
    // A name that only starts like the folder is not inside it.
    assert_eq!(
        directory("/p/Project/results-old/M31.fits", results).as_deref(),
        Some("/p/Project/results-old")
    );
    // `..` is resolved before the comparison.
    assert!(directory("/p/Project/results/../export/M31.fits", results).is_some());
}

#[test]
fn a_file_in_the_results_folder_has_no_place_of_its_own() {
    let results = p("/p/Project/results");
    assert_eq!(
        silent_directory(p("/p/Project/results/M31.fits"), results),
        None
    );
    assert_eq!(
        silent_directory(p("/p/Project/results/sub/M31.fits"), results),
        None
    );
    assert_eq!(
        silent_directory(p("/p/Project/results/../results/M31.fits"), results),
        None
    );
    // An image without a file has none either.
    assert_eq!(silent_directory(None, results), None);
}

#[cfg(unix)]
#[test]
fn a_symbolic_link_into_the_results_folder_counts_as_inside() {
    let dir = TempDir::new();
    let results = dir.file("results");
    std::fs::create_dir(&results).unwrap();
    let link = dir.file("link");
    std::os::unix::fs::symlink(&results, &link).unwrap();
    assert_eq!(
        silent_directory(Some(&link.join("M31.fits")), Some(&results)),
        None
    );
}

#[test]
fn a_title_with_a_character_windows_forbids_becomes_a_dash() {
    assert_eq!(base_name(None, Some("M31 *best?")), "M31 -best-");
    assert_eq!(base_name(None, Some("a\\b|c<d>e\"f")), "a-b-c-d-e-f");
}

#[test]
fn the_number_is_one_above_the_highest_in_the_folder() {
    assert_eq!(next_name("M31", "fits", &[]), "M31_v01.fits");
    assert_eq!(
        next_name(
            "M31",
            "fits",
            &["M31.fits", "M31_v01.fits", "M31_v03.FITS", "M32_v09.fits"]
        ),
        "M31_v04.fits"
    );
    // A gap is not filled: after v03 comes v04 even if v02 was deleted.
    assert_eq!(
        next_name("M31", "xisf", &["M31_v01.xisf", "M31_v03.xisf"]),
        "M31_v04.xisf"
    );
    assert_eq!(next_name("M31", "fits", &["M31_v99.fits"]), "M31_v100.fits");
    assert_eq!(
        next_name("M31", "fits", &["M31_vx.fits", "M31_v.fits"]),
        "M31_v01.fits"
    );
    // Only plain digits are a snapshot number: a sign is not one.
    assert_eq!(
        next_name("M31", "fits", &["M31_v+05.fits", "M31_v-3.fits"]),
        "M31_v01.fits"
    );
}

#[test]
fn the_snapshot_marker_is_recognized_in_any_case() {
    // "M31_V02" carries the marker "_V" and the number 02, so the base is "M31" and the next snapshot is v03.
    let base = base_name(p("/a/M31_V02.fits"), None);
    assert_eq!(base, "M31");
    assert_eq!(next_name(&base, "fits", &["M31_V02.fits"]), "M31_v03.fits");
}

#[test]
fn a_title_without_usable_text_falls_back_to_untitled() {
    for title in ["", "   ", ".", "..  "] {
        assert_eq!(base_name(None, Some(title)), "Untitled", "{title:?}");
    }
    // Leading dots would make a hidden file: ".M31" becomes "M31".
    assert_eq!(base_name(None, Some(".M31")), "M31");
    // A title of separators only is still a name once they are replaced.
    assert_eq!(base_name(None, Some("//")), "--");
}
