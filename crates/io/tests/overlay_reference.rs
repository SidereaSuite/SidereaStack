//! Comparison with the Swift core (SIDEREA-232, SIDEREA-254): the `stacking.overlay.*` cases written by `OverlayCases.swift`. The
//! layout, the placeholders, the presets, the stored JSON and the blending must give what Swift gives; the pixels of the text are
//! not compared (Core Text cannot match a pure Rust rasterizer, see `overlay_compare.rs`), the compositor case draws solid blocks.

use serde_json::{Value, json};
use stack_core::ImageBuffer;
use stack_io::export::overlay::{
    Overlay, OverlayBitmap, OverlayContext, OverlayDay, OverlayLanguage, OverlayLayout,
    OverlayLogoDecoder, OverlayPlaceholder, OverlayPresetFile, OverlayPresets, OverlayRect,
    OverlayText, OverlayTextRasterizer, OverlayTextRequest, apply,
};
use stack_reference::{Array, ReferenceSet};

fn set() -> ReferenceSet {
    ReferenceSet::small().expect("small reference set")
}

fn monospaced(line: &str, _text: &OverlayText, font_size: f64) -> f64 {
    line.chars().count() as f64 * font_size * 0.5
}

fn context_from(value: &Value) -> OverlayContext {
    let day = |value: &Value| -> Option<OverlayDay> {
        (!value.is_null()).then(|| {
            OverlayDay::new(
                value["year"].as_i64().unwrap() as i32,
                value["month"].as_u64().unwrap() as u32,
                value["day"].as_u64().unwrap() as u32,
            )
        })
    };
    let text = |key: &str| value[key].as_str().map(str::to_string);
    OverlayContext {
        object_name: text("objectName"),
        first_day: day(&value["firstDay"]),
        last_day: day(&value["lastDay"]),
        total_exposure: value["totalExposure"].as_f64(),
        camera: text("camera"),
        telescope: text("telescope"),
        filter: text("filter"),
        focal_length: value["focalLength"].as_f64(),
    }
}

fn context_json(context: &OverlayContext) -> Value {
    let day = |day: Option<OverlayDay>| {
        day.map_or(
            Value::Null,
            |day| json!({"year": day.year, "month": day.month, "day": day.day}),
        )
    };
    json!({
        "objectName": context.object_name, "firstDay": day(context.first_day), "lastDay": day(context.last_day),
        "totalExposure": context.total_exposure, "camera": context.camera, "telescope": context.telescope,
        "filter": context.filter, "focalLength": context.focal_length,
    })
}

