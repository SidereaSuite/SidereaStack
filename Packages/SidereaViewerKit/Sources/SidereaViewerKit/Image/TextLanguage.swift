import Foundation

/// Which language a piece of package text is wanted in. Almost everything is shown in the app's language (`localized`); the
/// stacking run log is the exception, it is fixed English like WBPP's (`english`).
public enum TextLanguage: Sendable, Equatable {
    case localized
    case english

    /// Tests only: the language code (`"de"`) that `Bundle.resolving(.localized)` picks instead of the system's, within the current task and
    /// the tasks it starts. A test run cannot switch the system language, and in an English run the localized and the English text are
    /// the same, so nothing would tell a lookup that forgot to ask for English from one that did. Nil (the default) leaves the system's choice.
    @TaskLocal public static var forcedLocalization: String?

    /// The languages the app is translated into: the localizations the app and package catalogs carry.
    private static let supportedLocalizations = ["en", "de"]

    /// The locale of the app's text language (`en`, `de`), for numbers and dates written next to localized text. It follows the same
    /// choice as the catalogs (the system's language list, or the app's own `AppleLanguages` setting), not the system's region, so a
    /// German UI on an English-region system still writes +0,42. `forcedLocalization` wins, like in `Bundle.resolving(.localized)`.
    public static var localizedLocale: Locale {
        let code = forcedLocalization
            ?? Bundle.preferredLocalizations(from: supportedLocalizations).first
            ?? "en"
        return Locale(identifier: code)
    }
}

extension Bundle {
    /// This bundle for lookups in `language`: itself for `localized` (the system picks the language), its `en.lproj` for `english`.
    /// A bundle without an English localization resolves to itself, which gives the key, and by the catalogs' convention the key is
    /// the English text.
    ///
    /// Written so that a lookup keeps its shape: the bundle argument of the localized-string call is `.module.resolving(language)`.
    public func resolving(_ language: TextLanguage) -> Bundle {
        let code: String
        switch language {
        case .english: code = "en"
        case .localized:
            guard let forced = TextLanguage.forcedLocalization else { return self }
            code = forced
        }
        guard let path = path(forResource: code, ofType: "lproj"), let resolved = Bundle(path: path) else { return self }
        return resolved
    }
}

/// An error that can also say what it means in English, for the places that are fixed English (the stacking run log). The message of
/// a system error stays in the system's language.
public protocol EnglishDescribedError: LocalizedError {
    var englishDescription: String { get }
}

/// A piece of text kept in both languages: the one for the screen and the English one for the run log. It is what an error carries as
/// its detail, because the error is created where the failure happens and only described later, in whichever language is wanted.
/// Built from one catalog lookup written once:
///
///     DualText { language in <the catalog lookup, with `bundle: .module.resolving(language)`> }
///
/// A text that is no catalog string (a file name, a file extension) takes the plain initializer or a string literal and is the same in both.
public struct DualText: Sendable, Equatable, ExpressibleByStringLiteral, CustomStringConvertible {
    public let localized: String
    public let english: String

    public init(localized: String, english: String) {
        self.localized = localized
        self.english = english
    }

    public init(_ text: String) {
        self.init(localized: text, english: text)
    }

    public init(stringLiteral text: String) {
        self.init(text)
    }

    /// Calls `text` once per language.
    public init(_ text: (TextLanguage) -> String) {
        self.init(localized: text(.localized), english: text(.english))
    }

    public func text(in language: TextLanguage) -> String {
        language == .english ? english : localized
    }

    public var description: String { localized }
}
