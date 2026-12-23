//! Swift: `StackingLogWriterTests`. The log file that is written while a run goes on (SIDEREA-104): it exists from the start, shows
//! the run as in progress and is replaced by the complete log at the end.

mod log_support;

use std::fs;
use std::sync::Arc;

use log_support::*;
use stack_stacking::project_logs::ProjectLogs;
use stack_stacking::stacking_log::{Outcome, StackingLog};
use stack_stacking::stacking_log_writer::StackingLogWriter;
use stack_stacking::step::StackingEvent;

const DATE: i64 = 1_800_000_000;

fn make_writer(root: &TempDir) -> (StackingLogWriter, Arc<StackingLog>) {
    let log = Arc::new(StackingLog::with_system_clock(utc()));
    let writer =
        StackingLogWriter::new(Arc::clone(&log), ProjectLogs::new(root.join("logs")), DATE)
            .unwrap();
    (writer, log)
}

/// The file with runs of spaces collapsed, so a test does not depend on column widths.
fn text(writer: &StackingLogWriter) -> String {
    lines_of(&fs::read_to_string(writer.url()).unwrap()).join("\n")
}

#[test]
fn the_file_exists_from_the_start_and_marks_the_run_as_in_progress() {
    let root = TempDir::new();

    let (writer, _) = make_writer(&root);

    assert!(writer.url().exists());
    assert!(
        writer
            .url()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("stack-20")
    );
    let content = text(&writer);
    assert!(content.contains("SIDEREA STACKING LOG"), "{content}");
    assert!(
        content.contains("Run in progress — last update"),
        "{content}"
    );
}

#[test]
fn a_finished_step_and_a_skipped_frame_reach_the_file_before_the_run_ends() {
    let root = TempDir::new();
    let (writer, _) = make_writer(&root);

    writer.record(&StackingEvent::StepStarted {
        step: "Calibrate".into(),
        frame_count: 3,
    });
    writer.record(&StackingEvent::Skipped {
        frame: "/data/light2.fits".into(),
        reason: "Size differs".into(),
    });
    writer.record(&StackingEvent::StepFinished {
        step: "Calibrate".into(),
        reused: false,
    });
    writer.record(&StackingEvent::StepStarted {
        step: "Align".into(),
        frame_count: 2,
    });
    writer.flush();

    let content = text(&writer);
    for expected in [
        "Skipped : light2.fits - Size differs",
        "Cache : computed",
        "******************** Align ********************",
        "Run in progress — last update",
        "(running)",
    ] {
        assert!(
            content.contains(expected),
            "missing {expected:?} in {content}"
        );
    }
}

#[test]
fn the_final_write_replaces_the_in_progress_version_with_the_complete_log() {
    let root = TempDir::new();
    let (writer, log) = make_writer(&root);
    writer.record(&StackingEvent::StepStarted {
        step: "Integrate".into(),
        frame_count: 2,
    });
    writer.flush();
    assert!(text(&writer).contains("Run in progress"));

    writer.record(&StackingEvent::StepFinished {
        step: "Integrate".into(),
        reused: false,
    });
    // The queued write (if any) is through before the log ends, so only the flush can write the conclusion.
    writer.flush();
    log.conclude(Outcome::Finished(vec![
        "Stack of 2 frames, 4×2, Mono".to_string(),
    ]));
    writer.flush();

    let content = text(&writer);
    assert!(!content.contains("Run in progress"), "{content}");
    assert!(content.contains("Status : Finished"));
    assert!(content.contains("Result : Stack of 2 frames, 4×2, Mono"));
    let logs: Vec<String> = fs::read_dir(root.join("logs"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        logs,
        vec![
            writer
                .url()
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        ]
    );
}

#[test]
fn many_events_in_a_row_end_in_the_latest_state_on_disk() {
    let root = TempDir::new();
    let (writer, _) = make_writer(&root);

    writer.record(&StackingEvent::StepStarted {
        step: "Align".into(),
        frame_count: 300,
    });
    std::thread::scope(|scope| {
        for index in 0..300 {
            let writer = &writer;
            scope.spawn(move || {
                writer.record(&StackingEvent::Skipped {
                    frame: format!("/data/frame{index}.fits").into(),
                    reason: "No stars".into(),
                });
            });
        }
    });
    writer.flush();

    let content = text(&writer);
    assert_eq!(content.matches("Skipped :").count(), 300);
}

#[test]
fn a_second_run_in_the_same_second_gets_its_own_file() {
    let root = TempDir::new();

    let (first, _) = make_writer(&root);
    let (second, _) = make_writer(&root);

    assert_ne!(first.url(), second.url());
    assert!(second.url().exists());
}

#[test]
fn dropping_the_writer_finishes_what_was_queued() {
    let root = TempDir::new();
    let (writer, _) = make_writer(&root);
    let url = writer.url().to_path_buf();
    writer.record(&StackingEvent::Skipped {
        frame: "/data/last.fits".into(),
        reason: "No stars".into(),
    });

    drop(writer);

    assert!(
        fs::read_to_string(url)
            .unwrap()
            .contains("last.fits - No stars")
    );
}
