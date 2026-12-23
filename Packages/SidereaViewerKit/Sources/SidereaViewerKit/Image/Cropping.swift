extension ImageBuffer {
    /// A copy of the `width` × `height` pixels whose top-left corner is at (`x`, `y`), in every channel; the rectangle must lie
    /// inside the image. A Bayer mosaic keeps its pattern, seen from the new top-left pixel (an odd `x` or `y` swaps the cell's
    /// columns or rows). The rest of the metadata is kept.
    public func cropped(x: Int, y: Int, width newWidth: Int, height newHeight: Int) -> ImageBuffer {
        precondition(x >= 0 && y >= 0 && newWidth > 0 && newHeight > 0 && x + newWidth <= width && y + newHeight <= height, "Crop rectangle must lie inside the image")
        var result = ImageBuffer(width: newWidth, height: newHeight, channelCount: channelCount, metadata: metadata)
        if let pattern = metadata.bayerPattern { result.metadata.bayerPattern = pattern.shifted(x: x, y: y) }
        // Unreadable WCS cards (another projection) cannot follow the crop and are dropped.
        if let wcs = metadata.wcs { result.metadata.wcs = wcs.cropped(x: x, y: y) } else { result.metadata.removeWorldCoordinates() }
        for channel in 0..<channelCount {
            let source = channel * pixelsPerChannel
            let target = channel * newWidth * newHeight
            for row in 0..<newHeight {
                let start = source + (y + row) * width + x
                result.pixels.replaceSubrange((target + row * newWidth)..<(target + (row + 1) * newWidth), with: pixels[start..<(start + newWidth)])
            }
        }
        return result
    }
}
