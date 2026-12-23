//! Port of the "masters without lights", skip and plan tests of Swift's `PipelineTests` (SIDEREA-247).

mod common;
mod pipeline_support;

use std::collections::BTreeMap;
use std::path::PathBuf;

use common::TempDir;
use pipeline_support::*;
use stack_core::FrameType;
use stack_io::{FitsReader, FitsWriter, ImageReader, ImageWriter};
use stack_stacking::FrameGroup;
use stack_stacking::calibration_sets::MasterSlot;
use stack_stacking::calibration_step::CalibrationStep;
use stack_stacking::debayer_step::DebayerStep;
use stack_stacking::error::StackingError;
use stack_stacking::master_frame_step::{MasterFrameKind, MasterFrameStep};
use stack_stacking::master_library::{MasterKind, MasterLibrary};
use stack_stacking::project_masters::ProjectMasters;
use stack_stacking::stacking_pipeline::StackingPipeline;
use stack_stacking::stacking_session::StackingSession;
use stack_stacking::stacking_settings::StackingSettings;
use stack_stacking::step::{StackingEvent, StackingStep};

use stack_stacking::alignment::AlignmentStep;
use stack_stacking::integration_step::IntegrationStep;

fn bias() -> MasterSlot {
    MasterSlot::new(MasterKind::Bias, None, None)
}
fn dark() -> MasterSlot {
    MasterSlot::new(MasterKind::Dark, Some("60"), None)
}
fn flat() -> MasterSlot {
    MasterSlot::new(MasterKind::Flat, Some("L"), None)
}

