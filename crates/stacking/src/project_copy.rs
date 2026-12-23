//! Save Project As… (SIDEREA-273). The Swift app writes only the manifest into the new folder; the Rust app copies the project: the
//! manifest under the name of the new folder, the `masters`, `results`, `logs` and `export` folders and the windows the project
//! had (`workspace.sidereasession`, whose result paths are relative to the project folder and so find the copy's own results).
//! The `cache` stays behind: it holds intermediate results that a stack rebuilds, and it is by far the biggest part. The frames
//! are referenced by the manifest and not copied.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::frame_project::FrameProject;
use crate::frame_project_file::{FileBookmarking, FrameProjectFileError};
use crate::l10n::tr;
use crate::project_folder::ProjectFolder;
use crate::time::Zone;

impl ProjectFolder {
    /// The files and folders a copy of the project takes along besides the manifest, which is written anew.
    const COPIED: [&'static str; 5] = [
        ProjectFolder::MASTERS_NAME,
        ProjectFolder::RESULTS_NAME,
        ProjectFolder::LOGS_NAME,
        ProjectFolder::EXPORT_NAME,
        ProjectFolder::WORKSPACE_NAME,
    ];

    /// Copies this project into `destination` and names the copy `name` (the name of its folder, as a document takes its name from
    /// its file). The destination must be a folder that does not exist yet or is empty, and not this folder or one inside it. Nothing
    /// is changed in this project; a copy that fails leaves nothing behind in the destination.
    pub fn copy_project(
        &self,
        destination: &ProjectFolder,
        name: &str,
        bookmarks: &dyn FileBookmarking,
        time_zone: &Zone,
    ) -> Result<(), FrameProjectFileError> {
        // Read first: a damaged manifest fails before any file is copied.
        let mut project = FrameProject::open(self, bookmarks, time_zone)?;
        project.name = name.to_owned();
        check_destination(&self.url, &destination.url)?;
        let created = !destination.url.exists();
        copy_all(self, destination, &project, bookmarks).inspect_err(|_| {
            // Only what this copy made goes: a folder the person chose and that was empty stays, empty.
            if created {
                let _ = fs::remove_dir_all(&destination.url);
            } else if let Ok(entries) = fs::read_dir(&destination.url) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    let _ = if path.is_dir() {
                        fs::remove_dir_all(&path)
                    } else {
                        fs::remove_file(&path)
                    };
                }
            }
        })
    }
}

/// The manifest goes last, so a copy that stops half way is never a project.
fn copy_all(
    source: &ProjectFolder,
    destination: &ProjectFolder,
    project: &FrameProject,
    bookmarks: &dyn FileBookmarking,
) -> Result<(), FrameProjectFileError> {
    fs::create_dir_all(&destination.url)?;
    for name in ProjectFolder::COPIED {
        let from = source.url.join(name);
        if from.is_dir() {
            copy_folder(&from, &destination.url.join(name))?;
        }
    }
    project.write(destination, bookmarks)
}

/// Refuses a destination that holds something, or that is this folder or lies inside it (the copy would copy itself).
fn check_destination(source: &Path, destination: &Path) -> Result<(), FrameProjectFileError> {
    if resolved(destination).starts_with(resolved(source)) {
        return Err(FrameProjectFileError::Io(tr(
            "A project cannot be copied into itself. Choose a folder outside the project.",
        )));
    }
    match fs::read_dir(destination) {
        Ok(mut entries) => {
            if entries.next().is_some() {
                return Err(FrameProjectFileError::Io(tr(
                    "The folder is not empty. Choose a new folder for the copy of the project.",
                )));
            }
            Ok(())
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}

/// The path with symbolic links resolved as far as it exists, so `…/M31/../M31/copy` and a link to the project are seen as inside it.
fn resolved(path: &Path) -> PathBuf {
    let mut missing = Vec::new();
    let mut existing = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    while !existing.exists() {
        let Some(name) = existing.file_name().map(|name| name.to_owned()) else {
            break;
        };
        missing.push(name);
        if !existing.pop() {
            break;
        }
    }
    let mut resolved = fs::canonicalize(&existing).unwrap_or(existing);
    resolved.extend(missing.iter().rev());
    resolved
}

/// Copies a folder with everything in it. Symbolic links are left out: they point somewhere the project does not own.
fn copy_folder(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}
