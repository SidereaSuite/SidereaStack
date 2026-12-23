//! Swift: `Mosaic/MosaicGrid.swift`. The surface of a mosaic: the TAN raster of the reference tile, extended to every side as far as
//! the other tiles reach. The raster is the reference tile's own (same scale, same rotation, SIP dropped) and its origin is a whole
//! number of pixels, so the reference tile is copied onto the canvas without resampling; every other tile is resampled into it.

use std::collections::BTreeMap;
use std::fmt;

use stack_core::wcs::{Matrix, PixelPoint, Wcs};

use super::TileId;

/// A whole-pixel position on the mosaic canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntPoint {
    pub x: i64,
    pub y: i64,
}

/// A rectangle of whole pixels, `x`/`y` its top-left pixel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelRect {
    pub x: i64,
    pub y: i64,
    pub width: i64,
    pub height: i64,
}

/// Why a mosaic surface could not be laid out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MosaicError {
    /// The reference tile is not among the footprints.
    UnknownReference(TileId),
    /// Part of the tile lies 90 degrees or more from the reference tile's tangent point, where one flat image cannot show it.
    TooFarApart(TileId),
}

impl fmt::Display for MosaicError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MosaicError::UnknownReference(tile) => {
                write!(f, "The reference tile {tile} is not among the tiles.")
            }
            MosaicError::TooFarApart(tile) => write!(
                f,
                "{tile} is too far from the other tiles to share one flat mosaic image."
            ),
        }
    }
}

impl std::error::Error for MosaicError {}

/// What the grid needs to know of a tile: the size of its frames and where they point.
#[derive(Debug, Clone, PartialEq)]
pub struct TileFootprint {
    pub tile: TileId,
    pub width: usize,
    pub height: usize,
    /// The solved world coordinates of the tile's reference frame, with SIP when the solution has it.
    pub wcs: Wcs,
}

/// The surface of a mosaic (see the module's description).
#[derive(Debug, Clone, PartialEq)]
pub struct MosaicGrid {
    pub reference_tile: TileId,
    pub width: usize,
    pub height: usize,
    /// Where pixel (0, 0) of the reference tile lies on the canvas; both coordinates are 0 or more.
    pub reference_origin: IntPoint,
    /// The canvas' world coordinates: plain TAN, `sip` is `None`.
    pub wcs: Wcs,
    /// The bounding box of each tile on the canvas, clipped to it.
    pub boxes: BTreeMap<TileId, PixelRect>,
}

/// Points sampled along each edge of a tile's rectangle when its outline is projected onto the reference raster.
const EDGE_SAMPLES: usize = 64;
/// Beyond this many pixels from the reference tile a position counts as out of reach (and keeps integer conversions safe).
const REACH: f64 = 1e8;
/// Rounding noise of the projection, in pixels.
const SLACK: f64 = 1e-6;

#[derive(Clone, Copy)]
struct Extent {
    min_x: f64,
    min_y: f64,
    max_x: f64,
    max_y: f64,
}

impl MosaicGrid {
    pub fn pixel_count(&self) -> usize {
        self.width * self.height
    }

