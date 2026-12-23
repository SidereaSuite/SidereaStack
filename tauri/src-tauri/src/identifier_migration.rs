//! Takes over the folders of the former identifier once (SIDEREA-260): the Tauri app was `de.kuhlmay.siderea.stack.next` while it ran next
//! to the Swift app and is `de.kuhlmay.siderea.stack` now. The platform keeps the settings, the recent projects, the master library and
//! the stack queue in folders named after the identifier, so the new name would start with nothing. The old folder is copied, never moved
//! or changed: it stays as a backup.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager};

/// The identifier the app had before it replaced the Swift app.
pub const OLD_IDENTIFIER: &str = "de.kuhlmay.siderea.stack.next";

/// The folder the old identifier used next to `new`, or `None` when `new` is not a folder named `identifier`.
pub fn old_folder_of(new: &Path, identifier: &str) -> Option<PathBuf> {
    (new.file_name()? == identifier).then(|| new.with_file_name(OLD_IDENTIFIER))
}

/// Copies `old` to `new` when `old` is a folder and `new` does not exist yet; `Ok(true)` when it did. Symbolic links are skipped.
/// The copy is made beside `new` and renamed into place, so an interrupted copy never leaves a half-filled `new` that the next start
/// would take for the finished one.
pub fn copy_if_new(old: &Path, new: &Path) -> io::Result<bool> {
    if !old.is_dir() || new.exists() {
        return Ok(false);
    }
    let Some(name) = new.file_name() else {
        return Ok(false);
    };
    let mut partial_name = name.to_owned();
    partial_name.push(".migrating");
    let partial = new.with_file_name(partial_name);
    if partial.exists() {
        fs::remove_dir_all(&partial)?;
    }
    let copied = copy_folder(old, &partial).and_then(|()| fs::rename(&partial, new));
    if copied.is_err() {
        let _ = fs::remove_dir_all(&partial);
    }
    copied.map(|()| true)
}

fn copy_folder(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// Takes over the old folder of each of the app's identifier folders (config, data, local data; the same folder on a Mac) before
/// anything reads them. A folder that cannot be copied is reported on stderr and the app starts with the new, empty one.
pub fn take_over_app_folders(app: &AppHandle) {
    let paths = app.path();
    let identifier = &app.config().identifier;
    let mut folders: Vec<PathBuf> = [
        paths.app_config_dir(),
        paths.app_data_dir(),
        paths.app_local_data_dir(),
    ]
    .into_iter()
    .filter_map(Result::ok)
    .collect();
    folders.sort();
    folders.dedup();
    for new in folders {
        let Some(old) = old_folder_of(&new, identifier) else {
            continue;
        };
        if let Err(error) = copy_if_new(&old, &new) {
            eprintln!(
                "Could not take over {} into {}: {error}",
                old.display(),
                new.display()
            );
        }
    }
}
