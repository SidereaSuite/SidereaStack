//! Port of `AperturePhotometryTests`.

use stack_core::ImageBuffer;

/// A flat RGB image at (0.1, 0.2, 0.3) with a block of known extra light on two pixels at (20, 20) and (21, 20).
fn image() -> ImageBuffer {
    let mut result = ImageBuffer::filled(40, 40, 3, 0.0).unwrap();
    let plane = result.pixels_per_channel();
    let levels = [0.1_f32, 0.2, 0.3];
    let extra = [1.0_f32, 2.0, 3.0];
    for channel in 0..3 {
        for index in 0..plane {
            result.pixels_mut()[channel * plane + index] = levels[channel];
        }
        result.pixels_mut()[channel * plane + 20 * 40 + 20] += extra[channel];
        result.pixels_mut()[channel * plane + 20 * 40 + 21] += extra[channel] / 2.0;
    }
    result
}

#[test]
fn measures_the_light_above_the_local_background_per_channel() {
    let measurement = image()
        .aperture_photometry(20.0, 20.0, 4.0, 6.0, 9.0)
        .unwrap();
    let expected_flux = [1.5_f32, 3.0, 4.5];
    let expected_background = [0.1_f32, 0.2, 0.3];
    let expected_peak = [1.1_f32, 2.2, 3.3];
    for channel in 0..3 {
        assert!((measurement.flux[channel] - expected_flux[channel]).abs() < 1e-4);
        assert!((measurement.background[channel] - expected_background[channel]).abs() < 1e-6);
        assert!((measurement.peak[channel] - expected_peak[channel]).abs() < 1e-6);
    }
}

#[test]
fn gives_nothing_when_the_ring_leaves_the_image() {
    assert!(
        image()
            .aperture_photometry(5.0, 20.0, 4.0, 6.0, 9.0)
            .is_none()
    );
    assert!(
        image()
            .aperture_photometry(20.0, 36.0, 4.0, 6.0, 9.0)
            .is_none()
    );
}

#[test]
fn gives_nothing_when_the_pixels_of_the_aperture_have_no_data() {
    let mut input = image();
    input.pixels_mut()[19 * 40 + 19] = f32::NAN;
    assert!(
        input
            .aperture_photometry(20.0, 20.0, 4.0, 6.0, 9.0)
            .is_none()
    );
}

#[test]
fn ignores_pixels_without_data_in_the_ring() {
    let mut input = image();
    input.pixels_mut()[20 * 40 + 28] = f32::NAN; // 8 px right of the center: in the ring
    let measurement = input
        .aperture_photometry(20.0, 20.0, 4.0, 6.0, 9.0)
        .unwrap();
    assert!((measurement.background[0] - 0.1).abs() < 1e-6);
}

/// A mono 20x20 image measured at (10, 10) with radius 2, inner radius 3 and outer radius 4. Aperture pixels (d <= 2, 13
/// of them) are 0 except the one at exactly d = 2 to the right, which is 2; gap pixels (2 < d <= 3) are 0.9; ring pixels
/// (3 < d <= 4, 20 of them) are 0.25. Only the first `usable_ring_pixels` ring pixels in row order keep their value, the
/// rest have no data.
fn ring_test_image(usable_ring_pixels: usize) -> ImageBuffer {
    let mut result = ImageBuffer::filled(20, 20, 1, 0.0).unwrap();
    let mut ring_pixels_seen = 0;
    for y in 0..20_i32 {
        for x in 0..20_i32 {
            let squared = (x - 10) * (x - 10) + (y - 10) * (y - 10);
            let value = if squared <= 4 {
                if x == 12 && y == 10 { 2.0 } else { 0.0 }
            } else if squared <= 9 {
                0.9
            } else if squared <= 16 {
                let value = if ring_pixels_seen < usable_ring_pixels {
                    0.25
                } else {
                    f32::NAN
                };
                ring_pixels_seen += 1;
                value
            } else {
                0.9
            };
            result.pixels_mut()[(y * 20 + x) as usize] = value;
        }
    }
    result
}

#[test]
fn the_aperture_edge_counts_and_the_gap_is_left_out() {
    let measurement = ring_test_image(20)
        .aperture_photometry(10.0, 10.0, 2.0, 3.0, 4.0)
        .unwrap();
    // The background comes from the ring alone; the bright gap and the dark aperture do not move it.
    assert_eq!(measurement.background, [0.25]);
    // The pixel at exactly the radius is in the aperture: 2 - 13 * 0.25.
    assert!((measurement.flux[0] - (2.0 - 13.0 * 0.25)).abs() < 1e-6);
    assert_eq!(measurement.peak, [2.0]);
}

#[test]
fn eight_ring_pixels_with_data_are_enough_seven_are_not() {
    let enough = ring_test_image(8)
        .aperture_photometry(10.0, 10.0, 2.0, 3.0, 4.0)
        .unwrap();
    assert_eq!(enough.background, [0.25]);
    assert!(
        ring_test_image(7)
            .aperture_photometry(10.0, 10.0, 2.0, 3.0, 4.0)
            .is_none()
    );
}

#[test]
fn a_ring_too_crowded_with_empty_pixels_gives_nothing() {
    let mut input = image();
    for y in 0..40_i32 {
        for x in 0..40_i32 {
            if (x - 20) * (x - 20) + (y - 20) * (y - 20) > 36 {
                input.pixels_mut()[(y * 40 + x) as usize] = f32::NAN;
            }
        }
    }
    assert!(
        input
            .aperture_photometry(20.0, 20.0, 4.0, 6.0, 9.0)
            .is_none()
    );
}

#[test]
fn radii_out_of_order_give_nothing() {
    assert!(
        image()
            .aperture_photometry(20.0, 20.0, 6.0, 4.0, 9.0)
            .is_none()
    );
    assert!(
        image()
            .aperture_photometry(20.0, 20.0, 0.0, 4.0, 9.0)
            .is_none()
    );
    assert!(
        image()
            .aperture_photometry(20.0, 20.0, 4.0, 6.0, 6.0)
            .is_none()
    );
}
