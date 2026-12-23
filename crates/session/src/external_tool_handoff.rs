//! Swift: `ExternalToolHandoff.swift` (SIDEREA-137). Hands the image to a program that edits files (GraXpert) and takes its result back:
//! the image goes into an exchange folder as a linear FITS file, and a new image file that shows up there afterwards is the result.
//! Pure file handling; starting the program is the front end's job (`tauri/src-tauri/src/graxpert.rs`).
//!
//! Not ported: `applyExternal`, a history step without a module. The app opens the result as a new image window and leaves the image
//! that was sent as it is, so no history step is made; a project that holds such a step stops its replay with
//! [`crate::ReplayFailure::ExternalStep`].

use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use stack_core::ImageBuffer;
use stack_io::{FitsWriter, ImageFormatRegistry, ImageWriter};

use crate::cancel::CancelToken;
use crate::l10n::trf;

/// Why a result from an outside program cannot replace the image it was made from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandoffError {
    Unreadable { file: String, reason: String },
    SizeMismatch { expected: String, found: String },
    ChannelMismatch { expected: usize, found: usize },
}

impl fmt::Display for HandoffError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HandoffError::Unreadable { file, reason } => f.write_str(&trf(
                "The result “%@” could not be read: %@",
                &[file, reason],
            )),
            HandoffError::SizeMismatch { expected, found } => f.write_str(&trf(
                "The result is %@ pixels, but the image sent was %@. It was not taken over, because the size must not change. Save the result in the original size and try again.",
                &[found, expected],
            )),
            HandoffError::ChannelMismatch { expected, found } => f.write_str(&trf(
                "The result has %lld color channels, but the image sent had %lld. It was not taken over.",
                &[found, expected],
            )),
        }
    }
}

impl std::error::Error for HandoffError {}

pub struct ExternalToolHandoff {
    /// The name of the program as the interface shows it.
    pub tool_name: String,
    /// What the program appends to the name of the file it was given when it saves its result (`_GraXpert`). Used to prefer the right
    /// file when several new ones appear; a result without it is still found.
    pub result_suffix: String,
    pub directory: PathBuf,
}

