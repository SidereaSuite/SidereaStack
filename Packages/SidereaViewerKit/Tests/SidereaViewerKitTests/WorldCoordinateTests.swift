import Foundation
import Testing
@testable import SidereaViewerKit

private func makeFITS(cards: [String], data: [UInt8]) -> [UInt8] {
    var header = (cards + ["END"]).flatMap { Array($0.padding(toLength: 80, withPad: " ", startingAt: 0).utf8) }
    header += [UInt8](repeating: 0x20, count: (2880 - header.count % 2880) % 2880)
    return header + data + [UInt8](repeating: 0, count: (2880 - data.count % 2880) % 2880)
}

private func card(_ keyword: String, _ value: String) -> String {
    keyword.padding(toLength: 8, withPad: " ", startingAt: 0) + "= " + value
}

/// Decodes a 2-pixel-wide, 8-bit file of `height` rows with the extra cards; the pixels do not matter here.
private func decode(_ extra: [String], height: Int = 4) throws -> ImageBuffer {
    let fits = makeFITS(
        cards: [card("SIMPLE", "T"), card("BITPIX", "8"), card("NAXIS", "2"), card("NAXIS1", "2"), card("NAXIS2", "\(height)")] + extra,
        data: [UInt8](repeating: 0, count: 2 * height)
    )
    return try FITSReader().decode(fits)
}

private let scale = 3.2 / 3600

/// The cards of an M42 field, north up, in the FITS convention (rows from the bottom).
private func standardCards(cd: [String]? = nil) -> [String] {
    [
        card("CTYPE1", "'RA---TAN'"), card("CTYPE2", "'DEC--TAN'"), card("CRVAL1", "83.82"), card("CRVAL2", "-5.39"),
        card("CRPIX1", "1.5"), card("CRPIX2", "3.25"),
    ] + (cd ?? [card("CD1_1", "\(-scale)"), card("CD1_2", "0"), card("CD2_1", "0"), card("CD2_2", "\(scale)")])
}

/// The text after "= " of a header card, without padding, or nil when there is none.
private func cardValue(_ keyword: String, in bytes: [UInt8]) -> String? {
    var offset = 0
    while offset + 80 <= bytes.count {
        let line = String(decoding: bytes[offset..<(offset + 80)], as: UTF8.self)
        if line.hasPrefix("END") { return nil }
        if line.prefix(8).trimmingCharacters(in: .whitespaces) == keyword { return line.dropFirst(10).trimmingCharacters(in: .whitespaces) }
        offset += 80
    }
    return nil
}

private func headerKeywords(of bytes: [UInt8]) -> [String] {
    var keywords: [String] = []
    var offset = 0
    while offset + 80 <= bytes.count {
        let line = String(decoding: bytes[offset..<(offset + 80)], as: UTF8.self)
        let keyword = line.prefix(8).trimmingCharacters(in: .whitespaces)
        if keyword == "END" { break }
        keywords.append(keyword)
        offset += 80
    }
    return keywords
}

private func sample(sip: Bool = true, inverse: Bool = true) -> WCS {
    let polynomials = WCS.SIP(
        a: WCS.Polynomial(order: 2, terms: [.init(p: 2, q: 0, coefficient: 2.5e-7), .init(p: 1, q: 1, coefficient: -3.125e-7)]),
        b: WCS.Polynomial(order: 3, terms: [.init(p: 0, q: 2, coefficient: 1.5e-7), .init(p: 3, q: 0, coefficient: -1.25e-10)]),
        inverse: inverse ? WCS.SIP.Inverse(
            ap: WCS.Polynomial(order: 2, terms: [.init(p: 2, q: 0, coefficient: -2.5e-7), .init(p: 0, q: 2, coefficient: 7.5e-8)]),
            bp: WCS.Polynomial(order: 2, terms: [.init(p: 1, q: 1, coefficient: 1.0e-7)])
        ) : nil
    )
    return WCS(
        crval: SkyCoordinate(ra: 83.82, dec: -5.39), crpix: WCS.PixelPoint(x: 4.25, y: 2.75),
        cd: WCS.Matrix(m11: -0.000873, m12: 0.000041, m21: -0.000042, m22: -0.000871), sip: sip ? polynomials : nil
    )
}

