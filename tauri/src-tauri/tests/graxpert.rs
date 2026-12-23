//! Finding and starting GraXpert (SIDEREA-250). The file system is a list of paths made up in the test, the program is never started:
//! `Launcher` is a recorder.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};

use stack_app_lib::graxpert::{
    Environment, FileProbe, LaunchPlan, Launcher, Located, Os, exchange_folder, launch_plan, locate,
};

/// A file system that is a set of paths; a folder lists the names of the paths directly below it.
struct Fake(BTreeSet<PathBuf>);

impl Fake {
    fn of(paths: &[&str]) -> Fake {
        Fake(paths.iter().map(PathBuf::from).collect())
    }
}

impl FileProbe for Fake {
    fn exists(&self, path: &Path) -> bool {
        self.0.contains(path) || self.0.iter().any(|known| known.starts_with(path))
    }

    fn names_in(&self, folder: &Path) -> Vec<String> {
        self.0
            .iter()
            .filter(|path| path.parent() == Some(folder))
            .filter_map(|path| {
                path.file_name()
                    .map(|name| name.to_string_lossy().into_owned())
            })
            .collect()
    }
}

fn environment() -> Environment {
    Environment {
        home: PathBuf::from("/Users/anna"),
        program_folders: vec![
            PathBuf::from("C:/Users/anna/AppData/Local/Programs"),
            PathBuf::from("C:/Program Files"),
        ],
        path_folders: vec![PathBuf::from("/usr/bin"), PathBuf::from("/home/anna/bin")],
    }
}

#[test]
fn on_the_mac_the_bundle_in_applications_comes_before_the_one_in_the_users_folder() {
    let files = Fake::of(&[
        "/Users/anna/Applications/GraXpert.app",
        "/Applications/GraXpert-3.0.app",
        "/Applications/Safari.app",
    ]);
    assert_eq!(
        locate(Os::Mac, None, &environment(), &files),
        Some(Located(PathBuf::from("/Applications/GraXpert-3.0.app")))
    );
    let only_user = Fake::of(&["/Users/anna/Applications/GraXpert.app"]);
    assert_eq!(
        locate(Os::Mac, None, &environment(), &only_user),
        Some(Located(PathBuf::from(
            "/Users/anna/Applications/GraXpert.app"
        )))
    );
    assert_eq!(
        locate(
            Os::Mac,
            None,
            &environment(),
            &Fake::of(&["/Applications/Safari.app"])
        ),
        None
    );
}

#[test]
fn a_path_from_the_settings_wins_when_it_exists_and_is_ignored_when_it_does_not() {
    let files = Fake::of(&["/Applications/GraXpert.app", "/opt/tools/GraXpert.app"]);
    assert_eq!(
        locate(
            Os::Mac,
            Some("/opt/tools/GraXpert.app"),
            &environment(),
            &files
        ),
        Some(Located(PathBuf::from("/opt/tools/GraXpert.app")))
    );
    assert_eq!(
        locate(Os::Mac, Some("/gone/GraXpert.app"), &environment(), &files),
        Some(Located(PathBuf::from("/Applications/GraXpert.app")))
    );
    assert_eq!(
        locate(Os::Mac, Some("  "), &environment(), &files),
        Some(Located(PathBuf::from("/Applications/GraXpert.app")))
    );
}

#[test]
fn on_windows_the_programs_folders_are_searched_in_order() {
    let files = Fake::of(&[
        "C:/Program Files/GraXpert/GraXpert.exe",
        "C:/Users/anna/AppData/Local/Programs/GraXpert/GraXpert.exe",
    ]);
    assert_eq!(
        locate(Os::Windows, None, &environment(), &files),
        Some(Located(PathBuf::from(
            "C:/Users/anna/AppData/Local/Programs/GraXpert/GraXpert.exe"
        )))
    );
    let system_only = Fake::of(&["C:/Program Files/GraXpert/GraXpert.exe"]);
    assert_eq!(
        locate(Os::Windows, None, &environment(), &system_only),
        Some(Located(PathBuf::from(
            "C:/Program Files/GraXpert/GraXpert.exe"
        )))
    );
    assert_eq!(
        locate(Os::Windows, None, &environment(), &Fake::of(&[])),
        None
    );
}

