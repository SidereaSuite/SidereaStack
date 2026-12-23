//! Port of Swift's `StackQueueEstimateTests` (SIDEREA-254): how long the queue will take.

mod common;

use std::path::PathBuf;

use common::TempDir;
use stack_stacking::ProjectFolder;
use stack_stacking::stack_queue::StackQueue;
use stack_stacking::stack_queue_estimate::{Measurement, StackQueueEstimate};
use stack_stacking::stack_variant::Uuid;

const MOMENT: i64 = 1_800_000_000;

fn queue(running: Option<(usize, f64, i64)>, waiting_lights: &[Option<usize>]) -> StackQueue {
    let mut queue = StackQueue::default();
    if let Some((lights, fraction, started_at)) = running {
        let id = queue
            .add(
                &PathBuf::from("/p/running"),
                None,
                Some(lights),
                MOMENT,
                Uuid::generate(),
            )
            .unwrap();
        queue.mark_running(&id, started_at);
        queue.set_progress(&id, fraction, None);
    }
    for (index, lights) in waiting_lights.iter().enumerate() {
        queue.add(
            &PathBuf::from(format!("/p/waiting{index}")),
            None,
            *lights,
            MOMENT,
            Uuid::generate(),
        );
    }
    queue
}

#[test]
fn the_running_entry_leaves_elapsed_over_fraction_minus_elapsed() {
    // 100 s for a quarter of the work: 300 s to go.
    let queue = queue(Some((50, 0.25, MOMENT)), &[]);
    assert_eq!(
        StackQueueEstimate::remaining_seconds(&queue, None, MOMENT + 100),
        Some(300.0)
    );
}

#[test]
fn waiting_entries_count_their_lights_times_the_measured_seconds_per_light() {
    let queue = queue(Some((50, 0.5, MOMENT)), &[Some(10), Some(20)]);
    // 60 s running part, then 30 lights at 3 s.
    assert_eq!(
        StackQueueEstimate::remaining_seconds(&queue, Some(3.0), MOMENT + 60),
        Some(150.0)
    );
}

#[test]
fn a_waiting_entry_whose_lights_are_unknown_makes_the_estimate_unknown_instead_of_silently_low() {
    let queue = queue(Some((50, 0.5, MOMENT)), &[Some(10), None]);
    assert_eq!(
        StackQueueEstimate::remaining_seconds(&queue, Some(3.0), MOMENT + 60),
        None
    );
}

#[test]
fn without_a_measurement_anything_waiting_makes_the_estimate_unknown() {
    let waiting = queue(Some((50, 0.5, MOMENT)), &[Some(10)]);
    assert_eq!(
        StackQueueEstimate::remaining_seconds(&waiting, None, MOMENT + 60),
        None
    );
    // The running entry alone is known from its own pace.
    let alone = queue(Some((50, 0.5, MOMENT)), &[]);
    assert_eq!(
        StackQueueEstimate::remaining_seconds(&alone, None, MOMENT + 60),
        Some(60.0)
    );
}

#[test]
fn a_running_entry_without_progress_is_priced_by_its_lights() {
    let started = queue(Some((50, 0.0, MOMENT)), &[Some(10)]);
    assert_eq!(
        StackQueueEstimate::remaining_seconds(&started, None, MOMENT + 5),
        None
    );
    // 50 lights running plus 10 waiting, 2 s each.
    assert_eq!(
        StackQueueEstimate::remaining_seconds(&started, Some(2.0), MOMENT + 5),
        Some(120.0)
    );
    let alone = queue(Some((50, 0.0, MOMENT)), &[]);
    assert_eq!(
        StackQueueEstimate::remaining_seconds(&alone, Some(2.0), MOMENT + 5),
        Some(100.0)
    );
}

#[test]
fn nothing_to_wait_for_has_no_estimate() {
    assert_eq!(
        StackQueueEstimate::remaining_seconds(&StackQueue::default(), Some(3.0), MOMENT),
        None
    );
    let all_done = queue(None, &[]);
    assert_eq!(
        StackQueueEstimate::remaining_seconds(&all_done, Some(3.0), MOMENT),
        None
    );
}

#[test]
fn a_finished_fraction_leaves_nothing_of_the_running_part() {
    let queue = queue(Some((50, 1.0, MOMENT)), &[]);
    assert_eq!(
        StackQueueEstimate::remaining_seconds(&queue, None, MOMENT + 100),
        Some(0.0)
    );
}

#[test]
fn the_measurement_weighs_each_run_by_its_lights() {
    let mut measurement = Measurement::new();
    assert_eq!(measurement.seconds_per_light(), None);
    // 1 s and 3 s per light: weighted by lights that is 1000 s / 400 lights = 2.5 s, the plain mean of the two rates would be 2 s.
    measurement.record(100.0, 100);
    measurement.record(900.0, 300);
    measurement.record(40.0, 0); // a masters-only run says nothing about lights
    assert_eq!(measurement.seconds_per_light(), Some(2.5));
}

#[test]
fn a_run_that_was_mostly_cache_hits_is_left_out_of_the_measurement() {
    let mut measurement = Measurement::new();
    measurement.record(600.0, 100);
    // Under one second per 100 lights: the steps came from the cache, the run says nothing about a fresh one.
    measurement.record(5.0, 1000);
    assert_eq!(measurement.seconds_per_light(), Some(6.0));
    measurement.record(10.0, 1000); // exactly the limit still counts
    assert_eq!(measurement.total_lights(), 1100);
}

#[test]
fn the_light_count_comes_from_the_manifest_alone() {
    let root = TempDir::new();
    let folder = ProjectFolder::new(root.path());
    assert_eq!(StackQueueEstimate::light_count(&folder), None);
    std::fs::write(
        folder.manifest_url(),
        r#"{"version":1,"name":"x","frames":[{"group":"lights","path":"/a.fits"},{"group":"lights","path":"/b.fits","excluded":true},{"group":"darks","path":"/c.fits"}]}"#,
    )
    .unwrap();
    assert_eq!(StackQueueEstimate::light_count(&folder), Some(1));
    std::fs::write(folder.manifest_url(), "nope").unwrap();
    assert_eq!(StackQueueEstimate::light_count(&folder), None);
}
