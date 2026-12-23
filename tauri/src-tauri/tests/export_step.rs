//! The Export step without a window (SIDEREA-259): options and presets, the size estimate, names and the question before a file is
//! replaced, the overlay burned into the file only, its presets and the logo pictures, and the frame report as PDF and CSV. Everything
//! lives in temp folders with small synthetic images.

mod analyze_support;

use std::sync::Arc;

use analyze_support::TempDir;
use serde_json::{Value, json};
use stack_app_lib::export_step::state::{
    Conflict, ExportState, FormatDto, ImageSource, OptionsDto, Source, Written,
};
use stack_app_lib::workspace::DisplaySettings;
use stack_core::{ImageBuffer, ImageMetadata};

/// The image of the active window; its display state is the stretch the files "as displayed" take (auto-stretch on, linked channels).
struct Fixed(Option<Arc<ImageBuffer>>);

const STRETCHED: DisplaySettings = DisplaySettings {
    auto_stretch: true,
    linked_channels: true,
};

impl ImageSource for Fixed {
    fn current(&self) -> Option<Source> {
        self.0.as_ref().map(|image| Source {
            image: Arc::clone(image),
            title: Some("M31 stack.fits".to_string()),
            display: STRETCHED,
        })
    }
}

/// The same image in a window with another display state.
struct Displayed(Arc<ImageBuffer>, DisplaySettings);

impl ImageSource for Displayed {
    fn current(&self) -> Option<Source> {
        Some(Source {
            image: Arc::clone(&self.0),
            title: None,
            display: self.1,
        })
    }
}

/// A 64 x 48 gradient with a header that fills the placeholders.
fn image() -> Arc<ImageBuffer> {
    let mut pixels = ImageBuffer::filled(64, 48, 1, 0.1).expect("an image");
    for (index, value) in pixels.pixels_mut().iter_mut().enumerate() {
        *value = (index % 64) as f32 / 64.0;
    }
    Arc::new(pixels.with_metadata(ImageMetadata {
        object_name: Some("M31".to_string()),
        exposure_time: Some(300.0),
        ..ImageMetadata::default()
    }))
}

fn state(root: &TempDir) -> ExportState {
    ExportState::new(Arc::new(Fixed(Some(image()))), None, root.join("presets"))
}

fn jpeg() -> OptionsDto {
    OptionsDto::share()
}

/// 64 x 48 in three channels whose backgrounds differ, so a linked stretch gives another picture than one curve per channel.
fn color_image() -> Arc<ImageBuffer> {
    let mut image = ImageBuffer::filled(64, 48, 3, 0.1).expect("an image");
    let plane = 64 * 48;
    for (index, value) in image.pixels_mut().iter_mut().enumerate() {
        let (channel, offset) = (index / plane, index % plane);
        *value = 0.02 + 0.06 * channel as f32 + 0.3 * (offset % 64) as f32 / 64.0;
    }
    Arc::new(image)
}

/// What the Export step writes and previews as displayed for an image in a window with the given display state.
fn written_and_previewed(display: DisplaySettings, name: &str) -> (Vec<u8>, Vec<u8>) {
    let root = TempDir::new();
    let state = ExportState::new(
        Arc::new(Displayed(color_image(), display)),
        None,
        root.join("presets"),
    );
    let folder = root.join("out");
    let Written::Done { path } = state.write(&jpeg(), name, &folder, None).unwrap() else {
        panic!("the file was not written")
    };
    (
        std::fs::read(path).unwrap(),
        state.preview(&jpeg()).unwrap().rgba,
    )
}

#[test]
fn as_displayed_takes_over_auto_stretch_and_linked_channels_of_the_window() {
    let on = |auto_stretch, linked_channels| DisplaySettings {
        auto_stretch,
        linked_channels,
    };
    let linked = written_and_previewed(on(true, true), "linked");
    let separate = written_and_previewed(on(true, false), "separate");
    let linear = written_and_previewed(on(false, true), "linear");

    assert_ne!(
        linked.0, separate.0,
        "the file takes the channels as the window links them"
    );
    assert_ne!(linked.1, separate.1, "and so does the preview");
    assert_ne!(
        linked.0, linear.0,
        "with auto-stretch off the file holds the linear values"
    );
    assert_ne!(linked.1, linear.1);
    // Without a stretch the channels are not linked or separated at all.
    assert_eq!(
        linear,
        written_and_previewed(on(false, false), "linear-again")
    );
}

