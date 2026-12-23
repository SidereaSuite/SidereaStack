//! Port of Swift's `PipelineSetsTests` (SIDEREA-247): lights in two filters and darks of two exposure times, each light getting the
//! flat of its filter and the dark of its exposure time, and the two results registering with each other.

mod common;
mod pipeline_support;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use common::TempDir;
use pipeline_support::{Events, build_masters};
use stack_core::{BayerPattern, FrameType, ImageBuffer, ImageMetadata};
use stack_io::{FitsReader, FitsWriter, ImageFormatRegistry, ImageReader, ImageWriter};
use stack_stacking::calibration_sets::MasterSlot;
use stack_stacking::cancellation::CancellationFlag;
use stack_stacking::master_library::MasterKind;
use stack_stacking::master_matching::PremadeMasters;
use stack_stacking::project_masters::ProjectMasters;
use stack_stacking::stacking_pipeline::{StackedResult, StackingPipeline};
use stack_stacking::stacking_session::StackingSession;
use stack_stacking::stacking_settings::{StackingSettings, TrailRemoval};
use stack_stacking::step::{StackingEvent, StepLabel};

const WIDTH: usize = 96;
const HEIGHT: usize = 72;
const SKY: f32 = 0.1;

fn gradient(filter: &str) -> f32 {
    match filter {
        "CL" => 0.4,
        "DB" => -0.4,
        _ => 0.0,
    }
}

fn dark_level(exposure: f64) -> f32 {
    if exposure == 60.0 {
        0.02
    } else if exposure == 180.0 {
        0.06
    } else {
        0.0
    }
}

struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    }
}

/// The same 16 stars for every `seed`, moved by `shift`; another seed is another patch of sky.
fn stars(shift: (f64, f64), seed: u64) -> Vec<(f64, f64, f32)> {
    let mut random = Lcg(seed);
    (0..16)
        .map(|_| {
            (
                12.0 + random.next() * (WIDTH - 24) as f64 + shift.0,
                12.0 + random.next() * (HEIGHT - 24) as f64 + shift.1,
                (0.2 + 0.5 * random.next()) as f32,
            )
        })
        .collect()
}

fn vignette(filter: &str, x: usize) -> f32 {
    1.0 + gradient(filter) * (x as f32 / WIDTH as f32 - 0.5)
}

struct Spec {
    frame_type: FrameType,
    filter: Option<&'static str>,
    exposure: f64,
    shift: (f64, f64),
    seed: u64,
}

fn spec(frame_type: FrameType, filter: Option<&'static str>, exposure: f64) -> Spec {
    Spec {
        frame_type,
        filter,
        exposure,
        shift: (0.0, 0.0),
        seed: 3,
    }
}

/// An RGGB mosaic with a little noise on the lights (the star detection needs a background spread above zero).
fn frame(spec: &Spec) -> ImageBuffer {
    let field = stars(spec.shift, spec.seed);
    let mut pixels = vec![0f32; WIDTH * HEIGHT];
    let mut noise: u64 =
        ((spec.shift.0 * 10.0 + spec.shift.1 * 1000.0) as i64).wrapping_add(17) as u64;
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            noise = noise
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let jitter = if spec.frame_type == FrameType::Light {
                0.02 * (((noise >> 11) as f64 + 0.5) / (1u64 << 53) as f64 - 0.5) as f32
            } else {
                0.0
            };
            let filter = spec.filter.unwrap_or("");
            let value = match spec.frame_type {
                FrameType::Light => {
                    let mut signal = SKY;
                    for (star_x, star_y, amplitude) in &field {
                        let dx = x as f64 - star_x;
                        let dy = y as f64 - star_y;
                        if dx.abs() < 8.0 && dy.abs() < 8.0 {
                            signal +=
                                amplitude * (-(dx * dx + dy * dy) / (2.0 * 1.5 * 1.5)).exp() as f32;
                        }
                    }
                    signal * vignette(filter, x) + dark_level(spec.exposure)
                }
                FrameType::Flat => 0.5 * vignette(filter, x),
                FrameType::Dark => dark_level(spec.exposure),
                _ => 0.0,
            };
            pixels[y * WIDTH + x] = value + jitter;
        }
    }
    let metadata = ImageMetadata {
        bayer_pattern: Some(BayerPattern::Rggb),
        exposure_time: Some(spec.exposure),
        frame_type: Some(spec.frame_type),
        filter: spec.filter.map(str::to_string),
        ..ImageMetadata::default()
    };
    ImageBuffer::new(WIDTH, HEIGHT, 1, pixels)
        .unwrap()
        .with_metadata(metadata)
}

fn write(images: &[ImageBuffer], prefix: &str, directory: &Path) -> Vec<PathBuf> {
    std::fs::create_dir_all(directory).unwrap();
    images
        .iter()
        .enumerate()
        .map(|(index, image)| {
            let path = directory.join(format!("{prefix}{index}.fits"));
            FitsWriter.write(image, &path).unwrap();
            path
        })
        .collect()
}

