import Foundation

// SIDEREA-149: what the viewer app changes in a mirrored project folder. Plain Foundation, so the rule is tested without a phone; the app
// passes a `remove` that goes through iCloud's file coordination.

public enum MirrorEditor {
    /// Deletes a result's files (the FITS file, its preview and its report) from the project folder and takes it out of `project.json`.
    /// Its name goes into `hiddenFileNames`, so the Mac does not copy the result into the folder again at its next sync. Returns the new manifest.
    @discardableResult
    public static func delete(
        _ result: MirrorManifest.Result, inProjectFolder folder: URL, remove: (URL) throws -> Void = { try FileManager.default.removeItem(at: $0) }
    ) throws -> MirrorManifest {
        let manifestURL = folder.appending(path: MirrorManifest.fileName)
        var manifest = try MirrorManifest(decoding: Data(contentsOf: manifestURL))
        for name in Set([result.fileName, result.previewFileName, result.reportFileName].compactMap { $0 }) {
            let url = folder.appending(path: name, directoryHint: .notDirectory)
            if FileManager.default.fileExists(atPath: url.path) { try remove(url) }
        }
        manifest.results.removeAll { $0.fileName == result.fileName }
        manifest.date = manifest.results.first?.createdAt
        // The statistics belong to the newest stack, as `ProjectMirror.sync` writes them: an export or the current state carries none.
        let newestStack = manifest.results.first { $0.frameCount != nil }
        manifest.frameCount = newestStack?.frameCount
        manifest.totalExposure = newestStack?.totalExposure
        if !manifest.hiddenFileNames.contains(result.fileName) { manifest.hiddenFileNames.append(result.fileName) }
        try manifest.encoded().write(to: manifestURL, options: .atomic)
        return manifest
    }
}
