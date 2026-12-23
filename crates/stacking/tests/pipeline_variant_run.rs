//! Port of Swift's `StackVariantRunTests` (SIDEREA-159, SIDEREA-225) as far as the Rust run reaches: a run that stacks variants, on tiny
//! synthetic frames. Two nights of lights of one filter; the flats of night A fit the lights, the flats of night B have the opposite
//! gradient. A variant that calibrates the lights of night A with the flats of night B therefore gives a result with another sky
//! gradient than the project's own assignment.
//!
//! The frame report's record next to each result is read back (SIDEREA-254): which variant a result is of, which results belong
//! together, the lights of a variant's report and the library master a variant names. Not ported: `aMosaicRunRefusesVariants` (in
//! `mosaic_pipeline.rs`). The discarding of other variants' results is in `results_save.rs`.

mod common;
mod pipeline_support;

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use common::TempDir;
use pipeline_support::{Events, SceneRandom, no_trails};
use stack_core::{FrameType, ImageBuffer, ImageMetadata, StarDetector};
use stack_io::{FitsReader, FitsWriter, ImageFormatRegistry, ImageReader, ImageWriter};
use stack_stacking::cancellation::CancellationFlag;
use stack_stacking::project_cache::ProjectCache;
use stack_stacking::project_results::ProjectResults;
use stack_stacking::project_stack_run::{Configuration, ProjectStackRun, RunResult};
use stack_stacking::report::record::Status;
use stack_stacking::stack_basis::{BasisCalibration, StackRunEvents};
use stack_stacking::stack_variant::{StackVariant, StackVariantRun, VariantChoice, VariantSlot};
use stack_stacking::stacking_pipeline::{StackedResult, StackingPipeline};
use stack_stacking::stacking_settings::StackingSettings;
use stack_stacking::step::StackingEvent;
use stack_stacking::{
    AnalysisSettings, CaptureScope, FrameAnalysisStore, FrameAnalyzer, FrameGroup,
    FrameMeasurement, FrameMetrics, FrameProject, MasterKind, MasterLibrary, NoBookmarks,
    ProjectFolder, StackingSession, StarMark, UnrecognizedFrames,
};

const WIDTH: usize = 96;
const HEIGHT: usize = 72;
const NIGHT_A: &str = "night-2026-04-20";
const NIGHT_B: &str = "night-2026-04-21";
const SHIFTS: [(f64, f64); 6] = [
    (0.0, 0.0),
    (2.5, -1.5),
    (-3.0, 2.0),
    (1.0, 3.5),
    (-2.0, -2.5),
    (3.0, 1.0),
];
/// The tilt of the optical train, which a flat that fits removes.
const VIGNETTE: f32 = 0.4;

fn tilt(gradient: f32, x: usize) -> f32 {
    1.0 + gradient * (x as f32 / WIDTH as f32 - 0.5)
}

fn frame(
    frame_type: FrameType,
    date_obs: &str,
    shift: (f64, f64),
    gradient: f32,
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
            pixels[y * WIDTH + x] = if frame_type == FrameType::Light {
                let mut value = 0.1f32;
                for (star_x, star_y, amplitude) in &stars {
                    let dx = x as f64 - (star_x + shift.0);
                    let dy = y as f64 - (star_y + shift.1);
                    if dx.abs() < 8.0 && dy.abs() < 8.0 {
                        value +=
                            amplitude * (-(dx * dx + dy * dy) / (2.0 * 1.5 * 1.5)).exp() as f32;
                    }
                }
                value * tilt(gradient, x) + 0.02 * (random.next() - 0.5) as f32
            } else {
                0.5 * tilt(gradient, x)
            };
        }
    }
    ImageBuffer::new(WIDTH, HEIGHT, 1, pixels)
        .unwrap()
        .with_metadata(ImageMetadata {
            exposure_time: Some(if frame_type == FrameType::Light {
                60.0
            } else {
                1.0
            }),
            frame_type: Some(frame_type),
            filter: Some("CL".to_string()),
            date_obs: Some(date_obs.to_string()),
            ..ImageMetadata::default()
        })
}

/// The sky's left-to-right tilt of a result: the median of its left and right columns away from the stars.
fn sky_tilt(image: &ImageBuffer) -> f32 {
    let median = |columns: std::ops::Range<usize>| {
        let mut values = Vec::new();
        for y in 10..(image.height() - 10) {
            for x in columns.clone() {
                values.push(image.pixels()[y * image.width() + x]);
            }
        }
        values.sort_by(f32::total_cmp);
        values[values.len() / 2]
    };
    let left = median(8..(WIDTH / 4));
    let right = median((3 * WIDTH / 4)..(WIDTH - 8));
    (right - left) / ((left + right) / 2.0)
}

