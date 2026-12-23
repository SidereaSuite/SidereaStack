//! "Use This Variant" and "Discard Other Variants" of a result window (SIDEREA-259): what the strip of a window that shows a variant's
//! result asks of the project. The results are small stamped files in a temp folder (the frame report is what says which run and which
//! variant a result is of), so no stack has to run.

mod stack_support;

use std::path::{Path, PathBuf};

use stack_app_lib::stack::activity::Activity;
use stack_app_lib::stack::host::ProjectHost;
use stack_app_lib::stack::run::Emit;
use stack_app_lib::stack::state::{Options, StackState};
use stack_app_lib::stack::variants::{self, VariantEdit};
use stack_stacking::ProjectFolder;
use stack_stacking::project_stack_run::Configuration;
use stack_support::{Events, TempDir, host};

const RUN: &str = "6F9619FF-8B86-D011-B42D-00C04FC964FF";
const OTHER: &str = "1B4E28BA-2FA1-11D2-883F-0016D3CCA427";

fn state(root: &Path) -> (StackState, Options, ProjectFolder) {
    let (host, folder) = host(root, 4, 2);
    let options = Options {
        configuration: Configuration::default(),
    };
    let emit: Emit = Events::default().emit();
    (
        StackState::new(
            host,
            Activity::new(),
            root.join("queue.json"),
            &options,
            emit,
        ),
        options,
        folder,
    )
}

/// A result file with the frame report that names its run and variant.
fn result(folder: &ProjectFolder, name: &str, variant: Option<(&str, &str)>) -> PathBuf {
    let directory = folder.results_url();
    std::fs::create_dir_all(&directory).expect("a results folder");
    let path = directory.join(format!("{name}.fits"));
    std::fs::write(&path, b"SIMPLE").expect("a result");
    let stamp = serde_json::json!({
        "runID": RUN,
        "filter": null,
        "variant": variant.map(|(id, name)| serde_json::json!({"id": id, "name": name})),
    });
    std::fs::write(
        path.with_extension("frames.json"),
        serde_json::to_vec(&stamp).unwrap(),
    )
    .expect("a report");
    path
}

#[test]
fn using_a_variant_makes_it_the_projects_and_discarding_removes_the_others() {
    let root = TempDir::new();
    let (state, options, folder) = state(root.path());
    state.edit_variants(&VariantEdit::Add, &options).unwrap();
    let id = state.variants(&options).unwrap().variants[0].id.clone();
    state
        .edit_variants(
            &VariantEdit::Stacks {
                id: id.clone(),
                value: true,
            },
            &options,
        )
        .unwrap();
    let own = result(&folder, "own", None);
    let chosen = result(&folder, "chosen", Some((&id, "Variant 1")));
    let other = result(&folder, "other", Some((OTHER, "Another")));

    // The strip knows which variant a window shows, and that nothing is adopted yet.
    assert!(state.variant_tag(&own).is_none(), "the project's own stack");
    let tag = state.variant_tag(&chosen).expect("a variant result");
    assert_eq!(
        (tag.id.as_str(), tag.adopted, tag.has_others),
        (id.as_str(), false, false)
    );
    assert!(state.variants(&options).unwrap().variants[0].stacks);

    state.use_variant(&id).expect("the variant is adopted");

    // Every variant is switched off, one step of Undo is the adoption, and the strip says "In use" with something to discard.
    assert!(!state.variants(&options).unwrap().variants[0].stacks);
    let tag = state.variant_tag(&chosen).expect("a variant result");
    assert!(tag.adopted && tag.has_others, "{tag:?}");

    // Discard Other Variants removes the other variant's result with its report; the project's own stack and the variant in use stay.
    let gone = state.discard_other_variants(&chosen).expect("discarded");
    assert_eq!(gone, vec![other.to_string_lossy().into_owned()]);
    assert!(!other.exists() && !other.with_extension("frames.json").exists());
    assert!(own.exists() && chosen.exists());
    assert!(!state.variant_tag(&chosen).unwrap().has_others);
}

#[test]
fn try_as_variant_makes_a_variant_that_takes_the_cell() {
    let root = TempDir::new();
    let (host, _) = host(root.path(), 4, 2);
    let options = Options {
        configuration: Configuration::default(),
    };
    let emit: Emit = Events::default().emit();
    let state = StackState::new(
        host.clone(),
        Activity::new(),
        root.path().join("queue.json"),
        &options,
        emit,
    );
    assert!(state.variants(&options).unwrap().variants.is_empty());

    // The cell is named the way the Frames step's matrix names it: the session and the column.
    let prepared = variants::prepare(&host.current().unwrap(), None);
    let row = &prepared.matrix.rows[0];
    let cell = row
        .cells
        .iter()
        .find(|cell| prepared.matrix.variant_slot_of(cell).is_some())
        .expect("a cell a light needs");
    let tried = state
        .try_variant(&row.id, &cell.id.column, &options)
        .expect("a variant is made");

    let dialog = state.variants(&options).unwrap();
    assert_eq!(dialog.variants.len(), 1);
    assert_eq!(dialog.variants[0].id, tried.id);
    assert!(
        dialog.variants[0]
            .cells
            .iter()
            .any(|cell| cell.slot == tried.slot),
        "the dialog lists the cell the variant came from: {}",
        tried.slot
    );
    assert!(
        state
            .try_variant(&row.id, "no-such-column", &options)
            .is_err()
    );
}

#[test]
fn a_variant_that_is_gone_from_the_project_is_refused() {
    let root = TempDir::new();
    let (state, _, _) = state(root.path());
    let refusal = state.use_variant(OTHER).expect_err("no such variant");
    assert_eq!(refusal, "This variant is no longer in the project.");
}
