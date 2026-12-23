import Foundation
import Testing

/// The viewer's String Catalogs, read as JSON so the checks do not depend on the language of the test run: the package catalog
/// (error messages of the FITS reader) and `AppMobile/Localizable.xcstrings` (the app, which has no tests of its own).
/// The same rules as the `LocalizationTests` of `SidereaKit`, which keeps checking the Mac catalogs.
@Suite struct LocalizationTests {
    /// `Packages/SidereaViewerKit`
    private static let packageURL = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
    private static let sourcesURL = packageURL.appending(path: "Sources/SidereaViewerKit")
    private static let packageCatalogURL = sourcesURL.appending(path: "Resources/Localizable.xcstrings")
    private static let appCatalogURL = packageURL.deletingLastPathComponent().deletingLastPathComponent()
        .appending(path: "AppMobile/Localizable.xcstrings")

    private static func json(at url: URL) throws -> [String: Any] {
        try JSONSerialization.jsonObject(with: Data(contentsOf: url)) as? [String: Any] ?? [:]
    }

    /// Every string unit of one localization with a name for the message: the unit itself, each plural form, and each plural
    /// form of a substitution.
    private static func units(of localization: [String: Any]) -> [(path: String, value: String, state: String)] {
        func read(_ unit: Any?, _ path: String) -> (path: String, value: String, state: String)? {
            guard let unit = unit as? [String: Any] else { return nil }
            return (path, unit["value"] as? String ?? "", unit["state"] as? String ?? "")
        }
        func plural(_ variations: Any?, _ prefix: String) -> [(path: String, value: String, state: String)] {
            let forms = (variations as? [String: Any])?["plural"] as? [String: [String: Any]] ?? [:]
            return forms.keys.sorted().compactMap { read(forms[$0]?["stringUnit"], "\(prefix)\($0)") }
        }
        var result = read(localization["stringUnit"], "").map { [$0] } ?? []
        result += plural(localization["variations"], "")
        for (name, substitution) in (localization["substitutions"] as? [String: [String: Any]] ?? [:]).sorted(by: { $0.key < $1.key }) {
            result += plural(substitution["variations"], "\(name).")
        }
        return result
    }

    /// The conversion specifiers of a format string, as their types in the order of the arguments they take (`%1$@` before `%2$lld`
    /// whatever their position in the text). `%%` is not one.
    private static func specifiers(of text: String) -> [String] {
        let pattern = #"%(?:(\d+)\$)?[-+#0]*\d*(?:\.\d+)?(?:hh|h|ll|l|q|L|z|t|j)?([@dDiuUxXoOfFeEgGaAcCsSp])"#
        guard let regex = try? NSRegularExpression(pattern: pattern) else { return [] }
        let stripped = text.replacingOccurrences(of: "%%", with: "")
        let nsText = stripped as NSString
        let found = regex.matches(in: stripped, range: NSRange(location: 0, length: nsText.length)).enumerated().map { index, match in
            let position = match.range(at: 1).location == NSNotFound ? index + 1 : Int(nsText.substring(with: match.range(at: 1))) ?? index + 1
            return (position, nsText.substring(with: match.range(at: 2)))
        }
        return found.sorted { $0.0 < $1.0 }.map(\.1)
    }

    /// Whether a `%` is left once `%%` and the valid specifiers are taken out: an unescaped percent sign that `String(format:)` would
    /// read as the start of a specifier ("100 % of" turns into `% o`).
    private static func hasStrayPercent(_ text: String) -> Bool {
        let pattern = #"%%|%(?:\d+\$)?[-+#0]*\d*(?:\.\d+)?(?:hh|h|ll|l|q|L|z|t|j)?[@dDiuUxXoOfFeEgGaAcCsSp]"#
        return text.replacingOccurrences(of: pattern, with: "", options: .regularExpression).contains("%")
    }

