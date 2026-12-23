//! Swift: `ProjectCache` (in `StackingCache.swift`). The `cache` folder of a project: stacking intermediates in one folder per
//! step, plus the parked undo history of the open image in `history` and the stored measurements of the lights in `analysis`.
//! The first can be cleared at any time; the second is in use while an image is open; the third is what the Analyze step produced
//! and costs minutes to recreate, so clearing the stacking cache keeps it.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::folder_size::FolderSize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectCache {
    pub url: PathBuf,
}

/// What the cache holds, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheSizes {
    /// Bytes the stacking steps hold.
    pub stacking: i64,
    /// Bytes the undo history holds.
    pub history: i64,
    /// Bytes the stored measurements of the lights hold.
    pub analysis: i64,
}

impl CacheSizes {
    pub fn total(&self) -> i64 {
        self.stacking + self.history + self.analysis
    }
}

impl ProjectCache {
    pub const HISTORY_NAME: &'static str = "history";
    pub const ANALYSIS_NAME: &'static str = "analysis";
    pub const GRAXPERT_NAME: &'static str = "graxpert";
    /// The folder inside the cache where this crate's runs keep their steps. The record of a step is not the Swift app's (its key
    /// is a Swift `String(reflecting:)`), so a run never shares a step folder with it: a cache of the Swift app is neither read nor
    /// deleted. Clearing the stacking cache clears this folder too, like any other.
    pub const STACK_FOLDER_NAME: &'static str = "stack-rust";

    pub fn new(url: impl Into<PathBuf>) -> ProjectCache {
        ProjectCache { url: url.into() }
    }

    pub fn history_url(&self) -> PathBuf {
        self.url.join(Self::HISTORY_NAME)
    }

    pub fn analysis_url(&self) -> PathBuf {
        self.url.join(Self::ANALYSIS_NAME)
    }

    /// The exchange folder of "Open in GraXpert": the image sent and the result that comes back.
    pub fn graxpert_url(&self) -> PathBuf {
        self.url.join(Self::GRAXPERT_NAME)
    }

    /// Where a run's steps live (`cache_directory` of `StackingSettings`).
    pub fn stack_url(&self) -> PathBuf {
        self.url.join(Self::STACK_FOLDER_NAME)
    }

    pub fn sizes(&self) -> CacheSizes {
        let history = FolderSize::bytes(&self.history_url());
        let analysis = FolderSize::bytes(&self.analysis_url());
        CacheSizes {
            stacking: (FolderSize::bytes(&self.url) - history - analysis).max(0),
            history,
            analysis,
        }
    }

    /// Deletes everything but the undo history: the stacking intermediates and the stored measurements, which belong to frames
    /// that are gone when a project is cleared.
    pub fn clear_all_but_history(&self) -> io::Result<()> {
        self.clear_stacking()?;
        remove_if_exists(&self.analysis_url())
    }

    /// Deletes the stacking intermediates and keeps `history` and `analysis`. The project itself is not touched.
    pub fn clear_stacking(&self) -> io::Result<()> {
        let Ok(entries) = fs::read_dir(&self.url) else {
            return Ok(());
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            if name == Self::HISTORY_NAME || name == Self::ANALYSIS_NAME {
                continue;
            }
            remove_if_exists(&entry.path())?;
        }
        Ok(())
    }
}

fn remove_if_exists(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(_) => Ok(()),
    }
}
