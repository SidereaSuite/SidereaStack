//! Bytes of files and folders (Swift: `FolderSize.swift`).

use std::fs;
use std::path::Path;

/// Bytes of the regular files below a folder.
pub struct FolderSize;

impl FolderSize {
    /// Bytes of all regular files below `directory`; 0 if it does not exist. Symbolic links are not followed and not counted.
    pub fn bytes(directory: &Path) -> i64 {
        FolderSize::bytes_cancellable(directory, &|| false)
    }

    /// `bytes`, stopping early (with what was counted so far) as soon as `is_cancelled` returns true. It is asked before every
    /// entry (Swift: `Task.isCancelled`).
    pub fn bytes_cancellable(directory: &Path, is_cancelled: &dyn Fn() -> bool) -> i64 {
        let mut total = 0;
        walk(directory, is_cancelled, &mut total);
        total
    }
}

/// Returns false once the walk was cancelled.
fn walk(directory: &Path, is_cancelled: &dyn Fn() -> bool, total: &mut i64) -> bool {
    let Ok(entries) = fs::read_dir(directory) else {
        return true;
    };
    for entry in entries.flatten() {
        if is_cancelled() {
            return false;
        }
        let Ok(metadata) = fs::symlink_metadata(entry.path()) else {
            continue;
        };
        if metadata.is_dir() {
            if !walk(&entry.path(), is_cancelled, total) {
                return false;
            }
        } else if metadata.is_file() {
            *total += i64::try_from(metadata.len()).unwrap_or(i64::MAX);
        }
    }
    true
}

/// Bytes of one file.
pub struct FileSize;

impl FileSize {
    /// Bytes of one file, 0 if it does not exist or is no regular file. A symbolic link counts as the file it points to.
    pub fn bytes(file: &Path) -> i64 {
        match fs::metadata(file) {
            Ok(metadata) if metadata.is_file() => i64::try_from(metadata.len()).unwrap_or(i64::MAX),
            _ => 0,
        }
    }
}
