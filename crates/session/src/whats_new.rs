//! Swift: `WhatsNew.swift` (SidereaCore). Reads the highlights of a release out of the Markdown source of the "What's new" page
//! (`docs/whats-new.md`, German: `docs/de/whats-new.md`), for the start dialog. Plain text handling, so every front end shows the same
//! list. It lives in this crate because the start dialog belongs to the session side of the app (SIDEREA-250), not to the image core.

/// One entry of a release in the "What's new" page: its bold title and one short sentence under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WhatsNewEntry {
    pub title: String,
    pub summary: String,
}

/// One `## <version> — <date>` section of the "What's new" page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WhatsNewRelease {
    pub version: String,
    pub date: String,
    pub entries: Vec<WhatsNewEntry>,
}

/// Longest short sentence, in characters, before it is cut at a word boundary.
pub const SUMMARY_LIMIT: usize = 120;
/// The longest lead phrase (before the colon) that is taken as the title as a whole.
const LEAD_PHRASE_LIMIT: usize = 80;
const WINDOWS_ONLY_PREFIXES: [&str; 2] = ["**Windows only:**", "**Nur Windows:**"];
const MAC_ONLY_PREFIXES: [&str; 2] = ["**Mac only:**", "**Nur Mac:**"];

struct Section {
    version: String,
    date: String,
    bullets: Vec<String>,
}

impl Section {
    /// `## Unreleased` has no date, so it is neither a release nor a fallback.
    fn has_date(&self) -> bool {
        self.date.chars().count() == 10 && self.date.chars().all(|c| c.is_numeric() || c == '-')
    }
}

/// The section for `version`; when the page has none (a development build) the newest dated one, which is the first, since the page
/// lists the newest first; `None` when the page has no dated section. `## Unreleased` has no date and is never chosen. Only bullets
/// with a bold title count, at most `limit`, in page order. Bullets that start with `**Windows only:**` (German `**Nur Windows:**`)
/// are skipped unless `includes_windows_only` is set (the list is for the Windows app); then the marker is dropped and the next bold
/// run is the title. `**Mac only:**` (`**Nur Mac:**`) works the other way round.
pub fn release(
    markdown: &str,
    version: &str,
    includes_windows_only: bool,
    limit: usize,
) -> Option<WhatsNewRelease> {
    let sections = sections_of(markdown);
    let section = sections
        .iter()
        .find(|section| section.version == version)
        .or_else(|| sections.iter().find(|section| section.has_date()))?;
    let mut entries = Vec::new();
    for bullet in &section.bullets {
        let mut bullet = bullet.as_str();
        let windows_only_prefix = WINDOWS_ONLY_PREFIXES
            .iter()
            .find(|prefix| bullet.starts_with(**prefix));
        let marker = windows_only_prefix.or_else(|| {
            MAC_ONLY_PREFIXES
                .iter()
                .find(|prefix| bullet.starts_with(**prefix))
        });
        if let Some(prefix) = marker {
            if includes_windows_only != windows_only_prefix.is_some() {
                continue;
            }
            // The marker is no title: the bold run after it is.
            bullet = bullet[prefix.len()..].trim();
        }
        let Some(entry) = entry_from(bullet) else {
            continue;
        };
        entries.push(entry);
        if entries.len() == limit {
            break;
        }
    }
    Some(WhatsNewRelease {
        version: section.version.clone(),
        date: section.date.clone(),
        entries,
    })
}

/// The `## <version> — <date>` sections with their bullets; a bullet runs over its indented continuation lines.
fn sections_of(markdown: &str) -> Vec<Section> {
    let mut sections: Vec<Section> = Vec::new();
    let mut in_bullet = false;
    // `lines` splits on `\n` and drops a `\r` before it: a Windows checkout may give the page CRLF.
    for raw in markdown.lines() {
        let line = raw.trim();
        if let Some(heading) = raw.strip_prefix("## ") {
            let mut parts = heading.split(" — ");
            let version = parts.next().unwrap_or("").trim().to_owned();
            let date = parts.collect::<Vec<_>>().join(" — ").trim().to_owned();
            sections.push(Section {
                version,
                date,
                bullets: Vec::new(),
            });
            in_bullet = false;
        } else if raw.starts_with('#') || line.is_empty() {
            in_bullet = false;
        } else if let (Some(bullet), Some(section)) = (raw.strip_prefix("- "), sections.last_mut())
        {
            section.bullets.push(bullet.to_owned());
            in_bullet = true;
        } else if in_bullet && raw.starts_with(' ') {
            if let Some(last) = sections.last_mut().and_then(|s| s.bullets.last_mut()) {
                last.push(' ');
                last.push_str(line);
            }
        } else {
            in_bullet = false;
        }
    }
    sections
}

