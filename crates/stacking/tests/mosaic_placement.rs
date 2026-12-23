//! Port of Swift's `MosaicPlacementTests` (SIDEREA-156, SIDEREA-255): the resampling grid of a tile on the canvas and the star
//! refinement of the seams.
//!
//! Differences from Swift: the generator is the `FieldRandom` of `mosaic_background.rs` (the field is another one than Swift's, the
//! checks keep their tolerances); the log text of a dropped tile has no localized form here.

mod mosaic_support;

use std::collections::{BTreeMap, BTreeSet};

use mosaic_support::footprint;
use stack_core::Star;
use stack_stacking::mosaic::background::PairKey;
use stack_stacking::mosaic::grid::{MosaicGrid, TileFootprint};
use stack_stacking::mosaic::placement::{MosaicPlacement, SeamCorrection};

/// Small deterministic generator (Swift: `FieldRandom`).
struct FieldRandom(u64);

impl FieldRandom {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn uniform(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * ((self.next_u64() >> 11) as f64 / (1u64 << 53) as f64)
    }

    fn gaussian(&mut self) -> f64 {
        let u1 = self.uniform(f64::MIN_POSITIVE, 1.0);
        let u2 = self.uniform(0.0, 1.0);
        (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
    }
}

/// Arcseconds, which makes the search radius 4.5 px at 2 arcsec per pixel.
fn rms() -> BTreeMap<String, f64> {
    ["a", "b", "c"]
        .into_iter()
        .map(|tile| (tile.to_string(), 1.5))
        .collect()
}

/// Three tiles of 1000 x 800 pixels on raster R: a at (0, 0), b at (700, 0), c at (350, 600). The canvas is R.
fn scene() -> (Vec<TileFootprint>, MosaicGrid) {
    let footprints = vec![
        footprint("a", 0, 0, 1000, 800),
        footprint("b", 700, 0, 1000, 800),
        footprint("c", 350, 600, 1000, 800),
    ];
    let grid = MosaicGrid::make(&footprints, "a").expect("a grid");
    (footprints, grid)
}

fn star(x: f64, y: f64, flux: f32) -> Star {
    Star {
        x,
        y,
        flux,
        peak: flux / 10.0,
        fwhm: 3.0,
        elongation: 1.0,
        snr: 100.0,
        angle: 0.0,
        is_large: false,
    }
}

/// The stars each tile sees, from 600 stars on R; `error` moves a tile's stars in its own pixels, `turn` rotates them (radians, about
/// the tile's center), `noise` is the centroid scatter.
fn stars(
    error: &[(&str, (f64, f64))],
    turn: &[(&str, f64)],
    noise: f64,
) -> BTreeMap<String, Vec<Star>> {
    let mut random = FieldRandom(21);
    let field: Vec<(f64, f64, f32)> = (0..600)
        .map(|_| {
            (
                random.uniform(-10.0, 1710.0),
                random.uniform(-10.0, 1410.0),
                random.uniform(50.0, 500.0) as f32,
            )
        })
        .collect();
    let mut result = BTreeMap::new();
    for (tile, shift) in [
        ("a", (0.0, 0.0)),
        ("b", (700.0, 0.0)),
        ("c", (350.0, 600.0)),
    ] {
        let mut seen = Vec::new();
        for &(field_x, field_y, flux) in &field {
            let (mut x, mut y) = (field_x - shift.0, field_y - shift.1);
            if !(0.0..1000.0).contains(&x) || !(0.0..800.0).contains(&y) {
                continue;
            }
            if let Some((_, angle)) = turn.iter().find(|(name, _)| *name == tile) {
                let (dx, dy) = (x - 499.5, y - 399.5);
                x = 499.5 + dx * angle.cos() - dy * angle.sin();
                y = 399.5 + dx * angle.sin() + dy * angle.cos();
            }
            let moved = error
                .iter()
                .find(|(name, _)| *name == tile)
                .map_or((0.0, 0.0), |(_, moved)| *moved);
            x += moved.0 + noise * random.gaussian();
            y += moved.1 + noise * random.gaussian();
            seen.push(star(x, y, flux));
        }
        result.insert(tile.to_string(), seen);
    }
    result
}

fn near(value: f64, expected: f64, tolerance: f64) -> bool {
    (value - expected).abs() < tolerance
}

// MARK: - Resampling grid

#[test]
fn the_grid_of_the_reference_tile_looks_straight_into_the_tile() {
    let (footprints, mosaic) = scene();
    let grid =
        MosaicPlacement::grid(&footprints[0], &mosaic, SeamCorrection::NONE).expect("a grid");
    let box_ = mosaic.boxes["a"];
    for (x, y) in [(0.0, 0.0), (500.0, 123.0), (999.0, 799.0)] {
        let position = grid.position(x, y).expect("a position");
        assert!(near(
            position.0,
            x + (box_.x - mosaic.reference_origin.x) as f64,
            1e-9
        ));
        assert!(near(
            position.1,
            y + (box_.y - mosaic.reference_origin.y) as f64,
            1e-9
        ));
    }
}

#[test]
fn another_tile_looks_into_itself_where_the_canvas_pixel_sits() {
    let (footprints, mosaic) = scene();
    let grid =
        MosaicPlacement::grid(&footprints[1], &mosaic, SeamCorrection::NONE).expect("a grid");
    let box_ = mosaic.boxes["b"];
    // Canvas pixel (700, 0) is b's pixel (0, 0).
    let position = grid
        .position((700 - box_.x) as f64, (0 - box_.y) as f64)
        .expect("a position");
    assert!(position.0.abs() < 1e-6 && position.1.abs() < 1e-6);
}

#[test]
fn a_correction_moves_what_the_tile_shows_at_a_canvas_pixel() {
    let (footprints, mosaic) = scene();
    let box_ = mosaic.boxes["b"];
    // The tile is shifted by 2 px to the right and 1 px down on the canvas: canvas pixel q shows what was at q - (2, 1).
    let moved = MosaicPlacement::grid(
        &footprints[1],
        &mosaic,
        SeamCorrection {
            dx: 2.0,
            dy: 1.0,
            ..SeamCorrection::NONE
        },
    )
    .expect("a grid");
    let plain =
        MosaicPlacement::grid(&footprints[1], &mosaic, SeamCorrection::NONE).expect("a grid");
    let a = moved.position(300.0, 200.0).expect("a position");
    let b = plain.position(300.0, 200.0).expect("a position");
    assert!(near(a.0, b.0 - 2.0, 1e-6) && near(a.1, b.1 - 1.0, 1e-6));
    assert!(box_.width > 0);
}

#[test]
fn a_rotation_and_a_scale_turn_and_grow_the_tile_about_its_center() {
    let (footprints, mosaic) = scene();
    let box_ = mosaic.boxes["b"];
    let center = (
        box_.x as f64 + (box_.width - 1) as f64 / 2.0,
        box_.y as f64 + (box_.height - 1) as f64 / 2.0,
    );
    let plain =
        MosaicPlacement::grid(&footprints[1], &mosaic, SeamCorrection::NONE).expect("a grid");
    let turned = MosaicPlacement::grid(
        &footprints[1],
        &mosaic,
        SeamCorrection {
            rotation: 0.001,
            scale: 0.002,
            ..SeamCorrection::NONE
        },
    )
    .expect("a grid");
    // A point 400 px right of the center is displaced by (0.002 * 400, 0.001 * 400) = (0.8, 0.4); the tile at that point comes from
    // there minus that.
    let (x, y) = (center.0 + 400.0 - box_.x as f64, center.1 - box_.y as f64);
    let a = turned.position(x, y).expect("a position");
    let b = plain.position(x, y).expect("a position");
    assert!(near(a.0, b.0 - 0.8, 1e-3) && near(a.1, b.1 - 0.4, 1e-3));
    // A point 300 px below the center is displaced by (-0.001 * 300, 0.002 * 300) = (-0.3, 0.6): the rotation moves it sideways.
    let (x, y) = (center.0 - box_.x as f64, center.1 + 300.0 - box_.y as f64);
    let a = turned.position(x, y).expect("a position");
    let b = plain.position(x, y).expect("a position");
    assert!(near(a.0, b.0 + 0.3, 1e-3) && near(a.1, b.1 - 0.6, 1e-3));
    // The center itself stays.
    let (cx, cy) = (center.0 - box_.x as f64, center.1 - box_.y as f64);
    let c = turned.position(cx, cy).expect("a position");
    let d = plain.position(cx, cy).expect("a position");
    assert!(near(c.0, d.0, 1e-9) && near(c.1, d.1, 1e-9));
}

#[test]
fn the_interpolated_grid_of_a_tile_with_sip_is_within_a_hundredth_of_a_pixel_of_the_exact_map() {
    use stack_core::wcs::{PixelPoint, Polynomial, Sip, Term};
    // A tile with 2nd-order distortion (about 0.5 px at the corners), another one next to it, TAN canvas.
    let plain_b = footprint("b", 700, 0, 1000, 800);
    let mut distorted = plain_b.clone();
    distorted.wcs.sip = Some(Sip {
        a: Polynomial::new(
            2,
            vec![
                Term {
                    p: 2,
                    q: 0,
                    coefficient: 1.5e-6,
                },
                Term {
                    p: 1,
                    q: 1,
                    coefficient: -1e-6,
                },
            ],
        ),
        b: Polynomial::new(
            2,
            vec![Term {
                p: 0,
                q: 2,
                coefficient: 1e-6,
            }],
        ),
        inverse: None,
    });
    let mosaic = MosaicGrid::make(&[footprint("a", 0, 0, 1000, 800), distorted.clone()], "a")
        .expect("a grid");
    let box_ = mosaic.boxes["b"];
    let grid = MosaicPlacement::grid(&distorted, &mosaic, SeamCorrection::NONE).expect("a grid");
    let mut worst = 0.0f64;
    let points = [
        (5.3, 7.9),
        (211.7, 333.1),
        (500.5, 12.2),
        (777.9, 601.4),
        (box_.width as f64 - 10.3, box_.height as f64 - 21.7),
    ];
    for (x, y) in points {
        let canvas = PixelPoint {
            x: x + box_.x as f64,
            y: y + box_.y as f64,
        };
        let exact = distorted
            .wcs
            .pixel(mosaic.wcs.sky_coordinate(canvas))
            .expect("an exact position");
        let got = grid.position(x, y).expect("a position");
        worst = worst.max((exact.x - got.0).hypot(exact.y - got.1));
    }
    assert!(worst < 0.01, "worst error {worst} px");
}

// MARK: - Refinement

#[test]
fn stars_that_agree_give_no_correction() {
    let (footprints, mosaic) = scene();
    let refinement = MosaicPlacement::refine(&stars(&[], &[], 0.05), &footprints, &mosaic, &rms());
    for tile in ["a", "b", "c"] {
        let correction = refinement.corrections[tile];
        assert!(
            correction.dx.hypot(correction.dy) < 0.1,
            "{tile}: {correction:?}"
        );
        assert!(
            correction.rotation.abs() < 2e-4 && correction.scale.abs() < 5e-4,
            "{tile}: {correction:?}"
        );
    }
    assert!(refinement.dropped.is_empty());
    let pairs: BTreeSet<PairKey> = refinement.matches.keys().cloned().collect();
    assert_eq!(
        pairs,
        BTreeSet::from([
            PairKey::new("a", "b"),
            PairKey::new("a", "c"),
            PairKey::new("b", "c")
        ])
    );
}

#[test]
fn a_tile_whose_stars_are_off_is_shifted_back() {
    let (footprints, mosaic) = scene();
    let refinement = MosaicPlacement::refine(
        &stars(&[("b", (1.2, -0.8))], &[], 0.05),
        &footprints,
        &mosaic,
        &rms(),
    );
    let b = refinement.corrections["b"];
    assert!(near(b.dx, -1.2, 0.1) && near(b.dy, 0.8, 0.1), "{b:?}");
    assert_eq!(refinement.corrections["a"], SeamCorrection::NONE);
    // c is fine and the shift of b does not leak into it.
    let c = refinement.corrections["c"];
    assert!(c.dx.hypot(c.dy) < 0.15, "{c:?}");
}

#[test]
fn a_turned_tile_is_turned_back() {
    let (footprints, mosaic) = scene();
    let angle = 0.02f64.to_radians();
    let refinement = MosaicPlacement::refine(
        &stars(&[], &[("b", angle)], 0.05),
        &footprints,
        &mosaic,
        &rms(),
    );
    let b = refinement.corrections["b"];
    assert!(
        (b.rotation - -angle).abs() < 0.25 * angle,
        "rotation {} against {}",
        b.rotation,
        -angle
    );
}

#[test]
fn a_tile_that_is_off_by_more_than_a_correction_may_take_keeps_its_solution() {
    let (footprints, mosaic) = scene();
    let refinement = MosaicPlacement::refine(
        &stars(&[("b", (4.3, 0.0))], &[], 0.05),
        &footprints,
        &mosaic,
        &rms(),
    );
    assert_eq!(refinement.corrections["b"], SeamCorrection::NONE);
    assert_eq!(
        refinement.dropped["b"].english(),
        "b: seam stars disagree with the plate solution, not used"
    );
    assert!(!refinement.dropped.contains_key("a") && !refinement.dropped.contains_key("c"));
}

#[test]
fn false_matches_are_left_out() {
    let (footprints, mosaic) = scene();
    let mut all = stars(&[("b", (0.6, 0.3))], &[], 0.05);
    // A dozen stars of b in the overlap with a are measured about 3.9 px off (with the tile's own error), which is still within the
    // search radius: they pair, and wrongly.
    let mut spoiled = 0;
    for star in all.get_mut("b").expect("tile b") {
        if star.x < 300.0 && spoiled < 12 {
            spoiled += 1;
            star.x += 2.5;
            star.y += 2.0;
        }
    }
    let refinement = MosaicPlacement::refine(&all, &footprints, &mosaic, &rms());
    let b = refinement.corrections["b"];
    assert!(near(b.dx, -0.6, 0.1) && near(b.dy, -0.3, 0.1), "{b:?}");
}

#[test]
fn tiles_without_an_overlap_or_with_too_few_stars_stay_where_the_solution_put_them() {
    let (footprints, mosaic) = scene();
    let mut few = stars(&[("b", (1.0, 1.0))], &[], 0.05);
    // Three stars of b in its overlap with a: too few to trust.
    let kept: Vec<Star> = few["b"]
        .iter()
        .filter(|star| star.x < 300.0)
        .take(3)
        .copied()
        .collect();
    few.insert("b".into(), kept);
    let refinement = MosaicPlacement::refine(&few, &footprints, &mosaic, &rms());
    assert_eq!(refinement.corrections["b"], SeamCorrection::NONE);
    assert!(!refinement.matches.contains_key(&PairKey::new("a", "b")));
    // No stars at all: nothing to do and nothing to say.
    let none = MosaicPlacement::refine(&BTreeMap::new(), &footprints, &mosaic, &BTreeMap::new());
    assert!(
        none.corrections
            .values()
            .all(|correction| *correction == SeamCorrection::NONE)
            && none.dropped.is_empty()
            && none.matches.is_empty()
    );
}

#[test]
fn the_matches_carry_the_stars_of_both_tiles_in_the_pairs_order() {
    let (footprints, mosaic) = scene();
    let refinement = MosaicPlacement::refine(&stars(&[], &[], 0.05), &footprints, &mosaic, &rms());
    let matches = &refinement.matches[&PairKey::new("a", "b")];
    assert!(matches.len() >= 8);
    // The star of a is in a's pixels, the one of b in b's: b's x is a's x minus 700.
    assert!(matches.iter().all(|pair| {
        (pair.first.x - 700.0 - pair.second.x).abs() < 1.0
            && (pair.first.y - pair.second.y).abs() < 1.0
    }));
}