private func image(_ metadata: ImageMetadata, width: Int = 8, height: Int = 6) -> ImageBuffer {
    ImageBuffer(width: width, height: height, channelCount: 1, repeating: 0.5, metadata: metadata)
}

struct FITSWorldCoordinateReadingTests {
    @Test func readsACDMatrixIntoTopDownBufferSpace() throws {
        let metadata = try decode(standardCards()).metadata
        let wcs = try #require(metadata.wcs)
        #expect(wcs.crval == SkyCoordinate(ra: 83.82, dec: -5.39))
        // Height 4: file CRPIX2 3.25 counts from the bottom, 1-based: buffer row index 4 − 3.25 = 0.75; column 1.5 − 1 = 0.5.
        #expect(wcs.crpix == WCS.PixelPoint(x: 0.5, y: 0.75))
        #expect(wcs.cd == WCS.Matrix(m11: -scale, m12: 0, m21: 0, m22: -scale))
        #expect(!wcs.isMirrored && abs(wcs.rotationDegrees) < 1e-9 && abs(wcs.pixelScale - 3.2) < 1e-9)
    }

    @Test func aTopDownFileIsNotFlipped() throws {
        let metadata = try decode(standardCards(cd: [card("CD1_1", "\(-scale)"), card("CD2_2", "\(-scale)")]) + [card("ROWORDER", "'TOP-DOWN'")]).metadata
        let wcs = try #require(metadata.wcs)
        #expect(wcs.crpix == WCS.PixelPoint(x: 0.5, y: 2.25))
        #expect(wcs.cd == WCS.Matrix(m11: -scale, m12: 0, m21: 0, m22: -scale))
    }