/// `None` for a bullet without a bold run: it has no title to show. A bullet whose bold run sits inside a lead phrase that ends in a
/// colon ("The **Catalog** mode of **Color Calibration** now works: it takes …") takes that whole phrase as its title and the sentence
/// after the colon as its summary; otherwise the first bold run is the title.
fn entry_from(bullet: &str) -> Option<WhatsNewEntry> {
    let open = bullet.find("**")?;
    let inner_start = open + 2;
    let close = inner_start + bullet[inner_start..].find("**")?;
    let text = plain(bullet);
    if let Some(colon) = text.find(": ")
        && text[..colon].chars().count() <= LEAD_PHRASE_LIMIT
    {
        let lead = &text[..colon];
        // A lead phrase that is just the bold run is the usual "**Title**: sentence" and reads the same either way.
        let bold = plain(&bullet[inner_start..close]);
        let bold = bold.trim_matches(':');
        if lead != bold && !lead.is_empty() {
            return Some(WhatsNewEntry {
                title: lead.to_owned(),
                summary: short_sentence(&text[colon + 2..]),
            });
        }
    }
    let title = plain(&bullet[inner_start..close]);
    if title.is_empty() {
        return None;
    }
    // The title is often followed by a colon or a dash before the sentence.
    let rest =
        bullet[close + 2..].trim_start_matches(|c: char| c.is_whitespace() || ":—–-".contains(c));
    Some(WhatsNewEntry {
        title,
        summary: short_sentence(&plain(rest)),
    })
}

