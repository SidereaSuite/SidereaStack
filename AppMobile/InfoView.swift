import SidereaViewerKit
import SwiftUI

/// Metadata of the open result: what the project says, what the file says (once its header is readable) and the field of view
/// when the image is plate solved.
struct InfoView: View {
    @Environment(ViewerModel.self) private var model

    var body: some View {
        NavigationStack {
            List {
                if let project = model.selectedProject {
                    Section("Project") {
                        row("Name", project.title)
                        if let date = project.manifest.date { row("Date", date.formatted(date: .abbreviated, time: .shortened)) }
                    }
                }
                if let result = model.selectedResult {
                    Section("Result") {
                        if let filter = result.filter, !filter.isEmpty { row("Filter", filter) }
                        if let date = result.createdAt { row("Created", date.formatted(date: .abbreviated, time: .shortened)) }
                        // An older manifest knows these of the newest result only, at project level.
                        let isNewest = result.id == model.selectedProject?.manifest.results.first?.id
                        if let frames = result.frameCount ?? (isNewest ? model.selectedProject?.manifest.frameCount : nil) { row("Frames", frames.formatted()) }
                        if let exposure = result.totalExposure ?? (isNewest ? model.selectedProject?.manifest.totalExposure : nil) { row("Total Exposure", ProjectFormat.duration(exposure)) }
                        if let size = result.size { row("File Size", size.formatted(.byteCount(style: .file))) }
                    }
                    if let sessions = result.sessions, !sessions.isEmpty {
                        Section("Sessions") {
                            ForEach(Array(sessions.enumerated()), id: \.offset) { _, session in
                                row(session.title, String(localized: "\(session.frameCount) frames") + " · " + ProjectFormat.duration(session.exposure))
                            }
                        }
                    }
                }
                if let info = model.imageInfo {
                    imageSection(info)
                } else {
                    Section("Image") {
                        Text("Load the full resolution to see the capture details.").foregroundStyle(Palette.muted)
                    }
                }
            }
            .scrollContentBackground(.hidden)
            .background(Palette.bg)
            .navigationTitle("Info")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Done") { model.showsInfo = false }
                }
            }
        }
        .presentationDetents([.medium, .large])
    }

    @ViewBuilder
    private func imageSection(_ info: FITSImageInfo) -> some View {
        let metadata = info.metadata
        Section("Image") {
            row("Size", String(localized: "\(info.width) × \(info.height) px"))
            row("Channels", info.channelCount == 1 ? String(localized: "Mono") : String(localized: "RGB"))
            if let object = metadata.objectName { row("Object", object) }
            if let exposure = metadata.exposureTime { row("Exposure", ProjectFormat.duration(exposure)) }
            if let filter = metadata.filter { row("Filter", filter) }
            if let gain = metadata.gain { row("Gain", gain.formatted(.number.precision(.fractionLength(0...1)))) }
            if let iso = metadata.iso { row("ISO", iso.formatted(.number.precision(.fractionLength(0)))) }
            if let temperature = metadata.sensorTemperature { row("Sensor Temperature", Measurement(value: temperature, unit: UnitTemperature.celsius).formatted(.measurement(width: .abbreviated, numberFormatStyle: .number.precision(.fractionLength(0...1))))) }
            if let date = metadata.dateObs { row("Captured", date) }
        }
        if let wcs = metadata.wcs {
            Section("Field") {
                let scale = wcs.pixelScale
                row("Pixel Scale", String(localized: "\(scale.formatted(.number.precision(.fractionLength(2)))) arcsec/px"))
                let width = Double(info.width) * scale / 60, height = Double(info.height) * scale / 60
                row("Field of View", String(localized: "\(width.formatted(.number.precision(.fractionLength(1)))) × \(height.formatted(.number.precision(.fractionLength(1)))) arcmin"))
                row("Center", "\(wcs.crval.rightAscensionText()), \(wcs.crval.declinationText())")
            }
        }
    }

    private func row(_ label: String, _ value: String) -> some View {
        LabeledContent { Text(verbatim: value).foregroundStyle(Palette.muted) } label: { Text(verbatim: label) }
            .accessibilityElement(children: .combine)
    }

    private func row(_ label: LocalizedStringKey, _ value: String) -> some View {
        LabeledContent(label) { Text(verbatim: value).foregroundStyle(Palette.muted) }
            .accessibilityElement(children: .combine)
    }
}