fn session_of(files: &[PathBuf]) -> StackingSession {
    pipeline_support::session_of(files)
}

fn files_in(root: &Path, folders: &[&str]) -> Vec<PathBuf> {
    folders
        .iter()
        .flat_map(|folder| {
            let mut files: Vec<PathBuf> = std::fs::read_dir(root.join(folder))
                .unwrap()
                .flatten()
                .map(|entry| entry.path())
                .collect();
            files.sort();
            files
        })
        .collect()
}

const CLEAR_SHIFTS: [(f64, f64); 5] = [
    (0.0, 0.0),
    (2.5, -1.5),
    (-3.0, 2.0),
    (1.0, 3.5),
    (-2.0, -2.5),
];
const BLUE_SHIFTS: [(f64, f64); 4] = [(5.0, 3.0), (7.5, 1.5), (2.0, 5.0), (6.0, 6.5)];

fn light(filter: Option<&'static str>, exposure: f64, shift: (f64, f64)) -> ImageBuffer {
    frame(&Spec {
        shift,
        ..spec(FrameType::Light, filter, exposure)
    })
}

/// Lights: five CL at 60 s and four DB at 180 s, each filter pointed differently. Darks: three at each exposure. Flats: three CL at
/// 0.05 s and DB at 1.5 to 1.64 s.
fn night(root: &Path) -> StackingSession {
    let lights = root.join("lights");
    write(
        &CLEAR_SHIFTS.map(|shift| light(Some("CL"), 60.0, shift)),
        "cl",
        &lights,
    );
    write(
        &BLUE_SHIFTS.map(|shift| light(Some("DB"), 180.0, shift)),
        "db",
        &lights,
    );
    write(
        &(0..3)
            .map(|_| frame(&spec(FrameType::Dark, None, 60.0)))
            .collect::<Vec<_>>(),
        "d60-",
        &root.join("darks"),
    );
    write(
        &(0..3)
            .map(|_| frame(&spec(FrameType::Dark, None, 180.0)))
            .collect::<Vec<_>>(),
        "d180-",
        &root.join("darks"),
    );
    write(
        &(0..3)
            .map(|_| frame(&spec(FrameType::Flat, Some("CL"), 0.05)))
            .collect::<Vec<_>>(),
        "fcl",
        &root.join("flats"),
    );
    write(
        &[1.5, 1.58, 1.64].map(|exposure| frame(&spec(FrameType::Flat, Some("DB"), exposure))),
        "fdb",
        &root.join("flats"),
    );
    session_of(&files_in(root, &["lights", "darks", "flats"]))
}

fn no_trails() -> StackingSettings {
    StackingSettings {
        trail_removal: TrailRemoval::Off,
        ..StackingSettings::default()
    }
}

fn run(session: &StackingSession, settings: &StackingSettings) -> (Vec<StackedResult>, Events) {
    let events = Events::default();
    let results = StackingPipeline::run(
        session,
        settings,
        std::sync::Arc::new(ImageFormatRegistry::portable()),
        &CancellationFlag::new(),
        events.sink(),
    )
    .expect("a run");
    (results, events)
}

/// The median of the green samples of the left and right quarter of the frame: the sky level and its tilt.
fn sky_of(image: &ImageBuffer) -> (f32, f32) {
    let plane = image.width() * image.height();
    let median = |columns: std::ops::Range<usize>| -> f32 {
        let mut values = Vec::new();
        for y in 10..(image.height() - 10) {
            for x in columns.clone() {
                values.push(image.pixels()[plane + y * image.width() + x]);
            }
        }
        values.sort_by(f32::total_cmp);
        values[values.len() / 2]
    };
    let left = median(8..(image.width() / 4));
    let right = median((3 * image.width() / 4)..(image.width() - 8));
    (
        (left + right) / 2.0,
        (right - left) / ((left + right) / 2.0),
    )
}

fn brightest(image: &ImageBuffer) -> (usize, usize) {
    let plane = image.width() * image.height();
    let green = &image.pixels()[plane..2 * plane];
    let index = green
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map(|(index, _)| index)
        .unwrap();
    (index % image.width(), index / image.width())
}

/// Whether the brightest star of two images is at the same place, give or take a pixel.
fn same_star(left: &ImageBuffer, right: &ImageBuffer) -> bool {
    let (a, b) = (brightest(left), brightest(right));
    a.0.abs_diff(b.0) <= 1 && a.1.abs_diff(b.1) <= 1
}

