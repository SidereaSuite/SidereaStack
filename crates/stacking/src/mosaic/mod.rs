//! Mosaic mode (Swift: `SidereaStacking/Mosaic/`, SIDEREA-156; the Rust port is SIDEREA-255). Read `.claude/architecture/mosaic.md`.
//!
//! Frames are assigned to tiles ([`tile_layout`]), each tile is stacked on its own through the usual chain and the cached
//! [`TileStackStep`](crate::tile_stack_step::TileStackStep), and [`composer`] puts the tile stacks of a filter on a common canvas
//! ([`grid`]), places ([`placement`]), levels ([`background`]) and blends ([`blend`]) them. [`run`] is the mosaic half of the
//! stacking pipeline, [`checks`] what is known before the start.
//!
//! # Known limits (kept as in Swift, see `mosaic.md`)
//!
//! - Overlap under about 64 px gets no level match: a box needs 80 % data in both tiles, so a narrower strip has no shared box and
//!   gets its brightness scale from stars only (offset and plane stay 0). A thin overlap is only warned about (under 5 %); the
//!   seam is feathered, not levelled.
//! - Plate solving needs about 0.7 degrees of field (the catalog gives about 30 stars at 1 x 0.7 degrees and fails at 0.5):
//!   a tile without a solution cannot start, and placing unsolved tiles by seam stars alone is not built.
//! - One sensor size: the plan keeps only lights of the first light's size, so tiles from another camera are skipped; one channel
//!   count per filter.
//! - No higher-order gradients: a plane per tile and channel, estimated from the overlaps and extrapolated inwards; strong
//!   light-pollution gradients can be matched wrongly (run a background extraction afterwards).
//! - The SIP of the reference tile is dropped: the canvas is plain TAN and the reference tile is copied onto it, so its distortion
//!   stays as residual at the seams (stars refine up to 4 px).
//! - The empty canvas is 0, not NaN, and there is no rejection map. A rotated layout enlarges the canvas (the area check shows
//!   it beforehand).
//! - The limits are 200 MP / 2.4 GB by default (`MosaicLimits`).

pub mod background;
pub mod blend;
pub mod checks;
pub mod composer;
pub mod frame_positions;
pub mod grid;
pub mod overview;
pub mod placement;
pub mod plan;
pub mod project_tiles;
pub mod reference_world;
pub mod run;
pub mod settings;
pub mod tile_exposure;
pub mod tile_layout;

/// The id of a mosaic tile ("tile-3", Swift: `TileID`). It is never reused while the tile is stored. Not the crate's
/// `session_manager::TileId`, which names a tile of the session manager's window.
pub type TileId = String;
