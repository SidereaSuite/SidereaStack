//! Helpers for the JSON parts of the catalog formats.

use serde_json::{Map, Number, Value};

/// A JSON number the way Swift's `JSONEncoder` writes a `Double`: a whole value without a fraction (`2000`, not `2000.0`),
/// so that a header written here is the same bytes as one written by the Swift tool.
pub fn number(value: f64) -> Value {
    if value.fract() == 0.0 && value.abs() < 1e15 {
        Value::Number(Number::from(value as i64))
    } else {
        Number::from_f64(value).map_or(Value::Null, Value::Number)
    }
}

/// The compact JSON of an object whose keys are written in the order given (the callers pass them sorted, which is the
/// order Swift's `.sortedKeys` writes).
pub fn object_bytes(entries: Vec<(&str, Value)>) -> Vec<u8> {
    let mut map = Map::new();
    for (key, value) in entries {
        map.insert(key.to_string(), value);
    }
    serde_json::to_vec(&Value::Object(map))
        .expect("a JSON object of strings and numbers serializes")
}
