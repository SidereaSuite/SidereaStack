import Foundation

/// The color filter layout of a one-shot-color sensor, named by the 2×2 cell at the image's top-left pixel
/// (first row, then second row): RGGB means red at (0, 0), green at (1, 0) and (0, 1), blue at (1, 1).
public enum BayerPattern: String, Sendable, Equatable, CaseIterable {
    case rggb, bggr, grbg, gbrg

    /// The pattern seen from a top-left corner moved by `x` columns and `y` rows. An odd shift swaps the
    /// columns or rows of the cell — which is what flipping an image with an even row count does.
    public func shifted(x: Int, y: Int) -> BayerPattern {
        var cell = Array(rawValue)
        if !x.isMultiple(of: 2) { cell = [cell[1], cell[0], cell[3], cell[2]] }
        if !y.isMultiple(of: 2) { cell = [cell[2], cell[3], cell[0], cell[1]] }
        return BayerPattern(rawValue: String(cell))!
    }

    /// The pattern of an image of `width` × `height` pixels after `transform`, relative to the new top-left pixel.
    /// Only the parity of a source pixel's position matters, so this reads the colors of the four source pixels
    /// that land at (0, 0), (1, 0), (0, 1) and (1, 1) — which ones they are depends on the image size.
    public func transformed(by transform: RightAngleTransform, sourceWidth width: Int, sourceHeight height: Int) -> BayerPattern {
        let cell = Array(rawValue)
        var result = ""
        for y in 0..<2 {
            for x in 0..<2 {
                let source = transform.sourcePixel(forTargetX: x, y: y, sourceWidth: width, sourceHeight: height)
                // Positions can be negative for images only one pixel wide or high; take the parity, not the remainder.
                result.append(cell[(source.y & 1) * 2 + (source.x & 1)])
            }
        }
        return BayerPattern(rawValue: result)!
    }

    /// Accepts the spellings capture programs write, e.g. "RGGB" or "rggb".
    public init?(fitsValue: String) {
        self.init(rawValue: fitsValue.trimmingCharacters(in: .whitespaces).lowercased())
    }
}

/// A lossless reordering of pixels: rotations by multiples of 90° and mirror flips. Each target pixel copies
/// exactly one source pixel, so nothing is interpolated.
public enum RightAngleTransform: String, Sendable, Equatable, CaseIterable {
    case rotateClockwise = "rotate-cw"
    case rotate180 = "rotate-180"
    case rotateCounterclockwise = "rotate-ccw"
    case flipHorizontal = "flip-horizontal"
    case flipVertical = "flip-vertical"

    /// Whether width and height trade places.
    public var swapsAxes: Bool {
        switch self {
        case .rotateClockwise, .rotateCounterclockwise: true
        case .rotate180, .flipHorizontal, .flipVertical: false
        }
    }

    /// The source pixel that lands at (`x`, `y`) in the result, for a source of `width` × `height` pixels.
    public func sourcePixel(forTargetX x: Int, y: Int, sourceWidth width: Int, sourceHeight height: Int) -> (x: Int, y: Int) {
        switch self {
        case .rotateClockwise: (y, height - 1 - x)
        case .rotateCounterclockwise: (width - 1 - y, x)
        case .rotate180: (width - 1 - x, height - 1 - y)
        case .flipHorizontal: (width - 1 - x, y)
        case .flipVertical: (x, height - 1 - y)
        }
    }
}

/// What a frame was taken for — decides where it goes in a stacking session.
public enum FrameType: String, Sendable, Equatable, CaseIterable {
    case light, dark, flat, bias, darkFlat

    /// Normalizes the IMAGETYP spellings of common capture programs ("LIGHT", "Light", "Light Frame"),
    /// "Flat Field", "Offset" for bias, "Dark Flat"/"FlatDark" and so on.
    public init?(fitsValue: String) {
        let value = fitsValue.lowercased()
        switch true {
        case value.contains("dark") && value.contains("flat"): self = .darkFlat
        case value.contains("light"), value.contains("science"): self = .light
        case value.contains("dark"): self = .dark
        case value.contains("flat"): self = .flat
        case value.contains("bias"), value.contains("offset"), value.contains("zero"): self = .bias
        default: return nil
        }
    }
}

