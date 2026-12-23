//! Port of "The frame analysis in a stack" of Swift's `PipelineTests` and the analysis case of `StackingLogTests` (SIDEREA-254): the
//! Analyze step of a run, the reference taken from the best-scored light, and what the run reports about it. The measurements are
//! injected through the analyzer (a counted, table-driven measurement), the stack runs for real.

mod common;
mod pipeline_support;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use common::TempDir;
use pipeline_support::*;
use stack_core::FrameType;
use stack_io::{FitsWriter, ImageFormatRegistry, ImageWriter};
use stack_stacking::stacking_log_header::StackingLogHeader;
use stack_stacking::stacking_pipeline::{ANALYZE_STEP_NAME, StackedResult, StackingPipeline};
use stack_stacking::stacking_settings::StackingSettings;
use stack_stacking::step::StackingEvent;
use stack_stacking::{
    AnalysisSettings, CancellationFlag, FrameAnalysisOutcome, FrameAnalysisStore, FrameAnalyzer,
    FrameMeasurement, FrameMetrics, StackingSession, StarMark,
};

type Calls = Arc<AtomicUsize>;

/// What a measurement says about a light: the numbers the assessment compares.
fn typical_metrics(stars: usize) -> FrameMetrics {
    FrameMetrics {
        stars,
        fwhm: Some(2.5),
        background: 0.05,
        roundness: Some(1.1),
        signal: Some(4000.0),
    }
}

fn measurement(metrics: FrameMetrics) -> FrameMeasurement {
    FrameMeasurement {
        metrics,
        stars: vec![StarMark {
            x: 1.0,
            y: 2.0,
            fwhm: 2.5,
            elongation: 1.1,
        }],
    }
}

/// An analyzer whose measurements are looked up by file name and counted: `metrics` says everything about a light, `stars` only its
/// star count; a light in neither is typical.
fn analyzer(
    root: &Path,
    stars: &[(&str, usize)],
    metrics: &[(&str, FrameMetrics)],
    calls: &Calls,
) -> FrameAnalyzer {
    let counts: BTreeMap<String, usize> = stars
        .iter()
        .map(|(name, count)| (name.to_string(), *count))
        .collect();
    let table: BTreeMap<String, FrameMetrics> = metrics
        .iter()
        .map(|(name, found)| (name.to_string(), *found))
        .collect();
    let calls = Arc::clone(calls);
    FrameAnalyzer::with_measure(
        FrameAnalysisStore::new(root.join("analysis")),
        2,
        move |path, _| {
            calls.fetch_add(1, Ordering::SeqCst);
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let found = table
                .get(&name)
                .copied()
                .unwrap_or_else(|| typical_metrics(counts.get(&name).copied().unwrap_or(300)));
            Ok(measurement(found))
        },
    )
}

fn plain_analyzer(root: &Path) -> FrameAnalyzer {
    analyzer(root, &[], &[], &Calls::default())
}

fn analysis_settings(analyzer: FrameAnalyzer, session: &StackingSession) -> StackingSettings {
    StackingSettings {
        analysis: Some(AnalysisSettings::new(
            analyzer,
            session
                .frames_of(stack_stacking::FrameGroup::Lights)
                .to_vec(),
            Default::default(),
        )),
        ..no_trails()
    }
}

fn reference_frames(events: &Events) -> Vec<String> {
    events
        .all()
        .into_iter()
        .filter_map(|event| match event {
            StackingEvent::ReferenceChosen { frame, .. } => {
                Some(frame.file_name().unwrap().to_string_lossy().into_owned())
            }
            _ => None,
        })
        .collect()
}

/// Lights of one filter with their own names ("CL0.fits"), pointed as `SHIFTS[index]` says for each index.
fn write_filter_lights(filter: &str, indexes: &[usize], directory: &Path) {
    std::fs::create_dir_all(directory).unwrap();
    let field = stars();
    for &index in indexes {
        let shift = SHIFTS[index];
        let shifted: Vec<SceneStar> = field
            .iter()
            .map(|star| SceneStar {
                x: star.x + shift.0,
                y: star.y + shift.1,
                amplitude: star.amplitude,
            })
            .collect();
        let mut image = mosaic(&shifted, FrameType::Light, 60.0, 10 + index as u64);
        image.metadata.filter = Some(filter.to_string());
        FitsWriter
            .write(&image, &directory.join(format!("{filter}{index}.fits")))
            .unwrap();
    }
}

