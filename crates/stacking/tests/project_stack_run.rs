//! Port of Swift's `ProjectStackRunTests` (SIDEREA-247, SIDEREA-254): stacking a project folder without a window, with the frame
//! analysis, the frame report's record next to each result and the mosaic that is not ready. A mosaic that is ready is in
//! `project_stack_run_mosaic.rs`. `StackQueueEstimate.lightCount` of the Swift `check...` test is in `queue_estimate.rs`.

mod common;
mod pipeline_support;
mod results_support;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use common::TempDir;
use pipeline_support::{HEIGHT, SHIFTS, SceneRandom, WIDTH};
use stack_core::{FrameType, ImageBuffer, ImageMetadata};
use stack_io::{FitsReader, FitsWriter, ImageFormatRegistry, ImageReader, ImageWriter};
use stack_stacking::cancellation::CancellationFlag;
use stack_stacking::project_stack_run::{
    Configuration, Failure, Preflight, ProjectRunError, ProjectStackRun,
};
use stack_stacking::step::StackingEvent;
use stack_stacking::{
    FrameProject, FrameProjectFileError, NoBookmarks, ProjectFolder, StackStartBlocker,
    StackingSession, UnrecognizedFrames,
};

fn frame(
    frame_type: FrameType,
    exposure: f64,
    date_obs: &str,
    shift: (f64, f64),
    seed: u64,
) -> ImageBuffer {
    let mut star_random = SceneRandom(3);
    let stars: Vec<(f64, f64, f32)> = (0..16)
        .map(|_| {
            (
                12.0 + star_random.next() * (WIDTH - 24) as f64,
                12.0 + star_random.next() * (HEIGHT - 24) as f64,
                (0.2 + 0.5 * star_random.next()) as f32,
            )
        })
        .collect();
    let mut random = SceneRandom(seed);
    let mut pixels = vec![0f32; WIDTH * HEIGHT];
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let mut signal: f32 = if frame_type == FrameType::Light {
                0.12
            } else {
                0.0
            };
            if frame_type == FrameType::Light {
                for (star_x, star_y, amplitude) in &stars {
                    let dx = x as f64 - (star_x + shift.0);
                    let dy = y as f64 - (star_y + shift.1);
                    if dx.abs() < 8.0 && dy.abs() < 8.0 {
                        signal +=
                            amplitude * (-(dx * dx + dy * dy) / (2.0 * 1.5 * 1.5)).exp() as f32;
                    }
                }
            }
            pixels[y * WIDTH + x] = 0.06 + signal + 0.02 * (random.next() - 0.5) as f32;
        }
    }
    let metadata = ImageMetadata {
        exposure_time: Some(exposure),
        frame_type: Some(frame_type),
        date_obs: Some(date_obs.to_string()),
        ..ImageMetadata::default()
    };
    ImageBuffer::new(WIDTH, HEIGHT, 1, pixels)
        .unwrap()
        .with_metadata(metadata)
}

/// Writes the frames below `root/frames` and the project into `root/Project`.
fn project(
    root: &std::path::Path,
    lights: usize,
    excluded_lights: usize,
    darks: usize,
) -> ProjectFolder {
    project_in_mode(root, lights, excluded_lights, darks, false)
}

fn project_in_mode(
    root: &std::path::Path,
    lights: usize,
    excluded_lights: usize,
    darks: usize,
    mosaic: bool,
) -> ProjectFolder {
    let directory = root.join("frames");
    std::fs::create_dir_all(&directory).unwrap();
    let mut urls: Vec<PathBuf> = Vec::new();
    let mut write = |image: &ImageBuffer, name: &str| {
        let path = directory.join(name);
        FitsWriter.write(image, &path).unwrap();
        urls.push(path);
    };
    for index in 0..(lights + excluded_lights) {
        write(
            &frame(
                FrameType::Light,
                60.0,
                &format!("2026-04-20T22:0{index}:00"),
                SHIFTS[index % SHIFTS.len()],
                10 + index as u64,
            ),
            &format!("light-{index}.fits"),
        );
    }
    for index in 0..darks {
        write(
            &frame(
                FrameType::Dark,
                60.0,
                &format!("2026-04-20T18:00:0{index}"),
                (0.0, 0.0),
                30 + index as u64,
            ),
            &format!("dark-{index}.fits"),
        );
    }
    let mut project = FrameProject::new("Queue Test");
    project.stack_settings.mosaic = mosaic;
    let scan = StackingSession::scan(
        &urls,
        &Default::default(),
        UnrecognizedFrames::Unsorted,
        &ImageFormatRegistry::portable(),
    );
    project.merge(&scan);
    let lights_only: Vec<&PathBuf> = urls
        .iter()
        .filter(|url| {
            url.file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("light-"))
        })
        .collect();
    project.excluded = lights_only
        .iter()
        .rev()
        .take(excluded_lights)
        .map(|url| (*url).clone())
        .collect();
    let folder = ProjectFolder::new(root.join("Project"));
    project.write(&folder, &NoBookmarks).unwrap();
    folder
}

