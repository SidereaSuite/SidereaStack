import CoreGraphics
import Foundation
import SidereaViewerKit

enum StretchMode: Sendable, Equatable {
    /// The Mac's auto-stretch from robust statistics.
    case auto
    case linear
}

/// A picture drawn over the image: `image` covers the image pixels `x ..< x + width` and `y ..< y + height`, one picture pixel
/// per `factor` image pixels.
struct RenderedLayer: Sendable {
    let image: CGImage
    let x: Int
    let y: Int
    let factor: Int
    var width: Int { image.width * factor }
    var height: Int { image.height * factor }
}

/// What opening a FITS file gives the viewer.
struct OpenedImage: Sendable {
    let info: FITSImageInfo
    let analysis: ImageAnalysis
    let layer: RenderedLayer
}

/// The pixels of one opened FITS file. It keeps only a display-size copy of the image (the long edge at most `displayDimension`)
/// and, while the user is zoomed in, one region around the visible part; the full-size image is never in memory. A 6000 x 4000
/// RGB stack would be about 290 MB as Float32.
actor FITSImageStore {
    static let displayDimension = 2048
    /// The most pixels a zoomed-in region may have (per channel).
    private static let tilePixelBudget = 12_000_000

    private let url: URL
    private var display: ImageBuffer?
    private var displayFactor = 1
    private var autoStretch: DisplayStretch?
    private var tile: FITSRegion?

    init(url: URL) {
        self.url = url
    }

    /// Reads the header, a display-size copy and a sample of untouched pixels for the statistics (averaging lowers the noise the
    /// auto-stretch measures), then renders the display copy.
    func open(stretch mode: StretchMode) async throws -> OpenedImage {
        let reader = FITSReader()
        let info = try reader.readInfo(from: url)
        let longest = max(info.width, info.height)
        displayFactor = max(1, (longest + Self.displayDimension - 1) / Self.displayDimension)
        let sampleStride = max(1, Int(Double(info.width * info.height / 1_000_000).squareRoot().rounded(.up)))
        let url = url
        async let sample = Self.sample(stride: sampleStride, from: url)
        async let shrunk = Self.shrunk(maxDimension: Self.displayDimension, from: url)
        let (sampleImage, displayImage) = try await (sample, shrunk)

        let analysis = ImageAnalysis(of: sampleImage)
        autoStretch = DisplayStretch.auto(statistics: analysis.statistics, linked: true)
        display = displayImage
        tile = nil
        guard let layer = renderDisplay(mode) else { throw ImageFileError.undecodableImage }
        return OpenedImage(info: info, analysis: analysis, layer: layer)
    }

    /// The display copy and the region (if any) drawn with another stretch.
    func render(stretch mode: StretchMode) -> (display: RenderedLayer?, tile: RenderedLayer?) {
        (renderDisplay(mode), renderTile(mode))
    }

    /// Reads the part of the image around `visible` (image pixels) sharp enough for a screen that shows `devicePixelsPerImagePixel`
    /// device pixels per image pixel. Returns nil, and forgets the region, when the display copy is already sharp enough.
    func loadTile(visible: ViewportRect, devicePixelsPerImagePixel density: Double, imageWidth: Int, imageHeight: Int, stretch mode: StretchMode) throws -> RenderedLayer? {
        // The display copy has 1/displayFactor pixels per image pixel.
        guard density > 1 / Double(displayFactor) * 1.001 else {
            tile = nil
            return nil
        }
        var factor = max(1, Int((1 / density).rounded(.down)))
        let padX = visible.width / 4, padY = visible.height / 4
        let left = max(Int(visible.x - padX), 0), top = max(Int(visible.y - padY), 0)
        let right = min(Int(visible.x + visible.width + padX) + 1, imageWidth), bottom = min(Int(visible.y + visible.height + padY) + 1, imageHeight)
        while (right - left) / factor * ((bottom - top) / factor) > Self.tilePixelBudget { factor += 1 }
        guard factor < displayFactor else {
            tile = nil
            return nil
        }
        let region = try FITSReader().readRegion(x: left, y: top, width: right - left, height: bottom - top, factor: factor, from: url)
        tile = region
        return renderTile(mode)
    }

    private func stretch(for mode: StretchMode) -> DisplayStretch? {
        mode == .auto ? autoStretch : nil
    }

    private func renderDisplay(_ mode: StretchMode) -> RenderedLayer? {
        guard let display else { return nil }
        let bytes = display.displayRGBA8(stretch: stretch(for: mode))
        guard let image = ImageLoading.cgImage(rgba: bytes, width: display.width, height: display.height) else { return nil }
        return RenderedLayer(image: image, x: 0, y: 0, factor: displayFactor)
    }

    private func renderTile(_ mode: StretchMode) -> RenderedLayer? {
        guard let tile else { return nil }
        let bytes = tile.image.displayRGBA8(stretch: stretch(for: mode))
        guard let image = ImageLoading.cgImage(rgba: bytes, width: tile.image.width, height: tile.image.height) else { return nil }
        return RenderedLayer(image: image, x: tile.x, y: tile.y, factor: tile.factor)
    }

    private nonisolated static func sample(stride: Int, from url: URL) throws -> ImageBuffer {
        try FITSReader().readSample(stride: stride, from: url)
    }

    private nonisolated static func shrunk(maxDimension: Int, from url: URL) throws -> ImageBuffer {
        try FITSReader().readDownsampled(maxDimension: maxDimension, from: url)
    }
}
