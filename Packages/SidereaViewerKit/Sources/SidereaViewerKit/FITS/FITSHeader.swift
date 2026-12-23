import Foundation

/// Translates between FITS header cards and `ImageMetadata`, shared by `FITSReader` and `FITSWriter`.
enum FITSHeader {
    /// Keywords that describe the data layout; the reader and writer handle them, they never become metadata.
    static let structuralKeywords: Set<String> = [
        "SIMPLE", "BITPIX", "NAXIS", "NAXIS1", "NAXIS2", "NAXIS3", "EXTEND", "BSCALE", "BZERO", "END", "ROWORDER",
    ]
    /// The keywords whose value `metadata` already holds in a typed field. These are written from the field and
    /// never as raw cards. A typed keyword whose field stayed empty because the value did not fit (BAYERPAT
    /// 'XTRANS', GAIN 'high', IMAGETYP 'Snapshot') is not covered: it travels as a raw card so it is not lost.
    /// BAYERPAT, XBAYROFF and YBAYROFF belong together — the offsets only mean something with a readable pattern.
    static func keywords(coveredBy metadata: ImageMetadata) -> Set<String> {
        var covered: Set<String> = []
        if metadata.bayerPattern != nil { covered.formUnion(["BAYERPAT", "XBAYROFF", "YBAYROFF"]) }
        if metadata.exposureTime != nil { covered.formUnion(["EXPTIME", "EXPOSURE"]) }
        if metadata.frameType != nil { covered.formUnion(["IMAGETYP", "FRAMETYP"]) }
        if metadata.gain != nil { covered.insert("GAIN") }
        if metadata.electronGain != nil { covered.insert("EGAIN") }
        if metadata.iso != nil { covered.insert("ISOSPEED") }
        if metadata.sensorTemperature != nil { covered.insert("CCD-TEMP") }
        if metadata.filter != nil { covered.insert("FILTER") }
        if metadata.dateObs != nil { covered.insert("DATE-OBS") }
        if metadata.pointing != nil { covered.formUnion(["RA", "DEC", "OBJCTRA", "OBJCTDEC"]) }
        if metadata.objectName != nil { covered.insert("OBJECT") }
        if metadata.focalLength != nil { covered.insert("FOCALLEN") }
        if metadata.pixelSize != nil { covered.formUnion(["XPIXSZ", "PIXSIZE1", "PIXSIZE"]) }
        if metadata.binning != nil { covered.formUnion(["XBINNING", "YBINNING"]) }
        if let wcs = metadata.wcs { covered.formUnion(worldCoordinateKeywords(coveredBy: wcs)) }
        return covered
    }

    /// The value part of a card (columns 11–80) without its comment. A quoted string may contain `/`,
    /// so the comment only starts after the closing quote.
    static func rawValue(inValueField field: Substring) -> String {
        let trimmed = field.drop { $0 == " " }
        guard trimmed.first == "'" else {
            return (field.split(separator: "/", maxSplits: 1, omittingEmptySubsequences: false).first ?? "")
                .trimmingCharacters(in: .whitespaces)
        }
        var index = trimmed.index(after: trimmed.startIndex)
        while index < trimmed.endIndex {
            if trimmed[index] == "'" {
                let next = trimmed.index(after: index)
                guard next < trimmed.endIndex, trimmed[next] == "'" else { return String(trimmed[...index]) }
                index = trimmed.index(after: next)   // '' is an escaped quote
            } else {
                index = trimmed.index(after: index)
            }
        }
        return String(trimmed)
    }

    /// A string value without quotes, escapes and trailing blanks; other values unchanged.
    static func string(fromRaw raw: String) -> String {
        guard raw.hasPrefix("'") else { return raw }
        return String(raw.dropFirst().dropLast(raw.count > 1 && raw.hasSuffix("'") ? 1 : 0))
            .replacingOccurrences(of: "''", with: "'")
            .trimmingCharacters(in: .whitespaces)
    }