fn session_of_folder(directory: &Path) -> StackingSession {
    let mut files: Vec<PathBuf> = std::fs::read_dir(directory)
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "fits")
        })
        .collect();
    files.sort();
    session_of(&files)
}

fn two_filter_session(root: &Path) -> StackingSession {
    write_filter_lights("CL", &[0, 1, 2], &root.join("lights"));
    write_filter_lights("DB", &[3, 4], &root.join("lights"));
    session_of_folder(&root.join("lights"))
}

fn run_all(session: &StackingSession, settings: &StackingSettings) -> (Vec<StackedResult>, Events) {
    let events = Events::default();
    let results = StackingPipeline::run(
        session,
        settings,
        Arc::new(ImageFormatRegistry::portable()),
        &CancellationFlag::new(),
        events.sink(),
    )
    .expect("a run");
    (results, events)
}

fn started(events: &Events, name: &str) -> bool {
    events
        .all()
        .iter()
        .any(|event| matches!(event, StackingEvent::StepStarted { step, .. } if step == name))
}

#[test]
fn the_analyze_step_comes_first_and_replaces_find_reference() {
    let root = TempDir::new();
    let session = two_filter_session(root.path());

    let without = StackingPipeline::steps(&session, &no_trails());
    assert!(without.contains(&"Find Reference".to_string()));
    assert!(!without.contains(&ANALYZE_STEP_NAME.to_string()));
    let names = StackingPipeline::steps(
        &session,
        &analysis_settings(plain_analyzer(root.path()), &session),
    );
    assert_eq!(names.first().map(String::as_str), Some(ANALYZE_STEP_NAME));
    assert!(!names.contains(&"Find Reference".to_string()));
    let rest: Vec<String> = without
        .into_iter()
        .filter(|name| name != "Find Reference")
        .collect();
    assert_eq!(&names[1..], rest.as_slice());
}

#[test]
fn a_manual_reference_needs_no_analysis() {
    let root = TempDir::new();
    let session = two_filter_session(root.path());
    let calls = Calls::default();
    let mut settings = analysis_settings(analyzer(root.path(), &[], &[], &calls), &session);
    settings.reference = Some(
        session.frames_of(stack_stacking::FrameGroup::Lights)[0]
            .url
            .clone(),
    );

    assert!(!StackingPipeline::steps(&session, &settings).contains(&ANALYZE_STEP_NAME.to_string()));
    let (_, events) = run_all(&session, &settings);

    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert!(!started(&events, ANALYZE_STEP_NAME));
}

#[test]
fn the_stack_measures_missing_lights_into_the_store_and_reports_the_step() {
    let root = TempDir::new();
    write_lights(4, &root.join("lights"));
    let session = session_of_folder(&root.join("lights"));
    let calls = Calls::default();
    let analyzer = analyzer(root.path(), &[], &[], &calls);

    let (_, events) = perform(&session, &analysis_settings(analyzer.clone(), &session));

    for light in session.frames_of(stack_stacking::FrameGroup::Lights) {
        assert!(analyzer.store().outcome(&light.url, None).is_some());
    }
    assert_eq!(calls.load(Ordering::SeqCst), 4);
    let ours: Vec<StackingEvent> = events
        .all()
        .into_iter()
        .filter(|event| match event {
            StackingEvent::StepStarted { step, .. }
            | StackingEvent::StepFinished { step, .. }
            | StackingEvent::Progress { step, .. } => step == ANALYZE_STEP_NAME,
            _ => false,
        })
        .collect();
    assert_eq!(
        ours.first(),
        Some(&StackingEvent::StepStarted {
            step: ANALYZE_STEP_NAME.to_string(),
            frame_count: 4
        })
    );
    assert_eq!(
        ours.last(),
        Some(&StackingEvent::StepFinished {
            step: ANALYZE_STEP_NAME.to_string(),
            reused: false
        })
    );
    assert!(ours.contains(&StackingEvent::Progress {
        step: ANALYZE_STEP_NAME.to_string(),
        log_name: ANALYZE_STEP_NAME.to_string(),
        completed: 4,
        total: 4
    }));
    // It is the first thing that happens.
    assert_eq!(
        events.all().first(),
        Some(&StackingEvent::StepStarted {
            step: ANALYZE_STEP_NAME.to_string(),
            frame_count: 4
        })
    );
}

