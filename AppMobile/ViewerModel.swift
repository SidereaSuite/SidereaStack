import CoreGraphics
import Foundation
import Observation
import SidereaViewerKit
import SwiftUI

/// Where a screen of the compact layout's navigation stack stands.
enum Route: Hashable {
    case project(String)
    case result(String)
}

/// Everything the viewer remembers, in one place above the layout switch: the selected project and result, the zoom and the visible
/// center, the stretch. Folding or unfolding the device swaps the compact stack for the split layout (or back) but not this model,
/// so the same image stays open at the same zoom and place and nothing is reloaded.
@Observable @MainActor
final class ViewerModel {
    enum Phase { case loading, unavailable, ready }

    enum FullState: Equatable {
        case notLoaded
        /// iCloud is delivering the FITS file; the percentage is nil until it reports one.
        case downloading(Double?)
        case opening
        case loaded
        case failed(String)
    }

    // MARK: Library

    private(set) var phase: Phase = .loading
    private(set) var library = MirrorLibrary()

    // MARK: Selection

    private(set) var selectedProjectID: String?
    private(set) var selectedResultID: String?

    // MARK: Image

    /// Zoom and visible center of the open image; nil until a picture is there to show.
    var viewport: ImageViewport?
    private(set) var previewImage: CGImage?
    private(set) var previewFailed = false
    private(set) var displayLayer: RenderedLayer?
    private(set) var tileLayer: RenderedLayer?
    private(set) var fullState: FullState = .notLoaded
    private(set) var analysis: ImageAnalysis?
    private(set) var imageInfo: FITSImageInfo?
    var stretchMode: StretchMode = .auto

    // MARK: Chrome

    var showsHistogram = false
    var showsInfo = false
    var showsReport = false
    var isFullScreen = false
    var columnVisibility: NavigationSplitViewVisibility = .all

    /// Set by the views; the viewport needs them to be created and to decide which region to read.
    @ObservationIgnored var displayScale: Double = 2
    @ObservationIgnored var containerSize = ViewportSize(width: 0, height: 0)

    @ObservationIgnored private var store: FITSImageStore?
    @ObservationIgnored private var previewTask: Task<Void, Never>?
    @ObservationIgnored private var fullTask: Task<Void, Never>?
    @ObservationIgnored private var tileTask: Task<Void, Never>?
    @ObservationIgnored private var refreshTask: Task<Void, Never>?

    // MARK: Derived

    var selectedProject: MirrorProject? {
        library.projects.first { $0.id == selectedProjectID }
    }

    var selectedResult: MirrorManifest.Result? {
        selectedProject?.manifest.entries.first { $0.id == selectedResultID }
    }

    /// The picture under the zoom: the display copy of the FITS file once it is open, else the preview JPEG.
    var baseImage: CGImage? { displayLayer?.image ?? previewImage }

    var isFullLoaded: Bool { fullState == .loaded }

    /// The compact layout's navigation path for the current selection.
    var route: [Route] {
        guard let project = selectedProjectID else { return [] }
        return selectedResultID.map { [.project(project), .result($0)] } ?? [.project(project)]
    }

    func setRoute(_ path: [Route]) {
        var project: String?, result: String?
        for step in path {
            switch step {
            case .project(let id): project = id
            case .result(let id): result = id
            }
        }
        if project != selectedProjectID { selectProject(project) }
        if result != selectedResultID { selectResult(result) }
    }

    // MARK: Library

    /// Scans the container. Folders whose `project.json` iCloud has not delivered yet are fetched and the scan repeats, so they
    /// appear without the user asking.
    func refresh() async {
        refreshTask?.cancel()
        let task = Task { [weak self] in
            var attempts = 0
            while !Task.isCancelled {
                let outcome = await Task.detached { Self.scan() }.value
                guard let self, !Task.isCancelled else { return }
                guard let library = outcome else {
                    phase = .unavailable
                    return
                }
                let before = selectedResult
                self.library = library
                phase = .ready
                reconcileSelection()
                reloadPreviewIfReplaced(before)
                guard !library.pendingFolders.isEmpty, attempts < 30 else { return }
                attempts += 1
                try? await Task.sleep(for: .seconds(1))
            }
        }
        refreshTask = task
        await task.value
    }

    /// The text of the alert after a result could not be deleted.
    var deletionFailure: String?

    /// Deletes a result of the open project from the iCloud folder, for every device, and scans again (SIDEREA-149). The Mac keeps its own
    /// result and does not mirror it again; deleting it there and stacking anew gives a new one.
    func delete(_ result: MirrorManifest.Result) async {
        guard let project = selectedProject else { return }
        if selectedResultID == result.id { selectResult(nil) }
        let failure = await Task.detached { () -> String? in
            do {
                try ICloudAccess.delete(result, in: project)
                return nil
            } catch {
                return error.localizedDescription
            }
        }.value
        deletionFailure = failure
        await refresh()
    }

    /// One scan; also asks iCloud for every `project.json` still missing. Nil when the container is not available.
    private nonisolated static func scan() -> MirrorLibrary? {
        guard let root = ICloudAccess.root() else { return nil }
        let library = MirrorScanner.scan(root: root, isLocal: ICloudAccess.isLocal(_:))
        for folder in library.pendingFolders {
            ICloudAccess.startDownload(of: root.appending(path: folder).appending(path: MirrorManifest.fileName))
        }
        return library
    }

