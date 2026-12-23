import Foundation
import Testing
@testable import SidereaViewerKit

struct FITSRegionReaderTests {
    /// A 53 x 301 RGB image (taller than two bands) with a different value at every pixel of every channel.
    private func writeFixture(channels: Int = 3) throws -> (url: URL, image: ImageBuffer) {
        let width = 53, height = 301
        var image = ImageBuffer(width: width, height: height, channelCount: channels)
        for channel in 0..<channels {
            for y in 0..<height {
                for x in 0..<width { image.pixels[channel * width * height + y * width + x] = Float((x * 7 + y * 13 + channel * 29) % 251) / 251 }
            }
        }
        let url = FileManager.default.temporaryDirectory.appending(path: "region-\(UUID().uuidString).fits")
        try FITSWriter().write(image, to: url)
        return (url, image)
    }

    @Test func downsampledReadEqualsDownsamplingTheWholeImage() throws {
        let (url, image) = try writeFixture()
        defer { try? FileManager.default.removeItem(at: url) }
        for maxDimension in [301, 150, 100, 64] {
            let streamed = try FITSReader().readDownsampled(maxDimension: maxDimension, from: url)
            let whole = try FITSReader().read(from: url).downsampled(maxDimension: maxDimension)
            #expect(streamed.width == whole.width && streamed.height == whole.height)
            #expect(streamed.pixels == whole.pixels)
        }
    }

    @Test func monoImagesWork() throws {
        let (url, _) = try writeFixture(channels: 1)
        defer { try? FileManager.default.removeItem(at: url) }
        let streamed = try FITSReader().readDownsampled(maxDimension: 100, from: url)
        let whole = try FITSReader().read(from: url).downsampled(maxDimension: 100)
        #expect(streamed.channelCount == 1)
        #expect(streamed.pixels == whole.pixels)
    }

    @Test func aRegionIsTheMatchingPartOfTheDownsampledImage() throws {
        let (url, _) = try writeFixture()
        defer { try? FileManager.default.removeItem(at: url) }
        let region = try FITSReader().readRegion(x: 10, y: 130, width: 30, height: 140, factor: 3, from: url)
        // Widened to multiples of 3 from the corner: x 9..<42, y 129..<270.
        #expect(region.x == 9 && region.y == 129 && region.factor == 3)
        #expect(region.image.width == 11 && region.image.height == 47)
        let expected = try FITSReader().read(from: url).downsampled(factor: 3).cropped(x: 3, y: 43, width: 11, height: 47)
        #expect(region.image.pixels == expected.pixels)
        #expect(region.coveredWidth == 33)
    }

    @Test func aRegionAtTheEdgeKeepsTheLastPartialBox() throws {
        let (url, _) = try writeFixture()
        defer { try? FileManager.default.removeItem(at: url) }
        let region = try FITSReader().readRegion(x: 40, y: 250, width: 500, height: 500, factor: 4, from: url)
        let full = try FITSReader().read(from: url).downsampled(factor: 4)
        let expected = full.cropped(x: 10, y: 62, width: full.width - 10, height: full.height - 62)
        #expect(region.image.width == expected.width && region.image.height == expected.height)
        #expect(region.image.pixels == expected.pixels)
    }

    @Test func aFactorOfOneReturnsTheRegionUnchanged() throws {
        let (url, image) = try writeFixture()
        defer { try? FileManager.default.removeItem(at: url) }
        let region = try FITSReader().readRegion(x: 5, y: 120, width: 20, height: 100, factor: 1, from: url)
        let expected = image.cropped(x: 5, y: 120, width: 20, height: 100)
        #expect(region.image.pixels == expected.pixels)
    }

    @Test func aSampleHoldsEveryStrideThPixelUnchanged() throws {
        let (url, image) = try writeFixture()
        defer { try? FileManager.default.removeItem(at: url) }
        let sample = try FITSReader().readSample(stride: 4, from: url)
        #expect(sample.width == 14 && sample.height == 76)
        for channel in 0..<3 {
            for (sy, y) in stride(from: 0, to: image.height, by: 4).enumerated() {
                for (sx, x) in stride(from: 0, to: image.width, by: 4).enumerated() {
                    #expect(sample.pixels[channel * sample.pixelsPerChannel + sy * sample.width + sx] == image.pixels[channel * image.pixelsPerChannel + y * image.width + x])
                }
            }
        }
    }
}
