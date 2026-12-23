//! Star catalogs and plate solving of Siderea Stack (Swift: SidereaAstrometry). Depends on stack-core only.

pub mod catalogs;
pub mod constellations;
pub mod coordinate;
pub mod crc32;
pub mod credits;
pub mod deep_sky;
pub mod error;
pub mod importers;
pub mod json_catalog;
mod json_util;
pub mod label_placer;
pub mod layout;
pub mod named_stars;
pub mod overlay;
pub mod precession;
pub mod solver;
pub mod star_catalog;
pub mod star_colors;
pub mod vec3;

pub use catalogs::{AstrometryCatalogs, repository_resource_dir, resource_name};
pub use constellations::{Constellation, ConstellationCatalog};
pub use coordinate::CatalogCoordinate;
pub use credits::{CREDITS_DE, CREDITS_EN, credits};
pub use deep_sky::{DeepSkyCatalog, DeepSkyObject, DeepSkyType};
pub use error::CatalogError;
pub use json_catalog::CatalogSourceInfo;
pub use label_placer::{LabelMetrics, LabelPosition, LabelRequest, OverlayRect, PlacedLabel};
pub use named_stars::{NamedStar, NamedStarCatalog};
pub use overlay::{
    OverlayObject, OverlayStar, Shape, SkyOverlay, SkyOverlayOptions, ViewTransform,
};
pub use solver::{
    DetectedStar, PlateSolution, PlateSolveFailure, PlateSolver, SolveControl, SolveHints,
    SolveOptions,
};
pub use star_catalog::{CatalogStar, StarCatalog, StarCatalogInfo, encode_star_catalog};
pub use star_colors::{
    StarColor, StarColorCatalog, StarColorCatalogInfo, TYCHO_VALID_COLOR_RANGE,
    encode_star_color_catalog, tycho_temperature_kelvin,
};
