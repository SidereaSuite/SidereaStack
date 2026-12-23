//! Swift: the formatting helpers of `LibRawReader`. FITS number and string text, and the camera's clock reading.

/// A FITS number: integers without a fraction.
pub(crate) fn number(value: f64) -> String {
    if value == value.round() && value.abs() < 1e15 {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

/// A FITS string value: quoted, embedded quotes doubled.
pub(crate) fn fits_string(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

/// `YYYY-MM-DDThh:mm:ss` in UTC, like FITS DATE-OBS.
pub(crate) fn iso_date(unix_time: i64) -> String {
    let (year, month, day) = civil_from_days(unix_time.div_euclid(86_400));
    let seconds = unix_time.rem_euclid(86_400);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}",
        seconds / 3600,
        seconds % 3600 / 60,
        seconds % 60
    )
}

/// "2026:03:29 02:30:00" read as if it were UTC; `None` for anything else.
pub(crate) fn unix_time_of_exif_clock(text: &str) -> Option<i64> {
    let parts: Vec<i64> = text
        .split([':', ' '])
        .filter(|part| !part.is_empty())
        .map(|part| part.parse::<i64>())
        .collect::<Result<_, _>>()
        .ok()?;
    if parts.len() != 6 || text.chars().count() != 19 {
        return None;
    }
    let valid = (1..=12).contains(&parts[1])
        && (1..=31).contains(&parts[2])
        && (0..24).contains(&parts[3])
        && (0..60).contains(&parts[4])
        && (0..61).contains(&parts[5]);
    valid.then(|| {
        days_from_civil(parts[0], parts[1], parts[2]) * 86_400
            + parts[3] * 3600
            + parts[4] * 60
            + parts[5]
    })
}

/// The camera's clock reading for LibRaw's capture timestamp, as `YYYY-MM-DDThh:mm:ss`. LibRaw turns the EXIF date (camera
/// clock, no time zone) into a timestamp with `mktime`, i.e. in the host's time zone; adding that offset back gives the
/// same clock reading on every machine, except for a reading the host's zone skips (02:30 on the day the clocks go
/// forward), which `mktime` moves to the next hour. So the EXIF text itself (`exif_clock`) is used where there is one and
/// it agrees with the timestamp to within the hours such a gap takes; a text that is further off is another tag's reading
/// and does not count. The camera's own time zone is unknown, so DATE-OBS is the camera clock, not UTC.
///
/// `host_offset` is the host's offset from UTC in seconds at a timestamp.
pub(crate) fn camera_clock(
    timestamp: i64,
    exif_clock: Option<&str>,
    host_offset: impl Fn(i64) -> i64,
) -> String {
    let offset = host_offset(timestamp);
    if let Some(written) = exif_clock.and_then(unix_time_of_exif_clock)
        && (written - (timestamp + offset)).abs() <= 7200
    {
        return iso_date(written);
    }
    iso_date(timestamp + offset)
}

/// The host's offset from UTC at a timestamp, from its local time; 0 if the host cannot tell.
pub(crate) fn host_offset(timestamp: i64) -> i64 {
    match stack_libraw::host_local_time(timestamp) {
        Some([year, month, day, hour, minute, second]) => {
            let local = days_from_civil(i64::from(year), i64::from(month), i64::from(day)) * 86_400
                + i64::from(hour) * 3600
                + i64::from(minute) * 60
                + i64::from(second);
            local - timestamp
        }
        None => 0,
    }
}

/// Days since 1970-01-01 of a proleptic Gregorian date (Howard Hinnant's algorithm).
pub(crate) fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let day_of_year = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_part = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_part + 2) / 5 + 1;
    let month = if month_part < 10 {
        month_part + 3
    } else {
        month_part - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_drops_the_fraction_of_whole_values() {
        assert_eq!(number(200.0), "200");
        assert_eq!(number(0.0), "0");
        assert_eq!(number(-3.0), "-3");
        assert_eq!(number(4095.0), "4095");
        assert_eq!(number(0.0125), "0.0125");
        assert_eq!(number(2047.5), "2047.5");
    }

    #[test]
    fn fits_string_quotes_and_doubles_embedded_apostrophes() {
        assert_eq!(fits_string("Nikon D40"), "'Nikon D40'");
        assert_eq!(fits_string("O'Brien's D40"), "'O''Brien''s D40'");
        assert_eq!(fits_string(""), "''");
    }

    #[test]
    fn iso_date_is_utc() {
        assert_eq!(iso_date(0), "1970-01-01T00:00:00");
        assert_eq!(iso_date(1_000_000_000), "2001-09-09T01:46:40");
        assert_eq!(iso_date(1_577_271_021), "2019-12-25T10:50:21");
    }

    /// Berlin: UTC+1, UTC+2 from 2026-03-29 01:00Z to 2026-10-25 01:00Z.
    fn berlin(timestamp: i64) -> i64 {
        let start = days_from_civil(2026, 3, 29) * 86_400 + 3600;
        let end = days_from_civil(2026, 10, 25) * 86_400 + 3600;
        if (start..end).contains(&timestamp) {
            7200
        } else {
            3600
        }
    }

    /// What LibRaw's `mktime` makes of a clock reading on a host in Berlin: 02:30 on 2026-03-29 does not exist and is read
    /// as 03:30 summer time (01:30 UTC); the doubled 02:30 of 2026-10-25 is read as the first one (00:30 UTC).
    const SPRING_GAP: i64 = 20_541 * 86_400 + 3600 + 30 * 60;
    const AUTUMN_DOUBLE_HOUR: i64 = 20_751 * 86_400 + 30 * 60;

    #[test]
    fn the_camera_clock_undoes_the_host_time_zone_of_the_timestamp() {
        // 2019-12-25 11:50:21 on a machine in Berlin (UTC+1), in UTC and in New York (UTC-5).
        assert_eq!(
            camera_clock(1_577_271_021, None, |_| 3600),
            "2019-12-25T11:50:21"
        );
        assert_eq!(
            camera_clock(1_577_274_621, None, |_| 0),
            "2019-12-25T11:50:21"
        );
        assert_eq!(
            camera_clock(1_577_292_621, None, |_| -18_000),
            "2019-12-25T11:50:21"
        );
    }

    #[test]
    fn the_constants_of_the_test_are_those_days() {
        assert_eq!(days_from_civil(2026, 3, 29), 20_541);
        assert_eq!(days_from_civil(2026, 10, 25), 20_751);
    }

    #[test]
    fn the_camera_clock_survives_the_spring_gap_and_the_autumn_double_hour() {
        // 02:30 does not exist in Berlin on 2026-03-29: the timestamp alone reads back as 03:30, the EXIF text knows better.
        let gap = SPRING_GAP;
        assert_eq!(camera_clock(gap, None, berlin), "2026-03-29T03:30:00");
        assert_eq!(
            camera_clock(gap, Some("2026:03:29 02:30:00"), berlin),
            "2026-03-29T02:30:00"
        );
        // The hour after the gap and the double hour of the autumn read as written, with or without the text.
        let after = SPRING_GAP;
        assert_eq!(
            camera_clock(after, Some("2026:03:29 03:30:00"), berlin),
            "2026-03-29T03:30:00"
        );
        let autumn = AUTUMN_DOUBLE_HOUR;
        assert_eq!(
            camera_clock(autumn, Some("2026:10:25 02:30:00"), berlin),
            "2026-10-25T02:30:00"
        );
        assert_eq!(camera_clock(autumn, None, berlin), "2026-10-25T02:30:00");
        // A text that is hours or days away from the timestamp is another tag's reading: the timestamp decides.
        assert_eq!(
            camera_clock(gap, Some("2019:01:01 00:00:00"), berlin),
            "2026-03-29T03:30:00"
        );
        assert_eq!(
            camera_clock(gap, Some("not a date at all"), berlin),
            "2026-03-29T03:30:00"
        );
    }

    #[test]
    fn an_exif_clock_needs_nineteen_characters_and_valid_fields() {
        assert!(unix_time_of_exif_clock("2019:12:25 11:50:21").is_some());
        assert!(unix_time_of_exif_clock("2019:13:25 11:50:21").is_none());
        assert!(unix_time_of_exif_clock("2019:12:25 24:50:21").is_none());
        assert!(unix_time_of_exif_clock("2019:12:25 11:50").is_none());
        assert!(unix_time_of_exif_clock("").is_none());
    }
}
