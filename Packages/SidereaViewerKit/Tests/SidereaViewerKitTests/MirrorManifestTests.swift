import Foundation
import Testing
@testable import SidereaViewerKit

struct MirrorManifestTests {
    @Test func roundTripsEveryField() throws {
        let date = Date(timeIntervalSince1970: 1_776_000_000)
        let manifest = MirrorManifest(
            name: "NGC 281", objectName: "Pacman Nebula", date: date, totalExposure: 7200, frameCount: 24,
            results: [MirrorManifest.Result(fileName: "a.fits", previewFileName: "a.jpg", reportFileName: "a.report.html", filter: "Ha", createdAt: date, size: 1234, frameCount: 24, totalExposure: 7200, sessions: [.init(title: "Oct 20", frameCount: 24, exposure: 7200)])],
            hiddenFileNames: ["b.fits"]
        )
        let decoded = try MirrorManifest(decoding: manifest.encoded())
        #expect(decoded == manifest)
    }

    @Test func theFieldRoundTripsAndComesFirstInTheEntries() throws {
        let date = Date(timeIntervalSince1970: 1_776_000_000)
        let manifest = MirrorManifest(
            name: "NGC 281", results: [MirrorManifest.Result(fileName: "a.fits", previewFileName: "a.jpg", createdAt: date)],
            field: MirrorManifest.Field(createdAt: date, size: 321, source: "abc12345")
        )
        let decoded = try MirrorManifest(decoding: manifest.encoded())
        #expect(decoded == manifest)
        #expect(decoded.field?.source == "abc12345")
        #expect(decoded.entries.map(\.fileName) == [MirrorManifest.fieldFileName, "a.fits"])
        #expect(decoded.entries.first?.previewFileName == MirrorManifest.fieldFileName)
        #expect(decoded.entries.first?.hasFullFile == false)
    }

