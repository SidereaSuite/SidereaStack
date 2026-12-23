// SIDEREA-138: the zoom and pan state of an image viewer as pure math, so a viewer can fold, unfold or rotate without the picture jumping.
// The state is only "which part of the image" (a zoom and a normalized center in image space); everything that depends on the size of
// the container (scale, offset, frame, visible part) is derived from it on demand. A container that changes size therefore needs no
// bookkeeping: the same state read against the new size keeps the image center where it was.

public struct ViewportPoint: Sendable, Equatable {
    public var x: Double
    public var y: Double

    public init(x: Double, y: Double) {
        self.x = x
        self.y = y
    }
}

public struct ViewportSize: Sendable, Equatable {
    public var width: Double
    public var height: Double

    public init(width: Double, height: Double) {
        self.width = width
        self.height = height
    }
}

public struct ViewportRect: Sendable, Equatable {
    public var x: Double
    public var y: Double
    public var width: Double
    public var height: Double

    public init(x: Double, y: Double, width: Double, height: Double) {
        self.x = x
        self.y = y
        self.width = width
        self.height = height
    }
}

public struct ImageViewport: Sendable, Equatable {
    /// How big the image is drawn.
    public enum Zoom: Sendable, Equatable {
        /// The whole image fits the container; follows the container's size.
        case fit
        /// A fixed number of container points per image pixel, which stays when the container changes.
        case scale(Double)
    }

    public let imageWidth: Double
    public let imageHeight: Double
    /// Device pixels per container point (the screen's scale factor); 1:1 shows one image pixel per device pixel.
    public let displayScale: Double
    public private(set) var zoom: Zoom = .fit
    /// The image position at the middle of the container, 0...1 in both directions (top-left origin).
    /// Kept as the user left it; reading it through `clampedCenter(in:)` keeps the image covering the container.
    public private(set) var center = ViewportPoint(x: 0.5, y: 0.5)

    /// The most device pixels one image pixel may cover.
    public static let maxDevicePixelsPerImagePixel = 8.0

    public init(imageWidth: Int, imageHeight: Int, displayScale: Double = 1) {
        precondition(imageWidth > 0 && imageHeight > 0 && displayScale > 0, "Image size and display scale must be positive")
        self.imageWidth = Double(imageWidth)
        self.imageHeight = Double(imageHeight)
        self.displayScale = displayScale
    }

    // MARK: Derived values

    /// The scale at which the whole image just fits.
    public func fitScale(in container: ViewportSize) -> Double {
        min(container.width / imageWidth, container.height / imageHeight)
    }

    /// Container points per image pixel as drawn.
    public func scale(in container: ViewportSize) -> Double {
        let fit = fitScale(in: container)
        switch zoom {
        case .fit: return fit
        case .scale(let value): return min(max(value, fit), max(maxScale, fit))
        }
    }

    /// Whether the image is shown whole (a zoom smaller than fit counts as fit).
    public func isFit(in container: ViewportSize) -> Bool {
        scale(in: container) <= fitScale(in: container) * (1 + 1e-9)
    }

    /// Image pixels per device pixel at the drawn scale; 1 is the 1:1 view.
    public func devicePixelsPerImagePixel(in container: ViewportSize) -> Double {
        scale(in: container) * displayScale
    }

    /// The center, moved as far as needed to keep the container covered: along an axis on which the image is smaller than
    /// the container it stays in the middle, otherwise the container's edge does not leave the image.
    public func clampedCenter(in container: ViewportSize) -> ViewportPoint {
        let s = scale(in: container)
        func clamp(_ value: Double, extent: Double, containerExtent: Double) -> Double {
            let half = containerExtent / (2 * extent * s)
            return half >= 0.5 ? 0.5 : min(max(value, half), 1 - half)
        }
        return ViewportPoint(
            x: clamp(center.x, extent: imageWidth, containerExtent: container.width),
            y: clamp(center.y, extent: imageHeight, containerExtent: container.height)
        )
    }

    /// Where the image is drawn in the container (top-left origin, points).
    public func frame(in container: ViewportSize) -> ViewportRect {
        let s = scale(in: container)
        let c = clampedCenter(in: container)
        return ViewportRect(
            x: container.width / 2 - c.x * imageWidth * s,
            y: container.height / 2 - c.y * imageHeight * s,
            width: imageWidth * s,
            height: imageHeight * s
        )
    }

