//! The stack queue of the Stack step without a window (SIDEREA-259): projects stacked one after another from their folders, the checks
//! when a folder is added, waiting while the main window stacks, and the file the queue is kept in.

mod stack_support;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use stack_app_lib::stack::activity::{Activity, Job};
use stack_app_lib::stack::queue::{QueueDto, QueueEnvironment, QueueService};
use stack_stacking::project_stack_run::Configuration;
use stack_support::{Events, TempDir, project_folder};

fn service(root: &std::path::Path, activity: &Activity, events: &Events) -> QueueService {
    QueueService::new(QueueEnvironment {
        file: root.join("queue.json"),
        configuration: Configuration::default(),
        activity: activity.clone(),
        emit: events.emit(),
    })
}

fn project_at(root: &std::path::Path, name: &str, lights: usize) -> PathBuf {
    let place = root.join(name);
    std::fs::create_dir_all(&place).unwrap();
    let (folder, _) = project_folder(&place, lights, 0);
    folder.url
}

fn wait_for(
    service: &QueueService,
    what: &str,
    mut done: impl FnMut(&QueueDto) -> bool,
) -> QueueDto {
    let started = Instant::now();
    loop {
        let state = service.state();
        if done(&state) {
            return state;
        }
        assert!(
            started.elapsed() < Duration::from_secs(120),
            "timed out waiting for {what}: {state:?}"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn projects_are_stacked_one_after_another_and_the_file_keeps_the_queue() {
    let root = TempDir::new();
    let first = project_at(root.path(), "one", 4);
    let second = project_at(root.path(), "two", 3);
    let (activity, events) = (Activity::new(), Events::default());
    let queue = service(root.path(), &activity, &events);

    let problems = queue.add(&[
        (first.clone(), None),
        (second.clone(), Some("Second".into())),
    ]);
    assert!(problems.is_empty(), "{problems:?}");
    let before = queue.state();
    assert_eq!(before.open_count, 2);
    assert!(before.can_start && !before.is_working);
    assert_eq!(before.entries[1].name, "Second");

    queue.start();
    assert!(
        activity.is_queue_working() || queue.state().is_working || queue.state().open_count < 2
    );
    queue.wait_until_idle();
    let after = queue.state();
    assert_eq!(
        after
            .entries
            .iter()
            .map(|entry| entry.status)
            .collect::<Vec<_>>(),
        ["finished", "finished"],
        "{after:?}"
    );
    assert!(after.has_finished && after.open_count == 0 && !after.is_working);
    for (entry, folder) in after.entries.iter().zip([&first, &second]) {
        let results = std::fs::read_dir(folder.join("results")).unwrap().count();
        assert!(results >= 1, "no result in {folder:?}");
        assert_eq!(entry.result_paths.len(), 1);
        assert!(entry.result_paths[0].starts_with(folder.to_string_lossy().as_ref()));
    }
    assert!(!activity.is_queue_working());
    // The window heard of the queue's changes, and the queue is in its file for the next start.
    assert!(
        events
            .0
            .lock()
            .unwrap()
            .iter()
            .any(|(name, _)| name == "stack-queue-event")
    );
    let again = service(root.path(), &activity, &Events::default());
    assert_eq!(again.state().entries.len(), 2);
    assert!(
        again
            .state()
            .entries
            .iter()
            .all(|entry| entry.status == "finished")
    );
    queue.clear_finished();
    assert!(queue.state().entries.is_empty());
}

#[test]
fn a_folder_that_is_no_project_or_is_queued_already_is_told_apart() {
    let root = TempDir::new();
    let project = project_at(root.path(), "one", 3);
    let empty = root.path().join("not-a-project");
    std::fs::create_dir_all(&empty).unwrap();
    let queue = service(root.path(), &Activity::new(), &Events::default());
    assert!(queue.add(&[(project.clone(), None)]).is_empty());
    let problems = queue.add(&[(project, None), (empty, None)]);
    assert_eq!(
        problems,
        [
            "\u{201C}Project\u{201D} is in the stack queue already.".to_string(),
            "\u{201C}not-a-project\u{201D} is not a Siderea Stack project folder.".to_string()
        ]
    );
}

#[test]
fn a_project_with_nothing_to_stack_fails_when_it_is_added() {
    let root = TempDir::new();
    let project = project_at(root.path(), "empty", 0);
    let queue = service(root.path(), &Activity::new(), &Events::default());
    assert!(queue.add(&[(project, None)]).is_empty());
    let state = queue.state();
    assert_eq!(state.entries[0].status, "failed");
    assert!(
        state.entries[0]
            .message
            .as_deref()
            .is_some_and(|text| text.starts_with("There is nothing to stack."))
    );
    assert!(!state.can_start, "a failed entry does not wait");
}

#[test]
fn the_queue_waits_while_the_main_window_stacks() {
    let root = TempDir::new();
    let project = project_at(root.path(), "one", 3);
    let activity = Activity::new();
    let queue = service(root.path(), &activity, &Events::default());
    queue.add(&[(project, None)]);
    let main_stack = activity.begin(Job::Stack).unwrap();
    queue.start();
    let waiting = wait_for(&queue, "the queue to wait", |state| state.is_working);
    assert!(waiting.is_blocked_by_main_stack);
    assert_eq!(waiting.entries[0].status, "waiting");
    std::thread::sleep(Duration::from_millis(700));
    assert_eq!(
        queue.state().entries[0].status,
        "waiting",
        "nothing starts while the main window stacks"
    );
    drop(main_stack);
    queue.wait_until_idle();
    assert_eq!(queue.state().entries[0].status, "finished");
}

#[test]
fn cancel_all_stops_the_queue_and_leaves_the_waiting_projects() {
    let root = TempDir::new();
    let first = project_at(root.path(), "one", 40);
    let second = project_at(root.path(), "two", 3);
    let queue = service(root.path(), &Activity::new(), &Events::default());
    queue.add(&[(first.clone(), None), (second, None)]);
    queue.start();
    wait_for(&queue, "the first run", |state| {
        state.entries[0].status == "running"
    });
    queue.cancel_all();
    queue.wait_until_idle();
    let state = queue.state();
    assert_eq!(state.entries[0].status, "cancelled");
    assert_eq!(state.entries[1].status, "waiting");
    assert!(!state.is_working && !state.is_stopping);
    assert!(
        std::fs::read_dir(first.join("results"))
            .map_or(true, |mut entries| entries.next().is_none())
    );
}
