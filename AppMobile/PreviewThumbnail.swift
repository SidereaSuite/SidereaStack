import CoreGraphics
import SwiftUI

/// A preview JPEG from iCloud: shows a spinner while the file is being downloaded and decoded.
struct PreviewThumbnail: View {
    let url: URL?
    let maxPixel: Int
    /// The time of the entry: a file that iCloud replaces under the same name (the current state of an open image) reloads when this changes.
    var version: Date?
    @State private var image: CGImage?
    @State private var shownURL: URL?
    @State private var failed = false

    var body: some View {
        ZStack {
            Palette.field
            if let image {
                Image(decorative: image, scale: 1).resizable().scaledToFill()
            } else if failed || url == nil {
                Image(systemName: "photo").foregroundStyle(Palette.muted)
            } else {
                ProgressView()
            }
        }
        .task(id: Key(url: url, version: version)) {
            // The same file with a newer version keeps showing the old picture until the new one is decoded.
            if shownURL != url { image = nil }
            shownURL = url
            failed = false
            guard let url else { return }
            do { try await ICloudAccess.ensureLocal(url) } catch { return }
            let loaded = await ImageLoading.thumbnail(at: url, maxPixel: maxPixel)
            if !Task.isCancelled {
                image = loaded
                failed = loaded == nil
            }
        }
        .accessibilityHidden(true)
    }

    private struct Key: Hashable {
        let url: URL?
        let version: Date?
    }
}
