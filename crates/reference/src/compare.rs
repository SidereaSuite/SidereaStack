use std::fmt;

use serde_json::Value;

use crate::case::{Array, Layout};
use crate::tolerance::Tolerance;

/// The largest deviation of an array from the reference.
#[derive(Debug, Clone, PartialEq)]
pub struct Deviation {
    pub operation: String,
    pub case: Option<String>,
    pub array: String,
    pub channel: usize,
    pub x: usize,
    pub y: usize,
    pub actual: f32,
    pub expected: f32,
    /// `|actual - expected|`; infinite where one side is NaN (no data) and the other is not.
    pub magnitude: f64,
    /// What the tolerance allows at the expected value.
    pub allowed: f64,
    /// How many values are outside the tolerance, of `total`.
    pub violations: usize,
    pub total: usize,
}

/// The largest deviation of a structured result (a number somewhere in a JSON value).
#[derive(Debug, Clone, PartialEq)]
pub struct ValueDeviation {
    pub operation: String,
    pub case: Option<String>,
    /// Where in the value, e.g. `$.stars[3].x`.
    pub path: String,
    pub actual: String,
    pub expected: String,
    pub magnitude: f64,
    pub allowed: f64,
    pub violations: usize,
}

/// Why a result does not match the reference.
#[derive(Debug, Clone, PartialEq)]
pub enum CompareError {
    /// Different size, channel count or layout: nothing to compare value by value.
    Shape {
        operation: String,
        case: Option<String>,
        array: String,
        actual: String,
        expected: String,
    },
    Deviation(Box<Deviation>),
    /// A structured result with another shape (missing key, other length, other type).
    Structure {
        operation: String,
        case: Option<String>,
        path: String,
        detail: String,
    },
    Value(Box<ValueDeviation>),
}

impl CompareError {
    pub(crate) fn in_case(mut self, id: &str) -> CompareError {
        let case = Some(id.to_string());
        match &mut self {
            CompareError::Shape { case: slot, .. } | CompareError::Structure { case: slot, .. } => {
                *slot = case
            }
            CompareError::Deviation(deviation) => deviation.case = case,
            CompareError::Value(deviation) => deviation.case = case,
        }
        self
    }
}

fn case_text(case: &Option<String>) -> String {
    case.as_ref()
        .map(|id| format!(", case {id}"))
        .unwrap_or_default()
}

impl fmt::Display for CompareError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CompareError::Shape {
                operation,
                case,
                array,
                actual,
                expected,
            } => write!(
                f,
                "reference mismatch in \"{operation}\" (array \"{array}\"{}): shape {actual}, the reference has {expected}",
                case_text(case)
            ),
            CompareError::Deviation(d) => write!(
                f,
                "reference mismatch in \"{}\" (array \"{}\"{}): largest deviation at channel {}, x {}, y {}: \
                 actual {:e}, expected {:e}, difference {:e}, allowed {:e}; {} of {} values are outside the tolerance",
                d.operation,
                d.array,
                case_text(&d.case),
                d.channel,
                d.x,
                d.y,
                d.actual,
                d.expected,
                d.magnitude,
                d.allowed,
                d.violations,
                d.total
            ),
            CompareError::Structure {
                operation,
                case,
                path,
                detail,
            } => {
                write!(
                    f,
                    "reference mismatch in \"{operation}\" (values{}) at {path}: {detail}",
                    case_text(case)
                )
            }
            CompareError::Value(d) => write!(
                f,
                "reference mismatch in \"{}\" (values{}): largest deviation at {}: actual {}, expected {}, \
                 difference {:e}, allowed {:e}; {} values are outside the tolerance",
                d.operation,
                case_text(&d.case),
                d.path,
                d.actual,
                d.expected,
                d.magnitude,
                d.allowed,
                d.violations
            ),
        }
    }
}

impl std::error::Error for CompareError {}

