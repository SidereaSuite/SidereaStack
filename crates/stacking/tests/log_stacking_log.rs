//! Swift: `StackingLogTests`. The run log: header, steps, tables, outcome.
//!
//! Not ported: `aMastersOnlyRunFinishesWithOneSummaryLinePerMaster` and the result lines of `aStackOfSeveralFilters...` built from
//! `StackedResult` (both need pipeline types; the second is ported with the result lines written by hand), the stack variant and
//! mosaic lines, and the analysis wording of the reference frame.

mod log_support;

use std::path::PathBuf;

use log_support::*;
use stack_core::BayerPattern;
use stack_stacking::alignment_report::{
    AlignmentGeometry, AlignmentStatus, FrameAlignment, FrameNormalization,
};
use stack_stacking::calibration_sets::MasterSlot;
use stack_stacking::master_library::MasterKind;
use stack_stacking::master_matching::PremadeMasters;
use stack_stacking::sigma_clipping::SigmaClipping;
use stack_stacking::stacking_log::{Outcome, StackingLog};
use stack_stacking::stacking_log_header::StackingLogHeader;
use stack_stacking::stacking_settings::{StackingSettings, TrailRemoval};
use stack_stacking::step::{FrameRejection, StackingEvent};
use stack_stacking::{FrameGroup, StackingSession};

fn sample_log() -> (String, Vec<String>) {
    let clock = FakeClock::new(start());
    let log = StackingLog::new(clock.clock(), utc());
    let settings = StackingSettings {
        clipping: SigmaClipping {
            low_sigma: 4.0,
            high_sigma: 3.0,
            ..SigmaClipping::default()
        },
        premade_masters: PremadeMasters::of_kinds(
            None,
            Some("/masters/master-dark.fits".into()),
            None,
        ),
        cache_directory: Some("/project/cache".into()),
        ..StackingSettings::default()
    };
    log.begin(StackingLogHeader::new(
        &session(),
        &settings,
        Some("M31"),
        Some("1.2 (34)"),
    ));

    log.record(&StackingEvent::Message(
        "Master Dark: using master-dark.fits as it is".into(),
    ));
    log.record(&StackingEvent::StepStarted {
        step: "Calibrate".into(),
        frame_count: 2,
    });
    clock.advance(148.0);
    log.record(&StackingEvent::Skipped {
        frame: path("light2.fits"),
        reason: "Size differs".into(),
    });
    log.record(&StackingEvent::StepFinished {
        step: "Calibrate".into(),
        reused: false,
    });
    log.record(&StackingEvent::StepStarted {
        step: "Align".into(),
        frame_count: 2,
    });
    log.record(&StackingEvent::StepFinished {
        step: "Align".into(),
        reused: true,
    });
    log.record(&StackingEvent::StepStarted {
        step: "Integrate".into(),
        frame_count: 2,
    });
    clock.advance(190.0);
    log.record(&StackingEvent::Rejections {
        counts: vec![
            FrameRejection::new(path("light1.fits"), 0, 1),
            FrameRejection::new(path("light2.fits"), 25, 100),
        ],
        samples_per_frame: 1000,
    });
    log.record(&StackingEvent::StepFinished {
        step: "Integrate".into(),
        reused: false,
    });
    log.conclude(Outcome::Finished(vec![
        "Stack of 2 frames, 6248×4176, Mono".to_string(),
    ]));
    log.set_saved_results(vec!["/project/results/M31-20261028-140900.fits".into()]);
    let text = log.render();
    let lines = lines_of(&text);
    (text, lines)
}

fn has(lines: &[String], line: &str) -> bool {
    lines.iter().any(|candidate| candidate == line)
}

