//! The program end to end on tiny images (SIDEREA-256): every group of measuring points runs, the JSON is written, the files of the
//! stacking benchmarks are removed again. Timings of a debug build mean nothing and are not looked at.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::Value;
use stack_benchmark::options::Options;
use stack_benchmark::runner::perform;

fn run(filter: &str, extra: &[&str]) -> Value {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let json: PathBuf = std::env::temp_dir().join(format!(
        "siderea-benchmark-smoke-{}-{}.json",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let mut arguments = vec![
        "--width", "800", "--height", "600", "--frames", "3", "--runs", "2", "--filter", filter,
        "--json",
    ]
    .into_iter()
    .map(str::to_string)
    .collect::<Vec<_>>();
    arguments.push(json.to_string_lossy().into_owned());
    arguments.extend(extra.iter().map(|text| text.to_string()));
    let options = Options::parse(arguments).expect("options");
    assert!(perform(options).expect("a run"), "no benchmark may fail");
    let text = std::fs::read_to_string(&json).expect("the JSON");
    let _ = std::fs::remove_file(&json);
    serde_json::from_str(&text).expect("valid JSON")
}

fn names(document: &Value) -> Vec<String> {
    document["results"]
        .as_array()
        .expect("results")
        .iter()
        .map(|result| result["name"].as_str().expect("name").to_string())
        .collect()
}

#[test]
fn a_core_point_is_timed_with_the_runs_asked_for() {
    let document = run("channelStatistics", &["--skip-stacking"]);
    assert_eq!(names(&document), ["channelStatistics RGB"]);
    let result = &document["results"][0];
    assert_eq!(result["seconds"].as_array().unwrap().len(), 2);
    assert!(result["min"].as_f64().unwrap() <= result["median"].as_f64().unwrap());
    assert_eq!(document["width"], 800);
    assert_eq!(document["skipStacking"], true);
}

#[test]
fn the_modules_are_timed_by_their_swift_names() {
    let document = run("module ", &["--skip-stacking"]);
    let names = names(&document);
    assert!(names.contains(&"module invert".to_string()), "{names:?}");
    assert!(names.contains(&"module debayer".to_string()), "{names:?}");
    // A module that needs a second image is listed as skipped, not timed.
    assert!(!document["skipped"].as_array().unwrap().is_empty());
}

#[test]
fn the_stacking_points_run_on_files_that_are_removed_afterwards() {
    let before = leftovers();
    let document = run("Step", &[]);
    assert_eq!(
        names(&document),
        [
            "IntegrationStep normalized, sigma clip",
            "IntegrationStep no normalization",
            "AlignmentStep (detect, match, resample)"
        ]
    );
    assert_eq!(
        leftovers(),
        before,
        "the benchmark's frames were left behind"
    );
}

#[test]
fn a_filter_that_matches_nothing_times_nothing() {
    let document = run("no such benchmark", &["--skip-stacking"]);
    assert!(names(&document).is_empty());
}

/// The temporary folders of this program that exist now.
fn leftovers() -> usize {
    std::fs::read_dir(std::env::temp_dir())
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| {
                    entry
                        .file_name()
                        .to_string_lossy()
                        .starts_with("siderea-benchmark-rust-")
                })
                .count()
        })
        .unwrap_or(0)
}
