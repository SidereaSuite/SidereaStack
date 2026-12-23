//! Reading DATE-OBS and deciding which night a moment belongs to.
//!
//! Swift: `CaptureTime` in `Sessions.swift` and `StoredTimeZone.swift`. Plain integer math on the calendar, no formatters, so it is
//! cheap enough to run for every frame on every change of the Files panel. A [`Moment`] is a whole number of Unix seconds (UTC); the
//! Swift code works to the second as well, a fraction of a second in DATE-OBS is ignored.
//!
//! Time zones come from `jiff` with its bundled tz database, so no system tzdata is needed (Windows has none). The current zone of
//! the machine is never read here: every function takes the [`Zone`] it is asked for.
//!
//! Text for the screen follows the language of the interface ([`TextStyle::current`]): [`TextStyle::Gb`] (24-hour clock, "20 Apr 2026") and [`TextStyle::Us`] (12-hour
//! clock, "Apr 20, 2026"). The localized UI of the Rust app formats from the numbers it gets, these are the texts of tests, logs and
//! the project's English fallback.

use crate::l10n::tr;
use jiff::Timestamp;
use jiff::tz::{Offset, TimeZone};

/// Unix seconds, UTC: the Swift `Date` of DATE-OBS handling, to the whole second.
pub type Moment = i64;

const DAY: i64 = 86_400;

/// A time zone by its IANA identifier (Swift `TimeZone`). The tz database is bundled with the crate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Zone {
    identifier: String,
    zone: TimeZone,
}

impl Zone {
    /// UTC (Swift `TimeZone(identifier: "UTC")`).
    pub fn utc() -> Zone {
        Zone {
            identifier: tr("UTC"),
            zone: TimeZone::UTC,
        }
    }

    /// The zone of an IANA identifier ("Europe/Berlin"); `None` when it is unknown. A fixed offset written like Swift names it
    /// ("GMT+0200", "GMT-5") is read too, so a zone made by [`Zone::stored`] survives a round trip through its identifier.
    pub fn from_identifier(id: &str) -> Option<Zone> {
        if id.is_empty() {
            return None;
        }
        if let Some(offset) = fixed_gmt_offset(id) {
            return Zone::fixed(offset);
        }
        let zone = TimeZone::get(id).ok()?;
        Some(Zone {
            identifier: id.to_string(),
            zone,
        })
    }

    /// The zone a project, a report record or a host names by its identifier (Swift `TimeZone(storedIdentifier:)`). The Windows
    /// spellings of UTC ("Etc/UTC", "Etc/Zulu", ...) become plain "UTC", and "Etc/GMT+5" (POSIX sign: five hours *behind*) a fixed
    /// offset, on every platform, so a stored project reads alike everywhere.
    pub fn stored(id: &str) -> Option<Zone> {
        let zone = Zone::from_identifier(id)?;
        const UTC_NAMES: [&str; 6] = [
            "Etc/UTC",
            "Etc/UCT",
            "Etc/Universal",
            "Etc/Zulu",
            "Etc/GMT",
            "Etc/Greenwich",
        ];
        if UTC_NAMES.contains(&id) {
            return Some(Zone::utc());
        }
        if let Some(hours) = id
            .strip_prefix("Etc/GMT")
            .and_then(|rest| rest.parse::<i32>().ok())
            && (-14..=12).contains(&hours)
        {
            return Zone::fixed(-hours * 3600);
        }
        Some(zone)
    }

    /// The identifier the zone was made from; a fixed offset reads "GMT+0200".
    pub fn identifier(&self) -> &str {
        &self.identifier
    }

    /// The zone's offset to UTC in seconds at a moment (Swift `secondsFromGMT(for:)`). A moment outside the years 0..9999 reads as UTC.
    pub fn seconds_from_gmt(&self, at: Moment) -> i32 {
        self.offset_info(at).map_or(0, |(offset, _)| offset)
    }

    /// The zone's abbreviation at a moment as the tz database writes it ("CEST").
    fn abbreviation(&self, at: Moment) -> Option<String> {
        self.offset_info(at).map(|(_, name)| name)
    }

    fn offset_info(&self, at: Moment) -> Option<(i32, String)> {
        let timestamp = Timestamp::from_second(at).ok()?;
        let info = self.zone.to_offset_info(timestamp);
        Some((info.offset().seconds(), info.abbreviation().to_string()))
    }

    fn fixed(seconds: i32) -> Option<Zone> {
        if seconds == 0 {
            return Some(Zone::utc());
        }
        let offset = Offset::from_seconds(seconds).ok()?;
        let sign = if seconds < 0 { '-' } else { '+' };
        let magnitude = seconds.abs();
        Some(Zone {
            identifier: format!(
                "GMT{sign}{:02}{:02}",
                magnitude / 3600,
                magnitude % 3600 / 60
            ),
            zone: TimeZone::fixed(offset),
        })
    }
}