fn run(
    folder: &ProjectFolder,
    flag: &CancellationFlag,
) -> Result<stack_stacking::project_stack_run::RunResult, ProjectRunError> {
    ProjectStackRun::run(
        folder,
        &NoBookmarks,
        &Configuration::default(),
        flag,
        |_| {},
        |_, _| {},
    )
}

#[test]
fn stacks_a_project_folder_and_saves_the_result_and_the_log() {
    let root = TempDir::new();
    let folder = project(root.path(), 4, 0, 2);
    let events: Arc<Mutex<Vec<StackingEvent>>> = Arc::default();
    let progress: Arc<Mutex<Vec<f64>>> = Arc::default();
    let (events_sink, progress_sink) = (Arc::clone(&events), Arc::clone(&progress));

    let result = ProjectStackRun::run(
        &folder,
        &NoBookmarks,
        &Configuration::default(),
        &CancellationFlag::new(),
        move |event| events_sink.lock().unwrap().push(event),
        move |fraction, _| progress_sink.lock().unwrap().push(fraction),
    )
    .expect("a run");

    let result_file = result.result_files.first().expect("a result");
    assert!(result.result_files.len() == 1 && !result.is_masters_only && result.light_count == 4);
    assert_eq!(
        result_file.parent().unwrap().canonicalize().unwrap(),
        folder.results_url().canonicalize().unwrap()
    );
    let stacked = FitsReader.read(result_file).unwrap();
    assert_eq!((stacked.width(), stacked.height()), (WIDTH, HEIGHT));
    // The record next to the result is what the frame report is made from.
    let report_file = result.report_files.first().expect("a record");
    assert!(report_file.exists() && report_file.to_string_lossy().ends_with(".frames.json"));
    let log = std::fs::read_to_string(result.log_file.as_ref().expect("a log")).unwrap();
    assert!(
        log.contains("SIDEREA STACKING LOG") && !log.contains("Run in progress"),
        "{log}"
    );
    assert!(result.duration_seconds >= 0.0);
    assert_eq!(result.project.name, "Queue Test");
    // The same files the project's own listing shows.
    let listed: Vec<String> =
        stack_stacking::project_results::ProjectResults::new(folder.results_url())
            .files()
            .iter()
            .map(|file| file.file_name())
            .collect();
    assert_eq!(
        listed,
        [result_file
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned()]
    );
    // The events of the steps reached the host, and the bar moved up to the end.
    assert!(
        events
            .lock()
            .unwrap()
            .iter()
            .any(|event| matches!(event, StackingEvent::StepStarted { .. }))
    );
    let fractions = progress.lock().unwrap().clone();
    assert!(
        fractions.iter().any(|fraction| *fraction > 0.0) && fractions.last() == Some(&1.0),
        "{fractions:?}"
    );
    assert!(
        fractions.windows(2).all(|pair| pair[0] <= pair[1]),
        "{fractions:?}"
    );
}

#[test]
fn the_steps_keep_their_files_in_a_folder_of_their_own_next_to_the_swift_cache() {
    let root = TempDir::new();
    let folder = project(root.path(), 4, 0, 2);
    run(&folder, &CancellationFlag::new()).expect("a run");

    let cache = folder.cache_url();
    // The Swift app caches its steps in `cache/stack`; the Rust app must never read or overwrite that.
    assert_eq!(
        stack_stacking::project_cache::ProjectCache::new(&cache).stack_url(),
        cache.join("stack-rust")
    );
    assert!(cache.join("stack-rust").is_dir());
    assert!(!cache.join("stack").exists());
}

