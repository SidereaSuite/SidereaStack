//! What the Stack step adds to the Frames step (SIDEREA-259): the notes of the last run in the table (frames it skipped, stars its
//! alignment counted) and the mosaic tiles (the Tile column and the Tile submenu of the context menu). Temp folders, tiny FITS frames.

#[path = "frames_support/mod.rs"]
mod frames_support;

use std::collections::BTreeMap;

use frames_support::{Events, Spec, TempDir, add_and_wait, project, write_frame};
use stack_app_lib::analyze::RunNotes;
use stack_app_lib::frames::state::EditAction;
use stack_app_lib::frames::table::TableRequest;

fn two_lights(root: &TempDir) -> Vec<std::path::PathBuf> {
    let folder = root.join("sky");
    vec![
        write_frame(
            &folder,
            "l1.fits",
            &Spec::light().filter("L").night("2026-04-20T22:00:00"),
        ),
        write_frame(
            &folder,
            "l2.fits",
            &Spec::light().filter("L").night("2026-04-20T22:30:00"),
        ),
    ]
}

#[test]
fn the_notes_of_a_run_reach_the_table() {
    let root = TempDir::new();
    let (_, state) = project(&root, "Project");
    let lights = two_lights(&root);
    add_and_wait(&state, lights.clone(), &Events::default());
    let request = TableRequest::default();
    let before = state.rows(&request, 0, 10).expect("rows");
    assert!(before.iter().all(|row| row.status.kind != "skipped"));

    state.set_run_notes(RunNotes {
        skipped: BTreeMap::from([(lights[0].clone(), "Too few stars".to_string())]),
        aligned_stars: BTreeMap::new(),
        tiles: BTreeMap::new(),
    });

    let after = state.rows(&request, 0, 10).expect("rows");
    let skipped: Vec<_> = after
        .iter()
        .filter(|row| row.status.kind == "skipped")
        .collect();
    assert_eq!(skipped.len(), 1, "one light was skipped");
    assert_eq!(skipped[0].url, lights[0].to_string_lossy());
    assert!(skipped[0].status.text.contains("Too few stars"));
}

#[test]
fn a_mosaic_offers_its_tiles_and_a_light_goes_into_the_tile_chosen() {
    let root = TempDir::new();
    let (_, state) = project(&root, "Project");
    let lights = two_lights(&root);
    add_and_wait(&state, lights.clone(), &Events::default());
    let request = TableRequest::default();
    let urls: Vec<String> = lights
        .iter()
        .map(|light| light.to_string_lossy().into_owned())
        .collect();

    // A plain stack has no Tile submenu and no tiles in the table.
    let plain = state.menu(&urls, &request).expect("a menu");
    assert!(!plain.offers_tiles);
    assert!(!state.snapshot().mosaic);

    // The project already has two tiles (the Stack step stores the ones its overview proposes; lights without a position have none).
    state.with_project_store(&mut |store| {
        store.update_without_undo(|project| {
            project.stack_settings.mosaic = true;
            project.tiles = vec![
                stack_stacking::MosaicTile::new(
                    "tile-1",
                    1,
                    stack_core::SkyCoordinate::new(10.0, 40.0),
                ),
                stack_stacking::MosaicTile::new(
                    "tile-2",
                    2,
                    stack_core::SkyCoordinate::new(12.0, 40.0),
                ),
            ];
        })
    });
    assert!(state.snapshot().mosaic);
    let menu = state.menu(&urls, &request).expect("a menu");
    assert!(menu.offers_tiles);
    assert_eq!(menu.tiles.len(), 2);
    assert_eq!(menu.tiles[0].title, "Tile 1");
    assert!(menu.automatic_tile_is_current);
    let tile = menu.tiles[0].clone();
    assert!(!tile.is_current);

    // Lights without a position are in no tile until somebody puts them in one.
    let rows = state.rows(&request, 0, 10).expect("rows");
    assert!(rows.iter().all(|row| row.tile.is_none()), "{rows:?}");

    // One light is put into the tile by hand.
    state
        .edit(&EditAction::SetTile {
            urls: vec![urls[0].clone()],
            tile: Some(tile.id.clone()),
        })
        .expect("the tile is set");
    let rows = state.rows(&request, 0, 10).expect("rows");
    let placed: Vec<_> = rows.iter().filter(|row| row.tile.is_some()).collect();
    assert_eq!(placed.len(), 1);
    assert_eq!(placed[0].url, urls[0]);
    assert_eq!(placed[0].tile.as_deref(), Some("Tile 1"));
    let menu = state.menu(&urls[..1], &request).expect("a menu");
    assert!(!menu.automatic_tile_is_current);
    assert!(
        menu.tiles
            .iter()
            .any(|entry| entry.id == tile.id && entry.is_current)
    );

    // Back to automatic.
    state
        .edit(&EditAction::SetTile {
            urls: vec![urls[0].clone()],
            tile: None,
        })
        .expect("the tile is cleared");
    let menu = state.menu(&urls[..1], &request).expect("a menu");
    assert!(menu.automatic_tile_is_current);

    // A project that stacks plain frames ignores a tile that does not exist.
    state
        .edit(&EditAction::SetTile {
            urls: vec![urls[0].clone()],
            tile: Some("no-such-tile".to_string()),
        })
        .expect("a stale id changes nothing");
    let menu = state.menu(&urls[..1], &request).expect("a menu");
    assert!(menu.automatic_tile_is_current);
}
