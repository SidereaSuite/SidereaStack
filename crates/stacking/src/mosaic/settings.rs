//! Swift: `Mosaic/MosaicSettings.swift` (`MosaicSettings`, `MosaicInfo`) and `MosaicLimits` of `Mosaic/MosaicChecks.swift`.

use std::sync::Arc;

use super::TileId;
use super::composer::TilePlacement;
use super::reference_world::MosaicAnalysis;
use super::tile_layout::TileLayout;

/// What a mosaic run may take (SIDEREA-156). A result is held by the app three times (original, working copy, display image), so
/// the defaults are chosen for a 16 GB Mac; the user raises them in Settings for a bigger one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MosaicLimits {
    /// Pixels of one mosaic image.
    pub maximum_pixels: i64,
    /// Bytes of all filter mosaics of a run together (pixels x channels x 4).
    pub maximum_result_bytes: i64,
}

impl Default for MosaicLimits {
    fn default() -> MosaicLimits {
        MosaicLimits {
            maximum_pixels: 200_000_000,
            maximum_result_bytes: 2_400_000_000,
        }
    }
}

impl MosaicLimits {
    /// The limits for a mosaic result of at most `result_bytes`: the pixel limit is what an RGB image (3 channels x 4 bytes) of that
    /// size holds, so the default 2.4 GB gives the default 200 MP.
    pub fn with_result_bytes(result_bytes: i64) -> MosaicLimits {
        MosaicLimits {
            maximum_pixels: result_bytes / 12,
            maximum_result_bytes: result_bytes,
        }
    }
}

/// What makes a run a mosaic instead of one stack (`StackingSettings::mosaic`, SIDEREA-156).
#[derive(Debug, Clone)]
pub struct MosaicSettings {
    /// Which tile every light belongs to. The lights it leaves out (`TileLayout::unplaced`) are skipped by the run.
    pub layout: TileLayout,
    /// The tile whose raster the canvas takes. `None`: the tile that holds `StackingSettings::reference`, else the one with the most
    /// exposure (`Plan::reference_tile`).
    pub reference_tile: Option<TileId>,
    /// The most a mosaic may take; `MosaicChecks` stops a start above it, and the run checks once more.
    pub limits: MosaicLimits,
    /// The frame analysis behind the tiles' references (`MosaicAnalysis`). A run never solves a plate: without it no tile has a
    /// solution and the run stops at once with "has no plate solution".
    pub analysis: Option<Arc<dyn MosaicAnalysis>>,
}

impl MosaicSettings {
    pub fn new(layout: TileLayout) -> MosaicSettings {
        MosaicSettings {
            layout,
            reference_tile: None,
            limits: MosaicLimits::default(),
            analysis: None,
        }
    }
}

/// How a finished mosaic came together: the canvas and where each tile lies on it (`StackedResult::mosaic`).
#[derive(Debug, Clone, PartialEq)]
pub struct MosaicInfo {
    /// The tile whose raster the canvas is.
    pub reference_tile: TileId,
    pub placements: Vec<TilePlacement>,
    pub width: usize,
    pub height: usize,
}
