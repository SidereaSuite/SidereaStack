//! Swift: `Overlay.swift`. What an export puts on top of the picture: blocks drawn in order, over an optional border. Pure data,
//! stored as JSON in presets and in the project, in the same shape the Swift app writes (`Codable` of the Swift types, so an
//! enum with a payload is `{"text": {"_0": …}}` and a UUID is written upper case).

use crate::l10n::{tr, trf};
use std::fmt;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::logo::OverlayLogoDecoder;

/// Where on the picture a block sits. The nine points of a 3 x 3 grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OverlayAnchor {
    TopLeading,
    Top,
    TopTrailing,
    Leading,
    Center,
    Trailing,
    BottomLeading,
    Bottom,
    BottomTrailing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Horizontal {
    Leading,
    Center,
    Trailing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Vertical {
    Top,
    Center,
    Bottom,
}

impl OverlayAnchor {
    pub const ALL: [OverlayAnchor; 9] = [
        OverlayAnchor::TopLeading,
        OverlayAnchor::Top,
        OverlayAnchor::TopTrailing,
        OverlayAnchor::Leading,
        OverlayAnchor::Center,
        OverlayAnchor::Trailing,
        OverlayAnchor::BottomLeading,
        OverlayAnchor::Bottom,
        OverlayAnchor::BottomTrailing,
    ];

    pub(crate) fn horizontal(self) -> Horizontal {
        match self {
            OverlayAnchor::TopLeading | OverlayAnchor::Leading | OverlayAnchor::BottomLeading => {
                Horizontal::Leading
            }
            OverlayAnchor::Top | OverlayAnchor::Center | OverlayAnchor::Bottom => {
                Horizontal::Center
            }
            OverlayAnchor::TopTrailing
            | OverlayAnchor::Trailing
            | OverlayAnchor::BottomTrailing => Horizontal::Trailing,
        }
    }

    pub(crate) fn vertical(self) -> Vertical {
        match self {
            OverlayAnchor::TopLeading | OverlayAnchor::Top | OverlayAnchor::TopTrailing => {
                Vertical::Top
            }
            OverlayAnchor::Leading | OverlayAnchor::Center | OverlayAnchor::Trailing => {
                Vertical::Center
            }
            OverlayAnchor::BottomLeading
            | OverlayAnchor::Bottom
            | OverlayAnchor::BottomTrailing => Vertical::Bottom,
        }
    }
}

/// sRGB, each component 0...1.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OverlayColor {
    pub red: f64,
    pub green: f64,
    pub blue: f64,
    pub alpha: f64,
}

impl OverlayColor {
    pub const WHITE: OverlayColor = OverlayColor::rgb(1.0, 1.0, 1.0);
    pub const BLACK: OverlayColor = OverlayColor::rgb(0.0, 0.0, 0.0);

    pub const fn rgb(red: f64, green: f64, blue: f64) -> OverlayColor {
        OverlayColor {
            red,
            green,
            blue,
            alpha: 1.0,
        }
    }

    pub const fn new(red: f64, green: f64, blue: f64, alpha: f64) -> OverlayColor {
        OverlayColor {
            red,
            green,
            blue,
            alpha,
        }
    }
}

/// What an anchor refers to when the overlay has a border.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OverlayReference {
    /// The picture; the border lies outside the anchor grid.
    Image,
    /// The whole output, border included (text in the border).
    Canvas,
}

/// Position and size of a block, independent of the resolution: every length is a percentage of the image height (the picture
/// without a border), so an overlay looks the same at 2048 px and at the original size.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayPlacement {
    pub anchor: OverlayAnchor,
    pub reference: OverlayReference,
    /// Distance from the anchored edge, % of the image height. Toward the inside of the picture for an edge anchor; for the
    /// centered axis of an anchor it shifts right (`margin_x`) or down (`margin_y`).
    pub margin_x: f64,
    pub margin_y: f64,
    /// Text: the font size. Logo: the height. % of the image height.
    pub size: f64,
}