#[test]
fn the_step_starts_with_the_share_preset_and_names_the_others() {
    let options = OptionsDto::share();
    assert_eq!(options.format, FormatDto::Jpeg8);
    assert_eq!(
        (
            options.long_edge,
            options.jpeg_quality,
            options.as_displayed
        ),
        (Some(2048), 90, true)
    );
    assert_eq!(options.preset(), Some("share"));
    assert_eq!(
        OptionsDto::of_preset("archive").unwrap().format,
        FormatDto::Fits32
    );
    assert!(!OptionsDto::of_preset("archive").unwrap().as_displayed);
    assert_eq!(
        OptionsDto::of_preset("print").unwrap().format,
        FormatDto::Tiff16
    );
    let custom = OptionsDto {
        long_edge: Some(1000),
        ..options
    };
    assert_eq!(custom.preset(), None);
    // The stretch follows the format's default only while it was the old format's default.
    let to_fits = options.changing_format(FormatDto::Fits32);
    assert!(!to_fits.as_displayed);
    let chosen = OptionsDto {
        format: FormatDto::Fits32,
        as_displayed: true,
        ..options
    };
    assert!(
        chosen.changing_format(FormatDto::Tiff32).as_displayed,
        "a choice against the default stays"
    );
    // A custom size is brought into the range.
    let tiny = OptionsDto {
        long_edge: Some(3),
        ..options
    };
    assert_eq!(
        tiny.settings().size,
        stack_io::export::ExportSize::LongEdge(16)
    );
}

#[test]
fn the_overview_names_the_file_and_estimates_its_size() {
    let root = TempDir::new();
    let state = state(&root);
    let overview = state.overview(&OptionsDto::of_preset("archive").unwrap());
    assert!(overview.has_image);
    assert_eq!(overview.default_name, "M31 stack");
    assert_eq!(
        (overview.width, overview.height, overview.channels),
        (64, 48, 1)
    );
    assert!(overview.is_exact, "FITS is known to the byte");
    assert!(overview.bytes >= 64 * 48 * 4);
    let jpeg = state.overview(&jpeg());
    assert!(!jpeg.is_exact && jpeg.is_lossy && jpeg.supports_overlay);
    // The image is not longer than 2048: the size stays.
    assert_eq!((jpeg.out_width, jpeg.out_height), (64, 48));
    let shrunk = state.overview(&OptionsDto {
        long_edge: Some(32),
        ..jpeg_options()
    });
    assert_eq!((shrunk.out_width, shrunk.out_height), (32, 24));
}

fn jpeg_options() -> OptionsDto {
    OptionsDto::share()
}

#[test]
fn an_existing_file_is_never_replaced_without_the_answer() {
    let root = TempDir::new();
    let state = state(&root);
    let folder = root.join("out");
    let first = state.write(&jpeg(), "M31", &folder, None).unwrap();
    let Written::Done { path } = first else {
        panic!("{first:?}")
    };
    assert!(path.ends_with("M31.jpg"));
    let original = std::fs::read(&path).unwrap();
    // Without an answer nothing is written.
    std::fs::write(&path, b"keep me").unwrap();
    let asked = state.write(&jpeg(), "M31", &folder, None).unwrap();
    assert_eq!(asked, Written::Exists { path: path.clone() });
    assert_eq!(std::fs::read(&path).unwrap(), b"keep me");
    let plan = state.plan(&jpeg(), "M31", &folder, false);
    assert!(plan.exists);
    // Keep Both writes next to it.
    let both = state
        .write(&jpeg(), "M31", &folder, Some(Conflict::KeepBoth))
        .unwrap();
    let Written::Done { path: second } = both else {
        panic!("{both:?}")
    };
    assert!(second.ends_with("M31 2.jpg"), "{second}");
    assert_eq!(std::fs::read(&path).unwrap(), b"keep me");
    assert_ne!(std::fs::read(&second).unwrap(), b"keep me");
    // Replace writes over it.
    state
        .write(&jpeg(), "M31", &folder, Some(Conflict::Replace))
        .unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), original);
}