/// The seconds of "GMT+0200", "GMT-5", "GMT+05:30"; `None` for anything else.
fn fixed_gmt_offset(id: &str) -> Option<i32> {
    let rest = id.strip_prefix("GMT")?;
    let (sign, digits) = match rest.as_bytes().first()? {
        b'+' => (1, &rest[1..]),
        b'-' => (-1, &rest[1..]),
        _ => return None,
    };
    let digits: String = digits.chars().filter(|c| *c != ':').collect();
    if digits.is_empty() || digits.len() > 4 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (hours, minutes) = match digits.len() {
        1 | 2 => (digits.parse::<i32>().ok()?, 0),
        3 => (
            digits[..1].parse::<i32>().ok()?,
            digits[1..].parse::<i32>().ok()?,
        ),
        _ => (
            digits[..2].parse::<i32>().ok()?,
            digits[2..].parse::<i32>().ok()?,
        ),
    };
    (hours <= 14 && minutes < 60).then_some(sign * (hours * 3600 + minutes * 60))
}

/// Whether a clock time gets the zone's name behind it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OffsetMarking {
    /// Never: "02:40".
    Never,
    /// Only where the clock reading is not unique, the hour the clocks go back repeats: "02:40 CEST" and "02:40 CET".
    WhenAmbiguous,
    /// Always: the two ends of a span that crosses or ends in such an hour are written alike.
    Always,
}

/// How times and dates are written: the two English regions the project's tests use, and German.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TextStyle {
    /// en_GB: "21:14", "02:40 CEST", "20 Apr 2026". The default of the functions without a style parameter.
    #[default]
    Gb,
    /// en_US: "9:14 PM", "02:40 GMT+2" (written "2:40 AM GMT+2"), "Apr 20, 2026".
    Us,
    /// de_DE: "21:14", "02:40 MESZ", "20.04.2026".
    De,
}

impl TextStyle {
    /// The style of a locale identifier ("en_US", "en-US", "de_DE"): German is `De`, US English `Us`, everything else `Gb`.
    pub fn for_locale(identifier: &str) -> TextStyle {
        let normalized = identifier.replace('-', "_");
        if normalized == "de" || normalized.starts_with("de_") {
            TextStyle::De
        } else if normalized == "en" || normalized.starts_with("en_US") {
            TextStyle::Us
        } else {
            TextStyle::Gb
        }
    }

    /// The style of the language of the interface: what the screen writes dates and times in. English is `Gb` (the project's
    /// English), German is `De`.
    pub fn current() -> TextStyle {
        match stack_core::l10n::language() {
            stack_core::l10n::Language::English => TextStyle::Gb,
            stack_core::l10n::Language::German => TextStyle::De,
        }
    }
}

/// Reading DATE-OBS and deciding which night a moment belongs to (Swift `enum CaptureTime`).
pub struct CaptureTime;

impl CaptureTime {
    /// A DATE-OBS like "2026-04-20T22:15:03.250", "2026-04-20T22:15:03Z", "2026-04-20 22:15:03" or "2026-04-20" (midnight) as a
    /// UTC moment, to the second. A zero offset ("+00:00", "+0000", "-00:00") or a lower case "z" means UTC too. `None` for anything
    /// else, also for a value that names another zone ("...+02:00"): FITS dates mean UTC, so reading such a value as UTC would be
    /// wrong by hours and could put the frame into the wrong night, and a refused one shows up as "No Date". A leap second
    /// ("23:59:60") counts as the last second of its minute. This is the one reader of DATE-OBS.
    pub fn parse(date_obs: &str) -> Option<Moment> {
        let trimmed = date_obs.trim_matches(is_horizontal_space);
        let text = trimmed.as_bytes();
        let number = |from: usize, to: usize| -> Option<i64> {
            let digits = text.get(from..to)?;
            let mut value = 0i64;
            for &byte in digits {
                if !byte.is_ascii_digit() {
                    return None;
                }
                value = value * 10 + i64::from(byte - b'0');
            }
            Some(value)
        };
        let is = |index: usize, expected: u8| text.get(index) == Some(&expected);
        if text.len() < 10 || !is(4, b'-') || !is(7, b'-') {
            return None;
        }
        let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
        if !(1..=12).contains(&month) || !(1..=Self::days_in_month(year, month)).contains(&day) {
            return None;
        }
        let mut seconds = 0;
        let mut end = 10;
        if text.len() > 10 {
            if !(is(10, b'T') || is(10, b' ')) || !is(13, b':') || !is(16, b':') {
                return None;
            }
            let (hour, minute, second) = (number(11, 13)?, number(14, 16)?, number(17, 19)?);
            if hour >= 24 || minute >= 60 || second >= 61 {
                return None;
            }
            // 60 is a leap second; adding it as a whole second would move 23:59:60 into the next day.
            seconds = hour * 3600 + minute * 60 + second.min(59);
            end = 19;
            // A fraction of a second (not used) and a "Z" or a zero offset for UTC may follow; anything else is refused.
            if is(end, b'.') {
                end += 1;
                let digits = end;
                while text.get(end).is_some_and(u8::is_ascii_digit) {
                    end += 1;
                }
                if end == digits {
                    return None;
                }
            }
            if is(end, b'Z') || is(end, b'z') {
                end += 1;
            } else if is(end, b'+') || is(end, b'-') {
                // Only an offset of zero is UTC; every other offset stays refused.
                if !matches!(&text[end + 1..], b"00:00" | b"0000" | b"00") {
                    return None;
                }
                end = text.len();
            }
        }
        (end == text.len()).then(|| Self::days_from_civil(year, month, day) * DAY + seconds)
    }

