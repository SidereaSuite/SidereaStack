//! Port of `TrailRemovalTests` (`TrailRemovalStep` on its own; the pipeline tests of `TrailRemovalPipelineTests` belong to
//! `StackingPipeline`): the step blanks the trails no other frame has, reports every frame, counts its progress over both passes and
//! takes part in the cache.

mod trail_support;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use stack_core::ImageBuffer;
use stack_io::{FitsReader, ImageFormatRegistry, ImageReader};
use stack_stacking::cancellation::CancellationFlag;
use stack_stacking::error::StackingError;
use stack_stacking::step::{
    StackingContext, StackingEvent, StackingRun, StackingStep, StepVariant,
};
use stack_stacking::trail_detection::{Trail, TrailDetector, TrailSegment};
use stack_stacking::trail_removal_step::TrailRemovalStep;
use trail_support::{Night, Streak, bright};

struct TempFolder(PathBuf);

impl TempFolder {
    fn new() -> TempFolder {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "siderea-trail-tests-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).expect("a temporary folder");
        TempFolder(path)
    }

    fn join(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// What a run reported.
#[derive(Clone, Default)]
struct Events(Arc<Mutex<Vec<StackingEvent>>>);

impl Events {
    fn add(&self, event: StackingEvent) {
        self.0.lock().unwrap().push(event);
    }

    fn all(&self) -> Vec<StackingEvent> {
        self.0.lock().unwrap().clone()
    }

    /// `(trails, pixels)` of every frame the trail removal reported, by frame name.
    fn trails(&self) -> BTreeMap<String, (usize, usize)> {
        self.all()
            .into_iter()
            .filter_map(|event| match event {
                StackingEvent::TrailsMasked {
                    frame,
                    count,
                    pixels,
                    ..
                } => Some((name_of(&frame), (count, pixels))),
                _ => None,
            })
            .collect()
    }

    /// How many lines the trail removal left alone, by frame name.
    fn left_alone(&self) -> BTreeMap<String, usize> {
        self.all()
            .into_iter()
            .filter_map(|event| match event {
                StackingEvent::TrailsMasked {
                    frame, left_alone, ..
                } => Some((name_of(&frame), left_alone)),
                _ => None,
            })
            .collect()
    }

    /// The files reported as skipped, as `folder/name`.
    fn skipped(&self) -> Vec<String> {
        self.all()
            .into_iter()
            .filter_map(|event| match event {
                StackingEvent::Skipped { frame, .. } => Some(format!(
                    "{}/{}",
                    frame
                        .parent()
                        .and_then(Path::file_name)
                        .unwrap()
                        .to_string_lossy(),
                    name_of(&frame)
                )),
                _ => None,
            })
            .collect()
    }

    /// `(completed, total)` of every progress report of a step, in the order they came.
    fn progress(&self, name: &str) -> Vec<(usize, usize)> {
        self.all()
            .into_iter()
            .filter_map(|event| match event {
                StackingEvent::Progress {
                    step,
                    completed,
                    total,
                    ..
                } if step == name => Some((completed, total)),
                _ => None,
            })
            .collect()
    }

    fn messages(&self) -> Vec<String> {
        self.all()
            .into_iter()
            .filter_map(|event| match event {
                StackingEvent::Message(text) => Some(text.english().to_string()),
                _ => None,
            })
            .collect()
    }

    /// `name:reused` of every step that finished.
    fn finished(&self) -> Vec<String> {
        self.all()
            .into_iter()
            .filter_map(|event| match event {
                StackingEvent::StepFinished { step, reused } => Some(format!("{step}:{reused}")),
                _ => None,
            })
            .collect()
    }
}

fn name_of(path: &Path) -> String {
    path.file_name().unwrap().to_string_lossy().into_owned()
}

fn context(cache: &Path, events: &Events) -> StackingContext {
    let events = events.clone();
    StackingContext::new(cache, Arc::new(ImageFormatRegistry::portable()))
        .with_report(move |event| events.add(event))
}

/// The step through the cache, like a run does it.
fn run_step(
    detector: TrailDetector,
    frames: &[PathBuf],
    cache: &Path,
    events: &Events,
) -> Result<Vec<PathBuf>, StackingError> {
    let step = TrailRemovalStep {
        detector,
        ..TrailRemovalStep::default()
    };
    context(cache, events).cached_files(&step, frames)
}

fn read(path: &Path) -> ImageBuffer {
    FitsReader.read(path).expect("a FITS file")
}

fn is_blank(image: &ImageBuffer, x: usize, y: usize) -> bool {
    image.pixels()[y * image.width() + x].is_nan()
}

fn satellite() -> Streak {
    bright((20.0, 100.0), (170.0, 40.0))
}

fn trails_of(index: usize, streaks: Vec<Streak>) -> BTreeMap<usize, Vec<Streak>> {
    BTreeMap::from([(index, streaks)])
}

fn write_lights(
    night: &Night,
    count: usize,
    root: &TempFolder,
    trails: &BTreeMap<usize, Vec<Streak>>,
) -> Vec<PathBuf> {
    night.write_lights(count, &root.join("lights"), trails, &[], None)
}

// MARK: The step

#[test]
fn blanks_the_trail_in_the_frame_that_has_it_and_in_no_other_frame() {
    let root = TempFolder::new();
    let lights = write_lights(
        &Night::standard(),
        3,
        &root,
        &trails_of(1, vec![satellite()]),
    );
    let events = Events::default();
    let outputs = run_step(
        TrailDetector::default(),
        &lights,
        &root.join("cache"),
        &events,
    )
    .unwrap();

    assert_eq!(outputs.len(), 3);
    let frames: Vec<ImageBuffer> = outputs.iter().map(|output| read(output)).collect();
    // The trail's pixels are NaN in frame 1 along the whole streak, and nowhere else.
    assert!(
        is_blank(&frames[1], 95, 70)
            && is_blank(&frames[1], 40, 92)
            && is_blank(&frames[1], 150, 48)
    );
    assert!(!is_blank(&frames[1], 95, 70 - 12) && !is_blank(&frames[1], 95, 70 + 12));
    assert!(
        !is_blank(&frames[1], 5, 106) && !is_blank(&frames[1], 185, 34),
        "beyond the ends of the streak"
    );
    assert!(frames[0].pixels().iter().all(|value| !value.is_nan()));
    assert!(frames[2].pixels().iter().all(|value| !value.is_nan()));
    // Everything else of frame 1 is as it was.
    let original = read(&lights[1]);
    assert!(
        frames[1]
            .pixels()
            .iter()
            .zip(original.pixels())
            .all(|(blanked, was)| blanked.is_nan() || blanked == was)
    );

    // Every frame is reported, the one without a trail with zeros, and the pixels are the ones that are NaN now.
    let reported = events.trails();
    assert_eq!(reported["light0.fits"], (0, 0));
    assert_eq!(reported["light2.fits"].0, 0);
    assert_eq!(reported["light1.fits"].0, 1);
    assert_eq!(
        reported["light1.fits"].1,
        frames[1]
            .pixels()
            .iter()
            .filter(|value| value.is_nan())
            .count()
    );
    assert!(
        (801..2200).contains(&reported["light1.fits"].1),
        "about 161 px x 7 px: {}",
        reported["light1.fits"].1
    );
}

#[test]
fn a_line_that_other_frames_have_at_the_same_place_is_left_alone_but_the_trail_beside_it_is_blanked()
 {
    let root = TempFolder::new();
    // A bright diffraction spike in every frame, at the same place; frame 2 has a satellite as well.
    let spike = Streak::between((30.0, 30.0), (170.0, 120.0)).amplitude(0.2);
    let crossing = bright((20.0, 110.0), (172.0, 28.0));
    let trails = BTreeMap::from([
        (0, vec![spike.clone()]),
        (1, vec![spike.clone()]),
        (2, vec![spike.clone(), crossing]),
        (3, vec![spike]),
    ]);
    let lights = write_lights(&Night::standard(), 4, &root, &trails);
    let events = Events::default();
    let outputs = run_step(
        TrailDetector::default(),
        &lights,
        &root.join("cache"),
        &events,
    )
    .unwrap();
    let frames: Vec<ImageBuffer> = outputs.iter().map(|output| read(output)).collect();

    assert_eq!(events.trails()["light2.fits"].0, 1, "only the satellite");
    for name in ["light0.fits", "light1.fits", "light3.fits"] {
        assert_eq!(events.trails()[name].0, 0, "{name}");
    }
    // The spike is untouched in every frame, also in the one with the satellite (away from where they cross) ...
    for frame in &frames {
        assert!(!is_blank(frame, 54, 45) && !is_blank(frame, 150, 107));
    }
    // ... while the satellite is blanked.
    assert!(is_blank(&frames[2], 60, 88) && is_blank(&frames[2], 130, 51));
    // The lines left alone are told per frame, in the frame's own report: the spike in every one of them, the satellite in none.
    let expected: BTreeMap<String, usize> = (0..4)
        .map(|index| (format!("light{index}.fits"), 1))
        .collect();
    assert_eq!(events.left_alone(), expected);
    assert!(events.messages().is_empty());
}

#[test]
fn a_step_with_no_trails_passes_every_frame_on_unchanged_and_says_so() {
    let root = TempFolder::new();
    let lights = write_lights(&Night::standard(), 3, &root, &BTreeMap::new());
    let events = Events::default();
    let outputs = run_step(
        TrailDetector::default(),
        &lights,
        &root.join("cache"),
        &events,
    )
    .unwrap();
    assert_eq!(outputs.len(), 3);
    for (output, light) in outputs.iter().zip(&lights) {
        assert_eq!(read(output).pixels(), read(light).pixels());
    }
    let reported = events.trails();
    assert_eq!(reported.len(), 3);
    assert!(reported.values().all(|&entry| entry == (0, 0)));
}

#[test]
fn the_progress_runs_through_the_search_and_then_the_blanking_once() {
    let root = TempFolder::new();
    let lights = write_lights(&Night::new(96, 72, 16), 4, &root, &BTreeMap::new());
    let events = Events::default();
    run_step(
        TrailDetector::default(),
        &lights,
        &root.join("cache"),
        &events,
    )
    .unwrap();

    // Two passes over four frames are eight steps of one bar: it starts at 0, ends at 8 and never goes back, and the search (the first
    // half) is done before the blanking (the second) begins.
    let progress = events.progress(&TrailRemovalStep::default().name());
    assert!(
        progress.iter().all(|&(_, total)| total == 8),
        "{progress:?}"
    );
    assert_eq!(progress.first().map(|entry| entry.0), Some(0));
    assert_eq!(progress.last().map(|entry| entry.0), Some(8));
    assert!(
        progress.windows(2).all(|pair| pair[0].0 <= pair[1].0),
        "goes back: {progress:?}"
    );
    assert!(progress.iter().any(|&(completed, _)| completed == 4));
}

#[test]
fn cancelling_during_the_search_stops_it_and_leaves_no_folder_of_the_step() {
    let root = TempFolder::new();
    let lights = write_lights(&Night::new(96, 72, 16), 12, &root, &BTreeMap::new());
    let cache = root.join("cache");
    let events = Events::default();
    let flag = CancellationFlag::new();
    let step = TrailRemovalStep::default();
    let outcome = {
        let (sink, flag_in_sink) = (events.clone(), flag.clone());
        let context = StackingContext::new(&cache, Arc::new(ImageFormatRegistry::portable()))
            .with_max_concurrent_frames(2)
            .with_cancellation(flag.clone())
            .with_report(move |event| {
                if let StackingEvent::Progress { completed, .. } = &event
                    && *completed >= 1
                {
                    flag_in_sink.cancel();
                }
                sink.add(event);
            });
        context.cached_files(&step, &lights)
    };

    assert_eq!(outcome, Err(StackingError::Cancelled));
    // The search stopped well before the last of the 12 frames, the blanking never began, and nothing of the step is left.
    let name = step.name();
    assert!(
        events
            .progress(&name)
            .iter()
            .map(|entry| entry.0)
            .max()
            .unwrap_or(0)
            < 12
    );
    assert!(events.trails().is_empty() && events.finished().is_empty());
    assert!(!cache.join(step.id()).exists());
}

#[test]
fn a_frame_that_cannot_be_read_is_reported_as_skipped_and_the_others_are_done() {
    let root = TempFolder::new();
    let mut lights = write_lights(
        &Night::standard(),
        3,
        &root,
        &trails_of(1, vec![satellite()]),
    );
    let broken = root.join("lights/light3.fits");
    std::fs::write(&broken, b"this is not a FITS file").unwrap();
    lights.push(broken);
    let events = Events::default();
    let outputs = run_step(
        TrailDetector::default(),
        &lights,
        &root.join("cache"),
        &events,
    )
    .unwrap();

    // The search takes the unreadable frame for one without trails; the blanking is where it is reported.
    assert_eq!(events.skipped(), vec!["lights/light3.fits".to_string()]);
    assert_eq!(outputs.len(), 3);
    let reported = events.trails();
    assert_eq!(
        reported.keys().cloned().collect::<Vec<_>>(),
        vec!["light0.fits", "light1.fits", "light2.fits"]
    );
    assert_eq!(reported["light1.fits"].0, 1);
}

#[test]
fn a_single_light_is_told_in_the_singular_and_nothing_is_blanked() {
    let root = TempFolder::new();
    let lights = write_lights(
        &Night::standard(),
        1,
        &root,
        &trails_of(0, vec![satellite()]),
    );
    let events = Events::default();
    run_step(
        TrailDetector::default(),
        &lights,
        &root.join("cache"),
        &events,
    )
    .unwrap();

    assert!(
        events
            .messages()
            .iter()
            .any(|text| text.contains("Only 1 light left") && text.contains("nothing is blanked"))
    );
}

#[test]
fn two_lights_are_not_enough_to_tell_a_trail_from_a_fixed_line_so_nothing_is_blanked() {
    let root = TempFolder::new();
    let lights = write_lights(
        &Night::standard(),
        2,
        &root,
        &trails_of(1, vec![satellite()]),
    );
    let events = Events::default();
    let outputs = run_step(
        TrailDetector::default(),
        &lights,
        &root.join("cache"),
        &events,
    )
    .unwrap();

    assert_eq!(outputs.len(), 2);
    for (output, light) in outputs.iter().zip(&lights) {
        assert_eq!(read(output).pixels(), read(light).pixels());
    }
    let reported = events.trails();
    assert_eq!(reported.len(), 2);
    assert!(reported.values().all(|&entry| entry == (0, 0)));
    assert!(
        events
            .messages()
            .iter()
            .any(|text| text.contains("Only 2 lights left") && text.contains("nothing is blanked"))
    );
    // The step still ends with a full bar.
    assert_eq!(
        events
            .progress(&TrailRemovalStep::default().name())
            .last()
            .map(|entry| entry.0),
        Some(4)
    );
}

#[test]
fn a_line_is_the_same_whichever_frame_found_more_of_it() {
    /// A trail on the line x = 100 (theta = 0, rho = 100) lit from `from` to `to` in y.
    fn spike(from: f64, to: f64) -> Trail {
        Trail {
            theta: 0.0,
            rho: 100.0,
            segments: vec![TrailSegment {
                x0: 100.0,
                y0: from,
                x1: 100.0,
                y1: to,
            }],
            width: 3.0,
        }
    }
    let beside = Trail {
        theta: 0.0,
        rho: 140.0,
        segments: vec![TrailSegment {
            x0: 140.0,
            y0: 10.0,
            x1: 140.0,
            y1: 150.0,
        }],
        width: 3.0,
    };

    // One frame found the whole spike, another only a third of it: in both it is the same line, so neither is blanked.
    let found = vec![
        vec![spike(10.0, 150.0)],
        vec![spike(10.0, 55.0)],
        vec![beside.clone()],
    ];
    let transient = TrailRemovalStep::transient_trails(&found);
    assert!(transient[0].is_empty() && transient[1].is_empty());
    // A line no other frame has stays a trail to blank.
    assert_eq!(transient[2], vec![beside]);
    // A single frame has no other to compare with.
    assert_eq!(
        TrailRemovalStep::transient_trails(&[vec![spike(10.0, 150.0)]]),
        vec![vec![spike(10.0, 150.0)]]
    );
}

// MARK: The automatic choice and the names

#[test]
fn the_step_runs_automatically_from_three_lights_up_to_nine_and_not_below_or_above() {
    for (count, runs) in [(1, false), (2, false), (3, true), (9, true), (10, false)] {
        assert_eq!(
            TrailRemovalStep::runs_automatically(count),
            runs,
            "{count} lights"
        );
    }
    assert_eq!(TrailRemovalStep::AUTOMATIC_FROM_LIGHTS, 3);
    assert_eq!(TrailRemovalStep::AUTOMATIC_BELOW_LIGHTS, 10);
}

#[test]
fn the_id_and_the_name_follow_the_set_and_the_variant() {
    let plain = TrailRemovalStep::default();
    assert_eq!(
        (plain.id().as_str(), plain.name().as_str()),
        ("remove-trails", "Remove Trails")
    );

    let set = TrailRemovalStep {
        set: Some("Ha".to_string()),
        ..TrailRemovalStep::default()
    };
    assert_eq!(
        (set.id().as_str(), set.name().as_str()),
        ("remove-trails-Ha", "Remove Trails Ha")
    );

    let variant = TrailRemovalStep {
        set: Some("Ha".to_string()),
        variant: Some(StepVariant {
            tag: "v1a2b3c4d".to_string(),
            title: "Flats of 21 Apr".to_string(),
        }),
        ..TrailRemovalStep::default()
    };
    assert_eq!(variant.id(), "remove-trails-Ha-v1a2b3c4d");
    assert!(variant.name().starts_with("Remove Trails Ha"));
    assert!(variant.name().ends_with("Flats of 21 Apr"));
}

// MARK: The cache

#[test]
fn the_cache_reuses_the_step_for_the_same_settings_and_replays_what_it_found() {
    let root = TempFolder::new();
    let lights = write_lights(
        &Night::standard(),
        3,
        &root,
        &trails_of(1, vec![satellite()]),
    );
    let cache = root.join("cache");
    let name = TrailRemovalStep::default().name();

    let first = Events::default();
    let first_outputs = run_step(TrailDetector::default(), &lights, &cache, &first).unwrap();
    assert_eq!(first.finished(), vec![format!("{name}:false")]);

    // The same settings on the same frames: the saved files, and the same trails reported again.
    let second = Events::default();
    let second_outputs = run_step(TrailDetector::default(), &lights, &cache, &second).unwrap();
    assert_eq!(second.finished(), vec![format!("{name}:true")]);
    assert_eq!(second_outputs, first_outputs);
    assert_eq!(second.trails().len(), 3);
    assert_eq!(second.trails()["light1.fits"].0, 1);
    assert_eq!(
        second.trails()["light1.fits"].1,
        first.trails()["light1.fits"].1
    );
    assert_eq!(second.trails()["light0.fits"].0, 0);

    // Other settings find other trails: the step runs again, here with a threshold no pixel of the streak reaches.
    let third = Events::default();
    let blind = TrailDetector {
        detection_sigma: 500.0,
        ..TrailDetector::default()
    };
    run_step(blind, &lights, &cache, &third).unwrap();
    assert_eq!(third.finished(), vec![format!("{name}:false")]);
    assert!(third.trails().values().all(|entry| entry.0 == 0));

    // And back to the first settings: that is another run again, since the last result was made with other ones.
    let fourth = Events::default();
    run_step(TrailDetector::default(), &lights, &cache, &fourth).unwrap();
    assert_eq!(fourth.finished(), vec![format!("{name}:false")]);
    assert_eq!(fourth.trails()["light1.fits"].0, 1);
}

#[test]
fn the_cache_replays_the_lines_the_step_left_alone_too() {
    let root = TempFolder::new();
    let spike = Streak::between((30.0, 30.0), (170.0, 120.0)).amplitude(0.2);
    let trails = BTreeMap::from([
        (0, vec![spike.clone()]),
        (1, vec![spike.clone(), satellite()]),
        (2, vec![spike]),
    ]);
    let lights = write_lights(&Night::standard(), 3, &root, &trails);
    let cache = root.join("cache");
    let name = TrailRemovalStep::default().name();

    let first = Events::default();
    run_step(TrailDetector::default(), &lights, &cache, &first).unwrap();
    let expected: BTreeMap<String, usize> = (0..3)
        .map(|index| (format!("light{index}.fits"), 1))
        .collect();
    assert_eq!(first.left_alone(), expected);
    assert_eq!(first.trails()["light1.fits"].0, 1);

    let second = Events::default();
    run_step(TrailDetector::default(), &lights, &cache, &second).unwrap();
    assert_eq!(second.finished(), vec![format!("{name}:true")]);
    assert_eq!(second.left_alone(), first.left_alone());
    assert_eq!(second.trails()["light1.fits"].0, 1);
}

#[test]
fn the_detector_is_part_of_the_cache_key() {
    let key = |detector: TrailDetector| {
        TrailRemovalStep {
            detector,
            ..TrailRemovalStep::default()
        }
        .cache_key()
    };
    let changed = TrailDetector {
        min_fill: 0.7,
        ..TrailDetector::default()
    };
    assert_ne!(key(TrailDetector::default()), key(changed));
    assert_eq!(key(TrailDetector::default()), key(TrailDetector::default()));
}

// A run through `StackingRun` keeps the files only as long as it lasts when it has no cache folder of its own.
#[test]
fn a_run_without_a_cache_folder_leaves_nothing_behind() {
    let root = TempFolder::new();
    let lights = write_lights(&Night::new(96, 72, 16), 3, &root, &BTreeMap::new());
    let events = Events::default();
    let step = TrailRemovalStep::default();
    let work = root.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let produced = StackingRun::perform(&work, None, context(&work, &events), |context| {
        let files = context.cached_files(&step, &lights)?;
        assert!(files.iter().all(|file| file.exists()));
        Ok(files)
    })
    .unwrap();
    assert_eq!(produced.len(), 3);
    assert!(std::fs::read_dir(&work).unwrap().next().is_none());
}
