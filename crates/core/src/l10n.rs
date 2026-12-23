//! Swift: `NSLocalizedString(key, bundle: .module)` of the package targets, `DualText` and `TextLanguage` (SIDEREA-252).
//!
//! The language of the interface is one process-wide setting ([`set_language`], English until the app says otherwise). Each crate
//! with texts for the user bundles its own catalog in `locales/en.json` and `locales/de.json` and looks keys up in it through a
//! [`Catalog`], as each Swift target looks them up in its own bundle. A key is the English text (or a symbolic key such as
//! `files.menu.session`) exactly as in the Swift String Catalog; a text that is not in the catalog shows as the key, a text that
//! is missing in German shows in English.
//!
//! A catalog value writes its arguments as numbered placeholders, `{1}`, `{2}`, ... (the position of the argument, 1-based, so a
//! translation may reorder them), a literal brace as `{{` or `}}`. The files were made once from the Swift String
//! Catalogs. The catalogs of the crates have plain texts only: a singular and a plural are two keys (`1 minute` next to
//! `%lld minutes`). The catalog of the app, which the window shares, may also hold a plural, `{ "plural": 1, "one": "...",
//! "other": "..." }`: the argument at that position (1-based) decides, 1 takes `one`.
//!
//! What is written to a file, a cache key or a log never depends on the language: those texts are English constants, or a
//! [`DualText`] whose `english` side the log takes.

use serde::Deserialize;
use std::collections::HashMap;
use std::fmt::{self, Display, Write as _};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

/// A language the app is translated into.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Language {
    English,
    German,
}

impl Language {
    pub const ALL: [Language; 2] = [Language::English, Language::German];

    /// `en` or `de`, the names of the catalog files and of the setting.
    pub fn code(self) -> &'static str {
        match self {
            Language::English => "en",
            Language::German => "de",
        }
    }

    pub fn from_code(code: &str) -> Option<Language> {
        Language::ALL
            .into_iter()
            .find(|language| language.code() == code)
    }

    /// The language the system asks for: the first of the preferred languages (`de-DE`, `en_US`, `fr`, ...) that the app is
    /// translated into, English when it has none of them. This is how macOS picks the language of an app, and what "System" in
    /// the settings means.
    pub fn from_preferences<S: AsRef<str>>(preferred: &[S]) -> Language {
        preferred
            .iter()
            .find_map(|tag| {
                let tag = tag.as_ref().to_ascii_lowercase();
                Language::from_code(tag.split(['-', '_']).next().unwrap_or(""))
            })
            .unwrap_or(Language::English)
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

/// The language texts are looked up in.
pub fn language() -> Language {
    match CURRENT.load(Ordering::Relaxed) {
        1 => Language::German,
        _ => Language::English,
    }
}

/// Sets the language of the interface for the whole process. The app does it from its settings before it answers a request.
pub fn set_language(language: Language) {
    CURRENT.store(
        match language {
            Language::English => 0,
            Language::German => 1,
        },
        Ordering::Relaxed,
    );
}

/// Which text of a [`DualText`] is meant (Swift: `TextLanguage`): the one in the language of the interface, or the English one
/// that logs and files carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextLanguage {
    Localized,
    English,
}

impl TextLanguage {
    pub fn resolve(self) -> Language {
        match self {
            TextLanguage::Localized => language(),
            TextLanguage::English => Language::English,
        }
    }
}

/// A text in both languages (Swift: `DualText`, `LogText`): `localized` is what the screen shows, `english` what a log or a file
/// holds. An error that reaches both carries one.
#[derive(Debug, Clone, Default)]
pub struct DualText {
    pub localized: String,
    pub english: String,
}

impl DualText {
    /// A text that does not depend on the language.
    pub fn plain(text: impl Into<String>) -> DualText {
        let text = text.into();
        DualText {
            localized: text.clone(),
            english: text,
        }
    }