/// Whether a difference is outside what is allowed; a difference that is itself NaN (infinity minus infinity) is.
fn exceeds(magnitude: f64, allowed: f64) -> bool {
    magnitude.is_nan() || magnitude > allowed
}

fn shape_text(array: &Array) -> String {
    let layout = match array.layout {
        Layout::Planar => "planar",
        Layout::Interleaved => "interleaved",
    };
    format!(
        "{}x{}x{} {layout}",
        array.width, array.height, array.channels
    )
}

/// Compares `actual` with `expected` value by value. NaN means "no data" and must be NaN on both sides. On a mismatch the
/// error holds the largest deviation: its channel, column and row, both values and the difference.
pub fn compare_arrays(
    operation: &str,
    array_name: &str,
    actual: &Array,
    expected: &Array,
    tolerance: Tolerance,
) -> Result<(), CompareError> {
    if (actual.width, actual.height, actual.channels, actual.layout)
        != (
            expected.width,
            expected.height,
            expected.channels,
            expected.layout,
        )
    {
        return Err(CompareError::Shape {
            operation: operation.to_string(),
            case: None,
            array: array_name.to_string(),
            actual: shape_text(actual),
            expected: shape_text(expected),
        });
    }
    let mut worst: Option<(usize, f64, f64)> = None; // index, magnitude, allowed
    let mut violations = 0;
    for (index, (&got, &want)) in actual.data.iter().zip(&expected.data).enumerate() {
        let (magnitude, allowed) = match (got.is_nan(), want.is_nan()) {
            (true, true) => continue,
            (false, false) => (
                (f64::from(got) - f64::from(want)).abs(),
                tolerance.allowed(f64::from(want)),
            ),
            _ => (f64::INFINITY, 0.0),
        };
        if exceeds(magnitude, allowed) {
            violations += 1;
            if worst.is_none_or(|(_, largest, _)| magnitude > largest) {
                worst = Some((index, magnitude, allowed));
            }
        }
    }
    match worst {
        None => Ok(()),
        Some((index, magnitude, allowed)) => {
            let (channel, x, y) = expected.position(index);
            Err(CompareError::Deviation(Box::new(Deviation {
                operation: operation.to_string(),
                case: None,
                array: array_name.to_string(),
                channel,
                x,
                y,
                actual: actual.data[index],
                expected: expected.data[index],
                magnitude,
                allowed,
                violations,
                total: expected.data.len(),
            })))
        }
    }
}

/// Compares structured results (JSON): integers, strings, booleans and the shape must be equal, other numbers must be
/// within the tolerance. The error names the path of the largest deviation.
pub fn compare_values(
    operation: &str,
    actual: &Value,
    expected: &Value,
    tolerance: Tolerance,
) -> Result<(), CompareError> {
    let mut found = Vec::new();
    walk(
        operation,
        actual,
        expected,
        "$".to_string(),
        tolerance,
        &mut found,
    )?;
    let violations = found.len();
    let worst = found.into_iter().reduce(|best, next| {
        if next.magnitude > best.magnitude {
            next
        } else {
            best
        }
    });
    match worst {
        None => Ok(()),
        Some(mut deviation) => {
            deviation.violations = violations;
            Err(CompareError::Value(Box::new(deviation)))
        }
    }
}

