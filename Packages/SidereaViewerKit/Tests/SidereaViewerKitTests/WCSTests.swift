import Foundation
import Testing
@testable import SidereaViewerKit

/// 3.2 arcseconds per pixel around M42, north up and east left in a top-down buffer of 1000 × 800 pixels.
private let scale = 3.2 / 3600
private func orion(sip: WCS.SIP? = nil) -> WCS {
    WCS(
        crval: SkyCoordinate(ra: 83.82, dec: -5.39), crpix: WCS.PixelPoint(x: 499.5, y: 399.5),
        cd: WCS.Matrix(m11: -scale, m12: 0, m21: 0, m22: -scale), sip: sip
    )
}

private func distortion(withInverse: Bool = false) -> WCS.SIP {
    let a = WCS.Polynomial(order: 2, terms: [
        .init(p: 2, q: 0, coefficient: 2e-5), .init(p: 1, q: 1, coefficient: -3e-5), .init(p: 0, q: 2, coefficient: 1e-5),
    ])
    let b = WCS.Polynomial(order: 2, terms: [
        .init(p: 2, q: 0, coefficient: -1e-5), .init(p: 1, q: 1, coefficient: 2.5e-5), .init(p: 0, q: 2, coefficient: 4e-5),
    ])
    // Rough inverses: the solver refines them, they only have to be near.
    let inverse = withInverse ? WCS.SIP.Inverse(
        ap: WCS.Polynomial(order: 2, terms: [.init(p: 2, q: 0, coefficient: -2e-5)]),
        bp: WCS.Polynomial(order: 2, terms: [.init(p: 0, q: 2, coefficient: -4e-5)])
    ) : nil
    return WCS.SIP(a: a, b: b, inverse: inverse)
}

private func expectSame(_ lhs: SkyCoordinate, _ rhs: SkyCoordinate, tolerance: Double = 1e-9, _ comment: Comment? = nil) {
    #expect(lhs.angularSeparation(to: rhs) < tolerance, comment)
}

struct WCSProjectionTests {
    @Test func theReferencePixelIsTheReferencePosition() {
        let wcs = orion()
        let sky = wcs.skyCoordinate(forPixel: wcs.crpix)
        #expect(abs(sky.ra - 83.82) < 1e-12 && abs(sky.dec - -5.39) < 1e-12)
    }

    @Test func hundredPixelsEastLandAtTheTangentPlaneRightAscension() {
        // East is left in a normal picture. On the tangent plane tan(Δα) = ξ / cos(δ0) for a point due east of the center.
        let wcs = orion()
        let sky = wcs.skyCoordinate(forPixel: WCS.PixelPoint(x: wcs.crpix.x - 100, y: wcs.crpix.y))
        let xi = 100 * scale * Double.pi / 180
        let expected = 83.82 + atan2(xi, cos(-5.39 * Double.pi / 180)) * 180 / Double.pi
        #expect(abs(sky.ra - expected) < 1e-12)
        // In plain terms: 100 px · 3.2″ = 0.0889°, and a degree of right ascension is cos(dec) degrees on the sky.
        #expect(abs((sky.ra - 83.82) * cos(-5.39 * Double.pi / 180) - 0.08889) < 1e-4)
        // The tangent line due east is a great circle: it bends towards the equator, sin δ = sin δ0 / √(1 + ξ²).
        #expect(abs(sky.dec - asin(sin(-5.39 * Double.pi / 180) / (1 + xi * xi).squareRoot()) * 180 / Double.pi) < 1e-12)
        #expect(sky.dec > -5.39)
    }

    @Test func upIsNorthAndRightIsWest() {
        let wcs = orion()
        let up = wcs.skyCoordinate(forPixel: WCS.PixelPoint(x: wcs.crpix.x, y: wcs.crpix.y - 100))
        #expect(up.dec > -5.39 && abs(up.ra - 83.82) < 1e-9)
        #expect(abs(up.dec - (-5.39 + atan(100 * scale * Double.pi / 180) * 180 / Double.pi)) < 1e-9)
        let right = wcs.skyCoordinate(forPixel: WCS.PixelPoint(x: wcs.crpix.x + 100, y: wcs.crpix.y))
        #expect(right.ra < 83.82)
    }

