import Foundation
@testable import SidereaViewerKit

// Test fixture only: the viewer reads FITS, it never writes it. The tests build their files with it.

/// Writes an image as the primary HDU of a FITS file with 32-bit float data (BITPIX −32):
/// NAXIS 2 for mono, NAXIS 3 with three planes for RGB. Values are written as they are, unclamped.
/// Rows are flipped back to FITS's bottom-up order and the metadata goes into the header,
/// so `FITSReader` returns the same buffer.
struct FITSWriter {
    func write(_ image: ImageBuffer, to url: URL) throws {
        try Data(encode(image)).write(to: url, options: .atomic)
    }

    func encode(_ image: ImageBuffer) throws -> [UInt8] {
        var bytes = Self.header(
            width: image.width, height: image.height, channelCount: image.channelCount, metadata: image.metadata
        )
        bytes.reserveCapacity(bytes.count + image.pixels.count * 4 + FITSReader.blockSize)
        for channel in 0..<image.channelCount {
            let plane = channel * image.pixelsPerChannel
            for row in (0..<image.height).reversed() {
                let start = plane + row * image.width
                for value in image.pixels[start..<(start + image.width)] {
                    let bits = value.bitPattern
                    bytes += [UInt8(bits >> 24), UInt8((bits >> 16) & 0xFF), UInt8((bits >> 8) & 0xFF), UInt8(bits & 0xFF)]
                }
            }
        }
        bytes += [UInt8](repeating: 0, count: Self.padding(for: bytes.count))
        return bytes
    }

    /// The size of the file `write` produces for an image of this geometry and metadata, without any pixel data at hand.
    static func encodedSize(width: Int, height: Int, channelCount: Int, metadata: ImageMetadata) -> Int {
        let header = Self.header(width: width, height: height, channelCount: channelCount, metadata: metadata).count
        let data = width * height * channelCount * 4
        return header + data + padding(for: data)
    }

    /// The header cards, padded to whole blocks; they depend on the geometry and the metadata only.
    private static func header(width: Int, height: Int, channelCount: Int, metadata: ImageMetadata) -> [UInt8] {
        var cards = [
            FITSHeader.card("SIMPLE", "T"),
            FITSHeader.card("BITPIX", "-32"),
            FITSHeader.card("NAXIS", channelCount == 1 ? "2" : "3"),
            FITSHeader.card("NAXIS1", "\(width)"),
            FITSHeader.card("NAXIS2", "\(height)"),
        ]
        if channelCount != 1 { cards.append(FITSHeader.card("NAXIS3", "\(channelCount)")) }
        cards.append(FITSHeader.card("ROWORDER", "'BOTTOM-UP'"))
        cards += FITSHeader.cards(for: metadata, height: height, imageHeight: height)
        cards.append("END")

        var bytes = cards.flatMap { Array($0.padding(toLength: FITSReader.cardSize, withPad: " ", startingAt: 0).utf8) }
        bytes += [UInt8](repeating: 0x20, count: padding(for: bytes.count))
        return bytes
    }

    private static func padding(for count: Int) -> Int {
        (FITSReader.blockSize - count % FITSReader.blockSize) % FITSReader.blockSize
    }
}