    /// Lays out the surface for `footprints`; `reference` names the tile whose raster the canvas takes.
    pub fn make(footprints: &[TileFootprint], reference: &str) -> Result<MosaicGrid, MosaicError> {
        let reference_footprint = footprints
            .iter()
            .find(|footprint| footprint.tile == reference)
            .ok_or_else(|| MosaicError::UnknownReference(reference.to_string()))?;
        let mut base = reference_footprint.wcs.clone();
        base.sip = None;

        // The extent of every tile in the reference raster's pixels, measured along its projected outline (sky positions go
        // through the tile's own WCS, SIP included).
        let mut extents: BTreeMap<TileId, Extent> = BTreeMap::new();
        let mut canvas = Extent {
            min_x: f64::INFINITY,
            min_y: f64::INFINITY,
            max_x: f64::NEG_INFINITY,
            max_y: f64::NEG_INFINITY,
        };
        for footprint in footprints {
            let mut extent = Extent {
                min_x: f64::INFINITY,
                min_y: f64::INFINITY,
                max_x: f64::NEG_INFINITY,
                max_y: f64::NEG_INFINITY,
            };
            if footprint.tile == reference {
                // The reference tile is copied as it is, so its own rectangle is always part of the surface.
                extent = Extent {
                    min_x: -0.5,
                    min_y: -0.5,
                    max_x: footprint.width as f64 - 0.5,
                    max_y: footprint.height as f64 - 0.5,
                };
            }
            for point in outline(footprint.width, footprint.height) {
                let sky = footprint.wcs.sky_coordinate(point);
                let projected = base
                    .pixel(sky)
                    .filter(|projected| projected.x.abs() < REACH && projected.y.abs() < REACH)
                    .ok_or_else(|| MosaicError::TooFarApart(footprint.tile.clone()))?;
                extent.min_x = extent.min_x.min(projected.x);
                extent.min_y = extent.min_y.min(projected.y);
                extent.max_x = extent.max_x.max(projected.x);
                extent.max_y = extent.max_y.max(projected.y);
            }
            canvas.min_x = canvas.min_x.min(extent.min_x);
            canvas.min_y = canvas.min_y.min(extent.min_y);
            canvas.max_x = canvas.max_x.max(extent.max_x);
            canvas.max_y = canvas.max_y.max(extent.max_y);
            extents.insert(footprint.tile.clone(), extent);
        }

        // Pixel centers lie on integers, so a pixel p covers [p - 0.5, p + 0.5]; the canvas takes every pixel the extent
        // touches. `SLACK` keeps rounding noise of the projection (an edge at -0.5000000001) from adding a pixel row or column.
        let first = |value: f64| (value + 0.5 + SLACK).floor() as i64;
        let end = |value: f64| (value + 0.5 - SLACK).ceil() as i64;
        let origin_x = first(canvas.min_x);
        let origin_y = first(canvas.min_y);
        let width = end(canvas.max_x) - origin_x;
        let height = end(canvas.max_y) - origin_y;

        let mut boxes = BTreeMap::new();
        for (tile, extent) in &extents {
            let left = (first(extent.min_x) - origin_x).max(0);
            let top = (first(extent.min_y) - origin_y).max(0);
            let right = width.min(end(extent.max_x) - origin_x);
            let bottom = height.min(end(extent.max_y) - origin_y);
            boxes.insert(
                tile.clone(),
                PixelRect {
                    x: left,
                    y: top,
                    width: (right - left).max(0),
                    height: (bottom - top).max(0),
                },
            );
        }

        // The canvas pixel p' shows what pixel p' + origin of the reference raster shows.
        let wcs = base
            .remapped(
                Matrix::IDENTITY,
                PixelPoint {
                    x: origin_x as f64,
                    y: origin_y as f64,
                },
            )
            .ok_or_else(|| MosaicError::TooFarApart(reference.to_string()))?;
        Ok(MosaicGrid {
            reference_tile: reference.to_string(),
            width: usize::try_from(width).unwrap_or(0),
            height: usize::try_from(height).unwrap_or(0),
            reference_origin: IntPoint {
                x: -origin_x,
                y: -origin_y,
            },
            wcs,
            boxes,
        })
    }
}

/// `EDGE_SAMPLES` points along each edge of the rectangle of a `width` x `height` image, the corners among them.
fn outline(width: usize, height: usize) -> Vec<PixelPoint> {
    let (left, top) = (-0.5, -0.5);
    let (right, bottom) = (width as f64 - 0.5, height as f64 - 0.5);
    let mut points = Vec::with_capacity(4 * EDGE_SAMPLES);
    for step in 0..EDGE_SAMPLES {
        let t = step as f64 / EDGE_SAMPLES as f64;
        points.push(PixelPoint {
            x: left + t * (right - left),
            y: top,
        });
        points.push(PixelPoint {
            x: right,
            y: top + t * (bottom - top),
        });
        points.push(PixelPoint {
            x: right - t * (right - left),
            y: bottom,
        });
        points.push(PixelPoint {
            x: left,
            y: bottom - t * (bottom - top),
        });
    }
    points
}
