import Foundation

/// World coordinates and pointing hints in a header: `WCS` and the optional fields of `ImageMetadata` they come from.
/// Shared by FITS and XISF, whose `<FITSKeyword>` elements go through the same code.
extension FITSHeader {
    // MARK: Reading

    /// The pointing of the telescope: `RA`/`DEC` (degrees, or sexagesimal text) first, else `OBJCTRA`/`OBJCTDEC`
    /// (sexagesimal hours and degrees, or degrees). Both halves must be readable.
    static func pointing(from header: [String: String]) -> SkyCoordinate? {
        for (raKeyword, decKeyword) in [("RA", "DEC"), ("OBJCTRA", "OBJCTDEC")] {
            if let ra = header[raKeyword].map(string(fromRaw:)), let dec = header[decKeyword].map(string(fromRaw:)),
               let position = SkyCoordinate(rightAscensionText: ra, declinationText: dec) {
                return position
            }
        }
        return nil
    }

    /// `XBINNING` and `YBINNING`; when only one is there, it counts for both axes. Whole numbers of 1 and more only.
    static func binning(from header: [String: String]) -> PixelBinning? {
        let read = { (keyword: String) -> Int? in
            header[keyword].map(string(fromRaw:)).flatMap(finiteNumber).flatMap { Int(exactly: $0) }.flatMap { $0 >= 1 ? $0 : nil }
        }
        guard let x = read("XBINNING") ?? read("YBINNING") else { return nil }
        return PixelBinning(x: x, y: read("YBINNING") ?? x)
    }

    /// The gnomonic WCS of the header (`RA---TAN`/`DEC--TAN`, with or without the `-SIP` suffix) in the pixel space of
    /// the buffer, or nil when the header has none or one Siderea cannot use: another projection, a frame other than
    /// ICRS or FK5 J2000, units other than degrees, a missing or unreadable reference point, a matrix that cannot be
    /// inverted, an unreadable or partial SIP polynomial. The cards of such a WCS stay raw cards.
    ///
    /// The matrix may come as `CDi_j`, as `CDELTi` with `PCi_j`, or as `CDELTi` with `CROTA2` (Greisen & Calabretta
    /// 2002, section 6.1 and appendix; Calabretta & Greisen 2002, section 2.1.2). `CDi_j` wins when several are there.
    static func worldCoordinates(from header: [String: String], imageHeight: Int, rowsRunUp: Bool) -> WCS? {
        let text = { (keyword: String) in header[keyword].map(string(fromRaw:)) }
        let number = { (keyword: String) in text(keyword).flatMap(finiteNumber) }
        guard let type1 = text("CTYPE1")?.uppercased(), let type2 = text("CTYPE2")?.uppercased() else { return nil }
        let hasSIPSuffix: Bool
        switch (type1, type2) {
        case ("RA---TAN", "DEC--TAN"): hasSIPSuffix = false
        case ("RA---TAN-SIP", "DEC--TAN-SIP"): hasSIPSuffix = true
        default: return nil
        }
        // ICRS and FK5 (J2000) differ by tens of milliarcseconds; every other frame or equinox would shift stars.
        if let system = (text("RADESYS") ?? text("RADECSYS"))?.uppercased(), system != "ICRS", system != "FK5" { return nil }
        if header["EQUINOX"] != nil {
            guard let equinox = number("EQUINOX"), abs(equinox - 2000) < 1e-6 else { return nil }
        }
        for keyword in ["CUNIT1", "CUNIT2"] {
            if let unit = text(keyword), unit.lowercased() != "deg" { return nil }
        }
        guard let ra = number("CRVAL1"), let dec = number("CRVAL2"), abs(dec) <= 90,
              let pixelX = number("CRPIX1"), let pixelY = number("CRPIX2") else { return nil }
        // LONPOLE only matters at the pole itself; any other value than the default would turn the picture.
        if header["LONPOLE"] != nil {
            guard let longitudePole = number("LONPOLE"), longitudePole == (dec >= 90 ? 0 : 180) else { return nil }
        }
        guard let cd = linearMatrix(from: header, number: number),
              cd.determinant != 0, cd.determinant.isFinite, cd.inverse != nil else { return nil }

        var sip: WCS.SIP?
        if hasSIPSuffix {
            guard let found = sipDistortion(from: header, number: number) else { return nil }
            sip = found
        }
        let file = WCS(crval: SkyCoordinate(ra: ra, dec: dec), crpix: WCS.PixelPoint(x: pixelX, y: pixelY), cd: cd, sip: sip)
        return WCS.fromFITS(file, imageHeight: imageHeight, rowsRunUp: rowsRunUp)
    }

