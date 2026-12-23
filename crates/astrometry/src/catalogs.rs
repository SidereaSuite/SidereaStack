//! Swift: `AstrometryCatalogs`. The catalogs of the app as one value.
//!
//! The Swift package ships the catalog files as package resources. The Rust crate does not copy the 16 MB of data into
//! itself: the caller says where the files are ([`AstrometryCatalogs::load_dir`]) or hands over their bytes. The Tauri app
//! bundles the folder as an app resource and passes its path; a build that wants the data inside the binary can
//! `include_bytes!` the files and call the `from_bytes` constructors. The files are read unchanged: nothing needs to be
//! regenerated.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::deep_sky::DeepSkyCatalog;
use crate::error::CatalogError;
use crate::named_stars::NamedStarCatalog;
use crate::star_catalog::StarCatalog;
use crate::star_colors::StarColorCatalog;

/// File names inside the resource folder.
pub mod resource_name {
    pub const STARS: &str = "stars.sdrstars";
    pub const DEEP_SKY: &str = "deepsky.json";
    pub const NAMED_STARS: &str = "namedstars.json";
    pub const STAR_COLORS: &str = "tycho2-colors.sdrcolors";
    pub const CONSTELLATION_BOUNDARIES: &str = "constellation-boundaries.dat";
    pub const CONSTELLATION_NAMES: &str = "constellation-names.json";
}

pub(crate) fn read_file(path: &Path) -> Result<Vec<u8>, CatalogError> {
    std::fs::read(path).map_err(|error| CatalogError::Io {
        path: path.display().to_string(),
        message: error.to_string(),
    })
}

/// The three catalogs the overlay and the solver use.
pub struct AstrometryCatalogs {
    /// Shared, so a [`crate::solver::PlateSolver`] can hold the star catalog next to the caller.
    pub stars: Arc<StarCatalog>,
    pub deep_sky: DeepSkyCatalog,
    pub named_stars: NamedStarCatalog,
}

impl AstrometryCatalogs {
    /// Reads the three catalog files from `directory` (the folder that holds `stars.sdrstars`, `deepsky.json` and
    /// `namedstars.json`; in the repository `crates/astrometry/catalogs`).
    pub fn load_dir(directory: impl AsRef<Path>) -> Result<AstrometryCatalogs, CatalogError> {
        let directory = directory.as_ref();
        Ok(AstrometryCatalogs {
            stars: Arc::new(StarCatalog::from_bytes(&read_file(
                &directory.join(resource_name::STARS),
            )?)?),
            deep_sky: DeepSkyCatalog::from_bytes(&read_file(
                &directory.join(resource_name::DEEP_SKY),
            )?)?,
            named_stars: NamedStarCatalog::from_bytes(&read_file(
                &directory.join(resource_name::NAMED_STARS),
            )?)?,
        })
    }

    /// The star color catalog of the same folder, loaded apart so the star catalog does not pay for it (Swift:
    /// `bundledStarColors`).
    pub fn load_star_colors(directory: impl AsRef<Path>) -> Result<StarColorCatalog, CatalogError> {
        StarColorCatalog::from_bytes(&read_file(
            &directory.as_ref().join(resource_name::STAR_COLORS),
        )?)
    }
}

/// The folder of the bundled catalog files inside the repository, for tools and tests that run from a checkout.
pub fn repository_resource_dir(workspace_root: impl AsRef<Path>) -> PathBuf {
    workspace_root.as_ref().join("crates/astrometry/catalogs")
}