impl Default for OverlayPlacement {
    fn default() -> OverlayPlacement {
        OverlayPlacement {
            anchor: OverlayAnchor::BottomLeading,
            reference: OverlayReference::Image,
            margin_x: 2.0,
            margin_y: 2.0,
            size: 2.0,
        }
    }
}

impl OverlayPlacement {
    /// The limit of a margin, % of the image height: far enough to put a block outside the picture, not to lose it.
    pub const MARGIN_RANGE: std::ops::RangeInclusive<f64> = -100.0..=100.0;

    pub fn new(
        anchor: OverlayAnchor,
        reference: OverlayReference,
        margin_x: f64,
        margin_y: f64,
        size: f64,
    ) -> OverlayPlacement {
        OverlayPlacement {
            anchor,
            reference,
            margin_x,
            margin_y,
            size,
        }
    }

    /// The placement after the block moved on the picture by this much, % of the image height, right and down positive. The
    /// anchor stays; the margins change in the direction that moves the block that way (a trailing or bottom anchor measures its
    /// margin from the other side). Rounded to 0.01 so repeated nudges leave no float noise.
    pub fn moved(&self, right_by: f64, down_by: f64) -> OverlayPlacement {
        fn tidy(value: f64) -> f64 {
            ((value * 100.0).round() / 100.0).clamp(
                *OverlayPlacement::MARGIN_RANGE.start(),
                *OverlayPlacement::MARGIN_RANGE.end(),
            )
        }
        let mut result = *self;
        let dx = if self.anchor.horizontal() == Horizontal::Trailing {
            -right_by
        } else {
            right_by
        };
        let dy = if self.anchor.vertical() == Vertical::Bottom {
            -down_by
        } else {
            down_by
        };
        result.margin_x = tidy(self.margin_x + dx);
        result.margin_y = tidy(self.margin_y + dy);
        result
    }

    /// How far right and down of `other` this placement puts the block on the picture, % of the image height: what `moved`
    /// added. Zero for a placement with another anchor or reference, which cannot be compared margin by margin.
    pub fn screen_offset(&self, other: &OverlayPlacement) -> (f64, f64) {
        if self.anchor != other.anchor || self.reference != other.reference {
            return (0.0, 0.0);
        }
        let (x, y) = (
            self.margin_x - other.margin_x,
            self.margin_y - other.margin_y,
        );
        (
            if self.anchor.horizontal() == Horizontal::Trailing {
                -x
            } else {
                x
            },
            if self.anchor.vertical() == Vertical::Bottom {
                -y
            } else {
                y
            },
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OverlayTextAlignment {
    Leading,
    Center,
    Trailing,
}

/// A shadow under the text. Lengths in % of the image height.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayShadow {
    pub offset_x: f64,
    pub offset_y: f64,
    pub blur: f64,
    pub color: OverlayColor,
}

impl Default for OverlayShadow {
    fn default() -> OverlayShadow {
        OverlayShadow {
            offset_x: 0.1,
            offset_y: 0.1,
            blur: 0.2,
            color: OverlayColor::new(0.0, 0.0, 0.0, 0.8),
        }
    }
}

/// An outline around the glyphs. Width in % of the image height.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OverlayOutline {
    pub width: f64,
    pub color: OverlayColor,
}

impl Default for OverlayOutline {
    fn default() -> OverlayOutline {
        OverlayOutline {
            width: 0.1,
            color: OverlayColor::BLACK,
        }
    }
}

/// The font family the bundled font answers to. Swift's default is "Helvetica Neue", a system font of the Mac; the Rust core
/// draws with the bundled IBM Plex Sans (the Carbon design font) on every platform, so a new block names it.
pub const BUNDLED_FONT_FAMILY: &str = "IBM Plex Sans";

/// Free text with placeholders (`{Objekt}`, see `OverlayPlaceholder`), one block of one style.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayText {
    /// Lines separated by `\n`.
    pub text: String,
    pub font_family: String,
    /// The face within the family ("Regular", "Bold"; the bundled font has these two, a style naming "bold" picks the bold one).
    pub font_style: String,
    pub color: OverlayColor,
    /// Line height as a multiple of the font size.
    pub line_spacing: f64,
    pub alignment: OverlayTextAlignment,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shadow: Option<OverlayShadow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outline: Option<OverlayOutline>,
}