    private static func linearMatrix(from header: [String: String], number: (String) -> Double?) -> WCS.Matrix? {
        func entries(_ keywords: [String], defaults: [Double]) -> [Double]? {
            var values = defaults
            for (index, keyword) in keywords.enumerated() where header[keyword] != nil {
                guard let value = number(keyword) else { return nil }
                values[index] = value
            }
            return values
        }
        let cdKeywords = ["CD1_1", "CD1_2", "CD2_1", "CD2_2"]
        if cdKeywords.contains(where: { header[$0] != nil }) {
            // Entries missing from a CD matrix are 0.
            guard let cd = entries(cdKeywords, defaults: [0, 0, 0, 0]) else { return nil }
            return WCS.Matrix(m11: cd[0], m12: cd[1], m21: cd[2], m22: cd[3])
        }
        guard header["CDELT1"] != nil, header["CDELT2"] != nil, let cdelt1 = number("CDELT1"), let cdelt2 = number("CDELT2") else { return nil }
        let pcKeywords = ["PC1_1", "PC1_2", "PC2_1", "PC2_2"]
        if pcKeywords.contains(where: { header[$0] != nil }) {
            guard let pc = entries(pcKeywords, defaults: [1, 0, 0, 1]) else { return nil }
            return WCS.Matrix(m11: cdelt1 * pc[0], m12: cdelt1 * pc[1], m21: cdelt2 * pc[2], m22: cdelt2 * pc[3])
        }
        var rotation = 0.0
        if header["CROTA2"] != nil {
            guard let value = number("CROTA2") else { return nil }
            rotation = value * Double.pi / 180
        }
        return WCS.Matrix(
            m11: cdelt1 * cos(rotation), m12: -cdelt2 * sin(rotation), m21: cdelt1 * sin(rotation), m22: cdelt2 * cos(rotation)
        )
    }

    private enum PolynomialCards {
        case absent
        case invalid
        case found(WCS.Polynomial)
    }

    /// `A_ORDER`/`A_p_q` and the `B` set for the forward polynomials (both required), `AP`/`BP` for the inverse (both or
    /// neither). Nil when a required set is missing or unreadable.
    private static func sipDistortion(from header: [String: String], number: (String) -> Double?) -> WCS.SIP? {
        func polynomial(_ prefix: String) -> PolynomialCards {
            guard header["\(prefix)_ORDER"] != nil else { return .absent }
            guard let order = number("\(prefix)_ORDER").flatMap({ Int(exactly: $0) }), (0...9).contains(order) else { return .invalid }
            var terms: [WCS.Polynomial.Term] = []
            for p in 0...order {
                for q in 0...(order - p) where header["\(prefix)_\(p)_\(q)"] != nil {
                    guard let coefficient = number("\(prefix)_\(p)_\(q)") else { return .invalid }
                    terms.append(WCS.Polynomial.Term(p: p, q: q, coefficient: coefficient))
                }
            }
            return .found(WCS.Polynomial(order: order, terms: terms))
        }
        guard case .found(let a) = polynomial("A"), case .found(let b) = polynomial("B") else { return nil }
        switch (polynomial("AP"), polynomial("BP")) {
        case (.absent, .absent): return WCS.SIP(a: a, b: b)
        case (.found(let ap), .found(let bp)): return WCS.SIP(a: a, b: b, inverse: WCS.SIP.Inverse(ap: ap, bp: bp))
        default: return nil
        }
    }

    // MARK: Writing