fn file_names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn every_light_gets_the_flat_of_its_filter_and_the_dark_of_its_exposure() {
    let root = TempDir::new();
    let session = night(root.path());
    let masters = root.join("masters");

    let (results, _) = run(
        &session,
        &StackingSettings {
            project_masters: Some(ProjectMasters::new(masters.clone())),
            ..no_trails()
        },
    );

    // One result per filter, the biggest set first.
    assert_eq!(
        results
            .iter()
            .map(|result| result.filter.clone())
            .collect::<Vec<_>>(),
        [Some("CL".to_string()), Some("DB".to_string())]
    );
    assert_eq!(
        results
            .iter()
            .map(StackedResult::frame_count)
            .collect::<Vec<_>>(),
        [5, 4]
    );
    assert!(
        results
            .iter()
            .all(|result| result.image().channel_count() == 3)
    );

    // Two master darks and two master flats, each named after its set.
    assert_eq!(
        file_names(&masters),
        [
            "master-dark-180s.fits",
            "master-dark-60s.fits",
            "master-flat-CL.fits",
            "master-flat-DB.fits"
        ]
    );
    let dark60 = FitsReader
        .read(&masters.join("master-dark-60s.fits"))
        .unwrap();
    let dark180 = FitsReader
        .read(&masters.join("master-dark-180s.fits"))
        .unwrap();
    assert!(
        dark60
            .pixels()
            .iter()
            .all(|value| (value - 0.02).abs() < 1e-5)
            && dark60.metadata.exposure_time == Some(60.0)
    );
    assert!(
        dark180
            .pixels()
            .iter()
            .all(|value| (value - 0.06).abs() < 1e-5)
            && dark180.metadata.exposure_time == Some(180.0)
    );
    let flat_clear = FitsReader
        .read(&masters.join("master-flat-CL.fits"))
        .unwrap();
    let flat_blue = FitsReader
        .read(&masters.join("master-flat-DB.fits"))
        .unwrap();
    assert!(
        flat_clear.metadata.filter.as_deref() == Some("CL")
            && flat_blue.metadata.filter.as_deref() == Some("DB")
    );
    assert!(
        flat_clear.pixels()[WIDTH - 1] > flat_clear.pixels()[0]
            && flat_blue.pixels()[WIDTH - 1] < flat_blue.pixels()[0]
    );

    // With the right dark and flat the sky is back at its level and level across the frame; the wrong dark would leave 0.04 more
    // or less, the wrong flat a tilt of about 0.8.
    for result in &results {
        let (level, tilt) = sky_of(result.image());
        assert!(
            (level - 0.1).abs() < 0.012,
            "{:?}: level {level}",
            result.filter
        );
        assert!(tilt.abs() < 0.1, "{:?}: tilt {tilt}", result.filter);
    }
}

#[test]
fn the_results_of_all_filters_are_aligned_to_the_same_reference_frame() {
    let root = TempDir::new();
    let session = night(root.path());

    let (results, _) = run(&session, &no_trails());
    assert_eq!(results.len(), 2);
    // The DB lights point 5 px and 3 px away from the CL lights; registered onto one reference, the brightest star of both results
    // sits on the same pixel.
    assert!(same_star(results[0].image(), results[1].image()));

    // The user's reference frame, one of the DB lights, is the reference of both.
    let blue = session
        .frames_of(stack_stacking::FrameGroup::Lights)
        .iter()
        .find(|frame| frame.url.file_name().is_some_and(|name| name == "db1.fits"))
        .unwrap()
        .url
        .clone();
    let (chosen, _) = run(
        &session,
        &StackingSettings {
            reference: Some(blue),
            ..no_trails()
        },
    );
    assert!(same_star(chosen[0].image(), chosen[1].image()));
    // ... which puts the stars elsewhere than the CL frame did.
    assert!(!same_star(chosen[0].image(), results[0].image()));
}

#[test]
fn a_chosen_reference_that_is_no_light_of_the_run_is_said_to_be_skipped_and_replaced_by_an_automatic_one()
 {
    let root = TempDir::new();
    let session = night(root.path());
    let said = |events: &Events| {
        events.all().iter().any(|event| {
            matches!(event, StackingEvent::Message(text)
                if text.english() == "The chosen reference frame was skipped, a reference is picked automatically")
        })
    };

    let (results, events) = run(
        &session,
        &StackingSettings {
            reference: Some(root.path().join("not-a-light.fits")),
            ..no_trails()
        },
    );
    assert_eq!(results.len(), 2);
    assert!(said(&events));
    // Without a chosen frame there is nothing to say.
    let (_, quiet) = run(&session, &no_trails());
    assert!(!said(&quiet));
}

