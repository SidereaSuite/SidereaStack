//! Swift: `FrameProjectTests`, `FrameExclusionTests` and the container tests of `SessionTests` (everything that needs files).
//! `project.session.add` of Swift is `add_frames` here until the import is ported.

mod common;

use std::collections::BTreeSet;
use std::path::PathBuf;

use common::{FrameSpec, TempDir, add_frames, paths, urls_of, write_frame};
use stack_core::BayerPattern;
use stack_stacking::{
    CaptureScope, CaptureSession, FlatOverrideKey, FrameGroup, FrameProject, MasterChoice,
    MasterKind, MasterSlot, MissingFrame, ProjectFolder, StackingSession,
};

fn file_size(path: &std::path::Path) -> i64 {
    i64::try_from(std::fs::metadata(path).expect("a file").len()).expect("a small file")
}

#[test]
fn linked_frames_size_adds_up_the_loaded_files_and_ignores_missing_ones() {
    let root = TempDir::new();
    let light = write_frame(root.path(), "light.fits", &FrameSpec::light());
    let dark = write_frame(root.path(), "dark.fits", &FrameSpec::dark().size(8, 6));
    let gone = root.join("gone.fits");
    std::fs::write(&gone, vec![0u8; 1000]).unwrap();
    let mut project = FrameProject::new("M31");
    add_frames(&mut project.session, &[light.clone(), dark.clone()]);
    project.missing = vec![MissingFrame::new(&gone, FrameGroup::Lights)];

    let sizes = file_size(&light) + file_size(&dark);

    assert!(sizes > 0);
    assert_eq!(project.frame_urls(), paths(&[&light, &dark]));
    assert_eq!(project.linked_frames_bytes(), sizes);
    assert_eq!(FrameProject::new("empty").linked_frames_bytes(), 0);
}

#[test]
fn clearing_a_project_takes_out_every_frame_and_what_was_decided_about_them() {
    let root = TempDir::new();
    let light = write_frame(root.path(), "light.fits", &FrameSpec::light());
    let dark = write_frame(root.path(), "dark.fits", &FrameSpec::dark());
    let gone = root.join("gone.fits");
    let mut project = FrameProject::new("M31");
    project.time_zone = stack_stacking::time::Zone::from_identifier("Europe/Berlin").unwrap();
    add_frames(&mut project.session, &[light.clone(), dark.clone()]);
    project.missing = vec![MissingFrame::new(&gone, FrameGroup::Flats)];
    project.excluded = paths(&[&light]);
    project.kept = paths(&[&dark]);
    project.capture_sessions = vec![CaptureSession {
        name: Some("First".into()),
        ..CaptureSession::new("s1")
    }];
    project
        .capture_scopes
        .insert(light.clone(), CaptureScope::all());
    project.stack_settings.reference = Some(light.clone());
    project.stack_settings.normalizes = false;
    project.master_choices.insert(
        MasterSlot::new(MasterKind::Dark, Some("60"), None),
        MasterChoice::Accepted("lib-dark".into()),
    );
    project
        .flat_overrides
        .insert(FlatOverrideKey::new("s1", Some("L")));
    assert!(!project.master_choices.is_empty() && !project.flat_overrides.is_empty());

    project.remove_all_frames();

    assert!(project.frame_urls().is_empty());
    assert!(project.missing.is_empty());
    assert!(project.excluded.is_empty() && project.kept.is_empty());
    assert!(project.capture_sessions.is_empty() && project.capture_scopes.is_empty());
    assert!(project.master_choices.is_empty() && project.flat_overrides.is_empty());
    assert_eq!(project.stack_settings.reference, None);
    // The name, the time zone and the settings that are not tied to a frame stay.
    assert_eq!(project.name, "M31");
    assert_eq!(project.time_zone.identifier(), "Europe/Berlin");
    assert!(!project.stack_settings.normalizes);
}

