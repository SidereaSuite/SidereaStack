//! The Analyze step without a window (SIDEREA-259): the analysis on its own thread with progress, stop and resume, and the exclusion by
//! the Stack step's run; the table, the chart, the edits of the step and the reference. Everything lives in temp folders with tiny
//! synthetic FITS frames, and the analyzer measures what each test says.

mod analyze_support;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use analyze_support::{
    Events, Numbers, Spec, TempDir, analyze_state, metrics, open_store, wait_until,
};
use stack_app_lib::analyze::chart::ChartRequest;
use stack_app_lib::analyze::state::AnalyzeEvent;
use stack_app_lib::analyze::table::AnalyzeRequest;
use stack_app_lib::frames::table::SortDto;
use stack_app_lib::stack::activity::{Activity, Job};

/// Four lights of one night with 100, 98, 40 and 101 stars: the third is clouded.
fn night() -> Vec<(&'static str, Spec)> {
    vec![
        (
            "a1.fits",
            Spec::light().filter("L").night("2026-04-20T22:00:00"),
        ),
        (
            "a2.fits",
            Spec::light().filter("L").night("2026-04-20T22:10:00"),
        ),
        (
            "a3.fits",
            Spec::light().filter("L").night("2026-04-20T22:20:00"),
        ),
        (
            "a4.fits",
            Spec::light().filter("L").night("2026-04-20T22:30:00"),
        ),
    ]
}

fn numbers() -> Numbers {
    let mut numbers = Numbers::new();
    numbers.insert("a1.fits".into(), metrics(100, 2.5, 0.10));
    numbers.insert("a2.fits".into(), metrics(98, 2.6, 0.10));
    numbers.insert("a3.fits".into(), metrics(40, 5.0, 0.30));
    numbers.insert("a4.fits".into(), metrics(101, 2.5, 0.10));
    numbers
}

#[test]
fn the_analysis_measures_every_light_and_reports_each() {
    let root = TempDir::new();
    let (_, store) = open_store(&root, &night());
    let calls = Arc::new(AtomicUsize::new(0));
    let state = analyze_state(&store, &Activity::new(), numbers(), &calls, None);
    let events = Events::default();
    state.analyze_missing(&events.sink());
    wait_until("the analysis ends", || {
        events.all().contains(&AnalyzeEvent::Finished)
    });
    assert_eq!(calls.load(Ordering::SeqCst), 4);
    let rows = state.rows(&AnalyzeRequest::default(), 0, 10).unwrap();
    assert_eq!(
        rows.iter()
            .map(|row| row.stars.as_str())
            .collect::<Vec<_>>(),
        ["100", "98", "40", "101"]
    );
    // One progress event per light, counting up.
    let dones: Vec<usize> = events
        .all()
        .iter()
        .filter_map(|event| match event {
            AnalyzeEvent::Progress {
                running: true,
                done,
                total: 4,
            } => Some(*done),
            _ => None,
        })
        .collect();
    assert!(
        dones.contains(&1) && dones.contains(&4),
        "progress {dones:?}"
    );
    assert!(!state.status().analyzing);
}

#[test]
fn a_measured_project_is_not_measured_again() {
    let root = TempDir::new();
    let (_, store) = open_store(&root, &night());
    let calls = Arc::new(AtomicUsize::new(0));
    let state = analyze_state(&store, &Activity::new(), numbers(), &calls, None);
    let events = Events::default();
    state.analyze_missing(&events.sink());
    wait_until("the first analysis ends", || {
        events.all().contains(&AnalyzeEvent::Finished)
    });
    let again = Events::default();
    state.analyze_missing(&again.sink());
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert_eq!(calls.load(Ordering::SeqCst), 4);
    assert!(again.all().is_empty());
}

/// Runs the analysis of a night to its end.
fn measured_night() -> (
    TempDir,
    Arc<std::sync::Mutex<Option<stack_app_lib::frames::store::ProjectStore>>>,
    Arc<stack_app_lib::analyze::AnalyzeState>,
) {
    let root = TempDir::new();
    let (_, store) = open_store(&root, &night());
    let calls = Arc::new(AtomicUsize::new(0));
    let state = analyze_state(&store, &Activity::new(), numbers(), &calls, None);
    let events = Events::default();
    state.analyze_missing(&events.sink());
    wait_until("the analysis ends", || {
        events.all().contains(&AnalyzeEvent::Finished)
    });
    (root, store, state)
}

