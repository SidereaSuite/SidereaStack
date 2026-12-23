import SwiftUI

/// Picks the layout from the horizontal size class, not from the device: a compact window gets the navigation stack (list, then project,
/// then image), a regular one the split view with the projects on the left. iOS sets the class per window, so an iPad in Split View or
/// Slide Over gets the stack and a full-screen iPad the split view without a device check here. The state lives in `ViewerModel`, which this
/// view owns above the switch, so a window that changes between the two keeps its image, zoom and place.
/// Known limit: nothing here looks at a fold. A foldable phone is laid out by the size class iOS reports for its current screen area; the hinge
/// is neither detected nor kept free of content.
struct RootView: View {
    @State private var model = ViewerModel()
    @Environment(\.displayScale) private var displayScale
    @Environment(\.scenePhase) private var scenePhase
    @Environment(\.horizontalSizeClass) private var horizontalSizeClass
    @AppStorage(SidereaViewerApp.redlightKey) private var isRedlight = false

    var body: some View {
        Group {
            if horizontalSizeClass == .regular {
                SplitLayout()
            } else {
                CompactLayout()
            }
        }
        // The colors read the palette when they resolve (`CarbonMode`): a new identity makes every view resolve them again. The state is in the model.
        .id(isRedlight)
        // The viewer has no light appearance: dark, or red light.
        .preferredColorScheme(.dark)
        .environment(model)
        .background(Palette.bg)
        .tint(Palette.accent)
        .fullScreenCover(isPresented: $model.isFullScreen) {
            FullScreenImageView().environment(model)
        }
        .sheet(isPresented: $model.showsReport) {
            ReportSheet().environment(model)
        }
        .task { await model.refresh() }
        .onChange(of: scenePhase) { _, phase in
            if phase == .active { Task { await model.refresh() } }
        }
        // While the app is open the scan repeats, so the current state of an image the Mac is editing keeps up with it.
        .task(id: scenePhase) {
            guard scenePhase == .active else { return }
            while !Task.isCancelled {
                try? await Task.sleep(for: .seconds(5))
                if !Task.isCancelled { await model.refresh() }
            }
        }
        .onChange(of: displayScale, initial: true) { _, scale in model.displayScale = scale }
    }
}

/// iPhone and any narrow window.
private struct CompactLayout: View {
    @Environment(ViewerModel.self) private var model

    var body: some View {
        @Bindable var model = model
        NavigationStack(path: Binding(get: { model.route }, set: { model.setRoute($0) })) {
            ProjectListView(navigates: true)
                .navigationDestination(for: Route.self) { route in
                    switch route {
                    case .project: ProjectResultsView()
                    case .result: ImageViewerView()
                    }
                }
        }
    }
}

/// iPad and an unfolded phone: projects in the sidebar, the open project beside them.
private struct SplitLayout: View {
    @Environment(ViewerModel.self) private var model

    var body: some View {
        @Bindable var model = model
        NavigationSplitView(columnVisibility: $model.columnVisibility) {
            ProjectListView(navigates: false)
        } detail: {
            NavigationStack {
                SplitDetailView()
            }
        }
    }
}

/// The right side of the split layout: the project's results as a strip and the open image below it.
private struct SplitDetailView: View {
    @Environment(ViewerModel.self) private var model

    var body: some View {
        Group {
            if let project = model.selectedProject {
                VStack(spacing: 0) {
                    if project.manifest.entries.count > 1 {
                        ResultStrip(project: project)
                    }
                    if model.selectedResult != nil {
                        ImageViewerView()
                    } else {
                        ContentUnavailableView("No Results", systemImage: "photo.on.rectangle", description: Text("This project has no mirrored results yet."))
                    }
                }
                .navigationTitle(project.title)
                .navigationBarTitleDisplayMode(.inline)
                // The split layout opens the newest result at once (the field is a click away in the strip); the stack waits for a tap in the grid.
                .task(id: project.id) {
                    if model.selectedResultID == nil, let first = project.manifest.results.first ?? project.manifest.entries.first { model.selectResult(first.id) }
                }
            } else {
                ContentUnavailableView("Select a Project", systemImage: "sparkles", description: Text("Choose a project from the list."))
            }
        }
        .background(Palette.bg)
    }
}
