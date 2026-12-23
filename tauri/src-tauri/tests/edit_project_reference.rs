//! An edit project written by the Swift app replays in Rust to the same image (SIDEREA-250): `session.edit.replay` holds a package with an
//! embedded original and four steps of the built-in modules, and the image Swift made from it. The files of the packages are checked in
//! `crates/session/tests/edit_project_reference.rs`.

use std::path::PathBuf;

use stack_app_lib::documents::Documents;
use stack_reference::{Array, ReferenceSet};
use uuid::Uuid;

#[test]
fn the_steps_of_a_swift_edit_project_replay_to_the_image_swift_made() {
    let set = ReferenceSet::small().expect("the committed reference set opens");
    let case = set.case("session.edit.replay").unwrap();
    let package = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata/reference/small")
        .join(case.parameters["folder"].as_str().expect("folder"));

    let documents = Documents::new().unwrap();
    let (opened, failure) = documents.open_edit_project(&package, None).unwrap();
    assert_eq!(failure, None, "every step replays");
    let workspace = documents
        .workspace(Uuid::parse_str(&opened.id).unwrap())
        .unwrap();
    let steps = workspace.session().applied_steps();
    assert_eq!(
        steps
            .iter()
            .map(|step| step.module_id.as_str())
            .collect::<Vec<_>>(),
        [
            "builtin.histogram-stretch",
            "builtin.saturation",
            "builtin.arcsinh-stretch",
            "builtin.invert"
        ]
    );
    let image = workspace.session().current_image().unwrap();
    let actual = Array::planar(
        image.width(),
        image.height(),
        image.channel_count(),
        image.pixels().to_vec(),
    );
    case.assert_output("replayed", &actual);
}