#[test]
fn a_name_is_made_safe_and_keeps_one_extension() {
    let root = TempDir::new();
    let state = state(&root);
    let folder = root.join("out");
    let plan = state.plan(&jpeg(), "a/b:c.jpg", &folder, false);
    assert!(
        plan.file_name.ends_with(".jpg") && !plan.file_name.ends_with(".jpg.jpg"),
        "{}",
        plan.file_name
    );
    assert!(!plan.file_name.contains('/') && !plan.file_name.contains(':'));
}

fn text_overlay(text: &str) -> Value {
    json!({
        "version": 1,
        "blocks": [{
            "id": "11111111-1111-1111-1111-111111111111",
            "placement": {"anchor": "bottomLeading", "reference": "image", "marginX": 2.0, "marginY": 2.0, "size": 8.0},
            "content": {"text": {"_0": overlay_text(text)}}
        }]
    })
}

fn overlay_text(text: &str) -> Value {
    serde_json::to_value(stack_io::export::overlay::OverlayText::with_text(text)).unwrap()
}

#[test]
fn the_overlay_is_burned_into_the_picture_formats_only() {
    let root = TempDir::new();
    let state = state(&root);
    let folder = root.join("out");
    state.set_overlay(text_overlay("{Objekt}")).unwrap();
    state.set_overlay_enabled(true);
    let with = state.write(&jpeg(), "with", &folder, None).unwrap();
    state.set_overlay_enabled(false);
    let without = state.write(&jpeg(), "without", &folder, None).unwrap();
    let (Written::Done { path: with }, Written::Done { path: without }) = (with, without) else {
        panic!()
    };
    assert_ne!(
        std::fs::read(with).unwrap(),
        std::fs::read(without).unwrap(),
        "the text changes the pixels"
    );
    // A data format never takes it: the FITS is the same with the overlay on.
    let archive = OptionsDto::of_preset("archive").unwrap();
    state.set_overlay_enabled(true);
    let on = state.write(&archive, "data-on", &folder, None).unwrap();
    state.set_overlay_enabled(false);
    let off = state.write(&archive, "data-off", &folder, None).unwrap();
    let (Written::Done { path: on }, Written::Done { path: off }) = (on, off) else {
        panic!()
    };
    assert_eq!(std::fs::read(on).unwrap(), std::fs::read(off).unwrap());
    assert!(!state.overview(&archive).supports_overlay);
}

#[test]
fn a_border_makes_the_file_larger_and_the_preview_shows_the_overlay() {
    let root = TempDir::new();
    let state = state(&root);
    let mut overlay = text_overlay("{Objekt}");
    overlay["border"] = json!({
        "color": {"red": 1.0, "green": 1.0, "blue": 1.0, "alpha": 1.0},
        "top": 10.0, "leading": 10.0, "bottom": 10.0, "trailing": 10.0
    });
    state.set_overlay(overlay).unwrap();
    state.set_overlay_enabled(true);
    let overview = state.overview(&jpeg());
    assert!(
        overview.out_width > 64 && overview.out_height > 48,
        "{overview:?}"
    );
    let preview = state.preview(&jpeg()).unwrap();
    assert_eq!(
        preview.header[..2],
        [overview.out_width as u32, overview.out_height as u32]
    );
    assert_eq!(
        preview.rgba.len(),
        overview.out_width * overview.out_height * 4
    );
    state.set_overlay_enabled(false);
    let plain = state.preview(&jpeg()).unwrap();
    assert_eq!(plain.header[..2], [64, 48]);
}

