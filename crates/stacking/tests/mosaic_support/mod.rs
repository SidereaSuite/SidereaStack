//! Shared helpers of the `mosaic_*` tests (Swift: `MosaicFixture` in `MosaicGridTests.swift` and `SyntheticField.wcs`).
#![allow(dead_code)]

use stack_core::SkyCoordinate;
use stack_core::wcs::{Matrix, PixelPoint, Wcs};
use stack_stacking::mosaic::grid::TileFootprint;

/// A WCS with the reference pixel at the image centre. `rotation_degrees` is the angle of north against up, counterclockwise
/// (Swift: `SyntheticField.wcs`, default size 3000 x 2000).
pub fn synthetic_wcs(
    center: SkyCoordinate,
    scale_arcsec: f64,
    rotation_degrees: f64,
    mirrored: bool,
    width: usize,
    height: usize,
) -> Wcs {
    let s = scale_arcsec / 3600.0;
    let t = rotation_degrees.to_radians();
    // Rows of cd are the standard-coordinate directions in pixels; a normal picture has east left and north up.
    let cd = if mirrored {
        Matrix {
            m11: s * t.cos(),
            m12: -s * t.sin(),
            m21: -s * t.sin(),
            m22: -s * t.cos(),
        }
    } else {
        Matrix {
            m11: -s * t.cos(),
            m12: s * t.sin(),
            m21: -s * t.sin(),
            m22: -s * t.cos(),
        }
    };
    Wcs {
        crval: center,
        crpix: PixelPoint {
            x: (width as f64 - 1.0) / 2.0,
            y: (height as f64 - 1.0) / 2.0,
        },
        cd,
        sip: None,
    }
}

/// The sky position all `wcs(...)` tiles share (Swift: `MosaicFixture.sky`).
pub fn sky() -> SkyCoordinate {
    SkyCoordinate::new(83.82, -5.39)
}

/// All tiles share the sky position and scale of one raster R, 2 arcsec per pixel with north up; a tile sits at pixel (`x`, `y`) of
/// R, so its own pixel (0, 0) is R's pixel (x, y). Pure TAN, hence the tiles line up to the pixel (Swift: `MosaicFixture.wcs`).
pub fn wcs(x: i64, y: i64, rotation: f64) -> Wcs {
    let mut wcs = synthetic_wcs(sky(), 2.0, rotation, false, 3000, 2000);
    wcs.crpix = PixelPoint {
        x: -(x as f64),
        y: -(y as f64),
    };
    wcs
}

/// Swift: `MosaicFixture.footprint(_:x:y:width:height:)`.
pub fn footprint(id: &str, x: i64, y: i64, width: usize, height: usize) -> TileFootprint {
    TileFootprint {
        tile: id.to_string(),
        width,
        height,
        wcs: wcs(x, y, 0.0),
    }
}