#[test]
fn the_steps_are_listed_per_set_and_are_exactly_the_ones_that_run() {
    let root = TempDir::new();
    let session = night(root.path());

    let announced = StackingPipeline::steps(&session, &no_trails());
    assert_eq!(
        announced,
        [
            "Master Dark 60 s",
            "Master Dark 180 s",
            "Master Flat CL",
            "Master Flat DB",
            "Calibrate Lights CL, 60 s",
            "Calibrate Lights DB, 180 s",
            "Debayer CL",
            "Debayer DB",
            "Find Reference",
            "Align CL",
            "Align DB",
            "Integrate CL",
            "Integrate DB",
        ]
    );

    let (_, events) = run(&session, &no_trails());
    let mut reported: Vec<String> = Vec::new();
    for event in events.all() {
        if let StackingEvent::Progress { step, .. } = event
            && !reported.contains(&step)
        {
            reported.push(step);
        }
    }
    assert_eq!(reported, announced);
    let mut finished: Vec<String> = events
        .all()
        .into_iter()
        .filter_map(|event| match event {
            StackingEvent::StepFinished { step, .. } => Some(step),
            _ => None,
        })
        .collect();
    finished.sort();
    let mut expected = announced.clone();
    expected.sort();
    assert_eq!(finished, expected);
}

#[test]
fn each_set_keeps_its_own_cache_so_another_filter_does_not_invalidate_it() {
    let root = TempDir::new();
    let session = night(root.path());
    let cache = root.join("cache");
    let settings = StackingSettings {
        cache_directory: Some(cache.clone()),
        ..no_trails()
    };

    run(&session, &settings);
    assert_eq!(
        file_names(&cache),
        [
            "align-CL",
            "align-DB",
            "calibrate-CL,60s",
            "calibrate-DB,180s",
            "debayer-CL",
            "debayer-DB",
            "master-dark-180s",
            "master-dark-60s",
            "master-flat-CL",
            "master-flat-DB",
        ]
    );

    // Nothing changed: every cached step is reused.
    let (_, events) = run(&session, &settings);
    let reused: Vec<bool> = events
        .all()
        .into_iter()
        .filter_map(|event| match event {
            StackingEvent::StepFinished { step, reused }
                if !step.starts_with("Integrate") && step != "Find Reference" =>
            {
                Some(reused)
            }
            _ => None,
        })
        .collect();
    assert!(
        reused.len() == 10 && reused.iter().all(|reused| *reused),
        "{reused:?}"
    );
}

#[test]
fn a_replaced_reference_frame_makes_the_alignment_of_the_other_filters_stale() {
    let root = TempDir::new();
    let session = night(root.path());
    // A chosen reference keeps its place in the cache, so only the file itself can tell that it was replaced.
    let reference = session
        .frames_of(stack_stacking::FrameGroup::Lights)
        .iter()
        .find(|frame| frame.url.file_name().is_some_and(|name| name == "cl0.fits"))
        .unwrap()
        .url
        .clone();
    let settings = StackingSettings {
        reference: Some(reference),
        cache_directory: Some(root.join("cache")),
        ..no_trails()
    };
    run(&session, &settings);

    // The CL lights, home of the reference, are written again a little brighter: the reference becomes a new file. The DB lights
    // are untouched, yet their alignment depends on it.
    let brighter: Vec<ImageBuffer> = CLEAR_SHIFTS
        .iter()
        .map(|shift| {
            let mut image = light(Some("CL"), 60.0, *shift);
            image
                .pixels_mut()
                .iter_mut()
                .for_each(|value| *value += 0.01);
            image
        })
        .collect();
    for path in write(&brighter, "cl", &root.join("lights")) {
        let file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
        file.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(60))
            .unwrap();
    }
    let (_, events) = run(&session, &settings);

    let finished = events.finished();
    assert_eq!(finished.get("Calibrate Lights DB, 180 s"), Some(&true));
    assert_eq!(finished.get("Debayer DB"), Some(&true));
    assert_eq!(finished.get("Align CL"), Some(&false));
    assert_eq!(finished.get("Align DB"), Some(&false));
}

#[test]
fn sets_nobody_needs_are_not_built_in_a_stack_but_are_in_a_run_without_lights() {
    let root = TempDir::new();
    night(root.path());
    write(
        &(0..2)
            .map(|_| frame(&spec(FrameType::Dark, None, 300.0)))
            .collect::<Vec<_>>(),
        "d300-",
        &root.join("darks"),
    );
    // CL lights of 60 s with their dark and flat, plus a dark of 300 s and flats of DB that no light needs.
    let calibration = [
        "darks/d60-0.fits",
        "darks/d60-1.fits",
        "darks/d300-0.fits",
        "darks/d300-1.fits",
        "flats/fcl0.fits",
        "flats/fcl1.fits",
        "flats/fdb0.fits",
        "flats/fdb1.fits",
    ];
    let paths =
        |names: &[&str]| -> Vec<PathBuf> { names.iter().map(|name| root.join(name)).collect() };
    let mut with_lights = vec!["lights/cl0.fits", "lights/cl1.fits", "lights/cl2.fits"];
    with_lights.extend(calibration);
    let with_lights = session_of(&paths(&with_lights));
    let masters = root.join("masters");

    assert_eq!(
        StackingPipeline::steps(&with_lights, &no_trails()),
        [
            "Master Dark",
            "Master Flat",
            "Calibrate Lights",
            "Debayer",
            "Align",
            "Integrate"
        ]
    );
    run(
        &with_lights,
        &StackingSettings {
            project_masters: Some(ProjectMasters::new(masters.clone())),
            ..no_trails()
        },
    );
    assert_eq!(
        file_names(&masters),
        ["master-dark.fits", "master-flat.fits"]
    );

    // Without lights nothing is "needed", so every set is built.
    let without_lights = session_of(&paths(&calibration));
    assert_eq!(
        StackingPipeline::steps(&without_lights, &no_trails()),
        [
            "Master Dark 60 s",
            "Master Dark 300 s",
            "Master Flat CL",
            "Master Flat DB"
        ]
    );
}

