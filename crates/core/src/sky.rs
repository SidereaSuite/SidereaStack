//! Swift: `SkyCoordinate`, with the sexagesimal text and parsing half (SIDEREA-235: the FITS pointing cards need it).

/// A position on the celestial sphere in degrees (ICRS / J2000): right ascension 0..<360 and declination -90...90.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SkyCoordinate {
    pub ra: f64,
    pub dec: f64,
}

impl SkyCoordinate {
    /// Normalizes `ra` into 0..<360 and clamps `dec` to -90...90.
    pub fn new(ra: f64, dec: f64) -> SkyCoordinate {
        SkyCoordinate {
            ra: SkyCoordinate::normalized_right_ascension(ra),
            dec: dec.clamp(-90.0, 90.0),
        }
    }

    pub fn normalized_right_ascension(degrees: f64) -> f64 {
        let mut value = degrees % 360.0;
        if value < 0.0 {
            value += 360.0;
        }
        if value >= 360.0 { 0.0 } else { value }
    }

    /// The great-circle distance to `other` in degrees (Vincenty's form, accurate for tiny and for antipodal distances).
    pub fn angular_separation(&self, other: &SkyCoordinate) -> f64 {
        let radians = std::f64::consts::PI / 180.0;
        let (dec1, dec2) = (self.dec * radians, other.dec * radians);
        let delta_ra = (other.ra - self.ra) * radians;
        let numerator = (dec2.cos() * delta_ra.sin())
            .hypot(dec1.cos() * dec2.sin() - dec1.sin() * dec2.cos() * delta_ra.cos());
        let denominator = dec1.sin() * dec2.sin() + dec1.cos() * dec2.cos() * delta_ra.cos();
        numerator.atan2(denominator) / radians
    }
}

// MARK: Text

/// Whole units, minutes and seconds of a value in hours or degrees, rounded to `fraction_digits` of the seconds.
struct SexagesimalParts {
    whole: i64,
    minutes: i64,
    seconds: String,
}

fn padded(number: i64, width: usize) -> String {
    format!("{number:0width$}")
}

fn sexagesimal_parts(value: f64, fraction_digits: usize, wrap_at: Option<i64>) -> SexagesimalParts {
    let digits = fraction_digits.min(6);
    let scale = 10_i64.pow(digits as u32);
    // Everything in units of the last shown digit, so carries happen on integers.
    let mut units = (value * 3600.0 * scale as f64).round() as i64;
    if let Some(limit) = wrap_at {
        units %= limit * 3600 * scale;
    }
    let whole = units / (3600 * scale);
    let minutes = (units / (60 * scale)) % 60;
    let second_units = units % (60 * scale);
    let mut seconds = padded(second_units / scale, 2);
    if digits > 0 {
        seconds.push('.');
        seconds.push_str(&padded(second_units % scale, digits));
    }
    SexagesimalParts {
        whole,
        minutes,
        seconds,
    }
}

impl SkyCoordinate {
    /// Right ascension as hours, minutes and seconds in plain ASCII, e.g. `05h35m17.3s`. Locale independent: the
    /// decimal separator is always a dot. Rounding carries into the minutes and hours (59.96 s at one digit is 00.0 s
    /// of the next minute) and 24h wraps to 00h.
    pub fn right_ascension_text(&self, fraction_digits: usize) -> String {
        let parts = sexagesimal_parts(self.ra / 15.0, fraction_digits, Some(24));
        format!(
            "{}h{}m{}s",
            padded(parts.whole, 2),
            padded(parts.minutes, 2),
            parts.seconds
        )
    }

    /// Declination as signed degrees, arcminutes and arcseconds in plain ASCII, e.g. `-05d23m28s`. The sign is always
    /// written (`+41d16m09s`), `d` stands for the degree sign.
    pub fn declination_text(&self, fraction_digits: usize) -> String {
        let parts = sexagesimal_parts(self.dec.abs(), fraction_digits, None);
        let is_zero = parts.whole == 0
            && parts.minutes == 0
            && parts.seconds.chars().all(|c| c == '0' || c == '.');
        let sign = if self.dec < 0.0 && !is_zero { '-' } else { '+' };
        format!(
            "{sign}{}d{}m{}s",
            padded(parts.whole, 2),
            padded(parts.minutes, 2),
            parts.seconds
        )
    }

