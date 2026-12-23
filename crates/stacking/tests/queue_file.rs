//! Port of Swift's `StackQueueFileTests` (SIDEREA-254): the queue file, its version and what a restart does to it.

mod common;

use std::path::PathBuf;

use common::TempDir;
use serde_json::{Value, json};
use stack_stacking::stack_queue::{EntryStatus, StackQueue};
use stack_stacking::stack_queue_file::{StackQueueFile, StackQueueStore};
use stack_stacking::stack_variant::Uuid;

const MOMENT: i64 = 1_800_000_000;

fn add_all(queue: &mut StackQueue, paths: &[&str]) -> Vec<Uuid> {
    let folders: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
    queue.add_folders(&folders, MOMENT)
}

fn store() -> (TempDir, StackQueueStore) {
    let directory = TempDir::new();
    let store = StackQueueStore::new(directory.join("queue.json"));
    (directory, store)
}

#[test]
fn a_queue_survives_a_restart_with_the_running_entry_waiting_again() {
    let (_directory, store) = store();
    let mut queue = StackQueue::default();
    let ids = add_all(&mut queue, &["/p/a", "/p/b", "/p/c", "/p/d"]);
    queue.mark_running(&ids[0], MOMENT);
    queue.mark_finished(&ids[0], vec!["/p/a/results/a.fits".into()], vec![], MOMENT);
    queue.mark_running(&ids[1], MOMENT);
    queue.mark_failed(&ids[1], "boom", MOMENT);
    queue.mark_running(&ids[2], MOMENT);
    queue.set_progress(&ids[2], 0.5, Some("Align".into()));

    store.save(&queue).unwrap();
    let loaded = store.load();

    let loaded_ids: Vec<&Uuid> = loaded.entries().iter().map(|entry| &entry.id).collect();
    assert_eq!(loaded_ids, ids.iter().collect::<Vec<_>>());
    assert_eq!(
        loaded.entries()[0].status,
        EntryStatus::Finished {
            result_paths: vec!["/p/a/results/a.fits".into()]
        }
    );
    assert_eq!(
        loaded.entries()[1].status,
        EntryStatus::Failed {
            message: "boom".into()
        }
    );
    assert_eq!(loaded.entries()[2].status, EntryStatus::Waiting); // was running
    assert_eq!(loaded.entries()[3].status, EntryStatus::Waiting);
    assert_eq!(loaded.entries()[0].added_at, MOMENT);
    assert_eq!(loaded.entries()[0].finished_at, Some(MOMENT));
    // The file itself still says what the app was doing when it stopped.
    let on_disk =
        StackQueueFile::decode_without_restoring(&std::fs::read(&store.path).unwrap()).unwrap();
    assert_eq!(
        on_disk.entries()[2].status,
        EntryStatus::Running {
            fraction: 0.5,
            step_name: Some("Align".into())
        }
    );
}

#[test]
fn warnings_survive_the_file_and_a_file_without_them_still_reads() {
    let (_directory, store) = store();
    let mut queue = StackQueue::default();
    let id = queue
        .add(&PathBuf::from("/p/a"), None, None, MOMENT, Uuid::generate())
        .unwrap();
    queue.mark_running(&id, MOMENT);
    queue.mark_finished(
        &id,
        vec!["/p/a/results/a.fits".into()],
        vec!["disk full".into()],
        MOMENT,
    );
    store.save(&queue).unwrap();
    assert_eq!(store.load().entries()[0].warnings, ["disk full"]);

    // A file of an earlier build has no `warnings` key.
    let mut json: Value = serde_json::from_slice(&std::fs::read(&store.path).unwrap()).unwrap();
    json["entries"][0]
        .as_object_mut()
        .unwrap()
        .remove("warnings");
    std::fs::write(&store.path, serde_json::to_vec(&json).unwrap()).unwrap();
    let loaded = store.load();
    assert_eq!(loaded.entries().len(), 1);
    assert!(loaded.entries()[0].warnings.is_empty());
    assert_eq!(
        loaded.entries()[0].status,
        EntryStatus::Finished {
            result_paths: vec!["/p/a/results/a.fits".into()]
        }
    );
}

#[test]
fn a_file_of_a_newer_version_gives_an_empty_queue() {
    let (_directory, store) = store();
    let mut queue = StackQueue::default();
    add_all(&mut queue, &["/p/a"]);
    let mut json: Value = serde_json::from_str(&StackQueueFile::encode(&queue)).unwrap();
    assert_eq!(json["version"], StackQueueFile::CURRENT_VERSION);
    // The same file with the current version is read.
    std::fs::write(&store.path, serde_json::to_vec(&json).unwrap()).unwrap();
    assert_eq!(store.load().entries().len(), 1);
    json["version"] = json!(StackQueueFile::CURRENT_VERSION + 1);
    std::fs::write(&store.path, serde_json::to_vec(&json).unwrap()).unwrap();

    assert!(store.load().entries().is_empty());
}

#[test]
fn a_missing_or_damaged_file_gives_an_empty_queue() {
    let (_directory, store) = store();
    assert!(store.load().entries().is_empty());
    let mut queue = StackQueue::default();
    add_all(&mut queue, &["/p/a"]);
    store.save(&queue).unwrap();
    assert_eq!(store.load().entries().len(), 1); // the same place holds a good file first
    std::fs::write(&store.path, "not json").unwrap();
    assert!(store.load().entries().is_empty());
    std::fs::write(&store.path, r#"{"version":1,"entries":[{"id":3}]}"#).unwrap();
    assert!(store.load().entries().is_empty());
}

#[test]
fn saving_creates_the_folder_and_leaves_no_temporary_file() {
    let directory = TempDir::new();
    let store = StackQueueStore::new(directory.join("a/b/queue.json"));
    store.save(&StackQueue::default()).unwrap();
    let names: Vec<_> = std::fs::read_dir(directory.join("a/b"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["queue.json"]);
}