    pub fn new(localized: impl Into<String>, english: impl Into<String>) -> DualText {
        DualText {
            localized: localized.into(),
            english: english.into(),
        }
    }

    /// Calls `text` once per language, so one catalog lookup written once gives both.
    pub fn build(text: impl Fn(TextLanguage) -> String) -> DualText {
        DualText {
            localized: text(TextLanguage::Localized),
            english: text(TextLanguage::English),
        }
    }

    pub fn text(&self, language: TextLanguage) -> &str {
        match language {
            TextLanguage::Localized => &self.localized,
            TextLanguage::English => &self.english,
        }
    }
}

/// Two texts are equal when their English side is: the localized one follows the language of the moment.
impl PartialEq for DualText {
    fn eq(&self, other: &DualText) -> bool {
        self.english == other.english
    }
}

impl Eq for DualText {}

impl Display for DualText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.localized)
    }
}

impl From<&str> for DualText {
    fn from(text: &str) -> DualText {
        DualText::plain(text)
    }
}

impl From<String> for DualText {
    fn from(text: String) -> DualText {
        DualText::plain(text)
    }
}

impl From<&String> for DualText {
    fn from(text: &String) -> DualText {
        DualText::plain(text.as_str())
    }
}

impl PartialEq<str> for DualText {
    fn eq(&self, other: &str) -> bool {
        self.english == other
    }
}

impl PartialEq<&str> for DualText {
    fn eq(&self, other: &&str) -> bool {
        self.english == *other
    }
}

impl std::ops::Deref for DualText {
    type Target = str;

    /// The English text: what code that compares or searches the text of an error means.
    fn deref(&self) -> &str {
        &self.english
    }
}

/// Fills the numbered placeholders of `template` with `arguments` (`{1}` is the first). `{{` and `}}` are a brace. A placeholder
/// without an argument stays as it is.
pub fn fill(template: &str, arguments: &[&dyn Display]) -> String {
    let mut result = String::with_capacity(template.len() + 16);
    let mut rest = template;
    while let Some(at) = rest.find(['{', '}']) {
        result.push_str(&rest[..at]);
        let tail = &rest[at..];
        if tail.starts_with("{{") || tail.starts_with("}}") {
            result.push_str(&tail[..1]);
            rest = &tail[2..];
            continue;
        }
        let number = tail
            .strip_prefix('{')
            .and_then(|inner| inner.split_once('}'))
            .and_then(|(digits, _)| digits.parse::<usize>().ok());
        match number {
            Some(position) => {
                match position
                    .checked_sub(1)
                    .and_then(|index| arguments.get(index))
                {
                    Some(argument) => {
                        let _ = write!(result, "{argument}");
                    }
                    None => result.push_str(&tail[..tail.find('}').unwrap_or(0) + 1]),
                }
                rest = &tail[tail.find('}').unwrap_or(0) + 1..];
            }
            None => {
                result.push_str(&tail[..1]);
                rest = &tail[1..];
            }
        }
    }
    result.push_str(rest);
    result
}

/// A number with `decimals` decimals in the way of the language of the interface: `1.50` in English, `1,50` in German.
pub fn decimal(value: f64, decimals: usize) -> String {
    decimal_in(language(), value, decimals)
}

pub fn decimal_in(language: Language, value: f64, decimals: usize) -> String {
    let text = format!("{value:.decimals$}");
    match language {
        Language::English => text,
        Language::German => text.replace('.', ","),
    }
}

/// What a catalog file holds could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogError {
    pub language: Language,
    pub message: String,
}

impl Display for CatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "catalog {}.json is not a flat object of texts: {}",
            self.language.code(),
            self.message
        )
    }
}

impl std::error::Error for CatalogError {}

/// The texts of one crate in both languages (Swift: the String Catalog of a target and its bundle). Declare it as a `static` with
/// the two embedded files; the JSON is read on the first lookup.
pub struct Catalog {
    english: &'static str,
    german: &'static str,
    parsed: OnceLock<Parsed>,
}

