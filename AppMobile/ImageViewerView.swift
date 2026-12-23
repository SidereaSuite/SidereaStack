import SidereaViewerKit
import SwiftUI

/// One result: the zoomable picture with its status and histogram on top and the controls in the toolbars. The info panel is an
/// inspector, which SwiftUI shows as a column beside the image where there is room and as a sheet where there is not.
struct ImageViewerView: View {
    @Environment(ViewerModel.self) private var model

    var body: some View {
        @Bindable var model = model
        ImageStage()
            .navigationTitle(model.selectedResult.map(ResultFormat.title(of:)) ?? "")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItemGroup(placement: .topBarTrailing) {
                    Button("Info", systemImage: "info.circle") { model.showsInfo.toggle() }
                    if model.selectedResult?.reportFileName != nil {
                        Button("Frame Report", systemImage: "doc.text.magnifyingglass") { model.showsReport = true }
                    }
                    if let project = model.selectedProject, let name = model.selectedResult?.previewFileName, ICloudAccess.isLocal(project.url(of: name)) {
                        ShareLink(item: project.url(of: name))
                    }
                    Button("Full Screen", systemImage: "arrow.up.left.and.arrow.down.right") { model.isFullScreen = true }
                }
                ToolbarItemGroup(placement: .bottomBar) {
                    ImageControls()
                }
            }
            .inspector(isPresented: $model.showsInfo) {
                InfoView()
                    .inspectorColumnWidth(min: 280, ideal: 320, max: 420)
            }
    }
}

/// The picture with the overlays that belong to it, shared by the normal and the full-screen view.
struct ImageStage: View {
    @Environment(ViewerModel.self) private var model

    var body: some View {
        ImageCanvasView()
            .overlay(alignment: .top) {
                if let result = model.selectedResult {
                    ResultSummaryPill(result: result)
                }
            }
            .overlay(alignment: .bottom) {
                VStack(spacing: CarbonSpace.s12) {
                    if model.showsHistogram, let analysis = model.analysis {
                        HistogramOverlay(histogram: analysis.histogram)
                            .frame(maxWidth: 420)
                    }
                    FullResolutionStatus()
                }
                .padding(CarbonSpace.s12)
            }
    }
}

/// What the result is made of at a glance: date, frames, exposure and sessions. The info panel has the rest.
struct ResultSummaryPill: View {
    let result: MirrorManifest.Result

    var body: some View {
        let summary = ProjectFormat.summary(of: result)
        let parts = [result.createdAt?.formatted(date: .abbreviated, time: .omitted), summary.isEmpty ? nil : summary].compactMap { $0 }
        if !parts.isEmpty {
            Text(verbatim: parts.joined(separator: " · "))
                .font(.footnote)
                .padding(.horizontal, CarbonSpace.s16)
                .padding(.vertical, CarbonSpace.s6)
                .background(Palette.canvasChrome, in: Capsule())
                .padding(.top, CarbonSpace.s8)
                .accessibilityElement(children: .combine)
        }
    }
}

/// Stretch and histogram switches. They need the pixel data, so they wait for the full file.
struct ImageControls: View {
    @Environment(ViewerModel.self) private var model

    var body: some View {
        Toggle(isOn: Binding(get: { model.stretchMode == .auto }, set: { model.setStretch($0 ? .auto : .linear) })) {
            Label("Auto-Stretch", systemImage: "wand.and.sparkles")
        }
        .disabled(!model.isFullLoaded)
        Spacer()
        Toggle(isOn: Binding(get: { model.showsHistogram }, set: { model.showsHistogram = $0 })) {
            Label("Histogram", systemImage: "chart.bar.xaxis")
        }
        .disabled(!model.isFullLoaded)
    }
}

/// The line at the bottom of the picture: what is shown and how to get the full file.
struct FullResolutionStatus: View {
    @Environment(ViewerModel.self) private var model

    var body: some View {
        switch model.fullState {
        case .notLoaded where model.selectedResult?.hasFullFile == false:
            // An export is only its preview; there is no file behind it to open.
            EmptyView()
        case .notLoaded:
            Button {
                model.loadFullResolution()
            } label: {
                if let size = model.selectedResult?.size {
                    Label("Load Full Resolution (\(size.formatted(.byteCount(style: .file))))", systemImage: "arrow.down.circle")
                } else {
                    Label("Load Full Resolution", systemImage: "arrow.down.circle")
                }
            }
            .buttonStyle(.borderedProminent)
            .disabled(model.selectedResult == nil)
        case .downloading(let percent):
            HStack(spacing: CarbonSpace.s8) {
                if let percent {
                    ProgressView(value: percent, total: 100).frame(width: 120)
                    Text("Downloading \(Int(percent.rounded())) %")
                } else {
                    ProgressView()
                    Text("Downloading…")
                }
            }
            .statusPill()
        case .opening:
            HStack(spacing: CarbonSpace.s8) {
                ProgressView()
                Text("Opening…")
            }
            .statusPill()
        case .loaded:
            EmptyView()
        case .failed(let message):
            VStack(spacing: CarbonSpace.s6) {
                Text(verbatim: message).font(.caption).multilineTextAlignment(.center)
                Button("Try Again") { model.loadFullResolution() }.buttonStyle(.bordered)
            }
            .statusPill()
        }
    }
}

private extension View {
    func statusPill() -> some View {
        font(.footnote)
            .padding(.horizontal, CarbonSpace.s16)
            .padding(.vertical, CarbonSpace.s8)
            .background(Palette.canvasChrome, in: Capsule())
    }
}

/// The picture over the whole screen, with a button to leave. The zoom and place are the model's, so they carry over both ways.
struct FullScreenImageView: View {
    @Environment(ViewerModel.self) private var model

    var body: some View {
        ImageStage()
            .background(Palette.canvas)
            .overlay(alignment: .topTrailing) {
                Button {
                    model.isFullScreen = false
                } label: {
                    Image(systemName: "xmark.circle.fill").font(.title).symbolRenderingMode(.hierarchical)
                }
                .accessibilityLabel("Close")
                .padding()
            }
            .preferredColorScheme(.dark)
            .statusBarHidden()
    }
}