#[cfg(unix)]
#[test]
fn a_frame_linked_through_a_symbolic_link_counts_the_file_it_points_to() {
    let root = TempDir::new();
    let target = write_frame(&root.join("real"), "light.fits", &FrameSpec::light());
    let link = root.join("Lights/light.fits");
    std::fs::create_dir_all(link.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&target, &link).unwrap();
    let mut project = FrameProject::new("M31");
    add_frames(&mut project.session, std::slice::from_ref(&link));

    assert_eq!(project.frame_urls(), paths(&[&link]));
    assert_eq!(project.linked_frames_bytes(), file_size(&target));
}

#[test]
fn a_loaded_frame_whose_file_is_gone_counts_as_nothing() {
    let root = TempDir::new();
    let kept = write_frame(root.path(), "kept.fits", &FrameSpec::light());
    let deleted = write_frame(root.path(), "deleted.fits", &FrameSpec::light());
    let mut project = FrameProject::new("M31");
    add_frames(&mut project.session, &[kept.clone(), deleted.clone()]);
    // Deleted after loading, so it is still a loaded frame and not a missing one.
    std::fs::remove_file(&deleted).unwrap();

    assert_eq!(project.frame_urls().len(), 2);
    assert_eq!(project.linked_frames_bytes(), file_size(&kept));
}

#[test]
fn a_cancelled_frames_measurement_counts_nothing() {
    let root = TempDir::new();
    let mut project = FrameProject::new("M31");
    add_frames(
        &mut project.session,
        &[write_frame(root.path(), "light.fits", &FrameSpec::light())],
    );
    assert!(project.linked_frames_bytes() > 0);

    assert_eq!(project.linked_frames_bytes_cancellable(&|| true), 0);
}

#[test]
fn carries_the_header_fields_into_the_entry() {
    let root = TempDir::new();
    let spec = FrameSpec::light()
        .bayer(BayerPattern::Rggb)
        .exposure(180.0)
        .gain(120.0)
        .temperature(-10.5)
        .filter("L-eXtreme")
        .date_obs("2026-10-24T21:13:05")
        .size(6, 4);
    let url = write_frame(root.path(), "light.fits", &spec);

    let mut project = FrameProject::new("M31");
    add_frames(&mut project.session, std::slice::from_ref(&url));

    let entries = project.entries();
    assert_eq!(entries.len(), 1);
    let entry = &entries[0];
    assert_eq!(entry.url, url);
    assert_eq!(entry.group, FrameGroup::Lights);
    assert_eq!(entry.exposure_time, Some(180.0));
    assert_eq!(entry.gain, Some(120.0));
    assert_eq!(entry.sensor_temperature, Some(-10.5));
    assert_eq!(entry.width, 6);
    assert_eq!(entry.height, 4);
    assert_eq!(entry.channel_count, 1);
    assert_eq!(entry.bayer_pattern, Some(BayerPattern::Rggb));
    assert_eq!(entry.filter.as_deref(), Some("L-eXtreme"));
    assert_eq!(entry.date_obs.as_deref(), Some("2026-10-24T21:13:05"));
    assert_eq!(
        entry.captured_at,
        stack_stacking::time::CaptureTime::parse("2026-10-24T21:13:05")
    );
    assert!(entry.captured_at.is_some());
    assert!(!entry.uses_camera_clock);
}

#[test]
fn takes_size_and_channels_of_an_rgb_frame_from_the_header() {
    let root = TempDir::new();
    let url = write_frame(
        root.path(),
        "rgb.fits",
        &FrameSpec::light().size(5, 2).channels(3),
    );

    let mut project = FrameProject::new("RGB");
    add_frames(&mut project.session, &[url]);

    let entry = &project.entries()[0];
    assert_eq!((entry.channel_count, entry.width, entry.height), (3, 5, 2));
}

#[test]
fn leaves_missing_header_fields_none() {
    let root = TempDir::new();
    let url = write_frame(root.path(), "bare.fits", &FrameSpec::bias());

    let mut project = FrameProject::new("Bare");
    add_frames(&mut project.session, &[url]);

    let entry = &project.entries()[0];
    assert_eq!(entry.group, FrameGroup::Bias);
    assert!(
        entry.exposure_time.is_none() && entry.gain.is_none() && entry.sensor_temperature.is_none()
    );
    assert!(
        entry.bayer_pattern.is_none()
            && entry.filter.is_none()
            && entry.date_obs.is_none()
            && entry.captured_at.is_none()
    );
}

