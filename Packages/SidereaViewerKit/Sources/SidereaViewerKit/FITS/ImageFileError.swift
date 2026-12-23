import Foundation

public enum ImageFileError: EnglishDescribedError, Sendable, Equatable {
    /// The details are `DualText`: the error is created where the failure happens and described later, on the screen in the app's
    /// language and in the run log in English. A detail that is no catalog string (a file name or extension) can be given as a plain
    /// `String`, see the static functions below.
    case unsupportedFormat(DualText)
    case corruptFile(DualText)

    public static func unsupportedFormat(_ detail: String) -> ImageFileError { .unsupportedFormat(DualText(detail)) }
    public static func corruptFile(_ detail: String) -> ImageFileError { .corruptFile(DualText(detail)) }

    /// Readers that live outside this target cannot reach its string table, so they use this.
    public static var undecodableImage: ImageFileError {
        .corruptFile(DualText { NSLocalizedString("Image could not be decoded", bundle: .module.resolving($0), comment: "Error detail") })
    }

    public var errorDescription: String? { description(in: .localized) }
    public var englishDescription: String { description(in: .english) }

    private func description(in language: TextLanguage) -> String {
        switch self {
        case .unsupportedFormat(let detail):
            String(format: NSLocalizedString("Unsupported file format: %@. Open a FITS, XISF, TIFF, PNG, JPEG or camera RAW file, or convert this one to FITS or TIFF.", bundle: .module.resolving(language), comment: "Error message"), detail.text(in: language))
        case .corruptFile(let detail):
            String(format: NSLocalizedString("The file could not be read: %@. Check that the file is complete and not damaged; if it came from a card or drive, copy it again.", bundle: .module.resolving(language), comment: "Error message"), detail.text(in: language))
        }
    }
}
