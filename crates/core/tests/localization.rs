//! The check of the catalogs (SIDEREA-252), which replaces Swift's `LocalizationTests`: every text for the user has an entry in both
//! languages, and what the code asks for exists. It reads the files of the whole repository, so a new crate, a new file or a new
//! call is covered without a registration:
//!
//! - `crates/<crate>/locales/{en,de}.json` against the `tr(`, `trf(` and `tr_dual(` calls in `crates/<crate>/src`;
//! - `tauri/src/locales/{en,de}.json` (the window and the Rust side of the app) against the `t(` and `msg(` calls in `tauri/src`
//!   and the `tr(`, `trf(` and `tr_dual(` calls in `tauri/src-tauri/src`.
//!
//! An entry that no code uses is fine: the import script took the whole String Catalogs over, and later tickets use the rest.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the repository root")
}

// MARK: The catalog files

/// What is wrong with the two languages of one catalog, one line per problem. `allows_plurals` is false for the crates: a singular is a
/// key of its own there (`1 minute` next to `%lld minutes`).
fn catalog_problems(
    name: &str,
    english: &Value,
    german: &Value,
    allows_plurals: bool,
) -> Vec<String> {
    let mut problems = Vec::new();
    let (Some(english), Some(german)) = (english.as_object(), german.as_object()) else {
        return vec![format!("{name}: a catalog is not a JSON object")];
    };
    for key in english.keys() {
        if !german.contains_key(key) {
            problems.push(format!("{name}: '{key}' has no German text"));
        }
    }
    for key in german.keys() {
        if !english.contains_key(key) {
            problems.push(format!(
                "{name}: '{key}' has a German text but no English one"
            ));
        }
    }
    for (key, german_value) in german {
        let Some(english_value) = english.get(key) else {
            continue;
        };
        let (Some(german_texts), Some(english_texts)) =
            (texts_of(german_value), texts_of(english_value))
        else {
            problems.push(format!(
                "{name}: '{key}' is neither a text nor a plural of texts"
            ));
            continue;
        };
        for (form, text) in &german_texts {
            if text.trim().is_empty() {
                problems.push(format!("{name}: German '{key}' {form} is empty"));
            }
        }
        for (form, text) in &english_texts {
            if text.trim().is_empty() {
                problems.push(format!("{name}: English '{key}' {form} is empty"));
            }
        }
        let plural_of = |value: &Value| value.is_object();
        if plural_of(german_value) != plural_of(english_value) {
            problems.push(format!(
                "{name}: '{key}' is a plural in one language and a text in the other"
            ));
        } else if plural_of(german_value) {
            if !allows_plurals {
                problems.push(format!(
                    "{name}: '{key}' is a plural; use a singular key of its own instead"
                ));
            }
            let counted = |value: &Value| value["plural"].as_u64();
            if counted(german_value).is_none() || counted(german_value) != counted(english_value) {
                problems.push(format!(
                    "{name}: '{key}' counts another argument in German than in English"
                ));
            }
        }
        let placeholders = |texts: &[(String, String)]| {
            let mut found: Vec<u32> = texts
                .iter()
                .flat_map(|(_, text)| placeholders_of(text))
                .collect();
            found.sort_unstable();
            found.dedup();
            found
        };
        let (english_placeholders, german_placeholders) =
            (placeholders(&english_texts), placeholders(&german_texts));
        if english_placeholders != german_placeholders {
            problems.push(format!(
                "{name}: '{key}' takes {english_placeholders:?} in English but {german_placeholders:?} in German"
            ));
        }
        for (form, text) in german_texts.iter().chain(&english_texts) {
            if let Some(reason) = malformed(text) {
                problems.push(format!("{name}: '{key}' {form} {reason}: '{text}'"));
            }
        }
    }
    problems
}

/// The texts of one value: a text, or the forms of a plural (`one`, `other`). `None` when it is neither.
fn texts_of(value: &Value) -> Option<Vec<(String, String)>> {
    match value {
        Value::String(text) => Some(vec![("text".to_string(), text.clone())]),
        Value::Object(object) => {
            let form =
                |name: &str| Some((name.to_string(), object.get(name)?.as_str()?.to_string()));
            let forms = vec![form("one")?, form("other")?];
            let known = object
                .keys()
                .all(|key| matches!(key.as_str(), "plural" | "one" | "other"));
            (known && object.get("plural")?.is_u64()).then_some(forms)
        }
        _ => None,
    }
}

