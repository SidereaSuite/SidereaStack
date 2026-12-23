//! The hand-over of an open image to Siderea Viewer through iCloud Drive (SIDEREA-250): Mac only. Swift: `ProjectMirror.updateCurrent` in
//! `SidereaStacking`. The Viewer reads the folder `iCloud Drive/Siderea/<project>/` of the iCloud container `iCloud.de.kuhlmay.siderea`;
//! this writes one file into it (`current.jpg`, the open image as the Share preset makes it) and its entry in `project.json`.
//!
//! What it does not do: copy results, reports or the field picture (the stack results of the project come with the Stack step), and it
//! does not coordinate the write with the iCloud daemon (`NSFileCoordinator`); the file is replaced in one rename, which iCloud picks up.
//! Entries and keys of the manifest this code does not know stay as they are. Tests hand in a temp folder; the real iCloud folder is
//! only ever looked up by [`icloud_folder`].

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};
use stack_stacking::MasterNaming;

/// The name of the file of the open image in the project's folder.
pub const CURRENT_FILE_NAME: &str = "current.jpg";
pub(crate) const MANIFEST_NAME: &str = "project.json";
pub(crate) const MANIFEST_VERSION: i64 = 1;

/// One writer at a time: a sync of the results and the current state both read and rewrite the same `project.json` (SIDEREA-259).
pub(crate) static WRITE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Siderea Viewer exists on the Mac, so only the Mac offers the hand-over.
pub fn is_available() -> bool {
    cfg!(target_os = "macos")
}

/// The folder of the iCloud container of the app suite on this Mac, if iCloud Drive is set up.
pub fn icloud_folder(home: &Path) -> Option<PathBuf> {
    let folder = home.join("Library/Mobile Documents/iCloud~de~kuhlmay~siderea/Documents");
    folder.is_dir().then_some(folder)
}

/// FNV-1a over the UTF-8 bytes as 8 hex digits: the same for every launch.
fn fingerprint(text: &str) -> String {
    let mut hash: u32 = 2_166_136_261;
    for byte in text.bytes() {
        hash = (hash ^ u32::from(byte)).wrapping_mul(16_777_619);
    }
    format!("{hash:08x}")
}

/// The folder name of a project: a name the file system takes as it is stays; one that sanitizing changed gets a hash of the original
/// after it, so two projects never share a folder.
pub fn folder_name(project_name: &str) -> String {
    let name = MasterNaming::sanitized_default(project_name);
    if name == project_name && !name.is_empty() {
        return name;
    }
    let shown = if name.is_empty() {
        "Project"
    } else {
        name.as_str()
    };
    format!("{shown} ({})", fingerprint(project_name))
}

/// Unix seconds as the ISO 8601 text of the manifest (`2026-12-21T17:26:31Z`, UTC, whole seconds).
pub fn iso8601(seconds: i64) -> String {
    let days = seconds.div_euclid(86_400);
    let rest = seconds.rem_euclid(86_400);
    // Days since 1970-01-01 to a civil date (Howard Hinnant's algorithm).
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3_600,
        rest % 3_600 / 60,
        rest % 60
    )
}

/// What `update_current` needs of the project.
pub struct Input<'a> {
    pub project_name: &'a str,
    pub title: &'a str,
}

/// Replaces the current state of the project in the Viewer folder `root/<project>/`: writes `jpeg` as `current.jpg` and updates its
/// entry (title, date, size) in `project.json`; every other entry and key of the manifest stays. A project without a manifest gets one.
/// A manifest of a newer version is refused rather than overwritten. Returns the folder.
pub fn update_current(
    root: &Path,
    input: &Input<'_>,
    jpeg: &[u8],
    now_seconds: i64,
) -> io::Result<PathBuf> {
    let _writer = WRITE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let folder = root.join(folder_name(input.project_name));
    fs::create_dir_all(&folder)?;
    let manifest_path = folder.join(MANIFEST_NAME);
    let mut manifest = match fs::read(&manifest_path) {
        Ok(data) => match serde_json::from_slice::<Value>(&data) {
            Ok(Value::Object(object)) => {
                if object.get("version").and_then(Value::as_i64).unwrap_or(1) > MANIFEST_VERSION {
                    return Err(io::Error::other(
                        "The project in iCloud Drive was written by a newer version of Siderea.",
                    ));
                }
                object
            }
            _ => new_manifest(input.project_name),
        },
        Err(_) => new_manifest(input.project_name),
    };

    write_replacing(&folder.join(CURRENT_FILE_NAME), jpeg)?;

    let created = iso8601(now_seconds);
    let mut results: Vec<Value> = manifest
        .get("results")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    results
        .retain(|entry| entry.get("fileName").and_then(Value::as_str) != Some(CURRENT_FILE_NAME));
    results.push(json!({
        "fileName": CURRENT_FILE_NAME,
        "previewFileName": CURRENT_FILE_NAME,
        "title": input.title,
        "createdAt": created,
        "size": jpeg.len(),
    }));
    // Newest first; the same moment sorts by file name.
    let key = |entry: &Value| {
        (
            entry
                .get("createdAt")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
            entry
                .get("fileName")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
        )
    };
    results.sort_by(|a, b| {
        let (a, b) = (key(a), key(b));
        b.0.cmp(&a.0).then(a.1.cmp(&b.1))
    });
    let newest = results
        .first()
        .and_then(|entry| entry.get("createdAt").cloned())
        .unwrap_or(Value::Null);
    manifest.insert("results".to_owned(), Value::Array(results));
    manifest.insert("date".to_owned(), newest);
    // A new current state is a new picture: deleting the old one on the Viewer does not hide it.
    if let Some(Value::Array(hidden)) = manifest.get_mut("hiddenFileNames") {
        hidden.retain(|name| name.as_str() != Some(CURRENT_FILE_NAME));
    }
    write_replacing(
        &manifest_path,
        &serde_json::to_vec_pretty(&Value::Object(manifest))?,
    )?;
    Ok(folder)
}

fn new_manifest(project_name: &str) -> Map<String, Value> {
    let mut manifest = Map::new();
    manifest.insert("version".to_owned(), json!(MANIFEST_VERSION));
    manifest.insert("name".to_owned(), json!(project_name));
    manifest.insert("results".to_owned(), json!([]));
    manifest.insert("hiddenFileNames".to_owned(), json!([]));
    manifest
}

/// Writes a file next to its place and moves it over the old one, so the Viewer never reads half of it.
pub(crate) fn write_replacing(path: &Path, data: &[u8]) -> io::Result<()> {
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, data)?;
    fs::rename(&temporary, path)
}