#[test]
fn the_reference_is_the_best_scored_light_not_the_weak_one() {
    let root = TempDir::new();
    write_lights(5, &root.join("lights"));
    let session = session_of_folder(&root.join("lights"));

    // The light the alignment would pick by itself is the one the analysis finds almost starless.
    let (_, plain) = perform(&session, &no_trails());
    let weak = reference_frames(&plain).remove(0);
    let best = if weak == "frame3.fits" {
        "frame1.fits"
    } else {
        "frame3.fits"
    };

    let analyzer = analyzer(
        root.path(),
        &[(weak.as_str(), 20), (best, 450)],
        &[],
        &Calls::default(),
    );
    let (_, events) = perform(&session, &analysis_settings(analyzer, &session));

    assert_eq!(reference_frames(&events), [best]);
}

#[test]
fn all_filters_are_aligned_onto_the_best_light_of_the_biggest_filter() {
    let root = TempDir::new();
    let session = two_filter_session(root.path());
    // CL, the bigger set, has three lights; DB's brightest must not matter.
    let analyzer = analyzer(
        root.path(),
        &[("CL1.fits", 450), ("DB3.fits", 900), ("DB4.fits", 900)],
        &[],
        &Calls::default(),
    );

    let (results, events) = run_all(&session, &analysis_settings(analyzer, &session));

    assert_eq!(results.len(), 2);
    assert_eq!(reference_frames(&events), ["CL1.fits", "CL1.fits"]);
    assert!(!started(&events, "Find Reference"));
}

/// The assessments of the stored measurements, as the Analyze step builds them for its table.
fn stored_assessments(
    analyzer: &FrameAnalyzer,
    session: &StackingSession,
) -> BTreeMap<PathBuf, stack_stacking::FrameAssessment> {
    let lights = session.frames_of(stack_stacking::FrameGroup::Lights);
    let urls: Vec<PathBuf> = lights.iter().map(|light| light.url.clone()).collect();
    let mut metrics = BTreeMap::new();
    for (url, outcome) in analyzer.store().outcomes(&urls, None) {
        if let FrameAnalysisOutcome::Measured(measurement) = outcome {
            metrics.insert(url, measurement.metrics);
        }
    }
    stack_stacking::FrameAssessment::assess(lights, &metrics)
}

#[test]
fn the_analyze_step_names_the_reference_the_run_picks_one_filter() {
    let root = TempDir::new();
    write_lights(5, &root.join("lights"));
    let session = session_of_folder(&root.join("lights"));
    let analyzer = analyzer(root.path(), &[("frame2.fits", 450)], &[], &Calls::default());

    let (_, events) = perform(&session, &analysis_settings(analyzer.clone(), &session));

    let shown = StackingPipeline::automatic_reference(
        &session,
        &stored_assessments(&analyzer, &session),
        &Default::default(),
    );
    assert_eq!(reference_frames(&events), ["frame2.fits"]);
    assert_eq!(
        shown.and_then(|url| url
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())),
        Some("frame2.fits".to_string())
    );
}

#[test]
fn the_analyze_step_names_the_reference_the_run_picks_several_filters() {
    let root = TempDir::new();
    let session = two_filter_session(root.path());
    // DB's frames have more stars than CL's best, but CL is the bigger filter.
    let analyzer = analyzer(
        root.path(),
        &[("CL1.fits", 450), ("DB3.fits", 900), ("DB4.fits", 900)],
        &[],
        &Calls::default(),
    );

    let (_, events) = run_all(&session, &analysis_settings(analyzer.clone(), &session));

    let shown = StackingPipeline::automatic_reference(
        &session,
        &stored_assessments(&analyzer, &session),
        &Default::default(),
    );
    assert_eq!(reference_frames(&events), ["CL1.fits", "CL1.fits"]);
    assert_eq!(
        shown.and_then(|url| url
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())),
        Some("CL1.fits".to_string())
    );
}

