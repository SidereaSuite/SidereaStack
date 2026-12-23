//! SIDEREA-245: the catalog build tool. The CLI is run on a tiny source, and, where the Tycho-2 download of the maintainer is
//! at hand (`catalog/tycho2`, ignored by git), the bundled star and color catalogs are rebuilt and must come out
//! byte for byte as the Swift tool made them.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use stack_astrometry::importers::{StarSource, Tycho2ColorSource};
use stack_astrometry::{StarCatalog, encode_star_catalog, encode_star_color_catalog};

fn tycho2_folder() -> Option<PathBuf> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/tycho2");
    folder.join("catalog.dat").exists().then_some(folder)
}

fn scratch_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("stack-astrometry-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn the_bundled_star_catalog_is_rebuilt_byte_for_byte_from_tycho_2() {
    let Some(folder) = tycho2_folder() else {
        eprintln!("skipped: catalog/tycho2 is not on this machine");
        return;
    };
    let result = StarSource::Tycho2.load(&folder, 11.0).unwrap();
    let rebuilt = encode_star_catalog(&result.stars, &result.info);
    let bundled = std::fs::read(common::resource_dir().join("stars.sdrstars")).unwrap();
    assert!(
        rebuilt == bundled,
        "stars.sdrstars differs ({} vs {} bytes)",
        rebuilt.len(),
        bundled.len()
    );
}

#[test]
fn the_bundled_color_catalog_is_rebuilt_byte_for_byte_from_tycho_2() {
    let Some(folder) = tycho2_folder() else {
        eprintln!("skipped: catalog/tycho2 is not on this machine");
        return;
    };
    let result = Tycho2ColorSource::load(&folder, 11.0).unwrap();
    let rebuilt = encode_star_color_catalog(&result.stars, &result.info);
    let bundled = std::fs::read(common::resource_dir().join("tycho2-colors.sdrcolors")).unwrap();
    assert!(
        rebuilt == bundled,
        "tycho2-colors.sdrcolors differs ({} vs {} bytes)",
        rebuilt.len(),
        bundled.len()
    );
}

fn tool() -> Command {
    Command::new(env!("CARGO_BIN_EXE_build-catalog"))
}

#[test]
fn the_tool_builds_a_star_catalog_from_a_neutral_csv() {
    let dir = scratch_dir("build-catalog-cli");
    let input = dir.join("stars.csv");
    let output = dir.join("out").join("stars.sdrstars");
    std::fs::write(
        &input,
        "ra_deg,dec_deg,mag\n10.5,-20.25,8.1\n11,12,13.5\n200,45,3.0\n",
    )
    .unwrap();
    let run = tool()
        .args([
            "stars",
            "--source",
            "neutral-csv",
            "--mag-limit",
            "10",
            "--source-name",
            "Test",
            "--epoch",
            "1991.25",
        ])
        .arg("--input")
        .arg(&input)
        .arg("--output")
        .arg(&output)
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let catalog = StarCatalog::load(&output).unwrap();
    assert_eq!(catalog.count, 2);
    assert_eq!(catalog.info.source_name, "Test");
    assert_eq!(catalog.info.epoch, 1991.25);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_tool_names_what_is_wrong() {
    let run = tool()
        .args([
            "stars",
            "--source",
            "bogus",
            "--input",
            "x",
            "--mag-limit",
            "9",
            "--output",
            "y",
        ])
        .output()
        .unwrap();
    assert!(!run.status.success());
    assert!(String::from_utf8_lossy(&run.stderr).contains("unknown source"));

    let run = tool()
        .args(["stars", "--source", "tycho2"])
        .output()
        .unwrap();
    assert!(!run.status.success());
    assert!(String::from_utf8_lossy(&run.stderr).contains("missing --input"));

    let run = tool().output().unwrap();
    assert!(!run.status.success());
    assert!(String::from_utf8_lossy(&run.stderr).contains("usage"));
}
