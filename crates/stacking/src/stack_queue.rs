//! Swift: `Queue/StackQueue.swift`. The stack queue (SIDEREA-157): project folders that are stacked one after another without a
//! window. A pure value, so the order, the statuses and what survives a restart are tested without running anything;
//! `StackQueueRunner` works through it, `StackQueueStore` (in `stack_queue_file.rs`) keeps it on disk, `StackQueueEstimate` says
//! how long it will take.
//!
//! Dates are whole seconds (`Moment`): the queue file stores them as `.iso8601` text, which has no fractions either.

use std::path::{Path, PathBuf};

use crate::stack_variant::Uuid;
use crate::stacking_session::normalize;
use crate::time::Moment;

/// Where an entry stands.
#[derive(Debug, Clone, PartialEq)]
pub enum EntryStatus {
    Waiting,
    /// `fraction` is 0...1 of the whole run, `step_name` the step that reported last.
    Running {
        fraction: f64,
        step_name: Option<String>,
    },
    /// The FITS files the run saved into the project's `results` folder (none for a run that only built masters).
    Finished {
        result_paths: Vec<String>,
    },
    /// The user's message: why the run could not start or what went wrong in it.
    Failed {
        message: String,
    },
    Cancelled,
}

/// One project folder in the queue (Swift: `StackQueue.Entry`).
#[derive(Debug, Clone, PartialEq)]
pub struct StackQueueEntry {
    pub id: Uuid,
    /// The project folder, standardized.
    pub folder_path: String,
    pub name: String,
    pub status: EntryStatus,
    /// The lights a run would stack, for the estimate; `None` when it is not known.
    pub light_count: Option<usize>,
    pub added_at: Moment,
    pub started_at: Option<Moment>,
    pub finished_at: Option<Moment>,
    /// What went wrong after the stacks were made (a result that could not be saved), for a finished entry; empty otherwise.
    pub warnings: Vec<String>,
}

impl StackQueueEntry {
    pub fn is_waiting(&self) -> bool {
        self.status == EntryStatus::Waiting
    }

    pub fn is_running(&self) -> bool {
        matches!(self.status, EntryStatus::Running { .. })
    }