#[test]
fn the_header_lists_version_settings_and_every_group() {
    let (_, lines) = sample_log();
    for expected in [
        "Siderea Stack : 1.2 (34)",
        "Project : M31",
        "Started : 2026-10-28 14:03:12 +00:00",
        "Rejection : Sigma clipping, low 4σ, high 3σ, at most 10 rounds",
        "Normalization : on",
        "Interpolation : bilinear",
        "Cache : project cache",
        "Master dark : master-dark.fits (premade)",
        "Master flat : built from the project's frames",
        "******************** Group of 2 Lights frames ********************",
        "SIZE : 6248x4176",
        "Exposure : 180s",
        "Gain : 100",
        "Temperature : -10 °C",
        "Filter : L",
        "Color : CFA (RGGB)",
        "******************** Group of 2 Flats frames ********************",
        "Exposure : [1.5s, 1.56s]",
    ] {
        assert!(has(&lines, expected), "missing {expected:?} in {lines:#?}");
    }
}

#[test]
fn a_log_line_in_the_repeated_hour_carries_its_offset() {
    let clock = FakeClock::new(1_792_887_000.0); // 02:10 CEST
    let zone = stack_stacking::time::Zone::from_identifier("Europe/Berlin").unwrap();
    let log = StackingLog::new(clock.clock(), zone);
    log.record(&StackingEvent::StepStarted {
        step: "Align".into(),
        frame_count: 2,
    });
    clock.advance(7200.0); // 03:10 CET, no longer ambiguous
    log.record(&StackingEvent::StepStarted {
        step: "Integrate".into(),
        frame_count: 2,
    });
    let lines = lines_of(&log.render());
    assert!(has(&lines, "Started : 02:10:00 +02:00"), "{lines:#?}");
    assert!(has(&lines, "Started : 03:10:00"), "{lines:#?}");
}

#[test]
fn each_step_shows_its_start_frame_count_cache_use_and_duration() {
    let (_, lines) = sample_log();
    for expected in [
        "******************** Calibrate ********************",
        "Started : 14:03:12",
        "Frames : 2",
        "Cache : computed",
        "Duration : 2m 28s",
        "Cache : reused",
        "Duration : 0.0 s",
        "Started : 14:05:40",
        "Duration : 3m 10s",
    ] {
        assert!(has(&lines, expected), "missing {expected:?} in {lines:#?}");
    }
}

#[test]
fn skipped_frames_and_messages_are_listed_with_their_reason() {
    let (_, lines) = sample_log();
    assert!(has(&lines, "Skipped : light2.fits - Size differs"));
    assert!(has(
        &lines,
        "Note : [14:03:12] Master Dark: using master-dark.fits as it is"
    ));
}

#[test]
fn the_rejection_table_counts_low_and_high_per_frame_and_in_total() {
    let (_, lines) = sample_log();
    for expected in [
        "Pixel rejection counts (1000 samples per frame)",
        "Frame Low High Low % High %",
        "light1.fits 0 1 0.000% 0.100%",
        "light2.fits 25 100 2.500% 10.000%",
        "Total 25 101 1.250% 5.050%",
    ] {
        assert!(has(&lines, expected), "missing {expected:?} in {lines:#?}");
    }
}

#[test]
fn the_end_shows_status_total_duration_and_result() {
    let (_, lines) = sample_log();
    for expected in [
        "Status : Finished",
        "Ended : 14:08:50",
        "Duration : 5m 38s",
        "Result : Stack of 2 frames, 6248×4176, Mono",
        "Saved as : /project/results/M31-20261028-140900.fits",
    ] {
        assert!(has(&lines, expected), "missing {expected:?} in {lines:#?}");
    }
}

#[test]
fn a_failed_run_names_the_error_and_the_step_it_stopped_in() {
    let clock = FakeClock::new(start());
    let log = StackingLog::new(clock.clock(), utc());
    log.record(&StackingEvent::StepStarted {
        step: "Align".into(),
        frame_count: 5,
    });
    clock.advance(12.0);
    log.conclude(Outcome::Failed(
        "Not enough matching stars to align the frame (3 found)".into(),
    ));
    let lines = lines_of(&log.render());

    assert!(has(&lines, "Duration : 12.0 s (interrupted)"), "{lines:#?}");
    assert!(has(&lines, "Status : Failed"));
    assert!(has(
        &lines,
        "Error : Not enough matching stars to align the frame (3 found)"
    ));
}