/// Capture information that travels with an image: what the stacking chain needs as typed fields,
/// everything else from the file header as raw cards so it can be written back unchanged.
public struct ImageMetadata: Sendable, Equatable {
    /// Layout relative to the buffer's top-left pixel (after any row flip by the reader). Nil once debayered.
    public var bayerPattern: BayerPattern?
    /// Seconds.
    public var exposureTime: Double?
    public var frameType: FrameType?
    /// The camera's gain setting (FITS `GAIN`, e.g. 120 on a ZWO or N.I.N.A. capture). Not the XISF property
    /// `Instrument:Camera:Gain`, which is electrons per ADU and lands in `electronGain`.
    public var gain: Double?
    /// Conversion gain in electrons per ADU (FITS `EGAIN`, XISF `Instrument:Camera:Gain`, e.g. 0.25). A physical value
    /// of one camera, not a setting: carried along, never compared between frames.
    public var electronGain: Double?
    /// The ISO setting of a DSLR (`ISOSPEED`). Stands in for `gain` in the fit checks and master matching, where a
    /// camera names no gain.
    public var iso: Double?
    /// Degrees Celsius. The sensor's own reading only (`CCD-TEMP`, `SensorTemperature`), never the housing's.
    public var sensorTemperature: Double?
    public var filter: String?
    /// ISO 8601 as written by the capture program, e.g. "2026-10-24T21:13:05.123".
    public var dateObs: String?
    /// Where the telescope pointed, from the capture program (FITS `RA`/`DEC` or `OBJCTRA`/`OBJCTDEC`, XISF
    /// `Observation:Center:RA/Dec`). A hint that narrows a plate solve, not the image's own solution (that is `wcs`).
    public var pointing: SkyCoordinate?
    /// The target the capture program was told to image (`OBJECT`), e.g. "M 42". A hint for the plate solver.
    public var objectName: String?
    /// Focal length of the telescope in millimeters (`FOCALLEN`). A hint.
    public var focalLength: Double?
    /// Pixel size of the sensor in micrometers (`XPIXSZ`, else `PIXSIZE1`/`PIXSIZE`), as the file states it. A hint.
    public var pixelSize: Double?
    /// The binning the frame was captured with (`XBINNING`, `YBINNING`). A hint.
    public var binning: PixelBinning?
    /// The solved world coordinates of the image, in the pixel space of the buffer (see `WCS`). Geometry modules and
    /// resampling keep it in step with the pixels.
    public var wcs: WCS?
    /// Remaining header keywords with their raw values as they appear in the file (strings keep their quotes).
    public var headerCards: [String: String]

    public init(
        bayerPattern: BayerPattern? = nil,
        exposureTime: Double? = nil,
        frameType: FrameType? = nil,
        gain: Double? = nil,
        electronGain: Double? = nil,
        iso: Double? = nil,
        sensorTemperature: Double? = nil,
        filter: String? = nil,
        dateObs: String? = nil,
        pointing: SkyCoordinate? = nil,
        objectName: String? = nil,
        focalLength: Double? = nil,
        pixelSize: Double? = nil,
        binning: PixelBinning? = nil,
        wcs: WCS? = nil,
        headerCards: [String: String] = [:]
    ) {
        self.bayerPattern = bayerPattern
        self.exposureTime = exposureTime
        self.frameType = frameType
        self.gain = gain
        self.electronGain = electronGain
        self.iso = iso
        self.sensorTemperature = sensorTemperature
        self.filter = filter
        self.dateObs = dateObs
        self.pointing = pointing
        self.objectName = objectName
        self.focalLength = focalLength
        self.pixelSize = pixelSize
        self.binning = binning
        self.wcs = wcs
        self.headerCards = headerCards
    }

    /// Removes the world coordinate system, and with it the raw WCS cards of a header Siderea could not interpret
    /// (another projection, say): after a change of geometry none of them is true any more.
    public mutating func removeWorldCoordinates() {
        wcs = nil
        headerCards = headerCards.filter { !WCS.isWorldCoordinateKeyword($0.key) }
    }

    /// The pixel scale in arcseconds per pixel that pixel size, binning and focal length promise: 206.265 · pixel size ·
    /// binning / focal length. Nil without a pixel size and a focal length; a missing binning counts as 1. A rough
    /// start value only: capture programs differ in whether `XPIXSZ` already includes the binning.
    public var approximatePixelScale: Double? {
        guard let pixelSize, let focalLength, pixelSize > 0, focalLength > 0 else { return nil }
        return 206.265 * pixelSize * Double(binning?.x ?? 1) / focalLength
    }
}

/// How many sensor pixels were combined into one image pixel along each axis (`XBINNING`, `YBINNING`).
public struct PixelBinning: Sendable, Equatable {
    public var x: Int
    public var y: Int

    public init(x: Int, y: Int) {
        self.x = x
        self.y = y
    }
}

/// One piece of capture information an image actually has a value for, so a panel lists only rows with content.
public enum ImageMetadataField: Sendable, Equatable {
    case bayerPattern(BayerPattern)
    /// Seconds.
    case exposureTime(Double)
    case gain(Double)
    /// Degrees Celsius.
    case sensorTemperature(Double)
    case filter(String)
    case dateObs(String)
    case frameType(FrameType)
}

extension ImageMetadata {
    /// The typed fields that have a value, in the order a metadata list shows them. Empty or blank text counts as no value.
    public var presentFields: [ImageMetadataField] {
        func text(_ value: String?) -> String? {
            guard let trimmed = value?.trimmingCharacters(in: .whitespaces), !trimmed.isEmpty else { return nil }
            return trimmed
        }
        var fields: [ImageMetadataField] = []
        if let bayerPattern { fields.append(.bayerPattern(bayerPattern)) }
        if let exposureTime { fields.append(.exposureTime(exposureTime)) }
        if let gain { fields.append(.gain(gain)) }
        if let sensorTemperature { fields.append(.sensorTemperature(sensorTemperature)) }
        if let filter = text(filter) { fields.append(.filter(filter)) }
        if let dateObs = text(dateObs) { fields.append(.dateObs(dateObs)) }
        if let frameType { fields.append(.frameType(frameType)) }
        return fields
    }
}
