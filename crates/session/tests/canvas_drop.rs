//! Ported from `CanvasDropTests` (SwiftPM, SidereaSessionTests). The three Swift tests about the exported macOS type of a package
//! (`packageKind(contentType:…)`) have no counterpart: the extension decides on every platform here.

use std::fs;
use std::path::{Path, PathBuf};

use stack_io::ImageFormatRegistry;
use stack_session::{DropItem, drop_items};
use uuid::Uuid;

struct TempFolder(PathBuf);

impl TempFolder {
    fn new() -> TempFolder {
        let path = std::env::temp_dir().join(format!("CanvasDropTests-{}", Uuid::new_v4()));
        fs::create_dir_all(&path).unwrap();
        TempFolder(path)
    }

    fn touch(&self, name: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, b"").unwrap();
        path
    }

    fn folder(&self, name: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::create_dir(&path).unwrap();
        path
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn items(paths: &[&Path]) -> Vec<DropItem> {
    let texts: Vec<String> = paths.iter().map(|path| text(path)).collect();
    drop_items(&texts, &ImageFormatRegistry::portable())
}

#[test]
fn keeps_readable_images_in_drop_order() {
    let folder = TempFolder::new();
    let fits = folder.touch("m31.FITS");
    let xisf = folder.touch("m42.xisf");

    assert_eq!(
        items(&[&xisf, &fits]),
        vec![DropItem::Image(xisf), DropItem::Image(fits)]
    );
}

#[test]
fn skips_unknown_extensions_and_folders() {
    let folder = TempFolder::new();
    let fits = folder.touch("m31.fits");
    let notes = folder.touch("notes.txt");
    let subfolder = folder.folder("lights.fits");

    assert_eq!(
        items(&[&notes, &subfolder, &fits]),
        vec![DropItem::Image(fits)]
    );
}

#[test]
fn skips_urls_that_are_not_files() {
    let formats = ImageFormatRegistry::portable();
    assert!(drop_items(&["https://example.com/m31.fits".to_owned()], &formats).is_empty());
}

#[test]
fn sorts_packages_by_their_extension() {
    let folder = TempFolder::new();
    let edit = folder.folder("m31.sidereaedit");
    let session = folder.folder("night.sidereasession");
    let fits = folder.touch("m31.fits");

    assert_eq!(
        items(&[&session, &fits, &edit]),
        vec![
            DropItem::Session(session),
            DropItem::Image(fits),
            DropItem::EditProject(edit)
        ]
    );
}

#[test]
fn ignores_package_names_that_are_files() {
    let folder = TempFolder::new();
    let edit = folder.touch("m31.sidereaedit");
    let session = folder.touch("night.sidereasession");

    assert!(items(&[&edit, &session]).is_empty());
}

#[test]
fn recognises_package_extensions_in_any_case() {
    let folder = TempFolder::new();
    let edit = folder.folder("M31.SIDEREAEDIT");
    let session = folder.folder("Night.SIDEREASESSION");

    assert_eq!(
        items(&[&edit, &session]),
        vec![DropItem::EditProject(edit), DropItem::Session(session)]
    );
}

#[test]
fn ignores_folders_with_an_unknown_extension_next_to_a_package() {
    let folder = TempFolder::new();
    let notes = folder.folder("notes.txt");
    let edit = folder.folder("m31.sidereaedit");

    assert_eq!(items(&[&notes, &edit]), vec![DropItem::EditProject(edit)]);
}

#[test]
fn a_windows_drive_is_a_path_and_not_a_url() {
    let formats = ImageFormatRegistry::portable();
    // The file does not exist, but the check for a URL must not swallow the path: the reader decides by the extension.
    let dropped = drop_items(&[r"C:\data\m31.fits".to_owned()], &formats);
    assert_eq!(
        dropped,
        vec![DropItem::Image(PathBuf::from(r"C:\data\m31.fits"))]
    );
}