    @Test func pixelAndSkyRoundTripToANanopixel() throws {
        let wcs = orion()
        for pixel in [(0.0, 0.0), (999.0, 799.0), (123.456, 654.321), (499.5, 399.5), (-300.25, 1200.75)] {
            let point = WCS.PixelPoint(x: pixel.0, y: pixel.1)
            let back = try #require(wcs.pixel(forSky: wcs.skyCoordinate(forPixel: point)))
            #expect(abs(back.x - point.x) < 1e-9 && abs(back.y - point.y) < 1e-9, "\(pixel)")
        }
    }

    @Test func distortedPixelsRoundTripToANanopixelWithAndWithoutTheInverseGuess() throws {
        for withInverse in [false, true] {
            let wcs = orion(sip: distortion(withInverse: withInverse))
            for pixel in [(0.0, 0.0), (999.0, 799.0), (123.456, 654.321), (499.5, 399.5), (950.0, 20.0)] {
                let point = WCS.PixelPoint(x: pixel.0, y: pixel.1)
                let back = try #require(wcs.pixel(forSky: wcs.skyCoordinate(forPixel: point)))
                #expect(abs(back.x - point.x) < 1e-9 && abs(back.y - point.y) < 1e-9, "\(pixel) inverse \(withInverse)")
            }
        }
    }

    @Test func theDistortionMovesAPixelByItsPolynomial() {
        // A_2_0 = 1e-4 turns the offset (100, 50) into (101, 50): the same sky as that pixel without distortion.
        let a = WCS.Polynomial(order: 2, terms: [.init(p: 2, q: 0, coefficient: 1e-4)])
        let flat = orion()
        let bent = orion(sip: WCS.SIP(a: a, b: WCS.Polynomial(order: 2, terms: [])))
        let pixel = WCS.PixelPoint(x: flat.crpix.x + 100, y: flat.crpix.y + 50)
        let shifted = WCS.PixelPoint(x: flat.crpix.x + 101, y: flat.crpix.y + 50)
        expectSame(bent.skyCoordinate(forPixel: pixel), flat.skyCoordinate(forPixel: shifted), tolerance: 1e-12)
    }

    @Test func aFieldAcrossThePoleRoundTrips() throws {
        let wcs = WCS(
            crval: SkyCoordinate(ra: 10, dec: 89.9), crpix: WCS.PixelPoint(x: 500, y: 500),
            cd: WCS.Matrix(m11: -scale, m12: 0, m21: 0, m22: -scale)
        )
        // 500 px · 3.2″ = 0.44°: the top of this picture is past the pole, on the other side of the sky's meridian.
        let top = wcs.skyCoordinate(forPixel: WCS.PixelPoint(x: 500, y: 0))
        #expect(abs(top.ra - 190) < 1e-6 && top.dec > 89.5 && top.dec < 89.7)
        for pixel in [(500.0, 0.0), (0.0, 0.0), (1000.0, 0.0), (250.0, 100.0), (700.0, 900.0)] {
            let point = WCS.PixelPoint(x: pixel.0, y: pixel.1)
            let back = try #require(wcs.pixel(forSky: wcs.skyCoordinate(forPixel: point)))
            #expect(abs(back.x - point.x) < 1e-9 && abs(back.y - point.y) < 1e-9, "\(pixel)")
        }
    }

    @Test func aReferenceAtThePoleRoundTrips() throws {
        let wcs = WCS(
            crval: SkyCoordinate(ra: 0, dec: 90), crpix: WCS.PixelPoint(x: 100, y: 100),
            cd: WCS.Matrix(m11: -scale, m12: 0, m21: 0, m22: -scale)
        )
        let sky = wcs.skyCoordinate(forPixel: WCS.PixelPoint(x: 150, y: 100))
        #expect(abs(sky.dec - (90 - 50 * scale)) < 1e-6)
        let back = try #require(wcs.pixel(forSky: sky))
        #expect(abs(back.x - 150) < 1e-8 && abs(back.y - 100) < 1e-8)
    }

    @Test func rightAscensionWrapsAroundZero() throws {
        let wcs = WCS(
            crval: SkyCoordinate(ra: 0.01, dec: 0), crpix: WCS.PixelPoint(x: 500, y: 500),
            cd: WCS.Matrix(m11: -scale, m12: 0, m21: 0, m22: -scale)
        )
        // 500 px to the right is west: 0.444° below 0.01°, which is 359.57° and not -0.43°.
        let west = wcs.skyCoordinate(forPixel: WCS.PixelPoint(x: 1000, y: 500))
        #expect(west.ra > 359.5 && west.ra < 359.6)
        let back = try #require(wcs.pixel(forSky: west))
        #expect(abs(back.x - 1000) < 1e-9 && abs(back.y - 500) < 1e-9)
    }