    /// The keywords `worldCoordinateCards` writes for `wcs` and the reader consumes with it: everything that would be
    /// a duplicate or a contradiction if it stayed behind as a raw card.
    static func worldCoordinateKeywords(coveredBy wcs: WCS) -> Set<String> {
        var keywords: Set<String> = [
            "CTYPE1", "CTYPE2", "CUNIT1", "CUNIT2", "CRVAL1", "CRVAL2", "CRPIX1", "CRPIX2", "CD1_1", "CD1_2", "CD2_1", "CD2_2",
            "CDELT1", "CDELT2", "CROTA1", "CROTA2", "PC1_1", "PC1_2", "PC2_1", "PC2_2", "RADESYS", "RADECSYS", "EQUINOX",
            "LONPOLE", "LATPOLE",
        ]
        if wcs.sip != nil {
            for prefix in ["A", "B", "AP", "BP"] {
                keywords.insert("\(prefix)_ORDER")
                for p in 0...9 {
                    for q in 0...9 { keywords.insert("\(prefix)_\(p)_\(q)") }
                }
            }
        }
        return keywords
    }

    /// The cards of `wcs` for an image of this height, in FITS pixel space. Empty when a number is not finite, since
    /// FITS has no text for it.
    static func worldCoordinateCards(for wcs: WCS, imageHeight: Int) -> [String] {
        let file = wcs.forFITS(imageHeight: imageHeight, rowsRunUp: true)
        let values = [file.crval.ra, file.crval.dec, file.crpix.x, file.crpix.y, file.cd.m11, file.cd.m12, file.cd.m21, file.cd.m22]
        let texts = values.compactMap { number($0) }
        guard texts.count == values.count else { return [] }
        let suffix = file.sip == nil ? "" : "-SIP"
        var cards = [
            card("CTYPE1", quoted("RA---TAN" + suffix)), card("CTYPE2", quoted("DEC--TAN" + suffix)),
            card("CUNIT1", quoted("deg")), card("CUNIT2", quoted("deg")),
            card("CRVAL1", texts[0]), card("CRVAL2", texts[1]), card("CRPIX1", texts[2]), card("CRPIX2", texts[3]),
            card("CD1_1", texts[4]), card("CD1_2", texts[5]), card("CD2_1", texts[6]), card("CD2_2", texts[7]),
            card("RADESYS", quoted("ICRS")),
        ]
        if let sip = file.sip {
            cards += polynomialCards("A", sip.a) + polynomialCards("B", sip.b)
            if let inverse = sip.inverse { cards += polynomialCards("AP", inverse.ap) + polynomialCards("BP", inverse.bp) }
        }
        return cards
    }

    /// `<prefix>_ORDER` and one card per non-zero term. A term whose number has no FITS text is left out.
    private static func polynomialCards(_ prefix: String, _ polynomial: WCS.Polynomial) -> [String] {
        var cards = [card("\(prefix)_ORDER", "\(polynomial.order)")]
        for term in polynomial.terms where term.p <= 9 && term.q <= 9 {
            if let text = number(term.coefficient) { cards.append(card("\(prefix)_\(term.p)_\(term.q)", text)) }
        }
        return cards
    }

    /// Pointing, target, optics and binning as standard cards. The position goes out twice, as `RA`/`DEC` in degrees (the
    /// exact value the reader prefers) and as `OBJCTRA`/`OBJCTDEC` in sexagesimal text for programs that read only those.
    static func hintCards(for metadata: ImageMetadata) -> [String] {
        var cards: [String] = []
        if let position = metadata.pointing, let ra = number(position.ra), let dec = number(position.dec) {
            cards.append(card("RA", ra))
            cards.append(card("DEC", dec))
            cards.append(card("OBJCTRA", quoted(spaced(position.rightAscensionText(fractionDigits: 2)))))
            cards.append(card("OBJCTDEC", quoted(spaced(position.declinationText(fractionDigits: 1)))))
        }
        if let name = metadata.objectName { cards.append(card("OBJECT", quoted(name))) }
        if let value = metadata.focalLength, let text = number(value) { cards.append(card("FOCALLEN", text)) }
        if let value = metadata.pixelSize, let text = number(value) { cards.append(card("XPIXSZ", text)) }
        if let binning = metadata.binning {
            cards.append(card("XBINNING", "\(binning.x)"))
            cards.append(card("YBINNING", "\(binning.y)"))
        }
        return cards
    }

    /// "05h35m17.30s" as "05 35 17.30": the blank-separated form capture programs write into `OBJCTRA`.
    private static func spaced(_ text: String) -> String {
        text.replacingOccurrences(of: "h", with: " ").replacingOccurrences(of: "d", with: " ")
            .replacingOccurrences(of: "m", with: " ").replacingOccurrences(of: "s", with: "")
    }
}
