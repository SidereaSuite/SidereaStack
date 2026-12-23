import Foundation
import SidereaViewerKit

/// The viewer's way into the iCloud container the Mac mirrors into (`iCloud Drive/Siderea/`): where it is, which files are on
/// the device, and how to get the others.
enum ICloudAccess {
    static let containerIdentifier = "iCloud.de.kuhlmay.siderea"

    /// The container's `Documents` folder (the part iCloud Drive shows), or nil when iCloud Drive is off or the app is not signed
    /// with the container. Resolving the container can block, so this is not for the main actor.
    nonisolated static func root() -> URL? {
        FileManager.default.url(forUbiquityContainerIdentifier: containerIdentifier)?.appending(path: "Documents", directoryHint: .isDirectory)
    }

    /// Whether the content of the file is on this device. A file iCloud has not downloaded is either missing under its real name
    /// (only the `.icloud` placeholder is there) or listed as a stub whose downloading status is not "current".
    nonisolated static func isLocal(_ url: URL) -> Bool {
        guard FileManager.default.fileExists(atPath: url.path) else { return false }
        guard let values = try? url.resourceValues(forKeys: [.isUbiquitousItemKey, .ubiquitousItemDownloadingStatusKey]),
              values.isUbiquitousItem == true else { return true }
        let status = values.ubiquitousItemDownloadingStatus
        return status == nil || status == .current || status == .downloaded
    }

    /// Deletes a result's files from the project folder and from `project.json`, through file coordination so iCloud sees one change
    /// (SIDEREA-149). Not for the main actor: the coordinator can wait for iCloud.
    nonisolated static func delete(_ result: MirrorManifest.Result, in project: MirrorProject) throws {
        var coordinationError: NSError?
        var failure: (any Error)?
        NSFileCoordinator().coordinate(writingItemAt: project.folder, options: [], error: &coordinationError) { folder in
            do {
                try MirrorEditor.delete(result, inProjectFolder: folder) { url in
                    try FileManager.default.removeItem(at: url)
                }
            } catch {
                failure = error
            }
        }
        if let error = coordinationError ?? failure { throw error }
    }

    /// Asks iCloud to download the file; the download runs in the background.
    nonisolated static func startDownload(of url: URL) {
        try? FileManager.default.startDownloadingUbiquitousItem(at: url)
    }

    /// Returns when the file is on the device, starting the download if needed. `progress` gets the percentage (0...100) while iCloud
    /// reports one; throws `CancellationError` when the task is cancelled, or the error iCloud gives for the download.
    @MainActor
    static func ensureLocal(_ url: URL, progress: ((Double?) -> Void)? = nil) async throws {
        guard !isLocal(url) else { return }
        try FileManager.default.startDownloadingUbiquitousItem(at: url)
        let query = progress == nil ? nil : DownloadProgressQuery(url: url)
        defer { query?.stop() }
        while !isLocal(url) {
            progress?(query?.percent)
            try await Task.sleep(for: .milliseconds(400))
        }
    }
}

/// Watches iCloud's own report of how far a download has come; `URLResourceValues` only knows "downloading" or not.
@MainActor
final class DownloadProgressQuery {
    private let query = NSMetadataQuery()
    private let folderName: String
    private var observers: [NSObjectProtocol] = []
    /// 0...100, nil until iCloud has reported one.
    private(set) var percent: Double?

    init(url: URL) {
        folderName = url.deletingLastPathComponent().lastPathComponent
        query.searchScopes = [NSMetadataQueryUbiquitousDocumentsScope]
        query.predicate = NSPredicate(format: "%K == %@", NSMetadataItemFSNameKey, url.lastPathComponent)
        for name in [Notification.Name.NSMetadataQueryDidFinishGathering, .NSMetadataQueryDidUpdate] {
            observers.append(NotificationCenter.default.addObserver(forName: name, object: query, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated { self?.read() }
            })
        }
        query.start()
    }

    func stop() {
        query.stop()
        for observer in observers { NotificationCenter.default.removeObserver(observer) }
        observers = []
    }

    private func read() {
        query.disableUpdates()
        defer { query.enableUpdates() }
        for case let item as NSMetadataItem in query.results {
            // The same file name can exist in several project folders.
            guard let itemURL = item.value(forAttribute: NSMetadataItemURLKey) as? URL,
                  itemURL.deletingLastPathComponent().lastPathComponent == folderName else { continue }
            percent = item.value(forAttribute: NSMetadataUbiquitousItemPercentDownloadedKey) as? Double
        }
    }
}