/// The numbers of the placeholders `{1}`, `{2}` of a text; `{{` and `}}` are braces.
fn placeholders_of(text: &str) -> Vec<u32> {
    let mut found = Vec::new();
    let characters: Vec<char> = text.chars().collect();
    let mut index = 0;
    while index < characters.len() {
        match characters[index] {
            '{' if characters.get(index + 1) == Some(&'{') => index += 2,
            '{' => {
                let digits: String = characters[index + 1..]
                    .iter()
                    .take_while(|c| c.is_ascii_digit())
                    .collect();
                if let Ok(number) = digits.parse() {
                    found.push(number);
                }
                index += 1;
            }
            _ => index += 1,
        }
    }
    found
}

/// Why a catalog text cannot be filled and shown: a brace that is neither a placeholder nor doubled, or a printf specifier the import
/// should have turned into a placeholder.
fn malformed(text: &str) -> Option<&'static str> {
    let characters: Vec<char> = text.chars().collect();
    let mut index = 0;
    while index < characters.len() {
        match characters[index] {
            '{' | '}' if characters.get(index + 1) == Some(&characters[index]) => index += 2,
            '{' => {
                let digits = characters[index + 1..]
                    .iter()
                    .take_while(|c| c.is_ascii_digit())
                    .count();
                if digits == 0 || characters.get(index + 1 + digits) != Some(&'}') {
                    return Some("has a brace that is not a placeholder; write {{ for a brace");
                }
                index += digits + 2;
            }
            '}' => return Some("has a closing brace without an opening one; write }} for a brace"),
            _ => index += 1,
        }
    }
    let specifier = [
        "%@", "%lld", "%d", "%1$", "%2$", "%3$", "%4$", "%.1f", "%.2f",
    ];
    specifier
        .iter()
        .any(|s| text.contains(s))
        .then_some("still has a printf specifier; write {1}, {2}, ...")
}

fn read_json(path: &Path) -> Value {
    let text =
        fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

struct Catalog {
    name: String,
    english: Value,
    german: Value,
    allows_plurals: bool,
}

fn crate_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = fs::read_dir(root().join("crates"))
        .expect("crates/")
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.join("src").is_dir())
        .collect();
    dirs.sort();
    dirs
}

/// The catalogs of the crates, and the one of the app.
fn catalogs() -> Vec<Catalog> {
    let mut found: Vec<Catalog> = crate_dirs()
        .into_iter()
        .filter(|dir| dir.join("locales").is_dir())
        .map(|dir| Catalog {
            name: dir.file_name().unwrap().to_string_lossy().into_owned(),
            english: read_json(&dir.join("locales/en.json")),
            german: read_json(&dir.join("locales/de.json")),
            allows_plurals: false,
        })
        .collect();
    let app = root().join("tauri/src/locales");
    found.push(Catalog {
        name: "app".to_string(),
        english: read_json(&app.join("en.json")),
        german: read_json(&app.join("de.json")),
        allows_plurals: true,
    });
    found
}

// MARK: The calls in the code

