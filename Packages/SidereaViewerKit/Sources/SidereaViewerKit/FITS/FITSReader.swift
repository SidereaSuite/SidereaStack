import Foundation

/// Reads the primary HDU of a FITS file: BITPIX 8/16/32/−32/−64, NAXIS 2, or NAXIS 3 with 1 or 3 planes.
///
/// Integer data is scaled with BSCALE/BZERO and normalized by the unsigned range of its type
/// (16 bit → ÷ 65535), so frames from the same camera stay comparable for stacking.
/// Float data is passed through unchanged. FITS stores the bottom row first, so rows are flipped into
/// ImageBuffer's top-down order — unless `ROWORDER = 'TOP-DOWN'` says the capture program already wrote them
/// top row first, as several capture programs do. Capture keywords end up in `ImageBuffer.metadata` (see `FITSHeader`).
public struct FITSReader: Sendable {
    static let blockSize = 2880
    static let cardSize = 80
    /// A header without an END card stops here (1000 blocks, 36000 cards), not at the end of a hostile file.
    static let maximumHeaderBytes = 1000 * blockSize

    public init() {}

    public func read(from url: URL) throws -> ImageBuffer {
        try decode([UInt8](Data(contentsOf: url)))
    }

    /// Size and metadata of a file, read from the header alone — no pixel data is touched.
    public func readInfo(from url: URL) throws -> FITSImageInfo {
        let handle = try FileHandle(forReadingFrom: url)
        defer { try? handle.close() }
        let layout = try Layout(parsing: try readHeaderBytes(from: handle))
        return FITSImageInfo(
            width: layout.width, height: layout.height, channelCount: layout.planes, metadata: layout.metadata
        )
    }

    /// Throws `ImageFileError.corruptFile` if the file is shorter than its header says — a cheap check (header and
    /// file size only) that lets block-wise readers drop a cut-off frame up front instead of failing in `readRows`.
    public func validateDataSection(of url: URL) throws {
        let handle = try FileHandle(forReadingFrom: url)
        defer { try? handle.close() }
        let headerBytes = try readHeaderBytes(from: handle)
        let layout = try Layout(parsing: headerBytes)
        guard try handle.seekToEnd() >= UInt64(headerBytes.count + layout.dataByteCount) else {
            throw ImageFileError.corruptFile(DualText { NSLocalizedString("Data section is truncated", bundle: .module.resolving($0), comment: "Error detail") })
        }
    }

    /// Reads only buffer rows `rows` (top-down, as in `ImageBuffer`) of every plane, normalized exactly like
    /// `read`. The result is `rows.count` high and carries the file's metadata. Block-wise stacking uses this
    /// to hold a slice of every frame instead of whole frames.
    public func readRows(_ rows: Range<Int>, from url: URL) throws -> ImageBuffer {
        // `FileHandle.read(upToCount:)` hands back autoreleased `Data`. Without a pool of its own, every slice read inside
        // a long integration stays alive until the whole task ends: ~1 MB × thousands of reads, tens of GB for a big tile.
        #if canImport(ObjectiveC)
        try autoreleasepool { try readRowsUnpooled(rows, from: url) }
        #else
        try readRowsUnpooled(rows, from: url)
        #endif
    }

    private func readRowsUnpooled(_ rows: Range<Int>, from url: URL) throws -> ImageBuffer {
        let handle = try FileHandle(forReadingFrom: url)
        defer { try? handle.close() }
        let headerBytes = try readHeaderBytes(from: handle)
        let layout = try Layout(parsing: headerBytes)
        guard rows.lowerBound >= 0, rows.upperBound <= layout.height, !rows.isEmpty else {
            throw ImageFileError.corruptFile(DualText { NSLocalizedString("Requested rows are outside the image", bundle: .module.resolving($0), comment: "Error detail") })
        }

        // Bottom-up files keep the buffer's top rows at the end of each plane, but a range of rows stays contiguous.
        let fileRows = layout.fileRows(for: rows)
        let rowBytes = layout.width * layout.bytesPerValue
        // The header decides the allocation below: the bytes of the requested rows must lie in the file (rows of a truncated file that are
        // still complete can be read).
        let lastByte = headerBytes.count + ((layout.planes - 1) * layout.height + fileRows.upperBound) * rowBytes
        guard try handle.seekToEnd() >= UInt64(lastByte) else {
            throw ImageFileError.corruptFile(NSLocalizedString("Data section is truncated", bundle: .module, comment: "Error detail"))
        }
        var pixels = [Float](repeating: 0, count: layout.width * rows.count * layout.planes)
        for plane in 0..<layout.planes {
            let offset = headerBytes.count + (plane * layout.height + fileRows.lowerBound) * rowBytes
            try handle.seek(toOffset: UInt64(offset))
            let length = fileRows.count * rowBytes
            guard let chunk = try handle.read(upToCount: length), chunk.count == length else {
                throw ImageFileError.corruptFile(DualText { NSLocalizedString("Data section is truncated", bundle: .module.resolving($0), comment: "Error detail") })
            }
            layout.convertPlane(
                [UInt8](chunk), at: 0, rows: rows, plane: plane, into: &pixels
            )
        }
        return ImageBuffer(width: layout.width, height: rows.count, channelCount: layout.planes, pixels: pixels, metadata: layout.metadata)
    }

