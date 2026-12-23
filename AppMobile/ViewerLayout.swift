import SwiftUI

/// The sizes of the viewer's lists and result strip, in one place so the project list, the result list and the strip stay in step.
enum ViewerLayout {
    /// Space between a thumbnail and the text next to it.
    static let rowSpacing: CGFloat = CarbonSpace.s12
    /// Space between the lines of text in a row.
    static let rowTextSpacing: CGFloat = CarbonSpace.s4
    /// The corner radius of every preview thumbnail.
    static let thumbnailCornerRadius: CGFloat = CarbonDensity.Touch.r

    /// A result's thumbnail in the list and in the strip; the decoded long edge is `resultRowMaxPixel` / `resultStripMaxPixel`.
    static let resultThumbnail = CGSize(width: 96, height: 72)
    static let resultRowMaxPixel = 300
    static let resultStripMaxPixel = 240

    /// A project's thumbnail in the project list.
    static let projectThumbnail = CGSize(width: 84, height: 63)
    static let projectMaxPixel = 240
}
