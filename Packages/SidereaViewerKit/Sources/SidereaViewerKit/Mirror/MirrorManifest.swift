import Foundation

// SIDEREA-138: `project.json`, the small file the Mac writes next to the mirrored results of a project (`iCloud Drive/Siderea/<project>/`)
// and the viewer app reads. It lives in SidereaIO so the viewer needs neither the stacking code nor LibRaw.

public struct MirrorManifest: Codable, Sendable, Equatable {
    /// The format version. A file with a higher one is refused rather than half read.
    public static let currentVersion = 1
    public static let fileName = "project.json"

    /// One mirrored result; the file names are relative to the project's folder.
    public struct Result: Codable, Sendable, Equatable, Identifiable {
        public var id: String { fileName }
        /// The FITS file, e.g. "NGC281-CL-20261020-221500Z.fits".
        public var fileName: String
        /// The preview JPEG (long edge 2048).
        public var previewFileName: String?
        /// The frame report as an HTML page; nil for a result of an older version that has no record.
        public var reportFileName: String?
        public var filter: String?
        /// What the viewer calls the entry instead of its file name; the current state of an open image carries the image's name.
        public var title: String?
        public var createdAt: Date?
        /// Size of the FITS file in bytes, which the viewer shows before it downloads the file.
        public var size: Int64?
        /// The lights that went into the stack and their exposure in seconds; nil for an export or a result of an older version.
        public var frameCount: Int?
        public var totalExposure: Double?
        /// The sessions (nights) of those lights in the order they were captured; nil like `frameCount`.
        public var sessions: [Session]?

        /// One session of a stack: its title is made on the Mac, in the app's language, so the viewer only shows it.
        public struct Session: Codable, Sendable, Equatable {
            public var title: String
            public var frameCount: Int
            /// Seconds.
            public var exposure: Double

            public init(title: String, frameCount: Int, exposure: Double) {
                self.title = title
                self.frameCount = frameCount
                self.exposure = exposure
            }
        }

        /// Whether the entry has a FITS file to open at full resolution; an export (`export-<name>.jpg`) is only its preview.
        public var hasFullFile: Bool { fileName.lowercased().hasSuffix(".fits") }

        public init(fileName: String, previewFileName: String? = nil, reportFileName: String? = nil, filter: String? = nil, title: String? = nil, createdAt: Date? = nil, size: Int64? = nil,
                    frameCount: Int? = nil, totalExposure: Double? = nil, sessions: [Session]? = nil) {
            self.fileName = fileName
            self.previewFileName = previewFileName
            self.reportFileName = reportFileName
            self.filter = filter
            self.title = title
            self.createdAt = createdAt
            self.size = size
            self.frameCount = frameCount
            self.totalExposure = totalExposure
            self.sessions = sessions
        }
    }

    /// The astrometrically annotated reference frame (an addition to SIDEREA-138): one finished JPEG with the sky overlay drawn into it, so the viewer needs
    /// neither catalogs nor geometry. An optional addition to version 1: an older viewer ignores the key, a manifest without it reads as before.
    public struct Field: Codable, Sendable, Equatable {
        /// The JPEG, relative to the project's folder (`MirrorManifest.fieldFileName`).
        public var fileName: String
        public var createdAt: Date?
        /// Size of the JPEG in bytes.
        public var size: Int64?
        /// What the picture was made from (reference frame, its solution, language, drawing version). The Mac renders again only when this
        /// changes; the viewer does not read it.
        public var source: String

        public init(fileName: String = MirrorManifest.fieldFileName, createdAt: Date? = nil, size: Int64? = nil, source: String) {
            self.fileName = fileName
            self.createdAt = createdAt
            self.size = size
            self.source = source
        }

        /// The entry as the viewer lists it: a preview-only result without a title (the viewer names it in its own language).
        public var result: Result {
            Result(fileName: fileName, previewFileName: fileName, createdAt: createdAt, size: size)
        }
    }

    public static let fieldFileName = "field.jpg"

    public var version: Int
    public var name: String
    public var objectName: String?
    /// The time of the newest result.
    public var date: Date?
    /// Seconds, summed over the lights of the newest result.
    public var totalExposure: Double?
    public var frameCount: Int?
    /// Newest first.
    public var results: [Result]
    /// The annotated reference frame; nil when the reference has no valid stored solution.
    public var field: Field?
    /// File names (`Result.fileName`) of results the viewer app deleted; the Mac does not mirror them again while the result is still there.
    public var hiddenFileNames: [String]

    public init(name: String, objectName: String? = nil, date: Date? = nil, totalExposure: Double? = nil, frameCount: Int? = nil, results: [Result] = [],
                field: Field? = nil, hiddenFileNames: [String] = []) {
        self.version = Self.currentVersion
        self.name = name
        self.objectName = objectName
        self.date = date
        self.totalExposure = totalExposure
        self.frameCount = frameCount
        self.results = results
        self.field = field
        self.hiddenFileNames = hiddenFileNames
    }

    /// What the viewer lists: the field first, then the results.
    public var entries: [Result] {
        (field.map { [$0.result] } ?? []) + results
    }

    // A file from a version that wrote fewer fields still opens: only the name is required.
    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        version = try c.decodeIfPresent(Int.self, forKey: .version) ?? 1
        name = try c.decode(String.self, forKey: .name)
        objectName = try c.decodeIfPresent(String.self, forKey: .objectName)
        date = try c.decodeIfPresent(Date.self, forKey: .date)
        totalExposure = try c.decodeIfPresent(Double.self, forKey: .totalExposure)
        frameCount = try c.decodeIfPresent(Int.self, forKey: .frameCount)
        results = try c.decodeIfPresent([Result].self, forKey: .results) ?? []
        field = try c.decodeIfPresent(Field.self, forKey: .field)
        hiddenFileNames = try c.decodeIfPresent([String].self, forKey: .hiddenFileNames) ?? []
    }
}

public enum MirrorManifestError: Error, LocalizedError, Equatable {
    case unsupportedVersion(Int)

    public var errorDescription: String? {
        switch self {
        case .unsupportedVersion:
            NSLocalizedString("This project was mirrored by a newer version of Siderea Stack. Update the app to open it.", bundle: .module, comment: "Mirror manifest error")
        }
    }
}

extension MirrorManifest {
    public func encoded() throws -> Data {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        encoder.dateEncodingStrategy = .iso8601
        return try encoder.encode(self)
    }

    public init(decoding data: Data) throws {
        let decoder = JSONDecoder()
        decoder.dateDecodingStrategy = .iso8601
        let manifest = try decoder.decode(MirrorManifest.self, from: data)
        guard manifest.version <= Self.currentVersion else { throw MirrorManifestError.unsupportedVersion(manifest.version) }
        self = manifest
    }
}
