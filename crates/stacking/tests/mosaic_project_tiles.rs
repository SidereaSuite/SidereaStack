//! Swift: `FrameProjectTilesTests`. Not ported: `aTileWithoutLightsIsNotPartOfTheOverviewAndStopsNothing`, which runs
//! `MosaicOverview.load` (needs the analysis store of SIDEREA-254).

mod common;
mod mosaic_analysis_support;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use common::{TempDir, add_frames};
use mosaic_analysis_support::{frame, frame_at, point, project, url};
use stack_core::{FrameType, ImageBuffer, ImageMetadata, SkyCoordinate};
use stack_io::{FitsWriter, ImageWriter};
use stack_stacking::mosaic::tile_layout::{FramePosition, MosaicTile, TileLayout, TileSource};
use stack_stacking::time::Zone;
use stack_stacking::{FrameGroup, FrameProject, MissingFrame, RelinkFound, SessionFrame};

fn north() -> SkyCoordinate {
    point(150.0, 40.0)
}

fn east() -> SkyCoordinate {
    point(150.7, 40.0)
}

fn two_tiles() -> Vec<MosaicTile> {
    vec![
        MosaicTile::new("tile-1", 1, north()),
        MosaicTile::new("tile-2", 2, east()),
    ]
}

fn urls(names: &[&str]) -> BTreeSet<PathBuf> {
    names.iter().map(|name| url(name)).collect()
}

fn with_pointing(mut frame: SessionFrame, pointing: SkyCoordinate) -> SessionFrame {
    frame.info.metadata.pointing = Some(pointing);
    frame
}

fn positions(list: &[(&str, FramePosition)]) -> BTreeMap<PathBuf, FramePosition> {
    list.iter()
        .map(|(name, position)| (url(name), position.clone()))
        .collect()
}

// MARK: Header pointing

#[test]
fn a_frame_entry_carries_the_header_pointing() {
    let sample = project(vec![
        (with_pointing(frame("a", 0), north()), FrameGroup::Lights),
        (frame("b", 0), FrameGroup::Lights),
    ]);

    let pointings: Vec<Option<SkyCoordinate>> = sample
        .entries_in(FrameGroup::Lights)
        .iter()
        .map(|entry| entry.pointing)
        .collect();

    assert_eq!(pointings, [Some(north()), None]);
}

#[test]
fn a_fits_header_pointing_reaches_the_entry() {
    let root = TempDir::new();
    let file = root.join("light.fits");
    let image = ImageBuffer::filled(4, 3, 1, 0.1)
        .unwrap()
        .with_metadata(ImageMetadata {
            frame_type: Some(FrameType::Light),
            pointing: Some(north()),
            ..ImageMetadata::default()
        });
    FitsWriter.write(&image, &file).unwrap();
    let mut sample = FrameProject::new("Header");
    add_frames(&mut sample.session, &[file]);

    let entries = sample.entries_in(FrameGroup::Lights);

    let pointing = entries.first().and_then(|entry| entry.pointing).unwrap();
    assert!(pointing.angular_separation(&north()) < 1e-6);
}

// MARK: Overrides

#[test]
fn a_light_can_be_put_into_a_stored_tile_and_back_to_automatic() {
    let mut sample = project(vec![
        (frame("a", 0), FrameGroup::Lights),
        (frame("b", 0), FrameGroup::Lights),
    ]);
    sample.tiles = two_tiles();

    sample.set_tile(Some("tile-2"), &urls(&["a"]));
    assert_eq!(
        sample.tile_overrides,
        BTreeMap::from([(url("a"), "tile-2".to_string())])
    );

    sample.set_tile(None, &urls(&["a"]));
    assert!(sample.tile_overrides.is_empty());
}

#[test]
fn an_override_needs_a_light_and_a_stored_tile() {
    let mut sample = project(vec![
        (frame("a", 0), FrameGroup::Lights),
        (frame("d", 0), FrameGroup::Darks),
    ]);
    sample.tiles = two_tiles();

    sample.set_tile(Some("tile-2"), &urls(&["d"]));
    sample.set_tile(Some("tile-9"), &urls(&["a"]));

    assert!(sample.tile_overrides.is_empty());
}

#[test]
fn a_missing_light_keeps_its_override() {
    let mut sample = project(vec![(frame("a", 0), FrameGroup::Lights)]);
    sample.missing = vec![MissingFrame::new(url("gone"), FrameGroup::Lights)];
    sample.tiles = two_tiles();

    sample.set_tile(Some("tile-1"), &urls(&["gone"]));

    assert_eq!(
        sample.tile_overrides,
        BTreeMap::from([(url("gone"), "tile-1".to_string())])
    );
}