    func decode(_ bytes: [UInt8]) throws -> ImageBuffer {
        let layout = try Layout(parsing: bytes)
        let planeBytes = layout.dataByteCount / layout.planes
        guard layout.dataByteCount <= bytes.count - layout.dataOffset else {
            throw ImageFileError.corruptFile(DualText { NSLocalizedString("Data section is truncated", bundle: .module.resolving($0), comment: "Error detail") })
        }
        var pixels = [Float](repeating: 0, count: layout.width * layout.height * layout.planes)
        for plane in 0..<layout.planes {
            layout.convertPlane(bytes, at: layout.dataOffset + plane * planeBytes, rows: 0..<layout.height, plane: plane, into: &pixels)
        }
        return ImageBuffer(width: layout.width, height: layout.height, channelCount: layout.planes, pixels: pixels, metadata: layout.metadata)
    }

    /// Reads header blocks until the one that holds the END card; the data section starts right after them.
    func readHeaderBytes(from handle: FileHandle) throws -> [UInt8] {
        var bytes: [UInt8] = []
        while let block = try handle.read(upToCount: Self.blockSize), block.count == Self.blockSize {
            guard bytes.count < Self.maximumHeaderBytes else {
                throw ImageFileError.corruptFile(NSLocalizedString("FITS header is too long", bundle: .module, comment: "Error detail"))
            }
            bytes += block
            for cardStart in stride(from: 0, to: Self.blockSize, by: Self.cardSize)
            where block[block.startIndex + cardStart..<block.startIndex + cardStart + 3].elementsEqual("END".utf8)
                && (block[block.startIndex + cardStart + 3] == 0x20) {
                return bytes
            }
        }
        throw ImageFileError.corruptFile(DualText { NSLocalizedString("FITS header has no END card", bundle: .module.resolving($0), comment: "Error detail") })
    }

    /// Everything the header says about the data layout, parsed once and shared by whole-file and row-range reads.
    private struct Layout {
        let width: Int
        let height: Int
        let planes: Int
        let bytesPerValue: Int
        /// Bytes of the whole data section (all planes).
        let dataByteCount: Int
        let dataOffset: Int
        let bitpix: Int
        let bscale: Double
        let bzero: Double
        let normalization: Double
        let isTopDown: Bool
        let metadata: ImageMetadata

        init(parsing bytes: [UInt8]) throws {
            let (header, dataOffset) = try FITSReader.parseHeader(bytes)
            guard let bitpix = header["BITPIX"].flatMap({ Int($0) }),
                  let naxis = header["NAXIS"].flatMap({ Int($0) }),
                  let width = header["NAXIS1"].flatMap({ Int($0) }),
                  let height = header["NAXIS2"].flatMap({ Int($0) })
            else {
                throw ImageFileError.corruptFile(DualText { NSLocalizedString("Missing BITPIX or NAXIS keywords", bundle: .module.resolving($0), comment: "Error detail") })
            }
            let planes = naxis == 3 ? header["NAXIS3"].flatMap({ Int($0) }) ?? 0 : 1
            guard naxis == 2 || naxis == 3, planes == 1 || planes == 3, width > 0, height > 0 else {
                throw ImageFileError.unsupportedFormat(
                    DualText { String(format: NSLocalizedString("FITS with NAXIS=%lld and %lld planes", bundle: .module.resolving($0), comment: "Error detail"), naxis, planes) }
                )
            }
            switch bitpix {
            case 8: normalization = Double(UInt8.max)
            case 16: normalization = Double(UInt16.max)
            case 32: normalization = Double(UInt32.max)
            case -32, -64: normalization = 1
            default:
                throw ImageFileError.unsupportedFormat(
                    DualText { String(format: NSLocalizedString("FITS with BITPIX=%lld", bundle: .module.resolving($0), comment: "Error detail"), bitpix) }
                )
            }
            // NAXIS values come from the file: a hostile header must not trap the multiplication below.
            let bytesPerValue = abs(bitpix) / 8
            let (pixelsPerPlane, planeOverflow) = width.multipliedReportingOverflow(by: height)
            let (sampleCount, sampleOverflow) = pixelsPerPlane.multipliedReportingOverflow(by: planes)
            let (dataByteCount, byteOverflow) = sampleCount.multipliedReportingOverflow(by: bytesPerValue)
            let (_, endOverflow) = dataOffset.addingReportingOverflow(dataByteCount)
            guard !planeOverflow, !sampleOverflow, !byteOverflow, !endOverflow else {
                throw ImageFileError.corruptFile(NSLocalizedString("FITS image geometry is invalid", bundle: .module, comment: "Error detail"))
            }
            self.dataByteCount = dataByteCount
            self.width = width
            self.height = height
            self.planes = planes
            self.bitpix = bitpix
            self.bytesPerValue = bytesPerValue
            self.dataOffset = dataOffset
            self.bscale = header["BSCALE"].flatMap({ Double($0) }) ?? 1
            self.bzero = header["BZERO"].flatMap({ Double($0) }) ?? 0
            self.isTopDown = header["ROWORDER"].map(FITSHeader.string(fromRaw:))?.uppercased() == "TOP-DOWN"
            self.metadata = FITSHeader.metadata(
                from: header, fileRowOfTopRow: isTopDown ? 0 : height - 1, imageHeight: height, wcsRowsRunUp: !isTopDown
            )
        }

