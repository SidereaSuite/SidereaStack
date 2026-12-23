//! Swift: `OverlayPlaceholder.swift`. The values a text block can name in braces (`{Objekt}`), and how a text is filled from
//! them. The names are German, as in the presets that ship with the app.
//!
//! The text of the result ends up in the picture, so it follows the language the caller names (not the one of the interface). The few
//! words are in the catalog of this crate (`tr_for`), the month names of the two app languages, which Swift takes from Foundation's
//! date formatting, are written here.

use crate::l10n::{tr_for, trf_for};
use stack_core::l10n::Language;
use std::cmp::Ordering;

use stack_core::ImageMetadata;

use crate::fits::header::{string_from_raw, trim_blanks};

/// Which language the text of a filled placeholder is written in: the app's two languages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum OverlayLanguage {
    #[default]
    English,
    German,
}

impl OverlayLanguage {
    /// The language of the texts the catalog holds for this overlay.
    pub fn language(self) -> Language {
        match self {
            OverlayLanguage::English => Language::English,
            OverlayLanguage::German => Language::German,
        }
    }

    fn month(self, month: u32) -> &'static str {
        const ENGLISH: [&str; 12] = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        const GERMAN: [&str; 12] = [
            "Januar",
            "Februar",
            "März",
            "April",
            "Mai",
            "Juni",
            "Juli",
            "August",
            "September",
            "Oktober",
            "November",
            "Dezember",
        ];
        let index = (month.clamp(1, 12) - 1) as usize;
        match self {
            OverlayLanguage::English => ENGLISH[index],
            OverlayLanguage::German => GERMAN[index],
        }
    }
}

/// A calendar day as the capture program wrote it; no time zone, because an overlay names months and days, not instants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct OverlayDay {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

impl OverlayDay {
    pub const fn new(year: i32, month: u32, day: u32) -> OverlayDay {
        OverlayDay { year, month, day }
    }

    /// The date part of an ISO 8601 string like "2026-10-24T21:13:05.123"; `None` when it does not start with one.
    pub fn from_iso(text: &str) -> Option<OverlayDay> {
        let prefix: String = text.chars().take(10).collect();
        let parts: Vec<&str> = prefix.split('-').collect();
        if parts.len() != 3 {
            return None;
        }
        let year = parts[0].parse::<i32>().ok()?;
        let month = parts[1].parse::<u32>().ok()?;
        let day = parts[2].parse::<u32>().ok()?;
        ((1..=12).contains(&month) && day >= 1 && day <= Self::days_in(month, year))
            .then_some(OverlayDay { year, month, day })
    }

    /// The length of the month in the Gregorian calendar, leap years included.
    fn days_in(month: u32, year: i32) -> u32 {
        match month {
            2 => {
                if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
                    29
                } else {
                    28
                }
            }
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        }
    }
}

/// What the placeholders of an overlay are filled from. Plain values, so the crate that knows the stack report (stack-stacking) and
/// the app can fill it without this module depending on them.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct OverlayContext {
    pub object_name: Option<String>,
    /// First and last observation night (DATE-OBS of the stacked lights); equal or one of them `None` for a single night.
    pub first_day: Option<OverlayDay>,
    pub last_day: Option<OverlayDay>,
    /// Seconds, the sum of the exposure of the stacked lights.
    pub total_exposure: Option<f64>,
    pub camera: Option<String>,
    pub telescope: Option<String>,
    pub filter: Option<String>,
    /// Millimeters.
    pub focal_length: Option<f64>,
}

impl OverlayContext {
    /// The context of one image: its own header. A stack report adds the observation span and the total exposure through
    /// `first_day`, `last_day` and `total_exposure`; without it the image's own DATE-OBS and exposure stand in.
    pub fn from_metadata(metadata: &ImageMetadata) -> OverlayContext {
        let day = metadata.date_obs.as_deref().and_then(OverlayDay::from_iso);
        let card = |keyword: &str| {
            Self::text(
                metadata
                    .header_cards
                    .get(keyword)
                    .map(|raw| string_from_raw(raw)),
            )
        };
        OverlayContext {
            object_name: Self::text(metadata.object_name.clone()),
            first_day: day,
            last_day: day,
            total_exposure: metadata.exposure_time,
            camera: card("INSTRUME"),
            telescope: card("TELESCOP"),
            filter: Self::text(metadata.filter.clone()),
            focal_length: metadata.focal_length,
        }
    }

