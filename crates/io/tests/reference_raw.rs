//! Comparison with the Swift `LibRawReader` (SIDEREA-241), bit for bit: the CC0 Nikon D40 file. What Swift made of it is
//! committed in `data/raw/nikon-d40.fingerprint.json` (made with the Swift reference, tag v0.9.1); the Rust reader must give
//! the same size, metadata, pixel hash and samples.

mod common;

use common::raw::{fingerprint, nikon_fixture};
use serde_json::Value;

/// Equal as JSON, with numbers compared as doubles (Swift writes 30, Rust 30.0).
fn same(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(key, a)| b.get(key).is_some_and(|b| same(a, b)))
        }
        _ => left == right,
    }
}

#[test]
fn rust_reads_the_nikon_fixture_like_swift_does() {
    let expected: Value = serde_json::from_str(include_str!("data/raw/nikon-d40.fingerprint.json"))
        .expect("the committed fingerprint");
    let actual = fingerprint(&nikon_fixture()).unwrap_or_else(|error| panic!("{error}"));
    for key in [
        "width",
        "height",
        "channels",
        "metadata",
        "info_metadata",
        "pixel_hash",
        "samples",
    ] {
        assert!(
            same(&actual[key], &expected[key]),
            "{key}: {} instead of {}",
            actual[key],
            expected[key]
        );
    }
}
