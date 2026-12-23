//! Takes over what the Swift app keeps in its preferences (SIDEREA-250): the settings and the list of recent projects, on the first start
//! on a Mac. Read only: the Swift preferences file is opened for reading and never written, and the app finds it by `candidate_paths`, so
//! a test hands over a fixture instead. Security-scoped bookmarks of the recent projects are dropped: they open the folders for the
//! sandboxed Swift app only, and this app finds them by path.

use std::path::{Path, PathBuf};

use plist::Value as Plist;
use serde_json::{Map, Number, Value};
use stack_stacking::RecentProjects;

use crate::settings::Settings;

/// The preferences domain of the Swift app.
pub const DOMAIN: &str = "de.kuhlmay.siderea.stack";

/// What the Swift app had saved.
#[derive(Debug, Clone, PartialEq)]
pub struct Imported {
    pub settings: Settings,
    pub recents: RecentProjects,
}

/// Where the preferences of the Swift app can be: the sandbox container first (the app is sandboxed), then the plain folder.
pub fn candidate_paths(home: &Path) -> Vec<PathBuf> {
    vec![
        home.join("Library/Containers")
            .join(DOMAIN)
            .join("Data/Library/Preferences")
            .join(format!("{DOMAIN}.plist")),
        home.join("Library/Preferences")
            .join(format!("{DOMAIN}.plist")),
    ]
}

/// The settings and recent projects of the first preferences file that exists and can be read; `None` when there is none.
pub fn import_first(candidates: &[PathBuf]) -> Option<Imported> {
    candidates.iter().find_map(|path| read(path))
}

pub fn read(path: &Path) -> Option<Imported> {
    let root = Plist::from_file(path).ok()?;
    let dictionary = root.as_dictionary()?;
    let mut object = Map::new();
    for (key, value) in dictionary {
        if let Some(json) = json_of(value) {
            object.insert(key.clone(), json);
        }
    }
    // The Export step's options are JSON bytes in the Swift preferences; unreadable bytes mean Share, as in Swift.
    if let Some(stored) = dictionary
        .get("exportSettings")
        .and_then(Plist::as_data)
        .and_then(|data| serde_json::from_slice::<Value>(data).ok())
    {
        object.insert("exportSettings".to_owned(), stored);
    }
    // The language is the first of `AppleLanguages` when the user chose one in the app.
    if let Some(language) = object
        .get("AppleLanguages")
        .and_then(|list| list.get(0))
        .and_then(Value::as_str)
    {
        let code = language.split(['-', '_']).next().unwrap_or("");
        if code == "en" || code == "de" {
            object.insert("language".to_owned(), Value::String(code.to_owned()));
        }
    }
    let settings = Settings::from_json(&Value::Object(object));
    let recents = dictionary
        .get("recentProjects")
        .and_then(Plist::as_data)
        .map(RecentProjects::decoding)
        .map(without_bookmarks)
        .unwrap_or_default();
    Some(Imported { settings, recents })
}

fn without_bookmarks(recents: RecentProjects) -> RecentProjects {
    RecentProjects::new(
        recents
            .entries()
            .iter()
            .cloned()
            .map(|mut entry| {
                entry.bookmark = None;
                entry
            })
            .collect(),
    )
}

fn json_of(value: &Plist) -> Option<Value> {
    Some(match value {
        Plist::Boolean(flag) => Value::Bool(*flag),
        Plist::Integer(number) => Value::Number(
            number
                .as_signed()
                .map(Number::from)
                .or_else(|| number.as_unsigned().map(Number::from))?,
        ),
        Plist::Real(number) => Value::Number(Number::from_f64(*number)?),
        Plist::String(text) => Value::String(text.clone()),
        Plist::Array(items) => Value::Array(items.iter().filter_map(json_of).collect()),
        Plist::Dictionary(entries) => Value::Object(
            entries
                .iter()
                .filter_map(|(key, value)| Some((key.clone(), json_of(value)?)))
                .collect(),
        ),
        _ => return None,
    })
}