#[test]
fn groups_entries_by_image_type_and_follows_manual_moves() {
    let root = TempDir::new();
    let light = write_frame(root.path(), "l.fits", &FrameSpec::light());
    let dark = write_frame(root.path(), "d.fits", &FrameSpec::dark());
    let flat = write_frame(root.path(), "f.fits", &FrameSpec::flat());
    let bias = write_frame(root.path(), "b.fits", &FrameSpec::bias());

    let mut project = FrameProject::new("Groups");
    add_frames(
        &mut project.session,
        &[light.clone(), dark.clone(), flat.clone(), bias.clone()],
    );

    let urls = |group| {
        project
            .entries_in(group)
            .into_iter()
            .map(|entry| entry.url)
            .collect::<Vec<_>>()
    };
    assert_eq!(urls(FrameGroup::Lights), vec![light]);
    assert_eq!(urls(FrameGroup::Darks), vec![dark.clone()]);
    assert_eq!(urls(FrameGroup::Flats), vec![flat.clone()]);
    assert_eq!(urls(FrameGroup::Bias), vec![bias]);
    assert_eq!(
        project
            .entries()
            .iter()
            .map(|entry| entry.group)
            .collect::<Vec<_>>(),
        vec![
            FrameGroup::Lights,
            FrameGroup::Darks,
            FrameGroup::Flats,
            FrameGroup::Bias
        ]
    );

    // A re-sorted frame shows up in its new group, not the old one.
    project
        .session
        .move_frames(&paths(&[&flat]), FrameGroup::Darks);
    assert!(project.entries_in(FrameGroup::Flats).is_empty());
    assert_eq!(
        project
            .entries_in(FrameGroup::Darks)
            .iter()
            .map(|entry| entry.url.clone())
            .collect::<Vec<_>>(),
        vec![dark, flat]
    );
    assert!(
        project
            .entries_in(FrameGroup::Darks)
            .iter()
            .all(|entry| entry.group == FrameGroup::Darks)
    );
}

#[test]
fn sorts_frames_without_image_type_by_folder_name() {
    let root = TempDir::new();
    let dark = write_frame(&root.join("Darks"), "d.fits", &FrameSpec::untyped());

    let mut project = FrameProject::new("Folders");
    add_frames(&mut project.session, std::slice::from_ref(&dark));

    assert_eq!(
        project
            .entries_in(FrameGroup::Darks)
            .iter()
            .map(|entry| entry.url.clone())
            .collect::<Vec<_>>(),
        vec![dark]
    );
    assert!(project.entries_in(FrameGroup::Lights).is_empty());
}

#[test]
fn a_folder_is_searched_in_natural_order_and_files_are_sorted_like_the_headers_say() {
    // Swift: `sortsFilesAndFoldersByImageTypeAndIgnoresDuplicates` (the part the container owns; the scan itself is the import's).
    let root = TempDir::new();
    let light10 = write_frame(
        &root.join("night/lights"),
        "light10.fits",
        &FrameSpec::light(),
    );
    let light2 = write_frame(
        &root.join("night/lights"),
        "light2.fits",
        &FrameSpec::untyped(),
    );
    let dark = write_frame(&root.join("night/darks"), "dark1.fits", &FrameSpec::dark());
    std::fs::write(root.join("night/lights/notes.txt"), b"notes").unwrap();
    let misfiled = write_frame(
        &root.join("night/lights"),
        "misfiled.fits",
        &FrameSpec::flat(),
    );

    let mut session = StackingSession::new();
    add_frames(&mut session, &[root.join("night")]);

    assert_eq!(
        urls_of(&session, FrameGroup::Lights),
        vec![light2, light10.clone()]
    );
    assert_eq!(urls_of(&session, FrameGroup::Darks), vec![dark]);
    assert_eq!(urls_of(&session, FrameGroup::Flats), vec![misfiled.clone()]);

    // Adding the same file again changes nothing.
    let before = session.clone();
    add_frames(&mut session, std::slice::from_ref(&light10));
    assert_eq!(session, before);

    // A flat in the lights folder is fixed by hand.
    session.move_frames(&paths(&[&misfiled]), FrameGroup::Lights);
    assert!(
        session[FrameGroup::Lights]
            .iter()
            .any(|frame| frame.url == misfiled)
    );
    assert!(session[FrameGroup::Flats].is_empty());
    session.remove(&paths(&[&light10, &misfiled]));
    assert_eq!(session[FrameGroup::Lights].len(), 1);
    assert_eq!(session.total_count(), 2);
}