impl ExternalToolHandoff {
    /// Extensions a result may have.
    pub const RESULT_EXTENSIONS: [&'static str; 6] = ["fits", "fit", "fts", "xisf", "tif", "tiff"];

    pub fn graxpert(directory: impl Into<PathBuf>) -> ExternalToolHandoff {
        ExternalToolHandoff {
            tool_name: "GraXpert".to_owned(),
            result_suffix: "_GraXpert".to_owned(),
            directory: directory.into(),
        }
    }

    /// Writes `image` as 32-bit float FITS named `<name>.fits` into the exchange folder, replacing an older file of that name. Returns
    /// the file; its modification time marks the start of the exchange.
    pub fn send(&self, image: &ImageBuffer, name: &str) -> io::Result<PathBuf> {
        fs::create_dir_all(&self.directory)?;
        let path = self
            .directory
            .join(format!("{}.fits", safe_file_name(name)));
        FitsWriter
            .write(image, &path)
            .map_err(|error| io::Error::other(error.to_string()))?;
        Ok(path)
    }

    /// The image files in the exchange folder that came after `sent` was written and are not `sent` itself, those named like a result
    /// (`<name><suffix>.<ext>`) first, then the rest, each group newest first.
    pub fn result_candidates(&self, sent: &Path) -> Vec<PathBuf> {
        let Ok(sent_date) = fs::metadata(sent).and_then(|meta| meta.modified()) else {
            return Vec::new();
        };
        let Ok(entries) = fs::read_dir(&self.directory) else {
            return Vec::new();
        };
        let stem = sent
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default();
        let prefix = format!("{stem}{}", self.result_suffix);
        let mut found: Vec<(PathBuf, SystemTime, bool)> = entries
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                let extension = path.extension()?.to_string_lossy().to_lowercase();
                if path == sent || !Self::RESULT_EXTENSIONS.contains(&extension.as_str()) {
                    return None;
                }
                let meta = entry.metadata().ok()?;
                let date = meta.modified().ok()?;
                if !meta.is_file() || date <= sent_date {
                    return None;
                }
                let named = path
                    .file_stem()?
                    .to_string_lossy()
                    .starts_with(prefix.as_str());
                Some((path, date, named))
            })
            .collect();
        found.sort_by(|a, b| (b.2, b.1, &b.0).cmp(&(a.2, a.1, &a.0)));
        found.into_iter().map(|(path, _, _)| path).collect()
    }

    /// Reads `result` and returns the image to continue with: the pixels of the result, the metadata (header, WCS) of `original`.
    /// Fails when the result cannot be read or its size or channel count differs, because the geometry must not change and a
    /// different size would make the metadata wrong.
    pub fn adopt(
        &self,
        result: &Path,
        original: &ImageBuffer,
        formats: &ImageFormatRegistry,
    ) -> Result<ImageBuffer, HandoffError> {
        let file = result
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let unreadable = |reason: String| HandoffError::Unreadable {
            file: file.clone(),
            reason,
        };
        let reader = formats.reader_for(result).ok_or_else(|| {
            unreadable(
                stack_io::ImageFileError::unsupported(
                    result
                        .extension()
                        .map(|extension| extension.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                )
                .to_string(),
            )
        })?;
        let mut loaded = reader
            .read(result)
            .map_err(|error| unreadable(error.to_string()))?;
        if loaded.width() != original.width() || loaded.height() != original.height() {
            return Err(HandoffError::SizeMismatch {
                expected: format!("{} × {}", original.width(), original.height()),
                found: format!("{} × {}", loaded.width(), loaded.height()),
            });
        }
        if loaded.channel_count() != original.channel_count() {
            return Err(HandoffError::ChannelMismatch {
                expected: original.channel_count(),
                found: loaded.channel_count(),
            });
        }
        loaded.metadata = original.metadata.clone();
        Ok(loaded)
    }

    /// Waits for a finished result after `sent`: checks the exchange folder every `interval` and returns the first file that is
    /// complete ([`FileSettleDetector`]). Returns `None` when `cancel` is cancelled. Blocks, so the caller runs it on a thread of its own.
    pub fn wait_for_result(
        &self,
        sent: &Path,
        interval: Duration,
        cancel: &CancelToken,
    ) -> Option<PathBuf> {
        let mut detector = FileSettleDetector::default();
        loop {
            if cancel.is_cancelled() {
                return None;
            }
            for candidate in self.result_candidates(sent) {
                if detector.is_settled(&candidate) {
                    return Some(candidate);
                }
            }
            if cancel.wait_cancelled_for(interval) {
                return None;
            }
        }
    }
}

/// A file name without the characters file systems refuse.
fn safe_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|character| {
            if "/\\:*?\"<>|".contains(character) {
                '_'
            } else {
                character
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches([' ', '\t']);
    if trimmed.is_empty() {
        "image".to_owned()
    } else {
        trimmed.to_owned()
    }
}

/// Decides when a file the other program is writing is complete: its size must be the same at two checks in a row. The program writes
/// in pieces, and a file read in the middle is cut off.
#[derive(Debug, Default)]
pub struct FileSettleDetector {
    sizes: HashMap<PathBuf, u64>,
}

impl FileSettleDetector {
    /// Records the current size of `path` and returns true when it equals the size at the previous call and is not zero.
    pub fn is_settled(&mut self, path: &Path) -> bool {
        let size = match fs::metadata(path) {
            Ok(meta) if meta.len() > 0 => meta.len(),
            _ => {
                self.sizes.remove(path);
                return false;
            }
        };
        self.sizes.insert(path.to_path_buf(), size) == Some(size)
    }
}