/// Whether the stars the detector finds in both images are at the same places, to half a pixel: the stacks lie on each other.
fn same_stars(lhs: &ImageBuffer, rhs: &ImageBuffer) -> bool {
    let detector = StarDetector {
        max_stars: 12,
        ..StarDetector::default()
    };
    let (a, b) = (detector.detect(lhs), detector.detect(rhs));
    a.len() >= 6
        && a.iter().take(6).all(|star| {
            b.iter()
                .any(|other| (other.x - star.x).abs() < 0.5 && (other.y - star.y).abs() < 0.5)
        })
}

/// How many of the six brightest stars of `lhs` the detector also finds in `rhs`, to half a pixel. A variant whose flats do not fit
/// has a gradient of its own that can push the faintest of the six out of the detector's list.
fn shared_stars(lhs: &ImageBuffer, rhs: &ImageBuffer) -> usize {
    let detector = StarDetector {
        max_stars: 12,
        ..StarDetector::default()
    };
    let (a, b) = (detector.detect(lhs), detector.detect(rhs));
    a.iter()
        .take(6)
        .filter(|star| {
            b.iter()
                .any(|other| (other.x - star.x).abs() < 0.5 && (other.y - star.y).abs() < 0.5)
        })
        .count()
}

fn flat_of_a() -> VariantSlot {
    VariantSlot::new(MasterKind::Flat, Some("CL"), Some(NIGHT_A))
}

/// How many lights went into a result (`NCOMBINE`).
fn combined(image: &ImageBuffer) -> i64 {
    image
        .metadata
        .header_cards
        .get("NCOMBINE")
        .and_then(|text| text.trim().parse().ok())
        .unwrap_or(-1)
}

fn variant(
    name: &str,
    stacks: bool,
    choices: Vec<(VariantSlot, VariantChoice)>,
    light_sessions: Option<BTreeSet<String>>,
) -> StackVariant {
    StackVariant::from_parts(
        stack_stacking::stack_variant::Uuid::generate(),
        name,
        stacks,
        choices,
        light_sessions,
    )
}

fn night_b_flats(stacks: bool, name: &str) -> StackVariant {
    variant(
        name,
        stacks,
        vec![(
            flat_of_a(),
            VariantChoice::Frames {
                session: Some(NIGHT_B.to_string()),
                label: None,
            },
        )],
        None,
    )
}

/// The two nights in `root/frames`; the project, with the flats assigned to their night, and `variants`, in `root/Project`.
fn project(root: &std::path::Path, variants: Vec<StackVariant>) -> ProjectFolder {
    let directory = root.join("frames");
    std::fs::create_dir_all(&directory).unwrap();
    let mut urls: Vec<PathBuf> = Vec::new();
    let mut flats_of_a = BTreeSet::new();
    let mut flats_of_b = BTreeSet::new();
    let mut write = |image: &ImageBuffer, name: &str| -> PathBuf {
        let path = directory.join(name);
        FitsWriter.write(image, &path).unwrap();
        urls.push(path.clone());
        path
    };
    for index in 0..3 {
        write(
            &frame(
                FrameType::Light,
                &format!("2026-04-20T22:0{index}:00"),
                SHIFTS[index],
                VIGNETTE,
                10 + index as u64,
            ),
            &format!("light-a{index}.fits"),
        );
        write(
            &frame(
                FrameType::Light,
                &format!("2026-04-21T22:0{index}:00"),
                SHIFTS[3 + index],
                VIGNETTE,
                20 + index as u64,
            ),
            &format!("light-b{index}.fits"),
        );
    }
    for index in 0..2 {
        flats_of_a.insert(write(
            &frame(
                FrameType::Flat,
                &format!("2026-04-20T18:00:0{index}"),
                (0.0, 0.0),
                VIGNETTE,
                40 + index as u64,
            ),
            &format!("flat-a{index}.fits"),
        ));
        flats_of_b.insert(write(
            &frame(
                FrameType::Flat,
                &format!("2026-04-21T18:00:0{index}"),
                (0.0, 0.0),
                -VIGNETTE,
                50 + index as u64,
            ),
            &format!("flat-b{index}.fits"),
        ));
    }
    let mut project = FrameProject::new("Variants");
    project.merge(&StackingSession::scan(
        &urls,
        &Default::default(),
        UnrecognizedFrames::Unsorted,
        &ImageFormatRegistry::portable(),
    ));
    project.assign(&flats_of_a, &CaptureScope::session(NIGHT_A));
    project.assign(&flats_of_b, &CaptureScope::session(NIGHT_B));
    project.variants = variants;
    let folder = ProjectFolder::new(root.join("Project"));
    project.write(&folder, &NoBookmarks).unwrap();
    folder
}

fn opened(folder: &ProjectFolder) -> FrameProject {
    FrameProject::open(folder, &NoBookmarks, &stack_stacking::time::Zone::utc()).unwrap()
}

type EventLog = Arc<Mutex<Vec<StackingEvent>>>;

fn run(folder: &ProjectFolder, events: &EventLog) -> RunResult {
    run_with(folder, events, &Configuration::default())
}

