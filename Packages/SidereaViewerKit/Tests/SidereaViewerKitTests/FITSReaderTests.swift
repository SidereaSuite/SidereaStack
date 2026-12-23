import Foundation
import Testing
@testable import SidereaViewerKit

/// Builds a minimal FITS file: header cards padded to 80 bytes and 2880-byte blocks, big-endian data.
private func makeFITS(cards: [String], data: [UInt8]) -> [UInt8] {
    var header = (cards + ["END"]).flatMap { Array($0.padding(toLength: 80, withPad: " ", startingAt: 0).utf8) }
    header += [UInt8](repeating: 0x20, count: (2880 - header.count % 2880) % 2880)
    let padding = [UInt8](repeating: 0, count: (2880 - data.count % 2880) % 2880)
    return header + data + padding
}

private func card(_ keyword: String, _ value: String) -> String {
    keyword.padding(toLength: 8, withPad: " ", startingAt: 0) + "= " + value
}

/// Decodes a 2-pixel-wide 8-bit mono file with `height` rows (all zero) and the given extra header cards.
private func decodeMetadata(_ extra: [String], height: Int = 1) throws -> ImageMetadata {
    let fits = makeFITS(
        cards: [card("SIMPLE", "T"), card("BITPIX", "8"), card("NAXIS", "2"), card("NAXIS1", "2"),
                card("NAXIS2", "\(height)")] + extra,
        data: [UInt8](repeating: 0, count: 2 * height)
    )
    return try FITSReader().decode(fits).metadata
}

struct FITSReaderTests {
    @Test func normalizesUnsigned16BitAndFlipsRows() throws {
        // Unsigned 16-bit is stored as signed with BZERO 32768. File order is bottom row first.
        let stored: [Int16] = [-32768, 32767, 0, -32768]   // physical: 0, 65535 | 32768, 0
        let data = stored.flatMap { value -> [UInt8] in
            let bits = UInt16(bitPattern: value)
            return [UInt8(bits >> 8), UInt8(bits & 0xFF)]
        }
        let fits = makeFITS(
            cards: [card("SIMPLE", "T"), card("BITPIX", "16"), card("NAXIS", "2"),
                    card("NAXIS1", "2"), card("NAXIS2", "2"), card("BZERO", "32768 / unsigned")],
            data: data
        )

        let image = try FITSReader().decode(fits)

        #expect(image.width == 2 && image.height == 2 && image.channelCount == 1)
        #expect(abs(image.pixels[0] - 32768.0 / 65535.0) < 1e-6)   // top row = last row in file
        #expect(image.pixels[1] == 0)
        #expect(image.pixels[2] == 0)
        #expect(image.pixels[3] == 1)
    }

    @Test func passesFloatDataThrough() throws {
        let values: [Float] = [0.125, 2.5]
        let data = values.flatMap { value -> [UInt8] in
            let bits = value.bitPattern
            return [24, 16, 8, 0].map { UInt8((bits >> $0) & 0xFF) }
        }
        let fits = makeFITS(
            cards: [card("SIMPLE", "T"), card("BITPIX", "-32"), card("NAXIS", "2"),
                    card("NAXIS1", "2"), card("NAXIS2", "1")],
            data: data
        )

        #expect(try FITSReader().decode(fits).pixels == [0.125, 2.5])
    }

    @Test func readsCaptureMetadataAndMovesBayerPatternWithTheRowFlip() throws {
        // Two rows, bottom-up: after the flip the top-left pixel sits in the file's second row, so RGGB → GBRG.
        let fits = makeFITS(
            cards: [card("SIMPLE", "T"), card("BITPIX", "8"), card("NAXIS", "2"), card("NAXIS1", "2"), card("NAXIS2", "2"),
                    card("BAYERPAT", "'RGGB    '"), card("IMAGETYP", "'Light Frame' / capture program"), card("EXPTIME", "120."),
                    card("FILTER", "'L/Pro'"), card("TELESCOP", "'M 42'")],
            data: [0, 0, 0, 0]
        )

        let metadata = try FITSReader().decode(fits).metadata

        #expect(metadata.bayerPattern == .gbrg)
        #expect(metadata.frameType == .light)
        #expect(metadata.exposureTime == 120)
        #expect(metadata.filter == "L/Pro")
        #expect(metadata.headerCards == ["TELESCOP": "'M 42'"])
    }

