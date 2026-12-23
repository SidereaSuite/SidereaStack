import Foundation

/// The world coordinate system of an image: which sky position each pixel shows. A gnomonic (TAN) projection with a
/// 2×2 linear matrix and an optional SIP distortion polynomial.
///
/// Method: the TAN projection and its spherical rotation follow Greisen & Calabretta 2002, A&A 395, 1061
/// (FITS WCS Paper I) and Calabretta & Greisen 2002, A&A 395, 1077 (Paper II, section 5.1.3 and eq. 2 and 5);
/// the SIP polynomial follows Shupe et al. 2005, ASP Conf. Ser. 347, 491 (ADASS XIV).
///
/// ## Pixel space
///
/// A `WCS` in memory always refers to the pixels of an `ImageBuffer`: **0-based, rows top-down, the center of the
/// top-left pixel is (0, 0), and the center of every pixel lies on integer coordinates** (the pixel's area reaches
/// from -0.5 to +0.5 around it). So `crpix` is where the reference sky position sits in the buffer, in the same
/// coordinates a star centroid from `StarDetector` has.
///
/// A FITS file counts differently: 1-based, the center of the first pixel is (1, 1), and the first row is the bottom
/// one. Reader and writer convert in exactly one place, `fromFITS`/`forFITS` below, which is nothing else than
/// "the same WCS for the image flipped vertically, shifted by one": a file's `CRPIX2` becomes
/// `height - CRPIX2` and the second column of the CD matrix changes its sign (the same holds for the SIP
/// coefficients). Because the memory side is top-down, a standard picture (north up, east left) has a CD matrix with
/// both diagonal entries negative, whereas the same picture in a FITS file has `CD1_1 < 0` and `CD2_2 > 0`.
public struct WCS: Sendable, Equatable, Codable {
    /// The sky position of the reference pixel `crpix`, in degrees.
    public var crval: SkyCoordinate
    /// The reference pixel in buffer coordinates (see the type's description).
    public var crpix: PixelPoint
    /// Degrees per pixel: (x, y) intermediate world coordinates = `cd` · (pixel - `crpix`), with x towards increasing
    /// right ascension at the reference position and y towards the celestial north pole.
    public var cd: Matrix
    public var sip: SIP?

    public init(crval: SkyCoordinate, crpix: PixelPoint, cd: Matrix, sip: SIP? = nil) {
        self.crval = crval
        self.crpix = crpix
        self.cd = cd
        self.sip = sip
    }

    /// A position in an image, in the coordinates described in the type's description. Not a vector type: the rest
    /// of the code base writes pixel positions as separate `x` and `y` numbers, and so does this.
    public struct PixelPoint: Sendable, Equatable, Codable {
        public var x: Double
        public var y: Double

        public init(x: Double, y: Double) {
            self.x = x
            self.y = y
        }
    }

    /// A 2×2 matrix, row by row: [[m11, m12], [m21, m22]].
    public struct Matrix: Sendable, Equatable, Codable {
        public var m11: Double, m12: Double, m21: Double, m22: Double

        public init(m11: Double, m12: Double, m21: Double, m22: Double) {
            self.m11 = m11
            self.m12 = m12
            self.m21 = m21
            self.m22 = m22
        }

        public static let identity = Matrix(m11: 1, m12: 0, m21: 0, m22: 1)

        public var determinant: Double { m11 * m22 - m12 * m21 }

        /// Nil when the matrix is singular or not finite.
        public var inverse: Matrix? {
            let det = determinant
            guard det != 0, det.isFinite else { return nil }
            return Matrix(m11: m22 / det, m12: -m12 / det, m21: -m21 / det, m22: m11 / det)
        }

        public static func * (lhs: Matrix, rhs: Matrix) -> Matrix {
            Matrix(
                m11: lhs.m11 * rhs.m11 + lhs.m12 * rhs.m21, m12: lhs.m11 * rhs.m12 + lhs.m12 * rhs.m22,
                m21: lhs.m21 * rhs.m11 + lhs.m22 * rhs.m21, m22: lhs.m21 * rhs.m12 + lhs.m22 * rhs.m22
            )
        }
    }
}

// MARK: - SIP distortion

extension WCS {
    /// The Simple Imaging Polynomial: with u, v the pixel offsets from `crpix`, the intermediate world coordinates
    /// come from `cd` · (u + f(u, v), v + g(u, v)), where f is `a` and g is `b`. `inverse` (AP and BP) is optional: it
    /// is a convenience for other programs, the pixel position of a sky position is solved iteratively either way.
    public struct SIP: Sendable, Equatable, Codable {
        public var a: Polynomial
        public var b: Polynomial
        public var inverse: Inverse?