    /// Finished, failed or cancelled: nothing more will happen to it.
    pub fn is_done(&self) -> bool {
        !self.is_waiting() && !self.is_running()
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct StackQueue {
    entries: Vec<StackQueueEntry>,
}

impl StackQueue {
    pub fn new(entries: Vec<StackQueueEntry>) -> StackQueue {
        StackQueue { entries }
    }

    pub fn entries(&self) -> &[StackQueueEntry] {
        &self.entries
    }

    pub fn entry(&self, id: &Uuid) -> Option<&StackQueueEntry> {
        self.entries.iter().find(|entry| &entry.id == id)
    }

    /// The entry that is being stacked, if any. There is at most one.
    pub fn running(&self) -> Option<&StackQueueEntry> {
        self.entries.iter().find(|entry| entry.is_running())
    }

    /// The entry that is next in line.
    pub fn next_waiting(&self) -> Option<&StackQueueEntry> {
        self.entries.iter().find(|entry| entry.is_waiting())
    }

    pub fn waiting(&self) -> Vec<&StackQueueEntry> {
        self.entries
            .iter()
            .filter(|entry| entry.is_waiting())
            .collect()
    }

    /// What makes two folders the same folder: whatever their spelling (`..`, a trailing slash), through a symbolic link, and on
    /// macOS (APFS is case-insensitive by default) and Windows whatever their case. A queue entry keeps its own spelling in
    /// `folder_path`; compare folders by this key.
    pub fn folder_key(folder: &Path) -> String {
        let path = resolved(folder).to_string_lossy().into_owned();
        if cfg!(any(target_os = "macos", target_os = "windows")) {
            path.to_lowercase()
        } else {
            path
        }
    }

    // MARK: Adding and removing

    /// Puts the project folder at the end of the queue. `None`, and nothing added, when the same folder already waits or runs: a
    /// finished, failed or cancelled entry does not count, so a folder can be queued again. `name` is the folder's name unless
    /// given.
    pub fn add(
        &mut self,
        folder: &Path,
        name: Option<&str>,
        light_count: Option<usize>,
        now: Moment,
        id: Uuid,
    ) -> Option<Uuid> {
        let key = Self::folder_key(folder);
        if self
            .entries
            .iter()
            .any(|entry| !entry.is_done() && Self::folder_key(Path::new(&entry.folder_path)) == key)
        {
            return None;
        }
        let standardized = standardized(folder);
        let name = name.map(str::to_string).unwrap_or_else(|| {
            standardized
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default()
        });
        self.entries.push(StackQueueEntry {
            id: id.clone(),
            folder_path: standardized.to_string_lossy().into_owned(),
            name,
            status: EntryStatus::Waiting,
            light_count,
            added_at: now,
            started_at: None,
            finished_at: None,
            warnings: Vec::new(),
        });
        Some(id)
    }

    /// `add` for several folders in order; the ids of the entries made (a folder that was already there has none).
    pub fn add_folders(&mut self, folders: &[PathBuf], now: Moment) -> Vec<Uuid> {
        folders
            .iter()
            .filter_map(|folder| self.add(folder, None, None, now, Uuid::generate()))
            .collect()
    }

    /// Takes the entry out. False when there is none with this id or it is the one being stacked.
    pub fn remove(&mut self, id: &Uuid) -> bool {
        match self.entries.iter().position(|entry| &entry.id == id) {
            Some(index) if !self.entries[index].is_running() => {
                self.entries.remove(index);
                true
            }
            _ => false,
        }
    }

    /// Takes out every entry that is over: finished, failed and cancelled ones.
    pub fn clear_finished(&mut self) {
        self.entries.retain(|entry| !entry.is_done());
    }

    // MARK: Status

    /// Waiting to running. False when the entry is not waiting or another one is running already (only one is stacked at a time).
    pub fn mark_running(&mut self, id: &Uuid, now: Moment) -> bool {
        if self.running().is_some() {
            return false;
        }
        match self.entries.iter_mut().find(|entry| &entry.id == id) {
            Some(entry) if entry.is_waiting() => {
                entry.status = EntryStatus::Running {
                    fraction: 0.0,
                    step_name: None,
                };
                entry.started_at = Some(now);
                entry.finished_at = None;
                true
            }
            _ => false,
        }
    }

    /// Where the running entry is; ignored for any other entry. A fraction outside 0...1 is clamped.
    pub fn set_progress(&mut self, id: &Uuid, fraction: f64, step_name: Option<String>) {
        if let Some(entry) = self
            .entries
            .iter_mut()
            .find(|entry| &entry.id == id && entry.is_running())
        {
            entry.status = EntryStatus::Running {
                fraction: fraction.clamp(0.0, 1.0),
                step_name,
            };
        }
    }

    pub fn mark_finished(
        &mut self,
        id: &Uuid,
        result_paths: Vec<String>,
        warnings: Vec<String>,
        now: Moment,
    ) {
        if let Some(entry) = self
            .entries
            .iter_mut()
            .find(|entry| &entry.id == id && !entry.is_done())
        {
            entry.warnings = warnings;
            entry.status = EntryStatus::Finished { result_paths };
            entry.finished_at = Some(now);
        }
    }

    pub fn mark_failed(&mut self, id: &Uuid, message: impl Into<String>, now: Moment) {
        self.finish(
            id,
            EntryStatus::Failed {
                message: message.into(),
            },
            now,
        );
    }

    pub fn mark_cancelled(&mut self, id: &Uuid, now: Moment) {
        self.finish(id, EntryStatus::Cancelled, now);
    }

    /// An entry that is over stays as it is. A waiting one can end too: it failed a check before its turn (a mosaic that is not
    /// solved).
    fn finish(&mut self, id: &Uuid, status: EntryStatus, now: Moment) {
        if let Some(entry) = self
            .entries
            .iter_mut()
            .find(|entry| &entry.id == id && !entry.is_done())
        {
            entry.status = status;
            entry.finished_at = Some(now);
        }
    }

    // MARK: Restart

    /// The queue as it stands after the app was quit: an entry that was running did not finish, so it waits again (its steps are in
    /// the project's cache, so the next run picks up from there).
    pub fn restored(&self) -> StackQueue {
        let mut queue = self.clone();
        for entry in &mut queue.entries {
            if entry.is_running() {
                entry.status = EntryStatus::Waiting;
                entry.started_at = None;
            }
        }
        queue
    }
}

/// The path made absolute with `.` and `..` removed (Swift: `standardizedFileURL`).
fn standardized(path: &Path) -> PathBuf {
    normalize(&std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()))
}

/// The standardized path with every symbolic link of the part that exists resolved (Swift: `resolvingSymlinksInPath`).
fn resolved(path: &Path) -> PathBuf {
    let absolute = standardized(path);
    let mut rest: Vec<std::ffi::OsString> = Vec::new();
    let mut current = absolute.as_path();
    loop {
        if let Ok(real) = std::fs::canonicalize(current) {
            let mut result = real;
            for part in rest.iter().rev() {
                result.push(part);
            }
            return normalize(&result);
        }
        match (current.file_name(), current.parent()) {
            (Some(name), Some(parent)) => {
                rest.push(name.to_os_string());
                current = parent;
            }
            _ => return absolute,
        }
    }
}