    /// An export or the current state of an open image is only its preview, and iCloud can replace that file while it is open: the picture
    /// is read again, in the same place at the same zoom (a different image size starts from the fitted view).
    private func reloadPreviewIfReplaced(_ before: MirrorManifest.Result?) {
        guard let before, let now = selectedResult, now != before, !now.hasFullFile, let project = selectedProject else { return }
        previewTask?.cancel()
        previewTask = Task { await loadPreview(of: now, in: project) }
    }

    /// A project or result that is gone after a scan is deselected.
    private func reconcileSelection() {
        if selectedProjectID != nil, selectedProject == nil { selectProject(nil) }
        else if selectedResultID != nil, selectedResult == nil { selectResult(nil) }
    }

    // MARK: Selection

    func selectProject(_ id: String?) {
        guard id != selectedProjectID else { return }
        selectedProjectID = id
        selectResult(nil)
    }

    func selectResult(_ id: String?) {
        guard id != selectedResultID else { return }
        previewTask?.cancel(); fullTask?.cancel(); tileTask?.cancel()
        previewTask = nil; fullTask = nil; tileTask = nil
        selectedResultID = id
        store = nil
        viewport = nil
        previewImage = nil
        previewFailed = false
        displayLayer = nil
        tileLayer = nil
        analysis = nil
        imageInfo = nil
        fullState = .notLoaded
        showsReport = false
        guard let project = selectedProject, let result = selectedResult else { return }
        previewTask = Task { await loadPreview(of: result, in: project) }
    }

    // MARK: Loading

    private func loadPreview(of result: MirrorManifest.Result, in project: MirrorProject) async {
        // The header of a FITS file that is already here costs nothing and fills the info panel.
        let fitsURL = project.url(of: result.fileName)
        if result.hasFullFile, ICloudAccess.isLocal(fitsURL) { imageInfo = try? FITSReader().readInfo(from: fitsURL) }
        guard let name = result.previewFileName else {
            previewFailed = true
            return
        }
        let url = project.url(of: name)
        do { try await ICloudAccess.ensureLocal(url) } catch {
            if !Task.isCancelled { previewFailed = true }
            return
        }
        let image = await ImageLoading.thumbnail(at: url, maxPixel: 2048)
        guard !Task.isCancelled else { return }
        guard let image else {
            previewFailed = true
            return
        }
        previewImage = image
        if let current = viewport, current.imageWidth == Double(image.width), current.imageHeight == Double(image.height) {
            // Same size, new pixels: the view stays where it is.
        } else {
            viewport = ImageViewport(imageWidth: image.width, imageHeight: image.height, displayScale: displayScale)
        }
    }

    /// Opens the full FITS file: downloads it if needed, then reads a display-size copy. The picture changes from the preview JPEG to
    /// the file's own pixels, in the same place at the same size.
    func loadFullResolution() {
        guard let project = selectedProject, let result = selectedResult else { return }
        switch fullState {
        case .notLoaded, .failed: break
        default: return
        }
        let url = project.url(of: result.fileName)
        fullState = .downloading(nil)
        fullTask = Task {
            do {
                try await ICloudAccess.ensureLocal(url) { [self] percent in fullState = .downloading(percent) }
                fullState = .opening
                let store = FITSImageStore(url: url)
                let mode = stretchMode
                let opened = try await store.open(stretch: mode)
                guard !Task.isCancelled else { return }
                self.store = store
                imageInfo = opened.info
                analysis = opened.analysis
                displayLayer = opened.layer
                if let current = viewport {
                    viewport = current.rescaled(imageWidth: opened.info.width, imageHeight: opened.info.height)
                } else {
                    viewport = ImageViewport(imageWidth: opened.info.width, imageHeight: opened.info.height, displayScale: displayScale)
                }
                fullState = .loaded
                viewportSettled()
            } catch is CancellationError {
                return
            } catch {
                if !Task.isCancelled { fullState = .failed(error.localizedDescription) }
            }
        }
    }

    func setStretch(_ mode: StretchMode) {
        guard mode != stretchMode else { return }
        stretchMode = mode
        guard let store else { return }
        Task {
            let layers = await store.render(stretch: mode)
            guard self.store === store, mode == stretchMode else { return }
            displayLayer = layers.display ?? displayLayer
            tileLayer = layers.tile
        }
    }

    /// Called when a gesture ends, the container changes size or the zoom is set: after a short pause, reads the sharp region the
    /// screen needs now (or drops it when the display copy is enough).
    func viewportSettled() {
        tileTask?.cancel()
        guard let store, let viewport, fullState == .loaded, containerSize.width > 0 else { return }
        let container = containerSize
        let visible = viewport.visibleRect(in: container)
        let density = viewport.devicePixelsPerImagePixel(in: container)
        let width = Int(viewport.imageWidth), height = Int(viewport.imageHeight)
        let mode = stretchMode
        tileTask = Task {
            try? await Task.sleep(for: .milliseconds(250))
            guard !Task.isCancelled else { return }
            let layer = try? await store.loadTile(
                visible: visible, devicePixelsPerImagePixel: density, imageWidth: width, imageHeight: height, stretch: mode
            )
            guard !Task.isCancelled, self.store === store else { return }
            tileLayer = layer
        }
    }
}
