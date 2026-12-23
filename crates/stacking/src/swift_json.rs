//! JSON text the way Swift's `JSONEncoder` writes it with `.sortedKeys` (and `.prettyPrinted`), so a file written by the Rust
//! core reads and diffs like one written by the Swift app (manifests, library indexes, queue files). Only the writing side: reading
//! is serde_json.

use serde_json::Value;

/// How the text is laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwiftJsonStyle {
    /// `.prettyPrinted`: two-space indentation, `" : "` between key and value, empty containers as `[\n\n  ]`.
    pub pretty: bool,
    /// Without `.withoutEscapingSlashes` Swift writes `/` as `\/`.
    pub escapes_slashes: bool,
}

impl SwiftJsonStyle {
    /// `[.prettyPrinted, .sortedKeys, .withoutEscapingSlashes]`: project manifests and the library index.
    pub const PRETTY_UNESCAPED_SLASHES: SwiftJsonStyle = SwiftJsonStyle {
        pretty: true,
        escapes_slashes: false,
    };
    /// `[.prettyPrinted, .sortedKeys]`.
    pub const PRETTY: SwiftJsonStyle = SwiftJsonStyle {
        pretty: true,
        escapes_slashes: true,
    };
    /// `[.sortedKeys]`.
    pub const COMPACT: SwiftJsonStyle = SwiftJsonStyle {
        pretty: false,
        escapes_slashes: true,
    };
}

/// The value as Swift's encoder would write it: keys sorted (by their UTF-8 bytes), no trailing newline.
pub fn to_swift_json(value: &Value, style: SwiftJsonStyle) -> String {
    let mut out = String::new();
    write_value(value, style, 0, &mut out);
    out
}

fn write_value(value: &Value, style: SwiftJsonStyle, depth: usize, out: &mut String) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(flag) => out.push_str(if *flag { "true" } else { "false" }),
        Value::Number(number) => {
            if let Some(integer) = number.as_i64() {
                out.push_str(&integer.to_string());
            } else if let Some(unsigned) = number.as_u64() {
                out.push_str(&unsigned.to_string());
            } else {
                out.push_str(&swift_double(number.as_f64().unwrap_or(0.0)));
            }
        }
        Value::String(text) => write_string(text, style, out),
        Value::Array(items) => {
            out.push('[');
            if style.pretty {
                out.push('\n');
            }
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push_str(if style.pretty { ",\n" } else { "," });
                }
                if style.pretty {
                    indent(depth + 1, out);
                }
                write_value(item, style, depth + 1, out);
            }
            if style.pretty {
                out.push('\n');
                indent(depth, out);
            }
            out.push(']');
        }
        Value::Object(map) => {
            out.push('{');
            if style.pretty {
                out.push('\n');
            }
            let mut entries: Vec<(&String, &Value)> = map.iter().collect();
            entries.sort_by(|left, right| left.0.as_bytes().cmp(right.0.as_bytes()));
            for (index, (key, item)) in entries.into_iter().enumerate() {
                if index > 0 {
                    out.push_str(if style.pretty { ",\n" } else { "," });
                }
                if style.pretty {
                    indent(depth + 1, out);
                }
                write_string(key, style, out);
                out.push_str(if style.pretty { " : " } else { ":" });
                write_value(item, style, depth + 1, out);
            }
            if style.pretty {
                out.push('\n');
                indent(depth, out);
            }
            out.push('}');
        }
    }
}

fn indent(depth: usize, out: &mut String) {
    for _ in 0..depth {
        out.push_str("  ");
    }
}

fn write_string(text: &str, style: SwiftJsonStyle, out: &mut String) {
    out.push('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '/' if style.escapes_slashes => out.push_str("\\/"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            control if (control as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", control as u32))
            }
            other => out.push(other),
        }
    }
    out.push('"');
}

/// A double like Swift's `description`: `4` for 4.0, `150.25`, `1e-07` for 1e-7.
fn swift_double(number: f64) -> String {
    if !number.is_finite() {
        return "null".to_string();
    }
    if number == number.trunc() && number.abs() < 1e16 {
        return format!("{}", number as i64);
    }
    if number.abs() < 1e-4 || number.abs() >= 1e16 {
        let text = format!("{number:e}");
        if let Some((mantissa, exponent)) = text.split_once('e')
            && let Ok(exponent) = exponent.parse::<i32>()
        {
            let sign = if exponent < 0 { '-' } else { '+' };
            return format!("{mantissa}e{sign}{:02}", exponent.abs());
        }
    }
    format!("{number}")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn pretty_text_matches_what_swift_wrote_for_the_same_values() {
        // Written by `JSONEncoder` with [.prettyPrinted, .sortedKeys, .withoutEscapingSlashes] (checked on macOS).
        let value =
            json!({"a": [], "b": "AQL/", "d": 150.25, "f": 4.0, "m": {}, "s": "é/ü\u{1}\t\"\\ 😀"});
        let expected = "{\n  \"a\" : [\n\n  ],\n  \"b\" : \"AQL/\",\n  \"d\" : 150.25,\n  \"f\" : 4,\n  \"m\" : {\n\n  },\n  \"s\" : \"é/ü\\u0001\\t\\\"\\\\ 😀\"\n}";
        assert_eq!(
            to_swift_json(&value, SwiftJsonStyle::PRETTY_UNESCAPED_SLASHES),
            expected
        );
    }

    #[test]
    fn keys_are_sorted_and_nested_values_are_indented() {
        let value = json!({"z": 1, "b": {"y": [1, 2], "x": -10.0}});
        assert_eq!(
            to_swift_json(&value, SwiftJsonStyle::PRETTY),
            "{\n  \"b\" : {\n    \"x\" : -10,\n    \"y\" : [\n      1,\n      2\n    ]\n  },\n  \"z\" : 1\n}"
        );
        assert_eq!(to_swift_json(&json!([]), SwiftJsonStyle::PRETTY), "[\n\n]");
    }

    #[test]
    fn slashes_are_escaped_unless_asked_not_to() {
        let value = json!({"p": "/a/b"});
        assert_eq!(
            to_swift_json(&value, SwiftJsonStyle::COMPACT),
            r#"{"p":"\/a\/b"}"#
        );
        assert_eq!(
            to_swift_json(
                &value,
                SwiftJsonStyle {
                    pretty: false,
                    escapes_slashes: false
                }
            ),
            r#"{"p":"/a/b"}"#
        );
    }

    #[test]
    fn doubles_read_like_swifts_description() {
        assert_eq!(swift_double(0.1), "0.1");
        assert_eq!(swift_double(2.5), "2.5");
        assert_eq!(swift_double(1e-7), "1e-07");
        assert_eq!(swift_double(1.5e-7), "1.5e-07");
        assert_eq!(swift_double(1e16), "1e+16");
        assert_eq!(swift_double(0.0001), "0.0001");
    }
}