fn run_with(folder: &ProjectFolder, events: &EventLog, configuration: &Configuration) -> RunResult {
    let sink = Arc::clone(events);
    ProjectStackRun::run(
        folder,
        &NoBookmarks,
        configuration,
        &CancellationFlag::new(),
        move |event| sink.lock().unwrap().push(event),
        |_, _| {},
    )
    .expect("a run")
}

fn finished_steps(events: &EventLog, containing: &str) -> Vec<bool> {
    events
        .lock()
        .unwrap()
        .iter()
        .filter_map(|event| match event {
            StackingEvent::StepFinished { step, reused } if step.contains(containing) => {
                Some(*reused)
            }
            _ => None,
        })
        .collect()
}

fn messages(events: &EventLog) -> Vec<String> {
    events
        .lock()
        .unwrap()
        .iter()
        .filter_map(|event| match event {
            StackingEvent::Message(text) => Some(text.english().to_string()),
            _ => None,
        })
        .collect()
}

fn file_names(result: &RunResult) -> Vec<String> {
    result
        .result_files
        .iter()
        .map(|file| file.file_name().unwrap().to_string_lossy().into_owned())
        .collect()
}

fn cache_entries(folder: &ProjectFolder) -> Vec<String> {
    // The Rust run keeps its steps below `stack-rust`, apart from the Swift cache.
    std::fs::read_dir(folder.cache_url().join(ProjectCache::STACK_FOLDER_NAME))
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect()
}

fn read(path: &std::path::Path) -> ImageBuffer {
    FitsReader.read(path).unwrap()
}

#[test]
fn a_project_run_stacks_the_variant_along_with_the_project_and_saves_both_under_their_names() {
    let root = TempDir::new();
    let night_b = night_b_flats(true, "Night B flats");
    let folder = project(root.path(), vec![night_b.clone()]);

    let result = run(&folder, &EventLog::default());

    // The project's own stack first, then the variant's.
    assert_eq!(result.result_files.len(), 2);
    let names = file_names(&result);
    assert!(!names[0].contains("Night-B-flats"));
    assert!(names[1].starts_with("Variants-Night-B-flats-") && names[1].ends_with("Z.fits"));
    // Each with the record next to it, which tells the variant a result is of.
    assert_eq!(result.report_files.len(), 2);
    assert!(result.report_files.iter().all(|file| file.exists()));
    let results = ProjectResults::new(folder.results_url());
    let files: Vec<_> = result
        .result_files
        .iter()
        .map(|file| results.file_at(file))
        .collect();
    assert_eq!(results.variant_of(&files[0]), None);
    assert_eq!(results.variant_of(&files[1]), Some(night_b.info()));

    // Another gradient of the sky, the same stars at the same pixels (every variant aligns onto the project's reference).
    let own = read(&result.result_files[0]);
    let other = read(&result.result_files[1]);
    assert!((sky_tilt(&own) - sky_tilt(&other)).abs() > 0.03);
    assert_eq!((own.width(), own.height()), (other.width(), other.height()));
    assert!(same_stars(&own, &other));

    // The cache holds both: the steps of the project, and the calibration, debayer-less alignment and trail removal of the variant.
    let cache = cache_entries(&folder);
    let tag = night_b.tag();
    assert!(cache.contains(&"align".to_string()) && cache.contains(&format!("align-{tag}")));
    let calibrations = |tagged: bool| {
        cache
            .iter()
            .filter(|name| name.starts_with("calibrate") && name.ends_with(&tag) == tagged)
            .count()
    };
    assert_eq!(calibrations(true), 1);
    assert_eq!(calibrations(false), 2);
    // The master flat of night B is one step, built once and reused by the variant.
    let flats: Vec<&String> = cache
        .iter()
        .filter(|name| name.starts_with("master-flat"))
        .collect();
    assert_eq!(flats.len(), 2);
    assert!(!flats.iter().any(|name| name.ends_with(&tag)));
}

#[test]
fn a_variant_that_is_switched_off_changes_nothing_about_the_run() {
    let root = TempDir::new();
    let folder = project(root.path(), vec![night_b_flats(false, "Night B flats")]);

    let result = run(&folder, &EventLog::default());

    assert_eq!(result.result_files.len(), 1);
    assert!(
        !cache_entries(&folder)
            .iter()
            .any(|name| name.contains("-v") && name.starts_with("align"))
    );
}

#[test]
fn a_variant_that_changes_nothing_makes_no_result() {
    let root = TempDir::new();
    // The flat of night A is what the project assigns anyway.
    let same = variant(
        "Same",
        true,
        vec![(
            flat_of_a(),
            VariantChoice::Frames {
                session: Some(NIGHT_A.to_string()),
                label: None,
            },
        )],
        None,
    );
    let folder = project(root.path(), vec![same]);

    let result = run(&folder, &EventLog::default());

    assert_eq!(result.result_files.len(), 1);
}

