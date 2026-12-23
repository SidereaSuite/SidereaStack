import Foundation
import Testing
@testable import SidereaViewerKit

private func expectClose(_ actual: Double?, _ expected: Double, _ text: String) {
    guard let actual else {
        Issue.record("\(text) did not parse")
        return
    }
    #expect(abs(actual - expected) < 1e-12, Comment(rawValue: text))
}

struct SkyCoordinateTests {
    @Test func normalizesRightAscensionAndClampsDeclination() {
        #expect(SkyCoordinate(ra: -10, dec: 0).ra == 350)
        #expect(SkyCoordinate(ra: 370, dec: 0).ra == 10)
        #expect(SkyCoordinate(ra: 360, dec: 0).ra == 0)
        #expect(SkyCoordinate(ra: 0, dec: 95).dec == 90)
        #expect(SkyCoordinate(ra: 0, dec: -95).dec == -90)
    }

    @Test func angularSeparationAlongTheEquatorAndAcrossTheWrap() {
        #expect(abs(SkyCoordinate(ra: 10, dec: 0).angularSeparation(to: SkyCoordinate(ra: 25, dec: 0)) - 15) < 1e-12)
        #expect(abs(SkyCoordinate(ra: 359, dec: 0).angularSeparation(to: SkyCoordinate(ra: 1, dec: 0)) - 2) < 1e-12)
        #expect(abs(SkyCoordinate(ra: 0, dec: 90).angularSeparation(to: SkyCoordinate(ra: 77, dec: -90)) - 180) < 1e-12)
        // One degree of right ascension at declination 60 is half a degree on the sky.
        let tiny = SkyCoordinate(ra: 10, dec: 60).angularSeparation(to: SkyCoordinate(ra: 10.001, dec: 60))
        #expect(abs(tiny - 0.0005) < 1e-7)
    }

    @Test func formatsHoursMinutesSecondsInAsciiWithADot() {
        let orion = SkyCoordinate(ra: (5 + 35.0 / 60 + 17.3 / 3600) * 15, dec: -(5 + 23.0 / 60 + 28.0 / 3600))
        #expect(orion.rightAscensionText() == "05h35m17.3s")
        #expect(orion.rightAscensionText(fractionDigits: 0) == "05h35m17s")
        #expect(orion.declinationText() == "-05d23m28s")
        #expect(orion.declinationText(fractionDigits: 1) == "-05d23m28.0s")
        #expect(SkyCoordinate(ra: 0, dec: 41.269).declinationText() == "+41d16m08s")
    }

    @Test func roundingCarriesIntoMinutesAndHoursAndWrapsAtTwentyFour() {
        // 59.96 s at one digit is 60.0 s, which must read 01m00.0s and not 00m60.0s.
        let carry = SkyCoordinate(ra: (59.96 / 3600) * 15, dec: 0)
        #expect(carry.rightAscensionText() == "00h01m00.0s")
        #expect(SkyCoordinate(ra: 359.9999999, dec: 0).rightAscensionText() == "00h00m00.0s")
        // A tiny negative declination rounds to zero and carries no minus sign.
        #expect(SkyCoordinate(ra: 0, dec: -0.0000001).declinationText() == "+00d00m00s")
    }

    @Test func parsesSexagesimalRightAscensionAsHours() {
        let expected: Double = (5 + 35.0 / 60 + 17.3 / 3600) * 15
        for text in ["05 35 17.3", "05:35:17.3", "05h35m17.3s", "  5 35 17.3 "] {
            expectClose(SkyCoordinate.parseRightAscension(text), expected, text)
        }
        expectClose(SkyCoordinate.parseRightAscension("05 35"), (5 + 35.0 / 60) * 15, "05 35")
    }

    @Test func parsesASinglePlainNumberAsDegrees() {
        #expect(SkyCoordinate.parseRightAscension("83.82") == 83.82)
        #expect(SkyCoordinate.parseRightAscension("360") == 0)
        #expect(SkyCoordinate.parseDeclination("-5.39") == -5.39)
        #expect(SkyCoordinate.parseDeclination("41.269") == 41.269)
    }

    @Test func aSignInFrontOfDeclinationBelongsToTheWholeValue() {
        // The degrees are "-00": reading them as the number -0 would lose the sign.
        expectClose(SkyCoordinate.parseDeclination("-00 30 00"), -0.5, "-00 30 00")
        expectClose(SkyCoordinate.parseDeclination("-00d30m00s"), -0.5, "-00d30m00s")
        let orion: Double = -(5 + 23.0 / 60 + 28.0 / 3600)
        expectClose(SkyCoordinate.parseDeclination("-05 23 28"), orion, "-05 23 28")
        let andromeda: Double = 41 + 16.0 / 60 + 9.0 / 3600
        expectClose(SkyCoordinate.parseDeclination("+41:16:09"), andromeda, "+41:16:09")
    }

    @Test func rejectsTextThatIsNoCoordinate() {
        for text in ["", "abc", "nan", "inf", "05 35 17 12", "05 -35 17", "5 60 0", "5 30 60", "24 00 00", "-5 30", "1,5", "5.5.5"] {
            #expect(SkyCoordinate.parseRightAscension(text) == nil, "RA \(text)")
        }
        for text in ["", "abc", "91", "-91", "90 30 00", "-05 60 00", "05 30 60", "1 2 3 4", "--5"] {
            #expect(SkyCoordinate.parseDeclination(text) == nil, "Dec \(text)")
        }
        #expect(SkyCoordinate.parseRightAscension("361") == nil)
        #expect(SkyCoordinate(rightAscensionText: "05 35 17", declinationText: "bad") == nil)
    }

    @Test func buildsAPositionFromBothTexts() throws {
        let position = try #require(SkyCoordinate(rightAscensionText: "05 35 17.3", declinationText: "-05 23 28"))
        #expect(abs(position.ra - 83.82208333333333) < 1e-9)
        #expect(abs(position.dec - -5.391111111111111) < 1e-9)
    }
}