        public init(a: Polynomial, b: Polynomial, inverse: Inverse? = nil) {
            self.a = a
            self.b = b
            self.inverse = inverse
        }

        /// The polynomials AP and BP: (u, v) = (U + AP(U, V), V + BP(U, V)) for the corrected offsets U, V.
        public struct Inverse: Sendable, Equatable, Codable {
            public var ap: Polynomial
            public var bp: Polynomial

            public init(ap: Polynomial, bp: Polynomial) {
                self.ap = ap
                self.bp = bp
            }
        }
    }

    /// Σ coefficient · u^p · v^q. `order` is the FITS `A_ORDER` and so on: the highest p + q the polynomial may have.
    /// Terms are kept sorted without zero coefficients, so equal polynomials compare equal.
    public struct Polynomial: Sendable, Equatable, Codable {
        public struct Term: Sendable, Equatable, Codable {
            public var p: Int
            public var q: Int
            public var coefficient: Double

            public init(p: Int, q: Int, coefficient: Double) {
                self.p = p
                self.q = q
                self.coefficient = coefficient
            }
        }

        public private(set) var order: Int
        public private(set) var terms: [Term]

        public init(order: Int, terms: [Term]) {
            self.order = order
            self.terms = terms.filter { $0.coefficient != 0 }.sorted { ($0.p, $0.q) < ($1.p, $1.q) }
        }

        public func value(u: Double, v: Double) -> Double {
            terms.reduce(0) { $0 + $1.coefficient * Self.power(u, $1.p) * Self.power(v, $1.q) }
        }

        func derivativeU(u: Double, v: Double) -> Double {
            terms.reduce(0) { $0 + ($1.p == 0 ? 0 : $1.coefficient * Double($1.p) * Self.power(u, $1.p - 1) * Self.power(v, $1.q)) }
        }

        func derivativeV(u: Double, v: Double) -> Double {
            terms.reduce(0) { $0 + ($1.q == 0 ? 0 : $1.coefficient * Double($1.q) * Self.power(u, $1.p) * Self.power(v, $1.q - 1)) }
        }

        private static func power(_ base: Double, _ exponent: Int) -> Double {
            var result = 1.0
            for _ in 0..<exponent { result *= base }
            return result
        }

        /// The polynomial in x, y after substituting u = m11·x + m12·y and v = m21·x + m22·y.
        fileprivate func substituted(by matrix: Matrix) -> [Exponents: Double] {
            let u: [Exponents: Double] = [Exponents(p: 1, q: 0): matrix.m11, Exponents(p: 0, q: 1): matrix.m12]
            let v: [Exponents: Double] = [Exponents(p: 1, q: 0): matrix.m21, Exponents(p: 0, q: 1): matrix.m22]
            var result: [Exponents: Double] = [:]
            for term in terms {
                var product: [Exponents: Double] = [Exponents(p: 0, q: 0): term.coefficient]
                for _ in 0..<term.p { product = Self.multiply(product, u) }
                for _ in 0..<term.q { product = Self.multiply(product, v) }
                for (key, value) in product { result[key, default: 0] += value }
            }
            return result
        }

        private static func multiply(_ lhs: [Exponents: Double], _ rhs: [Exponents: Double]) -> [Exponents: Double] {
            var result: [Exponents: Double] = [:]
            for (left, leftValue) in lhs {
                for (right, rightValue) in rhs {
                    result[Exponents(p: left.p + right.p, q: left.q + right.q), default: 0] += leftValue * rightValue
                }
            }
            return result
        }
    }

    fileprivate struct Exponents: Hashable {
        var p: Int
        var q: Int
    }
}