#[test]
fn a_second_run_reuses_the_steps_of_the_variant_and_renaming_it_keeps_them() {
    let root = TempDir::new();
    let folder = project(root.path(), vec![night_b_flats(true, "Night B flats")]);
    let first = EventLog::default();
    run(&folder, &first);
    assert_eq!(finished_steps(&first, "Align"), [false, false]);

    // The same variant under another name: its steps are named after it on the screen, but its folders and cache keys are the same.
    let mut reopened = opened(&folder);
    reopened.variants[0].name = "Renamed".to_string();
    reopened.write(&folder, &NoBookmarks).unwrap();
    let second = EventLog::default();
    let result = run(&folder, &second);

    assert_eq!(finished_steps(&second, "Align"), [true, true]);
    assert!(
        finished_steps(&second, "Calibrate Lights")
            .iter()
            .all(|reused| *reused)
    );
    assert!(
        finished_steps(&second, "Master Flat")
            .iter()
            .all(|reused| *reused)
    );
    assert!(
        file_names(&result)
            .iter()
            .any(|name| name.starts_with("Variants-Renamed-"))
    );
}

#[test]
fn the_master_the_project_and_the_variant_share_is_built_and_announced_once() {
    let root = TempDir::new();
    let folder = project(root.path(), vec![night_b_flats(true, "Night B flats")]);
    let events = EventLog::default();

    run(&folder, &events);

    // The flat of night B: built for the lights of night B and used by the variant's night A from the same folder; the variant does not
    // announce the project's step a second time.
    let log = events.lock().unwrap().clone();
    let night_b: Vec<bool> = log
        .iter()
        .filter_map(|event| match event {
            StackingEvent::StepFinished { step, reused }
                if step.starts_with("Master Flat") && step.contains("2026-04-21") =>
            {
                Some(*reused)
            }
            _ => None,
        })
        .collect();
    assert_eq!(night_b, [false]);
    let started = |prefix: &str, containing: &str| {
        log.iter()
            .filter(|event| {
                matches!(event, StackingEvent::StepStarted { step, .. }
                    if step.starts_with(prefix) && step.contains(containing))
            })
            .count()
    };
    assert_eq!(started("Master Flat", "2026-04-21"), 1);
    // The calibration of night B the variant leaves as it is is not announced again either: one "Calibrate Lights" per group of the
    // project, one more for the group the variant changes.
    assert_eq!(started("Calibrate Lights", ""), 3);
}

#[test]
fn a_variants_master_that_is_gone_is_said_in_the_log_and_leaves_the_projects_calibration() {
    let root = TempDir::new();
    let gone = variant(
        "Library flat",
        true,
        vec![(flat_of_a(), VariantChoice::Master("lib-gone".to_string()))],
        None,
    );
    let folder = project(root.path(), vec![gone]);
    let events = EventLog::default();

    let result = run(&folder, &events);

    assert_eq!(result.result_files.len(), 1);
    assert!(
        messages(&events)
            .iter()
            .any(|text| text.contains("Library flat") && text.contains("nothing found"))
    );
}

#[test]
fn the_log_names_the_variants_and_their_stacks() {
    let root = TempDir::new();
    let folder = project(root.path(), vec![night_b_flats(true, "Night B flats")]);

    let result = run(&folder, &EventLog::default());

    let log = std::fs::read_to_string(result.log_file.as_ref().expect("a log")).unwrap();
    assert!(log.contains("Variant Night B flats"));
    assert!(log.contains("variant Night B flats"));
}

#[test]
fn the_variants_record_and_the_comparison_tell_which_results_belong_together() {
    let root = TempDir::new();
    let folder = project(root.path(), vec![night_b_flats(true, "Night B flats")]);

    let result = run(&folder, &EventLog::default());

    let results = ProjectResults::new(folder.results_url());
    let files: Vec<_> = result
        .result_files
        .iter()
        .map(|file| results.file_at(file))
        .collect();
    let record = results.report(&files[1]).unwrap().expect("a record");
    assert_eq!(
        record.variant.as_ref().map(|variant| variant.name.as_str()),
        Some("Night B flats")
    );
    assert!(record.run_id.is_some());
    assert_eq!(
        results.report(&files[0]).unwrap().expect("a record").run_id,
        record.run_id
    );
    // The comparison lists the project's result first, from either file.
    for file in &files {
        let compared: Vec<_> = results
            .comparison_of(file)
            .into_iter()
            .map(|result| result.file.path)
            .collect();
        assert_eq!(
            compared,
            files
                .iter()
                .map(|file| file.path.clone())
                .collect::<Vec<_>>()
        );
    }
    let names: Vec<Option<String>> = results
        .comparison_of(&files[1])
        .into_iter()
        .map(|result| result.variant.map(|variant| variant.name))
        .collect();
    assert_eq!(names, [None, Some("Night B flats".to_string())]);
    assert!(results.has_comparison(&files[0]));
    // Discarding after adopting the variant takes no other variant's result here, and never the project's own stack.
    assert!(results.other_variant_results(&files[1]).is_empty());
}