#[test]
fn a_frame_that_leaves_the_lights_loses_its_override() {
    let mut sample = project(vec![
        (frame("a", 0), FrameGroup::Lights),
        (frame("b", 0), FrameGroup::Lights),
    ]);
    sample.tiles = two_tiles();
    sample.set_tile(Some("tile-1"), &urls(&["a", "b"]));

    sample.move_frames(&urls(&["a"]), FrameGroup::Darks);
    sample.move_frames(&urls(&["b"]), FrameGroup::Lights);

    assert_eq!(
        sample.tile_overrides,
        BTreeMap::from([(url("b"), "tile-1".to_string())])
    );
}

#[test]
fn removing_a_frame_forgets_its_override_and_the_tiles_reference_to_it() {
    let mut sample = project(vec![
        (frame("a", 0), FrameGroup::Lights),
        (frame("b", 0), FrameGroup::Lights),
    ]);
    sample.tiles = two_tiles();
    sample.tiles[0].last_reference = Some(url("a"));
    sample.tiles[1].last_reference = Some(url("b"));
    sample.set_tile(Some("tile-1"), &urls(&["a"]));

    sample.remove(&urls(&["a"]));

    assert!(sample.tile_overrides.is_empty());
    let references: Vec<Option<PathBuf>> = sample
        .tiles
        .iter()
        .map(|tile| tile.last_reference.clone())
        .collect();
    assert_eq!(references, [None, Some(url("b"))]);
}

#[test]
fn emptying_the_project_empties_the_tiles_but_keeps_the_mosaic_switch() {
    let mut sample = project(vec![(frame("a", 0), FrameGroup::Lights)]);
    sample.tiles = two_tiles();
    sample.stack_settings.mosaic = true;
    sample.set_tile(Some("tile-1"), &urls(&["a"]));

    sample.remove_all_frames();

    assert!(sample.tiles.is_empty());
    assert!(sample.tile_overrides.is_empty());
    assert!(sample.stack_settings.mosaic);
}

#[test]
fn resetting_the_tiles_forgets_them_and_the_lights_put_into_them() {
    let mut sample = project(vec![
        (frame("a", 0), FrameGroup::Lights),
        (frame("b", 5), FrameGroup::Lights),
    ]);
    sample.tiles = two_tiles();
    sample.tiles[0].last_reference = Some(url("a"));
    sample.set_tile(Some("tile-1"), &urls(&["a"]));
    sample.stack_settings.mosaic = true;

    sample.reset_tiles();

    assert!(sample.tiles.is_empty());
    assert!(sample.tile_overrides.is_empty());
    // The frames and the mosaic switch stay.
    assert_eq!(sample.session[FrameGroup::Lights].len(), 2);
    assert!(sample.stack_settings.mosaic);
}

#[test]
fn relinking_moves_the_override_and_the_reference_to_the_new_file() {
    let mut sample = FrameProject::new("Moved");
    sample.missing = vec![MissingFrame::new(url("old"), FrameGroup::Lights)];
    sample.tiles = two_tiles();
    sample.tiles[1].last_reference = Some(url("old"));
    sample.set_tile(Some("tile-2"), &urls(&["old"]));

    let count = sample.relink(&[RelinkFound {
        missing: sample.missing[0].clone(),
        frame: frame("new", 0),
    }]);

    assert_eq!(count, 1);
    assert_eq!(
        sample.tile_overrides,
        BTreeMap::from([(url("new"), "tile-2".to_string())])
    );
    assert_eq!(sample.tiles[1].last_reference, Some(url("new")));
}

// MARK: Names and adopting

#[test]
fn renaming_a_tile_trims_the_name_and_a_blank_one_goes_back_to_the_number() {
    let mut sample = FrameProject::new("Names");
    sample.tiles = two_tiles();

    sample.rename_tile("tile-2", Some("  Heart  "));
    assert_eq!(sample.tiles[1].name.as_deref(), Some("Heart"));
    assert_eq!(sample.tiles[1].title(), "Heart");
    assert_eq!(sample.tiles[0].title(), "Tile 1");

    sample.rename_tile("tile-2", Some("   "));
    assert_eq!(sample.tiles[1].name, None);
    assert_eq!(sample.tiles[1].title(), "Tile 2");

    sample.rename_tile("tile-2", Some("Again"));
    sample.rename_tile("tile-2", None);
    assert_eq!(sample.tiles[1].name, None);

    sample.rename_tile("tile-7", Some("Nothing"));
    assert_eq!(sample.tiles.len(), 2);
}

