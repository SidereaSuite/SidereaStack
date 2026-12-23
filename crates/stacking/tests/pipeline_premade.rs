//! Port of the premade-master, library and skipped-frame tests of Swift's `PipelineTests` (SIDEREA-247).

mod common;
mod pipeline_support;

use std::collections::BTreeSet;
use std::path::PathBuf;

use common::TempDir;
use pipeline_support::*;
use stack_core::FrameType;
use stack_io::{FitsReader, ImageReader};
use stack_stacking::FrameGroup;
use stack_stacking::alignment::AlignmentStep;
use stack_stacking::calibration_step::CalibrationStep;
use stack_stacking::debayer_step::DebayerStep;
use stack_stacking::integration_step::IntegrationStep;
use stack_stacking::master_frame_step::{MasterFrameKind, MasterFrameStep};
use stack_stacking::master_library::{MasterKind, MasterLibrary};
use stack_stacking::master_matching::PremadeMasters;
use stack_stacking::project_masters::ProjectMasters;
use stack_stacking::stacking_pipeline::StackingPipeline;
use stack_stacking::stacking_session::StackingSession;
use stack_stacking::stacking_settings::StackingSettings;
use stack_stacking::step::StackingStep;

/// A master of the scene's size, as the library keeps it (`BIASSUB` for a dark with the bias removed).
fn write_premade(
    name: &str,
    directory: &std::path::Path,
    frame_type: FrameType,
    bias_subtracted: bool,
) -> PathBuf {
    let path = write_master(name, directory, frame_type);
    if bias_subtracted {
        let mut image = FitsReader.read(&path).unwrap();
        image
            .metadata
            .header_cards
            .insert("BIASSUB".to_string(), "T".to_string());
        write_image(&image, &path);
    }
    path
}

fn write_image(image: &stack_core::ImageBuffer, path: &std::path::Path) {
    use stack_io::{FitsWriter, ImageWriter};
    FitsWriter.write(image, path).unwrap();
}

/// Lights, two darks and two flats on disk, and the session that holds them.
fn session_with_darks_and_flats(root: &std::path::Path) -> StackingSession {
    let mut files = write_lights(3, &root.join("lights"));
    for index in 0..2 {
        files.push(write_flat(
            &format!("dark{index}.fits"),
            &root.join("darks"),
            WIDTH,
            HEIGHT,
            1,
            FrameType::Dark,
        ));
        files.push(write_flat(
            &format!("flat{index}.fits"),
            &root.join("flats"),
            WIDTH,
            HEIGHT,
            1,
            FrameType::Flat,
        ));
    }
    session_of(&files)
}

fn names_of(masters: &[stack_stacking::master_library::MasterEntry]) -> BTreeSet<String> {
    masters.iter().map(|entry| entry.name.clone()).collect()
}

#[test]
fn a_single_master_file_is_used_as_it_is_instead_of_building_one() {
    let root = TempDir::new();
    let mut files = write_lights(3, &root.join("lights"));
    let master = write_premade(
        "master-dark.fits",
        &root.join("darks"),
        FrameType::Dark,
        false,
    );
    files.push(master.clone());
    let session = session_of(&files);
    assert_eq!(session.frames_of(FrameGroup::Darks).len(), 1);

    let announced = StackingPipeline::steps(&session, &no_trails());
    assert!(
        !announced.contains(&MasterFrameStep::new(MasterFrameKind::Dark { bias: None }).name())
    );
    assert_eq!(
        announced,
        vec![
            CalibrationStep::default().name(),
            DebayerStep::default().name(),
            AlignmentStep::default().name(),
            IntegrationStep::default().name()
        ]
    );

    let (_, events) = perform(&session, &no_trails());
    let messages = events.messages();
    // The master is announced, then the calibration says it applies it.
    assert_eq!(messages.len(), 2, "{messages:?}");
    assert!(messages[0].contains(master.file_name().unwrap().to_str().unwrap()));
    assert!(messages[1].contains(&CalibrationStep::default().name()));
    assert_eq!(events.reported_steps(), announced);
}