    @Test func theFarHemisphereHasNoPixel() {
        let wcs = orion()
        #expect(wcs.pixel(forSky: SkyCoordinate(ra: 83.82 + 180, dec: 5.39)) == nil)   // the antipode
        #expect(wcs.pixel(forSky: SkyCoordinate(ra: 83.82 + 90, dec: 0)) == nil)       // 90 away or more
        #expect(wcs.pixel(forSky: SkyCoordinate(ra: 83.82 + 120, dec: 20)) == nil)
        #expect(wcs.pixel(forSky: SkyCoordinate(ra: 83.82 + 60, dec: 0)) != nil)
    }

    @Test func aSingularMatrixHasNoSkyToPixel() {
        var wcs = orion()
        wcs.cd = WCS.Matrix(m11: 0, m12: 0, m21: 0, m22: 0)
        #expect(wcs.pixel(forSky: SkyCoordinate(ra: 83.82, dec: -5.39)) == nil)
    }
}

struct WCSGeometryTests {
    @Test func pixelScaleIsTheSquareRootOfThePixelArea() {
        #expect(abs(orion().pixelScale - 3.2) < 1e-12)
        var skewed = orion()
        skewed.cd = WCS.Matrix(m11: -scale * 2, m12: 0, m21: 0, m22: -scale / 2)
        #expect(abs(skewed.pixelScale - 3.2) < 1e-12)
    }

    @Test func aNormalPictureHasNorthUpAndIsNotMirrored() {
        #expect(abs(orion().rotationDegrees) < 1e-9)
        #expect(!orion().isMirrored)
    }

    @Test func northToTheRightIsMinusNinetyDegrees() {
        // North along +x, so east is up: the picture is turned clockwise by 90°, the angle from up to north is -90°.
        var wcs = orion()
        wcs.cd = WCS.Matrix(m11: 0, m12: -scale, m21: scale, m22: 0)
        #expect(abs(wcs.rotationDegrees - -90) < 1e-9)
        #expect(!wcs.isMirrored)
        let north = wcs.skyCoordinate(forPixel: WCS.PixelPoint(x: wcs.crpix.x + 100, y: wcs.crpix.y))
        #expect(north.dec > -5.39 && abs(north.ra - 83.82) < 1e-9)
    }

    @Test func aRotatedPictureReportsItsAngle() {
        // The standard matrix −s·I with the pixel directions turned counterclockwise by θ on the screen.
        for degrees in [30.0, -30, 90, 150, -179, 10] {
            let angle = degrees * Double.pi / 180
            var wcs = orion()
            wcs.cd = WCS.Matrix(m11: -scale * cos(angle), m12: scale * sin(angle), m21: -scale * sin(angle), m22: -scale * cos(angle))
            #expect(abs(wcs.rotationDegrees - degrees) < 1e-9, "\(degrees)")
            #expect(abs(wcs.pixelScale - 3.2) < 1e-12 && !wcs.isMirrored)
        }
    }

    @Test func aMirroredPictureIsRecognizedAndKeepsItsRotation() {
        var wcs = orion()
        wcs.cd = WCS.Matrix(m11: -scale, m12: 0, m21: 0, m22: scale)   // north down, east left
        #expect(wcs.isMirrored)
        #expect(abs(abs(wcs.rotationDegrees) - 180) < 1e-9)
        wcs.cd = WCS.Matrix(m11: scale, m12: 0, m21: 0, m22: -scale)   // north up, east right
        #expect(wcs.isMirrored)
        #expect(abs(wcs.rotationDegrees) < 1e-9)
    }

    @Test func fieldSizeAndCenterOfTheImage() {
        let wcs = orion()
        let field = wcs.fieldSize(width: 1000, height: 800)
        #expect(abs(field.width - 1000 * scale) < 1000 * scale * 1e-4)
        #expect(abs(field.height - 800 * scale) < 800 * scale * 1e-4)
        expectSame(wcs.center(width: 1000, height: 800), SkyCoordinate(ra: 83.82, dec: -5.39), tolerance: 1e-12)
        // An odd size has a center pixel of its own.
        expectSame(wcs.center(width: 1001, height: 801), wcs.skyCoordinate(forPixel: WCS.PixelPoint(x: 500, y: 400)), tolerance: 1e-12)
    }
}

