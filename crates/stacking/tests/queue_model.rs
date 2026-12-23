//! Port of Swift's `StackQueueTests` (SIDEREA-254): the order, statuses and restart behaviour of the stack queue, as a pure value.

mod common;

use std::path::{Path, PathBuf};

use common::TempDir;
use stack_stacking::stack_queue::{EntryStatus, StackQueue};
use stack_stacking::stack_variant::Uuid;

const MOMENT: i64 = 1_800_000_000;

fn folder(path: &str) -> PathBuf {
    PathBuf::from(path)
}

fn add(queue: &mut StackQueue, path: &str, lights: Option<usize>) -> Option<Uuid> {
    queue.add(&folder(path), None, lights, MOMENT, Uuid::generate())
}

fn add_all(queue: &mut StackQueue, paths: &[&str]) -> Vec<Uuid> {
    let folders: Vec<PathBuf> = paths.iter().map(|path| folder(path)).collect();
    queue.add_folders(&folders, MOMENT)
}

fn names(queue: &StackQueue) -> Vec<&str> {
    queue
        .entries()
        .iter()
        .map(|entry| entry.name.as_str())
        .collect()
}

fn running(fraction: f64, step: Option<&str>) -> EntryStatus {
    EntryStatus::Running {
        fraction,
        step_name: step.map(str::to_string),
    }
}

fn finished(paths: &[&str]) -> EntryStatus {
    EntryStatus::Finished {
        result_paths: paths.iter().map(|path| path.to_string()).collect(),
    }
}

#[test]
fn entries_keep_the_order_they_were_added_in() {
    let mut queue = StackQueue::default();
    let ids = add_all(&mut queue, &["/p/m31", "/p/m42", "/p/ngc281"]);

    assert_eq!(ids.len(), 3);
    assert_eq!(names(&queue), ["m31", "m42", "ngc281"]);
    assert_eq!(queue.next_waiting().map(|entry| &entry.id), Some(&ids[0]));
    queue.mark_running(&ids[0], MOMENT);
    queue.mark_finished(
        &ids[0],
        vec!["/p/m31/results/a.fits".into()],
        vec![],
        MOMENT,
    );
    assert_eq!(queue.next_waiting().map(|entry| &entry.id), Some(&ids[1]));
}

#[test]
fn a_folder_that_is_waiting_or_running_is_not_added_twice() {
    let mut queue = StackQueue::default();
    let first = add(&mut queue, "/p/m31", None).unwrap();

    // Another spelling of the same folder counts as the same folder.
    let respelled = add(&mut queue, "/p/other/../m31/", None);
    queue.mark_running(&first, MOMENT);
    let while_running = add(&mut queue, "/p/m31", None);
    assert!(respelled.is_none() && while_running.is_none());
    assert_eq!(queue.entries().len(), 1);

    // Once it is done it may be queued again.
    queue.mark_finished(&first, vec![], vec![], MOMENT);
    assert!(add(&mut queue, "/p/m31", None).is_some());
    assert_eq!(queue.entries().len(), 2);
}

#[test]
fn adding_several_folders_skips_the_ones_already_there() {
    let mut queue = StackQueue::default();
    add(&mut queue, "/p/m42", None);
    let ids = add_all(&mut queue, &["/p/m31", "/p/m42", "/p/m31"]);

    assert_eq!(ids.len(), 1);
    assert_eq!(names(&queue), ["m42", "m31"]);
}

#[test]
fn every_entry_but_the_running_one_can_be_removed() {
    let mut queue = StackQueue::default();
    let ids = add_all(&mut queue, &["/p/a", "/p/b", "/p/c", "/p/d"]);
    queue.mark_running(&ids[0], MOMENT);

    let removed_running = queue.remove(&ids[0]);
    let removed_waiting = queue.remove(&ids[1]);
    assert!(!removed_running && removed_waiting);
    queue.mark_failed(&ids[0], "boom", MOMENT);
    assert!(queue.remove(&ids[0])); // a failed one goes too
    let remaining: Vec<&Uuid> = queue.entries().iter().map(|entry| &entry.id).collect();
    assert_eq!(remaining, [&ids[2], &ids[3]]);
    assert!(!queue.remove(&Uuid::generate()));
}

#[test]
fn an_entry_walks_from_waiting_through_running_to_its_result() {
    let mut queue = StackQueue::default();
    let id = add(&mut queue, "/p/m31", Some(40)).unwrap();
    assert_eq!(queue.entries()[0].status, EntryStatus::Waiting);
    assert_eq!(queue.entries()[0].light_count, Some(40));

    assert!(queue.mark_running(&id, MOMENT));
    assert_eq!(queue.entries()[0].status, running(0.0, None));
    assert_eq!(queue.entries()[0].started_at, Some(MOMENT));
    queue.set_progress(&id, 0.4, Some("Align".into()));
    assert_eq!(queue.running().unwrap().status, running(0.4, Some("Align")));

    queue.mark_finished(
        &id,
        vec!["/p/m31/results/m31.fits".into()],
        vec![],
        MOMENT + 90,
    );
    assert_eq!(
        queue.entries()[0].status,
        finished(&["/p/m31/results/m31.fits"])
    );
    assert_eq!(queue.entries()[0].finished_at, Some(MOMENT + 90));
    assert!(queue.running().is_none());
}

