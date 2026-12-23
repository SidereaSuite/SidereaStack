//! Edit projects, snapshots and images without a file in the app (SIDEREA-250): a window is saved as an edit project with its history,
//! masks and companion images, and opens again with the same history and the same image. Temp folders only.

use std::fs;
use std::path::{Path, PathBuf};

use stack_app_lib::documents::Documents;
use stack_app_lib::workspace::{BrushDto, BrushMode};
use stack_core::{ImageBuffer, ParameterValues, StepMask, StepMaskKind};
use stack_io::{FitsReader, FitsWriter, ImageReader, ImageWriter};
use stack_session::{EditProjectFile, EditSource};
use uuid::Uuid;

fn folder(name: &str) -> PathBuf {
    let path = std::env::temp_dir()
        .join(format!("siderea-edit-app-{}", std::process::id()))
        .join(name);
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn fits(folder: &Path, name: &str, level: f32) -> PathBuf {
    let pixels: Vec<f32> = (0..48 * 32)
        .map(|i| level + 0.3 * (i % 48) as f32 / 48.0)
        .collect();
    let image = ImageBuffer::new(48, 32, 1, pixels).unwrap();
    let path = folder.join(name);
    FitsWriter.write(&image, &path).unwrap();
    path
}

fn invert() -> ParameterValues {
    ParameterValues::new()
}

fn sample(documents: &Documents, id: &str) -> Vec<f32> {
    let workspace = documents.workspace(Uuid::parse_str(id).unwrap()).unwrap();
    workspace
        .session()
        .current_image()
        .unwrap()
        .pixels()
        .to_vec()
}

#[test]
fn a_window_is_saved_with_its_steps_and_opens_again_with_the_same_history_and_image() {
    let root = folder("round-trip");
    let documents = Documents::new().unwrap();
    let opened = documents.open(&fits(&root, "m31.fits", 0.1)).unwrap();
    let workspace = documents
        .workspace(Uuid::parse_str(&opened.id).unwrap())
        .unwrap();
    workspace
        .apply("builtin.invert", invert(), StepMask::none())
        .unwrap();
    workspace
        .apply(
            "builtin.invert",
            invert(),
            StepMask::new(StepMaskKind::Stars, 2.0, 0.5, None),
        )
        .unwrap();
    let before = sample(&documents, &opened.id);
    let history = workspace.session().applied_steps();
    assert!(!history.is_empty());

    let package = root.join("m31.sidereaedit");
    documents
        .save_edit_project(Uuid::parse_str(&opened.id).unwrap(), &package, None)
        .unwrap();
    let project = EditProjectFile::read(&package).unwrap();
    assert!(matches!(project.source, EditSource::File { .. }));
    assert_eq!(project.steps.len(), history.len());

    let other = Documents::new().unwrap();
    let (reopened, failure) = other.open_edit_project(&package, None).unwrap();
    assert_eq!(failure, None);
    assert_eq!(
        sample(&other, &reopened.id),
        before,
        "the same steps give the same image"
    );
    let steps = other
        .workspace(Uuid::parse_str(&reopened.id).unwrap())
        .unwrap()
        .session()
        .applied_steps();
    assert_eq!(steps, history);
    assert_eq!(reopened.document.name, "m31.fits");
}

#[test]
fn an_image_without_a_file_keeps_its_original_inside_the_package() {
    let root = folder("embedded");
    let documents = Documents::new().unwrap();
    let image = ImageBuffer::new(16, 16, 1, vec![0.4; 256]).unwrap();
    let opened = documents.open_image(image.clone(), "Stack 1").unwrap();
    let id = Uuid::parse_str(&opened.id).unwrap();
    documents
        .workspace(id)
        .unwrap()
        .apply("builtin.invert", invert(), StepMask::none())
        .unwrap();
    let package = root.join("stack.sidereaedit");
    documents.save_edit_project(id, &package, None).unwrap();
    assert!(package.join("original.fits").is_file());
    assert_eq!(
        FitsReader
            .read(&package.join("original.fits"))
            .unwrap()
            .pixels(),
        image.pixels()
    );

    let other = Documents::new().unwrap();
    let (reopened, failure) = other.open_edit_project(&package, None).unwrap();
    assert_eq!(failure, None);
    assert_eq!(reopened.document.name, "stack", "named after the package");
    assert_eq!(reopened.document.path, "");
    assert_eq!(sample(&other, &reopened.id), sample(&documents, &opened.id));
}

#[test]
fn a_painted_mask_and_a_masked_step_survive_the_package() {
    let root = folder("masks");
    let documents = Documents::new().unwrap();
    let opened = documents.open(&fits(&root, "m42.fits", 0.2)).unwrap();
    let id = Uuid::parse_str(&opened.id).unwrap();
    let workspace = documents.workspace(id).unwrap();
    workspace.begin_stroke(
        BrushDto {
            mode: BrushMode::Paint,
            size: 12.0,
            softness: 0.3,
            opacity: 1.0,
        },
        10.0,
        10.0,
    );
    workspace.end_stroke();
    let painted = workspace
        .session()
        .painted_mask()
        .expect("a layer was painted");
    let package = root.join("m42.sidereaedit");
    documents.save_edit_project(id, &package, None).unwrap();

    let other = Documents::new().unwrap();
    let (reopened, _) = other.open_edit_project(&package, None).unwrap();
    let back = other
        .workspace(Uuid::parse_str(&reopened.id).unwrap())
        .unwrap()
        .session()
        .painted_mask()
        .expect("the layer comes back");
    assert_eq!(back.values(), painted.values());
}

#[test]
fn a_step_that_cannot_replay_opens_the_window_with_the_steps_before_it() {
    let root = folder("external");
    let file = fits(&root, "m13.fits", 0.3);
    let package = root.join("m13.sidereaedit");
    let documents = Documents::new().unwrap();
    let opened = documents.open(&file).unwrap();
    let id = Uuid::parse_str(&opened.id).unwrap();
    documents
        .workspace(id)
        .unwrap()
        .apply("builtin.invert", invert(), StepMask::none())
        .unwrap();
    documents.save_edit_project(id, &package, None).unwrap();
    // A step of another program is appended to the saved project.
    let mut project = EditProjectFile::read(&package).unwrap();
    project.steps.push(stack_session::AppliedStep {
        module_id: "external.graxpert".to_owned(),
        module_name: "GraXpert".to_owned(),
        parameters: ParameterValues::new(),
        mask: StepMask::none(),
        group: None,
    });
    EditProjectFile::write(&project, None, &package).unwrap();

    let other = Documents::new().unwrap();
    let (reopened, failure) = other.open_edit_project(&package, None).unwrap();
    assert!(failure.unwrap().contains("another program"));
    let steps = other
        .workspace(Uuid::parse_str(&reopened.id).unwrap())
        .unwrap()
        .session()
        .applied_steps();
    assert_eq!(steps.len(), 1);
}

#[test]
fn a_missing_original_is_named() {
    let root = folder("gone");
    let file = fits(&root, "gone.fits", 0.3);
    let documents = Documents::new().unwrap();
    let opened = documents.open(&file).unwrap();
    let package = root.join("gone.sidereaedit");
    documents
        .save_edit_project(Uuid::parse_str(&opened.id).unwrap(), &package, None)
        .unwrap();
    fs::remove_file(&file).unwrap();
    let error = Documents::new()
        .unwrap()
        .open_edit_project(&package, None)
        .err()
        .unwrap();
    assert!(error.0.contains("gone.fits"), "{}", error.0);
}

#[test]
fn a_snapshot_goes_next_to_the_file_and_opens_again_when_asked() {
    let root = folder("snapshot");
    let documents = Documents::new().unwrap();
    let opened = documents.open(&fits(&root, "m51.fits", 0.2)).unwrap();
    let id = Uuid::parse_str(&opened.id).unwrap();
    documents
        .workspace(id)
        .unwrap()
        .apply("builtin.invert", invert(), StepMask::none())
        .unwrap();
    let plan = documents.snapshot_plan(id, None, &root).unwrap();
    assert_eq!(
        plan.silent_directory.as_deref(),
        Some(root.to_str().unwrap())
    );
    assert_eq!(plan.name, "m51_v01");
    assert_eq!(plan.file_extension, "fits");

    let (path, copy) = documents
        .save_snapshot(id, &root, &plan.name, true)
        .unwrap();
    assert_eq!(path, root.join("m51_v01.fits"));
    let copy = copy.expect("the copy opens");
    assert_eq!(
        sample(&documents, &copy.id),
        sample(&documents, &opened.id),
        "the copy holds the image as it is now"
    );
    // The next suggestion counts on.
    assert_eq!(
        documents.snapshot_plan(id, None, &root).unwrap().name,
        "m51_v02"
    );
    // A name with a forbidden character is refused and writes nothing.
    assert!(documents.save_snapshot(id, &root, "a/b", false).is_err());
    assert!(!root.join("a").exists());
}

#[test]
fn an_image_without_a_file_asks_where_to_put_the_snapshot() {
    let root = folder("snapshot-ask");
    let documents = Documents::new().unwrap();
    let image = ImageBuffer::new(8, 8, 1, vec![0.1; 64]).unwrap();
    let opened = documents.open_image(image, "Stack CL").unwrap();
    let plan = documents
        .snapshot_plan(Uuid::parse_str(&opened.id).unwrap(), None, &root)
        .unwrap();
    assert_eq!(plan.silent_directory, None);
    assert_eq!(plan.directory, root.to_string_lossy());
    assert_eq!(plan.name, "Stack CL_v01");
}

#[test]
fn a_session_keeps_the_steps_of_every_window() {
    let root = folder("session");
    let documents = Documents::new().unwrap();
    let first = documents.open(&fits(&root, "s1.fits", 0.1)).unwrap();
    let second = documents
        .open_image(ImageBuffer::new(8, 8, 1, vec![0.2; 64]).unwrap(), "Result")
        .unwrap();
    for id in [&first.id, &second.id] {
        documents
            .workspace(Uuid::parse_str(id).unwrap())
            .unwrap()
            .apply("builtin.invert", invert(), StepMask::none())
            .unwrap();
    }
    let session = root.join("s.sidereasession");
    documents
        .save_session(&session, &[], Some("stretch"), None)
        .unwrap();
    let other = Documents::new().unwrap();
    let restored = other.restore_session(&session, None).unwrap();
    assert!(restored.failures.is_empty(), "{:?}", restored.failures);
    assert_eq!(restored.active_step.as_deref(), Some("stretch"));
    assert_eq!(restored.windows.len(), 2);
    for window in &restored.windows {
        let steps = other
            .workspace(Uuid::parse_str(&window.id).unwrap())
            .unwrap()
            .session()
            .applied_steps();
        assert_eq!(steps.len(), 1, "{}", window.document.name);
        assert_eq!(sample(&other, &window.id), sample(&documents, &window.id));
    }
}

// MARK: Unsaved edits (the window asks before it discards them)

fn unsaved(documents: &Documents) -> Vec<String> {
    let mut ids: Vec<String> = documents
        .unsaved_windows()
        .into_iter()
        .map(stack_app_lib::documents::id_text)
        .collect();
    ids.sort();
    ids
}

fn apply_invert(documents: &Documents, id: &str) {
    documents
        .workspace(Uuid::parse_str(id).unwrap())
        .unwrap()
        .apply("builtin.invert", invert(), StepMask::none())
        .unwrap();
}

#[test]
fn a_window_with_an_applied_step_is_unsaved_until_an_edit_project_or_export_holds_it() {
    let root = folder("unsaved");
    let documents = Documents::new().unwrap();
    let first = documents.open(&fits(&root, "a.fits", 0.1)).unwrap();
    let second = documents.open(&fits(&root, "b.fits", 0.2)).unwrap();
    assert!(
        unsaved(&documents).is_empty(),
        "an image that was only opened has nothing to lose"
    );

    apply_invert(&documents, &first.id);
    apply_invert(&documents, &second.id);
    let mut both = vec![first.id.clone(), second.id.clone()];
    both.sort();
    assert_eq!(unsaved(&documents), both);

    documents
        .save_edit_project(
            Uuid::parse_str(&first.id).unwrap(),
            &root.join("a.sidereaedit"),
            None,
        )
        .unwrap();
    assert_eq!(
        unsaved(&documents),
        vec![second.id.clone()],
        "an edit project holds the first window"
    );

    documents
        .workspace(Uuid::parse_str(&second.id).unwrap())
        .unwrap()
        .export(
            &root.join("b.tif"),
            stack_app_lib::workspace::ExportKind::Tiff16,
        )
        .unwrap();
    assert!(
        unsaved(&documents).is_empty(),
        "an exported image holds the second one"
    );

    apply_invert(&documents, &first.id);
    assert_eq!(
        unsaved(&documents),
        vec![first.id.clone()],
        "a step after the save is unsaved again"
    );
}

#[test]
fn a_saved_session_or_project_workspace_holds_every_window() {
    let root = folder("unsaved-session");
    let documents = Documents::new().unwrap();
    let first = documents.open(&fits(&root, "s1.fits", 0.1)).unwrap();
    let second = documents
        .open_image(ImageBuffer::new(8, 8, 1, vec![0.2; 64]).unwrap(), "Result")
        .unwrap();
    apply_invert(&documents, &first.id);
    apply_invert(&documents, &second.id);
    assert_eq!(unsaved(&documents).len(), 2);
    documents
        .save_session(&root.join("s.sidereasession"), &[], None, None)
        .unwrap();
    assert!(unsaved(&documents).is_empty());
}

#[test]
fn a_failed_save_leaves_the_edits_unsaved() {
    let root = folder("unsaved-failed");
    let documents = Documents::new().unwrap();
    let opened = documents.open(&fits(&root, "f.fits", 0.1)).unwrap();
    apply_invert(&documents, &opened.id);
    // A file where the package folder should go.
    let blocked = root.join("blocked.sidereaedit");
    fs::write(&blocked, b"in the way").unwrap();
    assert!(
        documents
            .save_edit_project(Uuid::parse_str(&opened.id).unwrap(), &blocked, None)
            .is_err()
    );
    assert_eq!(unsaved(&documents), vec![opened.id.clone()]);
    assert!(documents.save_session(&blocked, &[], None, None).is_err());
    assert_eq!(unsaved(&documents), vec![opened.id.clone()]);
}

#[test]
fn an_opened_edit_project_or_session_is_clean_and_undo_to_the_saved_step_counts_as_saved() {
    let root = folder("unsaved-open");
    let documents = Documents::new().unwrap();
    let opened = documents.open(&fits(&root, "o.fits", 0.1)).unwrap();
    let id = Uuid::parse_str(&opened.id).unwrap();
    apply_invert(&documents, &opened.id);
    let package = root.join("o.sidereaedit");
    documents.save_edit_project(id, &package, None).unwrap();

    let other = Documents::new().unwrap();
    let (reopened, _) = other.open_edit_project(&package, None).unwrap();
    assert!(
        unsaved(&other).is_empty(),
        "the window shows what the package holds"
    );
    apply_invert(&other, &reopened.id);
    assert_eq!(unsaved(&other).len(), 1);
    other
        .workspace(Uuid::parse_str(&reopened.id).unwrap())
        .unwrap()
        .undo()
        .unwrap();
    assert!(
        unsaved(&other).is_empty(),
        "undo back to the saved state is saved again"
    );

    let session = root.join("o.sidereasession");
    documents.save_session(&session, &[], None, None).unwrap();
    let third = Documents::new().unwrap();
    third.restore_session(&session, None).unwrap();
    assert!(unsaved(&third).is_empty());
}
