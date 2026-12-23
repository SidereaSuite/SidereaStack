import Foundation

// SIDEREA-138: what the viewer app finds in the mirror root (`iCloud Drive/Siderea/`): one folder per project, each with a `project.json`.
// The folder listing and the manifests turn into a sorted project list here, in plain Foundation, so the logic is tested without a phone.
// What iCloud has downloaded is the one thing a plain listing does not say, so the caller passes it in (`isLocal`).

/// One mirrored project as the viewer sees it.
public struct MirrorProject: Identifiable, Sendable, Equatable {
    public var id: String { folder.lastPathComponent }
    public let folder: URL
    public let manifest: MirrorManifest
    /// The files of the folder whose content is on this device (not iCloud placeholders).
    public let localFiles: Set<String>

    public init(folder: URL, manifest: MirrorManifest, localFiles: Set<String>) {
        self.folder = folder
        self.manifest = manifest
        self.localFiles = localFiles
    }

    /// The object's name, else the project's.
    public var title: String {
        let object = manifest.objectName?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        return object.isEmpty ? manifest.name : object
    }

    /// The preview of the newest result that has one.
    public var thumbnailFileName: String? {
        manifest.results.lazy.compactMap(\.previewFileName).first
    }

    public func url(of fileName: String) -> URL {
        folder.appending(path: fileName, directoryHint: .notDirectory)
    }

    public func isLocal(_ fileName: String) -> Bool {
        localFiles.contains(fileName)
    }
}

/// The result of one scan of the mirror root.
public struct MirrorLibrary: Sendable, Equatable {
    public struct Failure: Sendable, Equatable {
        public let folderName: String
        public let message: String

        public init(folderName: String, message: String) {
            self.folderName = folderName
            self.message = message
        }
    }

    /// Newest first; projects without a date come last, sorted by title.
    public var projects: [MirrorProject]
    /// Folders whose `project.json` iCloud has not delivered yet; they appear on a later scan.
    public var pendingFolders: [String]
    /// Folders whose `project.json` could not be read (damaged, or written by a newer version).
    public var failures: [Failure]

    public init(projects: [MirrorProject] = [], pendingFolders: [String] = [], failures: [Failure] = []) {
        self.projects = projects
        self.pendingFolders = pendingFolders
        self.failures = failures
    }

    public var isEmpty: Bool { projects.isEmpty && pendingFolders.isEmpty && failures.isEmpty }
}

public enum MirrorScanner {
    /// The name iCloud gives the placeholder of a file that is not downloaded: a leading dot and the suffix `.icloud`.
    /// Returns the real name for a placeholder, nil for any other name.
    public static func placeholderTarget(_ name: String) -> String? {
        guard name.hasPrefix("."), name.hasSuffix(".icloud"), name.count > ".icloud".count + 1 else { return nil }
        return String(name.dropFirst().dropLast(".icloud".count))
    }

    /// The files of `folder` that are on this device. A listed name counts unless it is an iCloud placeholder or `isLocal` says
    /// the file is only a stub (newer systems list the real name for a file that is not downloaded).
    static func localFileNames(in folder: URL, isLocal: (URL) -> Bool) -> Set<String> {
        let names = (try? FileManager.default.contentsOfDirectory(atPath: folder.path)) ?? []
        return Set(names.filter { placeholderTarget($0) == nil && !$0.hasPrefix(".") && isLocal(folder.appending(path: $0)) })
    }

    /// Reads every project folder directly inside `root`. Folders without a `project.json` (and without a placeholder for one)
    /// are not projects and are skipped.
    public static func scan(root: URL, isLocal: (URL) -> Bool = { _ in true }) -> MirrorLibrary {
        let fileManager = FileManager.default
        let entries = (try? fileManager.contentsOfDirectory(at: root, includingPropertiesForKeys: [.isDirectoryKey])) ?? []
        var library = MirrorLibrary()
        for folder in entries where (try? folder.resourceValues(forKeys: [.isDirectoryKey]))?.isDirectory == true && !folder.lastPathComponent.hasPrefix(".") {
            let name = folder.lastPathComponent
            let local = localFileNames(in: folder, isLocal: isLocal)
            if local.contains(MirrorManifest.fileName) {
                do {
                    let manifest = try MirrorManifest(decoding: Data(contentsOf: folder.appending(path: MirrorManifest.fileName)))
                    library.projects.append(MirrorProject(folder: folder, manifest: manifest, localFiles: local))
                } catch {
                    library.failures.append(.init(folderName: name, message: error.localizedDescription))
                }
            } else {
                let listing = (try? fileManager.contentsOfDirectory(atPath: folder.path)) ?? []
                if listing.contains(where: { $0 == MirrorManifest.fileName || placeholderTarget($0) == MirrorManifest.fileName }) {
                    library.pendingFolders.append(name)
                }
            }
        }
        library.projects.sort(by: isOrderedBefore)
        library.pendingFolders.sort()
        library.failures.sort { $0.folderName < $1.folderName }
        return library
    }

    private static func isOrderedBefore(_ a: MirrorProject, _ b: MirrorProject) -> Bool {
        switch (a.manifest.date, b.manifest.date) {
        case let (x?, y?) where x != y: x > y
        case (_?, nil): true
        case (nil, _?): false
        default: a.title.localizedStandardCompare(b.title) == .orderedAscending
        }
    }
}