#[test]
fn moves_and_removes_missing_frames_like_loaded_ones() {
    let root = TempDir::new();
    let light = write_frame(root.path(), "light.fits", &FrameSpec::light());
    let gone = root.join("gone.fits");
    let also_gone = root.join("also-gone.fits");
    let mut project = FrameProject::new("Mixed");
    project.missing = vec![
        MissingFrame {
            bookmark: Some(b"b".to_vec()),
            ..MissingFrame::new(&gone, FrameGroup::Darks)
        },
        MissingFrame::new(&also_gone, FrameGroup::Lights),
    ];
    add_frames(&mut project.session, std::slice::from_ref(&light));

    project.move_frames(&paths(&[&light, &gone]), FrameGroup::Flats);

    assert_eq!(
        project
            .entries_in(FrameGroup::Flats)
            .iter()
            .map(|entry| entry.url.clone())
            .collect::<Vec<_>>(),
        vec![light.clone()]
    );
    assert!(project.entries_in(FrameGroup::Lights).is_empty());
    // The bookmark travels with the frame, the other missing frame stays where it was.
    let moved = MissingFrame {
        bookmark: Some(b"b".to_vec()),
        ..MissingFrame::new(&gone, FrameGroup::Flats)
    };
    assert_eq!(project.missing_in(FrameGroup::Flats), vec![&moved]);
    assert!(project.missing_in(FrameGroup::Darks).is_empty());
    assert_eq!(
        project.missing_in(FrameGroup::Lights),
        vec![&MissingFrame::new(&also_gone, FrameGroup::Lights)]
    );

    project.remove(&paths(&[&light, &also_gone]));

    assert!(project.entries().is_empty());
    assert_eq!(project.missing, vec![moved]);
    // Removing from the project leaves the file on disk.
    assert!(light.exists());
}

#[test]
fn moving_frames_into_their_own_group_changes_nothing() {
    let root = TempDir::new();
    let first = write_frame(root.path(), "1.fits", &FrameSpec::light());
    let second = write_frame(root.path(), "2.fits", &FrameSpec::light());
    let third = write_frame(root.path(), "3.fits", &FrameSpec::light());
    let gone = root.join("gone.fits");
    let mut project = FrameProject::new("Own group");
    project.missing = vec![MissingFrame {
        loaded_before: Some(1),
        ..MissingFrame::new(&gone, FrameGroup::Lights)
    }];
    add_frames(
        &mut project.session,
        &[first.clone(), second.clone(), third.clone()],
    );
    let before = project.clone();

    project.move_frames(&paths(&[&second, &gone]), FrameGroup::Lights);

    // Each frame is still there exactly once and the order is the one it had.
    assert_eq!(
        urls_of(&project.session, FrameGroup::Lights),
        vec![first, second, third]
    );
    assert_eq!(project.entries().len(), 3);
    assert_eq!(project.missing, before.missing);
    assert_eq!(project, before);
}

