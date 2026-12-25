//! The colours of the report's paper (SIDEREA-228): the report is printed on white paper, so it uses the **light** appearance of Carbon.
//! The values are read from the checked-in copy of the Carbon tokens (`tauri/src/styles/carbon-tokens.css`, made by
//! `scripts/sync-carbon.sh`) when the crate is built, so SidereaDesign stays the only source of them; this file only says which token
//! each colour of the layout is.

use std::sync::LazyLock;

use super::pdf_layout::Color;

/// The Carbon token copy of the window, taken into the binary. The path is relative to this file and inside the same repository.
const TOKENS: &str = include_str!("../../../../tauri/src/styles/carbon-tokens.css");

/// The colours of the report. Every text colour has at least 4.5:1 on `paper` (a test checks it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Paper {
    /// Body text (`--text`).
    pub ink: Color,
    /// Secondary text (`--muted`).
    pub muted: Color,
    /// Rules and table lines (`--line`).
    pub line: Color,
    /// The tiles' ground (`--panel`).
    pub panel: Color,
    /// Rules, bars and the reference's accents, fills only (`--accent`).
    pub accent: Color,
    /// Small accent text (`--accent-ink`).
    pub accent_text: Color,
    /// Small warning text and the warning mark's disc (`--warning`).
    pub warning_text: Color,
    /// The paper itself and what is written on a warning disc (`--raised`, white in the light appearance).
    pub paper: Color,
}

impl Paper {
    /// Reads the light appearance out of the text of a token style sheet; the reason names the token that is missing or not `#rrggbb`.
    pub fn from_tokens(css: &str) -> Result<Paper, String> {
        let light = light_block(css)?;
        Ok(Paper {
            ink: token(light, "--text")?,
            muted: token(light, "--muted")?,
            line: token(light, "--line")?,
            panel: token(light, "--panel")?,
            accent: token(light, "--accent")?,
            accent_text: token(light, "--accent-ink")?,
            warning_text: token(light, "--warning")?,
            paper: token(light, "--raised")?,
        })
    }
}

/// The declarations between the braces of the `[data-theme="light"]` rule.
fn light_block(css: &str) -> Result<&str, String> {
    let selector = "[data-theme=\"light\"]";
    let after_selector = css
        .find(selector)
        .map(|at| &css[at + selector.len()..])
        .ok_or_else(|| format!("no {selector} block"))?;
    let open = after_selector
        .find('{')
        .ok_or_else(|| format!("the {selector} block has no opening brace"))?;
    let body = &after_selector[open + 1..];
    let close = body
        .find('}')
        .ok_or_else(|| format!("the {selector} block has no closing brace"))?;
    Ok(&body[..close])
}

/// The value of `--name: #rrggbb;` in a block of declarations.
pub(super) fn token(block: &str, name: &str) -> Result<Color, String> {
    let value = block
        .split(';')
        .find_map(|declaration| {
            let (key, value) = declaration.split_once(':')?;
            (key.trim() == name).then_some(value.trim())
        })
        .ok_or_else(|| format!("the light appearance has no {name}"))?;
    let digits = value.strip_prefix('#').filter(|digits| digits.len() == 6);
    digits
        .and_then(|digits| u32::from_str_radix(digits, 16).ok())
        .map(Color)
        .ok_or_else(|| format!("{name} is `{value}`, not #rrggbb"))
}

