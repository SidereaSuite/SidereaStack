import Testing
@testable import SidereaViewerKit

struct ImageViewportTests {
    private let wide = ViewportSize(width: 800, height: 600)
    private let narrow = ViewportSize(width: 400, height: 800)

    private func viewport(displayScale: Double = 2) -> ImageViewport {
        ImageViewport(imageWidth: 4000, imageHeight: 3000, displayScale: displayScale)
    }

    /// The image pixel that is drawn at the middle of `container`.
    private func middle(_ v: ImageViewport, in container: ViewportSize) -> ViewportPoint {
        let f = v.frame(in: container)
        let s = v.scale(in: container)
        return ViewportPoint(x: (container.width / 2 - f.x) / s, y: (container.height / 2 - f.y) / s)
    }

    @Test func fitCentersTheWholeImage() {
        let v = viewport()
        #expect(v.fitScale(in: wide) == 0.2)
        let f = v.frame(in: wide)
        #expect(f == ViewportRect(x: 0, y: 0, width: 800, height: 600))
        // A tall container leaves bands above and below.
        let g = v.frame(in: narrow)
        #expect(g.width == 400)
        #expect(g.height == 300)
        #expect(g.y == 250)
        #expect(v.offset(in: narrow) == ViewportPoint(x: 0, y: 0))
    }

    @Test func zoomKeepsThePointUnderTheAnchor() {
        let anchor = ViewportPoint(x: 600, y: 150)
        let v = viewport(displayScale: 1)
        let before = v.frame(in: wide)
        let s0 = v.scale(in: wide)
        let imagePoint = ViewportPoint(x: (anchor.x - before.x) / s0, y: (anchor.y - before.y) / s0)

        let zoomed = v.zoomed(by: 4, anchor: anchor, in: wide)
        let f = zoomed.frame(in: wide)
        let s1 = zoomed.scale(in: wide)
        #expect(abs(s1 - 0.8) < 1e-12)
        #expect(abs((anchor.x - f.x) / s1 - imagePoint.x) < 1e-9)
        #expect(abs((anchor.y - f.y) / s1 - imagePoint.y) < 1e-9)
    }

    @Test func zoomingOutBeyondFitReturnsToFit() {
        let zoomed = viewport().zoomed(by: 4, anchor: ViewportPoint(x: 100, y: 100), in: wide)
        let out = zoomed.zoomed(by: 0.01, anchor: ViewportPoint(x: 100, y: 100), in: wide)
        #expect(out.isFit(in: wide))
        #expect(out.zoom == .fit)
        #expect(out.center == ViewportPoint(x: 0.5, y: 0.5))
    }

    @Test func zoomIsCappedAtEightDevicePixelsPerImagePixel() {
        let v = viewport(displayScale: 2).zoomed(by: 1000, anchor: ViewportPoint(x: 400, y: 300), in: wide)
        #expect(abs(v.devicePixelsPerImagePixel(in: wide) - 8) < 1e-12)
    }

    @Test func panMovesTheImageWithTheFingerAndStopsAtTheEdges() {
        let zoomed = viewport(displayScale: 1).zoomed(by: 4, anchor: ViewportPoint(x: 400, y: 300), in: wide)
        // At 4x fit (0.8) the image is 3200 x 2400 points; a drag to the right shows more of the left side.
        let dragged = zoomed.panned(dx: 100, dy: 0, in: wide)
        #expect(dragged.frame(in: wide).x == zoomed.frame(in: wide).x + 100)
        // A huge drag stops with the image edge at the container edge.
        let far = zoomed.panned(dx: 1e6, dy: 1e6, in: wide)
        let f = far.frame(in: wide)
        #expect(f.x == 0)
        #expect(f.y == 0)
        let other = zoomed.panned(dx: -1e6, dy: -1e6, in: wide)
        let g = other.frame(in: wide)
        #expect(abs(g.x + g.width - wide.width) < 1e-9)
        #expect(abs(g.y + g.height - wide.height) < 1e-9)
    }

    @Test func resizingKeepsZoomAndTheImageCenter() {
        var v = viewport(displayScale: 1).zoomed(by: 5, anchor: ViewportPoint(x: 700, y: 100), in: wide)
        v = v.panned(dx: -50, dy: 30, in: wide)
        let scale = v.scale(in: wide)
        let m = middle(v, in: wide)

        // Folded: a narrow container shows the same scale and the same image point in its middle.
        #expect(v.scale(in: narrow) == scale)
        let n = middle(v, in: narrow)
        #expect(abs(n.x - m.x) < 1e-9)
        #expect(abs(n.y - m.y) < 1e-9)
        // Unfolded again, the state is the same.
        let back = middle(v, in: wide)
        #expect(abs(back.x - m.x) < 1e-9)
        #expect(abs(back.y - m.y) < 1e-9)
    }