#[test]
fn a_finished_master_of_a_variant_is_named_in_its_report_and_not_in_the_projects() {
    let root = TempDir::new();
    let mut master = ImageBuffer::filled(WIDTH, HEIGHT, 1, 0.5)
        .unwrap()
        .with_metadata(ImageMetadata {
            exposure_time: Some(1.0),
            frame_type: Some(FrameType::Flat),
            filter: Some("CL".to_string()),
            ..ImageMetadata::default()
        });
    master
        .metadata
        .header_cards
        .insert("MASTER".to_string(), "T".to_string());
    let file = root.path().join("flat.fits");
    FitsWriter.write(&master, &file).unwrap();
    let library = MasterLibrary::new(root.path().join("lib"));
    let entry = library.add(&file, Some("My library flat")).unwrap();
    let variant = variant(
        "Library flat",
        true,
        vec![(flat_of_a(), VariantChoice::Master(entry.id.clone()))],
        None,
    );
    let folder = project(root.path(), vec![variant]);
    let configuration = Configuration {
        master_library_folder: Some(root.path().join("lib")),
        ..Configuration::default()
    };

    let result = run_with(&folder, &EventLog::default(), &configuration);

    assert_eq!(result.result_files.len(), 2);
    let results = ProjectResults::new(folder.results_url());
    let record = |index: usize| {
        results
            .report(&results.file_at(&result.result_files[index]))
            .unwrap()
            .expect("a record")
    };
    let (own, theirs) = (record(0), record(1));
    assert!(own.masters.is_empty());
    assert_eq!(
        theirs
            .masters
            .iter()
            .map(|master| master.name.as_str())
            .collect::<Vec<_>>(),
        ["My library flat"]
    );
    assert_eq!(theirs.masters[0].origin.as_deref(), Some("library"));
}

// MARK: Reports and failures of a variant's pass

fn project_session(root: &std::path::Path) -> (FrameProject, StackingSession) {
    let folder = project(root, Vec::new());
    let project = opened(&folder);
    let session = project.stacked_session();
    (project, session)
}

fn count_events(events: &Events) -> [usize; 3] {
    let all = events.all();
    let count =
        |matches: fn(&StackingEvent) -> bool| all.iter().filter(|event| matches(event)).count();
    [
        count(|event| matches!(event, StackingEvent::Aligned(_))),
        count(|event| matches!(event, StackingEvent::StarsDetected { .. })),
        count(|event| matches!(event, StackingEvent::ReferenceChosen { .. })),
    ]
}

fn pipeline_run(
    session: &StackingSession,
    settings: &StackingSettings,
    events: &Events,
) -> Vec<StackedResult> {
    StackingPipeline::run(
        session,
        settings,
        Arc::new(ImageFormatRegistry::portable()),
        &CancellationFlag::new(),
        events.sink(),
    )
    .expect("a run")
}

#[test]
fn a_variants_alignment_is_not_passed_on_to_the_runs_events_but_kept_for_its_own_report() {
    let root = TempDir::new();
    let (_, session) = project_session(root.path());
    let mut plain = no_trails();
    let plain_events = Events::default();
    pipeline_run(&session, &plain, &plain_events);
    plain.variants = vec![StackVariantRun::new(night_b_flats(true, "Night B flats"))];
    let events = Events::default();

    let results = pipeline_run(&session, &plain, &events);

    // What the run reports about the alignment is the project's alone, as if no variant had been stacked.
    assert_eq!(count_events(&events), count_events(&plain_events));
    assert_eq!(count_events(&events)[0], 6);
    // The variant's own pass has its alignment of the six lights, for the report of its result.
    assert!(results[0].pass_events.is_none());
    let own = results[1].pass_events.as_ref().expect("the pass's events");
    assert_eq!(own.0.alignments().frames().len(), 6);
    // The run's own record holds the project's alignment, not the variant's.
    let recorder = StackRunEvents::new();
    for event in events.all() {
        recorder.record(&event);
    }
    assert_eq!(recorder.alignments().frames().len(), 6);
    assert_ne!(recorder.alignments(), own.0.alignments());
    // `alignments_for` hands the project's result the run's alignment and the variant's result its own (Swift: `alignments(for:)`).
    assert_eq!(recorder.alignments_for(&results[0]), recorder.alignments());
    assert_eq!(recorder.alignments_for(&results[1]).frames().len(), 6);
    assert_ne!(recorder.alignments_for(&results[1]), recorder.alignments());
    assert_eq!(recorder.alignments_for(&results[1]), own.0.alignments());
}

#[test]
fn a_variant_that_fails_is_left_out_and_the_others_are_still_stacked() {
    let root = TempDir::new();
    let (_, session) = project_session(root.path());
    let good = night_b_flats(true, "Night B flats");
    let broken = variant(
        "Broken master",
        false,
        vec![(flat_of_a(), VariantChoice::Master("broken".to_string()))],
        None,
    );
    let garbage = root.path().join("garbage.fits");
    std::fs::write(&garbage, b"not a fits file").unwrap();
    let mut settings = no_trails();
    let mut broken_run = StackVariantRun::new(broken);
    broken_run.masters.insert(flat_of_a(), garbage);
    settings.variants = vec![broken_run, StackVariantRun::new(good.clone())];
    let events = Events::default();

    let results = pipeline_run(&session, &settings, &events);

    let ids: Vec<Option<_>> = results
        .iter()
        .map(|result| result.variant.as_ref().map(|info| info.id.clone()))
        .collect();
    assert_eq!(ids, [None, Some(good.id.clone())]);
    assert!(
        events
            .messages()
            .iter()
            .any(|text| text.contains("Broken master could not be stacked"))
    );
}