#[test]
fn the_preview_tells_where_the_blocks_lie_on_its_picture() {
    let root = TempDir::new();
    let state = state(&root);
    assert!(state.layout().is_none(), "no preview yet");
    state.set_overlay(text_overlay("{Objekt}")).unwrap();
    state.set_overlay_enabled(true);
    let mut overlay = state.overlay().overlay;
    overlay["border"] = json!({
        "color": {"red": 0.0, "green": 0.0, "blue": 0.0, "alpha": 1.0},
        "top": 10.0, "leading": 10.0, "bottom": 10.0, "trailing": 10.0
    });
    state.set_overlay(overlay).unwrap();
    let preview = state.preview(&jpeg()).unwrap();
    let layout = state.layout().expect("a layout for the picture");
    assert_eq!(
        [layout.canvas_width as u32, layout.canvas_height as u32],
        preview.header[..2]
    );
    // The picture lies inside the border, the block inside the picture.
    assert!(layout.image.x > 0.0 && layout.image.y > 0.0, "{layout:?}");
    let frame = &layout.frames[0];
    assert_eq!(frame.id, "11111111-1111-1111-1111-111111111111");
    assert!(frame.rect.x >= layout.image.x && frame.rect.y >= layout.image.y);
    state.set_overlay_enabled(false);
    state.preview(&jpeg()).unwrap();
    assert!(state.layout().is_none(), "no overlay, no blocks");
}

#[test]
fn a_data_format_never_shows_or_estimates_the_overlay() {
    let root = TempDir::new();
    let state = state(&root);
    let mut overlay = text_overlay("{Objekt}");
    overlay["border"] = json!({
        "color": {"red": 1.0, "green": 1.0, "blue": 1.0, "alpha": 1.0},
        "top": 10.0, "leading": 10.0, "bottom": 10.0, "trailing": 10.0
    });
    state.set_overlay(overlay).unwrap();
    state.set_overlay_enabled(true);
    let archive = OptionsDto::of_preset("archive").unwrap();
    assert!(!state.overview(&archive).supports_overlay);
    let overview = state.overview(&archive);
    assert_eq!((overview.out_width, overview.out_height), (64, 48));
    let preview = state.preview(&archive).unwrap();
    assert_eq!(preview.header[..2], [64, 48]);
}

#[test]
fn a_preset_is_saved_applied_and_told_apart_from_the_overlay() {
    let root = TempDir::new();
    let state = state(&root);
    state.set_overlay(text_overlay("Hello")).unwrap();
    state.save_preset("Mine").unwrap();
    let saved = state.overlay();
    let mine = saved
        .presets
        .iter()
        .find(|preset| preset.name == "Mine")
        .expect("the saved preset");
    assert!(!mine.is_bundled);
    assert_eq!(saved.preset_id.as_deref(), Some(mine.id.as_str()));
    assert!(!saved.is_modified);
    // Editing the overlay makes it differ from its preset.
    state.set_overlay(text_overlay("Changed")).unwrap();
    assert!(state.overlay().is_modified);
    // Update writes it into the preset; applying another preset and this one again gives it back.
    state.update_preset().unwrap();
    assert!(!state.overlay().is_modified);
    state.detach_preset();
    assert_eq!(state.overlay().preset_id, None);
    state.apply_preset(&mine.id).unwrap();
    assert!(
        state.overlay().enabled,
        "applying a preset switches the overlay on"
    );
    // A name that is taken is refused, also against the bundled presets.
    assert!(state.save_preset("Mine").is_err());
    let bundled = saved
        .presets
        .iter()
        .find(|preset| preset.is_bundled)
        .expect("a bundled preset");
    assert!(state.save_preset(&bundled.name).is_err());
    state.delete_preset(&mine.id).unwrap();
    assert!(
        state
            .overlay()
            .presets
            .iter()
            .all(|preset| preset.name != "Mine")
    );
}

#[test]
fn a_logo_keeps_its_picture_out_of_the_window_and_in_the_file() {
    let root = TempDir::new();
    let state = state(&root);
    let logo_file = root.join("logo.png");
    // A 4 x 4 picture written as a PNG.
    let logo = ImageBuffer::filled(4, 4, 3, 0.5).unwrap();
    let png = stack_io::export::ExportSettings::of(stack_io::export::ExportFormat::Png16);
    stack_io::export::ExportWriter
        .write(&logo, &png, &logo_file)
        .unwrap();
    let block = state.logo_block(&logo_file).unwrap();
    let image_data = &block["content"]["logo"]["_0"];
    assert!(
        image_data.get("imageData").is_none(),
        "the window never gets the picture"
    );
    assert!(image_data["imageBytes"].as_u64().unwrap() > 0);
    // The window adds the block to its copy and sends it back without the picture.
    let mut overlay = json!({"version": 1, "blocks": []});
    overlay["blocks"].as_array_mut().unwrap().push(block);
    state.set_overlay(overlay).unwrap();
    state.set_overlay_enabled(true);
    let shown = state.overlay();
    assert!(
        shown.overlay["blocks"][0]["content"]["logo"]["_0"]
            .get("imageData")
            .is_none()
    );
    // The picture is in the file: the exported pixels differ from the same export without the overlay.
    let folder = root.join("out");
    let with = state.write(&jpeg(), "with", &folder, None).unwrap();
    state.set_overlay_enabled(false);
    let without = state.write(&jpeg(), "without", &folder, None).unwrap();
    let (Written::Done { path: with }, Written::Done { path: without }) = (with, without) else {
        panic!()
    };
    assert_ne!(
        std::fs::read(with).unwrap(),
        std::fs::read(without).unwrap()
    );
}