#[test]
fn lights_of_another_exposure_time_than_the_dark_are_calibrated_with_the_dark_scaled_over_the_bias()
{
    let root = TempDir::new();
    // A sensor with a bias of 0.01 and a dark signal of 0.0004 per second: only a 60 s dark and bias frames exist, the lights are
    // 120 s long.
    let level = |seconds: f64| -> f32 { 0.01 + 0.0004 * seconds as f32 };
    let flat_frame = |frame_type: FrameType, exposure: f64| -> ImageBuffer {
        let metadata = ImageMetadata {
            bayer_pattern: Some(BayerPattern::Rggb),
            exposure_time: Some(exposure),
            frame_type: Some(frame_type),
            ..ImageMetadata::default()
        };
        ImageBuffer::filled(WIDTH, HEIGHT, 1, level(exposure))
            .unwrap()
            .with_metadata(metadata)
    };
    let shifts: [(f64, f64); 4] = [(0.0, 0.0), (2.5, -1.5), (-3.0, 2.0), (1.0, 3.5)];
    let lights: Vec<ImageBuffer> = shifts
        .iter()
        .map(|shift| {
            // Sky and stars, no dark level of its own.
            let mut image = light(None, 0.0, *shift);
            image.metadata.exposure_time = Some(120.0);
            image
                .pixels_mut()
                .iter_mut()
                .for_each(|value| *value += level(120.0));
            image
        })
        .collect();
    write(&lights, "l", &root.join("lights"));
    write(
        &(0..3)
            .map(|_| flat_frame(FrameType::Dark, 60.0))
            .collect::<Vec<_>>(),
        "d",
        &root.join("darks"),
    );
    write(
        &(0..3)
            .map(|_| flat_frame(FrameType::Bias, 0.0))
            .collect::<Vec<_>>(),
        "b",
        &root.join("bias"),
    );
    let session = session_of(&files_in(root.path(), &["lights", "darks", "bias"]));

    let (results, _) = run(&session, &no_trails());

    // The sky is back at 0.1. An unscaled dark would leave 0.024 of the dark signal in it.
    let (sky, _) = sky_of(results[0].image());
    assert!((sky - 0.1).abs() < 0.012, "level {sky}");
}

#[test]
fn the_id_of_a_label_never_equals_the_id_of_another_label() {
    // Characters a file name cannot hold are written as %XX, not replaced by "-", which a filter may contain itself.
    assert_eq!(
        StepLabel::id("align", Some("Ha/OIII"), None, None),
        "align-Ha%2FOIII"
    );
    assert_eq!(
        StepLabel::id("align", Some("Ha-OIII"), None, None),
        "align-Ha-OIII"
    );
    assert_ne!(
        StepLabel::id("align", Some("Ha/OIII"), None, None),
        StepLabel::id("align", Some("Ha-OIII"), None, None)
    );
    assert_eq!(
        StepLabel::id("align", Some("100%"), None, None),
        "align-100%25"
    );
    assert_eq!(
        StepLabel::id("align", Some("a:b*c"), None, None),
        "align-a%3Ab%2Ac"
    );
    // Everything else stays as it was: spaces are dropped, the session follows the set.
    assert_eq!(
        StepLabel::id("calibrate", Some("CL, 180 s"), None, None),
        "calibrate-CL,180s"
    );
    assert_eq!(
        StepLabel::id("master-flat", Some("CL"), Some("night-2026-04-20"), None),
        "master-flat-CL-night-2026-04-20"
    );
    assert_eq!(StepLabel::id("align", None, None, None), "align");
}