impl Default for OverlayText {
    fn default() -> OverlayText {
        OverlayText {
            text: String::new(),
            font_family: BUNDLED_FONT_FAMILY.to_string(),
            font_style: "Regular".to_string(),
            color: OverlayColor::WHITE,
            line_spacing: 1.2,
            alignment: OverlayTextAlignment::Leading,
            shadow: None,
            outline: None,
        }
    }
}

impl OverlayText {
    pub fn with_text(text: impl Into<String>) -> OverlayText {
        OverlayText {
            text: text.into(),
            ..OverlayText::default()
        }
    }
}

mod base64_data {
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(data: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&STANDARD.encode(data))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<u8>, D::Error> {
        let text = String::deserialize(deserializer)?;
        STANDARD.decode(text).map_err(serde::de::Error::custom)
    }
}

/// A picture placed on the image: a signature or a logo. The file is embedded (not a path), so a preset file works on
/// another computer. Position and height are the block's `OverlayPlacement` (`size` is the height).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayLogo {
    /// The embedded image file (PNG with transparency, also JPEG), as the user picked it; base64 in the JSON.
    #[serde(with = "base64_data")]
    pub image_data: Vec<u8>,
    /// Width divided by height, kept so the layout needs no decoding.
    pub aspect_ratio: f64,
    /// 0...1, multiplies the picture's own transparency.
    pub opacity: f64,
    /// Paints every visible pixel in this color, keeping the picture's transparency (a black signature on a dark sky). Its own
    /// alpha is ignored; use `opacity`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tint: Option<OverlayColor>,
}

impl OverlayLogo {
    /// Larger files are refused: they would be embedded in every preset and project.
    pub const MAX_EMBEDDED_BYTES: usize = 2_000_000;

    /// Larger pictures (width x height) are refused: a well-compressing PNG under `MAX_EMBEDDED_BYTES` can hold tens of
    /// megapixels, and the logo is decoded on every apply and live-preview update. A pixel count, not a long side, because the
    /// memory follows the area.
    pub const MAX_PIXELS: usize = 16_000_000;

    pub fn new(
        aspect_ratio: f64,
        image_data: Vec<u8>,
        opacity: f64,
        tint: Option<OverlayColor>,
    ) -> OverlayLogo {
        OverlayLogo {
            image_data,
            aspect_ratio,
            opacity,
            tint,
        }
    }

    /// The logo of a picked file. Fails when the file is too large or `decoder` cannot read it.
    pub fn from_file(
        image_data: Vec<u8>,
        decoder: &dyn OverlayLogoDecoder,
        opacity: f64,
        tint: Option<OverlayColor>,
    ) -> Result<OverlayLogo, OverlayLogoError> {
        if image_data.len() > Self::MAX_EMBEDDED_BYTES {
            return Err(OverlayLogoError::TooLarge {
                bytes: image_data.len(),
                limit: Self::MAX_EMBEDDED_BYTES,
            });
        }
        let bitmap = decoder
            .decode(&image_data)
            .ok_or(OverlayLogoError::Unreadable)?;
        // Divide instead of multiplying: no overflow for absurd sizes from a foreign decoder.
        if bitmap.width() > Self::MAX_PIXELS / bitmap.height() {
            return Err(OverlayLogoError::TooManyPixels {
                width: bitmap.width(),
                height: bitmap.height(),
                limit: Self::MAX_PIXELS,
            });
        }
        Ok(OverlayLogo::new(
            bitmap.width() as f64 / bitmap.height() as f64,
            image_data,
            opacity,
            tint,
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverlayLogoError {
    TooLarge {
        bytes: usize,
        limit: usize,
    },
    TooManyPixels {
        width: usize,
        height: usize,
        limit: usize,
    },
    Unreadable,
}

/// "2.0 MB" like Foundation's `ByteCountFormatter` in its file style (decimal units, one decimal below 10).
fn byte_count(bytes: usize) -> String {
    let megabytes = bytes as f64 / 1_000_000.0;
    if bytes >= 1_000_000 {
        if megabytes >= 10.0 {
            format!("{} MB", megabytes.round() as u64)
        } else {
            format!("{megabytes:.1} MB")
        }
    } else if bytes >= 1000 {
        format!("{} KB", (bytes as f64 / 1000.0).round() as u64)
    } else {
        format!("{bytes} bytes")
    }
}

impl fmt::Display for OverlayLogoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OverlayLogoError::TooLarge { bytes, limit } => f.write_str(&trf(
                "The logo file is too large (%@). Use a picture of at most %@.",
                &[&byte_count(*bytes), &byte_count(*limit)],
            )),
            OverlayLogoError::TooManyPixels {
                width,
                height,
                limit,
            } => f.write_str(&trf(
                "The logo is %lld × %lld pixels; at most %lld megapixels are allowed. Save it smaller and pick it again.",
                &[width, height, &(limit / 1_000_000)],
            )),
            OverlayLogoError::Unreadable => {
                f.write_str(&tr("The logo file could not be read as a picture."))
            }
        }
    }
}

impl std::error::Error for OverlayLogoError {}

/// What a block draws.
#[derive(Debug, Clone, PartialEq)]
pub enum OverlayContent {
    Text(OverlayText),
    Logo(OverlayLogo),
}

/// Swift writes an enum with a payload as `{"text": {"_0": …}}`.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum ContentRepr {
    Text {
        #[serde(rename = "_0")]
        value: OverlayText,
    },
    Logo {
        #[serde(rename = "_0")]
        value: OverlayLogo,
    },
}