    @Test func fitFollowsTheContainerWhileACustomZoomDoesNot() {
        let fit = viewport()
        #expect(fit.scale(in: wide) == 0.2)
        #expect(fit.scale(in: narrow) == 0.1)
        let custom = viewport(displayScale: 1).zoomed(by: 6, anchor: ViewportPoint(x: 400, y: 300), in: wide)
        #expect(custom.scale(in: narrow) == custom.scale(in: wide))
    }

    @Test func aNarrowerContainerLeavesLessRoomToTheSideThanAWiderOne() {
        // Panned to the right edge of a narrow container: the center may sit further right there than in the wide one.
        var v = viewport(displayScale: 1).zoomed(by: 4, anchor: ViewportPoint(x: 400, y: 300), in: wide)
        v = v.panned(dx: -1e6, dy: 0, in: narrow)
        let inNarrow = v.clampedCenter(in: narrow)
        let inWide = v.clampedCenter(in: wide)
        #expect(inNarrow.x > inWide.x)
        #expect(inNarrow.x < 1)
    }

    @Test func doubleTapTogglesBetweenFitAndActualSize() {
        let anchor = ViewportPoint(x: 600, y: 450)
        let v = viewport(displayScale: 2)
        let actual = v.toggledActualSize(anchor: anchor, in: wide)
        #expect(abs(actual.devicePixelsPerImagePixel(in: wide) - 1) < 1e-12)
        #expect(!actual.isFit(in: wide))
        let back = actual.toggledActualSize(anchor: anchor, in: wide)
        #expect(back.isFit(in: wide))
    }

    @Test func actualSizeKeepsTheTappedImagePoint() {
        let anchor = ViewportPoint(x: 600, y: 450)
        let v = viewport(displayScale: 2)
        let f = v.frame(in: wide), s = v.scale(in: wide)
        let imagePoint = ViewportPoint(x: (anchor.x - f.x) / s, y: (anchor.y - f.y) / s)
        let actual = v.actualSize(anchor: anchor, in: wide)
        let g = actual.frame(in: wide), t = actual.scale(in: wide)
        #expect(abs((anchor.x - g.x) / t - imagePoint.x) < 1e-9)
        #expect(abs((anchor.y - g.y) / t - imagePoint.y) < 1e-9)
    }

    @Test func visibleRectIsTheWholeImageAtFitAndAPartWhenZoomed() {
        let v = viewport(displayScale: 1)
        #expect(v.visibleRect(in: wide) == ViewportRect(x: 0, y: 0, width: 4000, height: 3000))
        let zoomed = v.zoomed(by: 4, anchor: ViewportPoint(x: 400, y: 300), in: wide)
        let r = zoomed.visibleRect(in: wide)
        #expect(abs(r.width - 1000) < 1e-9)
        #expect(abs(r.height - 750) < 1e-9)
        #expect(abs(r.x - 1500) < 1e-9)
        #expect(abs(r.y - 1125) < 1e-9)
    }

    @Test func anImageSmallerThanTheContainerStaysCentered() {
        let small = ImageViewport(imageWidth: 100, imageHeight: 50, displayScale: 1)
        let zoomed = small.zoomed(by: 2, anchor: ViewportPoint(x: 10, y: 10), in: ViewportSize(width: 800, height: 600))
        let pannedAround = zoomed.panned(dx: 500, dy: 500, in: ViewportSize(width: 800, height: 600))
        #expect(pannedAround.clampedCenter(in: ViewportSize(width: 800, height: 600)) == ViewportPoint(x: 0.5, y: 0.5))
    }

    @Test func rescalingToAnotherPixelCountKeepsTheDrawnSizeAndPlace() {
        let preview = ImageViewport(imageWidth: 2000, imageHeight: 1500, displayScale: 1)
            .zoomed(by: 4, anchor: ViewportPoint(x: 700, y: 200), in: wide)
        let full = preview.rescaled(imageWidth: 6000, imageHeight: 4500)
        // The picture is drawn as big as before: three times the pixels, a third of the scale per pixel.
        #expect(abs(full.frame(in: wide).width - preview.frame(in: wide).width) < 1e-6)
        #expect(abs(full.frame(in: wide).x - preview.frame(in: wide).x) < 1e-6)
        #expect(abs(full.frame(in: wide).y - preview.frame(in: wide).y) < 1e-6)
        // A view of the whole image stays the whole image.
        #expect(ImageViewport(imageWidth: 2000, imageHeight: 1500).rescaled(imageWidth: 6000, imageHeight: 4500).zoom == .fit)
    }
}