fn url_of(root: &TempDir, name: &str) -> String {
    root.join("sky").join(name).to_string_lossy().into_owned()
}

fn gate() -> Arc<(std::sync::Mutex<bool>, std::sync::Condvar)> {
    Arc::new((std::sync::Mutex::new(false), std::sync::Condvar::new()))
}

fn open(gate: &Arc<(std::sync::Mutex<bool>, std::sync::Condvar)>) {
    *gate.0.lock().unwrap() = true;
    gate.1.notify_all();
}

#[test]
fn stopping_keeps_what_is_measured_and_resuming_measures_the_rest() {
    let root = TempDir::new();
    let (_, store) = open_store(&root, &night());
    let calls = Arc::new(AtomicUsize::new(0));
    let held = gate();
    let state = analyze_state(
        &store,
        &Activity::new(),
        numbers(),
        &calls,
        Some(Arc::clone(&held)),
    );
    let events = Events::default();
    state.analyze_missing(&events.sink());
    wait_until("two measurements run", || calls.load(Ordering::SeqCst) == 2);
    state.stop(&events.sink());
    let status = state.status();
    assert!(status.stopped && !status.analyzing, "{status:?}");
    // The analyzer notices the cancellation within its poll interval; the lights that wait for a slot are dropped by then.
    std::thread::sleep(std::time::Duration::from_millis(600));
    open(&held);
    wait_until("the analysis thread ends", || {
        !state.is_analyzing() && state.status().unmeasured == 2
    });
    // A stopped analysis does not start again by itself, whatever the step asks.
    state.analyze_missing(&events.sink());
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    state.resume(&events.sink());
    wait_until("the rest is measured", || state.status().unmeasured == 0);
    assert_eq!(calls.load(Ordering::SeqCst), 4);
    assert!(!state.status().stopped);
}

#[test]
fn the_analysis_and_a_stack_run_exclude_each_other() {
    let root = TempDir::new();
    let (_, store) = open_store(&root, &night());
    let calls = Arc::new(AtomicUsize::new(0));
    let activity = Activity::new();
    let held = gate();
    let state = analyze_state(
        &store,
        &activity,
        numbers(),
        &calls,
        Some(Arc::clone(&held)),
    );
    let events = Events::default();
    // A running stack keeps the analysis from starting, and the bar says why.
    let stack = activity.begin(Job::Stack).expect("the gate is free");
    state.analyze_missing(&events.sink());
    std::thread::sleep(std::time::Duration::from_millis(150));
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert_eq!(state.status().blocked_by, Some("stack"));
    drop(stack);
    // A running analysis keeps the stack from starting.
    state.analyze_missing(&events.sink());
    wait_until("the analysis runs", || calls.load(Ordering::SeqCst) > 0);
    assert_eq!(activity.begin(Job::Stack).unwrap_err(), Job::Analysis);
    open(&held);
    wait_until("the analysis ends", || {
        events.all().contains(&AnalyzeEvent::Finished)
    });
    assert!(activity.begin(Job::Stack).is_ok());
}

#[test]
fn the_analysis_waits_while_the_queue_stacks_the_project() {
    let root = TempDir::new();
    let (_, store) = open_store(&root, &night());
    let calls = Arc::new(AtomicUsize::new(0));
    let activity = Activity::new();
    let state = analyze_state(&store, &activity, numbers(), &calls, None);
    activity.set_queue_working(true);
    state.analyze_missing(&Events::default().sink());
    std::thread::sleep(std::time::Duration::from_millis(150));
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert_eq!(state.status().blocked_by, Some("queue"));
}

#[test]
fn the_table_sorts_by_a_measurement_and_a_review_narrows_it() {
    let (root, _, state) = measured_night();
    let by_stars = AnalyzeRequest {
        sort: Some(SortDto {
            key: "stars".into(),
            ascending: false,
        }),
        ..AnalyzeRequest::default()
    };
    let rows = state.rows(&by_stars, 0, 10).unwrap();
    assert_eq!(
        rows.iter()
            .map(|row| row.stars.as_str())
            .collect::<Vec<_>>(),
        ["101", "100", "98", "40"]
    );
    let review = AnalyzeRequest {
        only: Some(vec![url_of(&root, "a1.fits"), url_of(&root, "a2.fits")]),
        ..AnalyzeRequest::default()
    };
    let table = state.table(&review).unwrap();
    assert_eq!((table.count, table.is_review), (2, true));
    assert!(!state.table(&AnalyzeRequest::default()).unwrap().is_review);
}