#[test]
fn premade_masters_replace_their_master_steps_and_are_not_listed_or_built() {
    let root = TempDir::new();
    let mut files = write_lights(3, &root.join("lights"));
    // Frames for all three kinds are in the project, but all three masters are premade.
    for (folder, frame_type) in [
        ("bias", FrameType::Bias),
        ("darks", FrameType::Dark),
        ("flats", FrameType::Flat),
    ] {
        for index in 0..2 {
            files.push(write_flat(
                &format!("{folder}{index}.fits"),
                &root.join(folder),
                WIDTH,
                HEIGHT,
                1,
                frame_type,
            ));
        }
    }
    // One of them has the wrong size: nobody may complain about frames of a kind that is premade.
    files.push(write_flat(
        "darkbig.fits",
        &root.join("darks"),
        64,
        48,
        1,
        FrameType::Dark,
    ));
    let library = root.join("library");
    let premade = PremadeMasters::of_kinds(
        Some(write_premade("bias.fits", &library, FrameType::Bias, false)),
        Some(write_premade("dark.fits", &library, FrameType::Dark, true)),
        Some(write_premade("flat.fits", &library, FrameType::Flat, false)),
    );
    let session = session_of(&files);
    assert_eq!(session.frames_of(FrameGroup::Bias).len(), 2);
    assert_eq!(session.frames_of(FrameGroup::Darks).len(), 3);
    assert_eq!(session.frames_of(FrameGroup::Flats).len(), 2);

    // Without premade masters all three would be built.
    assert_eq!(StackingPipeline::steps(&session, &no_trails()).len(), 7);

    let settings = StackingSettings {
        premade_masters: premade,
        ..no_trails()
    };
    let announced = StackingPipeline::steps(&session, &settings);
    assert_eq!(
        announced,
        vec![
            CalibrationStep::default().name(),
            DebayerStep::default().name(),
            AlignmentStep::default().name(),
            IntegrationStep::default().name()
        ]
    );

    let (result, events) = perform(&session, &settings);
    assert_eq!(events.reported_steps(), announced);
    assert_eq!(
        result
            .image()
            .metadata
            .header_cards
            .get("NCOMBINE")
            .map(String::as_str),
        Some("3")
    );
    assert!(events.skipped().is_empty());
    // One line per premade master, naming the file, and the calibration's line; nothing was built.
    let messages = events.messages();
    assert_eq!(messages.len(), 4, "{messages:?}");
    assert!(messages.iter().any(|text| text.contains("dark.fits")));
    assert!(!messages.iter().any(|text| text.contains("built from")));
}

#[test]
fn a_premade_master_is_used_exactly_like_the_same_file_as_a_single_master_in_the_project() {
    let root = TempDir::new();
    let lights = write_lights(3, &root.join("lights"));
    let master = write_premade(
        "master-dark.fits",
        &root.join("library"),
        FrameType::Dark,
        false,
    );

    let premade_session = session_of(&lights);
    let mut in_project_files = lights.clone();
    in_project_files.push(master.clone());
    let in_project = session_of(&in_project_files);
    assert_eq!(in_project.frames_of(FrameGroup::Darks).len(), 1);

    let via_settings = perform(
        &premade_session,
        &StackingSettings {
            premade_masters: PremadeMasters::of_kinds(None, Some(master), None),
            ..no_trails()
        },
    );
    let via_project = perform(&in_project, &no_trails());
    assert_eq!(
        via_settings.0.image().pixels(),
        via_project.0.image().pixels()
    );
    assert_eq!(
        via_settings.1.reported_steps(),
        via_project.1.reported_steps()
    );
    // The master dark (0.5 everywhere) was really subtracted: the sky level of the scene would be about 0.2 without it.
    let middle = via_settings.0.image().pixels()[(HEIGHT / 2) * WIDTH + WIDTH / 2];
    assert!(middle < 0.0, "middle = {middle}");
}

#[test]
fn a_premade_bias_is_subtracted_from_the_darks_built_from_frames() {
    let root = TempDir::new();
    let mut files = write_lights(3, &root.join("lights"));
    for index in 0..2 {
        files.push(write_flat(
            &format!("dark{index}.fits"),
            &root.join("darks"),
            WIDTH,
            HEIGHT,
            1,
            FrameType::Dark,
        ));
    }
    let bias = write_premade("bias.fits", &root.join("library"), FrameType::Bias, false);
    let session = session_of(&files);

    let saved = root.join("saved");
    let settings = StackingSettings {
        project_masters: Some(ProjectMasters::new(saved.clone())),
        premade_masters: PremadeMasters::of_kinds(Some(bias), None, None),
        ..no_trails()
    };
    let announced = StackingPipeline::steps(&session, &settings);
    assert_eq!(
        announced,
        vec![
            MasterFrameStep::new(MasterFrameKind::Dark { bias: None }).name(),
            CalibrationStep::default().name(),
            DebayerStep::default().name(),
            AlignmentStep::default().name(),
            IntegrationStep::default().name()
        ]
    );
    let (_, events) = perform(&session, &settings);
    assert_eq!(events.reported_steps(), announced);

    // Only the dark was built, and with the bias removed so it can be scaled.
    let written: Vec<String> = std::fs::read_dir(&saved)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(written, ["master-dark.fits"]);
    let dark = FitsReader.read(&saved.join("master-dark.fits")).unwrap();
    assert!(MasterFrameStep::is_bias_subtracted(&dark.metadata));
}