/// The colours of the report's paper, read once. A token that is missing makes the build's tests fail, never a report.
pub(super) fn paper() -> Paper {
    static PAPER: LazyLock<Paper> = LazyLock::new(|| {
        Paper::from_tokens(TOKENS).unwrap_or_else(|reason| {
            panic!("the report cannot read its colours from carbon-tokens.css: {reason}")
        })
    });
    *PAPER
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A style sheet in the shape of the generated one: the dark block is the default, the light one follows.
    const SAMPLE: &str = r#"
:root, [data-theme="dark"] {
  --text: #e8e3dc;
  --accent: #f0963c;
}

[data-theme="light"] {
  color-scheme: light;
  --text: #2a2622;
  --muted: #524e48;
  --line: #d6d1c9;
  --panel: #edeae4;
  --accent: #995615;
  --accent-ink: #844a12;
  --warning: #a84915;
  --raised: #ffffff;
}

[data-theme="redlight"] {
  --text: #ff5a40;
  --warning: #ff8a66;
}
"#;

    /// A token of the light appearance, read on its own (not through `Paper`), so a swapped name in the mapping shows.
    fn light(css: &str, name: &str) -> Color {
        token(light_block(css).unwrap(), name).unwrap()
    }

    #[test]
    fn takes_the_light_block_and_not_the_dark_or_red_one() {
        let paper = Paper::from_tokens(SAMPLE).unwrap();
        assert_eq!(paper.ink, Color(0x2A2622));
        assert_eq!(paper.accent, Color(0x995615));
        assert_eq!(paper.warning_text, Color(0xA84915));
        assert_eq!(paper.paper, Color(0xFFFFFF));
    }

    #[test]
    fn names_the_token_that_is_missing() {
        let without_panel = SAMPLE.replace("--panel: #edeae4;", "");
        let reason = Paper::from_tokens(&without_panel).unwrap_err();
        assert!(reason.contains("--panel"), "{reason}");
        let no_light = SAMPLE.replace("[data-theme=\"light\"]", "[data-theme=\"other\"]");
        assert!(Paper::from_tokens(&no_light).unwrap_err().contains("light"));
    }

    #[test]
    fn follows_the_checked_in_tokens_of_the_light_appearance() {
        let paper = paper();
        assert_eq!(paper.ink, light(TOKENS, "--text"));
        assert_eq!(paper.muted, light(TOKENS, "--muted"));
        assert_eq!(paper.line, light(TOKENS, "--line"));
        assert_eq!(paper.panel, light(TOKENS, "--panel"));
        assert_eq!(paper.accent, light(TOKENS, "--accent"));
        assert_eq!(paper.accent_text, light(TOKENS, "--accent-ink"));
        assert_eq!(paper.warning_text, light(TOKENS, "--warning"));
        assert_eq!(paper.paper, light(TOKENS, "--raised"));
    }

    fn channel(value: u8) -> f64 {
        let c = f64::from(value) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }

    /// WCAG relative luminance.
    fn luminance(colour: Color) -> f64 {
        let (r, g, b) = colour.rgb();
        0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
    }

    fn contrast(a: Color, b: Color) -> f64 {
        let (high, low) = (
            luminance(a).max(luminance(b)),
            luminance(a).min(luminance(b)),
        );
        (high + 0.05) / (low + 0.05)
    }

    #[test]
    fn measures_contrast_like_wcag() {
        assert!((contrast(Color(0x000000), Color(0xFFFFFF)) - 21.0).abs() < 1e-9);
        assert!((contrast(Color(0x777777), Color(0xFFFFFF)) - 4.48).abs() < 0.01);
    }

    #[test]
    fn every_text_colour_reads_on_the_paper() {
        let paper = paper();
        for (name, colour) in [
            ("ink", paper.ink),
            ("muted", paper.muted),
            ("accent_text", paper.accent_text),
            ("warning_text", paper.warning_text),
        ] {
            let ratio = contrast(colour, paper.paper);
            assert!(ratio >= 4.5, "{name} has {ratio:.2}:1 on the paper");
        }
        // The tiles carry ink and muted text on the panel colour, and the warning mark is white on its disc.
        assert!(contrast(paper.ink, paper.panel) >= 4.5);
        assert!(contrast(paper.muted, paper.panel) >= 4.5);
        assert!(contrast(paper.paper, paper.warning_text) >= 4.5);
    }
}