    @Test func keepsRowsAndBayerPatternForTopDownFiles() throws {
        let fits = makeFITS(
            cards: [card("SIMPLE", "T"), card("BITPIX", "8"), card("NAXIS", "2"), card("NAXIS1", "1"), card("NAXIS2", "2"),
                    card("ROWORDER", "'TOP-DOWN'"), card("BAYERPAT", "'RGGB'")],
            data: [0, 255]
        )

        let image = try FITSReader().decode(fits)

        #expect(image.pixels == [0, 1])
        #expect(image.metadata.bayerPattern == .rggb)
    }

    // The cell at the file position (XBAYROFF, YBAYROFF) starts as RGGB = [R G / G B]. An odd X offset swaps the
    // columns, an odd Y offset the rows. A bottom-up file also moves its top row to the file's last row
    // (height − 1), which adds that many rows to the Y shift.
    @Test(arguments: [
        // (ROWORDER, height, XBAYROFF, YBAYROFF, expected)
        ("TOP-DOWN", 2, 1, 0, BayerPattern.grbg),   // [G R / B G]
        ("TOP-DOWN", 2, 0, 1, .gbrg),               // [G B / R G]
        ("TOP-DOWN", 2, 1, 1, .bggr),               // [B G / G R]
        ("TOP-DOWN", 2, 2, 4, .rggb),               // even offsets change nothing
        ("TOP-DOWN", 2, 3, 0, .grbg),               // 3 is odd
        ("BOTTOM-UP", 2, 1, 0, .bggr),              // x odd + top row is file row 1
        ("BOTTOM-UP", 2, 0, 1, .rggb),              // y 1 + 1 = 2, even
        ("BOTTOM-UP", 2, 1, 1, .grbg),              // x odd, y 2 even
        ("BOTTOM-UP", 3, 0, 1, .gbrg),              // top row is file row 2 (even), only the offset counts
        ("BOTTOM-UP", 3, 1, 0, .grbg),
    ])
    func appliesBayerOffsetsRelativeToTheFile(rowOrder: String, height: Int, x: Int, y: Int, expected: BayerPattern) throws {
        let metadata = try decodeMetadata(
            [card("ROWORDER", "'\(rowOrder)'"), card("BAYERPAT", "'RGGB'"),
             card("XBAYROFF", "\(x)"), card("YBAYROFF", "\(y)")],
            height: height
        )

        #expect(metadata.bayerPattern == expected)
    }

    // A broken header must not crash the reader: an offset that is not a finite, integral number of sane size
    // leaves the pattern unset, so BAYERPAT and both offsets stay behind as raw cards.
    @Test(arguments: ["XBAYROFF", "YBAYROFF"], ["nan", "inf", "1e30", "-1e30", "1.5"])
    func keepsBayerCardsRawWhenAnOffsetIsNotAUsableInteger(keyword: String, value: String) throws {
        let other = keyword == "XBAYROFF" ? "YBAYROFF" : "XBAYROFF"
        let metadata = try decodeMetadata([card("BAYERPAT", "'RGGB'"), card(keyword, value), card(other, "1")], height: 2)

        #expect(metadata.bayerPattern == nil)
        #expect(metadata.headerCards == ["BAYERPAT": "'RGGB'", keyword: value, other: "1"])
    }

    @Test(arguments: [
        // (cards, expected exposure) — EXPTIME wins, EXPOSURE is the fallback.
        ([card("EXPOSURE", "30.5")], 30.5 as Double),
        ([card("EXPTIME", "10"), card("EXPOSURE", "30")], 10.0),
        ([card("EXPOSURE", "30 / seconds")], 30.0),
        ([card("EXPTIME", "120. / s")], 120.0),
    ] as [([String], Double)])
    func readsExposureFromExptimeOrExposure(cards: [String], expected: Double) throws {
        #expect(try decodeMetadata(cards).exposureTime == expected)
    }