    @Test func theSameBufferStoredBottomUpAndTopDownGivesTheSameWCS() throws {
        // A top-down file holds the rows of the bottom-up file in reverse order: its CRPIX2 is height + 1 − 3.25 and the
        // second column of its CD matrix changes sign. Both files fill the buffer alike, so their WCS must be equal.
        let bottomUp = try #require(decode(standardCards()).metadata.wcs)
        let topDown = try #require(decode(
            standardCards(cd: [card("CD1_1", "\(-scale)"), card("CD2_2", "\(-scale)")]).map {
                $0.hasPrefix("CRPIX2") ? card("CRPIX2", "1.75") : $0
            } + [card("ROWORDER", "'TOP-DOWN'")]
        ).metadata.wcs)
        #expect(bottomUp == topDown)
        #expect(bottomUp.crpix == WCS.PixelPoint(x: 0.5, y: 0.75))
    }

    @Test func readsCDELTWithPCMatrix() throws {
        let metadata = try decode(standardCards(cd: [
            card("CDELT1", "\(-scale)"), card("CDELT2", "\(scale)"), card("PC1_1", "0.8"), card("PC1_2", "0.6"), card("PC2_1", "-0.6"),
            card("PC2_2", "0.8"),
        ])).metadata
        let wcs = try #require(metadata.wcs)
        // File CD = CDELT · PC; the buffer flips its second column.
        #expect(wcs.cd == WCS.Matrix(m11: -scale * 0.8, m12: -(-scale * 0.6), m21: scale * -0.6, m22: -(scale * 0.8)))
    }

    @Test func missingPCEntriesAreTheIdentityAndMissingCDEntriesAreZero() throws {
        let diagonal = try #require(decode(standardCards(cd: [card("CDELT1", "\(-scale)"), card("CDELT2", "\(scale)")])).metadata.wcs)
        #expect(diagonal.cd == WCS.Matrix(m11: -scale, m12: 0, m21: 0, m22: -scale))
        let partial = try #require(decode(standardCards(cd: [card("CD1_1", "\(-scale)"), card("CD2_2", "\(scale)")])).metadata.wcs)
        #expect(partial.cd == WCS.Matrix(m11: -scale, m12: 0, m21: 0, m22: -scale))
    }

    @Test func readsCDELTWithCROTA2() throws {
        let metadata = try decode(standardCards(cd: [card("CDELT1", "\(-scale)"), card("CDELT2", "\(scale)"), card("CROTA2", "30")])).metadata
        let wcs = try #require(metadata.wcs)
        // Paper I: CD1_1 = CDELT1 cos ρ, CD1_2 = −CDELT2 sin ρ, CD2_1 = CDELT1 sin ρ, CD2_2 = CDELT2 cos ρ (file side).
        let (c, s) = (cos(30 * Double.pi / 180), sin(30 * Double.pi / 180))
        #expect(abs(wcs.cd.m11 - -scale * c) < 1e-15 && abs(wcs.cd.m12 - scale * s) < 1e-15)
        #expect(abs(wcs.cd.m21 - -scale * s) < 1e-15 && abs(wcs.cd.m22 - -scale * c) < 1e-15)
        #expect(abs(abs(wcs.rotationDegrees) - 30) < 1e-9 && !wcs.isMirrored)
    }

    @Test func aCDMatrixWinsOverCDELTAndPC() throws {
        let wcs = try #require(decode(standardCards() + [card("CDELT1", "5"), card("CDELT2", "5"), card("CROTA2", "45")]).metadata.wcs)
        #expect(wcs.cd == WCS.Matrix(m11: -scale, m12: 0, m21: 0, m22: -scale))
    }

    @Test func acceptsICRSAndFK5J2000() throws {
        for extra in [[card("RADESYS", "'ICRS'")], [card("RADESYS", "'FK5'"), card("EQUINOX", "2000.0")], [card("EQUINOX", "2000")], []] {
            #expect(try decode(standardCards() + extra).metadata.wcs != nil, "\(extra)")
        }
    }

    @Test func refusesWhatItCannotUseAndKeepsTheCardsRaw() throws {
        let cases: [(String, [String])] = [
            ("another frame", [card("RADESYS", "'FK4'")]),
            ("another equinox", [card("EQUINOX", "1950.0")]),
            ("not an equinox", [card("EQUINOX", "'J2000'")]),
            ("arcminutes", [card("CUNIT1", "'arcmin'")]),
            ("a turned pole", [card("LONPOLE", "0")]),
            ("a broken matrix entry", [card("CD1_2", "'x'")]),
        ]
        for (name, extra) in cases {
            let metadata = try decode(standardCards() + extra).metadata
            #expect(metadata.wcs == nil, "\(name)")
            #expect(metadata.headerCards["CRVAL1"] == "83.82" && metadata.headerCards["CTYPE1"] == "'RA---TAN'", "\(name)")
        }
    }

    @Test func refusesOtherProjectionsAndPartialHeaders() throws {
        let arc = standardCards().map { $0.hasPrefix("CTYPE1") ? card("CTYPE1", "'RA---ARC'") : $0 }
        #expect(try decode(arc).metadata.wcs == nil)
        #expect(try decode(arc).metadata.headerCards["CTYPE1"] == "'RA---ARC'")
        for missing in ["CTYPE1", "CTYPE2", "CRVAL1", "CRVAL2", "CRPIX1", "CRPIX2", "CD1_1"] {
            let cards = standardCards().filter { !$0.hasPrefix(missing) }
            #expect(try decode(cards).metadata.wcs == nil, "without \(missing)")
        }
        // Without any matrix there is no scale; a zero or singular matrix cannot be inverted.
        #expect(try decode(standardCards(cd: [])).metadata.wcs == nil)
        #expect(try decode(standardCards(cd: [card("CD1_1", "0"), card("CD2_2", "0")])).metadata.wcs == nil)
        #expect(try decode(standardCards(cd: [card("CD1_1", "1"), card("CD1_2", "2"), card("CD2_1", "2"), card("CD2_2", "4")])).metadata.wcs == nil)
        // A declination beyond the pole.
        #expect(try decode(standardCards().map { $0.hasPrefix("CRVAL2") ? card("CRVAL2", "95") : $0 }).metadata.wcs == nil)
    }

    @Test func readsSIPCoefficientsInBufferSpace() throws {
        let cards = standardCards().map { $0.hasPrefix("CTYPE1") ? card("CTYPE1", "'RA---TAN-SIP'") : $0.hasPrefix("CTYPE2") ? card("CTYPE2", "'DEC--TAN-SIP'") : $0 }
            + [card("A_ORDER", "2"), card("A_2_0", "1e-6"), card("A_0_2", "2e-6"), card("B_ORDER", "2"), card("B_1_1", "3e-6"), card("B_2_0", "4e-6")]
        let wcs = try #require(decode(cards).metadata.wcs)
        let sip = try #require(wcs.sip)
        #expect(sip.a.order == 2 && sip.a.terms == [.init(p: 0, q: 2, coefficient: 2e-6), .init(p: 2, q: 0, coefficient: 1e-6)])
        // v runs the other way in the buffer: A_p_q changes its sign with an odd q, B_p_q with an even q.
        #expect(sip.b.terms == [.init(p: 1, q: 1, coefficient: 3e-6), .init(p: 2, q: 0, coefficient: -4e-6)])
        #expect(sip.inverse == nil)
    }

    @Test func aSIPSuffixNeedsBothForwardPolynomials() throws {
        let suffixed = standardCards().map { $0.hasPrefix("CTYPE1") ? card("CTYPE1", "'RA---TAN-SIP'") : $0.hasPrefix("CTYPE2") ? card("CTYPE2", "'DEC--TAN-SIP'") : $0 }
        #expect(try decode(suffixed).metadata.wcs == nil)
        #expect(try decode(suffixed + [card("A_ORDER", "2"), card("A_2_0", "1e-6")]).metadata.wcs == nil)
        #expect(try decode(suffixed + [card("A_ORDER", "2"), card("B_ORDER", "12")]).metadata.wcs == nil)
        #expect(try decode(suffixed + [card("A_ORDER", "2"), card("B_ORDER", "2"), card("A_2_0", "'x'")]).metadata.wcs == nil)
        // Only one of the inverse polynomials is not an inverse.
        #expect(try decode(suffixed + [card("A_ORDER", "2"), card("B_ORDER", "2"), card("AP_ORDER", "2")]).metadata.wcs == nil)
        // SIP keywords next to a plain TAN are not used.
        let plain = try decode(standardCards() + [card("A_ORDER", "2"), card("B_ORDER", "2"), card("A_2_0", "1e-6")]).metadata
        #expect(plain.wcs != nil && plain.wcs?.sip == nil)
    }
}

