//! Swift: `StackingLogEnglishTests`, the half that concerns the log. The Rust core words every text in English (`LogText` is the
//! English text), so what Swift proves with a German `localized` text holds by construction; these tests keep the log's behaviour
//! that came with them: the English reason, note and error reach the file.
//!
//! Not ported: the `LogText(localized:english:)` / closure initializers, the `englishDescription` of the package's errors and the
//! catalog lookups: there is no second language in the Rust core.

mod log_support;

use log_support::*;
use stack_stacking::error::StackingError;
use stack_stacking::log_text::LogText;
use stack_stacking::stacking_log::{Outcome, StackingLog};
use stack_stacking::step::StackingEvent;

fn render(record: impl FnOnce(&StackingLog)) -> String {
    let log = fixed_log(1_793_000_000.0, utc());
    record(&log);
    log.render()
}

#[test]
fn a_skipped_frame_is_logged_with_its_english_reason() {
    let text = render(|log| {
        log.record(&StackingEvent::StepStarted {
            step: "Align".into(),
            frame_count: 2,
        });
        log.record(&StackingEvent::Skipped {
            frame: path("light2.fits"),
            reason: LogText::new("Size differs from the first light"),
        });
    });

    assert!(
        text.contains("light2.fits - Size differs from the first light"),
        "{text}"
    );
}

#[test]
fn a_message_is_logged_in_english() {
    let text = render(|log| {
        log.record(&StackingEvent::Message(LogText::new(
            "Master frames saved to masters",
        )));
    });

    assert!(text.contains("Master frames saved to masters"), "{text}");
}

#[test]
fn a_message_inside_a_step_is_logged_in_english_too() {
    let text = render(|log| {
        log.record(&StackingEvent::StepStarted {
            step: "Align".into(),
            frame_count: 2,
        });
        log.record(&StackingEvent::Message(LogText::new(
            "Master frames saved to masters",
        )));
    });

    assert!(text.contains("Master frames saved to masters"), "{text}");
}

#[test]
fn a_failed_run_is_logged_with_the_english_message() {
    let text = render(|log| log.conclude(Outcome::Failed(LogText::new("No usable frames"))));

    assert!(text.contains("Error"), "{text}");
    assert!(text.contains("No usable frames"), "{text}");
}

#[test]
fn an_error_of_the_package_is_logged_with_its_english_text() {
    let error = StackingError::AlignmentFailed { matched: 3 };
    let text = render(|log| log.conclude(Outcome::Failed(LogText::from_error(&error))));

    assert!(
        text.contains("Not enough matching stars to align the frame (3 found)"),
        "{text}"
    );
}

#[test]
fn a_plain_text_is_its_own_english_text() {
    let text: LogText = "Master Dark: using master-dark.fits as it is".into();

    assert_eq!(
        text.english(),
        "Master Dark: using master-dark.fits as it is"
    );
    assert_eq!(LogText::new("x"), LogText::from("x"));
}