/// Links, emphasis, code spans and inline tags removed; links keep their text.
fn plain(markdown: &str) -> String {
    let without_links = remove_links(markdown);
    let without_tags = remove_tags(&without_links);
    let without_marks: String = without_tags
        .chars()
        .filter(|c| *c != '*' && *c != '`')
        .collect();
    without_marks
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// `[text](target)` becomes `text`.
fn remove_links(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut result = String::new();
    let mut index = 0;
    while index < chars.len() {
        if chars[index] == '['
            && let Some(close) = chars[index + 1..].iter().position(|c| *c == ']')
        {
            let close = index + 1 + close;
            if chars.get(close + 1) == Some(&'(')
                && let Some(end) = chars[close + 2..].iter().position(|c| *c == ')')
            {
                result.extend(&chars[index + 1..close]);
                index = close + 2 + end + 1;
                continue;
            }
        }
        result.push(chars[index]);
        index += 1;
    }
    result
}

/// `<…>` (at least one character inside) is dropped.
fn remove_tags(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut result = String::new();
    let mut index = 0;
    while index < chars.len() {
        if chars[index] == '<'
            && let Some(end) = chars[index + 1..].iter().position(|c| *c == '>')
            && end > 0
        {
            index += end + 2;
            continue;
        }
        result.push(chars[index]);
        index += 1;
    }
    result
}

/// The first sentence (up to a period followed by a space and a capital or digit, or to a colon followed by a space, or the end),
/// capitalized and cut at a word boundary after [`SUMMARY_LIMIT`] characters.
fn short_sentence(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut length = chars.len();
    for (index, character) in chars.iter().enumerate() {
        match character {
            '.' => {
                let spaces = chars[index + 1..]
                    .iter()
                    .take_while(|c| c.is_whitespace())
                    .count();
                if spaces > 0
                    && chars
                        .get(index + 1 + spaces)
                        .is_some_and(|c| c.is_uppercase() || c.is_ascii_digit())
                {
                    // A period belongs to the sentence.
                    length = index + 1;
                    break;
                }
            }
            ':' if chars.get(index + 1).is_some_and(|c| c.is_whitespace()) => {
                // A colon introduces what follows, it does not belong to the sentence.
                length = index;
                break;
            }
            _ => {}
        }
    }
    let mut sentence: String = chars[..length].iter().collect();
    if length > SUMMARY_LIMIT {
        let mut cut: String = chars[..SUMMARY_LIMIT].iter().collect();
        // Back to the last full word, unless the limit fell exactly on a word end.
        if !chars[SUMMARY_LIMIT].is_whitespace()
            && let Some(space) = cut.rfind(' ')
        {
            cut.truncate(space);
        }
        sentence = format!("{}…", cut.trim_matches([' ', ',', ';', ':']));
    }
    let mut characters = sentence.chars();
    match characters.next() {
        Some(first) => first.to_uppercase().chain(characters).collect(),
        None => sentence,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENGLISH: &str = "# What's new

Intro text with a **bold** word that is not a bullet.

## Unreleased

### Improved

- **Unreleased thing**: not shipped yet.

## 0.6.0 — 2026-11-12

### New

- **Stack variants**: stack the same lights with other flats, darks or bias in one run. Create variants in the **Stack Variants…** dialog. See [Stack variants](/guide/stacking#stack-variants).
- A **stack queue**: line up several projects and let them be stacked one after another, for example overnight, while you keep working on something else and the Mac stays awake for the whole night.
- **Windows only:** **Show Mask** is Ctrl+Alt+K.
- The **Stretch** window has *italic* text, `code` and <kbd>B</kbd> keys; version 0.5 stays e.g. a number.
- **Wrapped**: this bullet
  continues on a second line. Second sentence.
- A bullet without any bold run.
- **Fifth**: five.
- **Sixth**: six.
- **Seventh**: seven.

### Fixed

- **Fix title**: fixed.

## 0.5.3 — 2026-11-11

### New

- **Older feature**: from an older version.
";

    const GERMAN: &str = "# Neuerungen

## Unveröffentlicht

### Verbessert

- **Noch nicht da**: kommt später.

## 0.6.0 — 2026-11-12

### Neu

- **Nur Windows:** **Maske anzeigen** ist Strg+Alt+K.
- **Stack-Varianten**: Stacke dieselben Lights mit anderen Flats. Siehe [Stack-Varianten](/de/guide/stacking#stack-varianten).
";

    fn entry(title: &str, summary: &str) -> WhatsNewEntry {
        WhatsNewEntry {
            title: title.to_owned(),
            summary: summary.to_owned(),
        }
    }

    fn mac(markdown: &str, version: &str) -> WhatsNewRelease {
        release(markdown, version, false, 6).expect("a dated section")
    }

    #[test]
    fn the_mac_only_marker_is_no_title_on_the_mac_and_its_lines_are_left_out_on_windows() {
        for marker in ["**Mac only:**", "**Nur Mac:**"] {
            let page = format!(
                "## 0.8.4 — 2026-11-27\n\n- {marker} **First**: one.\n- {marker} **Second**: two.\n- **Both**: three.\n"
            );
            assert_eq!(
                mac(&page, "0.8.4").entries,
                [
                    entry("First", "One."),
                    entry("Second", "Two."),
                    entry("Both", "Three.")
                ]
            );
            let windows = release(&page, "0.8.4", true, 6).unwrap();
            assert_eq!(windows.entries, [entry("Both", "Three.")]);
        }
    }

    #[test]
    fn finds_the_section_of_the_version() {
        let release = mac(ENGLISH, "0.5.3");
        assert_eq!(release.version, "0.5.3");
        assert_eq!(release.date, "2026-11-11");
        assert_eq!(
            release.entries,
            [entry("Older feature", "From an older version.")]
        );
    }

    #[test]
    fn falls_back_to_the_newest_dated_section_for_an_unknown_version() {
        let release = mac(ENGLISH, "9.9.9-dev");
        assert_eq!(release.version, "0.6.0");
        assert_eq!(release.date, "2026-11-12");
        // Unreleased has no date: it is never the fallback.
        assert!(
            !release
                .entries
                .iter()
                .any(|entry| entry.title == "Unreleased thing")
        );
    }

    #[test]
    fn title_is_the_first_bold_run_and_the_summary_the_first_sentence_after_it() {
        let release = mac(ENGLISH, "0.6.0");
        assert_eq!(
            release.entries[0],
            entry(
                "Stack variants",
                "Stack the same lights with other flats, darks or bias in one run."
            )
        );
    }

    #[test]
    fn a_long_sentence_is_cut_at_a_word_boundary() {
        let release = mac(ENGLISH, "0.6.0");
        let queue = release
            .entries
            .iter()
            .find(|entry| entry.title == "A stack queue")
            .unwrap();
        assert!(queue.summary.ends_with('…'));
        assert!(queue.summary.chars().count() <= SUMMARY_LIMIT + 1);
        assert!(queue.summary.starts_with(
            "Line up several projects and let them be stacked one after another, for example overnight, while"
        ));
        assert!(!queue.summary.trim_end_matches('…').ends_with(' '));
    }

    #[test]
    fn windows_only_bullets_are_skipped_unless_asked() {
        let release_mac = mac(ENGLISH, "0.6.0");
        assert!(
            !release_mac
                .entries
                .iter()
                .any(|entry| entry.title == "Windows only:" || entry.title == "Show Mask")
        );
        let windows = release(ENGLISH, "0.6.0", true, 6).unwrap();
        // On Windows the prefix is dropped: the next bold run is the title.
        assert!(
            windows
                .entries
                .contains(&entry("Show Mask", "Is Ctrl+Alt+K."))
        );
        assert!(
            !windows
                .entries
                .iter()
                .any(|entry| entry.title.starts_with("Windows only"))
        );
        let german = release(GERMAN, "0.6.0", true, 6).unwrap();
        assert_eq!(
            german.entries[0],
            entry("Maske anzeigen", "Ist Strg+Alt+K.")
        );
    }

    #[test]
    fn a_page_with_windows_line_endings_reads_the_same() {
        let crlf = ENGLISH.replace('\n', "\r\n");
        let from_crlf = mac(&crlf, "0.6.0");
        assert_eq!(from_crlf, mac(ENGLISH, "0.6.0"));
        assert_eq!(from_crlf.date, "2026-11-12");
    }

    #[test]
    fn markdown_is_stripped_from_the_summary() {
        let release = release(ENGLISH, "0.6.0", false, 10).unwrap();
        let stretch = release
            .entries
            .iter()
            .find(|entry| entry.title == "Stretch")
            .unwrap();
        assert_eq!(
            stretch.summary,
            "Window has italic text, code and B keys; version 0.5 stays e.g. a number."
        );
        let variants = &release.entries[0];
        assert!(!variants.summary.contains('['));
        assert!(!variants.summary.contains('*'));
    }

    #[test]
    fn a_colon_ends_the_short_sentence_without_being_part_of_it() {
        let markdown = "## 1.0.0 — 2026-01-01\n\n- A **Window** for stretching: shows the histogram and more.\n";
        // The bold run sits inside the lead phrase, so the whole phrase before the colon is the title.
        assert_eq!(
            mac(markdown, "1.0.0").entries[0],
            entry("A Window for stretching", "Shows the histogram and more.")
        );
    }

    #[test]
    fn a_link_in_the_first_sentence_keeps_its_text() {
        let markdown =
            "## 1.0.0 — 2026-01-01\n\n- **Title**: see [the guide](/guide/x) for more.\n";
        assert_eq!(
            mac(markdown, "1.0.0").entries[0].summary,
            "See the guide for more."
        );
    }

    #[test]
    fn bullets_without_a_bold_title_are_skipped_and_continuation_lines_join() {
        let release = release(ENGLISH, "0.6.0", false, 10).unwrap();
        assert!(
            !release
                .entries
                .iter()
                .any(|entry| entry.summary.contains("without any bold"))
        );
        let wrapped = release
            .entries
            .iter()
            .find(|entry| entry.title == "Wrapped")
            .unwrap();
        assert_eq!(wrapped.summary, "This bullet continues on a second line.");
    }

    #[test]
    fn a_bold_word_inside_the_lead_phrase_titles_the_entry_with_the_whole_phrase() {
        let page = "## 0.6.0 — 2026-11-12

- The **Catalog** mode of **Color Calibration** now works: it takes the colors of the stars from the catalog. More text.
- **Color Calibration** starts in the new **Automatic** mode: it uses the catalog colors.
";
        let release = mac(page, "0.6.0");
        let titles: Vec<&str> = release.entries.iter().map(|e| e.title.as_str()).collect();
        assert_eq!(
            titles,
            [
                "The Catalog mode of Color Calibration now works",
                "Color Calibration starts in the new Automatic mode"
            ]
        );
        assert_eq!(
            release.entries[0].summary,
            "It takes the colors of the stars from the catalog."
        );
    }

    #[test]
    fn at_most_six_entries_by_default() {
        let release = mac(ENGLISH, "0.6.0");
        let titles: Vec<&str> = release.entries.iter().map(|e| e.title.as_str()).collect();
        assert_eq!(
            titles,
            [
                "Stack variants",
                "A stack queue",
                "Stretch",
                "Wrapped",
                "Fifth",
                "Sixth"
            ]
        );
    }

    #[test]
    fn reads_the_german_page() {
        let release = mac(GERMAN, "0.6.0");
        assert_eq!(release.date, "2026-11-12");
        assert_eq!(
            release.entries,
            [entry(
                "Stack-Varianten",
                "Stacke dieselben Lights mit anderen Flats."
            )]
        );
    }

    #[test]
    fn a_page_without_a_dated_section_gives_none() {
        assert!(
            release(
                "# What's new\n\n## Unreleased\n\n- **X**: y.\n",
                "1.0.0",
                false,
                6
            )
            .is_none()
        );
        assert!(release("", "1.0.0", false, 6).is_none());
    }
}