struct Parsed {
    english: HashMap<String, Entry>,
    german: HashMap<String, Entry>,
}

/// A value of a catalog: a text, or the forms of a plural.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum Entry {
    Text(String),
    Plural {
        plural: usize,
        one: String,
        other: String,
    },
}

impl Entry {
    /// The template that applies to `arguments`: a plural counts the argument it names.
    fn template(&self, arguments: &[&dyn Display]) -> &str {
        match self {
            Entry::Text(text) => text,
            Entry::Plural { plural, one, other } => {
                let counted = plural
                    .checked_sub(1)
                    .and_then(|index| arguments.get(index))
                    .and_then(|count| count.to_string().parse::<i64>().ok());
                if counted == Some(1) { one } else { other }
            }
        }
    }
}

fn parse(language: Language, json: &str) -> Result<HashMap<String, Entry>, CatalogError> {
    serde_json::from_str(json).map_err(|error| CatalogError {
        language,
        message: error.to_string(),
    })
}

impl Catalog {
    pub const fn new(english: &'static str, german: &'static str) -> Catalog {
        Catalog {
            english,
            german,
            parsed: OnceLock::new(),
        }
    }

    /// The two files read, or what is wrong with them. A catalog that cannot be read shows every key as it is, so the app still
    /// runs; the check of the catalogs fails on it.
    pub fn read(&self) -> Result<(), CatalogError> {
        parse(Language::English, self.english)?;
        parse(Language::German, self.german)?;
        Ok(())
    }

    fn parsed(&self) -> &Parsed {
        self.parsed.get_or_init(|| Parsed {
            english: parse(Language::English, self.english).unwrap_or_default(),
            german: parse(Language::German, self.german).unwrap_or_default(),
        })
    }

    /// Whether the catalog of `language` has an entry of its own for `key` (a lookup falls back to English and to the key).
    pub fn contains(&self, language: Language, key: &str) -> bool {
        let parsed = self.parsed();
        match language {
            Language::English => parsed.english.contains_key(key),
            Language::German => parsed.german.contains_key(key),
        }
    }

    /// The entry of `key` in `language`: German falls back to English.
    fn entry(&self, language: Language, key: &str) -> Option<&Entry> {
        let parsed = self.parsed();
        match language {
            Language::English => parsed.english.get(key),
            Language::German => parsed.german.get(key).or_else(|| parsed.english.get(key)),
        }
    }

    /// The text of `key` in the language of the interface (Swift: `NSLocalizedString(key, bundle: .module, ...)`).
    pub fn text(&self, key: &str) -> String {
        self.text_in(TextLanguage::Localized, key)
    }

    pub fn text_in(&self, language: TextLanguage, key: &str) -> String {
        self.format_in(language, key, &[])
    }

    /// The text of `key` with its placeholders filled (Swift: `String(format: NSLocalizedString(...), ...)`).
    pub fn format(&self, key: &str, arguments: &[&dyn Display]) -> String {
        self.format_in(TextLanguage::Localized, key, arguments)
    }

    pub fn format_in(
        &self,
        language: TextLanguage,
        key: &str,
        arguments: &[&dyn Display],
    ) -> String {
        self.format_for(language.resolve(), key, arguments)
    }

    /// [`Catalog::format`] in a given language: for a text that is written in a language of its own choosing (the text of an export
    /// overlay follows the overlay's language, not the one of the interface).
    pub fn format_for(&self, language: Language, key: &str, arguments: &[&dyn Display]) -> String {
        match self.entry(language, key) {
            Some(entry) => fill(entry.template(arguments), arguments),
            None => key.to_string(),
        }
    }

    /// The text of `key` in both languages, for what a log or a file also has to say.
    pub fn dual(&self, key: &str, arguments: &[&dyn Display]) -> DualText {
        DualText::build(|language| self.format_in(language, key, arguments))
    }
}