struct PointingHintReadingTests {
    @Test func readsRAAndDECInDegrees() throws {
        let metadata = try decode([card("RA", "83.82"), card("DEC", "-5.39")]).metadata
        #expect(metadata.pointing == SkyCoordinate(ra: 83.82, dec: -5.39))
        #expect(metadata.headerCards["RA"] == nil && metadata.headerCards["DEC"] == nil)
    }

    @Test func readsSexagesimalOBJCTRAAndOBJCTDEC() throws {
        let metadata = try decode([card("OBJCTRA", "'05 35 17.3'"), card("OBJCTDEC", "'-05 23 28'")]).metadata
        let position = try #require(metadata.pointing)
        #expect(abs(position.ra - 83.82208333333333) < 1e-9 && abs(position.dec - -5.391111111111111) < 1e-9)
        #expect(metadata.headerCards["OBJCTRA"] == nil)
    }

    @Test func readsDecimalOBJCTRAAsDegreesAndColonSeparatedText() throws {
        #expect(try decode([card("OBJCTRA", "83.82"), card("OBJCTDEC", "-5.39")]).metadata.pointing == SkyCoordinate(ra: 83.82, dec: -5.39))
        let colon = try #require(decode([card("RA", "'05:35:17'"), card("DEC", "'-00:30:00'")]).metadata.pointing)
        #expect(abs(colon.dec - -0.5) < 1e-12 && abs(colon.ra - 83.82083333333334) < 1e-9)
    }

