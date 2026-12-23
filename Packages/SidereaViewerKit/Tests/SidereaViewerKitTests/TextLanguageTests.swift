import Foundation
import Testing
@testable import SidereaViewerKit

struct TextLanguageTests {
    /// A bundle folder with a string table per language; `languages` maps a language code to its table. Nothing is written for a
    /// language that is left out, so a bundle without "en" has no English localization.
    private static func makeBundle(_ languages: [String: String], in root: URL) throws -> Bundle {
        let bundleURL = root.appending(path: "Fixture.bundle", directoryHint: .isDirectory)
        for (code, table) in languages {
            let folder = bundleURL.appending(path: "\(code).lproj", directoryHint: .isDirectory)
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            try table.write(to: folder.appending(path: "Localizable.strings"), atomically: true, encoding: .utf8)
        }
        return try #require(Bundle(path: bundleURL.path))
    }

    private static func makeRoot() throws -> URL {
        let root = FileManager.default.temporaryDirectory.appending(path: "TextLanguageTests-\(UUID().uuidString)", directoryHint: .isDirectory)
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        return root
    }

    private static let english = #""files.menu.session" = "Session";"#
    private static let german = #""files.menu.session" = "Sitzung";"#

    @Test func englishResolvesToTheEnglishLocalizationWhateverTheOtherLanguagesSay() throws {
        let root = try Self.makeRoot()
        defer { try? FileManager.default.removeItem(at: root) }
        let bundle = try Self.makeBundle(["en": Self.english, "de": Self.german], in: root)

        let english = bundle.resolving(.english)
        let text = NSLocalizedString("files.menu.session", bundle: english, comment: "")

        // Not the system's pick, which on a German machine is the German table: the English folder itself.
        #expect(english.bundleURL.lastPathComponent == "en.lproj")
        #expect(text == "Session")
        // The German table is there, and it is what a German system would show: the lookup has to pick the other one on purpose.
        let germanBundle = try #require(Bundle(path: bundle.bundlePath + "/de.lproj"))
        #expect(NSLocalizedString("files.menu.session", bundle: germanBundle, comment: "") == "Sitzung")
    }

    @Test func localizedLeavesTheBundleToTheSystem() throws {
        let root = try Self.makeRoot()
        defer { try? FileManager.default.removeItem(at: root) }
        let bundle = try Self.makeBundle(["en": Self.english, "de": Self.german], in: root)

        #expect(bundle.resolving(.localized).bundlePath == bundle.bundlePath)
    }

    @Test func aForcedLocalizationReplacesTheSystemsChoiceForLocalizedButNotForEnglish() throws {
        let root = try Self.makeRoot()
        defer { try? FileManager.default.removeItem(at: root) }
        let bundle = try Self.makeBundle(["en": Self.english, "de": Self.german], in: root)

        TextLanguage.$forcedLocalization.withValue("de") {
            let localized = bundle.resolving(.localized)
            #expect(localized.bundleURL.lastPathComponent == "de.lproj")
            #expect(NSLocalizedString("files.menu.session", bundle: localized, comment: "") == "Sitzung")
            #expect(bundle.resolving(.english).bundleURL.lastPathComponent == "en.lproj")
            #expect(NSLocalizedString("files.menu.session", bundle: bundle.resolving(.english), comment: "") == "Session")
        }
        // Outside the forced scope the system decides again, and a language the bundle lacks falls back to the bundle itself.
        #expect(bundle.resolving(.localized).bundlePath == bundle.bundlePath)
        TextLanguage.$forcedLocalization.withValue("fr") {
            #expect(bundle.resolving(.localized).bundlePath == bundle.bundlePath)
        }
    }

    @Test func aBundleWithoutAnEnglishLocalizationGivesTheKey() throws {
        let root = try Self.makeRoot()
        defer { try? FileManager.default.removeItem(at: root) }
        let bundle = try Self.makeBundle(["de": Self.german], in: root)

        // The bundle itself, and by the catalogs' convention the key is the English text.
        #expect(bundle.resolving(.english).bundlePath == bundle.bundlePath)
        #expect(NSLocalizedString("Master frames saved", bundle: bundle.resolving(.english), comment: "") == "Master frames saved")
    }
}
