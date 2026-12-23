//! Port of `PixelReadoutTests`. The Swift readout formats numbers with a `Locale`; here the caller names the decimal
//! separator of its locale (a Tauri front end knows it, `std` does not).

mod common;

use common::image;
use stack_core::PixelReadout;

#[test]
fn rgb_pixel_names_three_channels_with_four_decimals() {
    // 2 x 1 image, planar: red 0.1 0.4, green 0.2 0.5, blue 0.3 0.6.
    let source = image(2, 1, 3, &[0.1, 0.4, 0.2, 0.5, 0.3, 0.6]);
    let readout = PixelReadout::of(&source, 1, 0).unwrap();
    assert_eq!(readout.position_text(), "1 / 0");
    let labels: Vec<_> = readout.channels.iter().map(|c| c.label.as_str()).collect();
    let values: Vec<_> = readout.channels.iter().map(|c| c.value.as_str()).collect();
    assert_eq!(labels, ["R", "G", "B"]);
    assert_eq!(values, ["0.4000", "0.5000", "0.6000"]);
    assert_eq!(readout.spoken_text(), "1 / 0, R 0.4000, G 0.5000, B 0.6000");
}

#[test]
fn mono_pixel_has_one_channel() {
    let source = image(2, 2, 1, &[0.0, 0.25, 0.5, 0.75]);
    let readout = PixelReadout::of(&source, 0, 1).unwrap();
    assert_eq!(readout.channels.len(), 1);
    assert_eq!(readout.channels[0].label, "K");
    assert_eq!(readout.spoken_text(), "0 / 1, K 0.5000");
}

#[test]
fn numbers_follow_the_decimal_separator_of_the_locale() {
    let source = image(1, 1, 1, &[0.5]);
    let readout = PixelReadout::with_decimal_separator(&source, 0, 0, ',').unwrap();
    assert_eq!(readout.channels[0].value, "0,5000");
    assert_eq!(readout.spoken_text(), "0 / 0, K 0,5000");
}

#[test]
fn pixel_outside_the_image_has_no_readout() {
    let source = image(2, 3, 1, &[0.0, 0.1, 0.2, 0.3, 0.4, 0.5]);
    assert!(PixelReadout::of(&source, 2, 0).is_none());
    assert!(PixelReadout::of(&source, 0, 3).is_none());
    assert!(PixelReadout::of(&source, -1, 0).is_none());
    assert!(PixelReadout::of(&source, 0, -1).is_none());
    assert!(PixelReadout::of(&source, 1, 2).is_some());
    assert!(PixelReadout::of(&source, i64::MIN, i64::MAX).is_none());
}
