import Testing
@testable import SidereaViewerKit

struct DisplayBytesTests {
    @Test func monoFillsAllColorBytesWithTheSRGBEncodedValue() {
        let image = ImageBuffer(width: 3, height: 1, channelCount: 1, pixels: [0, 0.5, 1])
        let bytes = image.displayRGBA8()
        #expect(bytes.count == 12)
        #expect(Array(bytes[0..<4]) == [0, 0, 0, 255])
        // sRGB(0.5 linear) = 0.7354 -> 188 (187.5 before rounding)
        #expect(abs(Int(bytes[4]) - 188) <= 1)
        #expect(bytes[4] == bytes[5] && bytes[5] == bytes[6])
        #expect(Array(bytes[8..<12]) == [255, 255, 255, 255])
    }

    @Test func rgbKeepsTheChannelsApart() {
        // Planar: all red, then all green, then all blue; one pixel.
        let image = ImageBuffer(width: 1, height: 1, channelCount: 3, pixels: [1, 0, 0.5])
        let bytes = image.displayRGBA8()
        #expect(bytes[0] == 255)
        #expect(bytes[1] == 0)
        #expect(abs(Int(bytes[2]) - 188) <= 1)
        #expect(bytes[3] == 255)
    }

    @Test func valuesOutsideTheRangeAndNaNAreClamped() {
        let image = ImageBuffer(width: 3, height: 1, channelCount: 1, pixels: [-2, 7, .nan])
        let bytes = image.displayRGBA8()
        #expect(bytes[0] == 0)
        #expect(bytes[4] == 255)
        #expect(bytes[8] == 0)
    }

    @Test func aStretchIsAppliedBeforeEncoding() {
        // Shadows at 0.2, highlights at 1, midtones 0.5 (a straight line): 0.2 -> 0, 0.6 -> 0.5 linear -> 188.
        let stretch = DisplayStretch(channels: [.init(shadows: 0.2, midtones: 0.5, highlights: 1)])
        let image = ImageBuffer(width: 2, height: 1, channelCount: 1, pixels: [0.2, 0.6])
        let bytes = image.displayRGBA8(stretch: stretch)
        #expect(bytes[0] == 0)
        #expect(abs(Int(bytes[4]) - 188) <= 1)
    }
}
