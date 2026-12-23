//! The mirror of a project's results in iCloud Drive (SIDEREA-259; Swift: `ProjectMirror.sync` and `ResultsMirror`): per result the FITS
//! file, a preview JPEG and the frame's numbers, per export its preview, and the one `project.json` the viewer app reads. Only results go;
//! the frames and the cache stay local. Mac only (`viewer_handoff::is_available`); everything here takes the folder it writes into, and
//! the tests hand in temp folders, never the real container.
//!
//! What it keeps from the Swift original: the viewer's deletions (`hiddenFileNames`) win over a result the Mac still has, only files the
//! mirror writes itself are ever removed, the current state (`current.jpg`) and the field picture stay while they have their file, and
//! keys of the manifest this code does not know stay as they are.
//!
//! What it does not do, and why:
//! - **No frame report page** (`<name>.report.html`): the Rust crates have no HTML renderer for the record yet (`FrameReport.html` in
//!   Swift), so a result is listed without `reportFileName`; the viewer shows it without the report link.
//! - **No field picture**: drawing it (`FieldImage`) is not ported; an existing entry stays, none is made.
//! - **No `NSFileCoordinator`**: calling it needs `unsafe`, which this crate forbids. The writes are single renames, and the manifest is
//!   read again right before it is written so a deletion the phone made meanwhile is honored, but a change that lands inside that last
//!   instant can still be overwritten. One writer at a time holds inside this process ([`WRITE_LOCK`]).

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde_json::{Map, Value, json};
use stack_stacking::report::record::{FrameReportRecord, Status};
use stack_stacking::{
    CaptureScope, CaptureSession, FrameGroup, ProjectResults, ResultFile, SessionMap,
};

use stack_core::DisplayStretch;
use stack_io::export::{ExportPreset, ExportWriter, prepared};
use stack_io::{FitsReader, ImageFormatRegistry};
use stack_stacking::{FrameProject, ProjectFolder};

use crate::l10n::{tr, trf};
use crate::viewer_handoff::{
    CURRENT_FILE_NAME, MANIFEST_NAME, MANIFEST_VERSION, WRITE_LOCK, folder_name, iso8601,
    write_replacing,
};

/// What `sync` needs of the project beyond its results.
#[derive(Debug, Clone)]
pub struct Input {
    pub project_name: String,
    pub object_name: Option<String>,
}

/// The JPEG of a result or an export (the long edge 2048), or why there is none; such a file is mirrored without a preview.
pub type Preview<'a> = &'a dyn Fn(&ResultFile) -> Result<Vec<u8>, String>;

/// The image files of an export folder the mirror takes along, as a preview only: the viewer shows them, it does not open them.
const EXPORT_EXTENSIONS: [&str; 9] = [
    "jpg", "jpeg", "png", "tif", "tiff", "fits", "fit", "fts", "xisf",
];

pub struct ProjectMirror {
    pub folder: PathBuf,
}

impl ProjectMirror {
    pub fn new(root: &Path, project_name: &str) -> ProjectMirror {
        ProjectMirror {
            folder: root.join(folder_name(project_name)),
        }
    }

    /// The manifest as it stands, every key kept; `None` when there is none or it cannot be read.
    pub fn read_manifest(&self) -> Option<Map<String, Value>> {
        let data = fs::read(self.folder.join(MANIFEST_NAME)).ok()?;
        match serde_json::from_slice::<Value>(&data).ok()? {
            Value::Object(object) => Some(object),
            _ => None,
        }
    }

