extension ImageBuffer {
    /// The image prepared for a display surface, independent of the platform's image type:
    /// interleaved Float32 components, clamped to 0...1, NaN shown as 0. Mono has one component per pixel; RGB has four,
    /// the fourth set to 1 (opaque / skipped alpha). With a `stretch` (display only — export passes none)
    /// each value goes through its channel's transfer function; the image itself is not modified.
    ///
    /// macOS wraps the result in a CGImage (`SidereaIOApple`); a Windows UI can copy it into a bitmap.
    public func displayComponents(stretch: DisplayStretch? = nil) -> (components: [Float], componentsPerPixel: Int) {
        precondition(stretch == nil || stretch?.channels.count == channelCount, "Stretch must have one entry per channel")
        let componentsPerPixel = channelCount == 1 ? 1 : 4
        var components = [Float](repeating: 1, count: pixelsPerChannel * componentsPerPixel)
        for channel in 0..<channelCount {
            let base = channel * pixelsPerChannel
            if let curve = stretch?.channels[channel] {
                for index in 0..<pixelsPerChannel {
                    let value = pixels[base + index]
                    // NaN (no data, e.g. the uncovered border of an aligned stack) shows as black.
                    components[index * componentsPerPixel + channel] = value.isNaN ? 0 : curve.apply(value)
                }
            } else {
                for index in 0..<pixelsPerChannel {
                    let value = pixels[base + index]
                    components[index * componentsPerPixel + channel] = value.isNaN ? 0 : min(max(value, 0), 1)
                }
            }
        }
        return (components, componentsPerPixel)
    }
}