#[test]
fn a_cancelled_run_says_so() {
    let clock = FakeClock::new(start());
    let log = StackingLog::new(clock.clock(), utc());
    clock.advance(3725.0);
    log.conclude(Outcome::Cancelled);
    let lines = lines_of(&log.render());

    assert!(has(&lines, "Status : Cancelled"));
    assert!(has(&lines, "Duration : 1h 02m 05s"), "{lines:#?}");
}

#[test]
fn the_header_says_whether_the_run_stacks_or_only_builds_masters() {
    let run_line = |session: &StackingSession| -> Option<String> {
        let log = fixed_log(start(), utc());
        log.begin(StackingLogHeader::new(
            session,
            &StackingSettings::default(),
            Some("M31"),
            None,
        ));
        lines_of(&log.render())
            .into_iter()
            .find(|line| line.starts_with("Run :"))
    };
    let mut masters_only = StackingSession::new();
    masters_only.restore(plain_frame("dark1.fits", 180.0, None), FrameGroup::Darks);
    masters_only.restore(plain_frame("dark2.fits", 180.0, None), FrameGroup::Darks);

    assert_eq!(run_line(&session()).as_deref(), Some("Run : Stack"));
    assert_eq!(
        run_line(&masters_only).as_deref(),
        Some("Run : Build masters (no lights)")
    );
}

#[test]
fn the_header_names_each_master_that_got_a_name() {
    let entries = |names: Vec<(MasterSlot, &str)>| -> Vec<String> {
        let settings = StackingSettings {
            built_master_names: names
                .into_iter()
                .map(|(slot, name)| (slot, name.to_string()))
                .collect(),
            ..StackingSettings::default()
        };
        StackingLogHeader::new(&StackingSession::new(), &settings, None, None)
            .settings
            .iter()
            .filter(|entry| entry.label.starts_with("Master name"))
            .map(|entry| format!("{}: {}", entry.label, entry.value))
            .collect()
    };

    assert_eq!(
        entries(vec![
            (
                MasterSlot::new(MasterKind::Flat, Some("CL"), None),
                "2026-04-20 NGC/281"
            ),
            (MasterSlot::new(MasterKind::Bias, None, None), "2026-04-18"),
            (MasterSlot::new(MasterKind::Dark, Some("180"), None), "  "),
        ]),
        vec![
            "Master name Bias: 2026-04-18",
            "Master name Flat CL: 2026-04-20 NGC-281"
        ]
    );
    assert!(entries(vec![]).is_empty());
}

// MARK: Several filters

#[test]
fn a_group_that_falls_into_sets_is_listed_set_by_set_and_every_master_names_its_set() {
    let mut session = StackingSession::new();
    session.restore(
        plain_frame("l1.fits", 180.0, Some("CL")),
        FrameGroup::Lights,
    );
    session.restore(
        plain_frame("l2.fits", 180.0, Some("DB")),
        FrameGroup::Lights,
    );
    session.restore(
        plain_frame("l3.fits", 180.0, Some("DB")),
        FrameGroup::Lights,
    );
    session.restore(plain_frame("d1.fits", 60.0, None), FrameGroup::Darks);
    session.restore(plain_frame("d2.fits", 180.0, None), FrameGroup::Darks);
    session.restore(plain_frame("f1.fits", 0.05, Some("CL")), FrameGroup::Flats);
    session.restore(plain_frame("f2.fits", 1.5, Some("DB")), FrameGroup::Flats);
    let premade = PremadeMasters::new(
        [(
            MasterSlot::new(MasterKind::Flat, Some("DB"), None),
            PathBuf::from("/masters/flat-db.fits"),
        )]
        .into_iter()
        .collect(),
    );

    let log = fixed_log(start(), utc());
    let settings = StackingSettings {
        premade_masters: premade,
        ..StackingSettings::default()
    };
    log.begin(StackingLogHeader::new(
        &session,
        &settings,
        Some("M31"),
        None,
    ));
    let lines = lines_of(&log.render());

    for expected in [
        "******************** Group of 1 Lights frames (CL) ********************",
        "******************** Group of 2 Lights frames (DB) ********************",
        "******************** Group of 1 Darks frames (60 s) ********************",
        "******************** Group of 1 Flats frames (DB) ********************",
        "Master dark 60 s : built from the project's frames",
        "Master dark 180 s : built from the project's frames",
        "Master flat CL : built from the project's frames",
        "Master flat DB : flat-db.fits (premade)",
    ] {
        assert!(has(&lines, expected), "missing {expected:?} in {lines:#?}");
    }
}

