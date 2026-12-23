import Foundation

extension ImageBuffer {
    /// The image as 8-bit sRGB for a display surface: interleaved R, G, B, A with A = 255. Each value goes through the
    /// optional `stretch`, is clamped to 0...1 (NaN becomes 0) and sRGB-encoded, which is how the Mac canvas shows its
    /// linear-tagged float image, so both look the same. A mono image fills all three color bytes.
    ///
    /// Compared with `displayComponents` this needs one byte per component instead of four and no intermediate Float array,
    /// which is what a phone can afford for a large region.
    public func displayRGBA8(stretch: DisplayStretch? = nil) -> [UInt8] {
        precondition(stretch == nil || stretch?.channels.count == channelCount, "Stretch must have one entry per channel")
        var bytes = [UInt8](repeating: 255, count: pixelsPerChannel * 4)
        let table = Self.sRGBEncodingTable
        let last = Float(table.count - 1)
        for channel in 0..<channelCount {
            let base = channel * pixelsPerChannel
            let curve = stretch?.channels[channel]
            // A mono image writes channel 0 into all three color bytes.
            let targets = channelCount == 1 ? [0, 1, 2] : [channel]
            for index in 0..<pixelsPerChannel {
                let raw = pixels[base + index]
                var value: Float = 0
                if !raw.isNaN { value = curve.map { $0.apply(raw) } ?? min(max(raw, 0), 1) }
                let encoded = table[Int(value * last + 0.5)]
                for target in targets { bytes[index * 4 + target] = encoded }
            }
        }
        return bytes
    }

    /// sRGB encoding of 4096 evenly spaced linear values in 0...1, as bytes.
    private static let sRGBEncodingTable: [UInt8] = (0..<4096).map { step in
        let linear = Double(step) / 4095
        let encoded = linear <= 0.0031308 ? 12.92 * linear : 1.055 * Foundation.pow(linear, 1 / 2.4) - 0.055
        return UInt8((encoded * 255).rounded())
    }
}