    @Test func readsFrametypWhenImagetypIsMissing() throws {
        #expect(try decodeMetadata([card("FRAMETYP", "'Dark Frame'")]).frameType == .dark)
        // IMAGETYP wins when both are present.
        #expect(try decodeMetadata([card("IMAGETYP", "'Flat'"), card("FRAMETYP", "'Dark'")]).frameType == .flat)
    }

    @Test func ignoresCommentsAfterValues() throws {
        let metadata = try decodeMetadata([
            card("GAIN", "100 / e-/ADU"), card("CCD-TEMP", "-10.5 / degC"),
            card("DATE-OBS", "'2026-10-24T21:13:05' / UTC"), card("FILTER", "'L/Pro'   / luminance"),
        ])

        #expect(metadata.gain == 100)
        #expect(metadata.sensorTemperature == -10.5)
        #expect(metadata.dateObs == "2026-10-24T21:13:05")
        #expect(metadata.filter == "L/Pro")
    }

    @Test func readsTheGainSettingElectronGainAndIsoAsFieldsOfTheirOwn() throws {
        let metadata = try decodeMetadata([card("GAIN", "120"), card("EGAIN", "0.25 / e-/ADU"), card("ISOSPEED", "800")])

        #expect(metadata.gain == 120)
        #expect(metadata.electronGain == 0.25)
        #expect(metadata.iso == 800)
        // The typed fields hold the values, so they are no raw cards.
        #expect(metadata.headerCards["GAIN"] == nil && metadata.headerCards["EGAIN"] == nil && metadata.headerCards["ISOSPEED"] == nil)
    }

    @Test(arguments: [
        card("IMAGETYP", "'Snapshot'"), card("FRAMETYP", "'Preview'"), card("GAIN", "'high'"), card("GAIN", "n/a"),
        card("CCD-TEMP", "'cold'"), card("EXPTIME", "'long'"), card("EXPOSURE", "unknown"), card("BAYERPAT", "'XTRANS  '"),
    ])
    func leavesTypedFieldsNilForUnreadableValues(cardText: String) throws {
        let metadata = try decodeMetadata([cardText])

        #expect(metadata.bayerPattern == nil)
        #expect(metadata.exposureTime == nil)
        #expect(metadata.frameType == nil)
        #expect(metadata.gain == nil)
        #expect(metadata.sensorTemperature == nil)
    }

    @Test(arguments: [
        // (text of the value field, expected string value)
        ("'O''Brien'          ", "O'Brien"),
        ("'a/b' / comment", "a/b"),
        ("'it''s / here' / c", "it's / here"),
        ("'L'      / filter", "L"),
        ("'unterminated     ", "unterminated"),
        ("'unterminated / x  ", "unterminated / x"),
        ("  12.5 / comment", "12.5"),
    ])
    func parsesStringAndNumberValueFields(field: String, expected: String) {
        let raw = FITSHeader.rawValue(inValueField: Substring(field))

        #expect(FITSHeader.string(fromRaw: raw) == expected)
    }

    @Test func rejectsHeaderWithoutEnd() {
        let block = [UInt8](repeating: 0x20, count: 2880)
        #expect(throws: ImageFileError.corruptFile("FITS header has no END card")) {
            try FITSReader().decode(block)
        }
    }
}

