//! "Show in Finder" / "Show in Explorer" / "Show in Files" and the header of a frame (SIDEREA-257). Revealing starts the platform's own file
//! manager as a child process, so no plugin and no permission is involved; what to start is a pure function the tests read.

use std::path::{Path, PathBuf};
use std::process::Command;

use stack_io::FileHeader;

use crate::workspace::{HeaderCardDto, HeaderDto, WorkspaceError, WorkspaceResult};

/// The platforms the window runs on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Mac,
    Windows,
    Linux,
}

impl Platform {
    pub const CURRENT: Platform = if cfg!(target_os = "macos") {
        Platform::Mac
    } else if cfg!(target_os = "windows") {
        Platform::Windows
    } else {
        Platform::Linux
    };
}

/// The program and arguments that show `files` (which all exist) in the platform's file manager: the Mac selects every file in one
/// Finder window; Explorer can only select one file, so it gets the first; on Linux there is no standard way to select a file, so the
/// folder of the first one opens.
pub fn reveal_command(
    platform: Platform,
    files: &[PathBuf],
) -> Option<(&'static str, Vec<std::ffi::OsString>)> {
    let first = files.first()?;
    match platform {
        Platform::Mac => {
            let mut arguments = vec!["-R".into()];
            arguments.extend(files.iter().map(|file| file.as_os_str().to_owned()));
            Some(("open", arguments))
        }
        Platform::Windows => {
            let mut argument = std::ffi::OsString::from("/select,");
            argument.push(first);
            Some(("explorer", vec![argument]))
        }
        Platform::Linux => Some((
            "xdg-open",
            vec![first.parent().unwrap_or(first).as_os_str().to_owned()],
        )),
    }
}

/// Shows the files of `paths` that exist; an error when none does or the file manager does not start.
pub fn reveal(paths: &[PathBuf]) -> WorkspaceResult<()> {
    let mut files: Vec<PathBuf> = paths.iter().filter(|path| path.exists()).cloned().collect();
    files.sort();
    let (program, arguments) = reveal_command(Platform::CURRENT, &files)
        .ok_or_else(|| WorkspaceError(crate::l10n::tr("None of the files is there.")))?;
    Command::new(program)
        .args(arguments)
        .spawn()
        .map(drop)
        .map_err(|error| WorkspaceError(error.to_string()))
}

/// The program and arguments that open a folder in the platform's file manager (Show Logs in Finder, Explorer or Files).
pub fn open_folder_command(
    platform: Platform,
    folder: &Path,
) -> (&'static str, Vec<std::ffi::OsString>) {
    let program = match platform {
        Platform::Mac => "open",
        Platform::Windows => "explorer",
        Platform::Linux => "xdg-open",
    };
    (program, vec![folder.as_os_str().to_owned()])
}

/// Opens the project's `logs` folder in the file manager, making it first when an older project has none yet.
pub fn show_logs(logs: &Path) -> WorkspaceResult<()> {
    std::fs::create_dir_all(logs).map_err(|error| WorkspaceError(error.to_string()))?;
    let (program, arguments) = open_folder_command(Platform::CURRENT, logs);
    Command::new(program)
        .args(arguments)
        .spawn()
        .map(drop)
        .map_err(|error| WorkspaceError(error.to_string()))
}

/// Whether a frame has a header to show: only FITS and XISF files do.
pub fn has_header(path: &Path) -> bool {
    path.extension()
        .map(|extension| extension.to_string_lossy().to_lowercase())
        .is_some_and(|extension| matches!(extension.as_str(), "fits" | "fit" | "fts" | "xisf"))
}

/// Every card of the header of the frame at `path`, in file order.
pub fn header_of(path: &Path) -> WorkspaceResult<HeaderDto> {
    let header = FileHeader::read(path)?;
    Ok(HeaderDto {
        name: path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
        format: header.format.to_owned(),
        cards: header
            .cards
            .into_iter()
            .map(|card| HeaderCardDto {
                keyword: card.keyword,
                value: card.value,
                comment: card.comment,
            })
            .collect(),
    })
}
