import CoreGraphics
import SidereaViewerKit
import SwiftUI

/// The zoomable picture. Drag pans, pinch zooms around the fingers, a double tap toggles between the whole image and 1:1. The view
/// only draws and forwards gestures; zoom and place are `ImageViewport` in the model, so a container that changes size (the device
/// folds, the window is resized) re-derives the same view instead of resetting it.
struct ImageCanvasView: View {
    @Environment(ViewerModel.self) private var model
    @State private var lastTranslation = CGSize.zero
    @State private var lastMagnification = 1.0

    var body: some View {
        // Read everything the drawing needs here: the renderer closure is not where SwiftUI tracks changes.
        let viewport = model.viewport
        let base = model.baseImage
        let baseFactor = model.displayLayer?.factor ?? 1
        let tile = model.tileLayer
        GeometryReader { proxy in
            let container = ViewportSize(width: proxy.size.width, height: proxy.size.height)
            ZStack {
                Palette.canvas
                Canvas { context, size in
                    guard let viewport, let base else { return }
                    let frame = viewport.frame(in: container)
                    let scale = viewport.scale(in: container)
                    let density = viewport.devicePixelsPerImagePixel(in: container)
                    func draw(_ image: CGImage, in rect: CGRect, pixelsPerImagePixel: Double) {
                        // Past two device pixels per picture pixel the pixels show as squares, like the Mac canvas.
                        let interpolation: Image.Interpolation = density * pixelsPerImagePixel >= 2 ? .none : .high
                        context.draw(context.resolve(Image(decorative: image, scale: 1).interpolation(interpolation)), in: rect)
                    }
                    draw(base, in: CGRect(x: frame.x, y: frame.y, width: frame.width, height: frame.height), pixelsPerImagePixel: 1 / Double(baseFactor))
                    if let tile {
                        let rect = CGRect(
                            x: frame.x + Double(tile.x) * scale, y: frame.y + Double(tile.y) * scale,
                            width: Double(tile.width) * scale, height: Double(tile.height) * scale
                        )
                        draw(tile.image, in: rect, pixelsPerImagePixel: 1 / Double(tile.factor))
                    }
                }
                if viewport == nil || base == nil {
                    if model.previewFailed {
                        ContentUnavailableView("No Preview", systemImage: "photo", description: Text("Load the full resolution to see this result."))
                    } else {
                        ProgressView()
                    }
                }
            }
            .clipped()
            .contentShape(Rectangle())
            .gesture(
                SpatialTapGesture(count: 2).onEnded { tap in
                    guard let current = model.viewport else { return }
                    model.viewport = current.toggledActualSize(anchor: ViewportPoint(x: tap.location.x, y: tap.location.y), in: container)
                    model.viewportSettled()
                }
            )
            .simultaneousGesture(
                DragGesture(minimumDistance: 4)
                    .onChanged { value in
                        guard let current = model.viewport else { return }
                        // Each step applies the change since the last one, so a pan and a pinch at the same time add up.
                        model.viewport = current.panned(
                            dx: value.translation.width - lastTranslation.width, dy: value.translation.height - lastTranslation.height, in: container
                        )
                        lastTranslation = value.translation
                    }
                    .onEnded { _ in
                        lastTranslation = .zero
                        model.viewportSettled()
                    }
            )
            .simultaneousGesture(
                MagnifyGesture()
                    .onChanged { value in
                        guard let current = model.viewport else { return }
                        let anchor = ViewportPoint(x: value.startAnchor.x * proxy.size.width, y: value.startAnchor.y * proxy.size.height)
                        model.viewport = current.zoomed(by: value.magnification / lastMagnification, anchor: anchor, in: container)
                        lastMagnification = value.magnification
                    }
                    .onEnded { _ in
                        lastMagnification = 1
                        model.viewportSettled()
                    }
            )
            .onChange(of: proxy.size, initial: true) {
                model.containerSize = container
                model.viewportSettled()
            }
            .accessibilityElement()
            .accessibilityLabel("Image")
            .accessibilityAddTraits(.isImage)
            .accessibilityAction(named: "Zoom In") { zoom(by: 2, in: container) }
            .accessibilityAction(named: "Zoom Out") { zoom(by: 0.5, in: container) }
            .accessibilityAction(named: "Fit to Screen") {
                model.viewport = model.viewport?.fitted()
                model.viewportSettled()
            }
        }
    }

    private func zoom(by factor: Double, in container: ViewportSize) {
        guard let current = model.viewport else { return }
        model.viewport = current.zoomed(by: factor, anchor: ViewportPoint(x: container.width / 2, y: container.height / 2), in: container)
        model.viewportSettled()
    }
}
