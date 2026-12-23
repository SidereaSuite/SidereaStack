import Foundation
import Testing
@testable import SidereaViewerKit

struct MirrorLibraryTests {
    /// A temporary mirror root; each test removes it.
    private func makeRoot() throws -> URL {
        let root = FileManager.default.temporaryDirectory.appending(path: "mirror-\(UUID().uuidString)", directoryHint: .isDirectory)
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        return root
    }

    @discardableResult
    private func addProject(_ manifest: MirrorManifest, folder: String, to root: URL, files: [String] = []) throws -> URL {
        let url = root.appending(path: folder, directoryHint: .isDirectory)
        try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        try manifest.encoded().write(to: url.appending(path: MirrorManifest.fileName))
        for file in files { try Data("x".utf8).write(to: url.appending(path: file)) }
        return url
    }

    @Test func placeholderNamesPointToTheirFile() {
        #expect(MirrorScanner.placeholderTarget(".a.fits.icloud") == "a.fits")
        #expect(MirrorScanner.placeholderTarget(".project.json.icloud") == "project.json")
        #expect(MirrorScanner.placeholderTarget("a.fits") == nil)
        #expect(MirrorScanner.placeholderTarget(".icloud") == nil)
        #expect(MirrorScanner.placeholderTarget(".DS_Store") == nil)
    }

    @Test func projectsComeNewestFirstAndUndatedLastByTitle() throws {
        let root = try makeRoot()
        defer { try? FileManager.default.removeItem(at: root) }
        let old = Date(timeIntervalSince1970: 1_700_000_000), new = Date(timeIntervalSince1970: 1_790_000_000)
        try addProject(MirrorManifest(name: "Old", date: old), folder: "Old", to: root)
        try addProject(MirrorManifest(name: "New", date: new), folder: "New", to: root)
        try addProject(MirrorManifest(name: "Zeta"), folder: "Zeta", to: root)
        try addProject(MirrorManifest(name: "Alpha"), folder: "Alpha", to: root)
        let library = MirrorScanner.scan(root: root)
        #expect(library.projects.map(\.id) == ["New", "Old", "Alpha", "Zeta"])
    }

    @Test func theTitleIsTheObjectNameElseTheProjectName() throws {
        let root = try makeRoot()
        defer { try? FileManager.default.removeItem(at: root) }
        try addProject(MirrorManifest(name: "Night 3", objectName: "Pacman Nebula"), folder: "a", to: root)
        try addProject(MirrorManifest(name: "Night 4", objectName: "  "), folder: "b", to: root)
        let library = MirrorScanner.scan(root: root)
        #expect(library.projects.first { $0.id == "a" }?.title == "Pacman Nebula")
        #expect(library.projects.first { $0.id == "b" }?.title == "Night 4")
    }

    @Test func theThumbnailIsTheNewestPreview() {
        let results = [
            MirrorManifest.Result(fileName: "c.fits"),
            MirrorManifest.Result(fileName: "b.fits", previewFileName: "b.jpg"),
            MirrorManifest.Result(fileName: "a.fits", previewFileName: "a.jpg"),
        ]
        let project = MirrorProject(folder: URL(filePath: "/x/p"), manifest: MirrorManifest(name: "p", results: results), localFiles: [])
        #expect(project.thumbnailFileName == "b.jpg")
        #expect(project.url(of: "b.jpg").path == "/x/p/b.jpg")
    }

    @Test func placeholdersAndStubsAreNotLocal() throws {
        let root = try makeRoot()
        defer { try? FileManager.default.removeItem(at: root) }
        let folder = try addProject(MirrorManifest(name: "P"), folder: "P", to: root, files: ["done.jpg", "stub.fits", ".gone.fits.icloud"])
        let library = MirrorScanner.scan(root: root) { $0.lastPathComponent != "stub.fits" }
        let project = try #require(library.projects.first)
        #expect(project.isLocal("done.jpg"))
        #expect(project.isLocal(MirrorManifest.fileName))
        #expect(!project.isLocal("stub.fits"))
        #expect(!project.isLocal("gone.fits"))
        #expect(!project.isLocal(".gone.fits.icloud"))
        #expect(project.folder.lastPathComponent == folder.lastPathComponent)
    }

    @Test func aFolderWithOnlyAManifestPlaceholderIsPending() throws {
        let root = try makeRoot()
        defer { try? FileManager.default.removeItem(at: root) }
        let folder = root.appending(path: "Later", directoryHint: .isDirectory)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        try Data().write(to: folder.appending(path: ".project.json.icloud"))
        // An unrelated folder is no project at all.
        try FileManager.default.createDirectory(at: root.appending(path: "Other"), withIntermediateDirectories: true)
        let library = MirrorScanner.scan(root: root)
        #expect(library.projects.isEmpty)
        #expect(library.pendingFolders == ["Later"])
        #expect(!library.isEmpty)
    }

    @Test func aManifestFromANewerVersionIsAFailureNotAProject() throws {
        let root = try makeRoot()
        defer { try? FileManager.default.removeItem(at: root) }
        let folder = root.appending(path: "Future", directoryHint: .isDirectory)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        try Data(#"{"version": 99, "name": "Future"}"#.utf8).write(to: folder.appending(path: MirrorManifest.fileName))
        try addProject(MirrorManifest(name: "Fine"), folder: "Fine", to: root)
        let library = MirrorScanner.scan(root: root)
        #expect(library.projects.map(\.id) == ["Fine"])
        #expect(library.failures.map(\.folderName) == ["Future"])
        #expect(!(library.failures.first?.message.isEmpty ?? true))
    }

    @Test func anEmptyRootIsEmptyAndAMissingRootToo() throws {
        let root = try makeRoot()
        defer { try? FileManager.default.removeItem(at: root) }
        #expect(MirrorScanner.scan(root: root).isEmpty)
        #expect(MirrorScanner.scan(root: root.appending(path: "nope")).isEmpty)
    }
}