    /// A header string value without padding; `None` when nothing is left.
    fn text(value: Option<String>) -> Option<String> {
        let value = value?;
        let trimmed = trim_blanks(&value);
        (!trimmed.is_empty()).then(|| trimmed.to_string())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayPlaceholder {
    Object,
    Period,
    TotalTime,
    Camera,
    Telescope,
    Filter,
    FocalLength,
    Date,
}

/// Characters that only separate values; a line of nothing else is empty.
fn is_separator(c: char) -> bool {
    matches!(
        c,
        ' ' | '\t' | '·' | '•' | '|' | ',' | ';' | ':' | '/' | '–' | '—' | '-'
    )
}

fn is_blank_separator(c: char) -> bool {
    c == ' ' || c == '\t'
}

impl OverlayPlaceholder {
    pub const ALL: [OverlayPlaceholder; 8] = [
        OverlayPlaceholder::Object,
        OverlayPlaceholder::Period,
        OverlayPlaceholder::TotalTime,
        OverlayPlaceholder::Camera,
        OverlayPlaceholder::Telescope,
        OverlayPlaceholder::Filter,
        OverlayPlaceholder::FocalLength,
        OverlayPlaceholder::Date,
    ];

    /// The name between the braces.
    pub fn raw_value(self) -> &'static str {
        match self {
            OverlayPlaceholder::Object => "Objekt",
            OverlayPlaceholder::Period => "Zeitraum",
            OverlayPlaceholder::TotalTime => "Gesamtzeit",
            OverlayPlaceholder::Camera => "Kamera",
            OverlayPlaceholder::Telescope => "Teleskop",
            OverlayPlaceholder::Filter => "Filter",
            OverlayPlaceholder::FocalLength => "Brennweite",
            OverlayPlaceholder::Date => "Datum",
        }
    }

    /// The text this placeholder stands for; empty when the context lacks the value.
    pub fn value(self, context: &OverlayContext, language: OverlayLanguage) -> String {
        match self {
            OverlayPlaceholder::Object => context.object_name.clone().unwrap_or_default(),
            OverlayPlaceholder::Period => {
                Self::period(context.first_day, context.last_day, language)
            }
            OverlayPlaceholder::TotalTime => Self::total_time(context.total_exposure, language),
            OverlayPlaceholder::Camera => context.camera.clone().unwrap_or_default(),
            OverlayPlaceholder::Telescope => context.telescope.clone().unwrap_or_default(),
            OverlayPlaceholder::Filter => context.filter.clone().unwrap_or_default(),
            OverlayPlaceholder::FocalLength => {
                // A header value too large for a whole number (FOCALLEN = 1E300) leaves the placeholder empty.
                match context.focal_length {
                    Some(length) if length > 0.0 => match exact_integer(length.round()) {
                        Some(millimetres) => format!("{millimetres} mm"),
                        None => String::new(),
                    },
                    _ => String::new(),
                }
            }
            OverlayPlaceholder::Date => match context.first_day {
                Some(day) => match language {
                    OverlayLanguage::English => {
                        format!("{} {}, {}", language.month(day.month), day.day, day.year)
                    }
                    OverlayLanguage::German => {
                        format!("{}. {} {}", day.day, language.month(day.month), day.year)
                    }
                },
                None => String::new(),
            },
        }
    }

    // MARK: Filling a text

    /// The lines of `text` with every `{Name}` filled (names are not case sensitive; an unknown one stays as typed so a typo
    /// shows). A line that names a placeholder whose value is missing loses the separators that would dangle, and a line left
    /// with nothing but separators is dropped. A line without a placeholder is kept as it is, blank or not.
    pub fn resolve(text: &str, context: &OverlayContext, language: OverlayLanguage) -> Vec<String> {
        text.split('\n')
            .filter_map(|line| Self::fill(line, context, language))
            .collect()
    }

    fn fill(line: &str, context: &OverlayContext, language: OverlayLanguage) -> Option<String> {
        let mut result = String::new();
        let mut rest = line;
        let mut used_placeholder = false;
        let mut missing = false;
        while let Some(open) = rest.find('{') {
            result.push_str(&rest[..open]);
            let after_open = &rest[open + 1..];
            let placeholder = after_open.find('}').and_then(|close| {
                let name = &after_open[..close];
                OverlayPlaceholder::ALL
                    .into_iter()
                    .find(|placeholder| {
                        compare_ignoring_case(placeholder.raw_value(), name) == Ordering::Equal
                    })
                    .map(|placeholder| (placeholder, close))
            });
            let Some((placeholder, close)) = placeholder else {
                result.push('{');
                rest = after_open;
                continue;
            };
            used_placeholder = true;
            let value = placeholder.value(context, language);
            if value.is_empty() {
                missing = true;
            }
            result.push_str(&value);
            rest = &after_open[close + 1..];
        }
        result.push_str(rest);
        if !used_placeholder {
            return Some(result);
        }
        if missing {
            result = Self::trimming_separators(&result);
        }
        result.chars().any(char::is_alphanumeric).then_some(result)
    }

    /// Takes the separators and blanks off both ends, and shrinks a run of several separators in the middle to the first
    /// ("M 42 ·  · Ha" becomes "M 42 · Ha").
    fn trimming_separators(text: &str) -> String {
        let mut scalars: Vec<char> = text.chars().collect();
        while scalars.last().is_some_and(|&c| is_separator(c)) {
            scalars.pop();
        }
        let leading = scalars.iter().take_while(|&&c| is_separator(c)).count();
        scalars.drain(..leading);
        let mut result = String::new();
        let mut index = 0;
        while index < scalars.len() {
            if !is_separator(scalars[index]) {
                result.push(scalars[index]);
                index += 1;
                continue;
            }
            let mut end = index;
            while end < scalars.len() && is_separator(scalars[end]) {
                end += 1;
            }
            let run = &scalars[index..end];
            if let Some(first_mark) = run.iter().position(|&c| !is_blank_separator(c)) {
                result.extend(&run[..=first_mark]);
                if is_blank_separator(run[run.len() - 1]) {
                    result.push(' ');
                }
            } else {
                result.extend(run);
            }
            index = end;
        }
        result
    }

    // MARK: Values

    /// "March 2025", "March and April 2025", "December 2024 and January 2025" (in the language's own words).
    pub fn period(
        first: Option<OverlayDay>,
        last: Option<OverlayDay>,
        language: OverlayLanguage,
    ) -> String {
        let (Some(a), Some(b)) = (first.or(last), last.or(first)) else {
            return String::new();
        };
        let (from, to) = if a <= b { (a, b) } else { (b, a) };
        let month = |day: OverlayDay| language.month(day.month);
        if from.year == to.year && from.month == to.month {
            return format!("{} {}", month(from), from.year);
        }
        if from.year == to.year {
            return format!(
                "{} {}",
                Self::join(month(from), month(to), language),
                from.year
            );
        }
        Self::join(
            &format!("{} {}", month(from), from.year),
            &format!("{} {}", month(to), to.year),
            language,
        )
    }

    fn join(first: &str, second: &str, language: OverlayLanguage) -> String {
        trf_for("%@ and %@", language.language(), &[&first, &second])
    }

    /// "220 minutes", rounded to whole minutes, at least one.
    pub fn total_time(seconds: Option<f64>, language: OverlayLanguage) -> String {
        // A sum too large for a whole number of minutes (EXPTIME = 1E300, or +inf) leaves the placeholder empty.
        let Some(seconds) = seconds.filter(|seconds| *seconds > 0.0) else {
            return String::new();
        };
        let Some(rounded) = exact_integer((seconds / 60.0).round()) else {
            return String::new();
        };
        let minutes = rounded.max(1);
        if minutes == 1 {
            tr_for("1 minute", language.language())
        } else {
            trf_for("%lld minutes", language.language(), &[&minutes])
        }
    }
}

/// `Int(exactly:)` of Swift: the whole number a double holds, `None` for NaN, infinity and a value outside 64 bits.
fn exact_integer(value: f64) -> Option<i64> {
    (value.is_finite()
        && value.fract() == 0.0
        && (-9.223_372_036_854_775e18..9.223_372_036_854_775e18).contains(&value))
    .then_some(value as i64)
}

/// `caseInsensitiveCompare` of Foundation for the plain names compared here.
fn compare_ignoring_case(left: &str, right: &str) -> Ordering {
    left.to_lowercase().cmp(&right.to_lowercase())
}
