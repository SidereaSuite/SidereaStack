//! `prepare_live` (what Start does with the project as the window has it) must give the same run inputs as the crate's
//! `ProjectStackRun::prepare` for the same project on disk (SIDEREA-259). Until the crate offers a `prepare` that takes an open
//! project, the window copies it; this test is what keeps the two from drifting apart.

mod stack_support;

use stack_app_lib::stack::host::Current;
use stack_app_lib::stack::run::prepare_live;
use stack_stacking::project_stack_run::{Configuration, Inputs, ProjectRunError, ProjectStackRun};
use stack_stacking::{FrameProject, NoBookmarks, ProjectFolder};
use stack_support::{TempDir, project_folder};

fn current_of(folder: &ProjectFolder, configuration: &Configuration) -> Current {
    let project = FrameProject::open(folder, &NoBookmarks, &configuration.time_zone)
        .expect("an open project");
    Current {
        folder: folder.clone(),
        project,
        revision: 0,
        is_dirty: false,
        undo_names: Vec::new(),
    }
}

/// Every field of the inputs as text, so a difference names the field.
fn fields(inputs: &Inputs) -> Vec<(&'static str, String)> {
    vec![
        ("project", format!("{:?}", inputs.project)),
        ("session", format!("{:?}", inputs.session)),
        ("folder", format!("{:?}", inputs.folder)),
        ("library", format!("{:?}", inputs.library)),
        ("settings", format!("{:?}", inputs.settings)),
        ("typed_names", format!("{:?}", inputs.typed_names)),
        ("candidates", format!("{:?}", inputs.candidates)),
        ("report_matrix", format!("{:?}", inputs.report_matrix)),
        ("masters_only", format!("{:?}", inputs.masters_only)),
        ("mosaic_overview", format!("{:?}", inputs.mosaic_overview)),
        (
            "catalog_directory",
            format!("{:?}", inputs.catalog_directory),
        ),
        ("time_zone", format!("{:?}", inputs.time_zone)),
        ("app_label", format!("{:?}", inputs.app_label)),
    ]
}

fn assert_same(live: &Inputs, crate_side: &Inputs) {
    for ((name, left), (_, right)) in fields(live).into_iter().zip(fields(crate_side)) {
        assert_eq!(left, right, "the field `{name}` differs");
    }
}

#[test]
fn a_plain_project_gives_the_same_inputs_as_the_crate() {
    let root = TempDir::new();
    let (folder, _) = project_folder(root.path(), 4, 2);
    let configuration = Configuration::default();
    let current = current_of(&folder, &configuration);

    let live = prepare_live(&current, &configuration, Default::default()).expect("inputs");
    let from_disk =
        ProjectStackRun::prepare(&folder, &NoBookmarks, &configuration).expect("inputs");

    assert_same(&live, &from_disk);
    assert!(live.report_matrix.is_some(), "a stack records its matrix");
}

#[test]
fn a_project_with_masters_only_gives_the_same_inputs_as_the_crate() {
    let root = TempDir::new();
    // Darks and no lights: the run builds masters only and keeps no frame report.
    let (folder, _) = project_folder(root.path(), 0, 3);
    let configuration = Configuration::default();
    let current = current_of(&folder, &configuration);

    let live = prepare_live(&current, &configuration, Default::default()).expect("inputs");
    let from_disk =
        ProjectStackRun::prepare(&folder, &NoBookmarks, &configuration).expect("inputs");

    assert_same(&live, &from_disk);
    assert!(live.masters_only);
    assert!(live.report_matrix.is_none());
}

#[test]
fn a_project_that_cannot_start_is_refused_with_the_same_message_as_by_the_crate() {
    let root = TempDir::new();
    let (folder, _) = project_folder(root.path(), 0, 0);
    let configuration = Configuration::default();
    let current = current_of(&folder, &configuration);

    let live = prepare_live(&current, &configuration, Default::default()).expect_err("refused");
    let from_disk =
        ProjectStackRun::prepare(&folder, &NoBookmarks, &configuration).expect_err("refused");

    let (ProjectRunError::Failure(live), ProjectRunError::Failure(from_disk)) = (live, from_disk)
    else {
        panic!("both refuse with a failure");
    };
    assert_eq!(live, from_disk);
}