    /// `fileRowOfTopRow` is the row in file order that became the buffer's top row (0, or height − 1 after
    /// the flip). BAYERPAT describes the cell at file position (XBAYROFF, YBAYROFF), so the buffer's pattern
    /// is that cell shifted to the buffer's top-left pixel. The world coordinates are converted into the buffer's pixel
    /// space (`WCS`): `imageHeight` is the buffer's height and `wcsRowsRunUp` says whether the card values count rows
    /// from the bottom (FITS, and XISF keywords, which follow FITS) or from the top (`ROWORDER = 'TOP-DOWN'`).
    static func metadata(
        from header: [String: String], fileRowOfTopRow: Int, imageHeight: Int, wcsRowsRunUp: Bool
    ) -> ImageMetadata {
        let string = { (keyword: String) in header[keyword].map(string(fromRaw:)) }
        let number = { (keyword: String) in string(keyword).flatMap(finiteNumber) }
        // The offsets keep NaN and infinity: `bayerOffset` tells a missing card (0) from an unusable one (no pattern).
        let offset = { (keyword: String) in string(keyword).flatMap(Double.init) }

        var metadata = ImageMetadata()
        // An unusable offset leaves the pattern unset, so the three cards survive as raw cards.
        if let pattern = string("BAYERPAT").flatMap(BayerPattern.init(fitsValue:)),
           let xOffset = bayerOffset(offset("XBAYROFF")), let yOffset = bayerOffset(offset("YBAYROFF")) {
            metadata.bayerPattern = pattern.shifted(x: xOffset, y: yOffset + fileRowOfTopRow)
        }
        metadata.exposureTime = number("EXPTIME").flatMap(exposure) ?? number("EXPOSURE").flatMap(exposure)
        metadata.frameType = (string("IMAGETYP") ?? string("FRAMETYP")).flatMap(FrameType.init(fitsValue:))
        metadata.gain = number("GAIN")
        metadata.electronGain = number("EGAIN")
        metadata.iso = number("ISOSPEED")
        metadata.sensorTemperature = number("CCD-TEMP")
        metadata.filter = string("FILTER")
        metadata.dateObs = string("DATE-OBS")
        metadata.pointing = pointing(from: header)
        metadata.objectName = string("OBJECT").flatMap { $0.isEmpty ? nil : $0 }
        metadata.focalLength = number("FOCALLEN").flatMap(positive)
        metadata.pixelSize = (number("XPIXSZ").flatMap(positive)) ?? number("PIXSIZE1").flatMap(positive) ?? number("PIXSIZE").flatMap(positive)
        metadata.binning = binning(from: header)
        metadata.wcs = worldCoordinates(from: header, imageHeight: imageHeight, rowsRunUp: wcsRowsRunUp)
        let covered = keywords(coveredBy: metadata)
        metadata.headerCards = header.filter { !structuralKeywords.contains($0.key) && !covered.contains($0.key) }
        return metadata
    }

    /// A real number from a header value: `D` counts as the exponent letter like `E` ("1.8D2" is 180), NaN and infinity are
    /// no numbers (a card like `GAIN = 1E999` or `EXPTIME = INF` would otherwise travel into every sum and every text).
    static func finiteNumber(_ text: String) -> Double? {
        let trimmed = text.trimmingCharacters(in: .whitespaces)
        let value = Double(trimmed) ?? Double(trimmed.replacingOccurrences(of: "D", with: "E").replacingOccurrences(of: "d", with: "e"))
        return value.flatMap { $0.isFinite ? $0 : nil }
    }

    /// An exposure time is not negative; a negative one would scale a dark backwards, so the card stays a raw card.
    static func exposure(_ value: Double) -> Double? { value >= 0 ? value : nil }