    @Test func anUnreadablePairStaysARawCardAndTheOtherPairIsTried() throws {
        let broken = try decode([card("RA", "'unknown'"), card("DEC", "-5.39")]).metadata
        #expect(broken.pointing == nil && broken.headerCards["RA"] == "'unknown'")
        let fallback = try decode([card("RA", "'unknown'"), card("DEC", "-5.39"), card("OBJCTRA", "'05 35 17'"), card("OBJCTDEC", "'-05 23 28'")]).metadata
        #expect(fallback.pointing != nil)
        #expect(try decode([card("RA", "83.82")]).metadata.pointing == nil)
        #expect(try decode([card("RA", "83.82"), card("DEC", "-95")]).metadata.pointing == nil)
    }

    @Test func readsTargetOpticsAndBinning() throws {
        let metadata = try decode([
            card("OBJECT", "'M 42'"), card("FOCALLEN", "480"), card("XPIXSZ", "3.76"), card("XBINNING", "2"), card("YBINNING", "2"),
        ]).metadata
        #expect(metadata.objectName == "M 42" && metadata.focalLength == 480 && metadata.pixelSize == 3.76)
        #expect(metadata.binning == PixelBinning(x: 2, y: 2))
        #expect(metadata.headerCards.isEmpty)
        #expect(abs(metadata.approximatePixelScale! - 206.265 * 3.76 * 2 / 480) < 1e-12)
    }

    @Test func fallsBackToPIXSIZEAndOnlyAcceptsSaneNumbers() throws {
        #expect(try decode([card("PIXSIZE1", "4.63")]).metadata.pixelSize == 4.63)
        #expect(try decode([card("PIXSIZE", "5.9")]).metadata.pixelSize == 5.9)
        #expect(try decode([card("XPIXSZ", "3.76"), card("PIXSIZE1", "4.63")]).metadata.pixelSize == 3.76)
        let bad = try decode([card("FOCALLEN", "-5"), card("XPIXSZ", "0"), card("XBINNING", "0"), card("OBJECT", "''")]).metadata
        #expect(bad.focalLength == nil && bad.pixelSize == nil && bad.binning == nil && bad.objectName == nil)
        #expect(bad.headerCards["FOCALLEN"] == "-5")
        #expect(try decode([card("XBINNING", "3")]).metadata.binning == PixelBinning(x: 3, y: 3))
        #expect(try decode([card("XBINNING", "2"), card("YBINNING", "1")]).metadata.binning == PixelBinning(x: 2, y: 1))
    }
}

struct WorldCoordinateRoundTripTests {
    private func fullMetadata(sip: Bool, inverse: Bool = true) -> ImageMetadata {
        ImageMetadata(
            exposureTime: 60, frameType: .light, filter: "L",
            pointing: SkyCoordinate(ra: 83.8225, dec: -5.3875), objectName: "M 42", focalLength: 480, pixelSize: 3.76,
            binning: PixelBinning(x: 2, y: 1), wcs: sample(sip: sip, inverse: inverse), headerCards: ["TELESCOP": "'RC8'"]
        )
    }