impl From<ContentRepr> for OverlayContent {
    fn from(repr: ContentRepr) -> OverlayContent {
        match repr {
            ContentRepr::Text { value } => OverlayContent::Text(value),
            ContentRepr::Logo { value } => OverlayContent::Logo(value),
        }
    }
}

impl From<OverlayContent> for ContentRepr {
    fn from(content: OverlayContent) -> ContentRepr {
        match content {
            OverlayContent::Text(value) => ContentRepr::Text { value },
            OverlayContent::Logo(value) => ContentRepr::Logo { value },
        }
    }
}

impl Serialize for OverlayContent {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        ContentRepr::from(self.clone()).serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for OverlayContent {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        ContentRepr::deserialize(deserializer).map(OverlayContent::from)
    }
}

pub(crate) mod uuid_upper {
    use serde::{Deserialize, Deserializer, Serializer};
    use uuid::Uuid;

    pub fn serialize<S: Serializer>(id: &Uuid, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&id.hyphenated().to_string().to_uppercase())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Uuid, D::Error> {
        let text = String::deserialize(deserializer)?;
        Uuid::parse_str(&text).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OverlayBlock {
    #[serde(with = "uuid_upper")]
    pub id: Uuid,
    pub placement: OverlayPlacement,
    pub content: OverlayContent,
}

impl OverlayBlock {
    pub fn new(placement: OverlayPlacement, content: OverlayContent) -> OverlayBlock {
        OverlayBlock {
            id: Uuid::new_v4(),
            placement,
            content,
        }
    }
}

/// A border around the picture. The picture is not cropped: the output grows by the widths. % of the image height.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OverlayBorder {
    pub color: OverlayColor,
    pub top: f64,
    pub leading: f64,
    pub bottom: f64,
    pub trailing: f64,
}

impl OverlayBorder {
    /// The widths a border may have, in % of the image height. `Overlay::border_pixels` caps a stored width to it, so an overlay
    /// from a project or an imported preset with any number in it never makes a huge canvas.
    pub const WIDTH_RANGE: std::ops::RangeInclusive<f64> = 0.0..=50.0;

    pub fn new(
        color: OverlayColor,
        top: f64,
        leading: f64,
        bottom: f64,
        trailing: f64,
    ) -> OverlayBorder {
        OverlayBorder {
            color,
            top,
            leading,
            bottom,
            trailing,
        }
    }

