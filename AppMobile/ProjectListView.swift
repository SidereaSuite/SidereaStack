import SidereaViewerKit
import SwiftUI

/// The projects found in iCloud Drive, newest first. `navigates` is the compact layout, where a row pushes the project onto the
/// stack; the split layout selects the row instead.
struct ProjectListView: View {
    let navigates: Bool
    @Environment(ViewerModel.self) private var model
    @AppStorage(SidereaViewerApp.redlightKey) private var isRedlight = false

    var body: some View {
        Group {
            switch model.phase {
            case .loading:
                ProgressView().frame(maxWidth: .infinity, maxHeight: .infinity)
            case .unavailable:
                ContentUnavailableView {
                    Label("iCloud Drive Is Not Available", systemImage: "icloud.slash")
                } description: {
                    Text("Sign in to iCloud and turn on iCloud Drive for Siderea Viewer in Settings.")
                } actions: {
                    Button("Try Again") { Task { await model.refresh() } }
                }
            case .ready where model.library.isEmpty:
                ContentUnavailableView {
                    Label("No Projects Yet", systemImage: "icloud.and.arrow.down")
                } description: {
                    Text("Mirror results from Siderea Stack on the Mac. They appear here once iCloud has delivered them.")
                }
            case .ready:
                list
            }
        }
        .navigationTitle("Projects")
        .background(Palette.bg)
        .toolbar {
            // Red light for the night at the telescope: every color of the interface a red on near black; the image keeps its colors.
            ToolbarItem(placement: .topBarTrailing) {
                Toggle(isOn: Binding(
                    get: { isRedlight },
                    // The palette first, so the views that are built anew for the stored value already resolve the right colors.
                    set: { CarbonMode.isRedlight = $0; isRedlight = $0 }
                )) {
                    Label("Red Light", systemImage: "moon")
                }
            }
        }
    }

    private var list: some View {
        List(selection: navigates ? nil : Binding(get: { model.selectedProjectID }, set: { model.selectProject($0) })) {
            ForEach(model.library.projects) { project in
                if navigates {
                    NavigationLink(value: Route.project(project.id)) { ProjectRow(project: project) }
                } else {
                    ProjectRow(project: project).tag(project.id)
                }
            }
            ForEach(model.library.pendingFolders, id: \.self) { name in
                HStack(spacing: ViewerLayout.rowSpacing) {
                    ProgressView()
                    VStack(alignment: .leading) {
                        Text(verbatim: name)
                        Text("Downloading from iCloud…").font(.caption).foregroundStyle(Palette.muted)
                    }
                }
            }
            ForEach(model.library.failures, id: \.folderName) { failure in
                VStack(alignment: .leading) {
                    Label(failure.folderName, systemImage: "exclamationmark.triangle").foregroundStyle(Palette.warning)
                    Text(verbatim: failure.message).font(.caption).foregroundStyle(Palette.muted)
                }
            }
        }
        .scrollContentBackground(.hidden)
        .refreshable { await model.refresh() }
    }
}

private struct ProjectRow: View {
    let project: MirrorProject

    var body: some View {
        HStack(spacing: ViewerLayout.rowSpacing) {
            PreviewThumbnail(url: project.thumbnailFileName.map(project.url(of:)), maxPixel: ViewerLayout.projectMaxPixel, version: project.manifest.date)
                .frame(width: ViewerLayout.projectThumbnail.width, height: ViewerLayout.projectThumbnail.height)
                .clipShape(RoundedRectangle(cornerRadius: ViewerLayout.thumbnailCornerRadius))
            VStack(alignment: .leading, spacing: ViewerLayout.rowTextSpacing) {
                Text(verbatim: project.title).font(.headline)
                if project.title != project.manifest.name {
                    Text(verbatim: project.manifest.name).font(.subheadline).foregroundStyle(Palette.muted)
                }
                Text(ProjectFormat.summary(of: project.manifest)).font(.caption).foregroundStyle(Palette.muted)
            }
        }
        .padding(.vertical, CarbonSpace.s2)
        .accessibilityElement(children: .combine)
    }
}

/// The text next to a project: date, total exposure and frame count.
enum ProjectFormat {
    static func summary(of manifest: MirrorManifest) -> String {
        var parts: [String] = []
        if let date = manifest.date { parts.append(date.formatted(date: .abbreviated, time: .omitted)) }
        if let exposure = manifest.totalExposure { parts.append(duration(exposure)) }
        if let frames = manifest.frameCount { parts.append(String(localized: "\(frames) frames")) }
        return parts.joined(separator: " · ")
    }

    /// "2 hr, 30 min" for 9000 seconds.
    /// "24 frames · 2h 30m · 3 sessions" for a result; empty when the manifest knows none of it (an export, an older version).
    static func summary(of result: MirrorManifest.Result) -> String {
        var parts: [String] = []
        if let frames = result.frameCount { parts.append(String(localized: "\(frames) frames")) }
        if let exposure = result.totalExposure, exposure > 0 { parts.append(duration(exposure)) }
        if let sessions = result.sessions?.count, sessions > 0 { parts.append(String(localized: "\(sessions) sessions")) }
        return parts.joined(separator: " · ")
    }

    static func duration(_ seconds: Double) -> String {
        Duration.seconds(seconds.rounded()).formatted(.units(allowed: [.hours, .minutes, .seconds], width: .narrow, maximumUnitCount: 2))
    }
}