#[test]
fn the_lines_left_alone_are_counted_in_singular_or_plural() {
    let log = fixed_log(start(), utc());
    log.record(&StackingEvent::StepStarted {
        step: "Remove Trails".into(),
        frame_count: 2,
    });
    log.record(&StackingEvent::TrailsMasked {
        frame: path("a.fits"),
        count: 0,
        pixels: 0,
        left_alone: 1,
    });
    log.record(&StackingEvent::TrailsMasked {
        frame: path("b.fits"),
        count: 0,
        pixels: 0,
        left_alone: 2,
    });
    let notes: Vec<String> = lines_of(&log.render())
        .into_iter()
        .filter(|line| line.contains("left alone"))
        .collect();

    assert_eq!(notes.len(), 2);
    assert!(notes[0].contains("a.fits: left alone 1 straight line that other frames"));
    assert!(notes[1].contains("b.fits: left alone 2 straight lines that other frames"));
}

#[test]
fn the_trail_table_lists_every_frame_with_its_total() {
    let log = fixed_log(start(), utc());
    log.record(&StackingEvent::StepStarted {
        step: "Remove Trails".into(),
        frame_count: 2,
    });
    log.record(&StackingEvent::TrailsMasked {
        frame: path("a.fits"),
        count: 2,
        pixels: 1500,
        left_alone: 0,
    });
    log.record(&StackingEvent::TrailsMasked {
        frame: path("b.fits"),
        count: 0,
        pixels: 0,
        left_alone: 0,
    });
    let lines = lines_of(&log.render());

    for expected in [
        "Trail removal (straight, long, thin streaks set to NaN before the integration)",
        "Frame Trails Pixels masked",
        "a.fits 2 1500",
        "b.fits 0 0",
        "Total 2 1500",
    ] {
        assert!(has(&lines, expected), "missing {expected:?} in {lines:#?}");
    }
}

#[test]
fn a_stack_of_several_filters_lists_each_result_and_every_saved_file() {
    let log = fixed_log(start(), utc());
    log.conclude(Outcome::Finished(vec![
        "Stack of 12 frames, 4×2, RGB, filter CL".to_string(),
        "Stack of 12 frames, 4×2, RGB, filter DB".to_string(),
    ]));
    log.set_saved_results(vec![
        "/project/results/M31-CL-1.fits".into(),
        "/project/results/M31-DB-1.fits".into(),
    ]);
    let lines = lines_of(&log.render());

    assert!(has(
        &lines,
        "Result : Stack of 12 frames, 4×2, RGB, filter CL"
    ));
    assert!(has(
        &lines,
        "Result : Stack of 12 frames, 4×2, RGB, filter DB"
    ));
    assert_eq!(
        lines
            .iter()
            .filter(|line| line.starts_with("Saved as :"))
            .count(),
        2
    );
}

// MARK: Alignment, normalization and the unfinished log (SIDEREA-104)