    /// Brings the folder in line with `results` and `exports`: writes what is new or changed, removes what a deleted result or export
    /// left behind, and writes `project.json`. An export is mirrored as its JPEG alone (`export-<name>.jpg`; a JPEG export is copied as
    /// it is), never as the file itself, which can be a 32-bit TIFF of hundreds of megabytes. Returns the manifest.
    pub fn sync(
        &self,
        input: &Input,
        results: &ProjectResults,
        exports: &[PathBuf],
        preview: Preview<'_>,
    ) -> io::Result<Map<String, Value>> {
        let _writer = WRITE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let first = self.read_manifest();
        if let Some(manifest) = &first
            && manifest.get("version").and_then(Value::as_i64).unwrap_or(1) > MANIFEST_VERSION
        {
            return Err(io::Error::other(tr(
                "The project in iCloud Drive was written by a newer version of Siderea.",
            )));
        }
        fs::create_dir_all(&self.folder)?;

        // Results the viewer deleted stay out of the folder while the Mac still has them; the name is forgotten once the Mac result is gone.
        let hidden = hidden_names(first.as_ref());
        let mut still_hidden = BTreeSet::new();
        let mut entries: Vec<Value> = Vec::new();
        let mut newest: Option<FrameReportRecord> = None;

        for file in results.files() {
            let name = file_name(&file.path);
            if hidden.contains(&name) {
                still_hidden.insert(name);
                continue;
            }
            let base = stem(&file.path);
            let record = results.report(&file).ok().flatten();
            if newest.is_none() {
                newest.clone_from(&record);
            }
            copy_replacing(&file.path, &self.folder.join(&name))?;

            let preview_name = format!("{base}.jpg");
            let target = self.folder.join(&preview_name);
            let has_preview = if !target.exists() || is_older(&target, &file) {
                match preview(&file) {
                    Ok(data) => {
                        write_replacing(&target, &data)?;
                        true
                    }
                    Err(_) => false,
                }
            } else {
                true
            };

            let mut entry = Map::new();
            entry.insert("fileName".into(), json!(name));
            if has_preview {
                entry.insert("previewFileName".into(), json!(preview_name));
            }
            if let Some(record) = &record {
                if let Some(filter) = &record.filter {
                    entry.insert("filter".into(), json!(filter));
                }
                entry.insert("frameCount".into(), json!(used_lights(record).count()));
                entry.insert("totalExposure".into(), json!(light_exposure(record)));
                entry.insert("sessions".into(), sessions_of(record));
            }
            let created = record
                .as_ref()
                .map_or_else(|| seconds_of(&file), |r| r.created_at);
            entry.insert("createdAt".into(), json!(iso8601(created)));
            entry.insert("size".into(), json!(file.size));
            entries.push(Value::Object(entry));
        }

        let mut seen_exports = BTreeSet::new();
        let mut sorted: Vec<&PathBuf> = exports.iter().collect();
        sorted.sort_by_key(|path| file_name(path));
        for url in sorted {
            let extension = url
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if !EXPORT_EXTENSIONS.contains(&extension.as_str()) {
                continue;
            }
            let is_jpeg = extension == "jpg" || extension == "jpeg";
            let original = file_name(url);
            let name = format!(
                "export-{}",
                if is_jpeg {
                    original
                } else {
                    format!("{original}.jpg")
                }
            );
            if !seen_exports.insert(name.to_lowercase()) {
                continue;
            }
            if hidden.contains(&name) {
                still_hidden.insert(name);
                continue;
            }
            let file = results.file_at(url);
            if file.size == 0 {
                continue;
            }
            let target = self.folder.join(&name);
            if is_jpeg {
                copy_replacing(url, &target)?;
            } else if !target.exists() || is_older(&target, &file) {
                match preview(&file) {
                    Ok(data) => write_replacing(&target, &data)?,
                    Err(_) => continue,
                }
            }
            entries.push(json!({
                "fileName": name,
                "previewFileName": name,
                "createdAt": iso8601(seconds_of(&file)),
                "size": file.size,
            }));
        }

        // The current state of the open image is not a stack's or an export's to decide: it stays while it has its file. So does the
        // field picture, which belongs to the reference frame.
        let existing = self.read_manifest();
        if let Some(current) = existing
            .as_ref()
            .and_then(|m| entry_named(m, CURRENT_FILE_NAME))
            && self.folder.join(CURRENT_FILE_NAME).exists()
        {
            entries.push(current);
        }
        let field = existing
            .as_ref()
            .and_then(|m| m.get("field"))
            .filter(|field| {
                field
                    .get("fileName")
                    .and_then(Value::as_str)
                    .is_some_and(|name| self.folder.join(name).exists())
            })
            .cloned();

        // The viewer may have deleted something while this ran: what the manifest says now wins over what it said at the start.
        let latest = hidden_names(existing.as_ref());
        for name in latest.difference(&hidden) {
            entries.retain(|entry| entry.get("fileName").and_then(Value::as_str) != Some(name));
            still_hidden.insert(name.clone());
        }

        // Newest first, stacks, exports and the current state together.
        entries.sort_by(|a, b| key_of(b).cmp(&key_of(a)).then(name_of(a).cmp(&name_of(b))));
        let mut keep: BTreeSet<String> = entries
            .iter()
            .flat_map(|entry| {
                ["fileName", "previewFileName", "reportFileName"]
                    .into_iter()
                    .filter_map(|key| entry.get(key).and_then(Value::as_str).map(str::to_owned))
            })
            .collect();
        keep.insert(MANIFEST_NAME.to_owned());
        if let Some(name) = field
            .as_ref()
            .and_then(|f| f.get("fileName"))
            .and_then(Value::as_str)
        {
            keep.insert(name.to_owned());
        }
        // Whatever a deleted result or export left in the folder goes; the manifest is the list of what belongs here.
        for entry in fs::read_dir(&self.folder)?.filter_map(Result::ok) {
            let name = file_name(&entry.path());
            if !keep.contains(&name) && is_mirrored(&name) {
                let _ = fs::remove_file(entry.path());
            }
        }

        // Keys this code does not know stay: the new manifest starts from the old one.
        let mut manifest = existing.or(first).unwrap_or_default();
        manifest.insert("version".into(), json!(MANIFEST_VERSION));
        manifest.insert("name".into(), json!(input.project_name));
        set_or_remove(
            &mut manifest,
            "objectName",
            input.object_name.as_ref().map(|o| json!(o)),
        );
        set_or_remove(
            &mut manifest,
            "date",
            entries.first().and_then(|e| e.get("createdAt")).cloned(),
        );
        set_or_remove(
            &mut manifest,
            "totalExposure",
            newest.as_ref().map(|r| json!(light_exposure(r))),
        );
        set_or_remove(
            &mut manifest,
            "frameCount",
            newest.as_ref().map(|r| json!(used_lights(r).count())),
        );
        manifest.insert("results".into(), Value::Array(entries));
        set_or_remove(&mut manifest, "field", field);
        manifest.insert(
            "hiddenFileNames".into(),
            json!(still_hidden.into_iter().collect::<Vec<_>>()),
        );
        write_replacing(
            &self.folder.join(MANIFEST_NAME),
            &serde_json::to_vec_pretty(&Value::Object(manifest.clone()))?,
        )?;
        Ok(manifest)
    }
}