    /// The night a moment belongs to, as the evening's date "yyyy-MM-dd". A night runs from local noon to the next local noon, so
    /// 22:00 and 03:00 the next morning are one night and noon starts the next. The local clock is read at the moment itself, which
    /// keeps noon at noon on the days the clocks change.
    pub fn night_of(moment: Moment, zone: &Zone) -> String {
        let local = local_seconds(moment, zone);
        let day = local.div_euclid(DAY);
        let second_of_day = local.rem_euclid(DAY);
        let (year, month, day_of_month) = Self::civil_from_days(if second_of_day < 12 * 3600 {
            day - 1
        } else {
            day
        });
        format!("{year:04}-{month:02}-{day_of_month:02}")
    }

    /// A moment as the time part of a file name, in UTC with a trailing Z ("20261025-003000Z"), so the name means one moment whatever
    /// zone the machine is in and the hour that repeats when the clocks go back does not make two runs share a name.
    pub fn file_stamp(moment: Moment) -> String {
        let day = moment.div_euclid(DAY);
        let second = moment.rem_euclid(DAY);
        let (year, month, day_of_month) = Self::civil_from_days(day);
        format!(
            "{year:04}{month:02}{day_of_month:02}-{:02}{:02}{:02}Z",
            second / 3600,
            second % 3600 / 60,
            second % 60
        )
    }

    /// The UTC calendar day of a moment, "yyyy-MM-dd".
    pub fn utc_day(moment: Moment) -> String {
        let (year, month, day) = Self::civil_from_days(moment.div_euclid(DAY));
        format!("{year:04}-{month:02}-{day:02}")
    }

    /// The local time of day of a moment in en_GB style ("21:14"). With `offset` the zone's name follows ("02:40 CEST").
    pub fn clock(moment: Moment, zone: &Zone, offset: OffsetMarking) -> String {
        Self::clock_styled(moment, zone, offset, TextStyle::current())
    }

    /// [`CaptureTime::clock`] in an English style: `Us` writes "9:14 PM" and names the zone "GMT+2".
    pub fn clock_styled(
        moment: Moment,
        zone: &Zone,
        offset: OffsetMarking,
        style: TextStyle,
    ) -> String {
        let second_of_day = local_seconds(moment, zone).rem_euclid(DAY);
        let (hour, minute) = (second_of_day / 3600, second_of_day % 3600 / 60);
        let text = match style {
            TextStyle::Gb | TextStyle::De => format!("{hour:02}:{minute:02}"),
            TextStyle::Us => {
                let shown = if hour % 12 == 0 { 12 } else { hour % 12 };
                format!(
                    "{shown}:{minute:02} {}",
                    if hour < 12 { "AM" } else { "PM" }
                )
            }
        };
        if offset == OffsetMarking::Always
            || (offset == OffsetMarking::WhenAmbiguous && Self::is_ambiguous(moment, zone))
        {
            format!("{text} {}", zone_name(moment, zone, style))
        } else {
            text
        }
    }

    /// The date of a moment in `zone` in the medium form ("20 Apr 2026"); the calendar day of the clock, not the night.
    pub fn display_date(moment: Moment, zone: &Zone) -> String {
        Self::display_date_styled(moment, zone, TextStyle::current())
    }

    /// [`CaptureTime::display_date`] in an English style: `Us` writes "Apr 20, 2026". Always the Gregorian calendar.
    pub fn display_date_styled(moment: Moment, zone: &Zone, style: TextStyle) -> String {
        let (year, month, day) = Self::civil_from_days(local_seconds(moment, zone).div_euclid(DAY));
        medium_date(year, month, day, style)
    }

    /// The evening of a night in the medium form ("20 Apr 2026"); `None` if `night` is no date.
    pub fn display_date_of_night(night: &str) -> Option<String> {
        Self::display_date_of_night_styled(night, TextStyle::current())
    }

    /// [`CaptureTime::display_date_of_night`] in an English style.
    pub fn display_date_of_night_styled(night: &str, style: TextStyle) -> Option<String> {
        if night.chars().count() != 10 {
            return None;
        }
        let moment = Self::parse(night)?;
        Some(Self::display_date_styled(moment, &Zone::utc(), style))
    }

    /// The real moment of a clock reading taken in `zone`. A camera RAW frame's DATE-OBS is the camera's wall clock, which `parse`
    /// reads as if it were UTC; this moves it by the zone's offset at that wall time, so it can be ordered against FITS frames, whose
    /// DATE-OBS is UTC. In the hour that repeats when the clocks go back the earlier of the two moments is taken (the offset from
    /// before the change); a reading the clocks skip when they go forward is read with the offset from before the change as well.
    pub fn moment_of_clock(clock: Moment, zone: &Zone) -> Moment {
        let (before, after) = offsets_around(clock, zone);
        for offset in [before, after] {
            let candidate = clock - i64::from(offset);
            if zone.seconds_from_gmt(candidate) == offset {
                return candidate;
            }
        }
        clock - i64::from(before)
    }

    /// Whether the local clock of this moment reads the same at another moment, which happens in the hour that repeats when the clocks
    /// go back ("02:30" exists twice on that night in Berlin).
    pub fn is_ambiguous(moment: Moment, zone: &Zone) -> bool {
        let wall = moment + i64::from(zone.seconds_from_gmt(moment));
        let (before, after) = offsets_around(wall, zone);
        before != after
            && [before, after]
                .iter()
                .all(|&offset| zone.seconds_from_gmt(wall - i64::from(offset)) == offset)
    }