#[test]
fn on_linux_the_path_comes_first_then_the_usual_places_then_an_appimage() {
    let on_path = Fake::of(&["/home/anna/bin/graxpert", "/Users/anna/.local/bin/graxpert"]);
    assert_eq!(
        locate(Os::Linux, None, &environment(), &on_path),
        Some(Located(PathBuf::from("/home/anna/bin/graxpert")))
    );
    let local = Fake::of(&["/Users/anna/.local/bin/graxpert"]);
    assert_eq!(
        locate(Os::Linux, None, &environment(), &local),
        Some(Located(PathBuf::from("/Users/anna/.local/bin/graxpert")))
    );
    let image = Fake::of(&["/Users/anna/Downloads/GraXpert-3.1.0-x86_64.AppImage"]);
    assert_eq!(
        locate(Os::Linux, None, &environment(), &image),
        Some(Located(PathBuf::from(
            "/Users/anna/Downloads/GraXpert-3.1.0-x86_64.AppImage"
        )))
    );
    assert_eq!(
        locate(Os::Linux, None, &environment(), &Fake::of(&[])),
        None
    );
}

#[test]
fn the_program_is_started_with_an_argument_list_and_the_image_is_one_argument() {
    let tricky = Path::new("/tmp/M31; rm -rf ~ $(whoami) 'x'.fits");
    let mac = launch_plan(
        Os::Mac,
        &Located(PathBuf::from("/Applications/GraXpert.app")),
        tricky,
    );
    assert_eq!(mac.program, PathBuf::from("/usr/bin/open"));
    assert_eq!(
        mac.args,
        [
            "-n",
            "-a",
            "/Applications/GraXpert.app",
            "--args",
            "/tmp/M31; rm -rf ~ $(whoami) 'x'.fits"
        ]
    );
    let windows = launch_plan(
        Os::Windows,
        &Located(PathBuf::from("C:/G/GraXpert.exe")),
        tricky,
    );
    assert_eq!(windows.program, PathBuf::from("C:/G/GraXpert.exe"));
    assert_eq!(windows.args, ["/tmp/M31; rm -rf ~ $(whoami) 'x'.fits"]);
    assert_eq!(
        launch_plan(
            Os::Linux,
            &Located(PathBuf::from("/usr/bin/graxpert")),
            tricky
        )
        .args
        .len(),
        1
    );
}

struct Recorder(RefCell<Vec<LaunchPlan>>);

impl Launcher for Recorder {
    fn launch(&self, plan: &LaunchPlan) -> io::Result<()> {
        self.0.borrow_mut().push(plan.clone());
        Ok(())
    }
}

#[test]
fn a_launcher_receives_the_plan_and_nothing_is_started() {
    let recorder = Recorder(RefCell::new(Vec::new()));
    let plan = launch_plan(
        Os::Linux,
        &Located(PathBuf::from("/usr/bin/graxpert")),
        Path::new("/tmp/a.fits"),
    );
    recorder.launch(&plan).unwrap();
    assert_eq!(recorder.0.borrow().as_slice(), [plan]);
}

#[test]
fn the_exchange_folder_is_the_chosen_one_then_the_projects_cache_then_the_temp_folder() {
    let temp = Path::new("/tmp");
    assert_eq!(
        exchange_folder(Some("/data/x"), Some(Path::new("/p")), temp),
        PathBuf::from("/data/x")
    );
    assert_eq!(
        exchange_folder(None, Some(Path::new("/p")), temp),
        PathBuf::from("/p/cache/graxpert")
    );
    assert_eq!(
        exchange_folder(Some(" "), None, temp),
        PathBuf::from("/tmp/Siderea-GraXpert")
    );
}