extension WCS.SIP {
    /// The distortion of the same sky in an image whose pixel offsets d' relate to the old ones by d = M·d':
    /// the correction function F becomes M⁻¹ · F(M · d'). Applies to the forward (A, B) and the inverse (AP, BP) pair alike.
    fileprivate func transformed(by matrix: WCS.Matrix, inverse matrixInverse: WCS.Matrix) -> WCS.SIP {
        func pair(_ first: WCS.Polynomial, _ second: WCS.Polynomial) -> (WCS.Polynomial, WCS.Polynomial) {
            let substitutedFirst = first.substituted(by: matrix), substitutedSecond = second.substituted(by: matrix)
            func combine(_ weightFirst: Double, _ weightSecond: Double) -> WCS.Polynomial {
                var terms: [WCS.Polynomial.Term] = []
                for key in Set(substitutedFirst.keys).union(substitutedSecond.keys) {
                    let coefficient = weightFirst * (substitutedFirst[key] ?? 0) + weightSecond * (substitutedSecond[key] ?? 0)
                    terms.append(WCS.Polynomial.Term(p: key.p, q: key.q, coefficient: coefficient))
                }
                // A polynomial keeps its own order unless the other one is mixed into it.
                let order = max(weightFirst != 0 ? first.order : 0, weightSecond != 0 ? second.order : 0)
                return WCS.Polynomial(order: order, terms: terms)
            }
            return (combine(matrixInverse.m11, matrixInverse.m12), combine(matrixInverse.m21, matrixInverse.m22))
        }
        let (newA, newB) = pair(a, b)
        let newInverse = inverse.map { inverse -> WCS.SIP.Inverse in
            let (newAP, newBP) = pair(inverse.ap, inverse.bp)
            return WCS.SIP.Inverse(ap: newAP, bp: newBP)
        }
        return WCS.SIP(a: newA, b: newB, inverse: newInverse)
    }
}

// MARK: - Projection

extension WCS {
    /// The sky position shown by `pixel`. A TAN projection is defined everywhere on the plane.
    public func skyCoordinate(forPixel pixel: PixelPoint) -> SkyCoordinate {
        var u = pixel.x - crpix.x, v = pixel.y - crpix.y
        if let sip {
            (u, v) = (u + sip.a.value(u: u, v: v), v + sip.b.value(u: u, v: v))
        }
        let x = cd.m11 * u + cd.m12 * v
        let y = cd.m21 * u + cd.m22 * v

        // Paper II, section 5.1.3: native longitude/latitude of the gnomonic projection, then eq. 2 to the celestial sphere.
        let radians = Double.pi / 180
        let k = 180 / Double.pi
        let radius = hypot(x, y)
        let sinTheta = k / hypot(k, radius), cosTheta = radius / hypot(k, radius)
        let sign = nativeLongitudeSign
        let sinDeltaPhi = radius == 0 ? 0 : sign * x / radius
        let cosDeltaPhi = radius == 0 ? 0 : -sign * y / radius
        let (sinPole, cosPole) = (sin(crval.dec * radians), cos(crval.dec * radians))
        let sinDec = sinTheta * sinPole + cosTheta * cosPole * cosDeltaPhi
        let east = -cosTheta * sinDeltaPhi
        let north = sinTheta * cosPole - cosTheta * sinPole * cosDeltaPhi
        return SkyCoordinate(ra: crval.ra + atan2(east, north) / radians, dec: atan2(sinDec, hypot(east, north)) / radians)
    }

    /// The pixel that shows `sky`, or nil when the position is on the far hemisphere (90° or more from the center
    /// of the projection) or the matrix cannot be inverted.
    public func pixel(forSky sky: SkyCoordinate) -> PixelPoint? {
        let radians = Double.pi / 180
        let k = 180 / Double.pi
        let deltaRA = (sky.ra - crval.ra) * radians
        let (sinDec, cosDec) = (sin(sky.dec * radians), cos(sky.dec * radians))
        let (sinPole, cosPole) = (sin(crval.dec * radians), cos(crval.dec * radians))
        // Paper II eq. 5: sin θ, and cos θ · (sin, cos) of the native longitude measured from the pole's.
        let sinTheta = sinDec * sinPole + cosDec * cosPole * cos(deltaRA)
        guard sinTheta > 1e-12 else { return nil }
        let s = -cosDec * sin(deltaRA)
        let c = sinDec * cosPole - cosDec * sinPole * cos(deltaRA)
        let sign = nativeLongitudeSign
        let x = k * sign * s / sinTheta
        let y = -k * sign * c / sinTheta
        guard let inverse = cd.inverse else { return nil }
        let target = (u: inverse.m11 * x + inverse.m12 * y, v: inverse.m21 * x + inverse.m22 * y)
        guard let offset = undistorted(target) else { return nil }
        return PixelPoint(x: crpix.x + offset.u, y: crpix.y + offset.v)
    }

    /// +1 when the native longitude of the celestial pole is 0°, -1 when it is 180° (Paper II: LONPOLE defaults to 180°
    /// unless the reference point is the north pole, δ0 ≥ θ0 = 90°).
    private var nativeLongitudeSign: Double { crval.dec >= 90 ? 1 : -1 }