#[test]
fn a_logo_block_without_a_picture_is_refused() {
    let root = TempDir::new();
    let state = state(&root);
    let overlay = json!({"version": 1, "blocks": [{
        "id": "22222222-2222-2222-2222-222222222222",
        "placement": {"anchor": "bottomLeading", "reference": "image", "marginX": 2.0, "marginY": 2.0, "size": 8.0},
        "content": {"logo": {"_0": {"aspectRatio": 1.0, "opacity": 1.0}}}
    }]});
    assert!(state.set_overlay(overlay).is_err());
}

#[test]
fn without_an_image_there_is_nothing_to_write() {
    let root = TempDir::new();
    let state = ExportState::new(Arc::new(Fixed(None)), None, root.join("presets"));
    assert!(!state.overview(&jpeg()).has_image);
    assert!(state.write(&jpeg(), "x", &root.join("out"), None).is_err());
    assert!(state.preview(&jpeg()).is_err());
}

// MARK: The options are remembered

struct Memory(std::sync::Mutex<Option<Value>>);

impl stack_app_lib::export_step::state::OptionsMemory for Memory {
    fn load(&self) -> Option<Value> {
        self.0.lock().unwrap().clone()
    }
    fn save(&self, stored: Value) {
        *self.0.lock().unwrap() = Some(stored);
    }
}

fn remembering(root: &TempDir, memory: &Arc<Memory>) -> ExportState {
    state(root).with_memory(Arc::clone(memory) as Arc<dyn stack_app_lib::export_step::state::OptionsMemory>)
}

#[test]
fn the_options_used_last_come_back_in_the_swift_format() {
    let root = TempDir::new();
    let memory = Arc::new(Memory(std::sync::Mutex::new(None)));
    let first = remembering(&root, &memory);
    assert_eq!(
        first.options(),
        OptionsDto::share(),
        "nothing stored: Share"
    );
    let options = OptionsDto::of_preset("archive").unwrap();
    first.set_options(OptionsDto {
        long_edge: Some(3000),
        ..options.changing_format(FormatDto::Png16)
    });
    assert_eq!(
        memory.load_for_test(),
        Some(json!({
            "format": "png16", "stretch": "asDisplayed", "size": {"longEdge": {"_0": 3000}}, "jpegQuality": 90
        }))
    );
    let second = remembering(&root, &memory);
    assert_eq!(second.options().format, FormatDto::Png16);
    assert_eq!(second.options().long_edge, Some(3000));
}

#[test]
fn unreadable_stored_options_start_with_share() {
    let root = TempDir::new();
    for broken in [
        json!({"format": "bmp"}),
        json!({"format": "jpeg8", "stretch": "asDisplayed", "size": {"longEdge": {"_0": "big"}}, "jpegQuality": 90}),
        json!("text"),
    ] {
        let memory = Arc::new(Memory(std::sync::Mutex::new(Some(broken))));
        assert_eq!(remembering(&root, &memory).options(), OptionsDto::share());
    }
    let original = json!({"format": "fits32", "stretch": "linear", "size": {"original": {}}, "jpegQuality": 90});
    let memory = Arc::new(Memory(std::sync::Mutex::new(Some(original))));
    assert_eq!(remembering(&root, &memory).options().long_edge, None);
}

impl Memory {
    fn load_for_test(&self) -> Option<Value> {
        self.0.lock().unwrap().clone()
    }
}
