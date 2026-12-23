//! Save Snapshot as a copy (SIDEREA-250, Swift: `Workspace.saveSnapshot` and `SnapshotSheet`): the current image, linear and Float32,
//! as `<name>_v01.fits` next to the file it was loaded from; the copy opens again at once when the person asks for that (SIDEREA-213).
//! The naming rules are `stack_io::snapshot_file`; this joins them with the folder and the writer.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use stack_io::{ImageFormatRegistry, snapshot_file};

use crate::l10n::tr;
use crate::workspace::{WorkspaceError, WorkspaceResult};

/// What the snapshot dialog starts with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotPlan {
    /// The folder the copy goes into without asking; `null` when the dialog has to ask (an image without a file, a result of the project).
    pub silent_directory: Option<String>,
    /// The folder the dialog offers.
    pub directory: String,
    /// The suggested name, without the extension.
    pub name: String,
    pub file_extension: String,
}

/// The names the dialog starts with. `source`: the file the image was loaded from; `title`: the name of an image without one;
/// `results_folder`: the `results` folder of the open project, which a snapshot never goes into silently; `fallback`: where the dialog
/// starts when nothing else says (the documents folder).
pub fn plan(
    source: Option<&Path>,
    title: Option<&str>,
    results_folder: Option<&Path>,
    fallback: &Path,
) -> SnapshotPlan {
    let silent = snapshot_file::silent_directory(source, results_folder);
    let directory = silent.clone().unwrap_or_else(|| fallback.to_path_buf());
    let file_extension = snapshot_file::file_extension(source);
    let existing = names_in(&directory);
    let existing: Vec<&str> = existing.iter().map(String::as_str).collect();
    let next = snapshot_file::next_name(
        &snapshot_file::base_name(source, title),
        &file_extension,
        &existing,
    );
    SnapshotPlan {
        silent_directory: silent.map(|folder| folder.to_string_lossy().into_owned()),
        directory: directory.to_string_lossy().into_owned(),
        name: Path::new(&next)
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or(next),
        file_extension,
    }
}

fn names_in(directory: &Path) -> Vec<String> {
    fs::read_dir(directory)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default()
}

/// The file a typed name leads to, or why it cannot be one.
pub fn target(directory: &Path, typed: &str, file_extension: &str) -> WorkspaceResult<PathBuf> {
    let name = snapshot_file::file_name(typed, file_extension).ok_or_else(|| {
        WorkspaceError(tr(
            "The name is empty or has a character a file name cannot hold (/ : \\ * ? \" < > |).",
        ))
    })?;
    Ok(directory.join(name))
}

/// Writes `image` to `path` in the format of its extension (FITS or XISF). The copy is replaced when it exists: the dialog warned.
pub fn write(
    image: &stack_core::ImageBuffer,
    path: &Path,
    formats: &ImageFormatRegistry,
) -> WorkspaceResult<()> {
    let writer = formats
        .writer_for(path)
        .ok_or_else(|| WorkspaceError(tr("This file format cannot be written.")))?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| WorkspaceError(error.to_string()))?;
    }
    writer.write(image, path)?;
    Ok(())
}