#[test]
fn masters_built_in_a_run_end_up_in_the_library_and_premade_ones_do_not() {
    let root = TempDir::new();
    let mut files = frames_of(&session_with_darks_and_flats(root.path()));
    // The bias frames are not built because a premade bias replaces them, and the premade one is in a library already: neither is
    // added again.
    for index in 0..2 {
        files.push(write_flat(
            &format!("bias{index}.fits"),
            &root.join("bias"),
            WIDTH,
            HEIGHT,
            1,
            FrameType::Bias,
        ));
    }
    let session = session_of(&files);
    let premade_bias = write_premade("bias.fits", &root.join("premade"), FrameType::Bias, false);
    let library = MasterLibrary::new(root.join("library"));
    let settings = StackingSettings {
        premade_masters: PremadeMasters::of_kinds(Some(premade_bias), None, None),
        add_built_masters_to: Some(library.clone()),
        built_master_name_prefix: Some("M31".to_string()),
        ..no_trails()
    };

    let (_, events) = perform(&session, &settings);

    let masters = library.masters().unwrap();
    let kinds: BTreeSet<MasterKind> = masters.iter().map(|entry| entry.kind).collect();
    assert_eq!(kinds, BTreeSet::from([MasterKind::Dark, MasterKind::Flat]));
    assert_eq!(masters.len(), 2);
    assert_eq!(
        names_of(&masters),
        BTreeSet::from(["M31 – Dark 60 s".to_string(), "M31 – Flat".to_string()])
    );
    // The copies are real masters of the run: a dark built over the premade bias keeps the bias removed.
    let dark = masters
        .iter()
        .find(|entry| entry.kind == MasterKind::Dark)
        .expect("a dark");
    assert!(dark.is_bias_subtracted && dark.source_frame_count == Some(2));
    assert!(library.url_for(dark).exists());
    // The log says what went in.
    let messages = events.messages();
    assert!(
        messages
            .iter()
            .any(|text| text.contains("M31 – Dark 60 s") && text.to_lowercase().contains("library")),
        "{messages:?}"
    );
}

#[test]
fn nothing_goes_into_the_library_when_the_run_is_not_asked_to() {
    let root = TempDir::new();
    let session = session_with_darks_and_flats(root.path());
    let library = MasterLibrary::new(root.join("library"));

    perform(&session, &no_trails());

    assert!(library.masters().unwrap().is_empty());
    assert!(!library.folder().exists());
}

#[test]
fn a_single_master_file_of_the_project_is_not_added_to_the_library() {
    let root = TempDir::new();
    let session = session_with_darks_and_flats(root.path());
    // One master among the darks replaces the two dark frames' integration; only the flats are built.
    let master = write_premade(
        "master-dark.fits",
        &root.join("master"),
        FrameType::Dark,
        false,
    );
    let mut files: Vec<PathBuf> = frames_of(&session)
        .into_iter()
        .filter(|file| {
            !file.starts_with(root.join("darks")) && !file.to_string_lossy().contains("/darks/")
        })
        .collect();
    files.push(master);
    let session = session_of(&files);
    let library = MasterLibrary::new(root.join("library"));

    perform(
        &session,
        &StackingSettings {
            add_built_masters_to: Some(library.clone()),
            ..no_trails()
        },
    );

    let kinds: Vec<MasterKind> = library
        .masters()
        .unwrap()
        .iter()
        .map(|entry| entry.kind)
        .collect();
    assert_eq!(kinds, [MasterKind::Flat]);
}

#[test]
fn a_failed_add_to_the_library_is_a_log_line_and_does_not_fail_the_stack() {
    let root = TempDir::new();
    let session = session_with_darks_and_flats(root.path());
    // A file where the library's folder should be: every add fails.
    let blocked = root.join("library");
    std::fs::write(&blocked, "not a folder").unwrap();
    let settings = StackingSettings {
        add_built_masters_to: Some(MasterLibrary::new(blocked)),
        built_master_name_prefix: Some("M31".to_string()),
        ..no_trails()
    };

    let (result, events) = perform(&session, &settings);

    assert_eq!(
        result
            .image()
            .metadata
            .header_cards
            .get("NCOMBINE")
            .map(String::as_str),
        Some("3")
    );
    let messages = events.messages();
    let failures: Vec<&String> = messages
        .iter()
        .filter(|text| text.contains("could not be added"))
        .collect();
    assert_eq!(failures.len(), 2, "{messages:?}");
    assert!(failures.iter().any(|text| text.contains("M31 – Dark 60 s")));
    assert!(failures.iter().any(|text| text.contains("M31 – Flat")));
    // No success line for a master that did not make it.
    assert!(!messages.iter().any(|text| text.contains("added to the master library") && !text.contains("could not")));
}

