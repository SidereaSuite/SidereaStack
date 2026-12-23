//! Swift: `FrameImportTests`. What the app does for a drop: read off to the side, then merge into the project.

mod common;

use std::cell::Cell;
use std::collections::BTreeSet;
use std::path::PathBuf;

use common::{FrameSpec, TempDir, write_frame};
use stack_core::FrameType;
use stack_io::ImageFormatRegistry;
use stack_stacking::time::Zone;
use stack_stacking::{
    FrameGroup, FrameImport, FrameProject, MissingFrame, NoBookmarks, ProjectFolder,
    StackingSession, UnrecognizedFrames,
};

fn formats() -> ImageFormatRegistry {
    ImageFormatRegistry::portable()
}

fn write(name: &str, directory: &std::path::Path, frame_type: Option<FrameType>) -> PathBuf {
    write_frame(directory, name, &FrameSpec::new(frame_type).exposure(30.0))
}

fn import_frames(urls: &[PathBuf], project: &mut FrameProject) -> FrameImport {
    let result = StackingSession::scan(
        urls,
        &project.known_urls(),
        UnrecognizedFrames::Unsorted,
        &formats(),
    );
    project.merge(&result);
    result
}

fn file_names(project: &FrameProject, group: FrameGroup) -> Vec<String> {
    project
        .entries_in(group)
        .iter()
        .map(|entry| {
            entry
                .url
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

fn file_name(path: &std::path::Path) -> String {
    path.file_name().unwrap().to_string_lossy().into_owned()
}

#[test]
fn sorts_by_image_type_then_folder_name_and_keeps_the_rest_visible_as_unsorted() {
    let root = TempDir::new();
    write("typed.fits", &root.join("mixed"), Some(FrameType::Dark));
    write("l.fits", &root.join("mixed/Lights"), None);
    write("f.fits", &root.join("Flats"), None);
    write("b.fits", &root.join("bias"), None);
    write("who.fits", &root.join("M31"), None); // nothing says what it is
    write("df.fits", &root.join("Dark Flats"), None); // unsupported, as in the stacking window
    std::fs::write(root.join("M31/notes.txt"), "notes").unwrap();

    let mut project = FrameProject::new("Test");
    let result = import_frames(&[root.path().to_path_buf()], &mut project);

    assert_eq!(file_names(&project, FrameGroup::Darks), ["typed.fits"]);
    assert_eq!(file_names(&project, FrameGroup::Lights), ["l.fits"]);
    assert_eq!(file_names(&project, FrameGroup::Flats), ["f.fits"]);
    assert_eq!(file_names(&project, FrameGroup::Bias), ["b.fits"]);
    assert_eq!(file_names(&project, FrameGroup::Unsorted), ["who.fits"]);
    assert_eq!(
        result
            .rejected
            .iter()
            .map(|(url, _)| file_name(url))
            .collect::<Vec<_>>(),
        ["df.fits"]
    );
    assert_eq!(result.added.len(), 5);
    assert!(!result.was_cancelled);
}

#[test]
fn the_stacking_window_still_takes_unrecognized_frames_as_lights() {
    let root = TempDir::new();
    let url = write("who.fits", &root.join("M31"), None);

    let mut session = StackingSession::new();
    session.add(std::slice::from_ref(&url), &formats());

    assert_eq!(common::urls_of(&session, FrameGroup::Lights), [url]);
    assert!(session[FrameGroup::Unsorted].is_empty());
}

#[test]
fn does_not_add_a_file_twice() {
    let root = TempDir::new();
    let light = write("l.fits", &root.join("Lights"), None);

    let mut project = FrameProject::new("Test");
    // Named twice in one drop: once directly, once through its folder and once through a path with a detour.
    let detour = root.join("Lights/../Lights/l.fits");
    let first = import_frames(&[light, root.path().to_path_buf(), detour], &mut project);
    assert_eq!(project.entries().len(), 1);
    assert_eq!(first.added.len(), 1);
    assert_eq!(first.duplicates, 2);

    // Dropped again later.
    let again = import_frames(&[root.path().to_path_buf()], &mut project);
    assert_eq!(project.entries().len(), 1);
    assert!(again.added.is_empty());
    assert_eq!(again.duplicates, 1);
}

#[cfg(unix)]
#[test]
fn does_not_add_a_file_reached_through_symbolic_links_twice() {
    use std::os::unix::fs::symlink;
    let root = TempDir::new();
    let light = write("l.fits", &root.join("Lights"), None);
    let file_link = root.join("link.fits");
    symlink(&light, &file_link).unwrap();
    let folder_link = root.join("LightsLink");
    symlink(root.join("Lights"), &folder_link).unwrap();

    let mut project = FrameProject::new("Test");
    // The file, a link to it and the same file under a linked folder, all in one drop.
    let via_folder_link = folder_link.join("l.fits");
    let first = import_frames(
        &[light, file_link.clone(), via_folder_link.clone()],
        &mut project,
    );
    assert_eq!(project.entries().len(), 1);
    assert_eq!(first.added.len(), 1);
    assert_eq!(first.duplicates, 2);

    // Dropped again later through the links only.
    let again = import_frames(&[file_link, via_folder_link], &mut project);
    assert_eq!(project.entries().len(), 1);
    assert!(again.added.is_empty());
    assert_eq!(again.duplicates, 2);
}

#[cfg(unix)]
#[test]
fn a_dropped_folder_takes_frames_behind_linked_files_and_folders_once() {
    use std::os::unix::fs::symlink;
    let root = TempDir::new();
    let drop = root.join("Drop");
    let real = write("real.fits", &drop, Some(FrameType::Light));
    let elsewhere = write("a.fits", &root.join("Elsewhere"), Some(FrameType::Light));
    write("b.fits", &root.join("Other"), Some(FrameType::Light));
    write("c.fits", &root.join("Other"), Some(FrameType::Light));
    symlink(&elsewhere, drop.join("a.fits")).unwrap();
    symlink(root.join("Other"), drop.join("Other")).unwrap();
    // A second name for a frame already in the folder, and a link back to the folder itself.
    symlink(&real, drop.join("again.fits")).unwrap();
    symlink(&drop, drop.join("Loop")).unwrap();

    let mut project = FrameProject::new("Test");
    let result = import_frames(&[drop], &mut project);

    assert!(result.rejected.is_empty());
    // Which of real.fits and again.fits is kept depends on the name order; both are the same file.
    let names: BTreeSet<String> = project
        .entries()
        .iter()
        .map(|entry| file_name(&std::fs::canonicalize(&entry.url).unwrap()))
        .collect();
    assert_eq!(
        names,
        ["real.fits", "a.fits", "b.fits", "c.fits"]
            .map(String::from)
            .into_iter()
            .collect()
    );
    assert_eq!(project.entries().len(), 4);
    assert_eq!(result.duplicates, 1);
}

#[cfg(unix)]
#[test]
fn a_dropped_link_to_a_folder_is_read_as_the_folder() {
    use std::os::unix::fs::symlink;
    let root = TempDir::new();
    write("b.fits", &root.join("Other"), Some(FrameType::Light));
    let link = root.join("OtherLink");
    symlink(root.join("Other"), &link).unwrap();

    let mut project = FrameProject::new("Test");
    let result = import_frames(&[link], &mut project);

    assert!(result.rejected.is_empty());
    assert_eq!(
        project
            .entries()
            .iter()
            .map(|entry| file_name(&entry.url))
            .collect::<Vec<_>>(),
        ["b.fits"]
    );
}

#[cfg(unix)]
#[test]
fn a_folder_scan_skips_hidden_files_hidden_folders_and_dangling_links() {
    use std::os::unix::fs::symlink;
    let root = TempDir::new();
    let drop = root.join("Drop");
    write("light.fits", &drop, Some(FrameType::Light));
    // An AppleDouble file as external drives leave them, a hidden folder and a link whose target is gone.
    std::fs::write(drop.join("._light.fits"), "not a frame").unwrap();
    write("y.fits", &drop.join(".hidden"), Some(FrameType::Light));
    symlink(root.join("gone.fits"), drop.join("broken.fits")).unwrap();

    let mut project = FrameProject::new("Test");
    let result = import_frames(&[drop], &mut project);

    assert_eq!(
        project
            .entries()
            .iter()
            .map(|entry| file_name(&entry.url))
            .collect::<Vec<_>>(),
        ["light.fits"]
    );
    assert!(result.rejected.is_empty());
    assert_eq!(result.duplicates, 0);
}

#[test]
fn a_missing_frame_that_is_back_is_loaded_and_no_longer_missing() {
    let root = TempDir::new();
    let light = root.join("Lights/l.fits");
    let mut project = FrameProject::new("Test");
    project.missing = vec![MissingFrame::new(&light, FrameGroup::Lights)];
    write("l.fits", &root.join("Lights"), None);

    import_frames(&[root.path().to_path_buf()], &mut project);

    assert_eq!(file_names(&project, FrameGroup::Lights), ["l.fits"]);
    assert!(project.missing.is_empty());
}

#[test]
fn a_missing_frame_that_is_back_keeps_the_group_the_project_gave_it() {
    let root = TempDir::new();
    // The user had moved the frame to the darks although its header says light.
    let frame = root.join("Lights/l.fits");
    let mut project = FrameProject::new("Test");
    project.missing = vec![MissingFrame::new(&frame, FrameGroup::Darks)];
    write("l.fits", &root.join("Lights"), Some(FrameType::Light));

    import_frames(std::slice::from_ref(&frame), &mut project);

    let darks: Vec<PathBuf> = project
        .entries_in(FrameGroup::Darks)
        .iter()
        .map(|e| e.url.clone())
        .collect();
    assert_eq!(darks, [frame]);
    assert!(project.entries_in(FrameGroup::Lights).is_empty());
    assert!(project.missing.is_empty());
}

#[cfg(unix)]
#[test]
fn a_missing_frame_that_is_imported_again_through_a_symbolic_link_is_no_longer_missing() {
    use std::os::unix::fs::symlink;
    let root = TempDir::new();
    // The project remembers the frame under its real path; the user drops a link to it.
    let light = root.join("Lights/l.fits");
    let mut project = FrameProject::new("Test");
    project.missing = vec![MissingFrame::new(&light, FrameGroup::Lights)];
    write("l.fits", &root.join("Lights"), Some(FrameType::Light));
    let file_link = root.join("link.fits");
    symlink(&light, &file_link).unwrap();

    import_frames(&[file_link], &mut project);

    // One entry, found under the path it was dropped as; saving must not write the same file twice.
    assert_eq!(project.entries_in(FrameGroup::Lights).len(), 1);
    assert!(project.missing.is_empty());
}

#[cfg(unix)]
#[test]
fn merge_ignores_a_frame_that_is_the_same_file_as_one_in_the_session() {
    use std::os::unix::fs::symlink;
    let root = TempDir::new();
    let light = write("l.fits", &root.join("Lights"), Some(FrameType::Light));
    let file_link = root.join("link.fits");
    symlink(&light, &file_link).unwrap();

    // A caller that scans with nothing known and merges afterwards: the link must not become a second frame.
    let mut session = StackingSession::new();
    let known = BTreeSet::new();
    session.merge(&StackingSession::scan(
        &[light],
        &known,
        UnrecognizedFrames::AsLight,
        &formats(),
    ));
    session.merge(&StackingSession::scan(
        &[file_link],
        &known,
        UnrecognizedFrames::AsLight,
        &formats(),
    ));

    assert_eq!(session[FrameGroup::Lights].len(), 1);
}

#[test]
fn reports_progress_for_every_file() {
    let root = TempDir::new();
    for index in 1..=3 {
        write(
            &format!("l{index}.fits"),
            root.path(),
            Some(FrameType::Light),
        );
    }
    std::fs::write(root.join("broken.fits"), "junk").unwrap();

    let mut steps: Vec<[usize; 2]> = Vec::new();
    let result = StackingSession::scan_with(
        &[root.path().to_path_buf()],
        &BTreeSet::new(),
        UnrecognizedFrames::Unsorted,
        &formats(),
        &|| false,
        &mut |done, total| steps.push([done, total]),
    );

    // Every file counts, readable or not; the total is known from the first call on.
    assert_eq!(
        steps.iter().map(|step| step[0]).collect::<Vec<_>>(),
        [0, 1, 2, 3, 4]
    );
    assert!(steps.iter().all(|step| step[1] == 4));
    assert_eq!(result.added.len(), 3);
    assert_eq!(result.rejected.len(), 1);
}

#[test]
fn stops_when_cancelled_and_keeps_what_was_read() {
    let root = TempDir::new();
    for index in 1..=5 {
        write(
            &format!("l{index}.fits"),
            root.path(),
            Some(FrameType::Light),
        );
    }

    let cancelled = Cell::new(false);
    let result = StackingSession::scan_with(
        &[root.path().to_path_buf()],
        &BTreeSet::new(),
        UnrecognizedFrames::Unsorted,
        &formats(),
        &|| cancelled.get(),
        &mut |done, _| {
            if done == 2 {
                cancelled.set(true);
            }
        },
    );

    assert!(result.was_cancelled);
    assert_eq!(
        result
            .added
            .iter()
            .map(|(frame, _)| file_name(&frame.url))
            .collect::<Vec<_>>(),
        ["l1.fits", "l2.fits"]
    );
}

#[test]
fn a_scan_cancelled_before_the_listing_ends_is_reported_as_cancelled() {
    let root = TempDir::new();
    for index in 1..=3 {
        write(
            &format!("l{index}.fits"),
            root.path(),
            Some(FrameType::Light),
        );
    }

    let result = StackingSession::scan_with(
        &[root.path().to_path_buf()],
        &BTreeSet::new(),
        UnrecognizedFrames::Unsorted,
        &formats(),
        &|| true,
        &mut |_, _| {},
    );

    assert!(result.was_cancelled);
    assert!(result.added.is_empty());
}

#[test]
fn files_named_directly_that_cannot_be_stacked_are_rejected_with_their_reason() {
    let root = TempDir::new();
    let notes = root.join("notes.txt");
    let picture = root.join("picture.tif");
    let broken = root.join("broken.xisf");
    std::fs::write(&notes, "notes").unwrap();
    std::fs::write(&picture, "tiff").unwrap();
    std::fs::write(&broken, "xisf").unwrap();

    let result = StackingSession::scan(
        &[notes, picture, broken],
        &BTreeSet::new(),
        UnrecognizedFrames::Unsorted,
        &formats(),
    );

    assert!(result.added.is_empty());
    let reasons: std::collections::BTreeMap<String, String> = result
        .rejected
        .iter()
        .map(|(url, reason)| (file_name(url), reason.clone()))
        .collect();
    assert_eq!(reasons["notes.txt"], "Not a FITS or camera RAW file");
    assert_eq!(reasons["picture.tif"], "Not a FITS or camera RAW file");
    // The XISF reader of the registry takes it as a frame, so it is read, and the unreadable file is rejected with the reader's reason.
    assert!(!reasons["broken.xisf"].is_empty());
    assert_ne!(reasons["broken.xisf"], "Not a FITS or camera RAW file");
}

#[test]
fn scanning_nothing_finds_nothing() {
    let result = StackingSession::scan(
        &[],
        &BTreeSet::new(),
        UnrecognizedFrames::Unsorted,
        &formats(),
    );

    assert!(result.added.is_empty() && result.rejected.is_empty());
    assert_eq!(result.duplicates, 0);
    assert!(!result.was_cancelled);
}

#[test]
fn unsorted_frames_can_be_moved_and_survive_the_project_file() {
    let root = TempDir::new();
    let who = write("who.fits", &root.join("M31"), None);
    let other = write("other.fits", &root.join("M31"), None);

    let mut project = FrameProject::new("Test");
    import_frames(&[who.clone(), other.clone()], &mut project);
    project
        .session
        .move_frames(&common::paths(&[&other]), FrameGroup::Darks);

    let folder = ProjectFolder::new(root.join("Test"));
    project.write(&folder, &NoBookmarks).unwrap();
    let loaded = FrameProject::open(&folder, &NoBookmarks, &Zone::utc()).unwrap();

    let urls = |group| -> Vec<PathBuf> {
        loaded
            .entries_in(group)
            .iter()
            .map(|e| e.url.clone())
            .collect()
    };
    assert_eq!(urls(FrameGroup::Unsorted), [who]);
    assert_eq!(urls(FrameGroup::Darks), [other]);
    let json = common::read_json(&folder.manifest_url());
    let groups: Vec<String> = json["frames"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|frame| frame["group"].as_str().map(str::to_string))
        .collect();
    assert_eq!(groups, ["darks", "unsorted"]);
}

#[test]
fn a_project_file_from_before_the_unsorted_group_still_loads() {
    let root = TempDir::new();
    let light = write("l.fits", root.path(), Some(FrameType::Light));
    // The path goes through the JSON encoder: a Windows path holds backslashes, which a manifest escapes.
    let json = format!(
        r#"{{"version":1,"name":"Old","frames":[{{"path":{},"group":"lights"}}]}}"#,
        serde_json::to_string(&light.to_string_lossy()).unwrap()
    );

    let loaded = FrameProject::decode(json.as_bytes(), &NoBookmarks, &Zone::utc()).unwrap();

    let lights: Vec<PathBuf> = loaded
        .entries_in(FrameGroup::Lights)
        .iter()
        .map(|e| e.url.clone())
        .collect();
    assert_eq!(lights, [light]);
    assert!(loaded.entries_in(FrameGroup::Unsorted).is_empty());
}

// The Swift test `stackingIgnoresUnsortedFramesAndTheChecksMentionThem` belongs to the fit checks (`project.session.warnings`) and
// is ported with them (tests of the checks agent).

#[test]
fn a_scan_is_pure_and_returns_the_headers_it_read() {
    let root = TempDir::new();
    write_frame(
        &root.join("Lights"),
        "a.fits",
        &FrameSpec::light().exposure(60.0).filter("Ha"),
    );
    let result = StackingSession::scan(
        &[root.path().to_path_buf()],
        &BTreeSet::new(),
        UnrecognizedFrames::AsLight,
        &formats(),
    );
    let (frame, group) = &result.added[0];
    assert_eq!(*group, FrameGroup::Lights);
    assert_eq!(frame.info.metadata.filter.as_deref(), Some("Ha"));
    assert_eq!(frame.info.metadata.exposure_time, Some(60.0));
}
