//! Swift: `SnapshotFile`. Where and in what format an intermediate state of an image is saved as a copy: next to the file the
//! image was loaded from, as `<name>_v01.fits`, `_v02`, ... in the format of the loaded file, so the copy can be opened again
//! and worked on.
//!
//! The copy keeps the linear Float32 data, so only formats that can hold them qualify: FITS stays FITS and XISF stays XISF; a
//! TIFF, PNG, JPEG or camera RAW, and an image without a file (a stack result), are saved as FITS.

use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

use crate::export::file_name::{FALLBACK_NAME, is_forbidden};

/// What stands between the name and the number: `M31_v02.fits`.
const MARKER: &str = "_v";

/// The file extension of a snapshot of an image loaded from `source` (`None`: it has no file): the source's own, lowercased,
/// for FITS and XISF, `fits` for everything else.
pub fn file_extension(source: Option<&Path>) -> String {
    let extension = source
        .and_then(Path::extension)
        .map(|extension| extension.to_string_lossy().to_lowercase());
    match extension {
        Some(extension) if ["fit", "fits", "fts", "xisf"].contains(&extension.as_str()) => {
            extension
        }
        _ => "fits".to_string(),
    }
}

/// The folder a snapshot goes into without asking: the folder of `source`, the file the image was loaded from. `None` when the
/// dialog has to ask where: the image has no file, or its file lies in `results_folder`, a project's `results` folder.
pub fn silent_directory(source: Option<&Path>, results_folder: Option<&Path>) -> Option<PathBuf> {
    let source = source?;
    if let Some(folder) = results_folder
        && is_inside(source, folder)
    {
        return None;
    }
    Some(source.parent().map(Path::to_path_buf).unwrap_or_default())
}

/// The components of a path with `..` resolved and the symbolic links of its existing part followed: the longest existing
/// prefix goes through the file system, what follows is only normalized.
fn components_of(path: &Path) -> Vec<OsString> {
    // `..` and `.` first, by name: the path need not exist.
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                normalized.pop();
            }
            Component::CurDir => {}
            other => normalized.push(other.as_os_str()),
        }
    }
    let mut existing = normalized.clone();
    let mut rest: Vec<OsString> = Vec::new();
    let mut result = loop {
        if let Ok(canonical) = std::fs::canonicalize(&existing) {
            break canonical;
        }
        match (existing.file_name().map(OsString::from), existing.parent()) {
            (Some(name), Some(parent)) => {
                rest.push(name);
                existing = parent.to_path_buf();
            }
            _ => break normalized.clone(),
        }
    };
    for name in rest.into_iter().rev() {
        result.push(name);
    }
    result
        .components()
        .map(|component| component.as_os_str().to_os_string())
        .collect()
}

/// Whether `file` lies below `folder`, compared by path with `..` resolved and symbolic links followed (in the folders: the
/// file itself need not exist).
fn is_inside(file: &Path, folder: &Path) -> bool {
    let mut file_path = components_of(file.parent().unwrap_or(Path::new("")));
    file_path.extend(file.file_name().map(OsString::from));
    let folder_path = components_of(folder);
    file_path.len() > folder_path.len() && file_path.starts_with(&folder_path)
}

/// The name of the image without a snapshot number: the file name without extension and without a trailing `_v<number>` (so
/// a snapshot of a snapshot is `M31_v03`, not `M31_v02_v01`; the marker counts in either case), or `title` for an image
/// without a file (made safe, without leading dots; "Untitled" when nothing usable is left).
pub fn base_name(source: Option<&Path>, title: Option<&str>) -> String {
    let raw = match source {
        Some(source) => source
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default(),
        None => usable(title),
    };
    // `_v` and at least one ASCII digit at the end, with something in front of the marker.
    let digits = raw.bytes().rev().take_while(u8::is_ascii_digit).count();
    if digits > 0 {
        let marker_end = raw.len() - digits;
        if marker_end >= 2
            && raw[..marker_end].to_ascii_lowercase().ends_with(MARKER)
            && marker_end > 2
        {
            return raw[..marker_end - 2].to_string();
        }
    }
    raw
}

/// The next snapshot's file name: `<base>_v<NN>.<extension>` with the number one above the highest of `existing_names` (the
/// file names in the target folder), at least 1, written with two digits.
pub fn next_name(base: &str, file_extension: &str, existing_names: &[&str]) -> String {
    let prefix = format!("{base}{MARKER}").to_lowercase();
    let mut highest: u64 = 0;
    for name in existing_names {
        let stem = Path::new(name)
            .file_stem()
            .map(|stem| stem.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let Some(digits) = stem.strip_prefix(&prefix) else {
            continue;
        };
        // Only plain digits are a number: a sign is not one.
        if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            continue;
        }
        if let Ok(number) = digits.parse::<u64>() {
            highest = highest.max(number);
        }
    }
    let number = highest + 1;
    format!("{base}{MARKER}{number:02}.{file_extension}")
}

/// The file name for what the person typed in the snapshot dialog: the name without spaces at the ends and without the
/// extension when they typed it too, plus `.file_extension`. `None` for an empty name, one that starts with a dot or one with a
/// character a file name cannot hold on macOS or Windows (`/ : \ * ? " < > |`, control characters).
pub fn file_name(typed: &str, file_extension: &str) -> Option<String> {
    let mut name = typed.trim().to_string();
    let suffix = format!(".{}", file_extension.to_lowercase());
    if name.to_lowercase().ends_with(&suffix) {
        let kept = name.chars().count() - suffix.chars().count();
        name = name
            .chars()
            .take(kept)
            .collect::<String>()
            .trim_matches([' ', '\t'])
            .to_string();
    }
    if name.is_empty() || name.starts_with('.') || name.chars().any(is_forbidden) {
        return None;
    }
    Some(name + &suffix)
}

/// `title` made safe for a file name: no character a file name cannot hold, no blanks or dots at the start (a leading dot
/// hides the file) and no blanks at the end; "Untitled" for a missing title or one that is empty after that.
fn usable(title: Option<&str>) -> String {
    let name: String = title
        .unwrap_or("")
        .chars()
        .map(|character| {
            if is_forbidden(character) {
                '-'
            } else {
                character
            }
        })
        .collect();
    let name = name
        .trim()
        .trim_start_matches(|character: char| character == '.' || character.is_whitespace());
    if name.is_empty() {
        FALLBACK_NAME.to_string()
    } else {
        name.to_string()
    }
}