fn alignment_lines() -> Vec<String> {
    let clock = FakeClock::new(start());
    let log = StackingLog::new(clock.clock(), utc());
    log.record(&StackingEvent::StepStarted {
        step: "Align".into(),
        frame_count: 3,
    });
    log.record(&StackingEvent::ReferenceChosen {
        frame: path("light_007.fits"),
        stars: 143,
        fwhm: 3.126,
    });
    log.record(&StackingEvent::StarsDetected {
        frame: path("light_001.fits"),
        stars: 152,
    });
    log.record(&StackingEvent::Aligned(FrameAlignment::new(
        path("light_001.fits"),
        152,
        Some(61),
        Some(AlignmentGeometry {
            shift_x: 12.4,
            shift_y: -3.1,
            rotation: 0.2134,
            scale: 1.00021,
        }),
        AlignmentStatus::Aligned,
    )));
    log.record(&StackingEvent::Aligned(FrameAlignment::new(
        path("light_007.fits"),
        143,
        None,
        None,
        AlignmentStatus::Reference,
    )));
    log.record(&StackingEvent::Aligned(FrameAlignment::new(
        path("light_012.fits"),
        3,
        Some(0),
        None,
        AlignmentStatus::NotMatched,
    )));
    log.record(&StackingEvent::StepFinished {
        step: "Align".into(),
        reused: false,
    });
    lines_of(&log.render())
}

#[test]
fn the_align_step_lists_the_reference_and_one_row_per_frame() {
    let lines = alignment_lines();
    for expected in [
        "Reference : light_007.fits (143 stars, FWHM (alignment stars) 3.13 px)",
        "Star alignment",
        "Frame Stars Matched dX dY Rotation Scale Status",
        "light_001.fits 152 61 +12.40 -3.10 +0.213° 1.00021 aligned",
        "light_007.fits 143 - - - - - reference",
        "light_012.fits 3 0 - - - - not matched",
    ] {
        assert!(has(&lines, expected), "missing {expected:?} in {lines:#?}");
    }
}

#[test]
fn a_frame_that_was_only_counted_is_listed_with_its_stars() {
    let log = fixed_log(start(), utc());
    log.record(&StackingEvent::StepStarted {
        step: "Find Reference".into(),
        frame_count: 2,
    });
    log.record(&StackingEvent::StarsDetected {
        frame: path("a.fits"),
        stars: 4,
    });
    log.record(&StackingEvent::StarsDetected {
        frame: path("b.fits"),
        stars: 2,
    });
    let lines = lines_of(&log.render());

    assert!(
        has(&lines, "a.fits 4 - - - - - stars counted"),
        "{lines:#?}"
    );
    assert!(has(&lines, "b.fits 2 - - - - - stars counted"));
}

#[test]
fn the_integration_lists_the_normalization_per_frame() {
    let log = fixed_log(start(), utc());
    log.record(&StackingEvent::StepStarted {
        step: "Integrate".into(),
        frame_count: 2,
    });
    log.record(&StackingEvent::Normalization(vec![
        FrameNormalization {
            frame: path("a.fits"),
            scale: 1.0,
            offset: 0.0,
        },
        FrameNormalization {
            frame: path("b.fits"),
            scale: 1.0523,
            offset: -0.01234,
        },
    ]));
    let lines = lines_of(&log.render());

    for expected in [
        "Normalization (scale and offset matched to the first frame)",
        "Frame Scale Offset",
        "a.fits 1.0000 +0.0000",
        "b.fits 1.0523 -0.0123",
    ] {
        assert!(has(&lines, expected), "missing {expected:?} in {lines:#?}");
    }
}

