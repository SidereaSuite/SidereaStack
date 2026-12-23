import Foundation
import Testing
@testable import SidereaViewerKit

struct ImageBufferTests {
    @Test func channelRangeAddressesPlanarLayout() {
        let image = ImageBuffer(width: 2, height: 3, channelCount: 3)
        #expect(image.channelRange(0) == 0..<6)
        #expect(image.channelRange(2) == 12..<18)
    }
}

struct DownsamplingTests {
    @Test func averagesBoxesPerChannelAndKeepsSmallImages() {
        // 4×2 RGB; channel 0 is 0...7, channel 1 is 10 + 0...7, channel 2 is constant 5.
        let red = (0..<8).map(Float.init)
        let image = ImageBuffer(
            width: 4, height: 2, channelCount: 3,
            pixels: red + red.map { $0 + 10 } + [Float](repeating: 5, count: 8)
        )

        let small = image.downsampled(maxDimension: 2)
        #expect(small.width == 2 && small.height == 1)
        // Box (x 0-1, y 0-1) of channel 0 holds 0, 1, 4, 5; box (x 2-3) holds 2, 3, 6, 7.
        #expect(small.pixels == [2.5, 4.5, 12.5, 14.5, 5, 5])

        #expect(image.downsampled(maxDimension: 4) == image)
    }

    @Test func averagesOnlyThePixelsThatExistInEdgeBoxes() {
        // 5×3 mono, values 0...14 row by row; factor 3 gives 2×1 with a full 3×3 box and a narrower 2×3 edge box.
        let image = ImageBuffer(width: 5, height: 3, channelCount: 1, pixels: (0..<15).map(Float.init))

        let small = image.downsampled(maxDimension: 2)

        #expect(small.width == 2 && small.height == 1)
        // Full box: (0+1+2+5+6+7+10+11+12) / 9 = 6. Edge box: (3+4+8+9+13+14) / 6 = 8.5, not divided by 9.
        #expect(small.pixels == [6, 8.5])
    }

    @Test func shrinksAPortraitImageAlongItsLongerSide() {
        // 3×5 mono, values 0...14 row by row; factor 3 gives 1×2 with a full box and a shorter bottom edge box.
        let image = ImageBuffer(width: 3, height: 5, channelCount: 1, pixels: (0..<15).map(Float.init))

        let small = image.downsampled(maxDimension: 2)

        #expect(small.width == 1 && small.height == 2)
        // Full box: values 0...8 average 4. Edge box: values 9...14 average 11.5.
        #expect(small.pixels == [4, 11.5])
    }

    @Test func keepsMetadataOfNonBayerImages() {
        let metadata = ImageMetadata(exposureTime: 120)
        let image = ImageBuffer(width: 6, height: 4, channelCount: 3, repeating: 0.5, metadata: metadata)

        let small = image.downsampled(maxDimension: 3)

        #expect(small.width == 3 && small.height == 2)
        #expect(small.metadata == metadata)
    }

    @Test func picksBayerSourcePixelsOfTheSameRowAndColumnParity() {
        // 10×6 is not a multiple of 2 × factor (6), so the last cells sit at the image edge.
        // Each pixel's value is its source index, so the source row and column can be read back.
        let width = 10
        let image = ImageBuffer(
            width: width, height: 6, channelCount: 1, pixels: (0..<60).map(Float.init),
            metadata: ImageMetadata(bayerPattern: .rggb)
        )

        let small = image.downsampled(maxDimension: 4)

        #expect(small.width == 4 && small.height == 2)
        for y in 0..<small.height {
            for x in 0..<small.width {
                let source = Int(small.pixels[y * small.width + x])
                #expect(source % width % 2 == x % 2, "column parity of output (\(x), \(y))")
                #expect(source / width % 2 == y % 2, "row parity of output (\(x), \(y))")
            }
        }
    }

    @Test func averagesAColorImageThatStillCarriesABayerPattern() {
        // Only a single-channel image is a mosaic; a leftover pattern on an RGB image must not switch to pixel picking.
        let image = ImageBuffer(
            width: 4, height: 2, channelCount: 3, pixels: (0..<24).map(Float.init),
            metadata: ImageMetadata(bayerPattern: .rggb)
        )

        let small = image.downsampled(maxDimension: 2)

        #expect(small.width == 2 && small.height == 1 && small.channelCount == 3)
        #expect(small.pixels == [2.5, 4.5, 10.5, 12.5, 18.5, 20.5])
    }

    @Test func keepsTheBayerMosaicWhenShrinkingARawFrame() {
        // 8×4 RGGB mosaic: red 1, green 0.5, blue 0. A box average would mix the colors into grey.
        let pixels = (0..<32).map { index -> Float in
            switch (index % 8 % 2, index / 8 % 2) {
            case (0, 0): 1
            case (1, 1): 0
            default: 0.5
            }
        }
        let image = ImageBuffer(width: 8, height: 4, channelCount: 1, pixels: pixels, metadata: ImageMetadata(bayerPattern: .rggb))

        let small = image.downsampled(maxDimension: 4)

        #expect(small.width == 4 && small.height == 2)
        #expect(small.pixels == [1, 0.5, 1, 0.5, 0.5, 0, 0.5, 0])
        #expect(small.metadata.bayerPattern == .rggb)
    }
}

struct ImageMetadataTests {
    @Test(arguments: [
        ("LIGHT", FrameType.light), ("Light Frame", .light), ("Light", .light), ("Dark Frame", .dark),
        ("Flat Field", .flat), ("Bias Frame", .bias), ("Offset", .bias), ("DarkFlat", .darkFlat), ("Flat Dark", .darkFlat),
    ])
    func normalizesFrameTypeSpellings(value: String, expected: FrameType) {
        #expect(FrameType(fitsValue: value) == expected)
    }

    @Test(arguments: ["Snapshot", "", "Preview", "Calibration", "Tricolor"])
    func rejectsUnknownFrameTypeSpellings(value: String) {
        #expect(FrameType(fitsValue: value) == nil)
    }

    @Test(arguments: [
        ("RGGB", BayerPattern.rggb), (" rggb ", .rggb), ("GrBg", .grbg), ("bggr   ", .bggr), ("  GBRG", .gbrg),
    ])
    func acceptsBayerPatternSpellings(value: String, expected: BayerPattern) {
        #expect(BayerPattern(fitsValue: value) == expected)
    }

    @Test(arguments: ["", "   ", "X-Trans", "RGB", "RGGBB", "RG GB"])
    func rejectsUnknownBayerPatternSpellings(value: String) {
        #expect(BayerPattern(fitsValue: value) == nil)
    }

    @Test func shiftsBayerPatternByOddOffsets() {
        #expect(BayerPattern.rggb.shifted(x: 1, y: 0) == .grbg)
        #expect(BayerPattern.rggb.shifted(x: 0, y: 1) == .gbrg)
        #expect(BayerPattern.rggb.shifted(x: 1, y: 1) == .bggr)
        #expect(BayerPattern.rggb.shifted(x: 2, y: 4) == .rggb)
    }
}