// MARK: The pipeline itself

#[test]
fn the_pipeline_returns_the_projects_stacks_first_and_tags_those_of_the_variants() {
    let root = TempDir::new();
    let (_, session) = project_session(root.path());
    let night_b = night_b_flats(true, "Night B flats");
    let mut settings = no_trails();
    settings.variants = vec![StackVariantRun::new(night_b.clone())];
    let events = Events::default();

    let results = pipeline_run(&session, &settings, &events);

    let ids: Vec<Option<_>> = results
        .iter()
        .map(|result| result.variant.as_ref().map(|info| info.id.clone()))
        .collect();
    assert_eq!(ids, [None, Some(night_b.id.clone())]);
    let counts: Vec<usize> = results.iter().map(StackedResult::frame_count).collect();
    assert_eq!(counts, [6, 6]);
    // The basis of each result lists what went into it: the flats of night B in the variant's stack, for the lights of night A.
    let flat_of = |result: &StackedResult| -> Option<Vec<PathBuf>> {
        let basis = result.basis.as_ref()?;
        let group = basis
            .groups
            .iter()
            .find(|group| group.session.as_deref() == Some(NIGHT_A))?;
        match &group.flat {
            BasisCalibration::Frames(_, urls) => Some(urls.clone()),
            _ => None,
        }
    };
    let first_name = |result: &StackedResult| {
        flat_of(result)
            .and_then(|urls| urls.first().cloned())
            .map(|url| url.file_name().unwrap().to_string_lossy().into_owned())
    };
    assert!(first_name(&results[0]).is_some_and(|name| name.starts_with("flat-a")));
    assert!(first_name(&results[1]).is_some_and(|name| name.starts_with("flat-b")));
    // The steps the run announced beforehand are the ones it reported.
    let announced: BTreeSet<String> = StackingPipeline::steps(&session, &settings)
        .into_iter()
        .collect();
    let progress: BTreeSet<String> = events.reported_steps().into_iter().collect();
    assert!(progress.is_subset(&announced));
    assert!(announced.iter().any(|name| name.ends_with("Night B flats")));
}

// MARK: Variants of sessions (SIDEREA-225)

#[test]
fn one_variant_per_session_makes_a_stack_per_night_next_to_the_combined_stack_and_shares_the_calibration()
 {
    let root = TempDir::new();
    let folder = project(root.path(), Vec::new());
    let mut reopened = opened(&folder);
    let added = reopened.add_variants_per_session();
    reopened.write(&folder, &NoBookmarks).unwrap();

    let result = run(&folder, &EventLog::default());

    // The project's own stack of both nights first, then one per night, saved under the names of their variants.
    assert_eq!(result.result_files.len(), 3);
    assert_eq!(result.report_files.len(), 3);
    assert!(result.report_files.iter().all(|file| file.exists()));
    let names = file_names(&result);
    assert!(!names[0].contains("Only"));
    assert!(names[1].starts_with("Variants-Only-20-Apr-2026-"));
    assert!(names[2].starts_with("Variants-Only-21-Apr-2026-"));
    let images: Vec<ImageBuffer> = result.result_files.iter().map(|file| read(file)).collect();
    let counts: Vec<i64> = images.iter().map(combined).collect();
    assert_eq!(counts, [6, 3, 3]);
    // Every stack lies on the project's: the variants of a night align onto the frame the combined stack aligned onto.
    assert!(same_stars(&images[0], &images[1]) && same_stars(&images[0], &images[2]));
    // Night A has the flats that fit its lights, night B those of the opposite gradient.
    assert!((sky_tilt(&images[1]) - sky_tilt(&images[2])).abs() > 0.03);

    // The calibration of each night is the project's step: two calibrations and two master flats in all, none of them tagged.
    let cache = cache_entries(&folder);
    assert_eq!(
        cache
            .iter()
            .filter(|name| name.starts_with("calibrate"))
            .count(),
        2
    );
    assert_eq!(
        cache
            .iter()
            .filter(|name| name.starts_with("master-flat"))
            .count(),
        2
    );
    for variant in &added {
        let tag = variant.tag();
        assert!(cache.contains(&format!("align-{tag}")));
        assert!(
            !cache
                .iter()
                .any(|name| name.starts_with("calibrate") && name.ends_with(&tag))
        );
    }
    // The second run reuses everything, the variants' alignments included.
    let again = EventLog::default();
    run(&folder, &again);
    let aligns = finished_steps(&again, "Align");
    assert!(aligns.iter().all(|reused| *reused) && aligns.len() == 3);
}