#[test]
fn filters_that_differ_only_in_a_character_a_file_name_cannot_hold_keep_folders_of_their_own() {
    let root = TempDir::new();
    let lights = root.join("lights");
    let shifts: [(f64, f64); 3] = [(0.0, 0.0), (2.5, -1.5), (-3.0, 2.0)];
    write(
        &shifts.map(|shift| light(Some("Ha/OIII"), 60.0, shift)),
        "slash",
        &lights,
    );
    write(
        &shifts[..2]
            .iter()
            .map(|shift| light(Some("Ha-OIII"), 60.0, *shift))
            .collect::<Vec<_>>(),
        "dash",
        &lights,
    );
    let session = session_of(&files_in(root.path(), &["lights"]));
    let cache = root.join("cache");

    let (results, _) = run(
        &session,
        &StackingSettings {
            cache_directory: Some(cache.clone()),
            ..no_trails()
        },
    );

    assert_eq!(
        results
            .iter()
            .map(|result| result.filter.clone())
            .collect::<Vec<_>>(),
        [Some("Ha/OIII".to_string()), Some("Ha-OIII".to_string())]
    );
    assert_eq!(
        results
            .iter()
            .map(StackedResult::frame_count)
            .collect::<Vec<_>>(),
        [3, 2]
    );
    // Calibrate, debayer and align each have a folder per filter.
    assert_eq!(file_names(&cache).len(), 6);
}

#[test]
fn a_single_filter_keeps_the_names_of_a_run_without_sets() {
    let root = TempDir::new();
    night(root.path());
    // Only the CL lights, their flat and their dark.
    let files = [
        "lights/cl0.fits",
        "lights/cl1.fits",
        "lights/cl2.fits",
        "darks/d60-0.fits",
        "darks/d60-1.fits",
        "flats/fcl0.fits",
        "flats/fcl1.fits",
    ];
    let session = session_of(&files.iter().map(|name| root.join(name)).collect::<Vec<_>>());
    let masters = root.join("masters");

    let (results, _) = run(
        &session,
        &StackingSettings {
            project_masters: Some(ProjectMasters::new(masters.clone())),
            ..no_trails()
        },
    );

    assert_eq!(
        results
            .iter()
            .map(|result| result.filter.clone())
            .collect::<Vec<_>>(),
        [None]
    );
    assert_eq!(
        StackingPipeline::steps(&session, &no_trails()),
        [
            "Master Dark",
            "Master Flat",
            "Calibrate Lights",
            "Debayer",
            "Align",
            "Integrate"
        ]
    );
    assert_eq!(
        file_names(&masters),
        ["master-dark.fits", "master-flat.fits"]
    );
}

#[test]
fn lights_of_a_filter_without_flats_are_calibrated_without_one() {
    let root = TempDir::new();
    night(root.path());
    let files = [
        "lights/cl0.fits",
        "lights/cl1.fits",
        "lights/cl2.fits",
        "lights/db0.fits",
        "lights/db1.fits",
        "lights/db2.fits",
        "flats/fcl0.fits",
        "flats/fcl1.fits",
    ];
    let session = session_of(&files.iter().map(|name| root.join(name)).collect::<Vec<_>>());

    let (results, _) = run(&session, &no_trails());

    assert_eq!(results.len(), 2);
    // The CL stack is flat across the frame, the DB stack keeps its gradient.
    let tilts: BTreeMap<String, f32> = results
        .iter()
        .map(|result| {
            (
                result.filter.clone().unwrap_or_default(),
                sky_of(result.image()).1,
            )
        })
        .collect();
    assert!(tilts["CL"].abs() < 0.1, "{tilts:?}");
    assert!(tilts["DB"] < -0.12, "{tilts:?}");
}

