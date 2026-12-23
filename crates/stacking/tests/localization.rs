//! SIDEREA-252: the texts of the stacking crate in two languages. What the screen shows follows the language; the log, the step
//! names the run is matched by, the cache, the project file and the results never do.

mod common;
mod pipeline_support;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use common::TempDir;
use pipeline_support::{Events, night_session, no_trails, write_lights};
use stack_core::l10n::{Language, TextLanguage, set_language};
use stack_io::ImageFormatRegistry;
use stack_stacking::cancellation::CancellationFlag;
use stack_stacking::l10n::catalog;
use stack_stacking::log_text::LogText;
use stack_stacking::project_stack_run::{Configuration, Failure, ProjectRunError, ProjectStackRun};
use stack_stacking::stacking_pipeline::StackingPipeline;
use stack_stacking::stacking_settings::StackingSettings;
use stack_stacking::step::StackingEvent;
use stack_stacking::{
    FrameProject, NoBookmarks, ProjectFolder, StackStartBlocker, StackingError, StackingSession,
    UnrecognizedFrames,
};

static LANGUAGE: Mutex<()> = Mutex::new(());

/// Runs `body` with the language of the interface set; the language is process-wide, so the tests take turns.
fn in_language<T>(language: Language, body: impl FnOnce() -> T) -> T {
    let _guard = LANGUAGE.lock().unwrap_or_else(|e| e.into_inner());
    set_language(language);
    let result = body();
    set_language(Language::English);
    result
}

#[test]
fn the_catalog_of_the_crate_reads() {
    catalog()
        .read()
        .expect("locales/en.json and de.json are flat objects of texts");
}

#[test]
fn an_error_is_told_in_the_language_of_the_interface_and_always_in_english_for_the_log() {
    let error = StackingError::NoFrames;
    assert_eq!(
        in_language(Language::English, || error.to_string()),
        "No usable frames to stack. Add frames, or put excluded frames back, in the Frames step."
    );
    assert_eq!(
        in_language(Language::German, || error.to_string()),
        "Keine verwendbaren Frames zum Stapeln. Füge im Schritt „Frames“ Frames hinzu oder nimm ausgeschlossene wieder auf."
    );
    assert_eq!(
        in_language(Language::German, || error.english_description()),
        in_language(Language::English, || error.to_string())
    );
    assert_eq!(
        error.description(TextLanguage::English),
        error.english_description()
    );
}

#[test]
fn a_log_line_shows_the_screen_language_and_keeps_its_english_for_the_file() {
    let line: LogText = in_language(Language::German, || {
        LogText::from_error(&StackingError::NoFrames)
    });
    assert!(line.localized().starts_with("Keine verwendbaren"));
    assert!(line.english().starts_with("No usable frames"));
}

#[test]
fn a_start_blocker_and_a_failed_project_run_speak_german_on_the_screen() {
    assert_eq!(
        in_language(Language::English, || StackStartBlocker::NothingToStack
            .message()),
        "There is nothing to stack. Add frames, or put excluded ones back, in the Frames step."
    );
    assert_eq!(
        in_language(Language::German, || StackStartBlocker::NothingToStack
            .message()),
        "Es gibt nichts zu stacken. Füge im Schritt „Frames“ Frames hinzu oder nimm ausgeschlossene wieder auf."
    );
    let not_ready =
        ProjectRunError::Failure(Failure::MosaicNotReady("Tile 2 is not solved.".into()));
    assert_eq!(
        in_language(Language::English, || not_ready.to_string()),
        "Tile 2 is not solved. A run without a window never plate solves: open the project and finish the Analyze step first."
    );
    let german = in_language(Language::German, || not_ready.to_string());
    assert!(german.starts_with("Tile 2 is not solved. "), "{german}");
    assert!(!german.contains("never plate solves"), "{german}");
}

/// A JSON text as a value two runs can be compared by: the modification times of the files it names left out (they differ from one
/// run to the next) and the arrays in a fixed order (the frames of a parallel step are recorded as they finish).
fn canonical(value: serde_json::Value) -> serde_json::Value {
    use serde_json::Value;
    match value {
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(key, value)| {
                    let value = if key == "modified" {
                        Value::Null
                    } else {
                        canonical(value)
                    };
                    (key, value)
                })
                .collect(),
        ),
        Value::Array(items) => {
            let mut items: Vec<Value> = items.into_iter().map(canonical).collect();
            items.sort_by_key(|item| item.to_string());
            Value::Array(items)
        }
        other => other,
    }
}

