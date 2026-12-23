//! Which page of the bundled docs a topic lives on (Swift: `HelpPage` in `SidereaCore` and `WorkflowStep.helpPage` in `SidereaSession`).
//! A page is a path relative to the root of the built site, without extension; English sits at the root, every other documented
//! language under its code. Module ids never change, so neither do these paths.

use serde::Deserialize;

/// The workflow steps that have a help button (the ids of the window's `WorkflowStepId`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Step {
    Frames,
    Analyze,
    Stack,
    Linear,
    Stretch,
    Finish,
    Export,
}

/// What a help button asks for.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Topic {
    /// The start page of the docs.
    Home,
    /// The "What's new" page.
    WhatsNew,
    /// A module, by its id (`builtin.histogram-stretch`).
    Module { id: String },
    /// A workflow step.
    Step { step: Step },
}

/// The languages the docs are written in, besides English at the root (Swift: `HelpPage.translatedLanguages`).
const TRANSLATED_LANGUAGES: [&str; 1] = ["de"];

/// The folder of a language in the built site: `de/` for German, nothing for English and for a language without docs.
fn prefix(language: &str) -> String {
    if TRANSLATED_LANGUAGES.contains(&language) {
        format!("{language}/")
    } else {
        String::new()
    }
}

/// The guide page `slug`, scrolled to the heading `anchor` where the page covers more than the topic. The anchor is the heading's id, which
/// differs per language because the headings are written in the language of the page.
fn guide(slug: &str, anchor: Option<(&str, &str)>, language: &str) -> String {
    let anchor = anchor.map_or_else(String::new, |(english, german)| {
        format!("#{}", if language == "de" { german } else { english })
    });
    format!("{}guide/{slug}{anchor}", prefix(language))
}

/// The page of `topic` in `language` (`en` or `de`; a language without docs gets the English ones).
pub fn page(topic: &Topic, language: &str) -> String {
    match topic {
        Topic::Home => prefix(language),
        Topic::WhatsNew => format!("{}whats-new", prefix(language)),
        Topic::Module { id } => {
            let slug = id.strip_prefix("builtin.").unwrap_or(id);
            format!("{}modules/{slug}", prefix(language))
        }
        Topic::Step { step } => match step {
            Step::Frames => guide(
                "window",
                Some(("the-frames-step", "der-schritt-frames")),
                language,
            ),
            Step::Analyze => guide("analyze", None, language),
            Step::Stack => guide("stacking", None, language),
            Step::Linear | Step::Stretch | Step::Finish => format!("{}modules/", prefix(language)),
            Step::Export => guide(
                "window",
                Some(("the-export-step", "der-schritt-export")),
                language,
            ),
        },
    }
}