#[test]
fn adopting_the_proposed_tiles_stores_them_once_and_leaves_stored_ones_alone() {
    let mut sample = project(vec![
        (with_pointing(frame("a", 0), north()), FrameGroup::Lights),
        (with_pointing(frame("b", 1), east()), FrameGroup::Lights),
    ]);
    let mut own = MosaicTile::new("tile-1", 1, north());
    own.name = Some("Own".into());
    sample.tiles = vec![own];
    let found = positions(&[
        ("a", FramePosition::Pointing(north())),
        ("b", FramePosition::Pointing(east())),
    ]);

    let layout = sample.tile_layout(&found, None);
    assert_eq!(
        layout
            .proposed
            .iter()
            .map(|tile| tile.id.as_str())
            .collect::<Vec<_>>(),
        ["tile-2"]
    );
    sample.adopt_proposed_tiles(&layout);
    sample.adopt_proposed_tiles(&layout);

    assert_eq!(
        sample
            .tiles
            .iter()
            .map(|tile| tile.id.as_str())
            .collect::<Vec<_>>(),
        ["tile-1", "tile-2"]
    );
    assert_eq!(sample.tiles[0].name.as_deref(), Some("Own"));
    assert!(sample.tile_layout(&found, None).proposed.is_empty());
    assert_eq!(
        sample.tile_layout(&found, None).tile_of,
        BTreeMap::from([
            (url("a"), "tile-1".to_string()),
            (url("b"), "tile-2".to_string())
        ])
    );
}

// MARK: The layout of a project

#[test]
fn the_layout_uses_the_projects_overrides_and_leaves_other_groups_out() {
    let mut sample = project(vec![
        (with_pointing(frame("a", 0), north()), FrameGroup::Lights),
        (with_pointing(frame("d", 0), east()), FrameGroup::Darks),
    ]);
    sample.tiles = two_tiles();
    sample.set_tile(Some("tile-2"), &urls(&["a"]));

    let layout = sample.tile_layout(
        &positions(&[
            ("a", FramePosition::Pointing(north())),
            ("d", FramePosition::Pointing(east())),
        ]),
        None,
    );

    assert_eq!(
        layout.tile_of,
        BTreeMap::from([(url("a"), "tile-2".to_string())])
    );
    assert_eq!(layout.source.get(&url("a")), Some(&TileSource::Manual));
}

#[test]
fn an_excluded_light_keeps_its_tile() {
    let mut sample = project(vec![(
        with_pointing(frame("a", 0), north()),
        FrameGroup::Lights,
    )]);
    sample.set_excluded(&urls(&["a"]), true);

    let layout = sample.tile_layout(&positions(&[("a", FramePosition::Pointing(north()))]), None);

    assert_eq!(
        layout.tile_of.get(&url("a")).map(String::as_str),
        Some("tile-1")
    );
}

#[test]
fn the_field_size_comes_from_the_headers_pixel_scale_before_a_solution() {
    // 3.76 um at 1000 mm is 0.7756 "/px; 4176 px are 0.8997 degrees.
    let mut big = frame_at(url("a"), 0, 6248, 4176);
    big.info.metadata.focal_length = Some(1000.0);
    big.info.metadata.pixel_size = Some(3.76);
    let sample = project(vec![(big, FrameGroup::Lights)]);

    let from_header = sample.tile_layout(&BTreeMap::new(), Some(2.0));
    assert!((from_header.radius_degrees - 0.2249).abs() < 0.0005);

    let plain = project(vec![(frame("a", 0), FrameGroup::Lights)]);
    assert!(
        (plain
            .tile_layout(&BTreeMap::new(), Some(2.0))
            .radius_degrees
            - 0.5 * 1.0)
            .abs()
            < 1e-12
    );
    assert_eq!(
        plain.tile_layout(&BTreeMap::new(), None).radius_degrees,
        TileLayout::FALLBACK_RADIUS_DEGREES
    );
}

#[test]
fn the_time_order_is_the_projects_sort_moment_not_the_header_reading() {
    // The camera RAW frame reads 22:00 on the camera's wall clock, which is 20:00 UTC in Berlin: it was captured before the FITS frame
    // at 21:30 UTC although its reading is later.
    let raw_path = PathBuf::from("/frames/raw.cr3");
    let mut raw = frame_at(raw_path.clone(), 0, 10, 10);
    raw.info.metadata.exposure_time = None;
    let mut sample = FrameProject::new("Clock");
    sample.time_zone = Zone::from_identifier("Europe/Berlin").unwrap();
    sample.session.restore(raw, FrameGroup::Lights);
    let mut fits = frame("fits", 0);
    fits.info.metadata.date_obs = Some("2026-04-20T21:30:00".into());
    sample.session.restore(fits, FrameGroup::Lights);
    let found = BTreeMap::from([
        (raw_path.clone(), FramePosition::Pointing(north())),
        (url("fits"), FramePosition::Pointing(east())),
    ]);

    let layout = sample.tile_layout(&found, None);

    // The first light in time creates tile 1: the RAW frame at 20:00 UTC.
    assert_eq!(
        layout.tile_of.get(&raw_path).map(String::as_str),
        Some("tile-1")
    );
    assert_eq!(
        layout.tile_of.get(&url("fits")).map(String::as_str),
        Some("tile-2")
    );
}