    /// What is wrong with the German side of a catalog, one line per problem.
    static func problems(inCatalog json: [String: Any], name: String) -> [String] {
        var problems: [String] = []
        let strings = json["strings"] as? [String: [String: Any]] ?? [:]
        for key in strings.keys.sorted() {
            let localizations = strings[key]?["localizations"] as? [String: Any] ?? [:]
            guard let german = localizations["de"] as? [String: Any] else {
                problems.append("\(name): '\(key)' has no German localization")
                continue
            }
            let germanUnits = units(of: german)
            if germanUnits.isEmpty { problems.append("\(name): '\(key)' has no German string") }
            for unit in germanUnits {
                if unit.value.isEmpty { problems.append("\(name): German '\(key)' \(unit.path) is empty") }
                if unit.state != "translated" { problems.append("\(name): German '\(key)' \(unit.path) is '\(unit.state)', not 'translated'") }
            }
            if german["variations"] != nil || german["substitutions"] != nil {
                let plain = germanUnits.map { $0.path.split(separator: ".").last.map(String.init) ?? $0.path }
                if !(plain.contains("one") && plain.contains("other")) {
                    problems.append("\(name): German plural of '\(key)' lacks 'one' or 'other'")
                }
            } else if let unit = germanUnits.first {
                // English is the key itself unless the catalog says otherwise.
                let english = units(of: localizations["en"] as? [String: Any] ?? [:]).first?.value ?? key
                if specifiers(of: english) != specifiers(of: unit.value) {
                    problems.append("\(name): '\(key)' takes \(specifiers(of: english)) in English but \(specifiers(of: unit.value)) in German")
                }
            }
            let texts = [key] + localizations.values.flatMap { units(of: $0 as? [String: Any] ?? [:]).map(\.value) }
            for text in texts where hasStrayPercent(text) { problems.append("\(name): '\(key)' has an unescaped %: '\(text)'") }
        }
        return problems
    }

    /// The `NSLocalizedString(` calls of a source: line number and everything between the parentheses. Full-line comments are skipped.
    static func localizedStringCalls(in source: String) -> [(line: Int, arguments: String)] {
        let code = source.split(omittingEmptySubsequences: false, whereSeparator: \.isNewline)
            .map { $0.drop { $0 == " " || $0 == "\t" }.hasPrefix("//") ? "" : String($0) }
            .joined(separator: "\n")
        let bytes = Array(code.utf8)
        let needle = Array("NSLocalizedString(".utf8)
        var calls: [(line: Int, arguments: String)] = []
        var index = 0
        while index + needle.count <= bytes.count {
            guard bytes[index..<index + needle.count].elementsEqual(needle) else { index += 1; continue }
            var cursor = index + needle.count
            var depth = 1
            var inString = false
            while cursor < bytes.count, depth > 0 {
                let byte = bytes[cursor]
                if inString {
                    if byte == UInt8(ascii: "\\") { cursor += 1 } else if byte == UInt8(ascii: "\"") { inString = false }
                } else if byte == UInt8(ascii: "\"") {
                    inString = true
                } else if byte == UInt8(ascii: "(") {
                    depth += 1
                } else if byte == UInt8(ascii: ")") {
                    depth -= 1
                }
                cursor += 1
            }
            let line = bytes[..<index].filter { $0 == UInt8(ascii: "\n") }.count + 1
            calls.append((line, String(decoding: bytes[(index + needle.count)..<min(cursor, bytes.count)], as: UTF8.self)))
            index = cursor
        }
        return calls
    }

