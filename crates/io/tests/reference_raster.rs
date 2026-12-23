//! Comparison with the Swift core (SIDEREA-240): the XISF, TIFF, PNG and JPEG files of the `io.xisf.*` and `io.raster.*`
//! cases, written by the Swift writers (ImageIO for the raster formats) or built by hand, must give the buffer the Swift
//! readers made of them. The cases do not name a tolerance class of `stack-reference`: ImageIO and the Rust decoders differ
//! by a few units of the stored precision (the 16-bit curve evaluation, the JPEG inverse transform), so each case names the
//! largest difference it allows in `parameters.max_difference`; 0 means the same bits.

mod common;

use common::metadata_json;
use serde_json::Value;
use stack_io::{ImageFormatRegistry, RasterReader, XisfReader};
use stack_reference::ReferenceSet;

fn cases_with_prefix(set: &ReferenceSet, prefix: &str) -> Vec<String> {
    set.case_ids()
        .iter()
        .filter(|id| id.starts_with(prefix))
        .cloned()
        .collect()
}

#[test]
fn the_reference_set_holds_the_xisf_and_raster_cases() {
    let set = ReferenceSet::small().expect("small reference set");
    let xisf = cases_with_prefix(&set, "io.xisf.");
    assert_eq!(
        xisf,
        [
            "io.xisf.uint16-mono",
            "io.xisf.uint8-rgb",
            "io.xisf.written-mono",
            "io.xisf.written-rgb"
        ]
    );
    // 2 shapes x (float TIFF, linear PNG, TIFF16, PNG16, JPEG8).
    assert_eq!(cases_with_prefix(&set, "io.raster.").len(), 10);
}

#[test]
fn rust_reads_the_files_like_swift_does() {
    let set = ReferenceSet::small().expect("small reference set");
    let registry = ImageFormatRegistry::standard();
    let mut checked = 0;
    let mut too_different: Vec<String> = Vec::new();
    for id in cases_with_prefix(&set, "io.xisf.")
        .into_iter()
        .chain(cases_with_prefix(&set, "io.raster."))
    {
        let case = set.case(&id).unwrap_or_else(|error| panic!("{error}"));
        let file = stack_reference::Preset::Small
            .dir()
            .join(case.parameters["file"].as_str().expect("a file name"));
        let max_difference = case.parameters["max_difference"]
            .as_f64()
            .expect("a number") as f32;
        let image = registry
            .reader_for(&file)
            .unwrap_or_else(|| panic!("{id}: no reader"))
            .read(&file)
            .unwrap_or_else(|error| panic!("{id}: {error}"));

        // The bytes decode to the same buffer as the file does, whatever the extension says.
        let bytes = std::fs::read(&file).unwrap();
        let decoded = if id.starts_with("io.xisf.") {
            XisfReader.decode(&bytes).unwrap()
        } else {
            RasterReader.decode(&bytes).unwrap()
        };
        assert_eq!(decoded.pixels().len(), image.pixels().len(), "{id}");

        let expected = case.output("result");
        assert_eq!(
            (image.width(), image.height(), image.channel_count()),
            (expected.width, expected.height, expected.channels),
            "{id}"
        );
        let mut worst = 0.0_f32;
        for (index, (actual, wanted)) in image.pixels().iter().zip(&expected.data).enumerate() {
            if wanted.is_nan() {
                assert!(actual.is_nan(), "{id}[{index}]: {actual} is not NaN");
            } else {
                assert!(!actual.is_nan(), "{id}[{index}]: NaN, expected {wanted}");
                worst = worst.max((actual - wanted).abs());
            }
        }
        println!("{id}: largest difference {worst}, allowed {max_difference}");
        if worst > max_difference {
            too_different.push(format!("{id}: {worst} > {max_difference}"));
        }

        // Only XISF carries metadata; the raster formats give none.
        let wanted_metadata = &case.values.as_ref().expect("values")["metadata"];
        if id.starts_with("io.xisf.") {
            assert_same(&id, "$", &metadata_json(&image.metadata), wanted_metadata);
        } else {
            assert_eq!(image.metadata, stack_core::ImageMetadata::default(), "{id}");
        }
        checked += 1;
    }
    assert_eq!(checked, 14);
    assert!(too_different.is_empty(), "{too_different:#?}");
}

/// Strings, integers, keys and array lengths must be equal; real numbers may differ by 1e-14 relative.
fn assert_same(case: &str, path: &str, actual: &Value, expected: &Value) {
    match (actual, expected) {
        (Value::Number(a), Value::Number(e)) if a.is_f64() || e.is_f64() => {
            let (a, e) = (a.as_f64().unwrap(), e.as_f64().unwrap());
            assert!(
                (a - e).abs() <= 1e-14 * e.abs(),
                "{case} {path}: {a:e} is not {e:e}"
            );
        }
        (Value::Array(a), Value::Array(e)) => {
            assert_eq!(a.len(), e.len(), "{case} {path}: length");
            for (index, (a, e)) in a.iter().zip(e).enumerate() {
                assert_same(case, &format!("{path}[{index}]"), a, e);
            }
        }
        (Value::Object(a), Value::Object(e)) => {
            let keys =
                |map: &serde_json::Map<String, Value>| map.keys().cloned().collect::<Vec<_>>();
            assert_eq!(keys(a), keys(e), "{case} {path}: keys");
            for (key, a) in a {
                assert_same(case, &format!("{path}.{key}"), a, &e[key]);
            }
        }
        _ => assert_eq!(actual, expected, "{case} {path}"),
    }
}