struct WCSFollowsThePixelsTests {
    private let width = 6, height = 4

    /// What a module must keep true: output pixel (x, y) shows what source pixel `sourcePixel(x, y)` showed.
    private func expectFollows(_ transformed: WCS, _ original: WCS, _ source: (Double, Double) -> (Double, Double), _ comment: Comment) {
        for (x, y) in [(0.0, 0.0), (3.0, 1.0), (5.0, 3.0), (2.0, 2.0), (-2.0, 7.0)] {
            let from = source(x, y)
            expectSame(
                transformed.skyCoordinate(forPixel: WCS.PixelPoint(x: x, y: y)),
                original.skyCoordinate(forPixel: WCS.PixelPoint(x: from.0, y: from.1)), tolerance: 1e-11, comment
            )
        }
    }

    @Test func flippingVerticallyKeepsEveryStarsPosition() {
        let wcs = orion(sip: distortion())
        let flipped = wcs.flippedVertically(height: 800)
        // A star at (100, 250) in the buffer is at (100, 800 − 1 − 250) in the flipped one and has the same sky position.
        expectSame(
            flipped.skyCoordinate(forPixel: WCS.PixelPoint(x: 100, y: 549)), wcs.skyCoordinate(forPixel: WCS.PixelPoint(x: 100, y: 250))
        )
        #expect(flipped.isMirrored)
        // The reference pixel moves with the stars.
        #expect(abs(flipped.crpix.y - (799 - 399.5)) < 1e-12)
        // Flipping twice is the identity.
        #expect(flipped.flippedVertically(height: 800) == wcs)
    }

    @Test(arguments: RightAngleTransform.allCases)
    func everyRightAngleTransformKeepsTheSky(transform: RightAngleTransform) {
        for sip in [nil, distortion(withInverse: true)] {
            let wcs = orion(sip: sip)
            let result = wcs.transformed(by: transform, sourceWidth: width, sourceHeight: height)
            expectFollows(result, wcs, { x, y in
                let from = transform.sourcePixel(forTargetX: Int(x), y: Int(y), sourceWidth: width, sourceHeight: height)
                return (Double(from.x), Double(from.y))
            }, "\(transform) sip \(sip != nil)")
            // Pixels outside the image follow the same rule: it is a linear map.
            let far = WCS.PixelPoint(x: 7, y: -3)
            let reference = transform.sourcePixel(forTargetX: 0, y: 0, sourceWidth: width, sourceHeight: height)
            let step = transform.sourcePixel(forTargetX: 1, y: 0, sourceWidth: width, sourceHeight: height)
            let stepY = transform.sourcePixel(forTargetX: 0, y: 1, sourceWidth: width, sourceHeight: height)
            let source = WCS.PixelPoint(
                x: Double(reference.x) + far.x * Double(step.x - reference.x) + far.y * Double(stepY.x - reference.x),
                y: Double(reference.y) + far.x * Double(step.y - reference.y) + far.y * Double(stepY.y - reference.y)
            )
            expectSame(result.skyCoordinate(forPixel: far), wcs.skyCoordinate(forPixel: source), tolerance: 1e-11)
            // And the sky-to-pixel direction agrees, with the distortion solved.
            let back = result.pixel(forSky: wcs.skyCoordinate(forPixel: source))
            #expect(back != nil && abs(back!.x - far.x) < 1e-8 && abs(back!.y - far.y) < 1e-8)
        }
    }

    @Test func rotatingAQuarterTurnTurnsTheNorthDirection() {
        let wcs = orion()
        let result = wcs.transformed(by: .rotateClockwise, sourceWidth: 1000, sourceHeight: 800)
        // Turned clockwise, north (up before) points to the right: the angle from up to north is -90°.
        #expect(abs(result.rotationDegrees - -90) < 1e-9)
        #expect(!result.isMirrored)
        #expect(abs(result.pixelScale - 3.2) < 1e-12)
    }

