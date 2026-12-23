//! Save Project As… (SIDEREA-273): the copy of a project folder. The Swift app writes only the manifest into the new folder; the Rust
//! app copies the manifest, masters, results, logs, export and the windows, and leaves the cache behind.

mod common;

use std::fs;
use std::path::Path;

use common::{FrameSpec, TempDir, add_frames, paths, urls_of, write_frame};
use stack_stacking::time::Zone;
use stack_stacking::{
    FrameGroup, FrameProject, FrameProjectFileError, MasterChoice, MasterKind, MasterSlot,
    NoBookmarks, ProjectFolder,
};

fn put(path: &Path, content: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn copy(from: &ProjectFolder, to: &ProjectFolder, name: &str) -> Result<(), FrameProjectFileError> {
    from.copy_project(to, name, &NoBookmarks, &Zone::utc())
}

/// A project named "M31" in `root/M31` with a light, a decision about a master and something in every folder.
fn project_with_files(root: &TempDir) -> (ProjectFolder, std::path::PathBuf) {
    let light = write_frame(root.path(), "light.fits", &FrameSpec::light());
    let folder = ProjectFolder::new(root.join("M31"));
    let mut project = FrameProject::create(&folder, "M31", &NoBookmarks).unwrap();
    add_frames(&mut project.session, std::slice::from_ref(&light));
    project.excluded = paths(&[&light]);
    project.master_choices.insert(
        MasterSlot::new(MasterKind::Dark, Some("60"), None),
        MasterChoice::Accepted("dark-60".into()),
    );
    project.write(&folder, &NoBookmarks).unwrap();
    put(&folder.masters_url().join("dark-60.fits"), "master");
    put(&folder.results_url().join("stack/M31.fits"), "result");
    put(&folder.logs_url().join("stack-1.log"), "log");
    put(&folder.export_url().join("M31.tiff"), "export");
    put(
        &folder
            .workspace_url()
            .join("windows/window-1.sidereaedit/edit.json"),
        "{}",
    );
    put(&folder.cache_url().join("align/step.fits"), "cache");
    (folder, light)
}

#[test]
fn the_copy_holds_the_manifest_masters_results_logs_export_and_windows_but_not_the_cache() {
    let root = TempDir::new();
    let (folder, _) = project_with_files(&root);
    let target = ProjectFolder::new(root.join("copy"));

    copy(&folder, &target, "copy").unwrap();

    assert!(target.has_manifest());
    assert_eq!(read(&target.masters_url().join("dark-60.fits")), "master");
    assert_eq!(read(&target.results_url().join("stack/M31.fits")), "result");
    assert_eq!(read(&target.logs_url().join("stack-1.log")), "log");
    assert_eq!(read(&target.export_url().join("M31.tiff")), "export");
    assert_eq!(
        read(
            &target
                .workspace_url()
                .join("windows/window-1.sidereaedit/edit.json")
        ),
        "{}"
    );
    // The cache is rebuilt by a stack and the biggest part: it stays behind, as an empty folder like in every project.
    assert!(target.cache_url().is_dir());
    assert!(!target.cache_url().join("align").exists());
}

#[test]
fn the_copy_takes_the_name_of_its_folder_and_keeps_what_was_decided_about_the_frames() {
    let root = TempDir::new();
    let (folder, light) = project_with_files(&root);
    let target = ProjectFolder::new(root.join("M31 second night"));

    copy(&folder, &target, "M31 second night").unwrap();

    let copied = FrameProject::open(&target, &NoBookmarks, &Zone::utc()).unwrap();
    assert_eq!(copied.name, "M31 second night");
    assert_eq!(
        urls_of(&copied.session, FrameGroup::Lights),
        vec![light.clone()]
    );
    assert_eq!(copied.excluded, paths(&[&light]));
    assert_eq!(
        copied
            .master_choices
            .get(&MasterSlot::new(MasterKind::Dark, Some("60"), None)),
        Some(&MasterChoice::Accepted("dark-60".into()))
    );
}

#[test]
fn the_project_that_was_copied_stays_as_it_was() {
    let root = TempDir::new();
    let (folder, _) = project_with_files(&root);
    let manifest = fs::read(folder.manifest_url()).unwrap();

    copy(&folder, &ProjectFolder::new(root.join("copy")), "copy").unwrap();

    assert_eq!(fs::read(folder.manifest_url()).unwrap(), manifest);
    assert_eq!(read(&folder.results_url().join("stack/M31.fits")), "result");
    assert_eq!(read(&folder.cache_url().join("align/step.fits")), "cache");
    assert_eq!(
        FrameProject::open(&folder, &NoBookmarks, &Zone::utc())
            .unwrap()
            .name,
        "M31"
    );
}

#[test]
fn an_empty_folder_the_person_made_is_used_and_a_new_one_is_created_with_its_parents() {
    let root = TempDir::new();
    let (folder, _) = project_with_files(&root);
    let empty = root.join("empty");
    fs::create_dir_all(&empty).unwrap();
    copy(&folder, &ProjectFolder::new(&empty), "empty").unwrap();
    assert!(ProjectFolder::new(&empty).has_manifest());

    let deep = ProjectFolder::new(root.join("a/b/deep"));
    copy(&folder, &deep, "deep").unwrap();
    assert!(deep.has_manifest());
}

#[test]
fn a_folder_that_holds_something_is_refused_and_left_alone() {
    let root = TempDir::new();
    let (folder, _) = project_with_files(&root);
    let taken = root.join("taken");
    put(&taken.join("notes.txt"), "mine");

    let error = copy(&folder, &ProjectFolder::new(&taken), "taken").unwrap_err();

    assert!(error.to_string().contains("not empty"), "{error}");
    assert_eq!(read(&taken.join("notes.txt")), "mine");
    assert!(!ProjectFolder::new(&taken).has_manifest());
    assert!(!taken.join("results").exists());
}

#[test]
fn another_project_is_never_overwritten() {
    let root = TempDir::new();
    let (folder, _) = project_with_files(&root);
    let other = ProjectFolder::new(root.join("other"));
    FrameProject::create(&other, "Other", &NoBookmarks).unwrap();
    let manifest = fs::read(other.manifest_url()).unwrap();

    assert!(copy(&folder, &other, "other").is_err());

    assert_eq!(fs::read(other.manifest_url()).unwrap(), manifest);
}

#[test]
fn a_project_is_not_copied_into_itself_or_a_folder_inside_it() {
    let root = TempDir::new();
    let (folder, _) = project_with_files(&root);

    for inside in [folder.url.clone(), folder.url.join("results/again")] {
        let error = copy(&folder, &ProjectFolder::new(&inside), "again").unwrap_err();
        assert!(error.to_string().contains("into itself"), "{error}");
    }
    // Nothing was made below the project, and the results are not copied into themselves.
    assert!(!folder.results_url().join("again").exists());
    assert!(!folder.results_url().join("stack/stack").exists());
}

#[test]
fn a_folder_that_is_no_project_fails_before_anything_is_made() {
    let root = TempDir::new();
    let not_a_project = ProjectFolder::new(root.join("plain"));
    fs::create_dir_all(&not_a_project.url).unwrap();
    let target = ProjectFolder::new(root.join("copy"));

    let error = copy(&not_a_project, &target, "copy").unwrap_err();

    assert_eq!(error, FrameProjectFileError::NotAProjectFolder);
    assert!(!target.url.exists());
}

#[cfg(unix)]
#[test]
fn a_copy_that_fails_leaves_no_folder_behind_and_no_manifest() {
    use std::os::unix::fs::PermissionsExt;

    let root = TempDir::new();
    let (folder, _) = project_with_files(&root);
    let unreadable = folder.results_url().join("locked.fits");
    put(&unreadable, "locked");
    fs::set_permissions(&unreadable, fs::Permissions::from_mode(0o000)).unwrap();
    // A user that can read it anyway (root) cannot show the failure.
    if fs::read(&unreadable).is_ok() {
        return;
    }
    let target = ProjectFolder::new(root.join("copy"));
    let empty = root.join("empty");
    fs::create_dir_all(&empty).unwrap();

    assert!(copy(&folder, &target, "copy").is_err());
    assert!(copy(&folder, &ProjectFolder::new(&empty), "empty").is_err());

    fs::set_permissions(&unreadable, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(!target.url.exists());
    // The empty folder the person chose stays, empty.
    assert!(empty.is_dir());
    assert_eq!(fs::read_dir(&empty).unwrap().count(), 0);
}

#[cfg(unix)]
#[test]
fn symbolic_links_in_the_project_are_not_followed() {
    let root = TempDir::new();
    let (folder, _) = project_with_files(&root);
    let outside = root.join("outside.fits");
    put(&outside, "outside");
    std::os::unix::fs::symlink(&outside, folder.results_url().join("link.fits")).unwrap();
    let target = ProjectFolder::new(root.join("copy"));

    copy(&folder, &target, "copy").unwrap();

    assert!(!target.results_url().join("link.fits").exists());
    assert!(target.results_url().join("stack/M31.fits").is_file());
}
