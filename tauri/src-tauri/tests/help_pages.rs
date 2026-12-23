//! The help pages (SIDEREA-258): where each module and each workflow step lives in the docs. The expected values are the ones the Swift app
//! uses (`HelpPage`, `WorkflowStep.helpPage`, pinned by `WorkflowHelpTests.swift`), and every page and anchor must exist in the docs sources.

use std::path::{Path, PathBuf};

use stack_app_lib::help::pages::{Step, Topic, page};

fn module(id: &str) -> Topic {
    Topic::Module { id: id.into() }
}

fn step(step: Step) -> Topic {
    Topic::Step { step }
}

/// The `docs/` folder of this repository.
fn docs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs")
}

#[test]
fn the_steps_with_a_page_of_their_own_match_the_swift_app() {
    // WorkflowHelpTests.stepsMapToTheirPages
    assert_eq!(
        page(&step(Step::Frames), "en"),
        "guide/window#the-frames-step"
    );
    assert_eq!(page(&step(Step::Analyze), "en"), "guide/analyze");
    assert_eq!(page(&step(Step::Stack), "en"), "guide/stacking");
    assert_eq!(
        page(&step(Step::Export), "en"),
        "guide/window#the-export-step"
    );
    assert_eq!(
        page(&step(Step::Frames), "de"),
        "de/guide/window#der-schritt-frames"
    );
    assert_eq!(page(&step(Step::Analyze), "de"), "de/guide/analyze");
    assert_eq!(page(&step(Step::Stack), "de"), "de/guide/stacking");
    assert_eq!(
        page(&step(Step::Export), "de"),
        "de/guide/window#der-schritt-export"
    );
}

#[test]
fn the_processing_steps_share_the_module_overview() {
    // WorkflowHelpTests.theProcessingStepsShareTheModuleOverview
    for processing in [Step::Linear, Step::Stretch, Step::Finish] {
        assert_eq!(page(&step(processing), "en"), "modules/");
        assert_eq!(page(&step(processing), "de"), "de/modules/");
    }
}

#[test]
fn a_module_page_is_the_id_without_its_prefix_under_modules() {
    // BridgeSettingsTests: the help page of builtin.crop
    assert_eq!(page(&module("builtin.crop"), "en"), "modules/crop");
    assert_eq!(page(&module("builtin.crop"), "de"), "de/modules/crop");
    assert_eq!(
        page(&module("builtin.histogram-stretch"), "de"),
        "de/modules/histogram-stretch"
    );
    // An id without the prefix is used as it is (HelpPage.module).
    assert_eq!(page(&module("custom-thing"), "en"), "modules/custom-thing");
}

#[test]
fn the_start_page_and_whats_new() {
    assert_eq!(page(&Topic::Home, "en"), "");
    assert_eq!(page(&Topic::Home, "de"), "de/");
    assert_eq!(page(&Topic::WhatsNew, "en"), "whats-new");
    assert_eq!(page(&Topic::WhatsNew, "de"), "de/whats-new");
}

#[test]
fn a_language_without_docs_gets_the_english_pages() {
    assert_eq!(page(&Topic::WhatsNew, "fr"), "whats-new");
    assert_eq!(page(&module("builtin.crop"), "fr"), "modules/crop");
}

#[test]
fn the_window_sends_its_topics_as_json() {
    let topic: Topic = serde_json::from_str(r#"{"kind":"module","id":"builtin.crop"}"#).unwrap();
    assert_eq!(topic, module("builtin.crop"));
    let topic: Topic = serde_json::from_str(r#"{"kind":"step","step":"export"}"#).unwrap();
    assert_eq!(topic, step(Step::Export));
    let topic: Topic = serde_json::from_str(r#"{"kind":"whatsNew"}"#).unwrap();
    assert_eq!(topic, Topic::WhatsNew);
    let topic: Topic = serde_json::from_str(r#"{"kind":"home"}"#).unwrap();
    assert_eq!(topic, Topic::Home);
}

// MARK: The pages exist

/// The Markdown file a help path stands for: a page is `<path>.md`, a folder (`modules/`) its `index.md`.
fn markdown(page: &str) -> (PathBuf, Option<String>) {
    let (path, anchor) = match page.split_once('#') {
        Some((path, anchor)) => (path, Some(anchor.to_owned())),
        None => (page, None),
    };
    let file = if path.is_empty() || path.ends_with('/') {
        docs().join(format!("{path}index.md"))
    } else {
        docs().join(format!("{path}.md"))
    };
    (file, anchor)
}

/// The heading ids of VitePress, close enough for our headings: lower case, letters and digits kept, everything else a hyphen, umlauts
/// turned into their base letter (the Swift test folds diacritics the same way).
fn slug(heading: &str) -> String {
    let folded: String = heading
        .chars()
        .map(|c| match c {
            'ä' | 'Ä' => 'a',
            'ö' | 'Ö' => 'o',
            'ü' | 'Ü' => 'u',
            other => other,
        })
        .flat_map(char::to_lowercase)
        .collect();
    folded
        .split(|c: char| !c.is_alphanumeric())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

#[test]
fn every_step_has_a_page_in_both_languages_and_its_anchor_is_a_heading() {
    let every_step = [
        Step::Frames,
        Step::Analyze,
        Step::Stack,
        Step::Linear,
        Step::Stretch,
        Step::Finish,
        Step::Export,
    ];
    for language in ["en", "de"] {
        for each in every_step {
            let (file, anchor) = markdown(&page(&step(each), language));
            let text = std::fs::read_to_string(&file)
                .unwrap_or_else(|_| panic!("{each:?} ({language}): no page at {}", file.display()));
            if let Some(anchor) = anchor {
                let ids: Vec<String> = text
                    .lines()
                    .filter(|line| line.starts_with('#'))
                    .map(|line| slug(line.trim_start_matches('#').trim()))
                    .collect();
                assert!(
                    ids.contains(&anchor),
                    "{each:?} ({language}): no heading with the id {anchor} in {}",
                    file.display()
                );
            }
        }
    }
}

#[test]
fn every_builtin_module_has_a_page_in_both_languages() {
    for language in ["en", "de"] {
        for module_info in stack_modules::builtin_modules() {
            let (file, _) = markdown(&page(&module(module_info.id()), language));
            assert!(
                file.is_file(),
                "{} ({language}): no page at {}",
                module_info.id(),
                file.display()
            );
        }
    }
}

/// With a built site (`pnpm --dir docs build`), the anchors must be ids in the real pages too: the slug above is only an approximation of
/// VitePress'. Without a build there is nothing to compare, and the test says so.
#[test]
fn the_anchors_are_ids_in_the_built_pages() {
    let dist = docs().join(".vitepress/dist");
    if !dist.join("index.html").is_file() {
        eprintln!(
            "no built docs at {}: the anchors were checked against the sources only",
            dist.display()
        );
        return;
    }
    for language in ["en", "de"] {
        for each in [Step::Frames, Step::Export] {
            let page = page(&step(each), language);
            let (path, anchor) = page.split_once('#').unwrap();
            let html = std::fs::read_to_string(dist.join(format!("{path}.html"))).unwrap();
            assert!(
                html.contains(&format!("id=\"{anchor}\"")),
                "{each:?} ({language}): the built page {path} has no id {anchor}"
            );
        }
    }
}
