//! Port of Swift's `MosaicGridTests` (SIDEREA-156, SIDEREA-255): the canvas of a mosaic from the tiles' solved footprints.

mod mosaic_support;

use mosaic_support::{footprint, sky, synthetic_wcs, wcs};
use stack_core::SkyCoordinate;
use stack_core::wcs::{PixelPoint, Polynomial, Sip, Term, Wcs};
use stack_stacking::mosaic::grid::{IntPoint, MosaicError, MosaicGrid, PixelRect, TileFootprint};

fn angle(a: SkyCoordinate, b: SkyCoordinate) -> f64 {
    a.angular_separation(&b)
}

/// A tile of the same scale centered `shift` pixels (in the reference tile's pixels) from the reference tile's center, turned by
/// `rotation`.
fn neighbour(reference: &Wcs, shift: (f64, f64), rotation: f64) -> Wcs {
    let center = reference.sky_coordinate(PixelPoint {
        x: 499.5 + shift.0,
        y: 399.5 + shift.1,
    });
    synthetic_wcs(center, 2.0, rotation, false, 1000, 800)
}

fn tile(id: &str, wcs: Wcs) -> TileFootprint {
    TileFootprint {
        tile: id.to_string(),
        width: 1000,
        height: 800,
        wcs,
    }
}

/// Every point of the outline of `footprint` lies on the canvas.
fn expect_inside(footprint: &TileFootprint, grid: &MosaicGrid) {
    let slack = 0.01;
    for (x, y) in [(-0.5, -0.5), (999.5, -0.5), (999.5, 799.5), (-0.5, 799.5)] {
        let sky = footprint.wcs.sky_coordinate(PixelPoint { x, y });
        let pixel = grid.wcs.pixel(sky).expect("a pixel");
        assert!(
            pixel.x >= -0.5 - slack && pixel.x <= grid.width as f64 - 0.5 + slack,
            "{} x {} of {}",
            footprint.tile,
            pixel.x,
            grid.width
        );
        assert!(
            pixel.y >= -0.5 - slack && pixel.y <= grid.height as f64 - 0.5 + slack,
            "{} y {} of {}",
            footprint.tile,
            pixel.y,
            grid.height
        );
    }
}

#[test]
fn a_tile_next_to_the_reference_widens_the_canvas_by_the_shift() {
    let reference = footprint("a", 0, 0, 1000, 800);
    let right = tile("b", neighbour(&reference.wcs, (700.0, 0.0), 0.0));
    let grid = MosaicGrid::make(&[reference, right.clone()], "a").expect("a grid");
    assert!((1699..=1702).contains(&grid.width), "width {}", grid.width);
    // The neighbour's edges run a pixel or two off the reference's rows: its meridians converge differently.
    assert!((799..=804).contains(&grid.height), "height {}", grid.height);
    assert!(
        grid.reference_origin.x == 0 && (0..=2).contains(&grid.reference_origin.y),
        "origin {:?}",
        grid.reference_origin
    );
    assert_eq!(grid.pixel_count(), grid.width * grid.height);
    assert_eq!(
        grid.boxes["a"],
        PixelRect {
            x: 0,
            y: grid.reference_origin.y,
            width: 1000,
            height: 800
        }
    );
    expect_inside(&right, &grid);
}

#[test]
fn a_tile_beyond_the_top_left_moves_the_reference_origin_into_the_canvas() {
    let reference = footprint("a", 0, 0, 1000, 800);
    let left = tile("b", neighbour(&reference.wcs, (-700.0, -300.0), 0.0));
    let grid = MosaicGrid::make(&[reference.clone(), left.clone()], "a").expect("a grid");
    let origin = grid.reference_origin;
    assert!((698..=702).contains(&origin.x), "origin {origin:?}");
    assert!((298..=302).contains(&origin.y), "origin {origin:?}");
    assert!((1699..=1703).contains(&grid.width), "width {}", grid.width);
    assert!(
        (1099..=1103).contains(&grid.height),
        "height {}",
        grid.height
    );
    expect_inside(&left, &grid);
    expect_inside(&reference, &grid);
    // The reference tile is copied, not resampled: its box is its own rectangle at the origin.
    assert_eq!(
        grid.boxes["a"],
        PixelRect {
            x: origin.x,
            y: origin.y,
            width: 1000,
            height: 800
        }
    );
    // The other tile's box starts in the corner of the canvas.
    assert!(grid.boxes["b"].x == 0 && grid.boxes["b"].y == 0);
}

