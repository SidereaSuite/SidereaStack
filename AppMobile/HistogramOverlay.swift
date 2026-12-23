import SidereaViewerKit
import SwiftUI

/// The histogram of the open image on a translucent panel: one curve for mono, a tinted curve per channel for RGB, log scale
/// (a linear astro image is one spike at the left otherwise).
struct HistogramOverlay: View {
    let histogram: Histogram

    var body: some View {
        Canvas { context, size in
            let curves = histogram.columns(max(Int(size.width), 1), log: true)
            let peak = curves.lazy.flatMap { $0 }.max() ?? 0
            let isRGB = curves.count == 3
            context.blendMode = .plusLighter
            for (channel, curve) in curves.enumerated() {
                let color = isRGB ? Palette.channels[channel] : Palette.accent
                var outline = Path()
                for (x, value) in curve.enumerated() {
                    let point = CGPoint(x: CGFloat(x) + 0.5, y: size.height - 1 - CGFloat(peak > 0 ? value / peak : 0) * (size.height - 4))
                    if x == 0 { outline.move(to: point) } else { outline.addLine(to: point) }
                }
                var area = outline
                area.addLine(to: CGPoint(x: size.width, y: size.height))
                area.addLine(to: CGPoint(x: 0, y: size.height))
                area.closeSubpath()
                context.fill(area, with: .color(color.opacity(isRGB ? 0.4 : 0.35)))
                context.stroke(outline, with: .color(color.opacity(0.9)), lineWidth: CarbonSize.hairline)
            }
        }
        .frame(height: 84)
        .background(Palette.canvasChrome, in: RoundedRectangle(cornerRadius: CarbonDensity.Touch.r))
        .clipShape(RoundedRectangle(cornerRadius: CarbonDensity.Touch.r))
        .overlay { RoundedRectangle(cornerRadius: CarbonDensity.Touch.r).stroke(Palette.canvasLine, lineWidth: CarbonSize.hairline) }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("Histogram")
    }
}