    /// A missing offset counts as 0. A present one must be a finite integer of sane size: `Int(_:)` traps on
    /// NaN, infinity and huge values, and a corrupt header must not crash the reader.
    private static func bayerOffset(_ value: Double?) -> Int? {
        guard let value else { return 0 }
        guard let offset = Int(exactly: value), abs(offset) <= 1_000_000 else { return nil }
        return offset
    }

    /// Cards for the metadata of an image whose rows are written bottom-up: the pattern is moved back to the
    /// file's first row, so reading the file again yields the same `bayerPattern`.
    /// `imageHeight` is the buffer's height for the world coordinates, which count rows from the bottom in the file.
    static func cards(for metadata: ImageMetadata, height: Int, imageHeight: Int) -> [String] {
        var cards: [String] = []
        if let pattern = metadata.bayerPattern {
            cards.append(card("BAYERPAT", quoted(pattern.shifted(x: 0, y: height - 1).rawValue.uppercased())))
            cards.append(card("XBAYROFF", "0"))
            cards.append(card("YBAYROFF", "0"))
        }
        if let value = metadata.exposureTime, let text = number(value) { cards.append(card("EXPTIME", text)) }
        if let value = metadata.frameType { cards.append(card("IMAGETYP", quoted(imageType(value)))) }
        if let value = metadata.gain, let text = number(value) { cards.append(card("GAIN", text)) }
        if let value = metadata.electronGain, let text = number(value) { cards.append(card("EGAIN", text)) }
        if let value = metadata.iso, let text = number(value) { cards.append(card("ISOSPEED", text)) }
        if let value = metadata.sensorTemperature, let text = number(value) { cards.append(card("CCD-TEMP", text)) }
        if let value = metadata.filter { cards.append(card("FILTER", quoted(value))) }
        if let value = metadata.dateObs { cards.append(card("DATE-OBS", quoted(value))) }
        cards += hintCards(for: metadata)
        if let wcs = metadata.wcs { cards += worldCoordinateCards(for: wcs, imageHeight: imageHeight) }
        let covered = keywords(coveredBy: metadata)
        for (keyword, raw) in metadata.headerCards.sorted(by: { $0.key < $1.key })
        where keyword.count <= 8 && !structuralKeywords.contains(keyword) && !covered.contains(keyword) {
            let line = card(keyword, raw)
            if line.count <= FITSReader.cardSize { cards.append(line) }
        }
        return cards
    }

    /// A fixed-format card: keyword in columns 1–8, "= ", strings left-aligned from column 11,
    /// other values right-aligned to column 30. Headers are ASCII, so anything else becomes "?".
    static func card(_ keyword: String, _ raw: String) -> String {
        let value = raw.hasPrefix("'") ? raw : String(repeating: " ", count: max(0, 20 - raw.count)) + raw
        let line = keyword.padding(toLength: 8, withPad: " ", startingAt: 0) + "= " + value
        return String(String.UnicodeScalarView(line.unicodeScalars.map { $0.isASCII ? $0 : "?" }))
    }

    /// A real number as FITS text: the standard allows only `E` or `D` as exponent letter, while Swift prints
    /// `3e-05`. FITS has no NaN or infinity, so those have no text and the card is left out.
    static func number(_ value: Double) -> String? {
        value.isFinite ? "\(value)".uppercased() : nil
    }

    /// A value above zero, for sizes and lengths: a zero or negative focal length would only mislead a solver.
    static func positive(_ value: Double) -> Double? { value > 0 ? value : nil }

    static func quoted(_ value: String) -> String {
        let escaped = value.replacingOccurrences(of: "'", with: "''")
        return "'" + escaped.padding(toLength: max(8, escaped.count), withPad: " ", startingAt: 0) + "'"
    }

    private static func imageType(_ type: FrameType) -> String {
        switch type {
        case .light: "Light"
        case .dark: "Dark"
        case .flat: "Flat"
        case .bias: "Bias"
        case .darkFlat: "Dark Flat"
        }
    }
}
