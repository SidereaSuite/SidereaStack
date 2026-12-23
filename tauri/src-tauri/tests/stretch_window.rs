//! What the Stretch panel reads from the open image (SIDEREA-272): extremes for Autozero, the clipping counts, the plots and the
//! transfer curve of the open module.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use stack_app_lib::stretch_window::{ClipLevelDto, StretchHistogramRequest, StretchSource};
use stack_app_lib::workspace::Workspace;
use stack_core::{ImageBuffer, ParameterValue, ParameterValues, StepMask};
use stack_io::{FitsWriter, ImageWriter};

const STRETCH: &str = "builtin.histogram-stretch";

fn fits_file(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("siderea-stretch-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join(name);
    // Planar RGB 4 x 2: the red channel runs 0.1 ... 0.8, green 0.2 ... 0.9 and blue is flat.
    let mut pixels = Vec::new();
    for channel in 0..2 {
        pixels.extend((0..8).map(|index| 0.1 + 0.1 * index as f32 + 0.1 * channel as f32));
    }
    pixels.extend([0.5_f32; 8]);
    FitsWriter
        .write(&ImageBuffer::new(4, 2, 3, pixels).unwrap(), &path)
        .unwrap();
    path
}

fn open(name: &str) -> Workspace {
    let workspace = Workspace::new().unwrap();
    workspace.open(&fits_file(name)).unwrap();
    workspace
}

fn plot(
    source: StretchSource,
    columns: usize,
    start: f64,
    end: f64,
    channels: &[usize],
) -> StretchHistogramRequest {
    StretchHistogramRequest {
        source,
        columns,
        log: false,
        start,
        end,
        channels: channels.to_vec(),
    }
}

fn stretch_values(midtones: f64) -> ParameterValues {
    serde_json::from_value(serde_json::json!({
        "channels": {"choice": "linked"},
        "shadows": {"number": 0.0}, "midtones": {"number": midtones}, "highlights": {"number": 1.0},
    }))
    .unwrap()
}

#[test]
fn extremes_and_clipping_follow_the_channels_of_the_image() {
    let workspace = open("clipping.fits");
    let extremes = workspace.stretch_extremes().unwrap();
    assert_eq!(extremes.len(), 3);
    assert!((extremes[0].minimum - 0.1).abs() < 1e-6 && (extremes[0].maximum - 0.8).abs() < 1e-6);
    assert!((extremes[2].minimum - 0.5).abs() < 1e-6 && (extremes[2].maximum - 0.5).abs() < 1e-6);

    // Red: 0.1 ... 0.8 clipped below 0.35 (3 values) and above 0.65 (2 values); the levels of autozero clip nothing.
    let levels = [
        ClipLevelDto {
            low: 0.35,
            high: Some(0.65),
        },
        ClipLevelDto {
            low: 0.2,
            high: None,
        },
        ClipLevelDto {
            low: 0.5,
            high: Some(0.5),
        },
    ];
    let counts = workspace.stretch_clipping(&levels);
    assert_eq!(
        (counts[0].below, counts[0].above, counts[0].total),
        (3, 2, 8)
    );
    assert_eq!(
        (counts[1].below, counts[1].above, counts[1].total),
        (0, 0, 8)
    );
    assert_eq!((counts[2].below, counts[2].above), (0, 0));
    assert!(workspace.stretch_clipping(&levels[..2]).is_empty());
}

#[test]
fn the_input_plot_shows_the_asked_part_of_the_range_and_channels() {
    let workspace = open("plot.fits");
    // The flat blue channel sits at 0.5: in the whole range, two columns, it is in the second.
    let whole = workspace
        .stretch_histogram(&plot(StretchSource::Input, 2, 0.0, 1.0, &[2]))
        .unwrap();
    assert_eq!(whole.channels, vec![vec![0.0, 8.0]]);
    // Zoomed into 0.5 ... 0.75 (the fine histogram is exact there) all eight values are in the first of two columns.
    let zoomed = workspace
        .stretch_histogram(&plot(StretchSource::Fine, 2, 0.5, 0.75, &[2]))
        .unwrap();
    assert!(
        zoomed.channels[0][0] >= 7.99 && zoomed.channels[0][1] < 0.01,
        "{:?}",
        zoomed.channels
    );
    // A range that is no range has no plot.
    assert!(
        workspace
            .stretch_histogram(&plot(StretchSource::Input, 2, 0.5, 0.5, &[0]))
            .is_none()
    );
}

#[test]
fn the_output_plot_exists_once_the_live_preview_has_a_picture() {
    let workspace = open("output.fits");
    assert!(
        workspace
            .stretch_histogram(&plot(StretchSource::Output, 4, 0.0, 1.0, &[0]))
            .is_none()
    );
    workspace
        .start_preview(STRETCH, stretch_values(0.1), StepMask::none())
        .unwrap();
    let until = Instant::now() + Duration::from_secs(10);
    while !workspace.snapshot().preview.has_picture {
        assert!(Instant::now() < until, "timeout waiting for the preview");
        std::thread::sleep(Duration::from_millis(5));
    }
    let output = workspace
        .stretch_histogram(&plot(StretchSource::Output, 4, 0.0, 1.0, &[0]))
        .unwrap();
    // A midtones value of 0.1 brightens: red 0.1 ... 0.8 moves up, so nothing is left in the darkest quarter.
    assert!(output.channels[0][0] < 0.5, "{:?}", output.channels);
    assert!((output.channels[0].iter().sum::<f64>() - 8.0).abs() < 1e-6);
}

#[test]
fn the_size_is_that_of_the_image_the_steps_have_made() {
    let workspace = Workspace::new().unwrap();
    assert!(workspace.current_image_size().is_none());
    let document = workspace.open(&fits_file("size.fits")).unwrap();
    let size = workspace.current_image_size().unwrap();
    assert_eq!((size.width, size.height), (document.width, document.height));
    // Crop one column off each side: the file is still 4 wide, the image is 2.
    let margins: ParameterValues = serde_json::from_value(serde_json::json!({
        "left": {"number": 1.0}, "right": {"number": 1.0}, "top": {"number": 0.0}, "bottom": {"number": 0.0},
    }))
    .unwrap();
    workspace
        .apply("builtin.crop", margins, StepMask::none())
        .unwrap();
    let cropped = workspace.current_image_size().unwrap();
    assert_eq!((cropped.width, cropped.height), (2, 2));
    assert_eq!(document.width, 4);
}

#[test]
fn the_curve_is_the_modules_transfer_for_the_values() {
    let workspace = open("curve.fits");
    let curve = workspace
        .stretch_curve(STRETCH, &stretch_values(0.5), 0, 5, 0.0, 1.0)
        .unwrap();
    // Midtones 0.5 leave the levels as they are.
    for (index, output) in curve.iter().enumerate() {
        assert!((output - index as f32 / 4.0).abs() < 1e-5, "{curve:?}");
    }
    let brighter = workspace
        .stretch_curve(STRETCH, &stretch_values(0.1), 0, 5, 0.0, 1.0)
        .unwrap();
    assert!(brighter[2] > 0.5);
    // Zoomed: the same curve over a part of the range.
    let part = workspace
        .stretch_curve(STRETCH, &stretch_values(0.5), 0, 3, 0.2, 0.4)
        .unwrap();
    assert!((part[1] - 0.3).abs() < 1e-5);
    // A module without a transfer curve has none to draw, and neither has an unknown one.
    let mut crop = ParameterValues::default();
    crop.set("top", ParameterValue::Number(0.0));
    assert!(
        workspace
            .stretch_curve("builtin.crop", &crop, 0, 5, 0.0, 1.0)
            .is_none()
    );
    assert!(
        workspace
            .stretch_curve("builtin.nothing", &crop, 0, 5, 0.0, 1.0)
            .is_none()
    );
}