    @Test func croppingMovesTheReferencePixel() {
        let wcs = orion(sip: distortion())
        let cropped = wcs.cropped(x: 100, y: 50)
        #expect(cropped.crpix == WCS.PixelPoint(x: 399.5, y: 349.5))
        expectFollows(cropped, wcs, { x, y in (x + 100, y + 50) }, "crop")
        #expect(cropped.pixelScale == wcs.pixelScale)
    }

    @Test func binningScalesThePixelsAndKeepsTheBlockCenters() {
        let wcs = orion(sip: distortion(withInverse: true))
        let binned = wcs.binned(by: 2)
        #expect(abs(binned.pixelScale - 6.4) < 1e-12)
        // New pixel 0 is the mean of old pixels 0 and 1, which sits at 0.5.
        expectFollows(binned, wcs, { x, y in (2 * x + 0.5, 2 * y + 0.5) }, "bin 2")
        expectFollows(wcs.binned(by: 3), wcs, { x, y in (3 * x + 1, 3 * y + 1) }, "bin 3")
    }

    @Test func aSingularRemapHasNoResult() {
        #expect(orion().remapped(by: WCS.Matrix(m11: 1, m12: 1, m21: 1, m22: 1), offset: WCS.PixelPoint(x: 0, y: 0)) == nil)
    }
}

struct WCSFITSConventionTests {
    @Test func aFITSFileCountsFromTheBottomOneBased() {
        // A file of height 800 with CRPIX (500, 400), north up: the reference is the pixel in column 500 (1-based) and
        // 400th row from the bottom, which is row index 800 − 400 = 400 from the top (0-based), column index 499.
        let file = WCS(
            crval: SkyCoordinate(ra: 83.82, dec: -5.39), crpix: WCS.PixelPoint(x: 500, y: 400),
            cd: WCS.Matrix(m11: -scale, m12: 0, m21: 0, m22: scale)
        )
        let memory = WCS.fromFITS(file, imageHeight: 800, rowsRunUp: true)
        #expect(memory.crpix == WCS.PixelPoint(x: 499, y: 400))
        // The file's north-up matrix (+scale in CD2_2) is the top-down buffer's matrix with the second column negated.
        #expect(memory.cd == WCS.Matrix(m11: -scale, m12: 0, m21: 0, m22: -scale))
        #expect(!memory.isMirrored && abs(memory.rotationDegrees) < 1e-9)
        // The bottom-left pixel of the file (1, 1) is the buffer's last row, first column.
        expectSame(
            memory.skyCoordinate(forPixel: WCS.PixelPoint(x: 0, y: 799)),
            WCS(crval: file.crval, crpix: file.crpix, cd: file.cd).skyCoordinate(forPixel: WCS.PixelPoint(x: 1, y: 1))
        )
        #expect(memory.forFITS(imageHeight: 800, rowsRunUp: true) == file)
    }

    @Test func aTopDownFileOnlyShiftsByOne() {
        let file = WCS(
            crval: SkyCoordinate(ra: 83.82, dec: -5.39), crpix: WCS.PixelPoint(x: 500, y: 400),
            cd: WCS.Matrix(m11: -scale, m12: 0, m21: 0, m22: -scale)
        )
        let memory = WCS.fromFITS(file, imageHeight: 800, rowsRunUp: false)
        #expect(memory.crpix == WCS.PixelPoint(x: 499, y: 399) && memory.cd == file.cd)
        #expect(memory.forFITS(imageHeight: 800, rowsRunUp: false) == file)
    }

    @Test func theSIPCoefficientsFollowTheFlip() {
        let wcs = orion(sip: distortion(withInverse: true))
        let file = wcs.forFITS(imageHeight: 800, rowsRunUp: true)
        // u runs the same way, v the opposite way: A_p_q picks up (−1)^q, B_p_q (−1)^(q+1).
        let a = wcs.sip!.a.terms, fileA = file.sip!.a.terms, b = wcs.sip!.b.terms, fileB = file.sip!.b.terms
        for (memoryTerm, fileTerm) in zip(a, fileA) {
            #expect(fileTerm.coefficient == memoryTerm.coefficient * (memoryTerm.q.isMultiple(of: 2) ? 1 : -1))
        }
        for (memoryTerm, fileTerm) in zip(b, fileB) {
            #expect(fileTerm.coefficient == memoryTerm.coefficient * (memoryTerm.q.isMultiple(of: 2) ? -1 : 1))
        }
        #expect(WCS.fromFITS(file, imageHeight: 800, rowsRunUp: true) == wcs)
    }
}

