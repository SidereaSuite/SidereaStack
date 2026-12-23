import Foundation

/// A position on the celestial sphere in degrees (ICRS / J2000): right ascension 0..<360 and declination -90...90.
public struct SkyCoordinate: Sendable, Equatable, Hashable, Codable {
    public var ra: Double
    public var dec: Double

    /// Normalizes `ra` into 0..<360 and clamps `dec` to -90...90.
    public init(ra: Double, dec: Double) {
        self.ra = Self.normalizedRightAscension(ra)
        self.dec = min(max(dec, -90), 90)
    }

    public static func normalizedRightAscension(_ degrees: Double) -> Double {
        var value = degrees.truncatingRemainder(dividingBy: 360)
        if value < 0 { value += 360 }
        return value >= 360 ? 0 : value
    }

    /// The great-circle distance to `other` in degrees (Vincenty's form, accurate for tiny and for antipodal distances).
    public func angularSeparation(to other: SkyCoordinate) -> Double {
        let radians = Double.pi / 180
        let (dec1, dec2) = (dec * radians, other.dec * radians)
        let deltaRA = (other.ra - ra) * radians
        let numerator = hypot(cos(dec2) * sin(deltaRA), cos(dec1) * sin(dec2) - sin(dec1) * cos(dec2) * cos(deltaRA))
        let denominator = sin(dec1) * sin(dec2) + cos(dec1) * cos(dec2) * cos(deltaRA)
        return atan2(numerator, denominator) / radians
    }
}

// MARK: - Text

extension SkyCoordinate {
    /// Right ascension as hours, minutes and seconds in plain ASCII, e.g. `05h35m17.3s`. Locale independent: the
    /// decimal separator is always a dot. Rounding carries into the minutes and hours (59.96 s at one digit is 00.0 s
    /// of the next minute) and 24h wraps to 00h.
    public func rightAscensionText(fractionDigits: Int = 1) -> String {
        let parts = Self.sexagesimalParts(of: ra / 15, fractionDigits: fractionDigits, wrapAt: 24)
        return "\(Self.padded(parts.whole, width: 2))h\(Self.padded(parts.minutes, width: 2))m\(parts.seconds)s"
    }

    /// Declination as signed degrees, arcminutes and arcseconds in plain ASCII, e.g. `-05d23m28s`. The sign is always
    /// written (`+41d16m09s`), `d` stands for the degree sign.
    public func declinationText(fractionDigits: Int = 0) -> String {
        let parts = Self.sexagesimalParts(of: abs(dec), fractionDigits: fractionDigits, wrapAt: nil)
        let sign = dec < 0 && (parts.whole > 0 || parts.minutes > 0 || parts.seconds.contains(where: { $0 != "0" && $0 != "." })) ? "-" : "+"
        return "\(sign)\(Self.padded(parts.whole, width: 2))d\(Self.padded(parts.minutes, width: 2))m\(parts.seconds)s"
    }

    private static func sexagesimalParts(
        of value: Double, fractionDigits: Int, wrapAt limit: Int?
    ) -> (whole: Int, minutes: Int, seconds: String) {
        let digits = max(0, min(fractionDigits, 6))
        var scale = 1
        for _ in 0..<digits { scale *= 10 }
        // Everything in units of the last shown digit, so carries happen on integers.
        var units = Int((value * 3600 * Double(scale)).rounded())
        if let limit { units %= limit * 3600 * scale }
        let whole = units / (3600 * scale)
        let minutes = (units / (60 * scale)) % 60
        let secondUnits = units % (60 * scale)
        var seconds = padded(secondUnits / scale, width: 2)
        if digits > 0 { seconds += "." + padded(secondUnits % scale, width: digits) }
        return (whole, minutes, seconds)
    }

    private static func padded(_ number: Int, width: Int) -> String {
        let text = String(number)
        return String(repeating: "0", count: max(0, width - text.count)) + text
    }
}

// MARK: - Parsing

extension SkyCoordinate {
    /// A right ascension from text, in degrees. Sexagesimal text (`05 35 17.3`, `05:35:17`, `05h35m17.3s`) is hours, a
    /// single plain number (`83.82`) is degrees. Nil for anything else, for components out of range (hours 24 and up,
    /// minutes or seconds 60 and up) and for a negative value.
    public static func parseRightAscension(_ text: String) -> Double? {
        guard let (negative, parts) = components(of: text), !negative else { return nil }
        if parts.count == 1 {
            guard parts[0] >= 0, parts[0] <= 360 else { return nil }
            return normalizedRightAscension(parts[0])
        }
        guard parts[0] < 24, parts[1] < 60, parts.count < 3 || parts[2] < 60 else { return nil }
        return (parts[0] + parts[1] / 60 + (parts.count > 2 ? parts[2] / 3600 : 0)) * 15
    }

    /// A declination from text, in degrees. Sexagesimal text (`-05 23 28`, `+41:16:09`, `-00 30 00`) or a plain number
    /// (`-5.39`). The sign in front belongs to the whole value, so `-00 30 00` is -0.5° and not +0.5°. Nil for anything
    /// else and for values beyond ±90°.
    public static func parseDeclination(_ text: String) -> Double? {
        guard let (negative, parts) = components(of: text) else { return nil }
        var value = parts[0]
        if parts.count > 1 {
            guard parts[0] <= 90, parts[1] < 60, parts.count < 3 || parts[2] < 60 else { return nil }
            value = parts[0] + parts[1] / 60 + (parts.count > 2 ? parts[2] / 3600 : 0)
        }
        guard value <= 90 else { return nil }
        return negative ? -value : value
    }

    /// A position from a right ascension and a declination text (see `parseRightAscension` and `parseDeclination`).
    public init?(rightAscensionText: String, declinationText: String) {
        guard let ra = Self.parseRightAscension(rightAscensionText), let dec = Self.parseDeclination(declinationText) else { return nil }
        self.init(ra: ra, dec: dec)
    }

    /// The sign and one to three non-negative numbers of a coordinate text, split at blanks, colons and the unit letters
    /// h, m, s, d, the degree sign, and the prime marks.
    private static func components(of text: String) -> (negative: Bool, parts: [Double])? {
        var rest = text.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        var negative = false
        if let sign = rest.first, sign == "+" || sign == "-" {
            negative = sign == "-"
            rest.removeFirst()
        }
        let separators = CharacterSet(charactersIn: " \t:hmsd°'\"")
        let tokens = rest.components(separatedBy: separators).filter { !$0.isEmpty }
        guard (1...3).contains(tokens.count) else { return nil }
        var parts: [Double] = []
        for token in tokens {
            // A sign inside the text ("5 -3 2") or non-numeric text is no coordinate; Double() also accepts "nan" and "inf".
            guard let first = token.unicodeScalars.first, CharacterSet.decimalDigits.contains(first) || first == ".",
                  let number = Double(token), number.isFinite else { return nil }
            parts.append(number)
        }
        return (negative, parts)
    }
}