    /// The number of days of a month of the proleptic Gregorian calendar; `month` is 1..=12.
    pub fn days_in_month(year: i64, month: i64) -> i64 {
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        match month {
            2 if leap => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        }
    }

    /// Days since 1970-01-01 of a proleptic Gregorian date.
    pub fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
        let y = if month <= 2 { year - 1 } else { year };
        let era = y.div_euclid(400);
        let year_of_era = y - era * 400;
        let day_of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        era * 146_097 + day_of_era - 719_468
    }

    /// The (year, month, day) of a day count since 1970-01-01.
    pub fn civil_from_days(days: i64) -> (i64, i64, i64) {
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let day_of_era = z - era * 146_097;
        let year_of_era =
            (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let shifted_month = (5 * day_of_year + 2) / 153;
        let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
        let month = if shifted_month < 10 {
            shifted_month + 3
        } else {
            shifted_month - 9
        };
        (year_of_era + era * 400 + i64::from(month <= 2), month, day)
    }
}

/// Whether `text` is a night: `yyyy-MM-dd` with a month 1..=12 and a day that exists in that month (Swift `MasterValidity.isNight`).
pub fn is_night(text: &str) -> bool {
    let parts: Vec<&str> = text.split('-').collect();
    let [year, month, day] = parts[..] else {
        return false;
    };
    if year.chars().count() != 4 || month.chars().count() != 2 || day.chars().count() != 2 {
        return false;
    }
    let (Ok(year), Ok(month), Ok(day)) = (
        year.parse::<i64>(),
        month.parse::<i64>(),
        day.parse::<i64>(),
    ) else {
        return false;
    };
    (1..=12).contains(&month) && day >= 1 && day <= CaptureTime::days_in_month(year, month)
}

/// Swift's `CharacterSet.whitespaces`: spaces and tabs, no line breaks.
fn is_horizontal_space(c: char) -> bool {
    c.is_whitespace()
        && !matches!(
            c,
            '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}'
        )
}

fn local_seconds(moment: Moment, zone: &Zone) -> i64 {
    moment + i64::from(zone.seconds_from_gmt(moment))
}

/// The zone's offset a day before and a day after a wall-clock reading, taken as if it were UTC (close enough to find the change).
fn offsets_around(wall: Moment, zone: &Zone) -> (i32, i32) {
    (
        zone.seconds_from_gmt(wall - DAY),
        zone.seconds_from_gmt(wall + DAY),
    )
}

/// The zone's short name at a moment: the tz database's abbreviation for the zones en_GB names that way, else "GMT+2".
fn zone_name(moment: Moment, zone: &Zone, style: TextStyle) -> String {
    if zone.identifier() == "UTC" {
        return tr("UTC");
    }
    if style == TextStyle::Gb
        && let Some(name) = zone.abbreviation(moment)
        && matches!(
            name.as_str(),
            "CET" | "CEST" | "EET" | "EEST" | "WET" | "WEST" | "GMT" | "BST" | "UTC"
        )
    {
        return name;
    }
    // de_DE names the central, eastern and western European zones in German.
    if style == TextStyle::De
        && let Some(name) = zone.abbreviation(moment)
    {
        let german = match name.as_str() {
            "CET" => Some("MEZ"),
            "CEST" => Some("MESZ"),
            "EET" => Some("OEZ"),
            "EEST" => Some("OESZ"),
            "WET" => Some("WEZ"),
            "WEST" => Some("WESZ"),
            "GMT" => Some("GMT"),
            _ => None,
        };
        if let Some(german) = german {
            return german.to_string();
        }
    }
    let offset = zone.seconds_from_gmt(moment);
    if offset == 0 {
        return "GMT".to_string();
    }
    let magnitude = offset.abs();
    let sign = if offset < 0 { '-' } else { '+' };
    match magnitude % 3600 / 60 {
        0 => format!("GMT{sign}{}", magnitude / 3600),
        minutes => format!("GMT{sign}{}:{minutes:02}", magnitude / 3600),
    }
}