struct WCSKeywordTests {
    @Test func recognizesWorldCoordinateKeywords() {
        for keyword in ["CTYPE1", "CTYPE2", "CRVAL1", "CRPIX2", "CUNIT1", "CDELT1", "CROTA2", "CD1_1", "CD2_2", "PC1_2", "PV2_1",
                        "LONPOLE", "RADESYS", "EQUINOX", "A_ORDER", "B_2_0", "AP_1_1", "BP_ORDER", "WCSAXES"] {
            #expect(WCS.isWorldCoordinateKeyword(keyword), "\(keyword)")
        }
        for keyword in ["EXPTIME", "OBJECT", "CD", "CDATE", "A_FACTOR", "B_2", "PCOUNT", "CRPIX", "BAYERPAT", "CCD-TEMP", "AIRMASS"] {
            #expect(!WCS.isWorldCoordinateKeyword(keyword), "\(keyword)")
        }
    }

    @Test func removingWorldCoordinatesAlsoRemovesRawCards() {
        var metadata = ImageMetadata(
            wcs: orion(), headerCards: ["CTYPE1": "'RA---ARC'", "CRVAL1": "1", "A_ORDER": "2", "TELESCOP": "'RC8'", "CD1_1": "-1"]
        )
        metadata.removeWorldCoordinates()
        #expect(metadata.wcs == nil)
        #expect(metadata.headerCards == ["TELESCOP": "'RC8'"])
    }
}

struct ImageBufferWCSTests {
    private func buffer(wcs: WCS?, cards: [String: String] = [:]) -> ImageBuffer {
        ImageBuffer(width: 12, height: 8, channelCount: 1, repeating: 1, metadata: ImageMetadata(wcs: wcs, headerCards: cards))
    }

    @Test func croppingMovesTheWCS() {
        let source = buffer(wcs: orion(sip: distortion()))
        let result = source.cropped(x: 3, y: 2, width: 5, height: 4)
        expectSame(
            result.metadata.wcs!.skyCoordinate(forPixel: WCS.PixelPoint(x: 1, y: 1)),
            source.metadata.wcs!.skyCoordinate(forPixel: WCS.PixelPoint(x: 4, y: 3)), tolerance: 1e-11
        )
    }

    @Test func downsamplingBinsTheWCS() {
        let source = buffer(wcs: orion())
        let result = source.downsampled(factor: 2)
        #expect(abs(result.metadata.wcs!.pixelScale - 6.4) < 1e-12)
        expectSame(
            result.metadata.wcs!.skyCoordinate(forPixel: WCS.PixelPoint(x: 2, y: 1)),
            source.metadata.wcs!.skyCoordinate(forPixel: WCS.PixelPoint(x: 4.5, y: 2.5)), tolerance: 1e-11
        )
        #expect(source.downsampled(factor: 1).metadata.wcs == source.metadata.wcs)
    }

    @Test func withoutAWCSTheStaleRawCardsGoToo() {
        let cards = ["CTYPE1": "'RA---ARC'", "TELESCOP": "'RC8'"]
        let source = buffer(wcs: nil, cards: cards)
        #expect(source.cropped(x: 1, y: 1, width: 4, height: 4).metadata.headerCards == ["TELESCOP": "'RC8'"])
        #expect(source.downsampled(factor: 2).metadata.headerCards == ["TELESCOP": "'RC8'"])
    }
}

struct ApproximatePixelScaleTests {
    @Test func isTheTextbookFormula() {
        // 3.76 µm pixels on a 480 mm telescope: 206.265 · 3.76 / 480 = 1.6157″ per pixel.
        let metadata = ImageMetadata(focalLength: 480, pixelSize: 3.76)
        #expect(abs(metadata.approximatePixelScale! - 1.61574) < 1e-4)
        #expect(abs(ImageMetadata(focalLength: 480, pixelSize: 3.76, binning: PixelBinning(x: 2, y: 2)).approximatePixelScale! - 3.23148) < 1e-4)
    }

    @Test func needsPixelSizeAndFocalLength() {
        #expect(ImageMetadata(pixelSize: 3.76).approximatePixelScale == nil)
        #expect(ImageMetadata(focalLength: 480).approximatePixelScale == nil)
        #expect(ImageMetadata(focalLength: 0, pixelSize: 3.76).approximatePixelScale == nil)
    }
}