#[test]
fn moving_or_removing_unknown_frames_or_nothing_leaves_the_project_alone() {
    let root = TempDir::new();
    let light = write_frame(root.path(), "l.fits", &FrameSpec::light());
    let dark = write_frame(root.path(), "d.fits", &FrameSpec::dark());
    let mut project = FrameProject::new("Unknown");
    project.missing = vec![MissingFrame::new(root.join("gone.fits"), FrameGroup::Flats)];
    add_frames(&mut project.session, &[light, dark]);
    let before = project.clone();
    let stranger = root.join("never-added.fits");

    project.move_frames(&BTreeSet::new(), FrameGroup::Bias);
    project.move_frames(&paths(&[&stranger]), FrameGroup::Bias);
    project.remove(&BTreeSet::new());
    project.remove(&paths(&[&stranger]));

    assert_eq!(project, before);
}

#[test]
fn moves_loaded_and_missing_frames_to_unsorted() {
    let root = TempDir::new();
    let light = write_frame(root.path(), "l.fits", &FrameSpec::light());
    let dark = write_frame(root.path(), "d.fits", &FrameSpec::dark());
    let gone = root.join("gone.fits");
    let mut project = FrameProject::new("Unsorted");
    project.missing = vec![MissingFrame::new(&gone, FrameGroup::Darks)];
    add_frames(&mut project.session, &[light.clone(), dark.clone()]);

    project.move_frames(&paths(&[&light, &gone]), FrameGroup::Unsorted);

    assert_eq!(urls_of(&project.session, FrameGroup::Unsorted), vec![light]);
    assert!(project.entries_in(FrameGroup::Lights).is_empty());
    assert_eq!(urls_of(&project.session, FrameGroup::Darks), vec![dark]);
    assert_eq!(
        project
            .missing_in(FrameGroup::Unsorted)
            .iter()
            .map(|frame| frame.url.clone())
            .collect::<Vec<_>>(),
        vec![gone]
    );
    assert!(project.missing_in(FrameGroup::Darks).is_empty());
    // Unsorted frames are listed but never stacked.
    assert!(!FrameGroup::STACKABLE.contains(&FrameGroup::Unsorted));
}

#[test]
fn moving_a_light_to_another_group_drops_its_tile_and_a_set_of_sessions_does_not_survive_in_the_lights()
 {
    let url = PathBuf::from("/frames/a.fits");
    let mut project = FrameProject::new("Tiles");
    project.tile_overrides.insert(url.clone(), "tile-1".into());
    project.capture_scopes.insert(
        url.clone(),
        CaptureScope::new(["a".to_string(), "b".to_string()].into()),
    );

    project.move_frames(&paths(&[&url]), FrameGroup::Lights);
    assert_eq!(
        project.tile_overrides.get(&url).map(String::as_str),
        Some("tile-1")
    );
    assert!(!project.capture_scopes.contains_key(&url));

    project
        .capture_scopes
        .insert(url.clone(), CaptureScope::session("a"));
    project.move_frames(&paths(&[&url]), FrameGroup::Darks);
    assert!(project.tile_overrides.is_empty());
    assert_eq!(
        project.capture_scopes.get(&url),
        Some(&CaptureScope::session("a"))
    );
}

// MARK: FrameExclusionTests

#[test]
fn an_excluded_frame_stays_in_its_group_but_not_in_the_stacked_session() {
    let root = TempDir::new();
    let first = write_frame(root.path(), "a.fits", &FrameSpec::light().exposure(30.0));
    let second = write_frame(root.path(), "b.fits", &FrameSpec::light().exposure(30.0));
    let mut project = FrameProject::new("M42");
    add_frames(&mut project.session, &[first.clone(), second.clone()]);

    project.set_excluded(&paths(&[&first]), true);
    assert!(project.is_excluded(&first));
    assert!(!project.is_excluded(&second));
    assert_eq!(
        project
            .entries_in(FrameGroup::Lights)
            .iter()
            .map(|entry| entry.url.clone())
            .collect::<Vec<_>>(),
        vec![first.clone(), second.clone()]
    );
    assert_eq!(
        urls_of(&project.stacked_session(), FrameGroup::Lights),
        vec![second.clone()]
    );

    project.set_excluded(&paths(&[&first]), false);
    assert!(!project.is_excluded(&first));
    assert_eq!(
        urls_of(&project.stacked_session(), FrameGroup::Lights),
        vec![first, second]
    );
}