#[test]
fn a_folder_that_is_no_project_fails_with_the_message_of_opening_it() {
    let root = TempDir::new();
    let error = run(&ProjectFolder::new(root.path()), &CancellationFlag::new()).unwrap_err();
    assert!(
        matches!(
            error,
            ProjectRunError::Open(FrameProjectFileError::NotAProjectFolder)
        ),
        "{error}"
    );
}

#[test]
fn a_project_with_nothing_to_stack_says_so() {
    let root = TempDir::new();
    let folder = project(root.path(), 0, 0, 0);
    let error = run(&folder, &CancellationFlag::new()).unwrap_err();
    match error {
        ProjectRunError::Failure(Failure::CannotStart(message)) => {
            assert_eq!(message, StackStartBlocker::NothingToStack.message());
        }
        other => panic!("{other}"),
    }
}

#[test]
fn a_run_cancelled_while_it_works_returns_cancelled_saves_nothing_and_concludes_the_log() {
    let root = TempDir::new();
    let folder = project(root.path(), 4, 0, 2);
    let flag = CancellationFlag::new();
    let trigger = flag.clone();

    // The first step that starts is as good a moment as any to cancel from.
    let error = ProjectStackRun::run(
        &folder,
        &NoBookmarks,
        &Configuration::default(),
        &flag,
        move |event| {
            if matches!(event, StackingEvent::StepStarted { .. }) {
                trigger.cancel();
            }
        },
        |_, _| {},
    )
    .unwrap_err();

    assert!(error.is_cancelled(), "{error}");
    assert!(
        stack_stacking::project_results::ProjectResults::new(folder.results_url())
            .files()
            .is_empty()
    );
    let logs: Vec<PathBuf> = std::fs::read_dir(folder.logs_url())
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .collect();
    let text = std::fs::read_to_string(logs.first().expect("a log")).unwrap();
    assert!(
        text.to_lowercase().contains("cancelled") && !text.contains("Run in progress"),
        "{text}"
    );
}

#[test]
fn a_cancelled_run_tells_the_host_cancelled_and_then_finished_and_never_failed() {
    use stack_stacking::project_stack_run::Update;

    let root = TempDir::new();
    let folder = project(root.path(), 4, 0, 2);
    let flag = CancellationFlag::new();
    let trigger = flag.clone();
    let inputs =
        ProjectStackRun::prepare(&folder, &NoBookmarks, &Configuration::default()).expect("inputs");
    let kinds: Arc<Mutex<Vec<&'static str>>> = Arc::default();
    let recorded = Arc::clone(&kinds);

    let error = ProjectStackRun::perform(
        &inputs,
        stack_stacking::project_results::current_moment(),
        &flag,
        Arc::new(move |update| {
            let kind = match &update {
                Update::Event(StackingEvent::StepStarted { .. }) => {
                    trigger.cancel();
                    return;
                }
                Update::Cancelled => "cancelled",
                Update::Failed { .. } => "failed",
                Update::Finished => "finished",
                _ => return,
            };
            recorded.lock().unwrap().push(kind);
        }),
    )
    .unwrap_err();

    assert!(error.is_cancelled(), "{error}");
    assert_eq!(*kinds.lock().unwrap(), ["cancelled", "finished"]);
}

#[test]
fn check_counts_the_lights_a_stack_would_use() {
    let root = TempDir::new();
    let folder = project(root.path(), 3, 2, 2);

    let preflight =
        ProjectStackRun::check(&folder, &NoBookmarks, &Configuration::default()).unwrap();

    assert_eq!(
        preflight,
        Preflight {
            light_count: 3,
            is_masters_only: false
        }
    );
}