#[test]
fn a_filter_whose_stars_do_not_match_the_reference_is_left_out_instead_of_failing_the_run() {
    let root = TempDir::new();
    let lights = root.join("lights");
    let shifts: [(f64, f64); 3] = [(0.0, 0.0), (2.5, -1.5), (-3.0, 2.0)];
    write(
        &shifts.map(|shift| light(Some("CL"), 60.0, shift)),
        "cl",
        &lights,
    );
    // The DB lights show another patch of sky: not one star in common with the reference, which is a CL frame.
    let other_sky: Vec<ImageBuffer> = shifts[..2]
        .iter()
        .map(|shift| {
            frame(&Spec {
                shift: *shift,
                seed: 99,
                ..spec(FrameType::Light, Some("DB"), 60.0)
            })
        })
        .collect();
    write(&other_sky, "db", &lights);
    let session = session_of(&files_in(root.path(), &["lights"]));

    let (results, events) = run(&session, &no_trails());

    assert_eq!(
        results
            .iter()
            .map(|result| result.filter.clone())
            .collect::<Vec<_>>(),
        [Some("CL".to_string())]
    );
    assert_eq!(
        results
            .iter()
            .map(StackedResult::frame_count)
            .collect::<Vec<_>>(),
        [3]
    );
    let messages = events.messages();
    assert!(
        messages
            .iter()
            .any(|text| text.contains("DB") && text.contains("left out")),
        "{messages:?}"
    );
    assert!(
        !messages
            .iter()
            .any(|text| text.contains("CL") && text.contains("left out"))
    );
    // The frames of the filter are reported one by one as well.
    let mut skipped: Vec<String> = events
        .skipped()
        .into_iter()
        .map(|(frame, _)| frame.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    skipped.sort();
    assert_eq!(skipped, ["db0.fits", "db1.fits"]);
}

fn finished_master(image: &mut ImageBuffer, path: &Path) {
    image
        .metadata
        .header_cards
        .insert("MASTER".to_string(), "T".to_string());
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    FitsWriter.write(image, path).unwrap();
}

#[test]
fn a_premade_master_serves_only_its_own_set() {
    let root = TempDir::new();
    let session = night(root.path());
    // A finished flat for DB that is much steeper than the frames' own.
    let mut steep = frame(&spec(FrameType::Flat, Some("DB"), 1.5));
    let premade_file = root.join("library/flat-db.fits");
    finished_master(&mut steep, &premade_file);
    let settings = StackingSettings {
        premade_masters: PremadeMasters::new(BTreeMap::from([(
            MasterSlot::new(MasterKind::Flat, Some("DB"), None),
            premade_file,
        )])),
        ..no_trails()
    };

    let announced = StackingPipeline::steps(&session, &settings);
    // The flat of CL is still built (the only one now), the one of DB is used as it is.
    assert!(
        announced.contains(&"Master Flat".to_string())
            && !announced
                .iter()
                .any(|step| step.starts_with("Master Flat ")),
        "{announced:?}"
    );

    let (results, events) = run(&session, &settings);
    assert_eq!(results.len(), 2);
    let messages = events.messages();
    assert!(
        messages
            .iter()
            .any(|text| text.contains("flat-db.fits") && text.contains("as it is")),
        "{messages:?}"
    );
    assert_eq!(
        messages
            .iter()
            .filter(|text| text.contains("built from"))
            .count(),
        3
    );
}

#[test]
fn a_finished_flat_of_lights_without_a_filter_is_not_applied_to_the_lights_of_a_filter() {
    let root = TempDir::new();
    let lights = root.join("lights");
    let shifts: [(f64, f64); 3] = [(0.0, 0.0), (2.5, -1.5), (-3.0, 2.0)];
    write(&shifts.map(|shift| light(None, 60.0, shift)), "nf", &lights);
    write(
        &shifts.map(|shift| light(Some("CL"), 60.0, shift)),
        "cl",
        &lights,
    );
    let session = session_of(&files_in(root.path(), &["lights"]));
    // The finished flat has the gradient of CL: it would flatten the CL lights if they got it, and over-correct the lights without
    // a filter, which have none.
    let mut flat = frame(&spec(FrameType::Flat, Some("CL"), 1.5));
    let premade_file = root.join("library/flat.fits");
    finished_master(&mut flat, &premade_file);
    let settings = StackingSettings {
        premade_masters: PremadeMasters::new(BTreeMap::from([(
            MasterSlot::new(MasterKind::Flat, None, None),
            premade_file,
        )])),
        ..no_trails()
    };

    let (results, _) = run(&session, &settings);

    assert_eq!(results.len(), 2);
    let tilts: BTreeMap<String, f32> = results
        .iter()
        .map(|result| {
            (
                result.filter.clone().unwrap_or_else(|| "-".to_string()),
                sky_of(result.image()).1,
            )
        })
        .collect();
    assert!(tilts["CL"] > 0.12, "CL: tilt {}", tilts["CL"]); // no flat for CL: the gradient stays
    assert!(tilts["-"] < -0.12, "no filter: tilt {}", tilts["-"]); // the finished flat is theirs
}

#[test]
fn a_master_built_from_a_single_frame_is_told_in_the_singular() {
    let root = TempDir::new();
    write(
        &[frame(&spec(FrameType::Bias, None, 0.0))],
        "b",
        &root.join("bias"),
    );
    let session = session_of(&files_in(root.path(), &["bias"]));
    let (_, events) = build_masters(&session, &no_trails());
    let messages = events.messages();
    assert!(
        messages
            .iter()
            .any(|text| text.contains("built from 1 frame") && !text.contains("1 frames")),
        "{messages:?}"
    );
}

#[test]
fn without_lights_every_set_becomes_a_master_of_its_own_without_names_clashing() {
    let root = TempDir::new();
    night(root.path());
    write(
        &(0..2)
            .map(|_| frame(&spec(FrameType::Bias, None, 0.0)))
            .collect::<Vec<_>>(),
        "b",
        &root.join("bias"),
    );
    let session = session_of(&files_in(root.path(), &["bias", "darks", "flats"]));
    let folder = root.join("masters");

    let announced = StackingPipeline::steps(&session, &no_trails());
    assert_eq!(
        announced,
        [
            "Master Bias",
            "Master Dark 60 s",
            "Master Dark 180 s",
            "Master Flat CL",
            "Master Flat DB"
        ]
    );

    // Fixed file names, one per set.
    let (built, _) = build_masters(
        &session,
        &StackingSettings {
            project_masters: Some(ProjectMasters::new(folder.clone())),
            ..no_trails()
        },
    );
    assert_eq!(
        built
            .iter()
            .map(|master| master.title.as_str())
            .collect::<Vec<_>>(),
        ["Bias", "Dark 60 s", "Dark 180 s", "Flat CL", "Flat DB"]
    );
    assert_eq!(
        built
            .iter()
            .map(|master| master.frame_count)
            .collect::<Vec<_>>(),
        [2, 3, 3, 3, 3]
    );
    assert_eq!(
        file_names(&folder),
        [
            "master-bias.fits",
            "master-dark-180s.fits",
            "master-dark-60s.fits",
            "master-flat-CL.fits",
            "master-flat-DB.fits"
        ]
    );

    // The name of each slot goes in front of its kind and set; a slot without one keeps its fixed name.
    let named = root.join("named");
    let names = BTreeMap::from([
        (
            MasterSlot::new(MasterKind::Bias, None, None),
            "Night 1".to_string(),
        ),
        (
            MasterSlot::new(MasterKind::Dark, Some("60"), None),
            "Night 2".to_string(),
        ),
        (
            MasterSlot::new(MasterKind::Dark, Some("180"), None),
            "Night 3".to_string(),
        ),
        (
            MasterSlot::new(MasterKind::Flat, Some("CL"), None),
            "Night 4".to_string(),
        ),
    ]);
    build_masters(
        &session,
        &StackingSettings {
            project_masters: Some(ProjectMasters::new(named.clone())),
            built_master_names: names,
            ..no_trails()
        },
    );
    assert_eq!(
        file_names(&named),
        [
            "Night 1 – Bias.fits",
            "Night 2 – Dark 60 s.fits",
            "Night 3 – Dark 180 s.fits",
            "Night 4 – Flat CL.fits",
            "master-flat-DB.fits"
        ]
    );
}

#[test]
fn the_names_of_masters_are_no_part_of_the_cache_key() {
    let root = TempDir::new();
    night(root.path());
    write(
        &(0..2)
            .map(|_| frame(&spec(FrameType::Bias, None, 0.0)))
            .collect::<Vec<_>>(),
        "b",
        &root.join("bias"),
    );
    let session = session_of(&files_in(root.path(), &["bias", "darks", "flats"]));
    let cache = root.join("cache");
    let folder = root.join("masters");
    let slots = [
        MasterSlot::new(MasterKind::Bias, None, None),
        MasterSlot::new(MasterKind::Dark, Some("60"), None),
        MasterSlot::new(MasterKind::Dark, Some("180"), None),
        MasterSlot::new(MasterKind::Flat, Some("CL"), None),
        MasterSlot::new(MasterKind::Flat, Some("DB"), None),
    ];
    let build = |name: &str| -> BTreeMap<String, bool> {
        let settings = StackingSettings {
            project_masters: Some(ProjectMasters::new(folder.clone())),
            built_master_names: slots
                .iter()
                .map(|slot| (slot.clone(), name.to_string()))
                .collect(),
            cache_directory: Some(cache.clone()),
            trail_removal: TrailRemoval::Automatic,
            ..StackingSettings::default()
        };
        build_masters(&session, &settings).1.finished()
    };

    let first = build("April");
    assert!(
        first.len() == 5 && first.values().all(|reused| !reused),
        "{first:?}"
    );
    // Another name is no reason to build a master again, yet the files of both names are kept.
    let second = build("May");
    assert!(
        second.keys().eq(first.keys()) && second.values().all(|reused| *reused),
        "{second:?}"
    );
    let files = file_names(&folder);
    assert_eq!(
        files
            .iter()
            .filter(|name| name.starts_with("April – "))
            .count(),
        5
    );
    assert_eq!(
        files
            .iter()
            .filter(|name| name.starts_with("May – "))
            .count(),
        5
    );
}

#[test]
fn the_project_lists_each_built_master_by_what_it_is() {
    let root = TempDir::new();
    let session = night(root.path());
    let masters = root.join("masters");
    run(
        &session,
        &StackingSettings {
            project_masters: Some(ProjectMasters::new(masters.clone())),
            ..no_trails()
        },
    );

    let entries = ProjectMasters::new(masters).masters();

    let mut names: Vec<String> = entries.iter().map(|entry| entry.name.clone()).collect();
    names.sort();
    assert_eq!(names, ["Dark 180 s", "Dark 60 s", "Flat CL", "Flat DB"]);
    let ids: std::collections::BTreeSet<&String> = entries.iter().map(|entry| &entry.id).collect();
    assert_eq!(ids.len(), 4);
}