#[test]
fn an_already_analysed_project_reuses_the_measurements() {
    let root = TempDir::new();
    write_lights(4, &root.join("lights"));
    let session = session_of_folder(&root.join("lights"));
    let calls = Calls::default();
    let analyzer = analyzer(root.path(), &[], &[], &calls);
    for light in session.frames_of(stack_stacking::FrameGroup::Lights) {
        analyzer
            .store()
            .save(
                &FrameAnalysisOutcome::Measured(measurement(typical_metrics(300))),
                &light.url,
                None,
            )
            .unwrap();
    }

    let (_, events) = perform(&session, &analysis_settings(analyzer, &session));

    assert_eq!(calls.load(Ordering::SeqCst), 0);
    let all = events.all();
    assert!(all.contains(&StackingEvent::StepStarted {
        step: ANALYZE_STEP_NAME.to_string(),
        frame_count: 4
    }));
    assert!(all.contains(&StackingEvent::StepFinished {
        step: ANALYZE_STEP_NAME.to_string(),
        reused: true
    }));
    assert!(!all.contains(&StackingEvent::StepFinished {
        step: ANALYZE_STEP_NAME.to_string(),
        reused: false
    }));
}

#[test]
fn lights_without_any_measurement_fall_back_to_the_alignments_own_choice() {
    let root = TempDir::new();
    let session = two_filter_session(root.path());
    // Every read fails: nothing is assessed, so the old automatic reference step runs after all.
    let broken =
        FrameAnalyzer::with_measure(FrameAnalysisStore::new(root.join("analysis")), 2, |_, _| {
            Err("no frames".to_string())
        });

    let (results, events) = run_all(&session, &analysis_settings(broken, &session));

    assert_eq!(results.len(), 2);
    assert!(started(&events, "Find Reference"));
    assert!(
        events
            .messages()
            .iter()
            .any(|text| text.contains("No light could be assessed"))
    );
}

#[test]
fn the_steps_announced_with_an_analysis_are_the_ones_that_report_progress() {
    for stored in [false, true] {
        let root = TempDir::new();
        let session = two_filter_session(root.path());
        let analyzer = plain_analyzer(root.path());
        if stored {
            for light in session.frames_of(stack_stacking::FrameGroup::Lights) {
                analyzer
                    .store()
                    .save(
                        &FrameAnalysisOutcome::Measured(measurement(typical_metrics(300))),
                        &light.url,
                        None,
                    )
                    .unwrap();
            }
        }
        let settings = analysis_settings(analyzer, &session);

        let (_, events) = run_all(&session, &settings);

        assert_eq!(
            events.reported_steps(),
            StackingPipeline::steps(&session, &settings),
            "stored = {stored}"
        );
        // The row of the step and the ring are read from the progress: it has to end at the number of lights the step announced.
        let announced: Vec<usize> = events
            .all()
            .into_iter()
            .filter_map(|event| match event {
                StackingEvent::StepStarted { step, frame_count } if step == ANALYZE_STEP_NAME => {
                    Some(frame_count)
                }
                _ => None,
            })
            .collect();
        let last = events
            .all()
            .into_iter()
            .filter_map(|event| match event {
                StackingEvent::Progress {
                    step,
                    completed,
                    total,
                    ..
                } if step == ANALYZE_STEP_NAME => Some((completed, total)),
                _ => None,
            })
            .next_back();
        assert_eq!(announced, [5], "stored = {stored}");
        assert_eq!(last, Some((5, 5)), "stored = {stored}");
    }
}

#[test]
fn a_lone_light_of_another_exposure_time_does_not_become_the_reference() {
    let root = TempDir::new();
    let directory = root.join("lights");
    write_lights(4, &directory);
    // One light of 30 s next to four of 60 s: alone in its group it is never marked and, with nothing to be compared with, scores 1.
    let shift = SHIFTS[4];
    let shifted: Vec<SceneStar> = stars()
        .iter()
        .map(|star| SceneStar {
            x: star.x + shift.0,
            y: star.y + shift.1,
            amplitude: star.amplitude,
        })
        .collect();
    let lone = mosaic(&shifted, FrameType::Light, 30.0, 99);
    FitsWriter
        .write(&lone, &directory.join("lone.fits"))
        .unwrap();
    let session = session_of_folder(&directory);

    // Every 60 s light is a little oval, so its score is below 1 (1.5 times the stars of the median, over 1.25); the lone light is
    // hopeless in absolute terms but would beat all of them if scores were compared across the groups.
    let oval = |stars: usize| FrameMetrics {
        stars,
        fwhm: Some(2.5),
        background: 0.05,
        roundness: Some(1.25),
        signal: Some(4000.0),
    };
    let metrics = [
        ("frame0.fits", oval(300)),
        ("frame1.fits", oval(300)),
        ("frame2.fits", oval(330)),
        ("frame3.fits", oval(300)),
        (
            "lone.fits",
            FrameMetrics {
                stars: 5,
                fwhm: Some(9.0),
                background: 0.05,
                roundness: None,
                signal: Some(100.0),
            },
        ),
    ];
    let analyzer = analyzer(root.path(), &[], &metrics, &Calls::default());
    let (_, events) = perform(&session, &analysis_settings(analyzer, &session));

    assert_eq!(reference_frames(&events), ["frame2.fits"]);
}