    @Test func aManifestWithoutAFieldReadsAsBeforeAndWritesNoFieldKey() throws {
        let decoded = try MirrorManifest(decoding: Data(#"{"version": 1, "name": "M31", "results": [{"fileName": "a.fits"}]}"#.utf8))
        #expect(decoded.field == nil)
        #expect(decoded.entries.map(\.fileName) == ["a.fits"])
        let json = try #require(String(data: decoded.encoded(), encoding: .utf8))
        #expect(!json.contains("\"field\""))
    }

    @Test func aFieldThatAnOlderViewerDoesNotKnowIsIgnoredByItsDecoder() throws {
        // What a viewer of the first version sees: only the keys it knows. The version stays 1 for this addition.
        struct OldViewer: Decodable { var version: Int; var name: String; var results: [MirrorManifest.Result] }
        let data = try MirrorManifest(name: "M31", field: MirrorManifest.Field(source: "x")).encoded()
        let decoder = JSONDecoder()
        decoder.dateDecodingStrategy = .iso8601
        let old = try decoder.decode(OldViewer.self, from: data)
        #expect(old.version == 1 && old.name == "M31" && old.results.isEmpty)
        #expect(MirrorManifest.currentVersion == 1)
    }

    @Test func aFileWithOnlyANameStillOpens() throws {
        let decoded = try MirrorManifest(decoding: Data(#"{"name": "M31"}"#.utf8))
        #expect(decoded.name == "M31")
        #expect(decoded.results.isEmpty)
        #expect(decoded.objectName == nil)
    }

    @Test func aResultOfAnOlderVersionHasNoStatistics() throws {
        let decoded = try MirrorManifest(decoding: Data(#"{"name": "M31", "results": [{"fileName": "a.fits"}]}"#.utf8))
        #expect(decoded.results.first?.frameCount == nil)
        #expect(decoded.results.first?.sessions == nil)
    }

    @Test func aManifestWithoutHiddenFileNamesReadsAsEmpty() throws {
        let decoded = try MirrorManifest(decoding: Data(#"{"version": 1, "name": "M31", "results": [{"fileName": "a.fits"}]}"#.utf8))
        #expect(decoded.hiddenFileNames == [])
        #expect(decoded.results.map(\.fileName) == ["a.fits"])
    }

    @Test func aNewerVersionIsRefused() {
        let data = Data(#"{"version": 99, "name": "M31"}"#.utf8)
        #expect(throws: MirrorManifestError.unsupportedVersion(99)) { try MirrorManifest(decoding: data) }
    }

    @Test func aFileWithoutAnameIsRefused() {
        #expect(throws: (any Error).self) { try MirrorManifest(decoding: Data(#"{"version": 1}"#.utf8)) }
    }
}

struct MirrorEditorTests {
    /// Writes the files every result names and a `project.json` with `results` (and the statistics of the newest stack, like `ProjectMirror.sync`).
    private func write(_ results: [MirrorManifest.Result], hidden: [String] = []) throws -> (folder: URL, manifest: MirrorManifest) {
        let folder = FileManager.default.temporaryDirectory.appending(path: "editor-\(UUID().uuidString)", directoryHint: .isDirectory)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        for result in results {
            for file in [result.fileName, result.previewFileName, result.reportFileName].compactMap({ $0 }) {
                try Data([1]).write(to: folder.appending(path: file))
            }
        }
        let newest = results.first { $0.frameCount != nil }
        let manifest = MirrorManifest(
            name: "M31", date: results.first?.createdAt, totalExposure: newest?.totalExposure, frameCount: newest?.frameCount,
            results: results, hiddenFileNames: hidden
        )
        try manifest.encoded().write(to: folder.appending(path: MirrorManifest.fileName))
        return (folder, manifest)
    }

    private func project(_ names: [String]) throws -> (folder: URL, manifest: MirrorManifest) {
        try write(names.enumerated().map { index, name in
            MirrorManifest.Result(
                fileName: name + ".fits", previewFileName: name + ".jpg", reportFileName: name + ".report.html",
                createdAt: Date(timeIntervalSince1970: 1_776_000_000 - Double(index) * 100)
            )
        })
    }

    /// A stack with the statistics `ProjectMirror.sync` writes for it.
    private func stack(_ name: String, age: Double, frames: Int, exposure: Double) -> MirrorManifest.Result {
        MirrorManifest.Result(
            fileName: name + ".fits", previewFileName: name + ".jpg", reportFileName: name + ".report.html",
            createdAt: Date(timeIntervalSince1970: 1_776_000_000 - age), frameCount: frames, totalExposure: exposure
        )
    }

    private func current(age: Double) -> MirrorManifest.Result {
        MirrorManifest.Result(
            fileName: "current.jpg", previewFileName: "current.jpg", title: "M31", createdAt: Date(timeIntervalSince1970: 1_776_000_000 - age)
        )
    }

    @Test func deletingAResultRemovesItsFilesAndItsEntryAndRemembersTheName() throws {
        let (folder, manifest) = try project(["new", "old"])
        defer { try? FileManager.default.removeItem(at: folder) }

        let updated = try MirrorEditor.delete(manifest.results[0], inProjectFolder: folder)

        for name in ["new.fits", "new.jpg", "new.report.html"] {
            #expect(!FileManager.default.fileExists(atPath: folder.appending(path: name).path))
        }
        #expect(FileManager.default.fileExists(atPath: folder.appending(path: "old.fits").path))
        #expect(updated.results.map(\.fileName) == ["old.fits"])
        #expect(updated.date == manifest.results[1].createdAt)
        #expect(updated.hiddenFileNames == ["new.fits"])
        let stored = try MirrorManifest(decoding: Data(contentsOf: folder.appending(path: MirrorManifest.fileName)))
        #expect(stored == updated)
    }

    @Test func aFileThatIsAlreadyGoneDoesNotStopTheDeletion() throws {
        let (folder, manifest) = try project(["only"])
        defer { try? FileManager.default.removeItem(at: folder) }
        try FileManager.default.removeItem(at: folder.appending(path: "only.report.html"))

        let updated = try MirrorEditor.delete(manifest.results[0], inProjectFolder: folder)

        #expect(updated.results.isEmpty)
        #expect(updated.date == nil)
    }

    @Test func theStatisticsFollowTheNewestRemainingStack() throws {
        let (folder, manifest) = try write([
            stack("new", age: 0, frames: 20, exposure: 6000), stack("old", age: 100, frames: 10, exposure: 3000)
        ])
        defer { try? FileManager.default.removeItem(at: folder) }
        #expect(manifest.frameCount == 20 && manifest.totalExposure == 6000)

        let updated = try MirrorEditor.delete(manifest.results[0], inProjectFolder: folder)

        #expect(updated.frameCount == 10)
        #expect(updated.totalExposure == 3000)
        let stored = try MirrorManifest(decoding: Data(contentsOf: folder.appending(path: MirrorManifest.fileName)))
        #expect(stored.frameCount == 10 && stored.totalExposure == 3000)
    }

    @Test func noStatisticsRemainWhenNoResultIsLeft() throws {
        let (folder, manifest) = try write([stack("only", age: 0, frames: 20, exposure: 6000)])
        defer { try? FileManager.default.removeItem(at: folder) }

        let updated = try MirrorEditor.delete(manifest.results[0], inProjectFolder: folder)

        #expect(updated.results.isEmpty)
        #expect(updated.frameCount == nil)
        #expect(updated.totalExposure == nil)
    }

    @Test func theStatisticsComeFromTheNewestStackNotFromANewerCurrentState() throws {
        // `ProjectMirror.sync` takes them from the newest stack, so the current state (no statistics) on top of the list changes nothing.
        let (folder, manifest) = try write([
            current(age: 0), stack("new", age: 100, frames: 20, exposure: 6000), stack("old", age: 200, frames: 10, exposure: 3000)
        ])
        defer { try? FileManager.default.removeItem(at: folder) }

        let afterStack = try MirrorEditor.delete(manifest.results[1], inProjectFolder: folder)
        #expect(afterStack.frameCount == 10 && afterStack.totalExposure == 3000)
        #expect(afterStack.date == manifest.results[0].createdAt)

        let afterCurrent = try MirrorEditor.delete(manifest.results[0], inProjectFolder: folder)
        #expect(afterCurrent.frameCount == 10 && afterCurrent.totalExposure == 3000)
        #expect(afterCurrent.date == manifest.results[2].createdAt)
    }

    @Test func aPreviewThatIsTheFileItselfIsRemovedOnceAndTheNameIsHiddenOnce() throws {
        let (folder, manifest) = try write([current(age: 0), stack("kept", age: 100, frames: 5, exposure: 1500)])
        defer { try? FileManager.default.removeItem(at: folder) }
        var removed: [String] = []

        // Records without deleting, so a name that is listed twice would show up twice.
        let updated = try MirrorEditor.delete(manifest.results[0], inProjectFolder: folder) { removed.append($0.lastPathComponent) }

        #expect(removed == ["current.jpg"])
        #expect(updated.hiddenFileNames == ["current.jpg"])
        #expect(updated.results.map(\.fileName) == ["kept.fits"])
    }

    @Test func aResultWithoutPreviewAndReportOnlyRemovesItsOwnFile() throws {
        let bare = MirrorManifest.Result(fileName: "bare.fits", createdAt: Date(timeIntervalSince1970: 1_776_000_000))
        let (folder, manifest) = try write([bare, stack("kept", age: 100, frames: 5, exposure: 1500)])
        defer { try? FileManager.default.removeItem(at: folder) }
        var removed: [String] = []

        let updated = try MirrorEditor.delete(bare, inProjectFolder: folder) { url in
            removed.append(url.lastPathComponent)
            try FileManager.default.removeItem(at: url)
        }

        #expect(removed == ["bare.fits"])
        for name in ["kept.fits", "kept.jpg", "kept.report.html", MirrorManifest.fileName] {
            #expect(FileManager.default.fileExists(atPath: folder.appending(path: name).path))
        }
        #expect(updated.results == [manifest.results[1]])
        #expect(updated.hiddenFileNames == ["bare.fits"])
    }

    @Test func deletingTheSameNameTwiceKeepsOneHiddenEntry() throws {
        let (folder, manifest) = try write([stack("new", age: 0, frames: 20, exposure: 6000), stack("old", age: 100, frames: 10, exposure: 3000)])
        defer { try? FileManager.default.removeItem(at: folder) }

        try MirrorEditor.delete(manifest.results[0], inProjectFolder: folder)
        let again = try MirrorEditor.delete(manifest.results[0], inProjectFolder: folder)

        #expect(again.hiddenFileNames == ["new.fits"])
        #expect(again.results.map(\.fileName) == ["old.fits"])
        #expect(again.frameCount == 10)
    }

    @Test func aResultThatIsNotInTheManifestOnlyGetsItsNameHidden() throws {
        let (folder, manifest) = try write([stack("kept", age: 0, frames: 5, exposure: 1500)], hidden: ["earlier.fits"])
        defer { try? FileManager.default.removeItem(at: folder) }
        let stranger = MirrorManifest.Result(fileName: "gone.fits", previewFileName: "gone.jpg")

        let updated = try MirrorEditor.delete(stranger, inProjectFolder: folder)

        #expect(updated.results == manifest.results)
        #expect(updated.hiddenFileNames == ["earlier.fits", "gone.fits"])
        #expect(updated.frameCount == 5 && updated.totalExposure == 1500)
        #expect(FileManager.default.fileExists(atPath: folder.appending(path: "kept.fits").path))
    }
}
