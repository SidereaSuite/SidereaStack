import Testing
@testable import SidereaViewerKit

struct ImageMetadataFieldsTests {
    @Test func listsOnlyTheFieldsThatHaveAValue() {
        let metadata = ImageMetadata(exposureTime: 180, gain: 120)
        #expect(metadata.presentFields == [.exposureTime(180), .gain(120)])
    }

    @Test func givesNothingForEmptyMetadata() {
        #expect(ImageMetadata().presentFields.isEmpty)
    }

    @Test func keepsTheDisplayOrderWhateverIsSet() {
        let metadata = ImageMetadata(
            bayerPattern: .rggb, exposureTime: 30, frameType: .light, gain: 100, sensorTemperature: -10.5,
            filter: "Ha", dateObs: "2026-10-24T21:13:05"
        )
        #expect(metadata.presentFields == [
            .bayerPattern(.rggb), .exposureTime(30), .gain(100), .sensorTemperature(-10.5),
            .filter("Ha"), .dateObs("2026-10-24T21:13:05"), .frameType(.light),
        ])
    }

    @Test func treatsBlankTextAsMissingAndTrimsTheRest() {
        let metadata = ImageMetadata(filter: "  ", dateObs: "")
        #expect(metadata.presentFields.isEmpty)
        #expect(ImageMetadata(filter: " L ").presentFields == [.filter("L")])
    }

    @Test func ignoresRawHeaderCards() {
        #expect(ImageMetadata(headerCards: ["OBJECT": "'M31'"]).presentFields.isEmpty)
    }
}
