//! A project on disk (Swift: `ProjectFolder.swift`): one folder holding the manifest `project.siderea` and the fixed subfolders
//! for everything Siderea produces. The frames stay where they are; the manifest only references them.
//!
//! Left to the agents that own the types: `cache`, `results`, `masters`, `logs` and `analysis` (Swift: `ProjectCache`,
//! `ProjectResults`, `ProjectMasters`, `ProjectLogs`, `FrameAnalysisStore`), as `impl ProjectFolder` in their own modules.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::folder_size::{FileSize, FolderSize};

/// A project folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectFolder {
    pub url: PathBuf,
}

impl ProjectFolder {
    pub const MANIFEST_NAME: &'static str = "project.siderea";
    /// Intermediate results of stacking and the edit history.
    pub const CACHE_NAME: &'static str = "cache";
    /// Master frames built for this project.
    pub const MASTERS_NAME: &'static str = "masters";
    /// Finished stacks, saved automatically.
    pub const RESULTS_NAME: &'static str = "results";
    /// Where the export dialog starts.
    pub const EXPORT_NAME: &'static str = "export";
    /// One plain-text log per stacking run.
    pub const LOGS_NAME: &'static str = "logs";
    /// The open windows of the project (SIDEREA-214): a session package written with every save.
    pub const WORKSPACE_NAME: &'static str = "workspace.sidereasession";

    pub fn new(url: impl Into<PathBuf>) -> ProjectFolder {
        ProjectFolder { url: url.into() }
    }

    pub fn manifest_url(&self) -> PathBuf {
        self.url.join(Self::MANIFEST_NAME)
    }

    pub fn cache_url(&self) -> PathBuf {
        self.url.join(Self::CACHE_NAME)
    }

    pub fn masters_url(&self) -> PathBuf {
        self.url.join(Self::MASTERS_NAME)
    }

    pub fn results_url(&self) -> PathBuf {
        self.url.join(Self::RESULTS_NAME)
    }

    pub fn export_url(&self) -> PathBuf {
        self.url.join(Self::EXPORT_NAME)
    }

    pub fn logs_url(&self) -> PathBuf {
        self.url.join(Self::LOGS_NAME)
    }

    pub fn workspace_url(&self) -> PathBuf {
        self.url.join(Self::WORKSPACE_NAME)
    }

    /// Bytes everything below the project folder takes up (manifest, cache, masters, results, export and logs), split by
    /// subfolder. The frames are referenced, not copied, so they are not counted. A missing folder is all zeros. Symbolic links
    /// are not counted.
    pub fn size_breakdown(&self) -> SizeBreakdown {
        self.size_breakdown_cancellable(&|| false)
    }

    /// `size_breakdown`, stopping early as soon as `is_cancelled` returns true (Swift: `Task.isCancelled`).
    pub fn size_breakdown_cancellable(&self, is_cancelled: &dyn Fn() -> bool) -> SizeBreakdown {
        let mut breakdown = SizeBreakdown::default();
        let Ok(entries) = fs::read_dir(&self.url) else {
            return breakdown;
        };
        for entry in entries.flatten() {
            if is_cancelled() {
                break;
            }
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(metadata) = fs::symlink_metadata(&path) else {
                continue;
            };
            if metadata.is_dir() {
                let bytes = FolderSize::bytes_cancellable(&path, is_cancelled);
                match name.as_str() {
                    Self::CACHE_NAME => breakdown.cache = bytes,
                    Self::MASTERS_NAME => breakdown.masters = bytes,
                    Self::RESULTS_NAME => breakdown.results = bytes,
                    Self::EXPORT_NAME => breakdown.export = bytes,
                    Self::LOGS_NAME => breakdown.logs = bytes,
                    _ => breakdown.other += bytes,
                }
            } else if metadata.is_file() {
                breakdown.other += FileSize::bytes(&path);
            }
        }
        breakdown
    }

    /// Whether the folder holds a manifest, so it can be opened as a project.
    pub fn has_manifest(&self) -> bool {
        self.manifest_url().exists()
    }

    /// Creates the folder and any subfolder that is missing. Existing ones are left alone.
    pub fn ensure_subfolders(&self) -> io::Result<()> {
        for directory in [
            self.cache_url(),
            self.masters_url(),
            self.results_url(),
            self.export_url(),
            self.logs_url(),
        ] {
            fs::create_dir_all(directory)?;
        }
        Ok(())
    }

    /// The path of the folder.
    pub fn path(&self) -> &Path {
        &self.url
    }
}

/// The subfolders a breakdown shows one line each for, in the order shown (Swift: `SizeBreakdown.Part`); `other` only counts
/// towards the total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SizePart {
    Cache,
    Masters,
    Results,
    Export,
    Logs,
}

impl SizePart {
    pub const ALL: [SizePart; 5] = [
        SizePart::Cache,
        SizePart::Masters,
        SizePart::Results,
        SizePart::Export,
        SizePart::Logs,
    ];
}

/// Where the bytes below the project folder are, one value per fixed subfolder; `other` is the manifest and anything else that
/// lies directly in the folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SizeBreakdown {
    pub cache: i64,
    pub masters: i64,
    pub results: i64,
    pub export: i64,
    pub logs: i64,
    pub other: i64,
}

impl SizeBreakdown {
    pub fn total(&self) -> i64 {
        self.cache + self.masters + self.results + self.export + self.logs + self.other
    }

    /// Every `SizePart` with its bytes, in display order, so each UI lists the same folders the same way.
    pub fn parts(&self) -> Vec<(SizePart, i64)> {
        SizePart::ALL
            .into_iter()
            .map(|part| {
                let bytes = match part {
                    SizePart::Cache => self.cache,
                    SizePart::Masters => self.masters,
                    SizePart::Results => self.results,
                    SizePart::Export => self.export,
                    SizePart::Logs => self.logs,
                };
                (part, bytes)
            })
            .collect()
    }
}