    /// The same width on every side.
    pub fn all(color: OverlayColor, width: f64) -> OverlayBorder {
        OverlayBorder::new(color, width, width, width, width)
    }
}

impl Default for OverlayBorder {
    fn default() -> OverlayBorder {
        OverlayBorder::all(OverlayColor::BLACK, 0.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverlayError {
    /// The file was written by a newer version of the app than this one.
    NewerVersion { found: u32, supported: u32 },
    /// The text is no overlay.
    Unreadable(String),
}

impl fmt::Display for OverlayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OverlayError::NewerVersion { found, .. } => f.write_str(&trf(
                "This overlay was saved by a newer version of Siderea Stack (overlay format %lld) and cannot be read by this one.",
                &[found],
            )),
            OverlayError::Unreadable(detail) => {
                write!(f, "The overlay could not be read: {detail}")
            }
        }
    }
}

impl std::error::Error for OverlayError {}

/// The border widths of an overlay in whole pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BorderPixels {
    pub top: usize,
    pub leading: usize,
    pub bottom: usize,
    pub trailing: usize,
}

/// What an export puts on top of the picture: blocks drawn in order, over an optional border. Drawing is the compositor's job;
/// the arithmetic is `OverlayLayout`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Overlay {
    pub version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border: Option<OverlayBorder>,
    pub blocks: Vec<OverlayBlock>,
}

impl Default for Overlay {
    fn default() -> Overlay {
        Overlay::new(None, Vec::new())
    }
}

impl Overlay {
    pub const CURRENT_VERSION: u32 = 1;

    pub fn new(border: Option<OverlayBorder>, blocks: Vec<OverlayBlock>) -> Overlay {
        Overlay {
            version: Self::CURRENT_VERSION,
            border,
            blocks,
        }
    }

    /// The border widths in pixels for a picture of this height, rounded to whole pixels.
    pub fn border_pixels(&self, image_height: usize) -> BorderPixels {
        let Some(border) = &self.border else {
            return BorderPixels {
                top: 0,
                leading: 0,
                bottom: 0,
                trailing: 0,
            };
        };
        let pixels = |percent: f64| -> usize {
            // NaN counts as no border; anything else, infinite ones included, is capped to `OverlayBorder::WIDTH_RANGE`.
            if percent.is_nan() {
                return 0;
            }
            let capped = percent.clamp(
                *OverlayBorder::WIDTH_RANGE.start(),
                *OverlayBorder::WIDTH_RANGE.end(),
            );
            (capped / 100.0 * image_height as f64).round() as usize
        };
        BorderPixels {
            top: pixels(border.top),
            leading: pixels(border.leading),
            bottom: pixels(border.bottom),
            trailing: pixels(border.trailing),
        }
    }

    /// The size of the exported picture: the picture plus the border (the picture is never cropped).
    pub fn canvas_size(&self, image_width: usize, image_height: usize) -> (usize, usize) {
        let border = self.border_pixels(image_height);
        (
            image_width + border.leading + border.trailing,
            image_height + border.top + border.bottom,
        )
    }

    /// The JSON text of the overlay, keys sorted and indented.
    pub fn encoded(&self) -> Result<Vec<u8>, OverlayError> {
        let value =
            serde_json::to_value(self).map_err(|e| OverlayError::Unreadable(e.to_string()))?;
        serde_json::to_vec_pretty(&value).map_err(|e| OverlayError::Unreadable(e.to_string()))
    }

    /// Reads a stored overlay; refuses one from a newer format version with `OverlayError::NewerVersion`. A preset file does not
    /// come through here: it accepts a newer version and reports what it ignored (`OverlayPresetFile::decoded`).
    pub fn decoded(data: &[u8]) -> Result<Overlay, OverlayError> {
        // The version comes first: a newer file may not fit this version's model, and the decoding error would hide the cause.
        #[derive(Deserialize)]
        struct VersionProbe {
            version: Option<u32>,
        }
        if let Ok(VersionProbe {
            version: Some(found),
        }) = serde_json::from_slice(data)
            && found > Self::CURRENT_VERSION
        {
            return Err(OverlayError::NewerVersion {
                found,
                supported: Self::CURRENT_VERSION,
            });
        }
        serde_json::from_slice(data).map_err(|e| OverlayError::Unreadable(e.to_string()))
    }
}