/// A call that asks a catalog for a text: where it is, which function, and the key when it is a literal.
#[derive(Debug, PartialEq, Eq)]
struct Call {
    line: usize,
    function: String,
    key: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Syntax {
    Rust,
    TypeScript,
}

fn is_identifier(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$'
}

/// The text of a string literal that starts at `start` (its opening quote, or `r#"` in Rust), decoded, and where it ends.
fn read_literal(source: &[u8], start: usize, syntax: Syntax) -> Option<(String, usize)> {
    let mut index = start;
    if syntax == Syntax::Rust && source.get(index) == Some(&b'r') {
        let hashes = source[index + 1..]
            .iter()
            .take_while(|byte| **byte == b'#')
            .count();
        index += 1 + hashes;
        if source.get(index) != Some(&b'"') {
            return None;
        }
        let closing: Vec<u8> = std::iter::once(b'"')
            .chain(std::iter::repeat_n(b'#', hashes))
            .collect();
        let body = index + 1;
        let end = (body..source.len()).find(|at| source[*at..].starts_with(&closing))?;
        return Some((
            String::from_utf8_lossy(&source[body..end]).into_owned(),
            end + closing.len(),
        ));
    }
    let quote = *source.get(index)?;
    let allowed = match syntax {
        Syntax::Rust => quote == b'"',
        Syntax::TypeScript => matches!(quote, b'"' | b'\'' | b'`'),
    };
    if !allowed {
        return None;
    }
    index += 1;
    let mut bytes = Vec::new();
    while index < source.len() {
        let byte = source[index];
        if byte == quote {
            return Some((String::from_utf8_lossy(&bytes).into_owned(), index + 1));
        }
        if quote == b'`' && byte == b'$' && source.get(index + 1) == Some(&b'{') {
            return None; // a template literal with an expression is no literal key
        }
        if byte != b'\\' {
            bytes.push(byte);
            index += 1;
            continue;
        }
        index += 1;
        match *source.get(index)? {
            b'n' => bytes.push(b'\n'),
            b't' => bytes.push(b'\t'),
            b'u' => {
                // `\u{2026}` (Rust) or `\u2026` (TypeScript)
                let braced = source.get(index + 1) == Some(&b'{');
                let from = index + 1 + usize::from(braced);
                let digits: String = source[from..]
                    .iter()
                    .take_while(|b| b.is_ascii_hexdigit())
                    .take(if braced { 6 } else { 4 })
                    .map(|b| *b as char)
                    .collect();
                let character = char::from_u32(u32::from_str_radix(&digits, 16).ok()?)?;
                let mut buffer = [0u8; 4];
                bytes.extend_from_slice(character.encode_utf8(&mut buffer).as_bytes());
                index = from + digits.len() - 1 + usize::from(braced);
            }
            b'\n' | b'\r' => {
                // A backslash at the end of a line continues the text on the next one without its indentation (Rust).
                while source
                    .get(index + 1)
                    .is_some_and(|b| b.is_ascii_whitespace())
                {
                    index += 1;
                }
            }
            other => bytes.push(other),
        }
        index += 1;
    }
    None
}

/// The calls of `functions` in `source`. Lines that are comments are skipped.
fn calls_in(source: &str, functions: &[&str], syntax: Syntax) -> Vec<Call> {
    let code: String = source
        .split('\n')
        .map(|line| {
            let start = line.trim_start();
            if start.starts_with("//") || start.starts_with("/*") || start.starts_with('*') {
                ""
            } else {
                line
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    let bytes = code.as_bytes();
    let mut calls = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        let longest = functions
            .iter()
            .filter(|name| bytes[index..].starts_with(name.as_bytes()))
            .max_by_key(|name| name.len());
        let Some(function) = longest else {
            index += 1;
            continue;
        };
        let before = if index == 0 { b' ' } else { bytes[index - 1] };
        let mut after = index + function.len();
        let at_start = !is_identifier(before) && before != b'.';
        // A longer name (`trf` when looking for `tr`) is another function.
        let mut cursor = after;
        while bytes.get(cursor).is_some_and(|b| b.is_ascii_whitespace()) {
            cursor += 1;
        }
        let is_call = at_start
            && bytes.get(after).is_none_or(|b| !is_identifier(*b))
            && bytes.get(cursor) == Some(&b'(');
        let is_definition = code[..index].trim_end().ends_with("fn");
        if !is_call || is_definition {
            index += function.len();
            continue;
        }
        after = cursor + 1;
        while bytes.get(after).is_some_and(|b| b.is_ascii_whitespace()) {
            after += 1;
        }
        let line = bytes[..index].iter().filter(|b| **b == b'\n').count() + 1;
        let literal = read_literal(bytes, after, syntax).and_then(|(text, end)| {
            let mut next = end;
            while bytes.get(next).is_some_and(|b| b.is_ascii_whitespace()) {
                next += 1;
            }
            // `tr("a" + b)` or `t("a".length)` is no literal key.
            matches!(bytes.get(next), Some(b',' | b')')).then_some(text)
        });
        calls.push(Call {
            line,
            function: (*function).to_string(),
            key: literal,
        });
        index = after;
    }
    calls
}

fn files_under(directory: &Path, extensions: &[&str]) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let Ok(entries) = fs::read_dir(directory) else {
        return found;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if !matches!(name.as_str(), "node_modules" | "target" | "dist" | "gen") {
                found.extend(files_under(&path, extensions));
            }
        } else if extensions.iter().any(|extension| name.ends_with(extension))
            && !name.ends_with(".test.ts")
        {
            found.push(path);
        }
    }
    found.sort();
    found
}

const RUST_FUNCTIONS: [&str; 9] = [
    "tr",
    "trf",
    "tr_dual",
    "tr_for",
    "trf_for",
    "tr_log",
    "tr_en",
    "tr_log_step",
    "tr_key",
];
const WINDOW_FUNCTIONS: [&str; 2] = ["t", "msg"];

/// Every call in the files under `directory`, with its file.
fn calls_under(
    directory: &Path,
    extensions: &[&str],
    functions: &[&str],
    syntax: Syntax,
) -> Vec<(PathBuf, Call)> {
    files_under(directory, extensions)
        .into_iter()
        .flat_map(|file| {
            let source = fs::read_to_string(&file).unwrap_or_default();
            calls_in(&source, functions, syntax)
                .into_iter()
                .map(move |call| (file.clone(), call))
        })
        .collect()
}

// MARK: The checks

#[test]
fn every_catalog_is_complete_consistent_and_free_of_plurals_where_they_are_not_allowed() {
    let catalogs = catalogs();
    assert!(
        catalogs.len() >= 4,
        "Expected the catalogs of the crates and the app, found {}",
        catalogs.len()
    );
    for catalog in &catalogs {
        let problems = catalog_problems(
            &catalog.name,
            &catalog.english,
            &catalog.german,
            catalog.allows_plurals,
        );
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }
}

#[test]
fn every_text_a_crate_asks_for_is_in_its_catalog() {
    for directory in crate_dirs() {
        let name = directory
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let calls = calls_under(
            &directory.join("src"),
            &[".rs"],
            &RUST_FUNCTIONS,
            Syntax::Rust,
        );
        if calls.is_empty() {
            continue;
        }
        let locales = directory.join("locales");
        assert!(
            locales.is_dir(),
            "{name} asks for texts but has no locales/en.json and de.json"
        );
        let (english, german) = (
            read_json(&locales.join("en.json")),
            read_json(&locales.join("de.json")),
        );
        for (file, call) in &calls {
            let place = format!(
                "{name}: {}:{}",
                file.strip_prefix(root()).unwrap_or(file).display(),
                call.line
            );
            let Some(key) = &call.key else {
                panic!(
                    "{place}: {}(…) without a string literal as its key; the check cannot see it",
                    call.function
                );
            };
            assert!(
                english.get(key).is_some(),
                "{place}: '{key}' is not in locales/en.json"
            );
            assert!(
                german.get(key).is_some(),
                "{place}: '{key}' is not in locales/de.json"
            );
        }
    }
}

#[test]
fn every_text_the_app_asks_for_is_in_the_app_catalog() {
    let app = root().join("tauri");
    let english = read_json(&app.join("src/locales/en.json"));
    let german = read_json(&app.join("src/locales/de.json"));
    let mut seen = 0;
    let rust = calls_under(
        &app.join("src-tauri/src"),
        &[".rs"],
        &RUST_FUNCTIONS,
        Syntax::Rust,
    );
    let window = calls_under(
        &app.join("src"),
        &[".ts", ".vue"],
        &WINDOW_FUNCTIONS,
        Syntax::TypeScript,
    );
    for (file, call) in rust.iter().chain(&window) {
        let place = format!(
            "{}:{}",
            file.strip_prefix(root()).unwrap_or(file).display(),
            call.line
        );
        match &call.key {
            Some(key) => {
                seen += 1;
                assert!(
                    english.get(key).is_some(),
                    "{place}: '{key}' is not in tauri/src/locales/en.json"
                );
                assert!(
                    german.get(key).is_some(),
                    "{place}: '{key}' is not in tauri/src/locales/de.json"
                );
            }
            // The window may pass a key it holds typed (`t(key)` with a `MessageKey`); Rust cannot be checked that way.
            None => assert!(
                file.extension().is_some_and(|extension| extension != "rs"),
                "{place}: {}(…) without a string literal as its key; the check cannot see it",
                call.function
            ),
        }
    }
    assert!(
        seen > 0 || window.is_empty(),
        "the app asks for no text at all; is the scan looking in the right place?"
    );
}

// MARK: The checks find what they are meant to

#[test]
fn the_catalog_checks_find_what_they_are_meant_to() {
    let english: Value = serde_json::json!({
        "ok": "ok", "no German": "x", "empty": "y", "files %lld": "{1} files", "%1$@ and %2$lld": "{1} and {2}",
        "Braces {x}": "{x}", "%lld frames": { "plural": 1, "one": "{1} frame", "other": "{1} frames" },
        "Still printf": "100 %@", "Plural in one only": "a", "Counts another": { "plural": 1, "one": "{1}", "other": "{1}s" },
        "Odd close": "a } b",
    });
    let german: Value = serde_json::json!({
        "ok": "gut", "empty": "", "files %lld": "{2} Dateien", "%1$@ and %2$lld": "{2} und {1}",
        "Braces {x}": "{x}", "%lld frames": { "plural": 1, "one": "{1} Frame", "other": "{1} Frames" },
        "Still printf": "100 %@", "Plural in one only": { "plural": 1, "one": "a", "other": "b" },
        "Counts another": { "plural": 2, "one": "{1}", "other": "{1}e" }, "Odd close": "a } b", "German only": "z",
    });
    let problems = catalog_problems("T", &english, &german, false);
    let found = |key: &str, part: &str| {
        problems
            .iter()
            .any(|p| p.contains(&format!("'{key}'")) && p.contains(part))
    };
    assert!(found("no German", "no German text"), "{problems:#?}");
    assert!(found("German only", "no English one"), "{problems:#?}");
    assert!(found("empty", "is empty"), "{problems:#?}");
    assert!(found("files %lld", "takes"), "{problems:#?}");
    assert!(found("Braces {x}", "not a placeholder"), "{problems:#?}");
    assert!(found("Odd close", "closing brace"), "{problems:#?}");
    assert!(found("%lld frames", "is a plural"), "{problems:#?}");
    assert!(found("Still printf", "printf specifier"), "{problems:#?}");
    assert!(
        found("Plural in one only", "plural in one language"),
        "{problems:#?}"
    );
    assert!(
        found("Counts another", "counts another argument"),
        "{problems:#?}"
    );
    assert!(
        !problems
            .iter()
            .any(|p| p.contains("'ok'") || p.contains("'%1$@ and %2$lld'")),
        "{problems:#?}"
    );
    // With plurals allowed, the plural itself is fine.
    let allowed = catalog_problems("T", &english, &german, true);
    assert!(
        !allowed.iter().any(|p| p.contains("'%lld frames'")),
        "{allowed:#?}"
    );
}

#[test]
fn the_call_scanner_reads_literals_and_leaves_what_is_not_a_call() {
    let rust = r##"
        // tr("in a comment")
        let a = tr("fine");
        let b = trf("with (parens) and \"quote\" \u{2026}", &[&x]);
        let c = tr(
            "multi \
             line");
        let d = tr(key);
        let e = tr("a" + b);
        let f = self.tr("a method");
        let g = obtr("longer name");
        fn tr(key: &str) -> String { key }
        let h = tr_dual(r#"raw "text""#, &[]);
        let i = tr ( "spaced" );
    "##;
    let calls = calls_in(rust, &RUST_FUNCTIONS, Syntax::Rust);
    let summary: Vec<(&str, Option<&str>)> = calls
        .iter()
        .map(|c| (c.function.as_str(), c.key.as_deref()))
        .collect();
    assert_eq!(
        summary,
        vec![
            ("tr", Some("fine")),
            ("trf", Some("with (parens) and \"quote\" \u{2026}")),
            ("tr", Some("multi line")),
            ("tr", None),
            ("tr", None),
            ("tr_dual", Some("raw \"text\"")),
            ("tr", Some("spaced")),
        ]
    );
    assert_eq!(calls[0].line, 3);

    let window = r#"
        <button :title="t('Stop')">{{ t("Open Image…") }}</button>
        const key = msg(`Frames`); t(`a ${b}`); format(x); split("a"); state.t("no");
        // t("in a comment")
    "#;
    let calls = calls_in(window, &WINDOW_FUNCTIONS, Syntax::TypeScript);
    let summary: Vec<(&str, Option<&str>)> = calls
        .iter()
        .map(|c| (c.function.as_str(), c.key.as_deref()))
        .collect();
    assert_eq!(
        summary,
        vec![
            ("t", Some("Stop")),
            ("t", Some("Open Image…")),
            ("msg", Some("Frames")),
            ("t", None)
        ]
    );
}

#[test]
fn the_texts_of_the_import_script_are_what_the_checks_expect() {
    // The two directions meet here: what the script writes is what `catalog_problems` accepts.
    assert_eq!(placeholders_of("{1} of {2} {{x}} {10}"), vec![1, 2, 10]);
    assert_eq!(malformed("{{Objekt}} {1}"), None);
    assert!(malformed("{Objekt}").is_some());
}