#[test]
fn a_log_without_an_outcome_says_the_run_is_in_progress_and_the_open_step_is_running() {
    let clock = FakeClock::new(start());
    let log = StackingLog::new(clock.clock(), utc());
    log.record(&StackingEvent::StepStarted {
        step: "Align".into(),
        frame_count: 5,
    });
    clock.advance(75.0);
    let lines = lines_of(&log.render());

    assert!(
        has(&lines, "Status : Run in progress — last update 14:04:27"),
        "{lines:#?}"
    );
    assert!(has(&lines, "Duration : 1m 15s (running)"));
    assert!(!lines.iter().any(|line| line.contains("interrupted")));

    log.conclude(Outcome::Cancelled);
    let ended = lines_of(&log.render());
    assert!(!ended.iter().any(|line| line.contains("Run in progress")));
    assert!(has(&ended, "Duration : 1m 15s (interrupted)"));
}

#[test]
fn the_header_names_the_reference_frame_or_says_it_is_chosen_automatically() {
    let reference = |settings: &StackingSettings| -> Option<String> {
        StackingLogHeader::new(&StackingSession::new(), settings, None, None)
            .settings
            .into_iter()
            .find(|entry| entry.label == "Reference frame")
            .map(|entry| entry.value)
    };

    assert_eq!(
        reference(&StackingSettings::default()).as_deref(),
        Some("chosen automatically")
    );
    assert_eq!(
        reference(&StackingSettings {
            reference: Some("/a/light_001.fits".into()),
            ..StackingSettings::default()
        })
        .as_deref(),
        Some("light_001.fits")
    );
}

// MARK: Header details that have a Swift line of their own

#[test]
fn the_header_says_where_the_bayer_pattern_comes_from_and_whether_the_cache_is_off() {
    let entries = |settings: &StackingSettings| {
        StackingLogHeader::new(&StackingSession::new(), settings, None, None).settings
    };
    let value = |entries: &[stack_stacking::stacking_log_header::Entry], label: &str| {
        entries
            .iter()
            .find(|entry| entry.label == label)
            .map(|entry| entry.value.clone())
    };
    let default = entries(&StackingSettings::default());
    assert_eq!(
        value(&default, "Bayer pattern").as_deref(),
        Some("from the file headers")
    );
    assert_eq!(
        value(&default, "Cache").as_deref(),
        Some("off (temporary working folder, removed after the run)")
    );
    assert_eq!(
        value(&default, "Built masters").as_deref(),
        Some("not kept")
    );
    let chosen = entries(&StackingSettings {
        bayer_override: Some(BayerPattern::Gbrg),
        ..StackingSettings::default()
    });
    assert_eq!(
        value(&chosen, "Bayer pattern").as_deref(),
        Some("GBRG (chosen)")
    );
}

#[test]
fn the_trail_removal_line_names_why_a_filter_is_left_out() {
    let mut session = StackingSession::new();
    for index in 0..2 {
        session.restore(
            plain_frame(&format!("cl{index}.fits"), 180.0, Some("CL")),
            FrameGroup::Lights,
        );
    }
    for index in 0..12 {
        session.restore(
            plain_frame(&format!("db{index}.fits"), 180.0, Some("DB")),
            FrameGroup::Lights,
        );
    }
    for index in 0..5 {
        session.restore(
            plain_frame(&format!("ha{index}.fits"), 180.0, Some("Ha")),
            FrameGroup::Lights,
        );
    }
    let lines = |settings: &StackingSettings| {
        StackingLogHeader::new(&session, settings, None, None)
            .settings
            .into_iter()
            .filter(|entry| entry.label.starts_with("Trail removal"))
            .map(|entry| format!("{}: {}", entry.label, entry.value))
            .collect::<Vec<_>>()
    };

    // The biggest filter comes first.
    assert_eq!(
        lines(&StackingSettings::default()),
        vec![
            "Trail removal DB: off (12 lights, from 10 on the sigma clipping rejects trails)",
            "Trail removal Ha: on (5 lights, fewer than 10)",
            "Trail removal CL: off (2 lights, too few to tell a trail from a fixed line)",
        ]
    );
    let off = lines(&StackingSettings {
        trail_removal: TrailRemoval::Off,
        ..StackingSettings::default()
    });
    assert!(off.iter().all(|line| line.ends_with(": off")), "{off:?}");
}