    /// A right ascension from text, in degrees. Sexagesimal text (`05 35 17.3`, `05:35:17`, `05h35m17.3s`) is hours, a
    /// single plain number (`83.82`) is degrees. `None` for anything else, for components out of range (hours 24 and
    /// up, minutes or seconds 60 and up) and for a negative value.
    pub fn parse_right_ascension(text: &str) -> Option<f64> {
        let (negative, parts) = coordinate_components(text)?;
        if negative {
            return None;
        }
        if parts.len() == 1 {
            return (0.0..=360.0)
                .contains(&parts[0])
                .then(|| SkyCoordinate::normalized_right_ascension(parts[0]));
        }
        if !(parts[0] < 24.0 && parts[1] < 60.0 && (parts.len() < 3 || parts[2] < 60.0)) {
            return None;
        }
        let seconds = parts.get(2).map_or(0.0, |seconds| seconds / 3600.0);
        Some((parts[0] + parts[1] / 60.0 + seconds) * 15.0)
    }

    /// A declination from text, in degrees. Sexagesimal text (`-05 23 28`, `+41:16:09`, `-00 30 00`) or a plain number
    /// (`-5.39`). The sign in front belongs to the whole value, so `-00 30 00` is -0.5 degrees and not +0.5. `None`
    /// for anything else and for values beyond 90 degrees.
    pub fn parse_declination(text: &str) -> Option<f64> {
        let (negative, parts) = coordinate_components(text)?;
        let mut value = parts[0];
        if parts.len() > 1 {
            if !(parts[0] <= 90.0 && parts[1] < 60.0 && (parts.len() < 3 || parts[2] < 60.0)) {
                return None;
            }
            let seconds = parts.get(2).map_or(0.0, |seconds| seconds / 3600.0);
            value = parts[0] + parts[1] / 60.0 + seconds;
        }
        if value > 90.0 {
            return None;
        }
        Some(if negative { -value } else { value })
    }

    /// A position from a right ascension and a declination text (see [`SkyCoordinate::parse_right_ascension`] and
    /// [`SkyCoordinate::parse_declination`]).
    pub fn from_texts(right_ascension: &str, declination: &str) -> Option<SkyCoordinate> {
        let ra = SkyCoordinate::parse_right_ascension(right_ascension)?;
        let dec = SkyCoordinate::parse_declination(declination)?;
        Some(SkyCoordinate::new(ra, dec))
    }
}

/// The sign and one to three non-negative numbers of a coordinate text, split at blanks, colons and the unit letters
/// h, m, s, d, the degree sign, and the prime marks.
fn coordinate_components(text: &str) -> Option<(bool, Vec<f64>)> {
    let lowered = text.trim().to_lowercase();
    let (negative, rest) = match lowered.chars().next() {
        Some(sign @ ('+' | '-')) => (sign == '-', &lowered[1..]),
        _ => (false, lowered.as_str()),
    };
    let tokens: Vec<&str> = rest
        .split(|c: char| {
            matches!(
                c,
                ' ' | '\t' | ':' | 'h' | 'm' | 's' | 'd' | '\u{b0}' | '\'' | '"'
            )
        })
        .filter(|token| !token.is_empty())
        .collect();
    if !(1..=3).contains(&tokens.len()) {
        return None;
    }
    let mut parts = Vec::with_capacity(3);
    for token in tokens {
        // A sign inside the text ("5 -3 2") or non-numeric text is no coordinate; `parse` also accepts "nan" and "inf".
        let first = token.chars().next()?;
        if !(first.is_ascii_digit() || first == '.') {
            return None;
        }
        let number: f64 = token.parse().ok()?;
        if !number.is_finite() {
            return None;
        }
        parts.push(number);
    }
    Some((negative, parts))
}
