//! Comparison with the Swift core (SIDEREA-232, SIDEREA-235): the FITS files of the `io.fits.*` cases, written by the
//! Swift `FITSWriter` or built by hand, must give the same buffer and the same metadata as the Swift `FITSReader` made
//! of them.

mod common;

use common::metadata_json;
use serde_json::Value;
use stack_io::{FitsReader, ImageFormatRegistry};
use stack_reference::{Array, Preset, ReferenceSet};

const CASES: [&str; 8] = [
    "io.fits.written-mono-float32",
    "io.fits.written-rgb-float32",
    "io.fits.bitpix8-mono",
    "io.fits.bitpix16-unsigned-rgb",
    "io.fits.bitpix16-scaled-topdown",
    "io.fits.bitpix32-unsigned-mono",
    "io.fits.bitpix-64-rgb",
    "io.fits.header-spellings",
];

#[test]
fn the_reference_set_holds_every_fits_case() {
    let set = ReferenceSet::small().expect("small reference set");
    for id in CASES {
        assert!(set.case_ids().iter().any(|known| known == id), "{id}");
    }
    assert_eq!(
        set.case_ids()
            .iter()
            .filter(|id| id.starts_with("io.fits."))
            .count(),
        CASES.len()
    );
}

#[test]
fn rust_reads_the_files_like_swift_does() {
    let set = ReferenceSet::small().expect("small reference set");
    let registry = ImageFormatRegistry::portable();
    for id in CASES {
        let case = set.case(id).unwrap_or_else(|error| panic!("{error}"));
        let file = Preset::Small
            .dir()
            .join(case.parameters["fits_file"].as_str().expect("a file name"));
        let bytes =
            std::fs::read(&file).unwrap_or_else(|error| panic!("{}: {error}", file.display()));

        // The file, its bytes and the registry give the same buffer.
        let from_file = registry.reader_for(&file).unwrap().read(&file).unwrap();
        let from_bytes = FitsReader.decode(&bytes).unwrap();
        // `==` on an image never matches NaN, so the pixels are compared by their bits.
        let bits = |image: &stack_core::ImageBuffer| {
            image
                .pixels()
                .iter()
                .map(|v| v.to_bits())
                .collect::<Vec<_>>()
        };
        assert_eq!(bits(&from_file), bits(&from_bytes), "{id}");
        assert_eq!(from_file.metadata, from_bytes.metadata, "{id}");

        let expected = case.output("result");
        let result = Array::planar(
            from_file.width(),
            from_file.height(),
            from_file.channel_count(),
            from_file.pixels().to_vec(),
        );
        case.assert_output("result", &result);
        assert_eq!(
            (
                from_file.width(),
                from_file.height(),
                from_file.channel_count()
            ),
            (expected.width, expected.height, expected.channels),
            "{id}"
        );
        let expected_metadata = &case.values.as_ref().expect("values")["metadata"];
        assert_close(
            id,
            "$",
            &metadata_json(&from_file.metadata),
            expected_metadata,
        );
    }
}

/// Strings, integers, keys and array lengths must be equal; real numbers may differ by 1e-14 relative. The metadata is not
/// compared with a tolerance class of `stack-reference`: their absolute parts (1e-6 and more) would hide any deviation
/// of the SIP coefficients, which are of the order 1e-7. The deviation that does occur is one unit in the last
/// place in some SIP coefficients, in the flip of the polynomials by `Wcs::from_fits` (the arithmetic of the Rust core
/// differs from Swift's `WCS.fromFITS` there; not investigated further, it is far below anything a solver can see).
fn assert_close(case: &str, path: &str, actual: &Value, expected: &Value) {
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
                assert_close(case, &format!("{path}[{index}]"), a, e);
            }
        }
        (Value::Object(a), Value::Object(e)) => {
            let keys =
                |map: &serde_json::Map<String, Value>| map.keys().cloned().collect::<Vec<_>>();
            assert_eq!(keys(a), keys(e), "{case} {path}: keys");
            for (key, a) in a {
                assert_close(case, &format!("{path}.{key}"), a, &e[key]);
            }
        }
        _ => assert_eq!(actual, expected, "{case} {path}"),
    }
}
