//! The narrow path of SIDEREA-239 without a window: open a FITS file, live preview, apply, undo, redo, export; and the comparison
//! of the result with the Swift core (the cases `app.export.histogram-stretch.*` of `testdata/reference/small`).

use std::path::PathBuf;
use std::time::{Duration, Instant};

use stack_app_lib::workspace::{
    BrushDto, BrushMode, ExportKind, RenderRequestDto, Workspace, export_pixels,
};
use stack_core::{DisplayStretch, ImageBuffer, ParameterValue, ParameterValues, StepMask};
use stack_io::{FitsWriter, ImageFormatRegistry, ImageWriter};
use stack_reference::{Array, ReferenceSet};
use stack_session::PreviewStatus;

const STRETCH: &str = "builtin.histogram-stretch";

fn temporary(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("siderea-app-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    folder.join(name)
}

/// A small RGB image with a dark background and a gradient, as a FITS file.
fn fits_file(name: &str) -> PathBuf {
    let (width, height) = (96_usize, 64_usize);
    let mut pixels = Vec::new();
    for channel in 0..3 {
        for y in 0..height {
            for x in 0..width {
                pixels.push(
                    0.02 + 0.3 * (x as f32 / width as f32)
                        + 0.01 * (y as f32 / height as f32)
                        + 0.01 * channel as f32,
                );
            }
        }
    }
    let image = ImageBuffer::new(width, height, 3, pixels).unwrap();
    let path = temporary(name);
    FitsWriter.write(&image, &path).unwrap();
    path
}

fn stretch_values(workspace: &Workspace, midtones: f64) -> ParameterValues {
    let info = workspace.modules().unwrap();
    let module = info
        .as_array()
        .unwrap()
        .iter()
        .find(|module| module["id"] == STRETCH)
        .expect("the module list has Histogram Stretch");
    assert!(module["parameters"].as_array().unwrap().len() > 3);
    let mut values: ParameterValues = serde_json::from_value(serde_json::json!({
        "channels": {"choice": "linked"},
        "shadows": {"number": 0.0}, "midtones": {"number": midtones}, "highlights": {"number": 1.0},
        "shadows.red": {"number": 0.0}, "midtones.red": {"number": 0.5}, "highlights.red": {"number": 1.0},
        "shadows.green": {"number": 0.0}, "midtones.green": {"number": 0.5}, "highlights.green": {"number": 1.0},
        "shadows.blue": {"number": 0.0}, "midtones.blue": {"number": 0.5}, "highlights.blue": {"number": 1.0},
    }))
    .unwrap();
    values.set("midtones", ParameterValue::Number(midtones));
    values
}

fn wait_for(what: &str, condition: impl Fn() -> bool) {
    let until = Instant::now() + Duration::from_secs(10);
    while !condition() {
        assert!(Instant::now() < until, "timeout waiting for {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The whole picture at 100 %, as the view draws it.
fn first_pixel(workspace: &Workspace, generation: u64) -> Vec<u8> {
    workspace
        .render(&RenderRequestDto {
            generation,
            x0: 0.0,
            y0: 0.0,
            scale: 1.0,
            out_w: 96,
            out_h: 64,
            overlay: None,
        })
        .unwrap()
}

#[test]
fn the_modules_come_with_their_descriptors() {
    let workspace = Workspace::new().unwrap();
    let modules = workspace.modules().unwrap();
    let stretch = modules
        .as_array()
        .unwrap()
        .iter()
        .find(|module| module["id"] == STRETCH)
        .unwrap();
    assert_eq!(stretch["name"], "Histogram Stretch");
    let first = &stretch["parameters"][0];
    assert_eq!(first["id"], "channels");
    assert_eq!(first["kind"]["type"], "choice");
    assert_eq!(stretch["parameters"][1]["kind"]["type"], "number");
}

#[test]
fn apply_undo_and_redo_run_through_the_history() {
    let workspace = Workspace::new().unwrap();
    let document = workspace.open(&fits_file("path.fits")).unwrap();
    assert_eq!(
        (document.width, document.height, document.channels),
        (96, 64, 3)
    );
    let original = first_pixel(&workspace, document.generation);
    assert_eq!(workspace.snapshot().history.len(), 0);

    workspace
        .apply(STRETCH, stretch_values(&workspace, 0.1), StepMask::none())
        .unwrap();
    let snapshot = workspace.snapshot();
    assert_eq!((snapshot.history.len(), snapshot.active), (1, 1));
    assert_eq!(snapshot.history[0].module_id, STRETCH);
    let applied = first_pixel(&workspace, document.generation);
    assert_ne!(applied, original, "the view shows the stretched image");
    workspace.undo().unwrap();
    assert_eq!(workspace.snapshot().active, 0);
    assert_eq!(first_pixel(&workspace, document.generation), original);
    workspace.redo().unwrap();
    assert_eq!(workspace.snapshot().active, 1);
    assert_eq!(first_pixel(&workspace, document.generation), applied);
    workspace.jump_to(0).unwrap();
    assert_eq!(workspace.snapshot().active, 0);
}

#[test]
fn the_live_preview_shows_the_shrunk_picture_until_it_ends() {
    let workspace = Workspace::new().unwrap();
    let document = workspace.open(&fits_file("preview.fits")).unwrap();
    workspace
        .start_preview(STRETCH, stretch_values(&workspace, 0.05), StepMask::none())
        .unwrap();
    wait_for("the preview", || {
        workspace.snapshot().preview.status == PreviewStatus::Ready
    });
    let snapshot = workspace.snapshot();
    assert!(snapshot.preview.has_picture);
    // The preview picture is what the view draws now, and the history is still empty.
    assert_eq!(snapshot.history.len(), 0);
    let during = first_pixel(&workspace, document.generation);
    workspace.cancel_preview();
    let after = first_pixel(&workspace, document.generation);
    assert_ne!(during, after);
}

/// 700 x 500, one channel: the even pixels are dark and the odd ones bright, so the median and MAD of every pixel (0.3, 0.2) are far
/// from those of a sample that takes every second pixel (0.1, 0): the picture shows which of the two the stretch came from.
fn striped_file(name: &str) -> PathBuf {
    let pixels = (0..700 * 500)
        .map(|index| if index % 2 == 0 { 0.1 } else { 0.5 })
        .collect();
    let image = ImageBuffer::new(700, 500, 1, pixels).unwrap();
    let path = temporary(name);
    FitsWriter.write(&image, &path).unwrap();
    path
}

/// The two leftmost pixels of the picture at 100 %.
fn two_pixels(workspace: &Workspace, generation: u64) -> Vec<u8> {
    workspace
        .render(&RenderRequestDto {
            generation,
            x0: 0.0,
            y0: 0.0,
            scale: 1.0,
            out_w: 2,
            out_h: 1,
            overlay: None,
        })
        .unwrap()
}

#[test]
fn the_live_preview_is_stretched_from_a_sample_and_the_applied_image_from_every_pixel() {
    let workspace = Workspace::new().unwrap();
    let document = workspace.open(&striped_file("striped.fits")).unwrap();
    workspace.set_auto_stretch(true);
    let exact = two_pixels(&workspace, document.generation);

    // Midtones 0.5 changes nothing, so the preview picture holds the same pixels: only the stretch can make the view differ.
    let identity = stretch_values(&workspace, 0.5);
    workspace
        .start_preview(STRETCH, identity.clone(), StepMask::none())
        .unwrap();
    wait_for("the preview", || {
        workspace.snapshot().preview.status == PreviewStatus::Ready
    });
    assert_ne!(
        two_pixels(&workspace, document.generation),
        exact,
        "the preview picture is stretched from its sample"
    );
    workspace.cancel_preview();
    assert_eq!(two_pixels(&workspace, document.generation), exact);

    // The applied image is stretched from all of its pixels, like the image before it.
    workspace
        .apply(STRETCH, identity, StepMask::none())
        .unwrap();
    assert_eq!(workspace.snapshot().history.len(), 1);
    assert_eq!(two_pixels(&workspace, document.generation), exact);
}

#[test]
fn a_request_for_an_older_image_is_refused() {
    let workspace = Workspace::new().unwrap();
    let first = workspace.open(&fits_file("first.fits")).unwrap();
    workspace.open(&fits_file("second.fits")).unwrap();
    let request = RenderRequestDto {
        generation: first.generation,
        x0: 0.0,
        y0: 0.0,
        scale: 1.0,
        out_w: 2,
        out_h: 2,
        overlay: None,
    };
    assert_eq!(
        workspace.render(&request).unwrap_err().0,
        "The image changed."
    );
}

#[test]
fn the_export_writes_a_16_bit_tiff_and_png_that_read_back() {
    let workspace = Workspace::new().unwrap();
    workspace.open(&fits_file("export.fits")).unwrap();
    workspace
        .apply(STRETCH, stretch_values(&workspace, 0.2), StepMask::none())
        .unwrap();
    let formats = ImageFormatRegistry::standard();
    for (kind, name) in [
        (ExportKind::Tiff16, "out.tif"),
        (ExportKind::Png16, "out.png"),
    ] {
        let path = temporary(name);
        workspace.export(&path, kind).unwrap();
        let read = formats.reader_for(&path).unwrap().read(&path).unwrap();
        assert_eq!(
            (read.width(), read.height(), read.channel_count()),
            (96, 64, 3),
            "{name}"
        );
    }
}

fn image_of(array: &Array) -> ImageBuffer {
    ImageBuffer::new(
        array.width,
        array.height,
        array.channels,
        array.data.clone(),
    )
    .unwrap()
}

/// Same file, same parameters, same exported picture as the Swift app (SIDEREA-232 tolerance of the case).
#[test]
fn the_exported_picture_matches_the_swift_core() {
    let set = ReferenceSet::small().expect("the small reference set");
    let module = stack_modules::builtin_registry().unwrap();
    for name in ["a", "b"] {
        let case = set
            .case(&format!("app.export.histogram-stretch.{name}"))
            .unwrap();
        let input = image_of(case.input("rgb"));
        let mut values =
            ParameterValues::from_defaults(module.module(STRETCH).unwrap().parameters());
        for id in ["shadows", "midtones", "highlights"] {
            let number = case.parameters[id].as_f64().unwrap();
            values.set(id, ParameterValue::Number(number));
        }
        let processed = module
            .module(STRETCH)
            .unwrap()
            .apply(&input, &values)
            .unwrap();
        let stretch = DisplayStretch::auto(&processed.channel_statistics(), true);
        let displayed = export_pixels(&processed, ExportKind::Tiff16, Some(&stretch)).unwrap();
        let actual = Array::planar(
            displayed.width(),
            displayed.height(),
            displayed.channel_count(),
            displayed.pixels().to_vec(),
        );
        case.assert_output("displayed", &actual);
    }
}

// MARK: Frame around the image (SIDEREA-249)

fn render_with_overlay(workspace: &Workspace, generation: u64, outside: bool) -> Vec<u8> {
    workspace
        .render(&RenderRequestDto {
            generation,
            x0: 0.0,
            y0: 0.0,
            scale: 1.0,
            out_w: 96,
            out_h: 64,
            overlay: Some(
                serde_json::from_value(serde_json::json!({
                    "red": 1.0, "green": 0.0, "blue": 0.0, "opacity": 0.5, "outside": outside
                }))
                .unwrap(),
            ),
        })
        .unwrap()
}

fn brush(mode: BrushMode) -> BrushDto {
    BrushDto {
        mode,
        size: 20.0,
        softness: 0.0,
        opacity: 1.0,
    }
}

#[test]
fn painting_makes_a_mask_with_its_own_undo_and_the_overlay_shows_it() {
    let workspace = Workspace::new().unwrap();
    let document = workspace.open(&fits_file("paint.fits")).unwrap();
    assert!(!workspace.snapshot().paint.has_mask);
    let plain = first_pixel(&workspace, document.generation);

    workspace.begin_stroke(brush(BrushMode::Paint), 10.0, 10.0);
    workspace.extend_stroke(30.0, 10.0);
    workspace.end_stroke();
    let paint = workspace.snapshot().paint;
    assert!(paint.has_mask && paint.can_undo && !paint.can_redo);
    assert_eq!(paint.undo_kind, Some("paint"));
    // The picture itself is not touched by the mask, only the overlay lays a tint over what the step would leave alone.
    assert_eq!(first_pixel(&workspace, document.generation), plain);
    let overlaid = render_with_overlay(&workspace, document.generation, false);
    assert_ne!(overlaid, plain);
    // Far from the stroke the pixel is protected (red tint on); under the stroke the step works, so it is untouched.
    let at =
        |pixels: &[u8], x: usize, y: usize| pixels[(y * 96 + x) * 4..(y * 96 + x) * 4 + 3].to_vec();
    assert_ne!(at(&overlaid, 80, 50), at(&plain, 80, 50));
    assert_eq!(at(&overlaid, 15, 10), at(&plain, 15, 10));
    // The outside kind turns it round.
    let outside = render_with_overlay(&workspace, document.generation, true);
    assert_eq!(at(&outside, 80, 50), at(&plain, 80, 50));
    assert_ne!(at(&outside, 15, 10), at(&plain, 15, 10));

    assert!(workspace.undo_paint());
    assert!(workspace.snapshot().paint.can_redo);
    assert_eq!(
        workspace.snapshot().history.len(),
        0,
        "a stroke is no history step"
    );
    assert!(workspace.redo_paint());
    workspace.clear_mask();
    assert_eq!(workspace.snapshot().paint.undo_kind, Some("clear"));
}

#[test]
fn a_step_through_the_painted_mask_changes_only_the_painted_part() {
    let workspace = Workspace::new().unwrap();
    workspace.open(&fits_file("masked.fits")).unwrap();
    // Paint the left part of the picture only.
    workspace.begin_stroke(brush(BrushMode::Paint), 0.0, 32.0);
    workspace.extend_stroke(20.0, 32.0);
    workspace.end_stroke();
    let before = workspace.session().current_image().unwrap();
    workspace
        .apply(
            STRETCH,
            stretch_values(&workspace, 0.1),
            StepMask::of_kind(stack_core::StepMaskKind::Painted),
        )
        .unwrap();
    let after = workspace.session().current_image().unwrap();
    let pixel = |image: &ImageBuffer, x: usize, y: usize| image.pixels()[y * image.width() + x];
    assert_ne!(pixel(&after, 2, 32), pixel(&before, 2, 32));
    assert_eq!(pixel(&after, 90, 32), pixel(&before, 90, 32));
    assert_eq!(
        workspace.snapshot().history[0].mask.kind(),
        stack_core::StepMaskKind::Painted
    );
}

#[test]
fn the_before_after_toggle_changes_the_picture_while_a_preview_is_on() {
    let workspace = Workspace::new().unwrap();
    let document = workspace.open(&fits_file("before.fits")).unwrap();
    workspace
        .start_preview(STRETCH, stretch_values(&workspace, 0.05), StepMask::none())
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while workspace.snapshot().preview.status != PreviewStatus::Ready {
        assert!(Instant::now() < deadline, "the preview never finished");
        std::thread::sleep(Duration::from_millis(5));
    }
    let after = first_pixel(&workspace, document.generation);
    workspace.set_shows_before(true);
    let before = first_pixel(&workspace, document.generation);
    assert_ne!(before, after);
    workspace.set_shows_before(false);
    assert_eq!(first_pixel(&workspace, document.generation), after);
}

#[test]
fn the_before_picture_of_the_split_view_is_the_image_while_a_preview_is_on_and_leaves_the_toggle_alone()
 {
    let workspace = Workspace::new().unwrap();
    let document = workspace.open(&fits_file("split.fits")).unwrap();
    let request = RenderRequestDto {
        generation: document.generation,
        x0: 0.0,
        y0: 0.0,
        scale: 1.0,
        out_w: 96,
        out_h: 64,
        overlay: None,
    };
    workspace
        .start_preview(STRETCH, stretch_values(&workspace, 0.05), StepMask::none())
        .unwrap();
    wait_for("the preview", || {
        workspace.snapshot().preview.status == PreviewStatus::Ready
    });
    let after = workspace.render(&request).unwrap();
    let before = workspace.render_before(&request).unwrap();
    assert_ne!(before, after);
    // It is the picture the toggle shows, and the toggle itself is not touched: the next `render` is still the after.
    assert!(!workspace.snapshot().shows_before);
    assert_eq!(workspace.render(&request).unwrap(), after);
    workspace.set_shows_before(true);
    assert_eq!(workspace.render(&request).unwrap(), before);
}

#[test]
fn copied_steps_are_pasted_onto_another_image_all_or_nothing() {
    let workspace = Workspace::new().unwrap();
    workspace.open(&fits_file("source.fits")).unwrap();
    workspace
        .apply(STRETCH, stretch_values(&workspace, 0.1), StepMask::none())
        .unwrap();
    workspace
        .apply(STRETCH, stretch_values(&workspace, 0.3), StepMask::none())
        .unwrap();
    let listed = workspace.copyable_steps();
    assert_eq!(listed.len(), 2);
    assert!(listed.iter().all(|step| step.copyable));
    assert_eq!(listed[1].position, 2);
    assert_eq!(workspace.copy_steps(&[2]), 1);
    assert_eq!(workspace.clipboard_len(), 1);

    workspace.open(&fits_file("target.fits")).unwrap();
    assert_eq!(workspace.snapshot().history.len(), 0);
    assert_eq!(workspace.paste_steps().unwrap().0, 1);
    let snapshot = workspace.snapshot();
    assert_eq!(snapshot.history.len(), 1);
    assert_eq!(snapshot.history[0].module_id, STRETCH);
    assert_eq!(
        snapshot.history[0].parameters.get("midtones"),
        Some(&ParameterValue::Number(0.3)),
        "the values travel with the step"
    );
}

#[test]
fn one_undo_takes_back_a_whole_paste_and_one_redo_puts_it_back() {
    let workspace = Workspace::new().unwrap();
    workspace.open(&fits_file("group-source.fits")).unwrap();
    workspace
        .apply(STRETCH, stretch_values(&workspace, 0.1), StepMask::none())
        .unwrap();
    workspace
        .apply(STRETCH, stretch_values(&workspace, 0.3), StepMask::none())
        .unwrap();
    assert_eq!(workspace.copy_steps(&[1, 2]), 2);

    workspace.open(&fits_file("group-target.fits")).unwrap();
    assert_eq!(workspace.paste_steps().unwrap().0, 2);
    assert_eq!(workspace.snapshot().active, 2);

    workspace.undo().unwrap();
    assert_eq!(workspace.snapshot().active, 0);
    workspace.redo().unwrap();
    assert_eq!(workspace.snapshot().active, 2);

    // A second paste is a group of its own: one undo takes back only that one.
    assert_eq!(workspace.paste_steps().unwrap().0, 2);
    workspace.undo().unwrap();
    assert_eq!(workspace.snapshot().active, 2);
}

#[test]
fn a_paste_with_a_step_that_fails_takes_the_earlier_steps_back() {
    let workspace = Workspace::new().unwrap();
    workspace.open(&fits_file("wide.fits")).unwrap();
    workspace
        .apply(STRETCH, stretch_values(&workspace, 0.1), StepMask::none())
        .unwrap();
    let mut margins = ParameterValues::new();
    for (id, value) in [
        ("top", 0.0),
        ("bottom", 0.0),
        ("left", 50.0),
        ("right", 0.0),
    ] {
        margins.set(id, ParameterValue::Number(value));
    }
    workspace
        .apply("builtin.crop", margins, StepMask::none())
        .unwrap();
    assert_eq!(workspace.copy_steps(&[1, 2]), 2);

    // The target is 40 pixels wide: the crop of 50 pixels from the left fails after the stretch was applied.
    let narrow = ImageBuffer::new(40, 40, 1, vec![0.2; 1600]).unwrap();
    let path = temporary("narrow.fits");
    FitsWriter.write(&narrow, &path).unwrap();
    workspace.open(&path).unwrap();
    let error = workspace.paste_steps().unwrap_err();
    assert!(
        error.0.contains("Crop"),
        "the message names the step: {}",
        error.0
    );
    let snapshot = workspace.snapshot();
    assert_eq!(snapshot.active, 0, "the stretch was taken back as well");
    assert!(snapshot.can_redo, "the taken-back step stays to be redone");
}

#[test]
fn pasting_without_copied_steps_says_so() {
    let workspace = Workspace::new().unwrap();
    workspace.open(&fits_file("nothing.fits")).unwrap();
    assert_eq!(
        workspace.paste_steps().unwrap_err().0,
        "No steps are copied."
    );
}

#[test]
fn the_histogram_comes_in_columns_per_channel() {
    let workspace = Workspace::new().unwrap();
    assert!(workspace.histogram(100, false).is_none());
    workspace.open(&fits_file("histogram.fits")).unwrap();
    let histogram = workspace.histogram(100, false).unwrap();
    assert_eq!(histogram.channels.len(), 3);
    assert!(
        histogram
            .channels
            .iter()
            .all(|channel| channel.len() == 100)
    );
    let total: f64 = histogram.channels[0].iter().sum();
    assert_eq!(total, 96.0 * 64.0, "every pixel is in one column");
}

#[test]
fn the_header_lists_the_cards_of_the_file_in_order() {
    let workspace = Workspace::new().unwrap();
    assert!(workspace.header().is_err());
    workspace.open(&fits_file("header.fits")).unwrap();
    let header = workspace.header().unwrap();
    assert_eq!(header.name, "header.fits");
    assert_eq!(header.format, "FITS");
    assert_eq!(header.cards[0].keyword, "SIMPLE");
}

#[test]
fn a_spectral_curve_is_imported_from_a_csv_file() {
    let workspace = Workspace::new().unwrap();
    let path = temporary("curve.csv");
    std::fs::write(&path, "wavelength,value\n400,0.1\n500,0.9\n600,0.2\n").unwrap();
    let value = workspace.import_spectral_curve(&path).unwrap();
    let json = serde_json::to_value(&value).unwrap();
    assert_eq!(json["spectralCurve"]["name"], "curve");
    assert_eq!(
        json["spectralCurve"]["samples"].as_array().unwrap().len(),
        3
    );
    std::fs::write(&path, "400,0.1\n").unwrap();
    assert!(workspace.import_spectral_curve(&path).is_err());
}

#[cfg(unix)]
#[test]
fn the_usage_reports_memory_at_once_and_the_load_from_the_second_reading() {
    let workspace = Workspace::new().unwrap();
    let first = workspace.usage();
    assert!(
        first.memory_bytes.unwrap() > 1_000_000,
        "a running process holds some memory"
    );
    assert!(
        first.cpu_percent.is_none(),
        "one reading has no time between"
    );
    assert!(first.cores >= 1);
    std::thread::sleep(Duration::from_millis(150));
    let second = workspace.usage();
    assert!(second.cpu_percent.is_some());
}

#[test]
fn the_automatic_pivot_comes_from_the_open_image() {
    let workspace = Workspace::new().unwrap();
    assert!(workspace.auto_curve_pivot().is_none());
    workspace.open(&fits_file("pivot.fits")).unwrap();
    let pivot = workspace.auto_curve_pivot().unwrap();
    assert!((0.02..=0.9).contains(&pivot));
}