/// Every number as a double, so that `1` and `1.0` (Swift and serde_json write whole doubles differently) are the same value.
fn numbers_as_doubles(value: &Value) -> Value {
    match value {
        Value::Number(number) => json!(number.as_f64()),
        Value::Array(items) => Value::Array(items.iter().map(numbers_as_doubles).collect()),
        Value::Object(entries) => Value::Object(
            entries
                .iter()
                .map(|(key, item)| (key.clone(), numbers_as_doubles(item)))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn overlay_from(value: &Value) -> Overlay {
    Overlay::decoded(value.to_string().as_bytes()).expect("an overlay")
}

fn rect_json(rect: OverlayRect) -> Value {
    json!({"x": rect.x, "y": rect.y, "width": rect.width, "height": rect.height})
}

#[test]
fn the_reference_set_holds_the_overlay_cases() {
    let set = set();
    let found: Vec<&String> = set
        .case_ids()
        .iter()
        .filter(|id| id.starts_with("stacking.overlay."))
        .collect();
    assert_eq!(
        found,
        [
            "stacking.overlay.coding",
            "stacking.overlay.compositor",
            "stacking.overlay.layout",
            "stacking.overlay.placeholders",
            "stacking.overlay.presets"
        ]
    );
}

#[test]
fn the_layout_matches_swift() {
    let case = set().case("stacking.overlay.layout").unwrap();
    let expected = case.values.clone().unwrap();
    let contexts = expected["contexts"].as_object().unwrap();
    let mut layouts = Vec::new();
    for entry in expected["layouts"].as_array().unwrap() {
        let overlay = overlay_from(&entry["overlay"]);
        let name = entry["context"].as_str().unwrap();
        let context = context_from(&contexts[name]);
        let (width, height) = (
            entry["width"].as_u64().unwrap() as usize,
            entry["height"].as_u64().unwrap() as usize,
        );
        let layout = OverlayLayout::new(
            &overlay,
            width,
            height,
            &context,
            OverlayLanguage::English,
            &monospaced,
        );
        let frames: Vec<Value> = layout
            .frames
            .iter()
            .map(|frame| {
                json!({
                    "id": frame.id.hyphenated().to_string().to_uppercase(), "rect": rect_json(frame.rect), "lines": frame.lines,
                    "fontSize": frame.font_size, "lineHeight": frame.line_height,
                })
            })
            .collect();
        layouts.push(json!({
            // The overlay as Rust writes it again: the stored JSON survives a round trip through the Rust model.
            "overlay": serde_json::to_value(&overlay).unwrap(), "context": name, "width": width, "height": height,
            "canvasWidth": layout.canvas_width, "canvasHeight": layout.canvas_height,
            "imageRect": rect_json(layout.image_rect), "frames": frames,
        }));
    }
    case.assert_values(&json!({"contexts": expected["contexts"], "layouts": layouts}));
}

#[test]
fn the_placeholders_match_swift() {
    let case = set().case("stacking.overlay.placeholders").unwrap();
    let expected = case.values.clone().unwrap();
    let contexts = expected["contexts"].as_object().unwrap();
    let mut cases = Vec::new();
    for entry in expected["cases"].as_array().unwrap() {
        let name = entry["context"].as_str().unwrap();
        let text = entry["text"].as_str().unwrap();
        let context = context_from(&contexts[name]);
        cases.push(json!({
            "context": name, "text": text,
            "english": OverlayPlaceholder::resolve(text, &context, OverlayLanguage::English),
            "german": OverlayPlaceholder::resolve(text, &context, OverlayLanguage::German),
        }));
    }
    let contexts: serde_json::Map<String, Value> = contexts
        .iter()
        .map(|(name, value)| (name.clone(), context_json(&context_from(value))))
        .collect();
    case.assert_values(&json!({"contexts": contexts, "cases": cases}));
}

#[test]
fn the_presets_match_swift() {
    let case = set().case("stacking.overlay.presets").unwrap();
    // Deviation: the Rust starter names the bundled "IBM Plex Sans" where Swift's `OverlayText` default is the Mac's "Helvetica Neue"
    // (the only font Rust has is the bundled one). Everything else of the preset is the Swift value.
    let swift_font = |value: Value| {
        serde_json::from_str::<Value>(
            &value
                .to_string()
                .replace("\"IBM Plex Sans\"", "\"Helvetica Neue\""),
        )
        .unwrap()
    };
    let describe = |language| {
        let preset = OverlayPresets::starter(language);
        let file: Value =
            serde_json::from_slice(&OverlayPresetFile::encoded(&preset).unwrap()).unwrap();
        json!({
            "id": preset.id.hyphenated().to_string().to_uppercase(), "name": preset.name,
            "overlay": swift_font(serde_json::to_value(&preset.overlay).unwrap()), "file": swift_font(file),
        })
    };
    let mut unchanged = Vec::new();
    for overlay_language in [OverlayLanguage::English, OverlayLanguage::German] {
        for preset_language in [OverlayLanguage::English, OverlayLanguage::German] {
            let code = |language: OverlayLanguage| match language {
                OverlayLanguage::English => "en",
                OverlayLanguage::German => "de",
            };
            unchanged.push(json!({
                "overlay": code(overlay_language), "preset": code(preset_language),
                "result": OverlayPresets::is_unchanged(
                    &OverlayPresets::starter(overlay_language).overlay, &OverlayPresets::starter(preset_language),
                ),
            }));
        }
    }
    case.assert_values(&json!({
        "en": describe(OverlayLanguage::English), "de": describe(OverlayLanguage::German),
        "bundledNames": OverlayPresets::bundled_names(), "unchanged": unchanged,
    }));
}

#[test]
fn the_stored_json_and_the_canvas_sizes_match_swift() {
    let case = set().case("stacking.overlay.coding").unwrap();
    let expected = case.values.clone().unwrap();
    let swift_text = expected["encoded"].as_str().unwrap();
    let overlay = Overlay::decoded(swift_text.as_bytes()).expect("Rust reads what Swift wrote");
    // What Rust writes is the same JSON document (key order and spaces aside) as what Swift wrote.
    let rust_text = String::from_utf8(overlay.encoded().unwrap()).unwrap();
    let (swift_value, rust_value): (Value, Value) = (
        serde_json::from_str(swift_text).unwrap(),
        serde_json::from_str(&rust_text).unwrap(),
    );
    assert_eq!(
        numbers_as_doubles(&rust_value),
        numbers_as_doubles(&swift_value)
    );
    // Rust reads its own text back as the same overlay.
    assert_eq!(Overlay::decoded(rust_text.as_bytes()).unwrap(), overlay);

    let canvases: Vec<Value> = expected["canvases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            let (width, height) = (
                entry["width"].as_u64().unwrap() as usize,
                entry["height"].as_u64().unwrap() as usize,
            );
            let (canvas_width, canvas_height) = overlay.canvas_size(width, height);
            json!({"width": width, "height": height, "canvasWidth": canvas_width, "canvasHeight": canvas_height})
        })
        .collect();
    assert_eq!(Value::Array(canvases), expected["canvases"]);
}

/// Draws a solid block instead of glyphs, like `SolidRasterizer` in `OverlayCases.swift`: the coverage varies with the position, so
/// a shifted or flipped block shows.
struct SolidRasterizer {
    alpha: f32,
}

impl OverlayTextRasterizer for SolidRasterizer {
    fn width_of(&self, line: &str, text: &OverlayText, font_size: f64) -> f64 {
        monospaced(line, text, font_size)
    }

    fn render(&self, request: &OverlayTextRequest) -> OverlayBitmap {
        let width = request.block_width.ceil() as usize + 2 * request.padding;
        let height = request.block_height.ceil() as usize + 2 * request.padding;
        let mut pixels = vec![0.0f32; width * height * 4];
        let color = request.text.color;
        for row in request.padding..height - request.padding {
            for column in request.padding..width - request.padding {
                let coverage = self.alpha * (1 + (row + column) % 3) as f32 / 3.0;
                let index = (row * width + column) * 4;
                pixels[index] = color.red as f32 * coverage;
                pixels[index + 1] = color.green as f32 * coverage;
                pixels[index + 2] = color.blue as f32 * coverage;
                pixels[index + 3] = coverage;
            }
        }
        OverlayBitmap::new(width, height, pixels).unwrap()
    }

    fn unavailable_font_families(&self, _overlay: &Overlay) -> Vec<String> {
        Vec::new()
    }
}

/// 4 x 2, premultiplied: a left half of opaque orange and a right half of half transparent white.
struct FixtureLogoDecoder;

impl OverlayLogoDecoder for FixtureLogoDecoder {
    fn decode(&self, _data: &[u8]) -> Option<OverlayBitmap> {
        let mut pixels = Vec::new();
        for _ in 0..2 {
            for column in 0..4 {
                if column < 2 {
                    pixels.extend([1.0, 0.5, 0.0, 1.0]);
                } else {
                    pixels.extend([0.25, 0.25, 0.25, 0.5]);
                }
            }
        }
        OverlayBitmap::new(4, 2, pixels)
    }
}

#[test]
fn the_compositor_blends_like_swift() {
    let case = set().case("stacking.overlay.compositor").unwrap();
    let overlay = overlay_from(&case.parameters["overlay"]);
    let context = context_from(&case.parameters["context"]);
    let alpha = case.parameters["solidAlpha"].as_f64().unwrap() as f32;
    for name in ["rgb", "mono"] {
        let input = case.input(&format!("overlay-{name}"));
        let source = ImageBuffer::new(
            input.width,
            input.height,
            input.channels,
            input.data.clone(),
        )
        .unwrap();
        let result = apply(
            &overlay,
            &context,
            OverlayLanguage::English,
            &SolidRasterizer { alpha },
            Some(&FixtureLogoDecoder),
            &source,
        );
        case.assert_output(
            &format!("result-{name}"),
            &Array::planar(
                result.width(),
                result.height(),
                result.channel_count(),
                result.pixels().to_vec(),
            ),
        );
    }
}
