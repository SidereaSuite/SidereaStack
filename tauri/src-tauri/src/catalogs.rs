//! Where the sky catalogs are (SIDEREA-259): the star catalog the plate solver reads, and the deep-sky objects and named stars of the object overlay.
//! One folder holds all of them. A built app carries it as a Tauri resource (`bundle.resources` in `tauri.conf.json` copies the files of
//! `crates/astrometry/catalogs` into `catalogs/` of the resource folder); a development run, the tests and a build
//! that runs from the checkout read the repository's own folder, so nothing is copied twice.
//!
//! `catalog_directory` is the one function that finds it: the Analyze step (plate solving, objects of the reference frame, the field of a frame
//! report) and the stack run (`Configuration::catalog_directory`) both call it.

use std::path::{Path, PathBuf};

use stack_astrometry::{repository_resource_dir, resource_name};

/// The folder of the resources inside the resource folder of a built app (the target of `bundle.resources`).
pub const BUNDLED_FOLDER: &str = "catalogs";

/// A folder is the catalog folder when it holds the star catalog.
fn holds_catalogs(folder: &Path) -> bool {
    folder.join(resource_name::STARS).is_file()
}

/// The root of the repository this crate was built from (`tauri/src-tauri` is two levels below it).
pub(crate) fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

/// The catalog folder: the bundled one first (`resource_dir/catalogs`), else the repository's. `None` when neither holds the catalogs, so a
/// caller can say so instead of failing somewhere deep inside.
pub fn find_catalog_directory(resource_dir: Option<&Path>, repository: &Path) -> Option<PathBuf> {
    resource_dir
        .map(|folder| folder.join(BUNDLED_FOLDER))
        .into_iter()
        .chain(std::iter::once(repository_resource_dir(repository)))
        .find(|folder| holds_catalogs(folder))
}

/// The catalog folder of this app: see the module's text.
pub fn catalog_directory(app: &tauri::AppHandle) -> Option<PathBuf> {
    use tauri::Manager;
    let resources = app.path().resource_dir().ok();
    find_catalog_directory(resources.as_deref(), &repository_root())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder_with_catalogs(root: &Path, relative: &str) -> PathBuf {
        let folder = root.join(relative);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(resource_name::STARS), b"x").unwrap();
        folder
    }

    fn temp(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("siderea-catalogs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn the_bundled_folder_wins_over_the_repository() {
        let root = temp("bundled");
        let bundled = folder_with_catalogs(&root, "resources/catalogs");
        folder_with_catalogs(&root, "checkout/crates/astrometry/catalogs");
        let found = find_catalog_directory(Some(&root.join("resources")), &root.join("checkout"));
        assert_eq!(found, Some(bundled));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_development_run_reads_the_repository() {
        let root = temp("repository");
        let repository = folder_with_catalogs(&root, "checkout/crates/astrometry/catalogs");
        // The resource folder exists but holds no catalogs (a dev run next to an old bundle).
        std::fs::create_dir_all(root.join("resources/catalogs")).unwrap();
        let found = find_catalog_directory(Some(&root.join("resources")), &root.join("checkout"));
        assert_eq!(found, Some(repository));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn no_catalogs_anywhere_is_none() {
        let root = temp("none");
        assert_eq!(find_catalog_directory(Some(&root), &root), None);
        assert_eq!(find_catalog_directory(None, &root), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn this_checkout_has_the_catalogs() {
        // The tests of the Analyze step read them from here.
        assert!(find_catalog_directory(None, &repository_root()).is_some());
    }
}