#[test]
fn a_filter_with_two_lights_still_gets_its_reference_from_the_analysis() {
    let root = TempDir::new();
    write_lights(2, &root.join("lights"));
    let session = session_of_folder(&root.join("lights"));
    // Too few lights to mark one, but the scores exist and decide: the light the alignment would take is the weak one.
    let (_, plain) = perform(&session, &no_trails());
    let weak = reference_frames(&plain).remove(0);
    let best = if weak == "frame0.fits" {
        "frame1.fits"
    } else {
        "frame0.fits"
    };

    let analyzer = analyzer(
        root.path(),
        &[(weak.as_str(), 20), (best, 450)],
        &[],
        &Calls::default(),
    );
    let (_, events) = perform(&session, &analysis_settings(analyzer, &session));

    assert_eq!(reference_frames(&events), [best]);
}

#[test]
fn the_reference_finds_its_working_file_when_an_earlier_light_was_dropped() {
    let root = TempDir::new();
    let lights = write_lights(5, &root.join("lights"));
    // The first light has a readable header but no pixel data: the calibration drops it, so the working files are one fewer than the
    // lights.
    let data = std::fs::read(&lights[0]).unwrap();
    std::fs::write(&lights[0], &data[..2880]).unwrap();
    let session = session_of_folder(&root.join("lights"));
    assert_eq!(
        session.frames_of(stack_stacking::FrameGroup::Lights).len(),
        5
    );

    let analyzer = analyzer(root.path(), &[("frame3.fits", 450)], &[], &Calls::default());
    let (_, events) = perform(&session, &analysis_settings(analyzer, &session));

    assert!(
        events
            .skipped()
            .iter()
            .any(|(frame, _)| { frame.file_name().is_some_and(|name| name == "frame0.fits") })
    );
    assert_eq!(reference_frames(&events), ["frame3.fits"]);
}

#[test]
fn the_header_says_the_reference_comes_from_the_analysis() {
    let reference = |settings: &StackingSettings| -> Option<String> {
        StackingLogHeader::new(&StackingSession::new(), settings, None, None)
            .settings
            .into_iter()
            .find(|entry| entry.label == "Reference frame")
            .map(|entry| entry.value)
    };
    let root = TempDir::new();
    let analysis = || {
        Some(AnalysisSettings::new(
            plain_analyzer(root.path()),
            Vec::new(),
            Default::default(),
        ))
    };

    assert_eq!(
        reference(&StackingSettings {
            analysis: analysis(),
            ..StackingSettings::default()
        })
        .as_deref(),
        Some(
            "chosen by the frame analysis (falls back to the alignment's own choice when no light could be assessed)"
        )
    );
    assert_eq!(
        reference(&StackingSettings::default()).as_deref(),
        Some("chosen automatically")
    );
    // A frame the user chose beats the analysis.
    assert_eq!(
        reference(&StackingSettings {
            reference: Some("/a/light_001.fits".into()),
            analysis: analysis(),
            ..StackingSettings::default()
        })
        .as_deref(),
        Some("light_001.fits")
    );
}

#[test]
fn the_analyze_step_is_first_also_when_masters_are_built() {
    let root = TempDir::new();
    let session = night_session(root.path());
    let settings = analysis_settings(plain_analyzer(root.path()), &session);

    let announced = StackingPipeline::steps(&session, &settings);
    let (_, events) = perform(&session, &settings);

    // The masters, the calibration, the debayer, the alignment and the integration come after it, as the run reports them.
    assert_eq!(
        announced.first().map(String::as_str),
        Some(ANALYZE_STEP_NAME)
    );
    assert_eq!(announced.len(), 8);
    assert_eq!(events.reported_steps(), announced);
}