#[test]
fn a_mosaic_whose_tiles_are_not_solved_fails_before_anything_is_stacked_and_points_to_the_analyze_step()
 {
    let root = TempDir::new();
    let folder = project_in_mode(root.path(), 4, 0, 2, true);

    let error = run(&folder, &CancellationFlag::new()).unwrap_err();

    let message = error.to_string();
    assert!(
        matches!(error, ProjectRunError::Failure(Failure::MosaicNotReady(_))),
        "{message}"
    );
    assert!(
        message.contains("never plate solves") && message.contains("Analyze"),
        "{message}"
    );
    assert!(
        stack_stacking::project_results::ProjectResults::new(folder.results_url())
            .files()
            .is_empty()
    );
    // Nothing was started, so there is no log of a run either.
    assert!(std::fs::read_dir(folder.logs_url()).is_ok_and(|mut logs| logs.next().is_none()));
}

#[test]
fn the_record_next_to_the_result_tells_what_went_into_the_stack() {
    use stack_stacking::FrameGroup;
    use stack_stacking::project_results::ProjectResults;
    use stack_stacking::report::record::Status;

    let root = TempDir::new();
    let folder = project(root.path(), 4, 0, 2);

    let result = run(&folder, &CancellationFlag::new()).expect("a run");

    let results = ProjectResults::new(folder.results_url());
    let file = results.file_at(&result.result_files[0]);
    assert_eq!(
        result.report_files,
        [ProjectResults::report_path(&file.path)]
    );
    let record = results.report(&file).unwrap().expect("a record");
    assert_eq!(record.project_name, "Queue Test");
    assert_eq!(record.result_file, file.file_name());
    // No variants, so no run id to tell stacks together; no mosaic, so no tiles.
    assert!(record.run_id.is_none() && record.variant.is_none() && record.tiles.is_none());
    // The calibration matrix of the start is in it.
    assert!(record.matrix.is_some());
    let lights: Vec<_> = record
        .files
        .iter()
        .filter(|file| file.group == FrameGroup::Lights)
        .collect();
    assert_eq!(lights.len(), 4);
    assert!(
        lights
            .iter()
            .all(|light| matches!(light.status, Status::Used | Status::Reference))
    );
    assert_eq!(
        lights
            .iter()
            .filter(|light| light.status == Status::Reference)
            .count(),
        1
    );
    // The run's Analyze step measured the lights into the project's stores, and the record carries what it stored.
    assert!(
        lights
            .iter()
            .all(|light| light.stars.is_some() && light.fwhm.is_some())
    );
    assert!(record.reference_file.is_some());
    let darks = record
        .files
        .iter()
        .filter(|file| file.group == FrameGroup::Darks)
        .count();
    assert_eq!(darks, 2);
    // Deleting the result takes its record along.
    results.delete(&file).unwrap();
    assert!(!ProjectResults::report_path(&file.path).exists());
}

