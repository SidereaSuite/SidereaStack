import SwiftUI
import WebKit

/// The frame report the Mac wrote next to the result, as the HTML page it is.
struct ReportSheet: View {
    @Environment(ViewerModel.self) private var model
    @State private var failed = false
    @State private var isReady = false

    var body: some View {
        NavigationStack {
            Group {
                if let project = model.selectedProject, let name = model.selectedResult?.reportFileName {
                    let url = project.url(of: name)
                    if isReady {
                        ReportWebView(url: url, folder: project.folder)
                    } else if failed {
                        ContentUnavailableView("Report Not Available", systemImage: "doc.text", description: Text("iCloud could not deliver the report. Try again later."))
                    } else {
                        ProgressView("Downloading…")
                    }
                } else {
                    ContentUnavailableView("No Frame Report", systemImage: "doc.text", description: Text("This result has no frame report."))
                }
            }
            .task(id: model.selectedResultID) {
                guard let project = model.selectedProject, let name = model.selectedResult?.reportFileName else { return }
                failed = false
                do {
                    try await ICloudAccess.ensureLocal(project.url(of: name))
                    isReady = true
                } catch {
                    failed = !(error is CancellationError)
                }
            }
            .navigationTitle("Frame Report")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Done") { model.showsReport = false }
                }
            }
        }
    }
}

private struct ReportWebView: UIViewRepresentable {
    let url: URL
    let folder: URL

    func makeUIView(context: Context) -> WKWebView {
        let view = WKWebView(frame: .zero)
        view.isOpaque = false
        view.backgroundColor = .clear
        return view
    }

    func updateUIView(_ view: WKWebView, context: Context) {
        if view.url != url { view.loadFileURL(url, allowingReadAccessTo: folder) }
    }
}
