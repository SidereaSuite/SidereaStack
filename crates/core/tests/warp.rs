//! Port of `WarpTests` (Swift, SidereaCoreTests): the grid warp (`WarpGrid`, `ImageBuffer::warped`) of SIDEREA-255.

use stack_core::wcs::{Matrix, PixelPoint, Polynomial, Sip, Term, Wcs};
use stack_core::{ImageBuffer, Interpolation, SimilarityTransform, SkyCoordinate, WarpGrid};

/// A deterministic, noisy-looking image so that a wrong tap or a shifted position shows up.
fn texture(width: usize, height: usize, channels: usize) -> ImageBuffer {
    let pixels = (0..width * height * channels)
        .map(|index| (index.wrapping_mul(2_654_435_761) % 1000) as f32 / 1000.0)
        .collect();
    ImageBuffer::new(width, height, channels, pixels).unwrap()
}

fn grid(
    width: usize,
    height: usize,
    spacing: usize,
    map: impl Fn(f64, f64) -> Option<(f64, f64)>,
) -> WarpGrid {
    WarpGrid::new(width, height, spacing, map).unwrap()
}

fn identity_grid(width: usize, height: usize, spacing: usize) -> WarpGrid {
    grid(width, height, spacing, |x, y| Some((x, y)))
}

fn warp(image: &ImageBuffer, grid: &WarpGrid, width: usize, height: usize) -> ImageBuffer {
    image
        .warped(grid, width, height, Interpolation::Lanczos3, true)
        .unwrap()
}

// MARK: Grid

#[test]
fn grid_position_is_bilinear_between_the_nodes() {
    let grid = grid(40, 40, 16, |x, y| Some((2.0 * x + 1.0, y - 3.0)));
    let position = grid.position(21.5, 7.0).unwrap();
    assert!((position.0 - 44.0).abs() < 1e-9);
    assert!((position.1 - 4.0).abs() < 1e-9);
    // The far edge is a node of its own, so the last pixel is inside the grid.
    assert!(grid.position(39.0, 39.0).is_some());
    assert!(grid.position(-1.0, 0.0).is_none());
}

#[test]
fn grid_has_nodes_up_to_and_beyond_the_last_pixel() {
    let grid = identity_grid(34, 16, 16);
    assert_eq!(grid.columns, 4); // nodes at 0, 16, 32, 48 (the last pixel is 33)
    assert_eq!(grid.rows, 2); // nodes at 0, 16
    assert_eq!((grid.source_x.len(), grid.source_y.len()), (8, 8));
}

#[test]
fn grid_position_is_none_next_to_a_node_without_source() {
    // No source from x = 32 on, so the cell between the nodes at 16 and 32 touches a missing one at its right edge.
    let grid = grid(64, 32, 16, |x, y| (x < 32.0).then_some((x, y)));
    assert!(grid.position(10.0, 5.0).is_some());
    assert!(grid.position(20.0, 5.0).is_none());
    assert!(grid.position(50.0, 5.0).is_none());
}

#[test]
fn a_grid_without_pixels_is_an_error() {
    assert!(WarpGrid::new(0, 4, 16, |x, y| Some((x, y))).is_err());
    assert!(WarpGrid::new(4, 4, 0, |x, y| Some((x, y))).is_err());
}

// MARK: Warping

#[test]
fn identity_grid_copies_bit_exactly() {
    for interpolation in [Interpolation::Bilinear, Interpolation::Lanczos3] {
        for spacing in [16, 7] {
            let image = texture(37, 29, 3);
            let result = image
                .warped(&identity_grid(37, 29, spacing), 37, 29, interpolation, true)
                .unwrap();
            assert_eq!(
                (result.width(), result.height(), result.channel_count()),
                (37, 29, 3)
            );
            assert_eq!(
                result.pixels(),
                image.pixels(),
                "{interpolation:?}, spacing {spacing}"
            );
        }
    }
}

#[test]
fn similarity_grid_matches_resampled_by_transform() {
    let image = texture(60, 48, 1);
    let transform = SimilarityTransform {
        scale: 1.02,
        rotation: 0.05,
        tx: 3.4,
        ty: -1.25,
    };
    let grid = grid(60, 48, 16, |x, y| Some(transform.apply(x, y)));
    for interpolation in [Interpolation::Bilinear, Interpolation::Lanczos3] {
        let expected = image
            .resampled(transform, interpolation, None, false)
            .unwrap();
        let result = image.warped(&grid, 60, 48, interpolation, false).unwrap();
        let mut compared = 0;
        for index in 0..expected.pixels().len() {
            let (want, got) = (expected.pixels()[index], result.pixels()[index]);
            assert_eq!(
                want.is_nan(),
                got.is_nan(),
                "{interpolation:?}, pixel {index}"
            );
            if want.is_nan() || got.is_nan() {
                continue;
            }
            compared += 1;
            assert!(
                (want - got).abs() < 1e-5,
                "{interpolation:?}, pixel {index}"
            );
        }
        assert!(compared > 40 * 30);
    }
}