#[test]
fn the_analysis_marks_the_clouded_frame_and_exclude_all_marked_leaves_it_out() {
    let (root, store, state) = measured_night();
    let all = AnalyzeRequest::default();
    let table = state.table(&all).unwrap();
    assert_eq!(table.to_exclude, 1, "{table:?}");
    let marked = state
        .rows(&all, 0, 10)
        .unwrap()
        .into_iter()
        .find(|row| row.is_marked)
        .expect("a marked frame");
    assert_eq!(marked.file_name, "a3.fits");
    assert!(marked.deviates.stars, "its star count is what stands out");
    assert_eq!(state.exclude_marked(&all).unwrap().changed, 1);
    let excluded = |name: &str| {
        let url = std::path::PathBuf::from(url_of(&root, name));
        store
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .project()
            .is_excluded(&url)
    };
    assert!(excluded("a3.fits") && !excluded("a1.fits"));
    assert_eq!(state.table(&all).unwrap().to_exclude, 0);
    // The edit is the store's own, so Undo takes it back.
    assert!(store.lock().unwrap().as_mut().unwrap().undo());
    assert!(!excluded("a3.fits"));
}

#[test]
fn a_kept_frame_is_not_left_out_by_exclude_all_marked() {
    let (root, _, state) = measured_night();
    let all = AnalyzeRequest::default();
    state.set_kept(&[url_of(&root, "a3.fits")], true).unwrap();
    assert_eq!(state.table(&all).unwrap().to_exclude, 0);
    let menu = state.menu(&[url_of(&root, "a3.fits")], &all).unwrap();
    assert_eq!(
        (menu.keep.len(), menu.unkeep.len()),
        (0, 1),
        "Remove Keep is offered, not Keep Anyway"
    );
    state.exclude_marked(&all).unwrap();
    let rows = state.rows(&all, 0, 10).unwrap();
    assert!(rows.iter().all(|row| !row.is_excluded));
}

#[test]
fn the_reference_is_chosen_and_given_back_to_automatic() {
    let (root, _, state) = measured_night();
    let all = AnalyzeRequest::default();
    let reference = |state: &stack_app_lib::analyze::AnalyzeState| {
        state
            .rows(&AnalyzeRequest::default(), 0, 10)
            .unwrap()
            .into_iter()
            .find_map(|row| row.reference.map(|role| (row.file_name, role)))
    };
    assert_eq!(reference(&state).map(|(_, role)| role), Some("automatic"));
    assert!(
        !state
            .menu(&[url_of(&root, "a2.fits")], &all)
            .unwrap()
            .automatic_reference
    );
    state
        .set_reference(Some(&url_of(&root, "a2.fits")))
        .unwrap();
    assert_eq!(reference(&state), Some(("a2.fits".to_string(), "manual")));
    let status = state.status();
    assert!(
        status.reference_manual
            && status.reference.as_deref() == Some(url_of(&root, "a2.fits").as_str())
    );
    let menu = state.menu(&[url_of(&root, "a1.fits")], &all).unwrap();
    assert!(menu.automatic_reference);
    assert_eq!(menu.use_as_reference.map(|item| item.enabled), Some(true));
    state.set_reference(None).unwrap();
    assert_eq!(reference(&state).map(|(_, role)| role), Some("automatic"));
}

#[test]
fn a_frame_left_out_cannot_become_the_reference_and_the_menu_says_why() {
    let (root, _, state) = measured_night();
    let all = AnalyzeRequest::default();
    state
        .set_excluded(&[url_of(&root, "a1.fits")], true)
        .unwrap();
    let item = state
        .menu(&[url_of(&root, "a1.fits")], &all)
        .unwrap()
        .use_as_reference
        .expect("the item is shown, off");
    assert!(!item.enabled);
    assert!(
        item.reason.contains("left out of the stack"),
        "{}",
        item.reason
    );
    let menu = state.menu(&[url_of(&root, "a1.fits")], &all).unwrap();
    assert!(menu.excludes_all, "the item takes the frame back");
}