    @Test(arguments: [false, true])
    func fitsWritesAndReadsTheSameWCS(withSIP: Bool) throws {
        let original = image(fullMetadata(sip: withSIP))
        let loaded = try FITSReader().decode(FITSWriter().encode(original))
        #expect(loaded.metadata.wcs == original.metadata.wcs)
        #expect(loaded.metadata == original.metadata)
        if withSIP { #expect(loaded.metadata.wcs?.sip?.inverse != nil) }
    }

    @Test func fitsWritesTheFileConventionAndEachCardOnce() throws {
        let bytes = try FITSWriter().encode(image(fullMetadata(sip: true)))
        let keywords = headerKeywords(of: bytes)
        #expect(Set(keywords).count == keywords.count)
        // Height 6, buffer CRPIX (4.25, 2.75): file CRPIX = (5.25, 6 − 1 − 2.75 + 1 = 3.25), and CD flips its second column.
        #expect(cardValue("CRPIX1", in: bytes) == "5.25" && cardValue("CRPIX2", in: bytes) == "3.25")
        #expect(cardValue("CD1_1", in: bytes) == "-0.000873" && cardValue("CD1_2", in: bytes) == "-4.1E-05")
        #expect(cardValue("CD2_1", in: bytes) == "-4.2E-05" && cardValue("CD2_2", in: bytes) == "0.000871")
        #expect(cardValue("CTYPE1", in: bytes) == "'RA---TAN-SIP'" && cardValue("CTYPE2", in: bytes) == "'DEC--TAN-SIP'")
        #expect(keywords.contains("A_ORDER") && keywords.contains("A_2_0") && keywords.contains("BP_1_1") && keywords.contains("TELESCOP"))
    }

    @Test func aRawWCSCardCannotDuplicateTheTypedOne() throws {
        var metadata = ImageMetadata(wcs: sample(sip: false), headerCards: ["CRVAL1": "1", "CTYPE1": "'RA---ARC'", "CDELT1": "2", "A_ORDER": "2"])
        metadata.pointing = SkyCoordinate(ra: 1, dec: 2)
        metadata.headerCards["RA"] = "9"
        let keywords = headerKeywords(of: try FITSWriter().encode(image(metadata)))
        #expect(Set(keywords).count == keywords.count)
        // A_ORDER is not covered by a WCS without SIP, so it stays what the file had; the covered ones are gone.
        #expect(keywords.contains("A_ORDER") && !keywords.contains("CDELT1"))
        let loaded = try FITSReader().decode(FITSWriter().encode(image(metadata))).metadata
        #expect(loaded.wcs == metadata.wcs && loaded.pointing == metadata.pointing)
    }

    @Test func aHeaderWithoutAUsableWCSWritesItsRawCardsBack() throws {
        let original = try decode(standardCards().map { $0.hasPrefix("CTYPE1") ? card("CTYPE1", "'RA---ARC'") : $0 })
        #expect(original.metadata.wcs == nil)
        let loaded = try FITSReader().decode(FITSWriter().encode(original))
        #expect(loaded.metadata.wcs == nil && loaded.metadata.headerCards == original.metadata.headerCards)
        #expect(loaded.metadata.headerCards["CTYPE1"] == "'RA---ARC'")
    }

    @Test func sizeOfTheFileIncludesTheWorldCoordinateCards() {
        let metadata = fullMetadata(sip: true)
        let bytes = (try? FITSWriter().encode(image(metadata)))?.count
        #expect(bytes == FITSWriter.encodedSize(width: 8, height: 6, channelCount: 1, metadata: metadata))
    }

    @Test func hintsAlsoGoOutAsSexagesimalCards() throws {
        let bytes = try FITSWriter().encode(image(ImageMetadata(pointing: SkyCoordinate(ra: 83.82208333333333, dec: -5.391111111111111))))
        #expect(cardValue("OBJCTRA", in: bytes) == "'05 35 17.30'" && cardValue("OBJCTDEC", in: bytes) == "'-05 23 28.0'")
        // The decimal cards hold the exact position: the reader prefers them.
        #expect(cardValue("RA", in: bytes).flatMap(Double.init) == 83.82208333333333)
        #expect(cardValue("DEC", in: bytes).flatMap(Double.init) == -5.391111111111111)
    }
}