        /// The rows of one file plane that hold buffer rows `rows`.
        func fileRows(for rows: Range<Int>) -> Range<Int> {
            isTopDown ? rows : (height - rows.upperBound)..<(height - rows.lowerBound)
        }

        /// Converts the file rows behind buffer rows `rows` of one plane, stored from `offset` in `bytes`,
        /// into `pixels` (planar, `rows.count` high), flipping bottom-up files.
        func convertPlane(_ bytes: [UInt8], at offset: Int, rows: Range<Int>, plane: Int, into pixels: inout [Float]) {
            let readRaw: (Int) -> Double
            switch bitpix {
            case 8: readRaw = { Double(bytes[$0]) }
            case 16: readRaw = { Double(Int16(bitPattern: FITSReader.bigEndian16(bytes, $0))) }
            case 32: readRaw = { Double(Int32(bitPattern: FITSReader.bigEndian32(bytes, $0))) }
            case -32: readRaw = { Double(Float(bitPattern: FITSReader.bigEndian32(bytes, $0))) }
            default: readRaw = { Double(bitPattern: FITSReader.bigEndian64(bytes, $0)) }
            }
            let fileRows = fileRows(for: rows)
            let planeStart = plane * width * rows.count
            for fileRow in fileRows {
                let bufferRow = isTopDown ? fileRow : height - 1 - fileRow
                let target = planeStart + (bufferRow - rows.lowerBound) * width
                let source = offset + (fileRow - fileRows.lowerBound) * width * bytesPerValue
                for column in 0..<width {
                    pixels[target + column] = Float((readRaw(source + column * bytesPerValue) * bscale + bzero) / normalization)
                }
            }
        }
    }

    /// Returns the header keywords with their raw values (comments stripped, strings still quoted)
    /// and the offset of the data section.
    private static func parseHeader(_ bytes: [UInt8]) throws -> ([String: String], Int) {
        var header: [String: String] = [:]
        var offset = 0
        while offset + blockSize <= bytes.count {
            for cardStart in stride(from: offset, to: offset + blockSize, by: cardSize) {
                let card = String(decoding: bytes[cardStart..<(cardStart + cardSize)], as: UTF8.self)
                let keyword = card.prefix(8).trimmingCharacters(in: .whitespaces)
                if keyword == "END" {
                    return (header, offset + blockSize)
                }
                guard card.dropFirst(8).hasPrefix("= ") else { continue }
                header[keyword] = FITSHeader.rawValue(inValueField: card.dropFirst(10))
            }
            offset += blockSize
        }
        throw ImageFileError.corruptFile(DualText { NSLocalizedString("FITS header has no END card", bundle: .module.resolving($0), comment: "Error detail") })
    }

    private static func bigEndian16(_ bytes: [UInt8], _ offset: Int) -> UInt16 {
        UInt16(bytes[offset]) << 8 | UInt16(bytes[offset + 1])
    }

    private static func bigEndian32(_ bytes: [UInt8], _ offset: Int) -> UInt32 {
        (0..<4).reduce(UInt32(0)) { $0 << 8 | UInt32(bytes[offset + $1]) }
    }

    private static func bigEndian64(_ bytes: [UInt8], _ offset: Int) -> UInt64 {
        (0..<8).reduce(UInt64(0)) { $0 << 8 | UInt64(bytes[offset + $1]) }
    }
}

/// What the header of a FITS file says about its image, see `FITSReader.readInfo`.
public struct FITSImageInfo: Sendable, Equatable {
    public let width: Int
    public let height: Int
    public let channelCount: Int
    public let metadata: ImageMetadata

    public init(width: Int, height: Int, channelCount: Int, metadata: ImageMetadata) {
        self.width = width
        self.height = height
        self.channelCount = channelCount
        self.metadata = metadata
    }
}