fn walk(
    operation: &str,
    actual: &Value,
    expected: &Value,
    path: String,
    tolerance: Tolerance,
    found: &mut Vec<ValueDeviation>,
) -> Result<(), CompareError> {
    let structure = |path: &str, detail: String| CompareError::Structure {
        operation: operation.to_string(),
        case: None,
        path: path.to_string(),
        detail,
    };
    match (actual, expected) {
        (Value::Number(got), Value::Number(want)) => {
            let both_integers = (got.is_i64() || got.is_u64()) && (want.is_i64() || want.is_u64());
            let (got_f, want_f) = (
                got.as_f64().unwrap_or(f64::NAN),
                want.as_f64().unwrap_or(f64::NAN),
            );
            let magnitude = (got_f - want_f).abs();
            let allowed = if both_integers {
                0.0
            } else {
                tolerance.allowed(want_f)
            };
            if exceeds(magnitude, allowed) {
                found.push(ValueDeviation {
                    operation: operation.to_string(),
                    case: None,
                    path,
                    actual: got.to_string(),
                    expected: want.to_string(),
                    magnitude,
                    allowed,
                    violations: 0,
                });
            }
            Ok(())
        }
        (Value::Array(got), Value::Array(want)) => {
            if got.len() != want.len() {
                return Err(structure(
                    &path,
                    format!("{} elements, the reference has {}", got.len(), want.len()),
                ));
            }
            for (index, (g, w)) in got.iter().zip(want).enumerate() {
                walk(
                    operation,
                    g,
                    w,
                    format!("{path}[{index}]"),
                    tolerance,
                    found,
                )?;
            }
            Ok(())
        }
        (Value::Object(got), Value::Object(want)) => {
            for key in want.keys() {
                if !got.contains_key(key) {
                    return Err(structure(&path, format!("key \"{key}\" is missing")));
                }
            }
            for key in got.keys() {
                if !want.contains_key(key) {
                    return Err(structure(
                        &path,
                        format!("key \"{key}\" is not in the reference"),
                    ));
                }
            }
            for (key, w) in want {
                walk(
                    operation,
                    &got[key],
                    w,
                    format!("{path}.{key}"),
                    tolerance,
                    found,
                )?;
            }
            Ok(())
        }
        (got, want) if got == want => Ok(()),
        (got, want) => Err(structure(
            &path,
            format!("actual {got}, the reference has {want}"),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn tolerance() -> Tolerance {
        Tolerance {
            abs: 1e-6,
            rel: 1e-5,
        }
    }

    /// 3 columns, 2 rows, 2 channels, planar: value = channel * 100 + y * 10 + x.
    fn sample() -> Array {
        let mut data = Vec::new();
        for channel in 0..2 {
            for y in 0..2 {
                for x in 0..3 {
                    data.push((channel * 100 + y * 10 + x) as f32);
                }
            }
        }
        Array::planar(3, 2, 2, data)
    }

    #[test]
    fn identical_arrays_match_and_nan_matches_nan() {
        let mut expected = sample();
        expected.data[4] = f32::NAN;
        assert_eq!(
            compare_arrays("op", "result", &expected.clone(), &expected, tolerance()),
            Ok(())
        );
    }

    #[test]
    fn a_change_within_the_tolerance_is_accepted() {
        let expected = sample();
        let mut actual = expected.clone();
        actual.data[7] += 5e-5; // value 101 allows 1e-6 + 1e-5 * 101 = 1.011e-3
        assert_eq!(
            compare_arrays("op", "result", &actual, &expected, tolerance()),
            Ok(())
        );
    }

    /// The permanent red check: a changed value fails, at that value, with all the details.
    #[test]
    fn a_changed_value_fails_at_its_channel_and_position() {
        let expected = sample();
        let mut actual = expected.clone();
        let index = actual.index(1, 2, 1);
        actual.data[index] += 0.5;
        let Err(CompareError::Deviation(deviation)) =
            compare_arrays("resampled", "result", &actual, &expected, tolerance())
        else {
            panic!("a deviation of 0.5 must be reported");
        };
        assert_eq!(deviation.operation, "resampled");
        assert_eq!(deviation.array, "result");
        assert_eq!((deviation.channel, deviation.x, deviation.y), (1, 2, 1));
        assert_eq!(deviation.expected, 112.0);
        assert_eq!(deviation.actual, 112.5);
        assert_eq!(deviation.magnitude, 0.5);
        assert_eq!((deviation.violations, deviation.total), (1, 12));
        let message = CompareError::Deviation(deviation)
            .in_case("core.resample.bilinear")
            .to_string();
        for part in [
            "resampled",
            "result",
            "core.resample.bilinear",
            "channel 1",
            "x 2",
            "y 1",
        ] {
            assert!(message.contains(part), "{message} lacks {part}");
        }
    }

    #[test]
    fn the_largest_of_several_deviations_is_reported() {
        let expected = sample();
        let mut actual = expected.clone();
        actual.data[0] += 0.01;
        actual.data[9] -= 3.0; // channel 1, row 1, column 0
        actual.data[3] += 0.1;
        let Err(CompareError::Deviation(deviation)) =
            compare_arrays("op", "result", &actual, &expected, tolerance())
        else {
            panic!("expected a deviation");
        };
        assert_eq!((deviation.channel, deviation.x, deviation.y), (1, 0, 1));
        assert_eq!(deviation.violations, 3);
    }

    #[test]
    fn missing_data_where_the_reference_has_data_is_a_deviation() {
        let expected = sample();
        let mut actual = expected.clone();
        actual.data[5] = f32::NAN;
        let Err(CompareError::Deviation(deviation)) =
            compare_arrays("op", "result", &actual, &expected, tolerance())
        else {
            panic!("NaN against data must fail");
        };
        assert_eq!((deviation.channel, deviation.x, deviation.y), (0, 2, 1));
        assert!(deviation.magnitude.is_infinite());
        // and the other way round
        assert!(compare_arrays("op", "result", &expected, &actual, tolerance()).is_err());
    }

    #[test]
    fn interleaved_positions_count_channels_first() {
        let expected = Array::interleaved(2, 2, 4, (0..16).map(|v| v as f32).collect());
        let mut actual = expected.clone();
        actual.data[11] = 0.0; // pixel 2 (x 0, y 1), component 3
        let Err(CompareError::Deviation(deviation)) =
            compare_arrays("op", "components", &actual, &expected, tolerance())
        else {
            panic!("expected a deviation");
        };
        assert_eq!((deviation.channel, deviation.x, deviation.y), (3, 0, 1));
    }

    #[test]
    fn another_shape_is_reported_before_any_value() {
        let expected = sample();
        let actual = Array::planar(2, 3, 2, vec![0.0; 12]);
        assert!(matches!(
            compare_arrays("op", "result", &actual, &expected, tolerance()),
            Err(CompareError::Shape { .. })
        ));
    }

    #[test]
    fn values_compare_integers_exactly_and_floats_within_the_tolerance() {
        let expected = json!({ "count": 3, "stars": [{ "x": 10.5, "flux": 2.0 }] });
        assert_eq!(
            compare_values("op", &expected.clone(), &expected, tolerance()),
            Ok(())
        );
        assert_eq!(
            compare_values(
                "op",
                &json!({ "count": 3, "stars": [{ "x": 10.5000001, "flux": 2.0 }] }),
                &expected,
                tolerance()
            ),
            Ok(())
        );

        let Err(CompareError::Value(deviation)) = compare_values(
            "op",
            &json!({ "count": 4, "stars": [{ "x": 10.5, "flux": 2.0 }] }),
            &expected,
            tolerance(),
        ) else {
            panic!("an integer that differs by one must fail");
        };
        assert_eq!(deviation.path, "$.count");

        let Err(CompareError::Value(deviation)) = compare_values(
            "op",
            &json!({ "count": 3, "stars": [{ "x": 10.6, "flux": 2.0 }] }),
            &expected,
            tolerance(),
        ) else {
            panic!("a float outside the tolerance must fail");
        };
        assert_eq!(deviation.path, "$.stars[0].x");
        assert!(deviation.magnitude > 0.09);
    }

    #[test]
    fn values_with_another_structure_are_reported() {
        let expected = json!({ "stars": [1, 2] });
        assert!(matches!(
            compare_values("op", &json!({ "stars": [1] }), &expected, tolerance()),
            Err(CompareError::Structure { .. })
        ));
        assert!(matches!(
            compare_values("op", &json!({ "star": [1, 2] }), &expected, tolerance()),
            Err(CompareError::Structure { .. })
        ));
    }
}