    /// The calls of `source` that do not name `bundle: .module`: without it the lookup hits the app's catalog, does not find the
    /// key there and shows English.
    static func callsWithoutModuleBundle(in source: String) -> [Int] {
        localizedStringCalls(in: source)
            .filter { $0.arguments.range(of: #"bundle:\s*\.module\b"#, options: .regularExpression) == nil }
            .map(\.line)
    }

    /// Decodes the escapes that appear in the Swift string literals of this package.
    private static func unescape(_ literal: String) -> String {
        var result = ""
        var iterator = literal.makeIterator()
        while let character = iterator.next() {
            guard character == "\\", let next = iterator.next() else { result.append(character); continue }
            switch next {
            case "n": result.append("\n")
            case "t": result.append("\t")
            default: result.append(next)   // \" and \\
            }
        }
        return result
    }

    private static func swiftFiles() -> [URL] {
        (FileManager.default.enumerator(atPath: sourcesURL.path)?.allObjects as? [String] ?? [])
            .filter { $0.hasSuffix(".swift") }.sorted().map { sourcesURL.appending(path: $0) }
    }

    @Test func thePackageCatalogHasATranslatedGermanValueForEveryKey() throws {
        let problems = Self.problems(inCatalog: try Self.json(at: Self.packageCatalogURL), name: "SidereaViewerKit")
        #expect(problems.isEmpty, "\(problems.joined(separator: "\n"))")
    }

    @Test(.enabled(if: FileManager.default.fileExists(atPath: appCatalogURL.path)))
    func theViewerAppCatalogHasATranslatedGermanValueForEveryKey() throws {
        let problems = Self.problems(inCatalog: try Self.json(at: Self.appCatalogURL), name: "AppMobile")
        #expect(problems.isEmpty, "\(problems.joined(separator: "\n"))")
    }

    @Test func everyNSLocalizedStringCallNamesTheModuleBundle() throws {
        for file in Self.swiftFiles() {
            let lines = Self.callsWithoutModuleBundle(in: try String(contentsOf: file, encoding: .utf8))
            #expect(lines.isEmpty, "\(file.lastPathComponent): NSLocalizedString without 'bundle: .module' in line(s) \(lines)")
        }
    }

    @Test func everyNSLocalizedStringLiteralIsACatalogKey() throws {
        let literal = try NSRegularExpression(pattern: #"NSLocalizedString\(\s*"((?:[^"\\]|\\.)*)""#)
        var keys: Set<String> = []
        var nonLiteralCalls = 0
        for file in Self.swiftFiles() {
            let source = try String(contentsOf: file, encoding: .utf8)
            let matches = literal.matches(in: source, range: NSRange(source.startIndex..., in: source))
            for match in matches { keys.insert(Self.unescape((source as NSString).substring(with: match.range(at: 1)))) }
            nonLiteralCalls += Self.localizedStringCalls(in: source).count - matches.count
        }
        #expect(!keys.isEmpty, "Expected the FITS reader's error messages, found no NSLocalizedString calls")
        #expect(nonLiteralCalls == 0, "\(nonLiteralCalls) NSLocalizedString call(s) without a string literal")
        let catalog = try Self.json(at: Self.packageCatalogURL)["strings"] as? [String: Any] ?? [:]
        let missing = keys.subtracting(catalog.keys)
        #expect(missing.isEmpty, "not in the package catalog: \(missing.sorted())")
    }

    @Test func theCatalogChecksFindWhatTheyAreMeantTo() {
        func unit(_ value: String, _ state: String = "translated") -> [String: Any] { ["stringUnit": ["state": state, "value": value]] }
        let catalog: [String: Any] = ["strings": [
            "ok": ["localizations": ["de": unit("gut")]],
            "no German": ["localizations": ["en": unit("x")]],
            "empty": ["localizations": ["de": unit("")]],
            "new": ["localizations": ["de": unit("neu", "needs_review")]],
            "%lld files": ["localizations": ["de": unit("%@ Dateien")]],
            "%1$@ and %2$lld": ["localizations": ["de": unit("%2$lld und %1$@")]],
            "100 % of it": ["localizations": ["de": unit("100 % davon")]],
        ]]
        let problems = Self.problems(inCatalog: catalog, name: "T")
        func found(_ key: String, _ part: String) -> Bool { problems.contains { $0.contains("'\(key)'") && $0.contains(part) } }
        #expect(found("no German", "no German localization"))
        #expect(found("empty", "is empty"))
        #expect(found("new", "not 'translated'"))
        #expect(found("%lld files", "takes"))
        #expect(found("100 % of it", "unescaped %"))
        #expect(!problems.contains { $0.contains("'ok'") || $0.contains("'%1$@ and %2$lld'") }, "\(problems)")
    }

    @Test func theCallScannerFindsACallWithoutTheBundleEvenInsideNestedParentheses() {
        let source = """
        // NSLocalizedString("in a comment", comment: "")
        let a = NSLocalizedString("fine", bundle: .module, comment: "")
        let b = String(format: NSLocalizedString("with (parens) and \\"quote\\"", comment: "c"), count)
        let c = NSLocalizedString(
            "multi line", bundle: .main, comment: "wrong bundle")
        let d = NSLocalizedString("also fine", tableName: nil, bundle: .module, value: "", comment: "")
        """
        #expect(Self.callsWithoutModuleBundle(in: source) == [3, 4])
    }
}