#[test]
fn a_frame_skipped_by_a_later_step_is_reported_under_its_original_file() {
    let root = TempDir::new();
    let lights = root.join("lights");
    let mut files = write_lights(4, &lights);
    // Same size and header as the others, but without a single star: alignment has to give up on it.
    let blank = write_flat("blank.fits", &lights, WIDTH, HEIGHT, 1, FrameType::Light);
    files.push(blank.clone());
    let session = session_of(&files);

    let (result, events) = perform(&session, &no_trails());

    let skipped: Vec<PathBuf> = events
        .skipped()
        .into_iter()
        .map(|(frame, _)| frame)
        .collect();
    assert_eq!(skipped, [blank], "{skipped:?}");
    assert_eq!(
        result
            .image()
            .metadata
            .header_cards
            .get("NCOMBINE")
            .map(String::as_str),
        Some("4")
    );
}

fn truncate(path: &std::path::Path) {
    let file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
    file.set_len(2880 + 100).unwrap();
}

#[test]
fn a_dark_or_flat_skipped_in_the_run_is_reported_under_the_file_the_session_knows() {
    let root = TempDir::new();
    // Another size than the lights: left out before any step runs. Named to sort behind the usable flats.
    let small_flat = write_flat(
        "flat2-small.fits",
        &root.join("flats"),
        64,
        48,
        1,
        FrameType::Flat,
    );
    // A dark whose header is fine but whose data is cut off, as after an interrupted copy: only the master step finds out when it
    // reads the frame.
    let cut_off = write_flat(
        "dark2-cut.fits",
        &root.join("darks"),
        WIDTH,
        HEIGHT,
        1,
        FrameType::Dark,
    );
    truncate(&cut_off);
    let mut files = frames_of(&session_with_darks_and_flats(root.path()));
    files.push(small_flat.clone());
    files.push(cut_off.clone());
    files.sort();
    files.dedup();
    let session = session_of(&files);

    let (result, events) = perform(&session, &no_trails());

    let skipped = events.skipped();
    let mut frames: Vec<PathBuf> = skipped.iter().map(|(frame, _)| frame.clone()).collect();
    frames.sort();
    let mut expected = vec![small_flat, cut_off.clone()];
    expected.sort();
    // The URLs the session knows, not copies in the run's working directory.
    assert_eq!(frames, expected);
    assert!(
        skipped
            .iter()
            .find(|(frame, _)| *frame == cut_off)
            .is_some_and(|(_, reason)| !reason.is_empty())
    );
    assert_eq!(
        result
            .image()
            .metadata
            .header_cards
            .get("NCOMBINE")
            .map(String::as_str),
        Some("3")
    );
}

#[test]
fn a_reused_run_reports_defective_lights_under_their_original_files_again() {
    let root = TempDir::new();
    let lights = root.join("lights");
    let mut files = write_lights(4, &lights);
    // Cut off after the header, as after an interrupted copy: the first step that reads the frame gives it up.
    let cut_off = write_flat("cut.fits", &lights, WIDTH, HEIGHT, 1, FrameType::Light);
    truncate(&cut_off);
    // Without a single star: only alignment, a later step working on copies, gives it up.
    let blank = write_flat("blank.fits", &lights, WIDTH, HEIGHT, 1, FrameType::Light);
    files.push(blank.clone());
    // The cut-off file has a good header, so the session reads it.
    files.push(cut_off.clone());
    let session = session_of(&files);
    let settings = StackingSettings {
        cache_directory: Some(root.join("cache")),
        ..no_trails()
    };

    let (first, first_events) = perform(&session, &settings);
    let (second, second_events) = perform(&session, &settings);

    let frames = |events: &Events| -> BTreeSet<PathBuf> {
        events
            .skipped()
            .into_iter()
            .map(|(frame, _)| frame)
            .collect()
    };
    let expected = BTreeSet::from([cut_off, blank]);
    assert_eq!(frames(&first_events), expected);
    // The second run took debayer and alignment from the cache and still names the files the user added.
    assert!(
        second_events
            .messages()
            .iter()
            .any(|text| text.contains("saved result"))
    );
    assert_eq!(frames(&second_events), expected);
    assert_eq!(second.image().pixels(), first.image().pixels());
}

#[test]
fn a_reused_master_step_does_not_claim_to_have_built_the_master_again() {
    let root = TempDir::new();
    let session = session_without_lights(root.path());
    let settings = StackingSettings {
        cache_directory: Some(root.join("cache")),
        ..no_trails()
    };

    let (_, first_events) = build_masters(&session, &settings);
    let (masters, second_events) = build_masters(&session, &settings);

    let count = |events: &Events, text: &str| {
        events
            .messages()
            .iter()
            .filter(|message| message.contains(text))
            .count()
    };
    assert_eq!(count(&first_events, "built from"), 3);
    assert_eq!(count(&second_events, "saved result"), 3);
    assert_eq!(
        count(&second_events, "built from"),
        0,
        "{:?}",
        second_events.messages()
    );
    // The masters are still handed on.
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
}
