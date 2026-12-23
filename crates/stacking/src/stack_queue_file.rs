//! Swift: `Queue/StackQueueFile.swift`. The queue as a JSON document with a version, so a later Siderea can change it and an earlier
//! one does not misread it. The text is what Swift's encoder writes (`.prettyPrinted`, `.sortedKeys`, dates as `.iso8601`, a case
//! with associated values as `{"<case>": {...}}`), so the Mac and the Rust core read each other's files.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::master_library::{iso8601, parse_iso8601};
use crate::stack_queue::{EntryStatus, StackQueue, StackQueueEntry};
use crate::stack_variant::Uuid;
use crate::swift_json::{SwiftJsonStyle, to_swift_json};
use crate::time::Moment;

pub struct StackQueueFile;

impl StackQueueFile {
    pub const CURRENT_VERSION: i64 = 1;

    pub fn encode(queue: &StackQueue) -> String {
        let entries: Vec<Value> = queue.entries().iter().map(entry_json).collect();
        to_swift_json(
            &json!({ "version": Self::CURRENT_VERSION, "entries": entries }),
            SwiftJsonStyle::PRETTY,
        )
    }

    /// The queue the data holds, with an entry that was running waiting again (the app was quit under it). Data that is damaged or
    /// was written by a newer version gives an empty queue: the queue is a convenience, never a reason not to start.
    pub fn decode(data: &[u8]) -> StackQueue {
        Self::decode_without_restoring(data)
            .map(|queue| queue.restored())
            .unwrap_or_default()
    }

    /// The queue exactly as stored; `None` for damaged data and for a version this one does not know.
    pub fn decode_without_restoring(data: &[u8]) -> Option<StackQueue> {
        let document: Value = serde_json::from_slice(data).ok()?;
        let version = document.get("version")?.as_i64()?;
        if version > Self::CURRENT_VERSION {
            return None;
        }
        let entries = document
            .get("entries")?
            .as_array()?
            .iter()
            .map(entry_from_json)
            .collect::<Option<Vec<_>>>()?;
        Some(StackQueue::new(entries))
    }
}

/// The queue's file on disk: the only place of the stack queue that touches files.
#[derive(Debug, Clone)]
pub struct StackQueueStore {
    pub path: PathBuf,
}

impl StackQueueStore {
    pub fn new(path: impl Into<PathBuf>) -> StackQueueStore {
        StackQueueStore { path: path.into() }
    }

    /// What the file holds; an empty queue for a file that is missing, damaged or newer than this version.
    pub fn load(&self) -> StackQueue {
        fs::read(&self.path)
            .map(|data| StackQueueFile::decode(&data))
            .unwrap_or_default()
    }

    /// Writes the queue atomically, creating the folder if need be.
    pub fn save(&self, queue: &StackQueue) -> io::Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        write_atomically(&self.path, StackQueueFile::encode(queue).as_bytes())
    }
}

/// Writes next to the target and renames, so a failed write never leaves a half-written file under the target's name.
fn write_atomically(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let temporary = path.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    fs::write(&temporary, bytes)?;
    fs::rename(&temporary, path).inspect_err(|_| {
        let _ = fs::remove_file(&temporary);
    })
}

fn entry_json(entry: &StackQueueEntry) -> Value {
    let mut object = Map::new();
    object.insert("id".into(), entry.id.as_str().into());
    object.insert("folderPath".into(), entry.folder_path.clone().into());
    object.insert("name".into(), entry.name.clone().into());
    object.insert("status".into(), status_json(&entry.status));
    if let Some(count) = entry.light_count {
        object.insert("lightCount".into(), count.into());
    }
    object.insert("addedAt".into(), iso8601(entry.added_at).into());
    if let Some(moment) = entry.started_at {
        object.insert("startedAt".into(), iso8601(moment).into());
    }
    if let Some(moment) = entry.finished_at {
        object.insert("finishedAt".into(), iso8601(moment).into());
    }
    object.insert("warnings".into(), json!(entry.warnings));
    Value::Object(object)
}

fn status_json(status: &EntryStatus) -> Value {
    match status {
        EntryStatus::Waiting => json!({ "waiting": {} }),
        EntryStatus::Running {
            fraction,
            step_name,
        } => {
            let mut inner = Map::new();
            inner.insert("fraction".into(), json!(fraction));
            if let Some(name) = step_name {
                inner.insert("stepName".into(), name.clone().into());
            }
            json!({ "running": inner })
        }
        EntryStatus::Finished { result_paths } => {
            json!({ "finished": { "resultPaths": result_paths } })
        }
        EntryStatus::Failed { message } => json!({ "failed": { "message": message } }),
        EntryStatus::Cancelled => json!({ "cancelled": {} }),
    }
}

fn status_from_json(value: &Value) -> Option<EntryStatus> {
    let object = value.as_object()?;
    if object.len() != 1 {
        return None;
    }
    let (case, inner) = object.iter().next()?;
    let inner = inner.as_object()?;
    match case.as_str() {
        "waiting" => Some(EntryStatus::Waiting),
        "running" => Some(EntryStatus::Running {
            fraction: inner.get("fraction")?.as_f64()?,
            step_name: optional_string(inner.get("stepName"))?,
        }),
        "finished" => Some(EntryStatus::Finished {
            result_paths: strings(inner.get("resultPaths")?)?,
        }),
        "failed" => Some(EntryStatus::Failed {
            message: inner.get("message")?.as_str()?.to_string(),
        }),
        "cancelled" => Some(EntryStatus::Cancelled),
        _ => None,
    }
}

fn entry_from_json(value: &Value) -> Option<StackQueueEntry> {
    let object = value.as_object()?;
    let moment = |key: &str| -> Option<Option<Moment>> {
        match object.get(key) {
            None | Some(Value::Null) => Some(None),
            Some(Value::String(text)) => parse_iso8601(text).map(Some),
            Some(_) => None,
        }
    };
    Some(StackQueueEntry {
        id: Uuid::parse(object.get("id")?.as_str()?)?,
        folder_path: object.get("folderPath")?.as_str()?.to_string(),
        name: object.get("name")?.as_str()?.to_string(),
        status: status_from_json(object.get("status")?)?,
        light_count: match object.get("lightCount") {
            None | Some(Value::Null) => None,
            Some(count) => Some(usize::try_from(count.as_i64()?).ok()?),
        },
        added_at: moment("addedAt")??,
        started_at: moment("startedAt")?,
        finished_at: moment("finishedAt")?,
        // A file written before `warnings` existed has none.
        warnings: match object.get("warnings") {
            None | Some(Value::Null) => Vec::new(),
            Some(list) => strings(list)?,
        },
    })
}

/// `Some(None)` for an absent or null value, `None` for one that is not a string.
fn optional_string(value: Option<&Value>) -> Option<Option<String>> {
    match value {
        None | Some(Value::Null) => Some(None),
        Some(Value::String(text)) => Some(Some(text.clone())),
        Some(_) => None,
    }
}

fn strings(value: &Value) -> Option<Vec<String>> {
    value
        .as_array()?
        .iter()
        .map(|item| item.as_str().map(str::to_string))
        .collect()
}
