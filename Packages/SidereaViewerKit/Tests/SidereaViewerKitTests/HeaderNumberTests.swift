import Foundation
import Testing
@testable import SidereaViewerKit

/// Numbers in a header can be anything that parses. What the metadata holds has to be usable: a finite gain and temperature,
/// an exposure that is not negative. The rest stays a raw card, so writing the file again loses nothing.
struct HeaderNumberTests {
    private func read(cards: [String: String]) throws -> ImageMetadata {
        let directory = FileManager.default.temporaryDirectory.appending(path: "SidereaTests-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: directory) }
        let url = directory.appending(path: "frame.fits")
        // Raw cards travel as they are, whatever the typed field holds (none, here).
        try FITSWriter().write(
            ImageBuffer(width: 2, height: 2, channelCount: 1, repeating: 0.5, metadata: ImageMetadata(headerCards: cards)), to: url
        )
        return try FITSReader().read(from: url).metadata
    }

    @Test func aFortranExponentIsANumber() throws {
        let metadata = try read(cards: ["EXPTIME": "1.8D2", "GAIN": "1.2d2", "CCD-TEMP": "-1.0D1"])
        #expect(metadata.exposureTime == 180)
        #expect(metadata.gain == 120)
        #expect(metadata.sensorTemperature == -10)
    }

    @Test func infinityAndNaNAreNoValues() throws {
        let metadata = try read(cards: ["EXPTIME": "INF", "GAIN": "1E999", "CCD-TEMP": "NAN"])
        #expect(metadata.exposureTime == nil)
        #expect(metadata.gain == nil)
        #expect(metadata.sensorTemperature == nil)
        // They are kept as raw cards instead of being lost.
        #expect(metadata.headerCards["GAIN"] == "1E999")
    }

    @Test func aNegativeExposureIsNoExposure() throws {
        let metadata = try read(cards: ["EXPTIME": "-180"])
        #expect(metadata.exposureTime == nil)
        #expect(metadata.headerCards["EXPTIME"] == "-180")
        // The other spelling takes over where it is usable.
        #expect(try read(cards: ["EXPTIME": "-180", "EXPOSURE": "60"]).exposureTime == 60)
        // A negative temperature is a temperature.
        #expect(try read(cards: ["CCD-TEMP": "-10.5"]).sensorTemperature == -10.5)
    }
}