    /// The pixel offsets (u, v) that SIP maps onto `target`, by Newton's method from the AP/BP guess when there is one.
    private func undistorted(_ target: (u: Double, v: Double)) -> (u: Double, v: Double)? {
        guard let sip else { return target }
        var (u, v) = target
        if let inverse = sip.inverse {
            (u, v) = (target.u + inverse.ap.value(u: target.u, v: target.v), target.v + inverse.bp.value(u: target.u, v: target.v))
        }
        for _ in 0..<50 {
            let residualU = u + sip.a.value(u: u, v: v) - target.u
            let residualV = v + sip.b.value(u: u, v: v) - target.v
            let jacobian = Matrix(
                m11: 1 + sip.a.derivativeU(u: u, v: v), m12: sip.a.derivativeV(u: u, v: v),
                m21: sip.b.derivativeU(u: u, v: v), m22: 1 + sip.b.derivativeV(u: u, v: v)
            )
            guard let inverse = jacobian.inverse else { return nil }
            let stepU = inverse.m11 * residualU + inverse.m12 * residualV
            let stepV = inverse.m21 * residualU + inverse.m22 * residualV
            u -= stepU
            v -= stepV
            if abs(stepU) < 1e-13 * max(1, abs(u)) && abs(stepV) < 1e-13 * max(1, abs(v)) { break }
        }
        return u.isFinite && v.isFinite ? (u, v) : nil
    }
}

// MARK: - Derived values

extension WCS {
    /// Arcseconds per pixel: the square root of the area one pixel covers.
    public var pixelScale: Double { abs(cd.determinant).squareRoot() * 3600 }

    /// Whether the picture is a mirror image of the sky: with north up, east is to the right instead of to the left.
    /// (In the top-down pixel space of `ImageBuffer` the CD matrix of a normal picture has a positive determinant.)
    public var isMirrored: Bool { cd.determinant < 0 }

    /// The angle of celestial north against the image's up direction in degrees, counterclockwise on screen (towards
    /// the left edge for a normal picture), in -180...180. 0 means north is up.
    public var rotationDegrees: Double {
        // North is the pixel direction d with cd · d = (0, +1)·k; with y running down, up is -y.
        guard let inverse = cd.inverse else { return 0 }
        let (dx, dy) = (inverse.m12, inverse.m22)
        var angle = atan2(-dy, dx) * 180 / Double.pi - 90
        if angle <= -180 { angle += 360 }
        if angle > 180 { angle -= 360 }
        return angle
    }

    /// The sky position of the image center, between the middle pixels for an even size.
    public func center(width: Int, height: Int) -> SkyCoordinate {
        skyCoordinate(forPixel: PixelPoint(x: Double(width - 1) / 2, y: Double(height - 1) / 2))
    }

    /// The angular size of the image in degrees, measured along the middle row and the middle column from edge to edge.
    public func fieldSize(width: Int, height: Int) -> (width: Double, height: Double) {
        let middle = PixelPoint(x: Double(width - 1) / 2, y: Double(height - 1) / 2)
        func separation(_ first: PixelPoint, _ second: PixelPoint) -> Double {
            skyCoordinate(forPixel: first).angularSeparation(to: skyCoordinate(forPixel: second))
        }
        return (
            separation(PixelPoint(x: -0.5, y: middle.y), PixelPoint(x: Double(width) - 0.5, y: middle.y)),
            separation(PixelPoint(x: middle.x, y: -0.5), PixelPoint(x: middle.x, y: Double(height) - 0.5))
        )
    }
}

// MARK: - Following the pixels

extension WCS {
    /// The WCS of an image whose pixel p' shows what pixel p = `matrix` · p' + `offset` of this image showed — the
    /// description of every crop, flip, rotation, bin and resample. Nil when `matrix` cannot be inverted.
    public func remapped(by matrix: Matrix, offset: PixelPoint) -> WCS? {
        guard let inverse = matrix.inverse else { return nil }
        let moved = (x: crpix.x - offset.x, y: crpix.y - offset.y)
        return WCS(
            crval: crval,
            crpix: PixelPoint(x: inverse.m11 * moved.x + inverse.m12 * moved.y, y: inverse.m21 * moved.x + inverse.m22 * moved.y),
            cd: cd * matrix,
            sip: sip?.transformed(by: matrix, inverse: inverse)
        )
    }

    /// The WCS after cutting the image down to the rectangle starting at (`x`, `y`).
    public func cropped(x: Int, y: Int) -> WCS {
        remapped(by: .identity, offset: PixelPoint(x: Double(x), y: Double(y)))!
    }