    /// How far the image's middle sits from the container's middle, in points.
    public func offset(in container: ViewportSize) -> ViewportPoint {
        let f = frame(in: container)
        return ViewportPoint(x: f.x + f.width / 2 - container.width / 2, y: f.y + f.height / 2 - container.height / 2)
    }

    /// The part of the image the container shows, in image pixels.
    public func visibleRect(in container: ViewportSize) -> ViewportRect {
        let f = frame(in: container)
        let s = scale(in: container)
        let minX = max(-f.x / s, 0), minY = max(-f.y / s, 0)
        let maxX = min((container.width - f.x) / s, imageWidth), maxY = min((container.height - f.y) / s, imageHeight)
        return ViewportRect(x: minX, y: minY, width: max(maxX - minX, 0), height: max(maxY - minY, 0))
    }

    // MARK: Changing the view

    /// Moves the picture by `dx`, `dy` points (a drag of the finger): the center moves the other way.
    public func panned(dx: Double, dy: Double, in container: ViewportSize) -> ImageViewport {
        let s = scale(in: container)
        let c = clampedCenter(in: container)
        var result = self
        result.center = ViewportPoint(x: c.x - dx / (imageWidth * s), y: c.y - dy / (imageHeight * s))
        result.center = result.clampedCenter(in: container)
        return result
    }

    /// Multiplies the scale by `factor` and keeps the image point under `anchor` (container points) where it is.
    public func zoomed(by factor: Double, anchor: ViewportPoint, in container: ViewportSize) -> ImageViewport {
        let s = scale(in: container)
        let f = frame(in: container)
        let imageX = (anchor.x - f.x) / s, imageY = (anchor.y - f.y) / s
        return withScale(s * factor, imagePoint: ViewportPoint(x: imageX, y: imageY), at: anchor, in: container)
    }

    /// Shows the image at 1:1 (one image pixel per device pixel) with the image point under `anchor` staying put.
    public func actualSize(anchor: ViewportPoint, in container: ViewportSize) -> ImageViewport {
        let s = scale(in: container)
        let f = frame(in: container)
        let imagePoint = ViewportPoint(x: (anchor.x - f.x) / s, y: (anchor.y - f.y) / s)
        return withScale(1 / displayScale, imagePoint: imagePoint, at: anchor, in: container)
    }

    /// The same view of an image that turns out to have another pixel size (a preview replaced by the full-resolution file): the part
    /// of the picture shown and how big it is drawn stay, only the scale per image pixel follows the new pixel count.
    public func rescaled(imageWidth newWidth: Int, imageHeight newHeight: Int) -> ImageViewport {
        var result = ImageViewport(imageWidth: newWidth, imageHeight: newHeight, displayScale: displayScale)
        result.center = center
        if case .scale(let value) = zoom { result.zoom = .scale(value * imageWidth / Double(newWidth)) }
        return result
    }

    /// The whole image in the container again.
    public func fitted() -> ImageViewport {
        var result = self
        result.zoom = .fit
        result.center = ViewportPoint(x: 0.5, y: 0.5)
        return result
    }

    /// A double tap: from the whole image to 1:1 at the tapped point, from anything else back to the whole image.
    public func toggledActualSize(anchor: ViewportPoint, in container: ViewportSize) -> ImageViewport {
        isFit(in: container) ? actualSize(anchor: anchor, in: container) : fitted()
    }

    private var maxScale: Double { Self.maxDevicePixelsPerImagePixel / displayScale }

    private func withScale(_ newScale: Double, imagePoint: ViewportPoint, at anchor: ViewportPoint, in container: ViewportSize) -> ImageViewport {
        let fit = fitScale(in: container)
        let target = min(max(newScale, fit), max(maxScale, fit))
        var result = self
        if target <= fit * (1 + 1e-9) { return fitted() }
        result.zoom = .scale(target)
        // After the change `anchor` shows `imagePoint` again, so the picture's middle is `imagePoint` moved by the anchor's distance to it.
        result.center = ViewportPoint(
            x: (imagePoint.x + (container.width / 2 - anchor.x) / target) / imageWidth,
            y: (imagePoint.y + (container.height / 2 - anchor.y) / target) / imageHeight
        )
        result.center = result.clampedCenter(in: container)
        return result
    }
}