#[test]
fn the_frame_report_of_a_variant_of_one_night_lists_that_nights_lights_and_the_combined_one_all() {
    let root = TempDir::new();
    let folder = project(root.path(), Vec::new());
    let mut reopened = opened(&folder);
    reopened.add_variants_per_session();
    reopened.write(&folder, &NoBookmarks).unwrap();

    let result = run(&folder, &EventLog::default());

    let results = ProjectResults::new(folder.results_url());
    let record_of = |index: usize| {
        results
            .report(&results.file_at(&result.result_files[index]))
            .unwrap()
            .expect("a record")
    };
    let lights = |index: usize| -> Vec<String> {
        let mut names: Vec<String> = record_of(index)
            .files
            .iter()
            .filter(|file| {
                file.group == FrameGroup::Lights
                    && matches!(file.status, Status::Used | Status::Reference)
            })
            .map(|file| file.name.clone())
            .collect();
        names.sort();
        names
    };
    assert_eq!(result.result_files.len(), 3);
    assert_eq!(lights(0).len(), 6);
    assert_eq!(
        lights(1),
        ["light-a0.fits", "light-a1.fits", "light-a2.fits"]
    );
    assert_eq!(
        lights(2),
        ["light-b0.fits", "light-b1.fits", "light-b2.fits"]
    );
    let record = record_of(1);
    assert_eq!(
        record.variant.as_ref().map(|variant| variant.name.as_str()),
        Some("Only 20 Apr 2026")
    );
    assert_eq!(
        record
            .assignments
            .iter()
            .map(|assignment| assignment.light_count)
            .collect::<Vec<_>>(),
        [3]
    );
}

#[test]
fn a_variant_stacks_a_night_the_project_leaves_out_with_the_calibration_that_nights_lights_would_take()
 {
    let root = TempDir::new();
    let folder = project(root.path(), Vec::new());
    let mut reopened = opened(&folder);
    reopened.set_session_excluded(NIGHT_B, true);
    let only_b = variant(
        "Night B",
        true,
        Vec::new(),
        Some(BTreeSet::from([NIGHT_B.to_string()])),
    );
    let only_a = variant(
        "Night A",
        true,
        Vec::new(),
        Some(BTreeSet::from([NIGHT_A.to_string()])),
    );
    reopened.variants = vec![only_b, only_a];
    reopened.write(&folder, &NoBookmarks).unwrap();

    let result = run(&folder, &EventLog::default());

    // The project stacks night A alone; the variant of night A is the project's own stack again (nothing to stack twice).
    assert_eq!(result.result_files.len(), 2);
    let images: Vec<ImageBuffer> = result.result_files.iter().map(|file| read(file)).collect();
    let counts: Vec<i64> = images.iter().map(combined).collect();
    assert_eq!(counts, [3, 3]);
    assert!(file_names(&result)[1].starts_with("Variants-Night-B-"));
    // Night B's lights are calibrated with night B's flats (opposite gradient), and lie on the project's stack.
    assert!((sky_tilt(&images[0]) - sky_tilt(&images[1])).abs() > 0.03);
    assert!(same_stars(&images[0], &images[1]));
    // The report of the variant lists night B's lights as stacked, although the project leaves their session out.
    let results = ProjectResults::new(folder.results_url());
    let record = results
        .report(&results.file_at(&result.result_files[1]))
        .unwrap()
        .expect("a record");
    let mut lights: Vec<&str> = record
        .files
        .iter()
        .filter(|file| file.group == FrameGroup::Lights && file.status != Status::ExcludedBySession)
        .map(|file| file.name.as_str())
        .collect();
    lights.sort_unstable();
    assert_eq!(lights, ["light-b0.fits", "light-b1.fits", "light-b2.fits"]);
    let mut flats: Vec<&str> = record
        .files
        .iter()
        .filter(|file| file.group == FrameGroup::Flats)
        .map(|file| file.name.as_str())
        .collect();
    flats.sort_unstable();
    assert_eq!(flats, ["flat-b0.fits", "flat-b1.fits"]);
}

#[test]
fn every_variant_aligns_onto_the_projects_reference_also_when_its_session_is_left_out() {
    let root = TempDir::new();
    let folder = project(root.path(), Vec::new());
    let mut reopened = opened(&folder);
    reopened.add_variants_per_session();
    // The user's choice: the reference lies in night A, so the variant of night B has none of its own.
    let reference = reopened
        .session
        .frames_of(FrameGroup::Lights)
        .iter()
        .map(|frame| frame.url.clone())
        .find(|url| url.file_name().is_some_and(|name| name == "light-a1.fits"))
        .expect("a light");
    reopened.stack_settings.reference = Some(reference);
    reopened.write(&folder, &NoBookmarks).unwrap();
    let events = EventLog::default();

    let result = run(&folder, &events);

    assert_eq!(result.result_files.len(), 3);
    let images: Vec<ImageBuffer> = result.result_files.iter().map(|file| read(file)).collect();
    let counts: Vec<i64> = images.iter().map(combined).collect();
    assert_eq!(counts, [6, 3, 3]);
    assert!(same_stars(&images[0], &images[1]) && same_stars(&images[0], &images[2]));
    // The reference is only the target of the variant of night B: nothing was said about skipping it.
    assert!(
        !messages(&events)
            .iter()
            .any(|text| text.contains("reference frame was skipped"))
    );
}

