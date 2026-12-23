import SidereaViewerKit
import SwiftUI

/// The compact layout's second screen: the results of the open project as a list of previews. Swipe a row to delete the result.
struct ProjectResultsView: View {
    @Environment(ViewerModel.self) private var model
    @State private var pendingDeletion: MirrorManifest.Result?

    var body: some View {
        Group {
            if let project = model.selectedProject {
                List {
                    ForEach(project.manifest.entries) { result in
                        NavigationLink(value: Route.result(result.id)) {
                            ResultRow(project: project, result: result)
                        }
                        .swipeActions(edge: .trailing, allowsFullSwipe: false) {
                            // The Mac makes the field from the reference frame and replaces or removes it itself; there is nothing to delete.
                            if !ResultFormat.isField(result) {
                                Button("Delete", systemImage: "trash", role: .destructive) { pendingDeletion = result }
                            }
                        }
                        .listRowBackground(Palette.chrome)
                    }
                }
                .scrollContentBackground(.hidden)
                .overlay {
                    if project.manifest.entries.isEmpty {
                        ContentUnavailableView("No Results", systemImage: "photo.on.rectangle", description: Text("This project has no mirrored results yet."))
                    }
                }
                .navigationTitle(project.title)
                .navigationBarTitleDisplayMode(.inline)
                .resultDeletion($pendingDeletion)
            } else {
                ProgressView()
            }
        }
        .background(Palette.bg)
    }
}

private struct ResultRow: View {
    let project: MirrorProject
    let result: MirrorManifest.Result

    var body: some View {
        HStack(spacing: ViewerLayout.rowSpacing) {
            PreviewThumbnail(url: result.previewFileName.map(project.url(of:)), maxPixel: ViewerLayout.resultRowMaxPixel, version: result.createdAt)
                .frame(width: ViewerLayout.resultThumbnail.width, height: ViewerLayout.resultThumbnail.height)
                .clipShape(RoundedRectangle(cornerRadius: ViewerLayout.thumbnailCornerRadius))
            VStack(alignment: .leading, spacing: ViewerLayout.rowTextSpacing) {
                Text(ResultFormat.title(of: result)).font(.subheadline).foregroundStyle(Palette.text)
                if let date = result.createdAt {
                    Text(date.formatted(date: .abbreviated, time: .shortened)).font(.caption).foregroundStyle(Palette.muted)
                }
                let summary = ProjectFormat.summary(of: result)
                if !summary.isEmpty { Text(verbatim: summary).font(.caption).foregroundStyle(Palette.muted) }
            }
        }
        .accessibilityElement(children: .combine)
    }
}

/// The question before a result is deleted, and the alert when that failed. The result to delete is set by a swipe or a context menu.
private struct ResultDeletion: ViewModifier {
    @Environment(ViewerModel.self) private var model
    @Binding var pending: MirrorManifest.Result?

    func body(content: Content) -> some View {
        @Bindable var model = model
        content
            .confirmationDialog(
                pending.map { String(localized: "Delete “\(ResultFormat.title(of: $0))”?") } ?? "",
                isPresented: Binding(get: { pending != nil }, set: { if !$0 { pending = nil } }), titleVisibility: .visible
            ) {
                Button("Delete", role: .destructive) {
                    if let result = pending { Task { await model.delete(result) } }
                    pending = nil
                }
                Button("Cancel", role: .cancel) { pending = nil }
            } message: {
                Text("The result leaves the iCloud folder on all your devices. The Mac keeps it and does not copy it again.")
            }
            .alert("The Result Could Not Be Deleted", isPresented: Binding(get: { model.deletionFailure != nil }, set: { if !$0 { model.deletionFailure = nil } })) {
                Button("OK") { model.deletionFailure = nil }
            } message: {
                Text(verbatim: model.deletionFailure ?? "")
            }
    }
}

private extension View {
    func resultDeletion(_ pending: Binding<MirrorManifest.Result?>) -> some View {
        modifier(ResultDeletion(pending: pending))
    }
}

/// The split layout's row of results above the image.
struct ResultStrip: View {
    let project: MirrorProject
    @Environment(ViewerModel.self) private var model
    @State private var pendingDeletion: MirrorManifest.Result?

    var body: some View {
        ScrollView(.horizontal) {
            HStack(spacing: CarbonSpace.s8) {
                ForEach(project.manifest.entries) { result in
                    Button { model.selectResult(result.id) } label: {
                        PreviewThumbnail(url: result.previewFileName.map(project.url(of:)), maxPixel: ViewerLayout.resultStripMaxPixel, version: result.createdAt)
                            .frame(width: ViewerLayout.resultThumbnail.width, height: ViewerLayout.resultThumbnail.height)
                            .clipShape(RoundedRectangle(cornerRadius: ViewerLayout.thumbnailCornerRadius))
                            .overlay {
                                RoundedRectangle(cornerRadius: ViewerLayout.thumbnailCornerRadius)
                                    .stroke(result.id == model.selectedResultID ? Palette.accent : Palette.line, lineWidth: result.id == model.selectedResultID ? 2 : 1)
                            }
                    }
                    .buttonStyle(.plain)
                    .contextMenu {
                        if !ResultFormat.isField(result) {
                            Button("Delete", systemImage: "trash", role: .destructive) { pendingDeletion = result }
                        }
                    }
                    .accessibilityLabel(ResultFormat.title(of: result))
                    .accessibilityAddTraits(result.id == model.selectedResultID ? .isSelected : [])
                }
            }
            .padding(.horizontal, CarbonSpace.s16)
            .padding(.vertical, CarbonSpace.s8)
        }
        .scrollIndicators(.hidden)
        .background(Palette.chrome)
        .resultDeletion($pendingDeletion)
    }
}

enum ResultFormat {
    /// Whether the entry is the field, the reference frame with its sky overlay (`MirrorManifest.field`).
    static func isField(_ result: MirrorManifest.Result) -> Bool {
        result.fileName == MirrorManifest.fieldFileName
    }

    /// "Field" for the field (named here, in the viewer's language), else the title (the current state of an open image), else the filter,
    /// else the file name without its extension.
    static func title(of result: MirrorManifest.Result) -> String {
        if isField(result) { return String(localized: "results.field", comment: "Viewer: the entry at the top of a project's results that shows the reference frame with its sky objects drawn in") }
        if let title = result.title, !title.isEmpty { return title }
        if let filter = result.filter, !filter.isEmpty { return filter }
        return (result.fileName as NSString).deletingPathExtension
    }
}
