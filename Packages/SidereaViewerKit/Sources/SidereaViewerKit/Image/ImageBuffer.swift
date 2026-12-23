/// A linear Float32 image — the single pixel format every module and every file format works on.
///
/// Layout is planar: all pixels of channel 0 row by row (top row first), then channel 1, and so on.
/// Values are nominally in 0...1, but intermediate results may leave that range;
/// only display and export clamp. `metadata` rides along: modules that start from `var result = image`
/// pass it on unchanged.
public struct ImageBuffer: Sendable, Equatable {
    public let width: Int
    public let height: Int
    /// 1 for mono, 3 for RGB.
    public let channelCount: Int
    public var pixels: [Float]
    public var metadata: ImageMetadata

    public init(width: Int, height: Int, channelCount: Int, pixels: [Float], metadata: ImageMetadata = ImageMetadata()) {
        precondition(width > 0 && height > 0, "Image dimensions must be positive")
        precondition(channelCount == 1 || channelCount == 3, "Only mono and RGB images are supported")
        precondition(pixels.count == width * height * channelCount, "Pixel count does not match dimensions")
        self.width = width
        self.height = height
        self.channelCount = channelCount
        self.pixels = pixels
        self.metadata = metadata
    }

    public init(width: Int, height: Int, channelCount: Int, repeating value: Float = 0, metadata: ImageMetadata = ImageMetadata()) {
        self.init(
            width: width,
            height: height,
            channelCount: channelCount,
            pixels: [Float](repeating: value, count: width * height * channelCount),
            metadata: metadata
        )
    }

    public var pixelsPerChannel: Int { width * height }

    /// The slice of `pixels` that holds one channel.
    public func channelRange(_ channel: Int) -> Range<Int> {
        let start = channel * pixelsPerChannel
        return start..<(start + pixelsPerChannel)
    }
}

extension ImageBuffer {
    /// A copy shrunk by the smallest whole factor that brings the longer side to `maxDimension` or below:
    /// every output pixel is the plain average of a factor × factor box (edge boxes average what exists).
    /// Aspect ratio and channel layout are kept; an image that already fits is returned unchanged.
    /// A mono image with a `bayerPattern` keeps its mosaic: whole 2×2 cells are picked instead of averaged.
    public func downsampled(maxDimension: Int) -> ImageBuffer {
        precondition(maxDimension > 0, "maxDimension must be positive")
        let longest = max(width, height)
        guard longest > maxDimension else { return self }
        return downsampled(factor: (longest + maxDimension - 1) / maxDimension)
    }

    /// A copy shrunk by exactly `factor` (see `downsampled(maxDimension:)`); a factor of 1 returns the image unchanged.
    public func downsampled(factor: Int) -> ImageBuffer {
        precondition(factor > 0, "factor must be positive")
        guard factor > 1 else { return self }
        let newWidth = (width + factor - 1) / factor
        let newHeight = (height + factor - 1) / factor

        var result = ImageBuffer(width: newWidth, height: newHeight, channelCount: channelCount, metadata: metadata)
        if let wcs = metadata.wcs { result.metadata.wcs = wcs.binned(by: factor) } else { result.metadata.removeWorldCoordinates() }
        if metadata.bayerPattern != nil && channelCount == 1 {
            // Averaging a Bayer mosaic mixes its colors. Pick whole 2×2 cells instead, so the result is still a
            // mosaic with the same pattern (aliased, which is fine for a preview).
            func source(_ position: Int, limit: Int) -> Int {
                let index = (position / 2) * 2 * factor + position % 2
                return index < limit ? index : index - 2
            }
            for y in 0..<newHeight {
                let row = source(y, limit: height) * width
                for x in 0..<newWidth {
                    result.pixels[y * newWidth + x] = pixels[row + source(x, limit: width)]
                }
            }
            return result
        }
        for channel in 0..<channelCount {
            let source = channel * pixelsPerChannel
            let target = channel * newWidth * newHeight
            for y in 0..<newHeight {
                let rows = (y * factor)..<min((y + 1) * factor, height)
                for x in 0..<newWidth {
                    let columns = (x * factor)..<min((x + 1) * factor, width)
                    var sum: Float = 0
                    for row in rows {
                        let start = source + row * width
                        for column in columns { sum += pixels[start + column] }
                    }
                    result.pixels[target + y * newWidth + x] = sum / Float(rows.count * columns.count)
                }
            }
        }
        return result
    }
}
