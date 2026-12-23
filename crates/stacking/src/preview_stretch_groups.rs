//! Swift: `PreviewStretchGroups.swift` (SIDEREA-254). Which lights of the Analyze step share one preview stretch (SIDEREA-156). Frames
//! are only comparable in brightness when they were taken with the same filter, exposure time and gain, so the first light of each
//! such kind, in the given (project) order, is stretched on its own and every other light of the kind is shown with that stretch. The
//! filter is compared trimmed and ignoring case; a missing or blank filter is one kind, a missing exposure time or gain is a value of
//! its own (not 0).

use std::collections::HashMap;

/// What the Analyze step needs to know about a light to tell which other lights it can share a preview stretch with.
#[derive(Debug, Clone, PartialEq)]
pub struct PreviewStretchLight {
    pub filter: Option<String>,
    pub exposure_time: Option<f64>,
    pub gain: Option<f64>,
}

impl PreviewStretchLight {
    pub fn new(
        filter: Option<&str>,
        exposure_time: Option<f64>,
        gain: Option<f64>,
    ) -> PreviewStretchLight {
        PreviewStretchLight {
            filter: filter.map(str::to_string),
            exposure_time,
            gain,
        }
    }
}

/// A number as a key: equal numbers are equal (0 and -0 too); `None` is a value of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Number(Option<u64>);

impl Number {
    fn of(value: Option<f64>) -> Number {
        Number(value.map(|number| if number == 0.0 { 0 } else { number.to_bits() }))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Kind {
    filter: Option<String>,
    exposure_time: Number,
    gain: Number,
}

/// Blanks and tabs, like Foundation's `.whitespaces` (not line breaks).
fn is_blank(character: char) -> bool {
    character == '\t'
        || (character.is_whitespace()
            && !matches!(
                character,
                '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}'
            ))
}

pub struct PreviewStretchGroups;

impl PreviewStretchGroups {
    /// For every light, the position in `lights` of the first light of its kind: the reference whose stretch it shares. A reference
    /// points at itself.
    pub fn reference_indices(lights: &[PreviewStretchLight]) -> Vec<usize> {
        let mut first_of_kind: HashMap<Kind, usize> = HashMap::new();
        lights
            .iter()
            .enumerate()
            .map(|(index, light)| {
                let filter = light
                    .filter
                    .as_deref()
                    .map(|name| name.trim_matches(is_blank).to_lowercase())
                    .filter(|name| !name.is_empty());
                let kind = Kind {
                    filter,
                    exposure_time: Number::of(light.exposure_time),
                    gain: Number::of(light.gain),
                };
                // A number that is not a number equals nothing, not even itself: such a light is its own kind.
                if light.exposure_time.is_some_and(f64::is_nan)
                    || light.gain.is_some_and(f64::is_nan)
                {
                    return index;
                }
                *first_of_kind.entry(kind).or_insert(index)
            })
            .collect()
    }
}