#[test]
fn a_reference_the_pipeline_picked_itself_is_the_target_of_a_variant_that_leaves_its_session_out() {
    let root = TempDir::new();
    let (reopened, session) = project_session(root.path());
    let only_a = variant(
        "Only A",
        true,
        Vec::new(),
        Some(BTreeSet::from([NIGHT_A.to_string()])),
    );
    let only_b = variant(
        "Only B",
        true,
        Vec::new(),
        Some(BTreeSet::from([NIGHT_B.to_string()])),
    );
    let mut settings = no_trails();
    settings.variants = vec![
        reopened.variant_run(&only_a, Default::default()),
        reopened.variant_run(&only_b, Default::default()),
    ];
    let events = Events::default();

    // No analysis and no chosen reference: the project's alignment picks its own frame by its stars, in one of the nights.
    let results = pipeline_run(&session, &settings, &events);

    let ids: Vec<Option<_>> = results
        .iter()
        .map(|result| result.variant.as_ref().map(|info| info.id.clone()))
        .collect();
    assert_eq!(
        ids,
        [None, Some(only_a.id.clone()), Some(only_b.id.clone())]
    );
    let counts: Vec<usize> = results.iter().map(StackedResult::frame_count).collect();
    assert_eq!(counts, [6, 3, 3]);
    // Whichever night holds the reference, the other variant is aligned onto it: the three stacks lie on each other.
    assert!(same_stars(results[0].image(), results[1].image()));
    assert!(same_stars(results[0].image(), results[2].image()));
    assert!(
        !events
            .messages()
            .iter()
            .any(|text| text.contains("reference frame was skipped"))
    );
    // Each variant has its own basis: the lights of its night.
    let sessions = |result: &StackedResult| -> Vec<Option<String>> {
        result
            .basis
            .as_ref()
            .map(|basis| {
                basis
                    .groups
                    .iter()
                    .map(|group| group.session.clone())
                    .collect()
            })
            .unwrap_or_default()
    };
    assert_eq!(sessions(&results[1]), [Some(NIGHT_A.to_string())]);
    assert_eq!(sessions(&results[2]), [Some(NIGHT_B.to_string())]);
}

#[test]
fn with_a_frame_analysis_every_variant_aligns_onto_the_reference_the_analysis_chose() {
    let root = TempDir::new();
    let (_, session) = project_session(root.path());
    // The analysis likes the lights of night B best: light-b1 has the most stars, the reference of the combined stack.
    let analyzer = FrameAnalyzer::with_measure(
        FrameAnalysisStore::new(root.path().join("analysis")),
        2,
        |path, _| {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            Ok(FrameMeasurement {
                metrics: FrameMetrics {
                    stars: if name == "light-b1.fits" { 400 } else { 300 },
                    fwhm: Some(2.5),
                    background: 0.05,
                    roundness: Some(1.1),
                    signal: Some(4000.0),
                },
                stars: vec![StarMark {
                    x: 1.0,
                    y: 2.0,
                    fwhm: 2.5,
                    elongation: 1.1,
                }],
            })
        },
    );
    let only_a = variant(
        "Only A",
        true,
        Vec::new(),
        Some(BTreeSet::from([NIGHT_A.to_string()])),
    );
    let mut settings = no_trails();
    settings.analysis = Some(AnalysisSettings::new(
        analyzer,
        session.frames_of(FrameGroup::Lights).to_vec(),
        BTreeSet::new(),
    ));
    settings.variants = vec![StackVariantRun::new(night_b_flats(true, "Night B flats"))];
    let (reopened, _) = project_session(root.path());
    settings
        .variants
        .push(reopened.variant_run(&only_a, Default::default()));
    let events = Events::default();

    let results = pipeline_run(&session, &settings, &events);

    assert_eq!(results.len(), 3);
    let chosen: Vec<String> = events
        .all()
        .into_iter()
        .filter_map(|event| match event {
            StackingEvent::ReferenceChosen { frame, .. } => {
                Some(frame.file_name().unwrap().to_string_lossy().into_owned())
            }
            _ => None,
        })
        .collect();
    assert_eq!(chosen, ["light-b1.fits"]);
    // The variant of night A has no such light of its own and is aligned onto the project's file of it: the stacks lie on each other.
    assert!(shared_stars(results[0].image(), results[1].image()) >= 5);
    assert!(shared_stars(results[0].image(), results[2].image()) >= 5);
    assert!(
        !events
            .messages()
            .iter()
            .any(|text| text.contains("reference frame was skipped"))
    );
}