#[test]
fn pixels_outside_the_source_and_without_source_position_are_nan() {
    let image = ImageBuffer::filled(20, 20, 1, 0.5).unwrap();
    // Shifted by 5 pixels: the last five columns read beyond the image.
    let shifted = warp(&image, &grid(20, 20, 16, |x, y| Some((x + 5.0, y))), 20, 20);
    assert_eq!(shifted.pixels()[10 * 20 + 14], 0.5);
    assert!(shifted.pixels()[10 * 20 + 15].is_nan());
    // No source position at all in the right half.
    let cut = warp(
        &image,
        &grid(20, 20, 4, |x, y| (x < 12.0).then_some((x, y))),
        20,
        20,
    );
    assert_eq!(cut.pixels()[10 * 20 + 3], 0.5);
    assert!(cut.pixels()[10 * 20 + 15].is_nan());
}

#[test]
fn a_nan_tap_makes_the_output_nan() {
    let mut image = ImageBuffer::filled(40, 40, 1, 0.5).unwrap();
    image.pixels_mut()[20 * 40 + 20] = f32::NAN;
    // Half a pixel off the grid, so that the footprint of every output pixel near the NaN reaches it.
    let grid = grid(40, 40, 16, |x, y| Some((x + 0.5, y + 0.5)));
    for interpolation in [Interpolation::Bilinear, Interpolation::Lanczos3] {
        let result = image.warped(&grid, 40, 40, interpolation, true).unwrap();
        assert!(result.pixels()[20 * 40 + 20].is_nan(), "{interpolation:?}");
        assert!(result.pixels()[19 * 40 + 19].is_nan(), "{interpolation:?}");
        assert_eq!(result.pixels()[5 * 40 + 5], 0.5, "{interpolation:?}");
        assert!(!result.pixels()[35 * 40 + 35].is_nan(), "{interpolation:?}");
    }
}

#[test]
fn output_size_may_differ_and_world_coordinates_are_removed() {
    let mut image = texture(30, 20, 1);
    image.metadata.exposure_time = Some(12.0);
    image.metadata.wcs = Some(Wcs {
        crval: SkyCoordinate::new(10.0, 20.0),
        crpix: PixelPoint { x: 15.0, y: 10.0 },
        cd: Matrix {
            m11: -0.001,
            m12: 0.0,
            m21: 0.0,
            m22: -0.001,
        },
        sip: None,
    });
    let result = warp(&image, &identity_grid(50, 40, 16), 50, 40);
    assert_eq!((result.width(), result.height()), (50, 40));
    assert_eq!(result.pixels().len(), 50 * 40);
    assert!(result.metadata.wcs.is_none());
    assert_eq!(result.metadata.exposure_time, Some(12.0));
    // Inside the source the pixels are copied; the rest has no data.
    assert_eq!(result.pixels()[5 * 50 + 5], image.pixels()[5 * 30 + 5]);
    assert!(result.pixels()[5 * 50 + 40].is_nan());
    assert!(result.pixels()[30 * 50 + 5].is_nan());
}