fn set_or_remove(manifest: &mut Map<String, Value>, key: &str, value: Option<Value>) {
    match value {
        Some(value) => {
            manifest.insert(key.to_owned(), value);
        }
        None => {
            manifest.remove(key);
        }
    }
}

fn hidden_names(manifest: Option<&Map<String, Value>>) -> BTreeSet<String> {
    manifest
        .and_then(|m| m.get("hiddenFileNames"))
        .and_then(Value::as_array)
        .map(|names| {
            names
                .iter()
                .filter_map(|name| name.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

fn entry_named(manifest: &Map<String, Value>, name: &str) -> Option<Value> {
    manifest
        .get("results")?
        .as_array()?
        .iter()
        .find(|entry| entry.get("fileName").and_then(Value::as_str) == Some(name))
        .cloned()
}

fn key_of(entry: &Value) -> String {
    entry
        .get("createdAt")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned()
}

fn name_of(entry: &Value) -> String {
    entry
        .get("fileName")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned()
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn stem(path: &Path) -> String {
    path.file_stem()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Whole seconds: the manifest stores ISO 8601 without fractions.
fn seconds_of(file: &ResultFile) -> i64 {
    file.modified
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| i64::try_from(elapsed.as_secs()).unwrap_or(0))
}

fn is_older(target: &Path, file: &ResultFile) -> bool {
    fs::metadata(target)
        .and_then(|metadata| metadata.modified())
        .is_ok_and(|modified| modified < file.modified)
}

/// Only the files the mirror writes itself are ever removed, so a file the user put into the folder stays.
fn is_mirrored(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.ends_with(".fits") || lower.ends_with(".jpg") || lower.ends_with(".report.html")
}

/// Copies `source` over `target` unless the target already is that file (same size and time), and gives the copy the source's time so
/// the next sync can tell (`fs::copy` does not keep it).
fn copy_replacing(source: &Path, target: &Path) -> io::Result<()> {
    let from = fs::metadata(source)?;
    if let Ok(to) = fs::metadata(target) {
        if to.len() == from.len() && to.modified().ok() == from.modified().ok() {
            return Ok(());
        }
        fs::remove_file(target)?;
    }
    fs::copy(source, target)?;
    if let Ok(modified) = from.modified() {
        fs::File::options()
            .write(true)
            .open(target)?
            .set_modified(modified)?;
    }
    Ok(())
}

fn used_lights(
    record: &FrameReportRecord,
) -> impl Iterator<Item = &stack_stacking::report::record::File> {
    record.files.iter().filter(|file| {
        file.group == FrameGroup::Lights && matches!(file.status, Status::Used | Status::Reference)
    })
}

fn light_exposure(record: &FrameReportRecord) -> f64 {
    used_lights(record).filter_map(|file| file.exposure).sum()
}

/// The sessions of the stack's lights with their frames and exposure, in the order the files come (the order of the nights).
fn sessions_of(record: &FrameReportRecord) -> Value {
    let title = |key: &str| -> String {
        if key == CaptureScope::ALL_VALUE {
            return tr("All Sessions");
        }
        CaptureScope::ids_of_key(key)
            .into_iter()
            .map(|id| {
                let info = record.sessions.iter().find(|session| session.id == id);
                let mut session = CaptureSession::new(id);
                session.night = info.and_then(|i| i.night.clone());
                session.name = info.and_then(|i| i.name.clone());
                session.title()
            })
            .collect::<Vec<_>>()
            .join(SessionMap::LIST_SEPARATOR)
    };
    let mut order: Vec<&str> = Vec::new();
    let mut groups: Vec<(usize, f64)> = Vec::new();
    for file in used_lights(record) {
        let index = order
            .iter()
            .position(|key| *key == file.session)
            .unwrap_or_else(|| {
                order.push(&file.session);
                groups.push((0, 0.0));
                order.len() - 1
            });
        groups[index].0 += 1;
        groups[index].1 += file.exposure.unwrap_or(0.0);
    }
    Value::Array(
        order
            .iter()
            .zip(groups)
            .map(|(key, (count, exposure))| {
                json!({"title": title(key), "frameCount": count, "exposure": exposure})
            })
            .collect(),
    )
}

/// Where the mirror goes, asked when a run ends so a changed setting counts: the folder of the app suite in iCloud Drive, or `None` while
/// the app-wide switch is off or iCloud Drive is not there.
pub type MirrorRoot = std::sync::Arc<dyn Fn() -> Option<PathBuf> + Send + Sync>;

/// The Share preset's JPEG of a result or an export. Linear data (FITS, XISF) is stretched like the screen would show it; a TIFF or PNG
/// export already carries its stretch and is only resized.
pub fn preview_jpeg(file: &ResultFile) -> Result<Vec<u8>, String> {
    let formats = ImageFormatRegistry::portable();
    let reader = formats
        .reader_for(&file.path)
        .ok_or_else(|| tr("This file format is not supported."))?;
    let image = reader.read(&file.path).map_err(|e| e.to_string())?;
    let settings = ExportPreset::Share.settings();
    let linear = matches!(
        file.path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .as_deref(),
        Some("fits" | "fit" | "fts" | "xisf")
    );
    let stretch = linear.then(|| DisplayStretch::auto(&image.channel_statistics(), true));
    let pixels = prepared(&image, &settings, stretch.as_ref()).map_err(|e| e.to_string())?;
    ExportWriter
        .encode(&pixels, &settings)
        .map_err(|e| e.to_string())
}

/// Mirrors the results of one project folder into `root`: the project's name, the object of the newest result, the exports folder.
pub fn mirror_project(root: &Path, project_name: &str, folder: &ProjectFolder) -> io::Result<()> {
    let results = ProjectResults::new(folder.results_url());
    let object_name = results.files().first().and_then(|newest| {
        FitsReader
            .read_info(&newest.path)
            .ok()
            .and_then(|info| info.metadata.object_name)
    });
    let exports: Vec<PathBuf> = fs::read_dir(folder.export_url())
        .map(|entries| entries.filter_map(Result::ok).map(|e| e.path()).collect())
        .unwrap_or_default();
    ProjectMirror::new(root, project_name)
        .sync(
            &Input {
                project_name: project_name.to_owned(),
                object_name,
            },
            &results,
            &exports,
            &preview_jpeg,
        )
        .map(drop)
}

/// What the end of a run does (Swift: `ProjectStore.mirrorResults`, `StackQueueModel.mirror`): mirrors the results unless the app-wide
/// switch (`root` is `None`) or the project's own is off. The answer is the failure's text; the results stay as they are.
pub fn after_run(
    root: &MirrorRoot,
    project: &FrameProject,
    folder: &ProjectFolder,
) -> Option<String> {
    if !project.stack_settings.mirrors_results {
        return None;
    }
    let root = root()?;
    mirror_project(&root, &project.name, folder)
        .err()
        .map(|error| {
            trf(
                "The results could not be mirrored to iCloud Drive: %@",
                &[&error],
            )
        })
}