#[test]
fn removing_a_frame_forgets_its_exclusion() {
    let root = TempDir::new();
    let frame = write_frame(root.path(), "a.fits", &FrameSpec::light());
    let mut project = FrameProject::new("M42");
    add_frames(&mut project.session, std::slice::from_ref(&frame));
    project.set_excluded(&paths(&[&frame]), true);
    project.remove(&paths(&[&frame]));
    assert!(project.excluded.is_empty());
}

#[test]
fn moving_a_frame_keeps_its_exclusion() {
    let root = TempDir::new();
    let frame = write_frame(root.path(), "a.fits", &FrameSpec::light());
    let mut project = FrameProject::new("M42");
    add_frames(&mut project.session, std::slice::from_ref(&frame));
    project.set_excluded(&paths(&[&frame]), true);
    project.move_frames(&paths(&[&frame]), FrameGroup::Darks);
    assert!(project.is_excluded(&frame));
    assert!(project.stacked_session()[FrameGroup::Darks].is_empty());
}

#[test]
fn the_stacked_session_carries_the_zone_and_the_nights_of_the_flats() {
    let root = TempDir::new();
    let flat = write_frame(
        root.path(),
        "f.fits",
        &FrameSpec::flat().date_obs("2026-04-20T23:30:00"),
    );
    let undated = write_frame(root.path(), "g.fits", &FrameSpec::flat());
    let mut project = FrameProject::new("Nights");
    project.time_zone = stack_stacking::time::Zone::from_identifier("Europe/Berlin").unwrap();
    add_frames(&mut project.session, &[flat.clone(), undated.clone()]);

    let stacked = project.stacked_session();

    // 23:30 UTC is 01:30 the next morning in Berlin (CEST): still the night that began on the 20th.
    assert_eq!(
        stacked.capture_nights.get(&flat).map(String::as_str),
        Some("2026-04-20")
    );
    assert!(!stacked.capture_nights.contains_key(&undated));
    assert_eq!(stacked.time_zone.identifier(), "Europe/Berlin");
}

#[test]
fn removing_a_frame_forgets_that_it_was_kept_and_the_tile_that_named_it_as_reference() {
    // Swift: removingAFrameForgetsThatItWasKept, and the `lastReference` clearing of `remove(_:)`
    let url = PathBuf::from("/frames/a.fits");
    let mut project = FrameProject::new("Removed");
    project.kept.insert(url.clone());
    assert!(project.is_kept(&url));
    project.set_kept(&paths(&[&url]), false);
    assert!(!project.is_kept(&url));
    project.set_kept(&paths(&[&url]), true);
    project.tiles = vec![
        stack_stacking::MosaicTile {
            last_reference: Some(url.clone()),
            ..stack_stacking::MosaicTile::new("tile-1", 1, stack_core::SkyCoordinate::new(1.0, 2.0))
        },
        stack_stacking::MosaicTile {
            last_reference: Some(PathBuf::from("/frames/b.fits")),
            ..stack_stacking::MosaicTile::new("tile-2", 2, stack_core::SkyCoordinate::new(3.0, 4.0))
        },
    ];

    project.remove(&paths(&[&url]));

    assert!(project.kept.is_empty());
    assert_eq!(project.tiles[0].last_reference, None);
    assert_eq!(
        project.tiles[1].last_reference,
        Some(PathBuf::from("/frames/b.fits"))
    );
}

#[test]
fn the_project_folder_names_its_pieces() {
    // Swift: ProjectWorkspaceFileTests
    let folder = ProjectFolder::new("/tmp/M31");
    assert_eq!(
        folder.workspace_url(),
        PathBuf::from("/tmp/M31/workspace.sidereasession")
    );
    assert_eq!(
        folder.manifest_url(),
        PathBuf::from("/tmp/M31/project.siderea")
    );
}