fn medium_date(year: i64, month: i64, day: i64, style: TextStyle) -> String {
    const GB: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sept", "Oct", "Nov", "Dec",
    ];
    const US: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let index = usize::try_from(month - 1).unwrap_or(0).min(11);
    match style {
        TextStyle::Gb => format!("{day} {} {year}", GB[index]),
        TextStyle::Us => format!("{} {day}, {year}", US[index]),
        TextStyle::De => format!("{day:02}.{month:02}.{year}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn berlin() -> Zone {
        Zone::from_identifier("Europe/Berlin").expect("Berlin is in the bundled database")
    }

    fn moment(text: &str) -> Moment {
        CaptureTime::parse(text).unwrap_or_else(|| panic!("{text} is a date"))
    }

    fn night(text: &str, zone: &Zone) -> String {
        CaptureTime::night_of(moment(text), zone)
    }

    // --- CaptureNightTests (CaptureSessionTests.swift) ---

    #[test]
    fn the_night_runs_from_noon_to_noon() {
        let utc = Zone::utc();
        assert_eq!(night("2026-04-20T22:00:00", &utc), "2026-04-20");
        assert_eq!(night("2026-04-21T03:00:00", &utc), "2026-04-20");
        assert_eq!(night("2026-04-21T11:59:59", &utc), "2026-04-20");
        assert_eq!(night("2026-04-21T12:00:00", &utc), "2026-04-21");
        assert_eq!(night("2026-04-21T00:00:00", &utc), "2026-04-20");
    }

    #[test]
    fn the_night_is_counted_in_the_given_time_zone() {
        let berlin = berlin();
        // Berlin is UTC+2 in April: 09:59 UTC is 11:59 there, still the night before.
        assert_eq!(night("2026-04-20T09:59:59", &berlin), "2026-04-19");
        assert_eq!(night("2026-04-20T10:00:00", &berlin), "2026-04-20");
        // 23:30 UTC is 01:30 on the 21st in Berlin: still the night of the 20th.
        assert_eq!(night("2026-04-20T23:30:00", &berlin), "2026-04-20");
    }

    #[test]
    fn noon_stays_noon_on_the_day_the_clocks_change() {
        // 29 March 2026: Berlin jumps from 02:00 to 03:00 (UTC+1 to UTC+2) at 01:00 UTC.
        let berlin = berlin();
        assert_eq!(night("2026-03-29T09:59:59", &berlin), "2026-03-28");
        assert_eq!(night("2026-03-29T10:00:00", &berlin), "2026-03-29");
    }

    #[test]
    fn nights_cross_month_and_year_boundaries() {
        let utc = Zone::utc();
        assert_eq!(night("2026-01-01T02:00:00", &utc), "2025-12-31");
        assert_eq!(night("2026-03-01T01:00:00", &utc), "2026-02-28");
        assert_eq!(night("2028-03-01T01:00:00", &utc), "2028-02-29");
    }

    #[test]
    fn a_moment_before_the_epoch_floors_to_the_day_before() {
        // Negative seconds: the day and the second of the day must floor, not truncate toward zero.
        let utc = Zone::utc();
        assert_eq!(CaptureTime::night_of(-1, &utc), "1969-12-31");
        assert_eq!(CaptureTime::night_of(-DAY - 1, &utc), "1969-12-30");
        assert_eq!(CaptureTime::utc_day(-1), "1969-12-31");
        assert_eq!(CaptureTime::file_stamp(-1), "19691231-235959Z");
    }

    #[test]
    fn parses_the_forms_a_date_obs_comes_in() {
        let plain = moment("2026-04-20T22:15:03");
        assert_eq!(plain, 1_776_723_303);
        assert_eq!(moment("2026-04-20T22:15:03.250"), plain);
        assert_eq!(moment("2026-04-20T22:15:03Z"), plain);
        assert_eq!(moment("2026-04-20T22:15:03.250Z"), plain);
        assert_eq!(moment("2026-04-20 22:15:03"), plain);
        assert_eq!(moment(" 2026-04-20T22:15:03 "), plain);
        // A date alone means midnight.
        assert_eq!(moment("2026-04-20"), 1_776_643_200);
    }

    #[test]
    fn refuses_what_is_no_date() {
        assert!(CaptureTime::parse("2026-04-20T22:00:00").is_some());
        for text in [
            "",
            "yesterday",
            "2026-13-01T00:00:00",
            "2026-04-32",
            "2026-04-20T25:00:00",
            "20260420T220000",
            "2026-04",
            "2026-02-29",
            "2026-04-20T22:60:00",
            "2026-04-20T22:00:61",
            "2026-04-20T22:00",
            "2026-04-20\n",
            "２０２６-04-20",
        ] {
            assert_eq!(CaptureTime::parse(text), None, "{text:?}");
        }
        // Non-ASCII text must not panic on a byte boundary.
        assert_eq!(CaptureTime::parse("2026-04-20T22:15:03+äö"), None);
    }

    #[test]
    fn a_zone_offset_is_refused_instead_of_being_read_as_utc() {
        // A DATE-OBS means UTC. A value that names another zone cannot be read as that, and guessing would put the frame into the
        // wrong night, so it is no date and the frame lands in "No Date" where the user sees it.
        for text in [
            "2026-04-20T22:15:03+02:00",
            "2026-04-20T22:15:03-05:00",
            "2026-04-20T22:15:03+0200",
            "2026-04-20T22:15:03.250+02:00",
            "2026-04-20T22:15:03 UTC",
            "2026-04-20T22:15:03junk",
            "2026-04-20T22:15:03.",
            "2026-04-20T22:15:03,250",
            "2026-04-20Z",
            "2026-04-20 junk",
        ] {
            assert_eq!(CaptureTime::parse(text), None, "{text}");
        }
    }

    // --- CaptureTimeEdgeTests (TimeAndUnitFixesTests.swift) ---

    #[test]
    fn an_explicit_utc_offset_is_read() {
        let plain = moment("2026-04-20T22:15:03");
        assert_eq!(CaptureTime::parse("2026-04-20T22:15:03+00:00"), Some(plain));
        assert_eq!(CaptureTime::parse("2026-04-20T22:15:03-00:00"), Some(plain));
        assert_eq!(
            CaptureTime::parse("2026-04-20T22:15:03.250+0000"),
            Some(plain)
        );
        assert_eq!(CaptureTime::parse("2026-04-20T22:15:03z"), Some(plain));
        // Any other zone is still refused: it would put the frame into the wrong night.
        assert_eq!(CaptureTime::parse("2026-04-20T22:15:03+02:00"), None);
        assert_eq!(CaptureTime::parse("2026-04-20T22:15:03+00:30"), None);
        assert_eq!(CaptureTime::parse("2026-04-20T22:15:03+"), None);
    }

    #[test]
    fn a_leap_second_stays_on_its_day() {
        let leap = moment("2016-12-31T23:59:60");
        assert_eq!(leap, moment("2016-12-31T23:59:59"));
        assert_eq!(CaptureTime::utc_day(leap), "2016-12-31");
        assert_eq!(CaptureTime::night_of(leap, &berlin()), "2016-12-31");
    }

    // --- Clock text (CaptureClockTests.swift, CaptureSessionTests.swift) ---

    #[test]
    fn clock_text_is_the_local_time_of_the_frame() {
        let (berlin, utc) = (berlin(), Zone::utc());
        let clock =
            |text: &str, zone: &Zone| CaptureTime::clock(moment(text), zone, OffsetMarking::Never);
        assert_eq!(clock("2026-04-20T19:14:59", &berlin), "21:14");
        assert_eq!(clock("2026-04-20T19:14:59", &utc), "19:14");
        assert_eq!(clock("2026-04-20T22:05:00", &utc), "22:05");
        assert_eq!(clock("2026-04-20T00:07:00", &utc), "00:07");
    }

    #[test]
    fn clock_text_follows_the_us_hour_cycle() {
        let twelve_hour = |text: &str, zone: &Zone| {
            CaptureTime::clock_styled(moment(text), zone, OffsetMarking::Never, TextStyle::Us)
        };
        assert_eq!(twelve_hour("2026-04-20T19:14:59", &berlin()), "9:14 PM");
        assert_eq!(twelve_hour("2026-04-20T00:07:00", &Zone::utc()), "12:07 AM");
        assert_eq!(twelve_hour("2026-04-20T12:00:00", &Zone::utc()), "12:00 PM");
        assert_eq!(twelve_hour("2026-04-20T13:05:00", &Zone::utc()), "1:05 PM");
    }

    #[test]
    fn a_night_is_named_by_its_evening() {
        assert_eq!(
            CaptureTime::display_date_of_night("2026-04-20").as_deref(),
            Some("20 Apr 2026")
        );
        assert_eq!(
            CaptureTime::display_date_of_night("2026-11-05").as_deref(),
            Some("5 Nov 2026")
        );
        assert_eq!(CaptureTime::display_date_of_night("nonsense"), None);
        // Ten characters, but not a date; and a date that is longer than a night.
        assert_eq!(CaptureTime::display_date_of_night("2026-13-45"), None);
        assert_eq!(
            CaptureTime::display_date_of_night("2026-04-20T22:00:00"),
            None
        );
        assert_eq!(
            CaptureTime::display_date_of_night_styled("2026-04-20", TextStyle::Us).as_deref(),
            Some("Apr 20, 2026")
        );
    }

    #[test]
    fn a_date_is_always_written_in_the_gregorian_calendar() {
        // The Swift test checks th_TH (Buddhist 2569); the Rust texts have no other calendar.
        let text = CaptureTime::display_date_of_night("2026-04-20").unwrap_or_default();
        assert!(text.contains("2026") && !text.contains("2569"), "{text}");
    }

    #[test]
    fn the_two_english_styles_order_the_date_and_spell_september_as_their_region_does() {
        assert_eq!(
            CaptureTime::display_date_of_night("2026-09-05").as_deref(),
            Some("5 Sept 2026")
        );
        assert_eq!(
            CaptureTime::display_date_of_night_styled("2026-09-05", TextStyle::Us).as_deref(),
            Some("Sep 5, 2026")
        );
    }

    #[test]
    fn display_date_is_the_calendar_day_of_the_clock_not_the_night() {
        // 22:30 UTC on the 20th is 00:30 on the 21st in Berlin (CEST).
        let at = moment("2026-04-20T22:30:00");
        assert_eq!(CaptureTime::display_date(at, &berlin()), "21 Apr 2026");
        assert_eq!(CaptureTime::display_date(at, &Zone::utc()), "20 Apr 2026");
        assert_eq!(
            CaptureTime::display_date_styled(
                moment("2001-09-09T01:46:40"),
                &Zone::utc(),
                TextStyle::Us
            ),
            "Sep 9, 2001"
        );
    }

    // --- CaptureMomentTests (CaptureClockTests.swift) ---

    #[test]
    fn a_clock_reading_is_moved_by_the_zones_offset_at_that_wall_time() {
        let berlin = berlin();
        let moved = |text: &str, zone: &Zone| CaptureTime::moment_of_clock(moment(text), zone);
        assert_eq!(
            moved("2026-06-10T22:00:00", &berlin),
            moment("2026-06-10T20:00:00")
        );
        assert_eq!(
            moved("2026-12-10T22:00:00", &berlin),
            moment("2026-12-10T21:00:00")
        );
        assert_eq!(
            moved("2026-06-10T22:00:00", &Zone::utc()),
            moment("2026-06-10T22:00:00")
        );
    }

    #[test]
    fn the_hour_that_repeats_takes_the_earlier_moment_and_a_skipped_reading_the_offset_from_before_the_change()
     {
        let berlin = berlin();
        let moved = |text: &str| CaptureTime::moment_of_clock(moment(text), &berlin);
        // 2026-10-25: 03:00 CEST becomes 02:00 CET, so 02:40 happens at 00:40Z (CEST) and at 01:40Z (CET).
        assert_eq!(moved("2026-10-25T02:40:00"), moment("2026-10-25T00:40:00"));
        assert_eq!(moved("2026-10-25T02:10:00"), moment("2026-10-25T00:10:00"));
        // 2026-03-29: 02:00 CET becomes 03:00 CEST, the reading 02:30 does not exist; it is read with the offset from before (+1 h).
        assert_eq!(moved("2026-03-29T02:30:00"), moment("2026-03-29T01:30:00"));
    }

    #[test]
    fn only_the_repeated_hour_is_ambiguous() {
        let berlin = berlin();
        let ambiguous = |text: &str| CaptureTime::is_ambiguous(moment(text), &berlin);
        assert!(ambiguous("2026-10-25T00:40:00")); // 02:40 CEST
        assert!(ambiguous("2026-10-25T01:10:00")); // 02:10 CET
        assert!(!ambiguous("2026-10-24T23:59:00")); // 01:59 CEST
        assert!(!ambiguous("2026-10-25T02:00:00")); // 03:00 CET
        assert!(!ambiguous("2026-06-10T20:00:00"));
        assert!(!ambiguous("2026-03-29T01:30:00")); // 03:30 CEST, after the skipped hour
    }

    #[test]
    fn the_repeated_hour_shows_its_offset_and_any_other_time_does_not() {
        let berlin = berlin();
        let text = |utc: &str, style| {
            CaptureTime::clock_styled(moment(utc), &berlin, OffsetMarking::WhenAmbiguous, style)
        };
        assert_eq!(text("2026-10-25T00:40:00", TextStyle::Gb), "02:40 CEST");
        assert_eq!(text("2026-10-25T01:10:00", TextStyle::Gb), "02:10 CET");
        assert_eq!(text("2026-10-25T02:40:00", TextStyle::Gb), "03:40");
        assert_eq!(
            CaptureTime::clock(moment("2026-10-25T00:40:00"), &berlin, OffsetMarking::Never),
            "02:40"
        );
        // en_US names the zone by its offset.
        assert_eq!(text("2026-10-25T00:40:00", TextStyle::Us), "2:40 AM GMT+2");
        assert_eq!(text("2026-10-25T01:40:00", TextStyle::Us), "2:40 AM GMT+1");
    }

    #[test]
    fn the_offset_marking_always_names_the_zone() {
        let at = moment("2026-06-10T19:14:00");
        assert_eq!(
            CaptureTime::clock(at, &berlin(), OffsetMarking::Always),
            "21:14 CEST"
        );
        assert_eq!(
            CaptureTime::clock(at, &Zone::utc(), OffsetMarking::Always),
            "19:14 UTC"
        );
        let kolkata = Zone::from_identifier("Asia/Kolkata").expect("zone");
        assert_eq!(
            CaptureTime::clock(at, &kolkata, OffsetMarking::Always),
            "00:44 GMT+5:30"
        );
    }

    #[test]
    fn a_file_stamp_is_utc_with_a_z_whatever_the_zone_is() {
        assert_eq!(
            CaptureTime::file_stamp(moment("2026-10-25T00:30:00")),
            "20261025-003000Z"
        );
        assert_eq!(
            CaptureTime::file_stamp(moment("2026-01-02T23:59:59")),
            "20260102-235959Z"
        );
        assert_eq!(CaptureTime::file_stamp(0), "19700101-000000Z");
    }

    #[test]
    fn the_calendar_helpers_agree_with_each_other() {
        assert_eq!(CaptureTime::days_from_civil(1970, 1, 1), 0);
        assert_eq!(CaptureTime::civil_from_days(0), (1970, 1, 1));
        for days in [-800_000, -1, 0, 59, 60, 11_016, 20_000, 2_932_896] {
            let (year, month, day) = CaptureTime::civil_from_days(days);
            assert_eq!(CaptureTime::days_from_civil(year, month, day), days);
        }
        assert_eq!(CaptureTime::days_in_month(2028, 2), 29);
        assert_eq!(CaptureTime::days_in_month(2026, 2), 28);
        assert_eq!(CaptureTime::days_in_month(1900, 2), 28);
        assert_eq!(CaptureTime::days_in_month(2000, 2), 29);
        assert_eq!(CaptureTime::days_in_month(2026, 4), 30);
        assert_eq!(CaptureTime::days_in_month(2026, 12), 31);
    }

    // --- MasterValidityTests.isNight ---

    #[test]
    fn a_night_is_a_real_calendar_day_as_text() {
        assert!(is_night("2026-04-30") && is_night("2028-02-29"));
        assert!(!is_night("2026-02-29") && !is_night("2026-13-01") && !is_night("26-04-10"));
        assert!(!is_night("2026-4-10") && !is_night("") && !is_night("2026-04-31"));
        assert!(!is_night("2026-04-00") && !is_night("2026-00-10") && !is_night("2026-04-10-01"));
    }

    // --- Zone (StoredTimeZone.swift, SessionTimeZoneTests.swift) ---

    #[test]
    fn a_zone_knows_its_offset_and_when_it_changes() {
        let berlin = berlin();
        assert_eq!(berlin.identifier(), "Europe/Berlin");
        assert_eq!(berlin.seconds_from_gmt(moment("2026-01-10T12:00:00")), 3600);
        assert_eq!(berlin.seconds_from_gmt(moment("2026-06-10T12:00:00")), 7200);
        // 2026-03-29 01:00 UTC is the moment the clocks go forward.
        assert_eq!(berlin.seconds_from_gmt(moment("2026-03-29T00:59:59")), 3600);
        assert_eq!(berlin.seconds_from_gmt(moment("2026-03-29T01:00:00")), 7200);
        assert_eq!(
            Zone::utc().seconds_from_gmt(moment("2026-06-10T12:00:00")),
            0
        );
        let sydney = Zone::from_identifier("Australia/Sydney").expect("zone");
        assert_eq!(
            sydney.seconds_from_gmt(moment("2026-01-10T12:00:00")),
            11 * 3600
        );
        assert_eq!(
            sydney.seconds_from_gmt(moment("2026-07-10T12:00:00")),
            10 * 3600
        );
    }

    #[test]
    fn an_unknown_zone_is_none() {
        assert_eq!(Zone::from_identifier("Mars/Olympus_Mons"), None);
        assert_eq!(Zone::from_identifier(""), None);
        assert_eq!(Zone::stored("Mars/Olympus_Mons"), None);
        assert!(Zone::from_identifier("UTC").is_some());
    }

    #[test]
    fn a_stored_zone_gets_the_windows_spelling_of_utc_normalized() {
        for id in [
            "Etc/UTC",
            "Etc/UCT",
            "Etc/Universal",
            "Etc/Zulu",
            "Etc/GMT",
            "Etc/Greenwich",
        ] {
            let zone = Zone::stored(id).expect(id);
            assert_eq!(zone.identifier(), "UTC", "{id}");
            assert_eq!(zone, Zone::utc(), "{id}");
        }
        // The plain from_identifier keeps what it was given.
        assert_eq!(
            Zone::from_identifier("Etc/UTC")
                .map(|zone| zone.identifier().to_string())
                .as_deref(),
            Some("Etc/UTC")
        );
        assert_eq!(Zone::stored("Europe/Berlin"), Some(berlin()));
    }

    #[test]
    fn an_etc_gmt_zone_is_a_fixed_offset_with_the_sign_the_name_does_not_have() {
        // POSIX sign: Etc/GMT+5 is five hours behind UTC.
        let behind = Zone::stored("Etc/GMT+5").expect("zone");
        assert_eq!(behind.seconds_from_gmt(0), -5 * 3600);
        assert_eq!(behind.identifier(), "GMT-0500");
        let ahead = Zone::stored("Etc/GMT-12").expect("zone");
        assert_eq!(ahead.seconds_from_gmt(0), 12 * 3600);
        assert_eq!(ahead.identifier(), "GMT+1200");
        // The identifier it got reads back to the same zone.
        assert_eq!(Zone::from_identifier(behind.identifier()), Some(behind));
        // Outside what Windows produces ("Etc/GMT+12" is the last behind, "Etc/GMT-14" the last ahead) the zone stays as it is.
        assert_eq!(
            Zone::stored("Etc/GMT-14").map(|zone| zone.seconds_from_gmt(0)),
            Some(14 * 3600)
        );
        assert_eq!(
            Zone::stored("Etc/GMT+12").map(|zone| zone.seconds_from_gmt(0)),
            Some(-12 * 3600)
        );
    }

    #[test]
    fn a_fixed_offset_name_is_read_in_the_forms_swift_writes() {
        assert_eq!(
            Zone::from_identifier("GMT+0200").map(|zone| zone.seconds_from_gmt(0)),
            Some(7200)
        );
        assert_eq!(
            Zone::from_identifier("GMT-5").map(|zone| zone.seconds_from_gmt(0)),
            Some(-5 * 3600)
        );
        assert_eq!(
            Zone::from_identifier("GMT+05:30").map(|zone| zone.seconds_from_gmt(0)),
            Some(19_800)
        );
        assert_eq!(Zone::from_identifier("GMT+2500"), None);
        assert_eq!(Zone::from_identifier("GMT+abc"), None);
    }

    #[test]
    fn english_style_follows_the_locale_identifier() {
        assert_eq!(TextStyle::for_locale("en_US"), TextStyle::Us);
        assert_eq!(TextStyle::for_locale("en-US"), TextStyle::Us);
        assert_eq!(TextStyle::for_locale("en"), TextStyle::Us);
        assert_eq!(TextStyle::for_locale("en_GB"), TextStyle::Gb);
        assert_eq!(TextStyle::for_locale("fr_FR"), TextStyle::Gb);
        assert_eq!(TextStyle::for_locale("de_DE"), TextStyle::De);
        assert_eq!(TextStyle::for_locale("de"), TextStyle::De);
    }

    #[test]
    fn a_moment_outside_the_supported_years_reads_as_utc() {
        // A moment far outside the supported years reads as UTC instead of failing.
        assert_eq!(berlin().seconds_from_gmt(i64::MAX), 0);
        assert_eq!(berlin().seconds_from_gmt(i64::MIN), 0);
    }
}
