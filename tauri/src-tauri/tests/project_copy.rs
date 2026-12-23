//! Save Project As… in the app state (SIDEREA-273): the open project is copied into a new folder, the copy becomes the open project and
//! heads the list of recent projects, the original keeps its entry. Runs on temp folders only.

use std::fs;
use std::path::{Path, PathBuf};

use stack_app_lib::app_state::AppState;
use stack_stacking::time::Zone;
use stack_stacking::{FrameProject, NoBookmarks, ProjectFolder};

fn folder(name: &str) -> PathBuf {
    let path = std::env::temp_dir()
        .join(format!("siderea-project-copy-{}", std::process::id()))
        .join(name);
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn put(path: &Path, content: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

#[test]
fn the_copy_becomes_the_open_project_and_heads_the_recent_projects() {
    let config = folder("config");
    let state = AppState::new(&config, &[]);
    let root = folder("projects");
    let original = root.join("M31");
    let opened = state.new_project(&original, "M31").unwrap();
    put(&original.join("results/stack.fits"), "result");
    put(&original.join("masters/dark.fits"), "master");
    put(&original.join("logs/stack.log"), "log");
    put(&original.join("cache/step.fits"), "cache");

    let copy = root.join("M31 night two");
    let info = state.save_project_as(&copy).unwrap();

    assert_eq!(info.name, "M31 night two");
    assert_eq!(Path::new(&info.path), copy);
    assert_eq!(state.project().unwrap(), info);
    assert_eq!(state.project_folder().unwrap(), copy);
    assert_eq!(
        FrameProject::open(&ProjectFolder::new(&copy), &NoBookmarks, &Zone::utc())
            .unwrap()
            .name,
        "M31 night two"
    );
    assert_eq!(
        fs::read_to_string(copy.join("results/stack.fits")).unwrap(),
        "result"
    );
    assert!(copy.join("masters/dark.fits").is_file());
    assert!(copy.join("logs/stack.log").is_file());
    assert!(!copy.join("cache/step.fits").exists());

    // The copy is the newest entry; the original keeps its own, under its own name.
    let recents = state.recent_projects();
    assert_eq!(recents.len(), 2);
    assert_eq!(Path::new(&recents[0].path), copy);
    assert_eq!(recents[0].name, "M31 night two");
    assert!(recents[0].available);
    assert_eq!(Path::new(&recents[1].path), original);
    assert_eq!(recents[1].name, opened.name);
    // The list survives a restart.
    assert_eq!(AppState::new(&config, &[]).recent_projects().len(), 2);
}

#[test]
fn a_failed_copy_keeps_the_project_open_and_the_list_as_it_was() {
    let state = AppState::new(&folder("config-failed"), &[]);
    let root = folder("projects-failed");
    let original = root.join("M31");
    let opened = state.new_project(&original, "M31").unwrap();
    let taken = root.join("taken");
    put(&taken.join("notes.txt"), "mine");

    assert!(state.save_project_as(&taken).is_err());
    assert!(state.save_project_as(&original.join("inside")).is_err());

    assert_eq!(state.project().unwrap(), opened);
    assert_eq!(state.recent_projects().len(), 1);
    assert!(!ProjectFolder::new(&taken).has_manifest());
}

#[test]
fn without_an_open_project_there_is_nothing_to_copy() {
    let state = AppState::new(&folder("config-none"), &[]);
    let root = folder("projects-none");

    assert!(state.save_project_as(&root.join("copy")).is_err());
    assert!(!root.join("copy").exists());
}
