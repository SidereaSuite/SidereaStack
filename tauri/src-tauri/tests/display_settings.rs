//! The display settings of an image window (SIDEREA-268): auto-stretch and linked channels per window, the settings that decide how a new
//! window starts, the live preview size, and the export "as displayed" that takes the display state over.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde_json::json;
use stack_app_lib::documents::{Documents, LinkedViewDto, WindowViewDto, parse_id};
use stack_app_lib::settings::Settings;
use stack_app_lib::workspace::{
    DEFAULT_PREVIEW_MAX_DIMENSION, DisplaySettings, ExportKind, RenderRequestDto, Workspace,
};
use stack_core::{DisplayStretch, ImageBuffer, ParameterValue, ParameterValues, StepMask};
use stack_io::{FitsWriter, ImageFormatRegistry, ImageWriter};
use stack_session::PreviewStatus;

const STRETCH: &str = "builtin.histogram-stretch";

fn temporary(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("siderea-display-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    folder.join(name)
}

/// A small RGB image with a dark background that differs per channel, so a stretch that is linked looks different from one that is not.
fn fits_file(name: &str) -> PathBuf {
    let (width, height) = (96_usize, 64_usize);
    let mut pixels = Vec::new();
    for channel in 0..3 {
        for y in 0..height {
            for x in 0..width {
                pixels.push(
                    0.02 + 0.3 * (x as f32 / width as f32)
                        + 0.01 * (y as f32 / height as f32)
                        + 0.05 * channel as f32,
                );
            }
        }
    }
    let image = ImageBuffer::new(width, height, 3, pixels).unwrap();
    let path = temporary(name);
    FitsWriter.write(&image, &path).unwrap();
    path
}

fn wait_for(what: &str, condition: impl Fn() -> bool) {
    let until = Instant::now() + Duration::from_secs(10);
    while !condition() {
        assert!(Instant::now() < until, "timeout waiting for {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The whole picture at 100 %, as the view draws it.
fn picture(workspace: &Workspace, generation: u64) -> Vec<u8> {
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

fn brightness(rgba: &[u8]) -> f64 {
    rgba.iter().map(|byte| f64::from(*byte)).sum::<f64>() / rgba.len() as f64
}

fn stretch_values(workspace: &Workspace, midtones: f64) -> ParameterValues {
    let info = workspace.modules().unwrap();
    let module = info
        .as_array()
        .unwrap()
        .iter()
        .find(|module| module["id"] == STRETCH)
        .unwrap();
    assert!(module["parameters"].as_array().unwrap().len() > 3);
    let mut values: ParameterValues = serde_json::from_value(json!({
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

#[test]
fn a_window_starts_unstretched_with_linked_channels_like_the_swift_default() {
    let workspace = Workspace::new().unwrap();
    assert_eq!(
        workspace.display(),
        DisplaySettings {
            auto_stretch: false,
            linked_channels: true
        }
    );
    let document = workspace.open(&fits_file("start.fits")).unwrap();
    assert!(!document.auto_stretch);
    assert!(document.linked_channels);
    // The first picture is the linear one: what a stretch makes of the dark image is brighter.
    let first = picture(&workspace, document.generation);
    workspace.set_auto_stretch(true);
    assert!(brightness(&picture(&workspace, document.generation)) > brightness(&first));
}

#[test]
fn auto_stretch_is_switched_on_and_off_per_window() {
    let workspace = Workspace::new().unwrap();
    let document = workspace.open(&fits_file("auto.fits")).unwrap();
    let plain = picture(&workspace, document.generation);

    workspace.set_auto_stretch(true);
    let stretched = picture(&workspace, document.generation);
    assert_ne!(stretched, plain, "the stretch changes the picture");
    assert!(
        brightness(&stretched) > brightness(&plain),
        "a stretch of a dark image brightens it"
    );

    workspace.set_auto_stretch(false);
    assert_eq!(picture(&workspace, document.generation), plain);
}

#[test]
fn the_channels_are_linked_or_stretched_one_by_one() {
    let workspace = Workspace::new().unwrap();
    let document = workspace.open(&fits_file("linked.fits")).unwrap();
    workspace.set_auto_stretch(true);
    let linked = picture(&workspace, document.generation);

    workspace.set_linked_channels(false);
    let separate = picture(&workspace, document.generation);
    assert_ne!(separate, linked, "each channel gets its own curve");

    // Without a stretch there is no curve to link: the switch changes nothing on screen.
    workspace.set_auto_stretch(false);
    let off = picture(&workspace, document.generation);
    workspace.set_linked_channels(true);
    assert_eq!(picture(&workspace, document.generation), off);
}

#[test]
fn the_live_preview_picture_follows_the_display_state_too() {
    let workspace = Workspace::new().unwrap();
    let document = workspace.open(&fits_file("preview-display.fits")).unwrap();
    workspace
        .start_preview(STRETCH, stretch_values(&workspace, 0.5), StepMask::none())
        .unwrap();
    wait_for("the preview", || {
        workspace.snapshot().preview.status == PreviewStatus::Ready
    });
    let plain = picture(&workspace, document.generation);
    workspace.set_auto_stretch(true);
    assert!(brightness(&picture(&workspace, document.generation)) > brightness(&plain));
    workspace.cancel_preview();
}

#[test]
fn the_display_stretch_of_an_export_is_the_one_of_the_window() {
    let workspace = Workspace::new().unwrap();
    workspace.open(&fits_file("export-display.fits")).unwrap();
    let image = workspace.current_image().unwrap();
    let statistics = image.channel_statistics();

    assert_eq!(workspace.display_stretch(), None, "auto-stretch is off");
    workspace.set_auto_stretch(true);
    assert_eq!(
        workspace.display_stretch(),
        Some(DisplayStretch::auto(&statistics, true))
    );
    workspace.set_linked_channels(false);
    assert_eq!(
        workspace.display_stretch(),
        Some(DisplayStretch::auto(&statistics, false))
    );
}

#[test]
fn the_exported_file_is_as_stretched_as_the_window() {
    let workspace = Workspace::new().unwrap();
    workspace.open(&fits_file("export-file.fits")).unwrap();
    let formats = ImageFormatRegistry::standard();
    let mut means = Vec::new();
    for (auto, name) in [(false, "plain.tif"), (true, "stretched.tif")] {
        workspace.set_auto_stretch(auto);
        let path = temporary(name);
        workspace.export(&path, ExportKind::Tiff16).unwrap();
        let read = formats.reader_for(&path).unwrap().read(&path).unwrap();
        means.push(read.pixels().iter().sum::<f32>() / read.pixels().len() as f32);
    }
    assert!(
        means[1] > means[0] + 0.01,
        "as displayed bakes the stretch in only while it is on: {means:?}"
    );
}

#[test]
fn the_preview_runs_on_a_picture_of_the_size_the_workspace_has() {
    let workspace = Workspace::new().unwrap();
    assert_eq!(
        workspace.preview_max_dimension(),
        DEFAULT_PREVIEW_MAX_DIMENSION
    );
    assert_eq!(DEFAULT_PREVIEW_MAX_DIMENSION, 2048);
    workspace.open(&fits_file("size.fits")).unwrap();
    let long_side = |workspace: &Workspace| {
        workspace
            .start_preview(STRETCH, stretch_values(workspace, 0.4), StepMask::none())
            .unwrap();
        wait_for("the preview", || {
            workspace.snapshot().preview.status == PreviewStatus::Ready
        });
        let picture = workspace.session().displayed_preview_image().unwrap();
        workspace.cancel_preview();
        picture.width().max(picture.height())
    };
    assert_eq!(
        long_side(&workspace),
        96,
        "an image below the size is not shrunk"
    );

    workspace.set_preview_max_dimension(32);
    assert_eq!(long_side(&workspace), 32);
}

// MARK: The settings arrive in the windows

fn settings(value: serde_json::Value) -> Settings {
    Settings::from_json(&value)
}

#[test]
fn the_settings_decide_how_a_new_window_starts() {
    let documents = Documents::new().unwrap();
    documents.apply_settings(&settings(json!({
        "autoStretchOnOpen": true, "linkChannelsOnOpen": false, "livePreviewMaxDimension": 1024,
    })));
    let opened = documents.open(&fits_file("settings-a.fits")).unwrap();
    assert!(opened.document.auto_stretch);
    assert!(!opened.document.linked_channels);
    let workspace = documents.workspace(parse_id(&opened.id).unwrap()).unwrap();
    assert_eq!(
        workspace.display(),
        DisplaySettings {
            auto_stretch: true,
            linked_channels: false
        }
    );
    assert_eq!(workspace.preview_max_dimension(), 1024);

    // A window that is open keeps what it shows; only the preview size follows the setting at once (Swift reads it with every preview).
    documents.apply_settings(&settings(json!({
        "autoStretchOnOpen": false, "linkChannelsOnOpen": true, "livePreviewMaxDimension": 4096,
    })));
    assert!(workspace.display().auto_stretch);
    assert!(!workspace.display().linked_channels);
    assert_eq!(workspace.preview_max_dimension(), 4096);
    let second = documents.open(&fits_file("settings-b.fits")).unwrap();
    assert!(!second.document.auto_stretch);
    assert!(second.document.linked_channels);
}

#[test]
fn the_default_settings_give_the_swift_defaults() {
    let documents = Documents::new().unwrap();
    documents.apply_settings(&Settings::default());
    let opened = documents.open(&fits_file("settings-default.fits")).unwrap();
    assert!(!opened.document.auto_stretch);
    assert!(opened.document.linked_channels);
    let workspace = documents.workspace(parse_id(&opened.id).unwrap()).unwrap();
    assert_eq!(workspace.preview_max_dimension(), 2048);
}

#[test]
fn auto_stretch_follows_the_windows_of_a_linked_compare_group() {
    let documents = Documents::new().unwrap();
    let ids: Vec<String> = ["group-a.fits", "group-b.fits", "group-c.fits"]
        .iter()
        .map(|name| documents.open(&fits_file(name)).unwrap().id)
        .collect();
    let view = LinkedViewDto {
        view: WindowViewDto {
            magnification: 1.0,
            is_fit: false,
            center_x: 0.5,
            center_y: 0.5,
        },
    };
    documents.compare_form(&ids[0..2], view).unwrap();

    // A window outside the group changes alone.
    assert_eq!(
        documents.set_auto_stretch(&ids[2], true).unwrap(),
        vec![ids[2].clone()]
    );
    assert!(
        !documents
            .workspace(parse_id(&ids[0]).unwrap())
            .unwrap()
            .display()
            .auto_stretch
    );

    // A window of a linked group takes the others with it, so the images stay on one scale.
    let mut changed = documents.set_auto_stretch(&ids[0], true).unwrap();
    changed.sort();
    let mut expected = ids[0..2].to_vec();
    expected.sort();
    assert_eq!(changed, expected);
    for id in &ids[0..2] {
        assert!(
            documents
                .workspace(parse_id(id).unwrap())
                .unwrap()
                .display()
                .auto_stretch,
            "{id}"
        );
    }

    // Unlinked, the windows of the group are free again.
    documents.compare_unlink(&ids[0]).unwrap();
    assert_eq!(
        documents.set_auto_stretch(&ids[0], false).unwrap(),
        vec![ids[0].clone()]
    );
    assert!(
        documents
            .workspace(parse_id(&ids[1]).unwrap())
            .unwrap()
            .display()
            .auto_stretch
    );
}