struct FITSRowReadingTests {
    @Test func readRowsMatchesTheSameRowsOfAFullRead() throws {
        let directory = FileManager.default.temporaryDirectory.appending(path: "SidereaTests-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: directory) }
        let width = 3, height = 5
        let pixels = (0..<(width * height * 3)).map { Float($0) / 50 }
        let url = directory.appending(path: "rgb.fits")
        try FITSWriter().write(ImageBuffer(width: width, height: height, channelCount: 3, pixels: pixels), to: url)

        let full = try FITSReader().read(from: url)
        let slice = try FITSReader().readRows(1..<3, from: url)

        #expect(slice.width == width && slice.height == 2 && slice.channelCount == 3)
        for channel in 0..<3 {
            let expected = full.pixels[(channel * height + 1) * width..<(channel * height + 3) * width]
            let actual = slice.pixels[channel * 2 * width..<(channel + 1) * 2 * width]
            #expect(Array(actual) == Array(expected))
        }
        #expect(slice.metadata == full.metadata)

        let info = try FITSReader().readInfo(from: url)
        #expect(info == FITSImageInfo(width: width, height: height, channelCount: 3, metadata: full.metadata))
    }

    #if canImport(Darwin)
    /// The integration reads thousands of row slices in one go; `FileHandle.read` returns autoreleased `Data`, which
    /// piled up to tens of GB for a tile of ~100 frames because nothing drained it until the task ended.
    @Test func manyRowReadsDoNotPileUpMemory() throws {
        let directory = FileManager.default.temporaryDirectory.appending(path: "SidereaTests-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: directory) }
        let width = 1000, height = 500   // 2 MB of pixels
        let url = directory.appending(path: "big.fits")
        try FITSWriter().write(
            ImageBuffer(width: width, height: height, channelCount: 1, pixels: [Float](repeating: 0.5, count: width * height)), to: url
        )

        // A failing task_info fails the test: a footprint that reads 0 would make the assertion below pass without measuring anything.
        func footprintMB() throws -> Int {
            var info = task_vm_info_data_t()
            var count = mach_msg_type_number_t(MemoryLayout<task_vm_info_data_t>.size / MemoryLayout<integer_t>.size)
            let result = withUnsafeMutablePointer(to: &info) {
                $0.withMemoryRebound(to: integer_t.self, capacity: Int(count)) {
                    task_info(mach_task_self_, task_flavor_t(TASK_VM_INFO), $0, &count)
                }
            }
            try #require(result == KERN_SUCCESS, "task_info(TASK_VM_INFO) failed with \(result), the footprint cannot be measured")
            return Int(info.phys_footprint / 1_048_576)
        }

        // The footprint is the whole process's, so a suite running in parallel can add memory in the middle of a round. Pile-up is not
        // noise: undrained `Data` stays until the task ends, so it adds ~240 MB in every round, while another suite's allocations come and
        // go. A round that stays under the limit ends the test; one that does not is repeated (three rounds at most), so an unrelated
        // peak has to hit every round to fail it and a real leak fails all of them.
        var growths: [Int] = []
        for _ in 0..<3 {
            let before = try footprintMB()
            for _ in 0..<120 { _ = try FITSReader().readRows(0..<height, from: url) }
            growths.append(try footprintMB() - before)
            if growths[growths.count - 1] < 100 { break }
        }
        // Not drained: 120 reads × 2 MB of `Data` alone would be 240 MB per round.
        let smallest = try #require(growths.min())
        #expect(smallest < 100, "footprint growth per round of 120 reads (MB): \(growths)")
    }
    #endif

    // MARK: Hand-built files

    private static let width = 3
    private static let height = 6   // even, so the Bayer shift of a bottom-up file is odd

    /// The value of the image at (plane, buffer row, column) — small integers, distinct per position.
    private static func logicalValue(plane: Int, row: Int, column: Int) -> Int { plane * 100 + row * 10 + column }

    /// Hand-built file whose buffer (top-down) pixel at (plane, row, column) holds `logicalValue`. `scaled` stores
    /// 16-bit integers with BSCALE 2 / BZERO 100, otherwise 32-bit floats of value/100. Bottom-up files carry the
    /// rows in reverse order; `extraCards` and `dropLastRowBytes` shape header and data section.
    private static func makeFile(
        topDown: Bool, channels: Int, scaled: Bool, extraCards: [String] = [], dropLastRowBytes: Bool = false
    ) -> [UInt8] {
        var cards = [card("SIMPLE", "T"), card("BITPIX", scaled ? "16" : "-32"), card("NAXIS", channels == 3 ? "3" : "2"),
                     card("NAXIS1", "\(width)"), card("NAXIS2", "\(height)")]
        if channels == 3 { cards.append(card("NAXIS3", "3")) }
        if scaled { cards += [card("BSCALE", "2"), card("BZERO", "100")] }
        if topDown { cards.append(card("ROWORDER", "'TOP-DOWN'")) }
        var data: [UInt8] = []
        for plane in 0..<channels {
            for fileRow in 0..<height {
                let row = topDown ? fileRow : height - 1 - fileRow
                for column in 0..<width {
                    let value = logicalValue(plane: plane, row: row, column: column)
                    let bits: [UInt8] = scaled
                        ? [UInt8(value >> 8), UInt8(value & 0xFF)]
                        : [24, 16, 8, 0].map { UInt8((Float(value) / 100).bitPattern >> $0 & 0xFF) }
                    data += bits
                }
            }
        }
        if dropLastRowBytes { data.removeLast(width * (scaled ? 2 : 4)) }
        let file = makeFITS(cards: cards + extraCards, data: data)
        // makeFITS pads the data section to a full block; cut that padding so a missing row is really missing.
        return dropLastRowBytes ? Array(file.prefix(2880 + data.count)) : file   // the header fits one block
    }

    private static func expectedValue(plane: Int, row: Int, column: Int, scaled: Bool) -> Float {
        let value = Double(logicalValue(plane: plane, row: row, column: column))
        return scaled ? Float((value * 2 + 100) / 65535) : Float(Float(value) / 100)
    }

    private func write(_ bytes: [UInt8], named name: String = "frame.fits") throws -> (url: URL, cleanup: URL) {
        let directory = FileManager.default.temporaryDirectory.appending(path: "SidereaTests-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        let url = directory.appending(path: name)
        try Data(bytes).write(to: url)
        return (url, directory)
    }

    private static func isCorruptFile(_ error: any Error) -> Bool {
        if case ImageFileError.corruptFile = error { true } else { false }
    }

    @Test(arguments: [
        // (top-down, channels, 16-bit with BSCALE/BZERO)
        (true, 1, false), (true, 3, false), (false, 1, false), (false, 3, false),
        (true, 1, true), (true, 3, true), (false, 1, true), (false, 3, true),
    ] as [(Bool, Int, Bool)])
    func readsRowRangesInBothRowOrdersMonoAndRGB(topDown: Bool, channels: Int, scaled: Bool) throws {
        let (url, directory) = try write(Self.makeFile(topDown: topDown, channels: channels, scaled: scaled))
        defer { try? FileManager.default.removeItem(at: directory) }
        let full = try FITSReader().read(from: url)

        // Both edges (0..<n and (h−n)..<h), a range inside, and the whole image.
        for rows in [0..<2, 1..<4, 4..<6, 0..<6] {
            let slice = try FITSReader().readRows(rows, from: url)
            #expect(slice.width == Self.width && slice.height == rows.count && slice.channelCount == channels)
            for plane in 0..<channels {
                for (sliceRow, row) in rows.enumerated() {
                    for column in 0..<Self.width {
                        let expected = Self.expectedValue(plane: plane, row: row, column: column, scaled: scaled)
                        let actual = slice.pixels[(plane * rows.count + sliceRow) * Self.width + column]
                        #expect(abs(actual - expected) < 1e-6)
                        #expect(actual == full.pixels[(plane * Self.height + row) * Self.width + column])
                    }
                }
            }
        }
    }

    @Test(arguments: [0..<0, -1..<2, 3..<9] as [Range<Int>])
    func readRowsRejectsEmptyAndOutOfBoundsRanges(rows: Range<Int>) throws {
        let (url, directory) = try write(Self.makeFile(topDown: false, channels: 1, scaled: false))
        defer { try? FileManager.default.removeItem(at: directory) }

        #expect { try FITSReader().readRows(rows, from: url) } throws: { Self.isCorruptFile($0) }
    }

    @Test func readRowsThrowsWhenTheDataSectionIsTruncated() throws {
        // The last file row is missing: in a bottom-up file that is buffer row 0, in a top-down file row 5.
        let bottomUp = try write(Self.makeFile(topDown: false, channels: 1, scaled: true, dropLastRowBytes: true))
        let topDown = try write(Self.makeFile(topDown: true, channels: 1, scaled: true, dropLastRowBytes: true))
        defer {
            try? FileManager.default.removeItem(at: bottomUp.cleanup)
            try? FileManager.default.removeItem(at: topDown.cleanup)
        }

        #expect { try FITSReader().readRows(0..<2, from: bottomUp.url) } throws: { Self.isCorruptFile($0) }
        #expect { try FITSReader().readRows(4..<6, from: topDown.url) } throws: { Self.isCorruptFile($0) }
        // Rows that are still complete can be read.
        #expect(try FITSReader().readRows(0..<2, from: topDown.url).height == 2)
        #expect(try FITSReader().readRows(2..<6, from: bottomUp.url).height == 4)
    }

    @Test func validateDataSectionThrowsOnlyForATruncatedFile() throws {
        let complete = try write(Self.makeFile(topDown: false, channels: 3, scaled: true))
        let truncated = try write(Self.makeFile(topDown: false, channels: 3, scaled: true, dropLastRowBytes: true))
        defer {
            try? FileManager.default.removeItem(at: complete.cleanup)
            try? FileManager.default.removeItem(at: truncated.cleanup)
        }

        try FITSReader().validateDataSection(of: complete.url)
        #expect { try FITSReader().validateDataSection(of: truncated.url) } throws: { Self.isCorruptFile($0) }
    }

    @Test func headerReadingThrowsWithoutAnEndCard() throws {
        var header = [card("SIMPLE", "T"), card("BITPIX", "8"), card("NAXIS", "2"), card("NAXIS1", "2"), card("NAXIS2", "2")]
            .flatMap { Array($0.padding(toLength: 80, withPad: " ", startingAt: 0).utf8) }
        header += [UInt8](repeating: 0x20, count: 2880 - header.count)
        let (url, directory) = try write(header + [0, 1, 2, 3])
        defer { try? FileManager.default.removeItem(at: directory) }

        #expect { try FITSReader().readInfo(from: url) } throws: { Self.isCorruptFile($0) }
        #expect { try FITSReader().readRows(0..<1, from: url) } throws: { Self.isCorruptFile($0) }
    }

    @Test(arguments: [
        // (top-down, YBAYROFF, expected pattern) — the pattern is relative to the buffer's top-left pixel.
        (true, 1, BayerPattern.gbrg),
        (false, 0, .gbrg),   // top row is file row 5 (odd)
        (false, 1, .rggb),
    ] as [(Bool, Int, BayerPattern)])
    func sliceMetadataMatchesAFullReadIncludingTheBayerPattern(topDown: Bool, yOffset: Int, expected: BayerPattern) throws {
        let extra = [card("BAYERPAT", "'RGGB'"), card("XBAYROFF", "0"), card("YBAYROFF", "\(yOffset)"),
                     card("EXPTIME", "30"), card("TELESCOP", "'M 42'")]
        let (url, directory) = try write(Self.makeFile(topDown: topDown, channels: 1, scaled: false, extraCards: extra))
        defer { try? FileManager.default.removeItem(at: directory) }
        let full = try FITSReader().read(from: url)

        // Odd and even start rows alike: the slice keeps the whole image's metadata.
        for rows in [0..<2, 1..<4, 4..<6] {
            let slice = try FITSReader().readRows(rows, from: url)
            #expect(slice.metadata == full.metadata)
            #expect(slice.metadata.bayerPattern == expected)
        }
        #expect(try FITSReader().readInfo(from: url).metadata == full.metadata)
    }
}