fn file_names(folder: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .expect("a folder")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn skipped_names(events: &Events) -> Vec<String> {
    events
        .skipped()
        .into_iter()
        .map(|(frame, _)| frame.file_name().unwrap().to_string_lossy().into_owned())
        .collect()
}

#[test]
fn skips_calibration_frames_and_lights_of_the_wrong_size_and_announces_the_steps_that_run() {
    let root = TempDir::new();
    write_lights(4, &root.join("lights"));
    let small_light = write_flat(
        "light-small.fits",
        &root.join("lights"),
        64,
        48,
        1,
        FrameType::Light,
    );
    for index in 0..2 {
        write_flat(
            &format!("flat{index}.fits"),
            &root.join("flats"),
            WIDTH,
            HEIGHT,
            1,
            FrameType::Flat,
        );
    }
    let small_flat = write_flat(
        "flat-small.fits",
        &root.join("flats"),
        64,
        48,
        1,
        FrameType::Flat,
    );
    let mut files: Vec<PathBuf> = std::fs::read_dir(root.join("lights"))
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .collect();
    files.extend(
        std::fs::read_dir(root.join("flats"))
            .unwrap()
            .flatten()
            .map(|entry| entry.path()),
    );
    let session = session_of(&files);
    assert_eq!(session.frames_of(FrameGroup::Lights).len(), 5);
    assert_eq!(session.frames_of(FrameGroup::Flats).len(), 3);

    let (result, events) = perform(&session, &no_trails());

    // Both odd-sized files are named in a skipped event; the rest of the run is not affected.
    let skipped = events.skipped();
    let mut names: Vec<String> = skipped_names(&events);
    names.sort();
    let mut expected = vec![
        small_light
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned(),
        small_flat
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned(),
    ];
    expected.sort();
    assert_eq!(names, expected);
    assert!(
        skipped
            .iter()
            .all(|(_, reason)| reason.contains("64×48")
                && reason.contains(&format!("{WIDTH}×{HEIGHT}"))),
        "{skipped:?}"
    );
    assert_eq!(
        (result.image().width(), result.image().height()),
        (WIDTH, HEIGHT)
    );
    assert_eq!(
        result
            .image()
            .metadata
            .header_cards
            .get("NCOMBINE")
            .map(String::as_str),
        Some("4")
    );

    // Only the flat master (from the two usable flats) is announced, and it is exactly what ran.
    let announced = StackingPipeline::steps(&session, &no_trails());
    assert_eq!(
        announced,
        vec![
            MasterFrameStep::new(MasterFrameKind::Flat { bias: None }).name(),
            CalibrationStep::default().name(),
            DebayerStep::default().name(),
            AlignmentStep::default().name(),
            IntegrationStep::default().name(),
        ]
    );
    assert_eq!(events.reported_steps(), announced);
}

#[test]
fn every_step_announces_its_start_and_end_and_the_integrations_report_their_rejections_per_original_frame()
 {
    let root = TempDir::new();
    let lights = write_lights(4, &root.join("lights"));
    let mut files = lights.clone();
    for index in 0..2 {
        files.push(write_flat(
            &format!("flat{index}.fits"),
            &root.join("flats"),
            WIDTH,
            HEIGHT,
            1,
            FrameType::Flat,
        ));
    }
    let session = session_of(&files);

    let (_, events) = perform(&session, &no_trails());

    let announced = StackingPipeline::steps(&session, &no_trails());
    let all = events.all();
    let started: Vec<String> = all
        .iter()
        .filter_map(|event| match event {
            StackingEvent::StepStarted { step, .. } => Some(step.clone()),
            _ => None,
        })
        .collect();
    let finished: Vec<String> = all
        .iter()
        .filter_map(|event| match event {
            StackingEvent::StepFinished {
                step,
                reused: false,
            } => Some(step.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(started, announced);
    assert_eq!(finished, announced);
    // The flat master integrates 2 flats, the final step the 4 lights, under the files the user added.
    let rejections: Vec<Vec<String>> = all
        .iter()
        .filter_map(|event| match event {
            StackingEvent::Rejections { counts, .. } => Some(
                counts
                    .iter()
                    .map(|count| {
                        count
                            .frame
                            .file_name()
                            .unwrap()
                            .to_string_lossy()
                            .into_owned()
                    })
                    .collect(),
            ),
            _ => None,
        })
        .collect();
    assert_eq!(rejections.iter().map(Vec::len).collect::<Vec<_>>(), [2, 4]);
    let mut reported = rejections[1].clone();
    reported.sort();
    let mut expected: Vec<String> = lights
        .iter()
        .map(|light| light.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    expected.sort();
    assert_eq!(reported, expected);
}

#[test]
fn a_frame_of_the_light_size_with_other_channels_is_skipped_and_the_reason_names_the_channels() {
    let root = TempDir::new();
    let mut files = write_lights(4, &root.join("lights"));
    for index in 0..2 {
        files.push(write_flat(
            &format!("flat{index}.fits"),
            &root.join("flats"),
            WIDTH,
            HEIGHT,
            1,
            FrameType::Flat,
        ));
    }
    // Same size as the lights, but three channels instead of one.
    let rgb_flat = write_flat(
        "flat-rgb.fits",
        &root.join("flats"),
        WIDTH,
        HEIGHT,
        3,
        FrameType::Flat,
    );
    files.push(rgb_flat.clone());
    let session = session_of(&files);

    let (result, events) = perform(&session, &no_trails());

    let skipped = events.skipped();
    assert_eq!(skipped.len(), 1, "{skipped:?}");
    assert_eq!(skipped[0].0.file_name(), rgb_flat.file_name());
    let reason = &skipped[0].1;
    assert!(reason.contains("channels"), "reason = {reason}");
    assert!(
        reason.contains("RGB") && reason.contains("Mono"),
        "reason = {reason}"
    );
    assert_eq!(
        (result.image().width(), result.image().height()),
        (WIDTH, HEIGHT)
    );
}

#[test]
fn an_empty_session_has_no_steps_and_darks_alone_only_build_a_master() {
    let root = TempDir::new();
    let empty = StackingSession::new();
    assert!(!empty.builds_masters_only());
    assert!(StackingPipeline::steps(&empty, &no_trails()).is_empty());
    assert!(matches!(
        run_error(&empty, &no_trails()),
        StackingError::NoFrames
    ));

    // Darks alone are no stack, but a master dark.
    let dark = write_flat("dark0.fits", root.path(), WIDTH, HEIGHT, 1, FrameType::Dark);
    let darks_only = session_of(&[dark]);
    assert_eq!(darks_only.frames_of(FrameGroup::Darks).len(), 1);
    assert!(darks_only.frames_of(FrameGroup::Lights).is_empty());
    assert!(darks_only.builds_masters_only());
    assert_eq!(
        StackingPipeline::steps(&darks_only, &no_trails()),
        vec![MasterFrameStep::new(MasterFrameKind::Dark { bias: None }).name()]
    );
    assert!(matches!(
        run_error(&darks_only, &no_trails()),
        StackingError::NoFrames
    ));
}

#[test]
fn a_run_has_work_with_lights_or_with_frames_to_build_a_master_from() {
    let root = TempDir::new();
    assert!(!StackingPipeline::has_work(
        &StackingSession::new(),
        &no_trails()
    ));

    // A finished master file alone has nothing to build.
    let master = write_master("master-dark.fits", &root.join("finished"), FrameType::Dark);
    let finished = session_of(&[master]);
    assert!(finished.builds_masters_only());
    assert!(!StackingPipeline::has_work(&finished, &no_trails()));

    // Flats without lights are built into a master.
    let flat = write_flat(
        "flat0.fits",
        &root.join("flats"),
        WIDTH,
        HEIGHT,
        1,
        FrameType::Flat,
    );
    assert!(StackingPipeline::has_work(
        &session_of(&[flat]),
        &no_trails()
    ));

    // Lights are stacked.
    let light = write_flat(
        "light0.fits",
        &root.join("lights"),
        WIDTH,
        HEIGHT,
        1,
        FrameType::Light,
    );
    assert!(StackingPipeline::has_work(
        &session_of(&[light]),
        &no_trails()
    ));
}

#[test]
fn without_lights_only_the_master_steps_are_listed_and_run() {
    let root = TempDir::new();
    let session = session_without_lights(root.path());
    // Library masters assigned to the project play no part: every kind is built from the frames.
    let premade = stack_stacking::master_matching::PremadeMasters::of_kinds(
        None,
        Some(write_master(
            "dark.fits",
            &root.join("library"),
            FrameType::Dark,
        )),
        None,
    );
    let settings = StackingSettings {
        premade_masters: premade,
        ..no_trails()
    };

    let announced = StackingPipeline::steps(&session, &settings);
    assert_eq!(
        announced,
        vec![
            MasterFrameStep::new(MasterFrameKind::Bias).name(),
            MasterFrameStep::new(MasterFrameKind::Dark { bias: None }).name(),
            MasterFrameStep::new(MasterFrameKind::Flat { bias: None }).name(),
        ]
    );

    let (masters, events) = build_masters(&session, &settings);
    assert_eq!(events.reported_steps(), announced);
    assert_eq!(
        masters.iter().map(|master| master.kind).collect::<Vec<_>>(),
        [MasterKind::Bias, MasterKind::Dark, MasterKind::Flat]
    );
    assert_eq!(
        masters
            .iter()
            .map(|master| master.frame_count)
            .collect::<Vec<_>>(),
        [2, 2, 2]
    );
    assert_eq!(
        masters
            .iter()
            .map(|master| master.title.as_str())
            .collect::<Vec<_>>(),
        ["Bias", "Dark 60 s", "Flat L"]
    );
    // Nothing asked to keep them: neither saved nor in a library.
    assert!(
        masters
            .iter()
            .all(|master| master.saved_to.is_none() && !master.added_to_library)
    );
    // The stack itself still needs lights.
    assert!(matches!(
        run_error(&session, &settings),
        StackingError::NoFrames
    ));
}

#[test]
fn masters_built_without_lights_go_into_the_library_and_the_save_folder() {
    let root = TempDir::new();
    let session = session_without_lights(root.path());
    let library = MasterLibrary::new(root.join("library"));
    let saved = root.join("saved");
    let settings = StackingSettings {
        project_masters: Some(ProjectMasters::new(saved.clone())),
        add_built_masters_to: Some(library.clone()),
        built_master_name_prefix: Some("Flats".to_string()),
        ..no_trails()
    };

    let (masters, _) = build_masters(&session, &settings);

    let mut names: Vec<String> = library
        .masters()
        .unwrap()
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    names.sort();
    assert_eq!(
        names,
        ["Flats – Bias", "Flats – Dark 60 s", "Flats – Flat L"]
    );
    assert!(masters.iter().all(|master| master.added_to_library));
    assert!(masters.iter().all(|master| {
        master
            .saved_to
            .as_ref()
            .and_then(|file| file.parent())
            .and_then(|folder| folder.file_name())
            == saved.file_name()
    }));
    let mut written: Vec<String> = masters
        .iter()
        .filter_map(|master| {
            master
                .saved_to
                .as_ref()?
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .collect();
    written.sort();
    assert_eq!(written, file_names(&saved));
    assert_eq!(file_names(&saved).len(), 3);
    // The dark was built over the master bias.
    let dark = library
        .masters()
        .unwrap()
        .into_iter()
        .find(|entry| entry.kind == MasterKind::Dark)
        .expect("a dark");
    assert!(dark.is_bias_subtracted);
}

#[test]
fn building_twice_into_the_same_masters_folder_replaces_the_files_instead_of_duplicating_them() {
    let root = TempDir::new();
    let session = session_without_lights(root.path());
    let folder = root.join("masters");
    let settings = StackingSettings {
        project_masters: Some(ProjectMasters::new(folder.clone())),
        ..no_trails()
    };

    let first = build_masters(&session, &settings).0;
    let second = build_masters(&session, &settings).0;

    let expected = ["master-bias.fits", "master-dark.fits", "master-flat.fits"];
    assert_eq!(file_names(&folder), expected);
    let saved = |masters: &[stack_stacking::stacking_pipeline::BuiltMaster]| -> Vec<PathBuf> {
        masters
            .iter()
            .filter_map(|master| master.saved_to.clone())
            .collect()
    };
    assert_eq!(
        saved(&second)
            .iter()
            .filter_map(|file| file.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .collect::<Vec<_>>(),
        expected
    );
    assert_eq!(saved(&second), saved(&first));
    assert_eq!(
        ProjectMasters::new(folder)
            .masters()
            .iter()
            .map(|entry| entry.kind)
            .collect::<Vec<_>>(),
        [MasterKind::Bias, MasterKind::Dark, MasterKind::Flat]
    );
}

#[test]
fn each_slots_name_turns_its_fixed_file_name_into_name_and_kind() {
    let root = TempDir::new();
    let session = session_without_lights(root.path());
    let folder = root.join("masters");
    let names = BTreeMap::from([
        (bias(), "2026-04-18".to_string()),
        (dark(), "2026-04-20 NGC281".to_string()),
        (flat(), "2026-05-01".to_string()),
    ]);
    let settings = StackingSettings {
        project_masters: Some(ProjectMasters::new(folder.clone())),
        built_master_names: names,
        ..no_trails()
    };

    let masters = build_masters(&session, &settings).0;

    let expected = [
        "2026-04-18 – Bias.fits",
        "2026-04-20 NGC281 – Dark 60 s.fits",
        "2026-05-01 – Flat L.fits",
    ];
    assert_eq!(file_names(&folder), expected);
    let saved: Vec<String> = masters
        .iter()
        .filter_map(|master| {
            master
                .saved_to
                .as_ref()?
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .collect();
    assert_eq!(saved, expected);
    assert_eq!(
        ProjectMasters::new(folder)
            .masters()
            .iter()
            .map(|entry| entry.kind)
            .collect::<Vec<_>>(),
        [MasterKind::Bias, MasterKind::Dark, MasterKind::Flat]
    );
}

#[test]
fn a_slot_without_a_name_keeps_its_fixed_file_name() {
    let root = TempDir::new();
    let session = session_without_lights(root.path());
    let folder = root.join("masters");
    // A name made of nothing but blanks counts as none.
    let settings = StackingSettings {
        project_masters: Some(ProjectMasters::new(folder.clone())),
        built_master_names: BTreeMap::from([
            (bias(), "April".to_string()),
            (flat(), "  ".to_string()),
        ]),
        ..no_trails()
    };

    build_masters(&session, &settings);

    assert_eq!(
        file_names(&folder),
        ["April – Bias.fits", "master-dark.fits", "master-flat.fits"]
    );
}

#[test]
fn a_different_name_adds_another_set_and_the_same_name_replaces_it() {
    let root = TempDir::new();
    let session = session_without_lights(root.path());
    let folder = root.join("masters");
    let build = |name: Option<&str>| {
        let names = name.map_or_else(BTreeMap::new, |name| {
            BTreeMap::from([
                (bias(), name.to_string()),
                (dark(), name.to_string()),
                (flat(), name.to_string()),
            ])
        });
        build_masters(
            &session,
            &StackingSettings {
                project_masters: Some(ProjectMasters::new(folder.clone())),
                built_master_names: names,
                ..no_trails()
            },
        );
    };
    let bias_level = |name: &str| FitsReader.read(&folder.join(name)).unwrap().pixels()[0];

    build(Some("April"));
    assert_eq!(file_names(&folder).len(), 3);
    assert!((bias_level("April – Bias.fits") - 0.5).abs() < 1e-6);
    build(Some("May"));
    assert_eq!(file_names(&folder).len(), 6);
    // The bias frames change before the second "April" build, so a replaced file is told from an untouched one.
    for index in 0..2 {
        write_typed(
            &format!("bias{index}.fits"),
            &root.join("bias"),
            WIDTH,
            HEIGHT,
            1,
            FrameType::Bias,
            None,
        );
        let path = root.join("bias").join(format!("bias{index}.fits"));
        let mut image = FitsReader.read(&path).unwrap();
        image.pixels_mut().fill(0.3);
        FitsWriter.write(&image, &path).unwrap();
    }
    build(Some("April"));
    assert_eq!(file_names(&folder).len(), 6);
    assert!((bias_level("April – Bias.fits") - 0.3).abs() < 1e-6);
    assert!((bias_level("May – Bias.fits") - 0.5).abs() < 1e-6);
    // Without names the fixed names are used, a set of their own.
    build(None);
    assert_eq!(file_names(&folder).len(), 9);
    assert!(file_names(&folder).contains(&"master-dark.fits".to_string()));
    build(Some("  "));
    assert_eq!(file_names(&folder).len(), 9);
}

#[test]
fn the_slots_name_is_also_its_library_name_instead_of_the_project_name() {
    let root = TempDir::new();
    let session = session_without_lights(root.path());
    let library = MasterLibrary::new(root.join("library"));
    let settings = StackingSettings {
        add_built_masters_to: Some(library.clone()),
        built_master_name_prefix: Some("Project".to_string()),
        built_master_names: BTreeMap::from([
            (bias(), "2026-04-18".to_string()),
            (dark(), "2026-04-20 NGC281".to_string()),
        ]),
        ..StackingSettings::default()
    };

    build_masters(&session, &settings);
    // The flat has no name of its own and keeps the project name as the prefix.
    let mut names: Vec<String> = library
        .masters()
        .unwrap()
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "2026-04-18 – Bias",
            "2026-04-20 NGC281 – Dark 60 s",
            "Project – Flat L"
        ]
    );

    // Blank names keep the project name for everything.
    let other = MasterLibrary::new(root.join("other"));
    build_masters(
        &session,
        &StackingSettings {
            add_built_masters_to: Some(other.clone()),
            built_master_name_prefix: Some("Project".to_string()),
            built_master_names: BTreeMap::from([
                (bias(), " ".to_string()),
                (dark(), String::new()),
                (flat(), "\n".to_string()),
            ]),
            ..StackingSettings::default()
        },
    );
    let mut names: Vec<String> = other
        .masters()
        .unwrap()
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    names.sort();
    assert_eq!(
        names,
        ["Project – Bias", "Project – Dark 60 s", "Project – Flat L"]
    );
}

#[test]
fn without_lights_frames_of_another_size_than_the_first_bias_are_skipped() {
    let root = TempDir::new();
    let mut files = frames_of(&session_without_lights(root.path()));
    let big = write_flat(
        "flatbig.fits",
        &root.join("other"),
        64,
        48,
        1,
        FrameType::Flat,
    );
    files.push(big.clone());
    let session = session_of(&files);

    let (masters, events) = build_masters(&session, &no_trails());

    let skipped = events.skipped();
    assert_eq!(
        skipped
            .iter()
            .map(|(frame, _)| frame.clone())
            .collect::<Vec<_>>(),
        [big]
    );
    assert_eq!(
        masters
            .iter()
            .find(|master| master.kind == MasterKind::Flat)
            .map(|master| master.frame_count),
        Some(2)
    );
}

#[test]
fn without_lights_an_rgb_flat_next_to_mono_bias_is_skipped_and_the_reason_names_the_channels() {
    let root = TempDir::new();
    let mut files = frames_of(&session_without_lights(root.path()));
    let rgb = write_flat(
        "flatrgb.fits",
        &root.join("other"),
        WIDTH,
        HEIGHT,
        3,
        FrameType::Flat,
    );
    files.push(rgb.clone());
    let session = session_of(&files);

    let (masters, events) = build_masters(&session, &no_trails());

    let skipped = events.skipped();
    assert_eq!(skipped.len(), 1);
    assert_eq!(skipped[0].0, rgb);
    assert!(
        skipped[0].1.contains("RGB") && skipped[0].1.contains("Mono"),
        "reason = {}",
        skipped[0].1
    );
    assert_eq!(
        masters
            .iter()
            .find(|master| master.kind == MasterKind::Flat)
            .map(|master| master.frame_count),
        Some(2)
    );
}

#[test]
fn building_masters_refuses_a_session_with_lights() {
    let root = TempDir::new();
    let session = night_session(root.path());
    assert!(!session.frames_of(FrameGroup::Lights).is_empty());
    let result = StackingPipeline::build_masters(
        &session,
        &no_trails(),
        std::sync::Arc::new(stack_io::ImageFormatRegistry::portable()),
        &stack_stacking::cancellation::CancellationFlag::new(),
        std::sync::Arc::new(|_| {}),
    );
    assert!(matches!(result, Err(StackingError::NoFrames)));
}

#[test]
fn without_lights_a_failed_add_to_the_library_is_a_log_line_and_the_masters_are_still_returned() {
    let root = TempDir::new();
    let session = session_without_lights(root.path());
    // A file where the library's folder should be: every add fails.
    let blocked = root.join("library");
    std::fs::write(&blocked, "not a folder").unwrap();
    let settings = StackingSettings {
        add_built_masters_to: Some(MasterLibrary::new(blocked)),
        built_master_name_prefix: Some("Flats".to_string()),
        ..no_trails()
    };

    let (masters, events) = build_masters(&session, &settings);

    assert_eq!(
        masters.iter().map(|master| master.kind).collect::<Vec<_>>(),
        [MasterKind::Bias, MasterKind::Dark, MasterKind::Flat]
    );
    assert!(
        masters
            .iter()
            .all(|master| !master.added_to_library && master.saved_to.is_none())
    );
    let messages = events.messages();
    assert_eq!(
        messages
            .iter()
            .filter(|text| text.contains("could not be added"))
            .count(),
        3,
        "{messages:?}"
    );
    assert!(!messages.iter().any(|text| text.contains("added to the master library") && !text.contains("could not")));
}

#[test]
fn a_single_master_file_without_lights_leaves_nothing_to_build() {
    let root = TempDir::new();
    let master = write_master("master-dark.fits", root.path(), FrameType::Dark);
    let session = session_of(&[master]);

    assert!(StackingPipeline::steps(&session, &no_trails()).is_empty());
    assert!(matches!(
        run_error(&session, &no_trails()),
        StackingError::NoFrames
    ));
    // The checks say so instead of announcing a run that only builds masters.
    let messages: Vec<String> = session
        .warnings()
        .into_iter()
        .map(|warning| warning.message)
        .collect();
    assert!(
        messages
            .iter()
            .any(|text| text.contains("nothing to build")),
        "{messages:?}"
    );
    assert!(
        !messages
            .iter()
            .any(|text| text.contains("this run only builds master frames"))
    );
}

#[test]
fn one_finished_master_flat_per_filter_without_lights_leaves_nothing_to_build() {
    let root = TempDir::new();
    // Two flats, but each is the finished master of its own filter: every set is a single master file.
    let masters: Vec<PathBuf> = ["CL", "DB"]
        .iter()
        .map(|filter| {
            let path = write_typed(
                &format!("master-flat-{filter}.fits"),
                root.path(),
                WIDTH,
                HEIGHT,
                1,
                FrameType::Flat,
                Some(filter),
            );
            let mut image = FitsReader.read(&path).unwrap();
            image
                .metadata
                .header_cards
                .insert("MASTER".to_string(), "T".to_string());
            FitsWriter.write(&image, &path).unwrap();
            path
        })
        .collect();
    let session = session_of(&masters);

    assert!(!StackingPipeline::has_work(&session, &no_trails()));
    assert!(StackingPipeline::steps(&session, &no_trails()).is_empty());
    let messages: Vec<String> = session
        .warnings()
        .into_iter()
        .map(|warning| warning.message)
        .collect();
    assert!(
        messages
            .iter()
            .any(|text| text.contains("nothing to build")),
        "{messages:?}"
    );
    assert!(
        !messages
            .iter()
            .any(|text| text.contains("this run only builds master frames"))
    );
}

#[test]
fn lights_alone_without_cosmetics_only_align_and_integrate() {
    let root = TempDir::new();
    let session = session_of(&write_lights(3, root.path()));
    let settings = StackingSettings {
        corrects_cosmetics: false,
        ..no_trails()
    };

    // The mosaic lights name RGGB, so they are debayered; there are no masters and nothing to calibrate.
    let announced = StackingPipeline::steps(&session, &settings);
    assert_eq!(
        announced,
        vec![
            DebayerStep::default().name(),
            AlignmentStep::default().name(),
            IntegrationStep::default().name()
        ]
    );
    // With cosmetics on, the same lights get a calibration step.
    assert_eq!(
        StackingPipeline::steps(&session, &no_trails()).first(),
        Some(&CalibrationStep::default().name())
    );

    let (result, events) = perform(&session, &settings);
    assert_eq!(events.reported_steps(), announced);
    assert_eq!(result.image().channel_count(), 3);
    assert!(events.messages().is_empty());
}

#[test]
fn mono_lights_without_pattern_skip_debayer() {
    let root = TempDir::new();
    let mut light = mosaic(&[], FrameType::Light, 60.0, 1);
    light.metadata.bayer_pattern = None;
    let path = root.join("mono.fits");
    FitsWriter.write(&light, &path).unwrap();
    let session = session_of(&[path]);

    let settings = StackingSettings {
        corrects_cosmetics: false,
        ..no_trails()
    };
    assert_eq!(
        StackingPipeline::steps(&session, &settings),
        vec![
            AlignmentStep::default().name(),
            IntegrationStep::default().name()
        ]
    );
    // The user's choice in the settings brings the debayer step back.
    let overridden = StackingSettings {
        bayer_override: Some(stack_core::BayerPattern::Rggb),
        ..settings
    };
    assert_eq!(
        StackingPipeline::steps(&session, &overridden),
        vec![
            DebayerStep::default().name(),
            AlignmentStep::default().name(),
            IntegrationStep::default().name()
        ]
    );
}