#[test]
fn a_turned_tile_half_a_field_away_gets_the_size_of_its_bounding_box_and_a_whole_pixel_origin() {
    let reference = footprint("a", 0, 0, 1000, 800);
    // 10 degrees turned, 0.7 of a field to the right and a little up; the turned 1000 x 800 rectangle spans 1122 x 961 pixels.
    let turned = tile("b", neighbour(&reference.wcs, (700.0, 0.0), 10.0));
    let grid = MosaicGrid::make(&[reference.clone(), turned.clone()], "a").expect("a grid");
    assert!((1760..=1765).contains(&grid.width), "width {}", grid.width);
    assert!((959..=964).contains(&grid.height), "height {}", grid.height);
    assert!(
        (80..=83).contains(&grid.reference_origin.y),
        "origin {:?}",
        grid.reference_origin
    );
    assert_eq!(grid.reference_origin.x, 0);
    expect_inside(&turned, &grid);

    // The sky of the canvas pixel at the origin is the sky of the reference tile's pixel (0, 0), without any resampling.
    let mut plain = reference.wcs.clone();
    plain.sip = None;
    let at_origin = grid.wcs.sky_coordinate(PixelPoint {
        x: grid.reference_origin.x as f64,
        y: grid.reference_origin.y as f64,
    });
    assert!(
        angle(
            at_origin,
            plain.sky_coordinate(PixelPoint { x: 0.0, y: 0.0 })
        ) < 1e-9
    );
    assert_eq!(grid.wcs.pixel_scale(), plain.pixel_scale());
}

#[test]
fn the_reference_origin_is_a_whole_pixel_whatever_the_shift() {
    let reference = footprint("a", 0, 0, 1000, 800);
    let odd = tile("b", neighbour(&reference.wcs, (-433.37, 211.91), -7.0));
    let grid = MosaicGrid::make(&[odd.clone(), reference.clone()], "a").expect("a grid");
    // The canvas is a whole-pixel shift of the reference raster: pixel (1, 0) of the reference is one pixel right of pixel (0, 0).
    let origin = PixelPoint {
        x: grid.reference_origin.x as f64,
        y: grid.reference_origin.y as f64,
    };
    let next = grid.wcs.sky_coordinate(PixelPoint {
        x: origin.x + 1.0,
        y: origin.y,
    });
    assert!(
        angle(
            next,
            reference.wcs.sky_coordinate(PixelPoint { x: 1.0, y: 0.0 })
        ) < 1e-9
    );
    assert!(grid.reference_origin.x >= 0 && grid.reference_origin.y >= 0);
    expect_inside(&odd, &grid);
}

#[test]
fn the_canvas_drops_the_reference_tiles_distortion() {
    let sip = Sip {
        a: Polynomial::new(
            2,
            vec![Term {
                p: 2,
                q: 0,
                coefficient: 2e-5,
            }],
        ),
        b: Polynomial::new(
            2,
            vec![Term {
                p: 0,
                q: 2,
                coefficient: 4e-5,
            }],
        ),
        inverse: None,
    };
    let mut distorted = wcs(0, 0, 0.0);
    distorted.sip = Some(sip);
    let reference = tile("a", distorted.clone());
    let other = tile("b", neighbour(&distorted, (900.0, 100.0), 3.0));
    let grid = MosaicGrid::make(&[reference, other], "a").expect("a grid");
    assert!(grid.wcs.sip.is_none());
    let mut plain = distorted;
    plain.sip = None;
    let at_origin = grid.wcs.sky_coordinate(PixelPoint {
        x: grid.reference_origin.x as f64,
        y: grid.reference_origin.y as f64,
    });
    assert!(
        angle(
            at_origin,
            plain.sky_coordinate(PixelPoint { x: 0.0, y: 0.0 })
        ) < 1e-9
    );
}

#[test]
fn a_tile_more_than_ninety_degrees_away_is_too_far_apart() {
    let reference = footprint("a", 0, 0, 1000, 800);
    let mut far = wcs(0, 0, 0.0);
    far.crval = SkyCoordinate::new(sky().ra + 120.0, 0.0);
    let result = MosaicGrid::make(&[reference, tile("b", far)], "a");
    assert_eq!(result.err(), Some(MosaicError::TooFarApart("b".into())));
}

#[test]
fn a_reference_that_is_not_among_the_footprints_is_an_error() {
    let result = MosaicGrid::make(&[footprint("a", 0, 0, 1000, 800)], "z");
    assert_eq!(
        result.err(),
        Some(MosaicError::UnknownReference("z".into()))
    );
}

#[test]
fn a_single_tile_is_its_own_canvas() {
    let grid = MosaicGrid::make(&[footprint("a", 0, 0, 1000, 800)], "a").expect("a grid");
    assert!(grid.width == 1000 && grid.height == 800);
    assert_eq!(grid.reference_origin, IntPoint { x: 0, y: 0 });
}
