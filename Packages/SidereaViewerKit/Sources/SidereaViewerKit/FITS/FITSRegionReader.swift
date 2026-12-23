import Foundation

// SIDEREA-138: reads a downsampled picture or a part of a FITS file band by band, so a phone never holds the full-size image.
// A 6000 x 4000 RGB Float32 stack is about 290 MB; reading it whole costs a few times that. Here only one band of rows and the
// (small) result are in memory at a time.

/// A part of an image read with `FITSReader.readRegion`.
public struct FITSRegion: Sendable, Equatable {
    /// The pixels, each averaged from a `factor` x `factor` box of the file.
    public let image: ImageBuffer
    /// The position of the region's top-left pixel in the file's image, in image pixels (a multiple of `factor`).
    public let x: Int
    public let y: Int
    public let factor: Int

    /// The area of the file's image the region covers, in image pixels.
    public var coveredWidth: Int { image.width * factor }
    public var coveredHeight: Int { image.height * factor }
}

extension FITSReader {
    /// Rows read at a time (rounded to a multiple of the factor).
    static let bandRows = 128

    /// The whole image shrunk by the smallest whole factor that brings its longer side to `maxDimension` or below;
    /// the same pixels as `read(from:).downsampled(maxDimension:)`, without the full-size copy.
    public func readDownsampled(maxDimension: Int, from url: URL) throws -> ImageBuffer {
        precondition(maxDimension > 0, "maxDimension must be positive")
        let info = try readInfo(from: url)
        let longest = max(info.width, info.height)
        let factor = longest > maxDimension ? (longest + maxDimension - 1) / maxDimension : 1
        return try readRegion(x: 0, y: 0, width: info.width, height: info.height, factor: factor, from: url).image
    }

    /// The pixels of the rectangle (`x`, `y`, `width`, `height`, in image pixels) shrunk by `factor`. The rectangle is clipped to
    /// the image and widened to whole multiples of `factor` counted from the image's top-left corner, so the boxes are the same ones
    /// a downsampled copy of the whole image has. WCS cards follow only when the region is the whole image.
    public func readRegion(x: Int, y: Int, width: Int, height: Int, factor: Int, from url: URL) throws -> FITSRegion {
        precondition(factor > 0, "factor must be positive")
        let info = try readInfo(from: url)
        let left = min(max(x, 0), info.width - 1), top = min(max(y, 0), info.height - 1)
        let right = min(max(x + width, left + 1), info.width), bottom = min(max(y + height, top + 1), info.height)
        let x0 = left / factor * factor, y0 = top / factor * factor
        let x1 = min((right + factor - 1) / factor * factor, info.width)
        let y1 = min((bottom + factor - 1) / factor * factor, info.height)
        let outWidth = (x1 - x0 + factor - 1) / factor, outHeight = (y1 - y0 + factor - 1) / factor

        var metadata = info.metadata
        let isWhole = x0 == 0 && y0 == 0 && x1 == info.width && y1 == info.height
        if isWhole, let wcs = metadata.wcs, factor > 1 { metadata.wcs = wcs.binned(by: factor) } else if !isWhole || info.metadata.wcs == nil { metadata.removeWorldCoordinates() }
        var result = ImageBuffer(width: outWidth, height: outHeight, channelCount: info.channelCount, metadata: metadata)

        let rowsPerBand = factor * max(1, Self.bandRows / factor)
        var rowStart = y0
        while rowStart < y1 {
            let rows = rowStart..<min(rowStart + rowsPerBand, y1)
            var band = try readRows(rows, from: url)
            if x0 != 0 || x1 != info.width { band = band.cropped(x: x0, y: 0, width: x1 - x0, height: band.height) }
            let shrunk = band.downsampled(factor: factor)
            let targetRow = (rowStart - y0) / factor
            for channel in 0..<info.channelCount {
                for row in 0..<shrunk.height {
                    let source = channel * shrunk.pixelsPerChannel + row * shrunk.width
                    let target = channel * result.pixelsPerChannel + (targetRow + row) * outWidth
                    result.pixels.replaceSubrange(target..<(target + outWidth), with: shrunk.pixels[source..<(source + shrunk.width)])
                }
            }
            rowStart = rows.upperBound
        }
        return FITSRegion(image: result, x: x0, y: y0, factor: factor)
    }
}

extension FITSReader {
    /// Every `stride`-th pixel in both directions, with the values exactly as in the file. Averaging boxes (as `readDownsampled` does)
    /// lowers the noise, so statistics for a stretch have to come from untouched pixels; a sample of about a million of them is
    /// plenty for a median and a MAD.
    public func readSample(stride: Int, from url: URL) throws -> ImageBuffer {
        precondition(stride > 0, "stride must be positive")
        let info = try readInfo(from: url)
        let outWidth = (info.width + stride - 1) / stride, outHeight = (info.height + stride - 1) / stride
        var result = ImageBuffer(width: outWidth, height: outHeight, channelCount: info.channelCount)
        let rowsPerBand = stride * max(1, Self.bandRows / stride)
        var rowStart = 0
        while rowStart < info.height {
            let rows = rowStart..<min(rowStart + rowsPerBand, info.height)
            let band = try readRows(rows, from: url)
            for channel in 0..<info.channelCount {
                for row in Swift.stride(from: 0, to: band.height, by: stride) {
                    let source = channel * band.pixelsPerChannel + row * band.width
                    let target = channel * result.pixelsPerChannel + (rowStart + row) / stride * outWidth
                    for column in 0..<outWidth { result.pixels[target + column] = band.pixels[source + column * stride] }
                }
            }
            rowStart = rows.upperBound
        }
        return result
    }
}