#[test]
fn grid_between_two_tan_world_coordinates_with_sip_lands_within_a_hundredth_of_a_pixel() {
    let (width, height) = (200, 160);
    // The output frame is plain TAN; the source frame is rotated, a little larger in scale and has SIP distortion.
    let output = Wcs {
        crval: SkyCoordinate::new(83.8, -5.4),
        crpix: PixelPoint { x: 100.0, y: 80.0 },
        cd: Matrix {
            m11: -0.0006,
            m12: 0.0,
            m21: 0.0,
            m22: -0.0006,
        },
        sip: None,
    };
    let (angle, scale) = (0.3_f64, 0.00061);
    let sip = Sip {
        a: Polynomial::new(
            2,
            vec![
                Term {
                    p: 2,
                    q: 0,
                    coefficient: 1.2e-5,
                },
                Term {
                    p: 1,
                    q: 1,
                    coefficient: -9e-6,
                },
            ],
        ),
        b: Polynomial::new(
            2,
            vec![
                Term {
                    p: 0,
                    q: 2,
                    coefficient: 1.5e-5,
                },
                Term {
                    p: 1,
                    q: 1,
                    coefficient: 6e-6,
                },
            ],
        ),
        inverse: None,
    };
    let source = Wcs {
        crval: SkyCoordinate::new(83.81, -5.41),
        crpix: PixelPoint { x: 96.0, y: 85.0 },
        cd: Matrix {
            m11: -scale * angle.cos(),
            m12: scale * angle.sin(),
            m21: -scale * angle.sin(),
            m22: -scale * angle.cos(),
        },
        sip: Some(sip),
    };
    let exact = |x: f64, y: f64| -> Option<(f64, f64)> {
        let pixel = source.pixel(output.sky_coordinate(PixelPoint { x, y }))?;
        Some((pixel.x, pixel.y))
    };
    let grid = grid(width, height, 16, exact);
    let mut worst = 0.0_f64;
    for y in 0..height {
        for x in 0..width {
            let truth = exact(x as f64, y as f64).unwrap();
            let approximate = grid.position(x as f64, y as f64).unwrap();
            worst = worst.max((truth.0 - approximate.0).hypot(truth.1 - approximate.1));
        }
    }
    assert!(worst < 0.01, "worst error {worst}");
    // The distortion is real: without SIP the positions differ by clearly more than that.
    let mut plain = source.clone();
    plain.sip = None;
    let undistorted = plain
        .pixel(output.sky_coordinate(PixelPoint { x: 0.0, y: 0.0 }))
        .unwrap();
    let distorted = exact(0.0, 0.0).unwrap();
    assert!((undistorted.x - distorted.0).hypot(undistorted.y - distorted.1) > 0.05);
}

// MARK: Ringing

#[test]
fn lanczos_clamp_keeps_every_value_inside_the_four_nearest_pixels() {
    let size = 40;
    // A sharp step makes plain Lanczos overshoot; noise exercises the general case.
    let mut step = ImageBuffer::filled(size, size, 1, 0.0).unwrap();
    for y in 0..size {
        for x in 0..size {
            step.pixels_mut()[y * size + x] = if x < size / 2 { 0.0 } else { 1.0 };
        }
    }
    let grid = grid(size, size, 16, |x, y| Some((x + 0.3, y + 0.6)));

    let unclamped = step
        .warped(&grid, size, size, Interpolation::Lanczos3, false)
        .unwrap();
    assert!(
        unclamped
            .pixels()
            .iter()
            .any(|&value| !value.is_nan() && !(-1e-3..=1.0 + 1e-3).contains(&value))
    );

    for image in [step, texture(size, size, 1)] {
        let result = image
            .warped(&grid, size, size, Interpolation::Lanczos3, true)
            .unwrap();
        let mut checked = 0;
        for y in 0..size - 1 {
            for x in 0..size - 1 {
                let value = result.pixels()[y * size + x];
                if value.is_nan() {
                    continue;
                }
                let corners = [
                    image.pixels()[y * size + x],
                    image.pixels()[y * size + x + 1],
                    image.pixels()[(y + 1) * size + x],
                    image.pixels()[(y + 1) * size + x + 1],
                ];
                let low = corners.iter().copied().fold(f32::INFINITY, f32::min);
                let high = corners.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                assert!(value >= low && value <= high, "pixel ({x}, {y})");
                checked += 1;
            }
        }
        assert!(checked > size * size / 2);
    }
}

#[test]
fn lanczos_clamp_leaves_smooth_areas_unchanged() {
    let size = 32;
    let mut ramp = ImageBuffer::filled(size, size, 1, 0.0).unwrap();
    for y in 0..size {
        for x in 0..size {
            ramp.pixels_mut()[y * size + x] = 0.02 * x as f32 + 0.01 * y as f32;
        }
    }
    let grid = grid(size, size, 16, |x, y| Some((x + 0.4, y + 0.25)));
    let result = ramp
        .warped(&grid, size, size, Interpolation::Lanczos3, true)
        .unwrap();
    // A linear ramp lies inside the range of its four nearest pixels, so the clamp must not touch it.
    for y in 4..size - 6 {
        for x in 4..size - 6 {
            let expected = 0.02 * (x as f32 + 0.4) + 0.01 * (y as f32 + 0.25);
            assert!(
                (result.pixels()[y * size + x] - expected).abs() < 1e-3,
                "pixel ({x}, {y})"
            );
        }
    }
}