#[test]
fn only_one_entry_runs_at_a_time_and_progress_needs_a_running_entry() {
    let mut queue = StackQueue::default();
    let ids = add_all(&mut queue, &["/p/a", "/p/b"]);

    let first = queue.mark_running(&ids[0], MOMENT);
    let second = queue.mark_running(&ids[1], MOMENT);
    assert!(first && !second);
    queue.set_progress(&ids[1], 0.5, Some("x".into()));
    assert_eq!(queue.entries()[1].status, EntryStatus::Waiting);
    // A fraction outside 0...1 is clamped.
    queue.set_progress(&ids[0], 1.7, None);
    assert_eq!(queue.running().unwrap().status, running(1.0, None));
}

#[test]
fn failed_and_cancelled_entries_keep_their_message() {
    let mut queue = StackQueue::default();
    let ids = add_all(&mut queue, &["/p/a", "/p/b"]);
    queue.mark_running(&ids[0], MOMENT);
    queue.mark_failed(&ids[0], "No usable frames", MOMENT);
    queue.mark_running(&ids[1], MOMENT);
    queue.mark_cancelled(&ids[1], MOMENT);

    assert_eq!(
        queue.entries()[0].status,
        EntryStatus::Failed {
            message: "No usable frames".into()
        }
    );
    assert_eq!(queue.entries()[1].status, EntryStatus::Cancelled);
    assert!(queue.next_waiting().is_none() && queue.running().is_none());
}

#[test]
fn clearing_the_finished_ones_keeps_what_is_still_to_do() {
    let mut queue = StackQueue::default();
    let ids = add_all(&mut queue, &["/p/a", "/p/b", "/p/c", "/p/d", "/p/e"]);
    queue.mark_running(&ids[0], MOMENT);
    queue.mark_finished(&ids[0], vec![], vec![], MOMENT);
    queue.mark_running(&ids[1], MOMENT);
    queue.mark_failed(&ids[1], "x", MOMENT);
    queue.mark_running(&ids[2], MOMENT);
    queue.mark_cancelled(&ids[2], MOMENT);
    queue.mark_running(&ids[3], MOMENT);

    queue.clear_finished();

    let remaining: Vec<&Uuid> = queue.entries().iter().map(|entry| &entry.id).collect();
    assert_eq!(remaining, [&ids[3], &ids[4]]);
}

#[test]
fn a_folder_is_the_same_folder_through_a_symlink_and_on_mac_whatever_its_case() {
    let root = TempDir::new();
    let project = root.join("Orion");
    std::fs::create_dir_all(&project).unwrap();
    let link = root.join("Link");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&project, &link).unwrap();
    #[cfg(windows)]
    std::os::windows::fs::symlink_dir(&project, &link).unwrap();

    let mut queue = StackQueue::default();
    let id = Uuid::generate();
    assert!(queue.add(&project, None, None, MOMENT, id).is_some());
    assert!(
        queue
            .add(&link, None, None, MOMENT, Uuid::generate())
            .is_none()
    );
    assert_eq!(
        StackQueue::folder_key(&link),
        StackQueue::folder_key(&project)
    );
    if cfg!(any(target_os = "macos", target_os = "windows")) {
        let shouting = root.join("ORION");
        assert!(
            queue
                .add(&shouting, None, None, MOMENT, Uuid::generate())
                .is_none()
        );
    }
    assert_eq!(queue.entries().len(), 1);
}

#[test]
fn a_finished_entry_keeps_its_warnings() {
    let mut queue = StackQueue::default();
    let id = add(&mut queue, "/p/a", None).unwrap();
    queue.mark_running(&id, MOMENT);
    queue.mark_finished(
        &id,
        vec!["/p/a/results/a.fits".into()],
        vec!["The report could not be saved.".into()],
        MOMENT,
    );

    assert_eq!(
        queue.entries()[0].warnings,
        ["The report could not be saved."]
    );
    assert_eq!(
        queue.entries()[0].status,
        finished(&["/p/a/results/a.fits"])
    );
}

#[test]
fn restoring_turns_a_running_entry_back_into_a_waiting_one() {
    let mut queue = StackQueue::default();
    let ids = add_all(&mut queue, &["/p/a", "/p/b"]);
    queue.mark_running(&ids[0], MOMENT);
    queue.set_progress(&ids[0], 0.6, Some("Integrate".into()));

    let restored = queue.restored();

    assert_eq!(restored.entries()[0].status, EntryStatus::Waiting);
    assert_eq!(restored.entries()[0].started_at, None);
    assert_eq!(restored.entries()[1].status, EntryStatus::Waiting);
    assert_eq!(
        restored.next_waiting().map(|entry| &entry.id),
        Some(&ids[0])
    );
}

#[test]
fn the_name_is_the_folders_unless_given_and_the_path_is_standardized() {
    let mut queue = StackQueue::default();
    queue.add(
        Path::new("/p/x/../m31/"),
        None,
        None,
        MOMENT,
        Uuid::generate(),
    );
    queue.add(
        Path::new("/p/ngc281"),
        Some("Heart"),
        None,
        MOMENT,
        Uuid::generate(),
    );
    // `..` and the trailing slash are gone. On Windows a path without a drive gets the current one, so the path is compared as a
    // path and the exact text only where there is no drive.
    let standardized = &queue.entries()[0].folder_path;
    assert!(Path::new(standardized).is_absolute());
    assert!(Path::new(standardized).ends_with(Path::new("p").join("m31")));
    #[cfg(unix)]
    assert_eq!(standardized, "/p/m31");
    assert_eq!(names(&queue), ["m31", "Heart"]);
}