#[test]
fn a_run_of_a_project_folder_starts_with_the_analyze_step_and_keeps_the_measurements_in_the_project()
 {
    let root = TempDir::new();
    let folder = project(root.path(), 4, 0, 2);
    let events: Arc<Mutex<Vec<StackingEvent>>> = Arc::default();
    let sink = Arc::clone(&events);

    ProjectStackRun::run(
        &folder,
        &NoBookmarks,
        &Configuration::default(),
        &CancellationFlag::new(),
        move |event| sink.lock().unwrap().push(event),
        |_, _| {},
    )
    .expect("a run");

    let steps: Vec<String> = events
        .lock()
        .unwrap()
        .iter()
        .filter_map(|event| match event {
            StackingEvent::StepStarted { step, .. } => Some(step.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        steps.first().map(String::as_str),
        Some("Analyze"),
        "{steps:?}"
    );
    // One stored measurement per light: the next run, and the report of this one, read them. The store keys a record by the path
    // text, so the paths are built like the project's (`project_in_mode`): `join("a/b")` would mix the separators on Windows.
    let stored = folder.analysis().lights_with_record(
        &(0..4)
            .map(|index| {
                root.path()
                    .join("frames")
                    .join(format!("light-{index}.fits"))
            })
            .collect::<Vec<_>>(),
    );
    assert_eq!(stored.len(), 4);
}

#[test]
fn the_settings_of_a_run_carry_the_analysis_of_the_project_when_it_has_an_analyzer() {
    use stack_stacking::mosaic::settings::MosaicLimits;
    use stack_stacking::{FrameAnalysisStore, FrameAnalyzer};
    use std::collections::BTreeMap;

    let root = TempDir::new();
    let folder = project(root.path(), 4, 1, 2);
    let mut opened =
        FrameProject::open(&folder, &NoBookmarks, &stack_stacking::time::Zone::utc()).unwrap();
    let kept = root.path().join("frames/light-0.fits");
    opened.kept.insert(kept.clone());

    let with = ProjectStackRun::settings(
        &opened,
        Some(&folder),
        None,
        &BTreeMap::new(),
        Some(FrameAnalyzer::new(FrameAnalysisStore::new(
            root.path().join("analysis"),
        ))),
        None,
        MosaicLimits::default(),
    );
    let without = ProjectStackRun::settings(
        &opened,
        Some(&folder),
        None,
        &BTreeMap::new(),
        None,
        None,
        MosaicLimits::default(),
    );

    // All lights of the project, the excluded one too: the medians of a group count every measured light.
    let analysis = with.analysis.expect("an analysis");
    assert_eq!(analysis.lights.len(), 5);
    assert_eq!(analysis.kept, [kept].into());
    assert!(without.analysis.is_none());
}

#[test]
fn a_mosaic_project_makes_no_rejection_map_and_takes_the_layout_and_limits_it_is_given() {
    use stack_stacking::mosaic::settings::MosaicLimits;
    use stack_stacking::mosaic::tile_layout::TileLayout;
    use std::collections::BTreeMap;

    let root = TempDir::new();
    let folder = project(root.path(), 4, 0, 0);
    let mut opened =
        FrameProject::open(&folder, &NoBookmarks, &stack_stacking::time::Zone::utc()).unwrap();
    opened.stack_settings.makes_rejection_map = true;
    let layout = TileLayout {
        tiles: Vec::new(),
        tile_of: BTreeMap::new(),
        source: BTreeMap::new(),
        unplaced: Vec::new(),
        proposed: Vec::new(),
        radius_degrees: 0.1,
    };
    let limits = MosaicLimits::with_result_bytes(1_200_000);
    let settings = |project: &FrameProject, layout: Option<&TileLayout>| {
        ProjectStackRun::settings(project, None, None, &BTreeMap::new(), None, layout, limits)
    };

    // A plain project keeps its rejection map and ignores a layout.
    let plain = settings(&opened, Some(&layout));
    assert!(plain.makes_rejection_map && plain.mosaic.is_none());

    opened.stack_settings.mosaic = true;
    let without_layout = settings(&opened, None);
    assert!(!without_layout.makes_rejection_map && without_layout.mosaic.is_none());
    let mosaic = settings(&opened, Some(&layout)).mosaic.expect("a mosaic");
    assert_eq!(mosaic.limits, limits);
    assert_eq!(mosaic.layout.radius_degrees, 0.1);
}

#[test]
fn the_settings_of_a_run_carry_the_variants_that_are_switched_on_and_none_for_a_mosaic() {
    use stack_stacking::mosaic::settings::MosaicLimits;
    use stack_stacking::stack_variant::{StackVariant, VariantChoice};
    use std::collections::BTreeMap;

    let mut project = results_support::two_nights(&["CL"]);
    let off = StackVariant::from_parts(
        results_support::variant_id(),
        "Off",
        false,
        [(results_support::dark_of_a(), VariantChoice::None)],
        None,
    );
    project.variants = vec![
        results_support::variant(
            "On",
            [(results_support::flat_cl_of_a(), VariantChoice::None)],
        ),
        off,
    ];
    let settings = |project: &FrameProject| {
        ProjectStackRun::settings(
            project,
            None,
            None,
            &BTreeMap::new(),
            None,
            None,
            MosaicLimits::default(),
        )
    };

    let names: Vec<String> = settings(&project)
        .variants
        .iter()
        .map(|run| run.variant.name.clone())
        .collect();
    assert_eq!(names, ["On"]);

    project.stack_settings.mosaic = true;
    assert!(settings(&project).variants.is_empty());
}