    /// The WCS after reordering the pixels with `transform`, for a source of `width` × `height` pixels.
    public func transformed(by transform: RightAngleTransform, sourceWidth width: Int, sourceHeight height: Int) -> WCS {
        let origin = transform.sourcePixel(forTargetX: 0, y: 0, sourceWidth: width, sourceHeight: height)
        let stepX = transform.sourcePixel(forTargetX: 1, y: 0, sourceWidth: width, sourceHeight: height)
        let stepY = transform.sourcePixel(forTargetX: 0, y: 1, sourceWidth: width, sourceHeight: height)
        let matrix = Matrix(
            m11: Double(stepX.x - origin.x), m12: Double(stepY.x - origin.x),
            m21: Double(stepX.y - origin.y), m22: Double(stepY.y - origin.y)
        )
        return remapped(by: matrix, offset: PixelPoint(x: Double(origin.x), y: Double(origin.y)))!
    }

    /// The WCS of the image with its rows in reverse order.
    public func flippedVertically(height: Int) -> WCS {
        remapped(by: Matrix(m11: 1, m12: 0, m21: 0, m22: -1), offset: PixelPoint(x: 0, y: Double(height - 1)))!
    }

    /// The WCS after shrinking by `factor` per axis with block averaging (the new pixel (0, 0) is the mean of the
    /// old pixels 0..<factor, so it sits at old coordinate (factor - 1) / 2).
    public func binned(by factor: Int) -> WCS {
        let size = Double(factor)
        return remapped(by: Matrix(m11: size, m12: 0, m21: 0, m22: size), offset: PixelPoint(x: (size - 1) / 2, y: (size - 1) / 2))!
    }

    // MARK: FITS pixel space

    /// A WCS read from a FITS header, with the values as the file spells them (`crpix` 1-based), into the pixel space
    /// of an `ImageBuffer`. `rowsRunUp` is true when the file's first row is the bottom row of the buffer (every
    /// bottom-up FITS file and XISF files, whose keywords follow the FITS convention), false when its rows already run
    /// top-down (`ROWORDER = 'TOP-DOWN'`).
    public static func fromFITS(_ file: WCS, imageHeight height: Int, rowsRunUp: Bool) -> WCS {
        var zeroBased = file
        zeroBased.crpix = PixelPoint(x: file.crpix.x - 1, y: file.crpix.y - 1)
        return rowsRunUp ? zeroBased.flippedVertically(height: height) : zeroBased
    }

    /// The inverse of `fromFITS`: the values to write as `CRPIX`, `CD` and the SIP cards for an image of this height.
    public func forFITS(imageHeight height: Int, rowsRunUp: Bool) -> WCS {
        var file = rowsRunUp ? flippedVertically(height: height) : self
        file.crpix = PixelPoint(x: file.crpix.x + 1, y: file.crpix.y + 1)
        return file
    }
}

// MARK: - Keywords

extension WCS {
    /// Whether a FITS keyword belongs to a world coordinate system: `CTYPEn`, `CRVALn`, `CRPIXn`, `CUNITn`, `CDELTn`,
    /// `CROTAn`, `CDi_j`, `PCi_j`, `PVi_m`, `LONPOLE`, `LATPOLE`, `RADESYS`, `EQUINOX`, `WCSAXES` and the SIP keywords
    /// `A_ORDER`, `A_p_q`, `B_…`, `AP_…`, `BP_…`. A geometry module that cannot follow a world coordinate system
    /// removes all of these, so no stale one is left behind.
    public static func isWorldCoordinateKeyword(_ keyword: String) -> Bool {
        for prefix in ["CTYPE", "CRVAL", "CRPIX", "CUNIT", "CDELT", "CROTA", "PV"] where keyword.hasPrefix(prefix) {
            return keyword.dropFirst(prefix.count).allSatisfy { $0.isNumber || $0 == "_" } && keyword.count > prefix.count
        }
        if ["LONPOLE", "LATPOLE", "RADESYS", "RADECSYS", "EQUINOX", "WCSAXES"].contains(keyword) { return true }
        for prefix in ["CD", "PC"] where keyword.hasPrefix(prefix) {
            let rest = Array(keyword.dropFirst(prefix.count))
            return rest.count == 3 && rest[0].isNumber && rest[1] == "_" && rest[2].isNumber
        }
        for prefix in ["AP_", "BP_", "A_", "B_"] where keyword.hasPrefix(prefix) {
            let rest = Array(keyword.dropFirst(prefix.count))
            return keyword.dropFirst(prefix.count) == "ORDER" || (rest.count == 3 && rest[0].isNumber && rest[1] == "_" && rest[2].isNumber)
        }
        return false
    }
}