/// `text` with the path of the temporary folder `root` named `<root>`, also where it sits in a JSON string and where a JSON string
/// holds it in Rust's debug form, as a cache key does (a Windows path holds backslashes, which each of them writes doubled).
fn mask_root(text: &str, root: &Path) -> String {
    let raw = root.to_string_lossy();
    let json = |text: &str| {
        serde_json::to_string(text)
            .expect("a string")
            .trim_matches('"')
            .to_owned()
    };
    let debug = format!("{raw:?}");
    text.replace(&json(debug.trim_matches('"')), "<root>")
        .replace(&json(&raw), "<root>")
        .replace(raw.as_ref(), "<root>")
}

/// Every file below `shown`, relative to it: a JSON or project file with its text (the path of the temporary folder `root` named
/// `<root>`), any other with its size. What a run leaves behind.
fn files_below(root: &Path, shown: &Path) -> BTreeMap<String, String> {
    fn walk(directory: &Path, root: &Path, shown: &Path, found: &mut BTreeMap<String, String>) {
        for entry in std::fs::read_dir(directory).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, root, shown, found);
                continue;
            }
            let name = path
                .strip_prefix(shown)
                .expect("below the root")
                .to_string_lossy()
                .into_owned();
            let content = if name.ends_with(".json") || name.ends_with(".siderea") {
                let text = mask_root(&std::fs::read_to_string(&path).unwrap_or_default(), root);
                serde_json::from_str(&text).map_or(text, |value| canonical(value).to_string())
            } else {
                format!(
                    "{} bytes",
                    std::fs::metadata(&path).map_or(0, |meta| meta.len())
                )
            };
            found.insert(name, content);
        }
    }
    let mut found = BTreeMap::new();
    walk(shown, root, shown, &mut found);
    found
}

fn run_the_night(language: Language) -> (Vec<String>, BTreeMap<String, String>, Vec<String>) {
    in_language(language, || {
        let root = TempDir::new();
        let session = night_session(root.path());
        let cache = root.join("cache");
        let settings = StackingSettings {
            cache_directory: Some(cache.clone()),
            ..no_trails()
        };
        let events = Events::default();
        StackingPipeline::run(
            &session,
            &settings,
            std::sync::Arc::new(ImageFormatRegistry::portable()),
            &CancellationFlag::new(),
            events.sink(),
        )
        .expect("a run");
        let started: Vec<String> = events
            .all()
            .into_iter()
            .filter_map(|event| match event {
                StackingEvent::StepStarted { step, .. } => Some(step),
                _ => None,
            })
            .collect();
        let log_lines: Vec<String> = events
            .all()
            .into_iter()
            .filter_map(|event| match event {
                StackingEvent::Message(text) => Some(text.english().to_string()),
                _ => None,
            })
            .collect();
        (started, files_below(root.path(), &cache), log_lines)
    })
}

#[test]
fn the_steps_the_cache_and_the_log_lines_are_the_same_in_english_and_german() {
    let (english_steps, english_cache, english_log) = run_the_night(Language::English);
    let (german_steps, german_cache, german_log) = run_the_night(Language::German);
    assert!(!english_steps.is_empty() && !english_cache.is_empty());
    // The step names the run is matched by, the files of the step cache and the lines of the log do not follow the language.
    assert_eq!(german_steps, english_steps);
    assert_eq!(german_cache, english_cache);
    assert_eq!(german_log, english_log);
}

#[test]
fn the_progress_of_a_step_shows_its_title_in_german_and_carries_the_log_name_besides() {
    let (titles, log_names) = in_language(Language::German, || {
        let root = TempDir::new();
        let session = night_session(root.path());
        let events = Events::default();
        StackingPipeline::run(
            &session,
            &no_trails(),
            std::sync::Arc::new(ImageFormatRegistry::portable()),
            &CancellationFlag::new(),
            events.sink(),
        )
        .expect("a run");
        let mut titles: Vec<String> = Vec::new();
        let mut log_names: Vec<String> = Vec::new();
        for event in events.all() {
            if let StackingEvent::Progress { step, log_name, .. } = event
                && !titles.contains(&step)
            {
                titles.push(step);
                log_names.push(log_name);
            }
        }
        (titles, log_names)
    });
    assert!(titles.contains(&"Ausrichten".to_string()), "{titles:?}");
    assert!(log_names.contains(&"Align".to_string()), "{log_names:?}");
}