#[test]
fn the_trail_removal_line_of_lights_without_a_filter_says_no_filter() {
    let mut session = StackingSession::new();
    for index in 0..3 {
        session.restore(
            plain_frame(&format!("cl{index}.fits"), 180.0, Some("CL")),
            FrameGroup::Lights,
        );
        session.restore(
            plain_frame(&format!("none{index}.fits"), 180.0, None),
            FrameGroup::Lights,
        );
    }
    let lines = lines_of(&{
        let log = fixed_log(start(), utc());
        log.begin(StackingLogHeader::new(
            &session,
            &StackingSettings::default(),
            None,
            None,
        ));
        log.render()
    });

    assert!(
        has(
            &lines,
            "Trail removal No filter : on (3 lights, fewer than 10)"
        ),
        "{lines:#?}"
    );
    assert!(has(
        &lines,
        "Trail removal CL : on (3 lights, fewer than 10)"
    ));
}

#[test]
fn a_single_master_file_is_used_as_it_is_and_a_run_with_one_filter_names_no_filter_in_the_trail_line()
 {
    let mut session = StackingSession::new();
    session.restore(plain_frame("l1.fits", 180.0, None), FrameGroup::Lights);
    let mut master = plain_frame("master-dark.fits", 180.0, None);
    master
        .info
        .metadata
        .header_cards
        .insert("MASTER".into(), "T".into());
    session.restore(master, FrameGroup::Darks);
    let lines = lines_of(&{
        let log = fixed_log(start(), utc());
        log.begin(StackingLogHeader::new(
            &session,
            &StackingSettings::default(),
            None,
            None,
        ));
        log.render()
    });

    assert!(
        has(
            &lines,
            "Master dark : master-dark.fits (single master file, used as it is)"
        ),
        "{lines:#?}"
    );
    assert!(
        has(
            &lines,
            "Trail removal : off (1 lights, too few to tell a trail from a fixed line)"
        ),
        "{lines:#?}"
    );
}

// MARK: Order and details the Swift tests only touch in passing

#[test]
fn the_result_block_lists_status_then_end_then_duration_then_the_results() {
    let (text, _) = sample_log();
    let result: Vec<String> = lines_of(&text)
        .into_iter()
        .skip_while(|line| line != "******************** RESULT ********************")
        .skip(1)
        .collect();

    assert_eq!(
        result,
        vec![
            "Status : Finished",
            "Ended : 14:08:50",
            "Duration : 5m 38s",
            "Result : Stack of 2 frames, 6248×4176, Mono",
            "Saved as : /project/results/M31-20261028-140900.fits",
            "",
        ]
    );
}

#[test]
fn the_end_of_another_step_leaves_the_open_step_running() {
    let clock = FakeClock::new(start());
    let log = StackingLog::new(clock.clock(), utc());
    log.record(&StackingEvent::StepStarted {
        step: "Align".into(),
        frame_count: 2,
    });
    clock.advance(5.0);
    log.record(&StackingEvent::StepFinished {
        step: "Integrate".into(),
        reused: false,
    });
    let lines = lines_of(&log.render());

    assert!(has(&lines, "Cache : -"), "{lines:#?}");
    assert!(has(&lines, "Duration : 5.0 s (running)"));
}

#[test]
fn a_group_with_different_sensor_temperatures_shows_the_range() {
    let mut session = StackingSession::new();
    session.restore(
        frame("a.fits", 60.0, None, Some(-10.04), None),
        FrameGroup::Darks,
    );
    session.restore(
        frame("b.fits", 60.0, None, Some(-9.5), None),
        FrameGroup::Darks,
    );
    let log = fixed_log(start(), utc());
    log.begin(StackingLogHeader::new(
        &session,
        &StackingSettings::default(),
        None,
        None,
    ));
    let lines = lines_of(&log.render());

    assert!(has(&lines, "Temperature : -10 … -9.5 °C"), "{lines:#?}");
}
