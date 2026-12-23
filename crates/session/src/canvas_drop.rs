//! What a file drop onto the canvas opens (Swift: `CanvasDrop.swift`). Pure, so the rules are tested without a window.

use std::path::PathBuf;

use stack_io::ImageFormatRegistry;

/// The extension of an edit project package (Swift: `EditProjectFile.fileExtension`).
pub const EDIT_PROJECT_EXTENSION: &str = "sidereaedit";
/// The extension of a session package (Swift: `CanvasSessionFile.fileExtension`).
pub const SESSION_EXTENSION: &str = "sidereasession";

/// One dropped thing and the way it opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DropItem {
    Image(PathBuf),
    EditProject(PathBuf),
    Session(PathBuf),
}

/// Whether the text is a URL with a scheme (`https://…`) and not a file path. A Windows drive (`C:\`) has a one-letter scheme and
/// stays a path.
fn is_url(text: &str) -> bool {
    let Some((scheme, _)) = text.split_once("://") else {
        return false;
    };
    scheme.len() >= 2
        && scheme
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

/// What a drop opens, in drop order: files whose extension one of `formats` reads, edit project packages and session packages.
/// Other folders, files and URLs that are not files are left out. A package is a folder with the extension of its type (any case);
/// a file with such a name is not one. (Swift also asks the file system for the exported type of a folder where the platform knows
/// it, which only exists inside a macOS app bundle; here the extension decides everywhere.)
pub fn drop_items(paths: &[String], formats: &ImageFormatRegistry) -> Vec<DropItem> {
    paths
        .iter()
        .filter(|text| !is_url(text))
        .filter_map(|text| {
            let path = PathBuf::from(text);
            if path.is_dir() {
                return match package_kind(&path) {
                    Some(PackageKind::EditProject) => Some(DropItem::EditProject(path)),
                    Some(PackageKind::Session) => Some(DropItem::Session(path)),
                    None => None,
                };
            }
            formats
                .reader_for(&path)
                .is_some()
                .then_some(DropItem::Image(path))
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PackageKind {
    EditProject,
    Session,
}

fn package_kind(path: &std::path::Path) -> Option<PackageKind> {
    match path.extension()?.to_string_lossy().to_lowercase().as_str() {
        EDIT_PROJECT_EXTENSION => Some(PackageKind::EditProject),
        SESSION_EXTENSION => Some(PackageKind::Session),
        _ => None,
    }
}