fn project_of(root: &Path) -> ProjectFolder {
    let urls: Vec<PathBuf> = write_lights(4, &root.join("frames"));
    let mut project = FrameProject::new("Localization");
    let scan = StackingSession::scan(
        &urls,
        &Default::default(),
        UnrecognizedFrames::Unsorted,
        &ImageFormatRegistry::portable(),
    );
    project.merge(&scan);
    let folder = ProjectFolder::new(root.join("Project"));
    project.write(&folder, &NoBookmarks).unwrap();
    folder
}

fn run_the_project(language: Language) -> (BTreeMap<String, String>, String, Vec<String>) {
    in_language(language, || {
        let root = TempDir::new();
        let folder = project_of(root.path());
        let result = ProjectStackRun::run(
            &folder,
            &NoBookmarks,
            &Configuration::default(),
            &CancellationFlag::new(),
            |_| {},
            |_, _| {},
        )
        .expect("a run");
        let project_file = mask_root(
            &std::fs::read_to_string(folder.url.join("project.siderea")).expect("the project file"),
            root.path(),
        );
        let log = std::fs::read_to_string(result.log_file.as_ref().expect("a log")).unwrap();
        // The only things in a log that differ between two runs are the clock and the folders.
        let lines: Vec<String> = log
            .lines()
            .map(|line| {
                mask_root(line, root.path())
                    .chars()
                    .map(|character| {
                        if character.is_ascii_digit() {
                            '#'
                        } else {
                            character
                        }
                    })
                    .collect::<String>()
                    // The rows of the alignment table come in the order the frames finish, with a sign each.
                    .replace(['+', '-'], "")
            })
            .collect();
        let relative = files_below(root.path(), &folder.url.join("cache").join("stack-rust"));
        (relative, project_file, lines)
    })
}

#[test]
fn a_project_run_leaves_the_same_folder_the_same_project_file_and_the_same_log_in_both_languages() {
    let (english_files, english_project, english_log) = run_the_project(Language::English);
    let (german_files, german_project, german_log) = run_the_project(Language::German);
    assert!(english_log.len() > 10, "{english_log:?}");
    assert!(!english_files.is_empty());
    assert_eq!(german_files, english_files);
    assert_eq!(german_project, english_project);
    // The rows of the alignment table come in the order the frames finish, and the reference of an automatic choice differs from
    // run to run; the text of the lines is what must not depend on the language.
    let sorted = |mut lines: Vec<String>| {
        lines.sort();
        lines
    };
    assert_eq!(sorted(german_log), sorted(english_log));
}

#[test]
fn a_date_and_a_clock_time_follow_the_language_of_the_interface() {
    use stack_stacking::time::{CaptureTime, OffsetMarking, TextStyle, Zone};
    let berlin = Zone::from_identifier("Europe/Berlin").expect("a zone");
    // The hour the clocks go back repeats, so the zone is named behind it.
    let moment = CaptureTime::parse("2026-10-25T00:40:00").expect("a moment");
    let clock = |language| {
        in_language(language, || {
            CaptureTime::clock(moment, &berlin, OffsetMarking::Always)
        })
    };
    assert_eq!(clock(Language::English), "02:40 CEST");
    assert_eq!(clock(Language::German), "02:40 MESZ");
    let date = |language| {
        in_language(language, || {
            CaptureTime::display_date_of_night("2026-04-21").expect("a night")
        })
    };
    assert_eq!(date(Language::English), "21 Apr 2026");
    assert_eq!(date(Language::German), "21.04.2026");
    assert_eq!(TextStyle::for_locale("de_DE"), TextStyle::De);
    // The night itself, which names folders and cache entries, is the same in both.
    let night = |language| in_language(language, || CaptureTime::night_of(moment, &berlin));
    assert_eq!(night(Language::German), night(Language::English));
}