#[test]
fn the_chart_plots_the_measured_lights_and_the_limit_line_names_the_frames_beyond_it() {
    let (root, _, state) = measured_night();
    let all = AnalyzeRequest::default();
    let chart = state
        .chart(
            &all,
            &ChartRequest {
                metric: "stars".into(),
                plot_width: 600.0,
            },
        )
        .unwrap();
    assert_eq!(chart.points.len(), 4);
    assert!(chart.higher_is_better);
    assert!(chart.y_min <= 0.0, "stars start at zero");
    assert_eq!(chart.points.iter().filter(|point| point.marked).count(), 1);
    assert!(!chart.labels.is_empty(), "the time axis is labelled");
    assert_eq!(chart.series, vec!["L · 30 s".to_string()]);
    // More stars is better: the frames below the line are the ones beyond it.
    let beyond = state.beyond_limit(&all, "stars", 90.0).unwrap();
    assert_eq!(beyond, vec![url_of(&root, "a3.fits")]);
    assert!(state.beyond_limit(&all, "stars", 10.0).unwrap().is_empty());
    // A frame already left out of the stack is not offered again.
    state
        .set_excluded(&[url_of(&root, "a3.fits")], true)
        .unwrap();
    assert!(state.beyond_limit(&all, "stars", 90.0).unwrap().is_empty());
    let chart = state
        .chart(
            &all,
            &ChartRequest {
                metric: "stars".into(),
                plot_width: 600.0,
            },
        )
        .unwrap();
    assert!(
        chart
            .points
            .iter()
            .any(|point| point.excluded && point.spoken.contains("Excluded"))
    );
}

#[test]
fn a_step_of_the_limit_handle_moves_it_towards_the_better_side() {
    let (_, _, state) = measured_night();
    let all = AnalyzeRequest::default();
    let first = state.stepped_limit(&all, "stars", None, true).unwrap();
    assert!(
        first.is_some_and(|limit| limit > 40.0 && limit < 101.0),
        "{first:?}"
    );
    // Stepping back past the worse end removes the line.
    assert_eq!(
        state.stepped_limit(&all, "stars", first, false).unwrap(),
        None
    );
}

#[test]
fn the_pictures_have_the_sizes_the_window_reads() {
    let root = TempDir::new();
    let (_, store) = open_store(
        &root,
        &[
            (
                "a1.fits",
                Spec {
                    value: 0.1,
                    ..Spec::light().filter("L").night("2026-04-20T22:00:00")
                },
            ),
            (
                "a2.fits",
                Spec {
                    value: 0.3,
                    ..Spec::light().filter("L").night("2026-04-20T22:10:00")
                },
            ),
        ],
    );
    let calls = Arc::new(AtomicUsize::new(0));
    let state = analyze_state(&store, &Activity::new(), numbers(), &calls, None);
    // The stretch groups are made when the status is asked for.
    let status = state.status();
    let preview = state.preview(&url_of(&root, "a1.fits"), true).unwrap();
    assert_eq!(preview.header, vec![8, 6, 8, 6]);
    assert_eq!(preview.rgba.len(), 8 * 6 * 4);
    let thumbnail = state.thumbnail(&url_of(&root, "a1.fits")).unwrap();
    assert_eq!(thumbnail.header[..2], [8, 6]);
    // The second light shares the first one's stretch: the same sky looks brighter than under its own.
    assert_eq!(
        status.stretch_references.get(&url_of(&root, "a2.fits")),
        Some(&url_of(&root, "a1.fits"))
    );
    let shared = state.preview(&url_of(&root, "a2.fits"), true).unwrap();
    let own = state.preview(&url_of(&root, "a2.fits"), false).unwrap();
    assert_ne!(shared.rgba, own.rgba);
    // The first light is its own reference: both stretches are the same.
    assert_eq!(
        state.preview(&url_of(&root, "a1.fits"), true).unwrap().rgba,
        state
            .preview(&url_of(&root, "a1.fits"), false)
            .unwrap()
            .rgba
    );
}

#[test]
fn the_reference_frame_is_not_solved_before_it_is_measured() {
    let (_, _, state) = measured_night();
    let events = Events::default();
    // The fake measurements carry no stars, so there is nothing to solve with.
    state.refresh_field(&events.sink());
    let field = state.field();
    assert_eq!((field.state, field.idle), ("idle", Some("notMeasured")));
    assert!(state.labels(1.0, 800.0, 600.0, None).is_empty());
}
