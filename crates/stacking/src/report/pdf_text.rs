//! Swift: `PDFFont.swift` (SIDEREA-145). The text side of the PDF: one face of the bundled IBM Plex Sans, text resolved to what the face has
//! glyphs for and shaped by harfrust (kerning and ligatures; the Swift writer took one glyph per character), measured in font units so a
//! width is the same on every platform.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::ops::Range;
use std::rc::Rc;

use harfrust::{Buffer, Font, ShapeOptions, ShaperFont};

/// One glyph of a shaped text: its id, its advance and offsets in font units, and the part of the original text it stands for.
#[derive(Debug, Clone)]
pub(super) struct ShapedGlyph {
    pub id: u32,
    pub x_advance: i32,
    pub x_offset: i32,
    pub y_offset: i32,
    /// Bytes of the text as it was written (before a character was replaced), for the ToUnicode map.
    pub text_range: Range<usize>,
}

/// A text as the face draws it.
#[derive(Debug)]
pub(super) struct Shaped {
    pub glyphs: Vec<ShapedGlyph>,
    /// The width: the sum of the advances, in font units.
    pub width_units: i64,
}

/// Characters the font lacks and what is drawn instead (the first of the list the font has).
const STAND_INS: &[(u32, &[u32])] = &[
    (0x00A0, &[0x20]),
    (0x202F, &[0x20]),
    (0x2009, &[0x20]),
    (0x2007, &[0x20]),
    (0x2002, &[0x20]),
    (0x2003, &[0x20]),
    (0x2008, &[0x20]),
    (0x200A, &[0x20]),
    (0x2010, &[0x2D]),
    (0x2011, &[0x2D]),
    (0x2012, &[0x2013, 0x2D]),
    (0x2212, &[0x2013, 0x2D]),
    (0x2032, &[0x27]),
    (0x2033, &[0x22]),
    (0x2018, &[0x27]),
    (0x2019, &[0x27]),
    (0x201C, &[0x22]),
    (0x201D, &[0x22]),
    (0x2022, &[0xB7, 0x2A]),
    (0x2215, &[0x2F]),
    (0x2044, &[0x2F]),
    (0x25B8, &[0x203A, 0x3E]),
    (0x25B6, &[0x203A, 0x3E]),
    (0x2192, &[0x2D, 0x3E]),
];

/// Characters that are not drawn at all: zero-width and format characters.
fn is_invisible(scalar: u32) -> bool {
    matches!(scalar, 0x200B | 0x200C | 0x200D | 0x2060 | 0xFEFF | 0xAD)
        || (0xFE00..=0xFE0F).contains(&scalar)
        || (0x200E..=0x200F).contains(&scalar)
        || (0x202A..=0x202E).contains(&scalar)
}

/// A face of the font for measuring and drawing.
pub(super) struct PdfFace<'a> {
    shaper: ShaperFont<'a, 'a>,
    units_per_em: f64,
    cache: RefCell<HashMap<String, Rc<Shaped>>>,
    missing: RefCell<BTreeSet<char>>,
}

impl<'a> PdfFace<'a> {
    pub fn new(font: &'a Font) -> PdfFace<'a> {
        PdfFace {
            shaper: ShaperFont::new(font),
            units_per_em: f64::from(font.units_per_em()),
            cache: RefCell::new(HashMap::new()),
            missing: RefCell::new(BTreeSet::new()),
        }
    }

    pub fn units_per_em(&self) -> f64 {
        self.units_per_em
    }

    /// Characters the font has no glyph for and no stand-in; they are drawn as a question mark.
    pub fn missing_characters(&self) -> BTreeSet<char> {
        self.missing.borrow().clone()
    }

    fn has_glyph(&self, scalar: u32) -> bool {
        self.shaper.nominal_glyph(scalar).is_some()
    }

    /// The text the face can draw, with where each of its characters comes from in `text`: format characters are dropped, tab and line
    /// breaks become a space, a character the font lacks becomes its stand-in or a question mark (and is reported as missing).
    fn resolve(&self, text: &str) -> (String, Vec<(usize, Range<usize>)>) {
        let mut resolved = String::with_capacity(text.len());
        let mut origins: Vec<(usize, Range<usize>)> = Vec::with_capacity(text.len());
        for (start, character) in text.char_indices() {
            let value = character as u32;
            if is_invisible(value) {
                continue;
            }
            let range = start..start + character.len_utf8();
            let drawn = if matches!(value, 0x09 | 0x0A | 0x0D) {
                ' '
            } else if self.has_glyph(value) {
                character
            } else if let Some(stand) = STAND_INS
                .iter()
                .find(|(from, _)| *from == value)
                .and_then(|(_, list)| list.iter().copied().find(|code| self.has_glyph(*code)))
                .and_then(char::from_u32)
            {
                stand
            } else {
                self.missing.borrow_mut().insert(character);
                '?'
            };
            origins.push((resolved.len(), range));
            resolved.push(drawn);
        }
        (resolved, origins)
    }

    /// The glyphs for `text` and their width. Shaped once for every text.
    pub fn shape(&self, text: &str) -> Rc<Shaped> {
        if let Some(found) = self.cache.borrow().get(text) {
            return Rc::clone(found);
        }
        let (resolved, origins) = self.resolve(text);
        let mut glyphs = Vec::new();
        let mut width_units = 0i64;
        if !resolved.is_empty() {
            let mut buffer = Buffer::new();
            buffer.push_str(&resolved);
            buffer.guess_segment_properties();
            // A text the shaper refuses (it cannot happen for the bundled fonts) is drawn as empty.
            if harfrust::shape(&self.shaper, &mut buffer, ShapeOptions::new()).is_ok() {
                let infos = buffer.glyph_infos();
                let positions = buffer.glyph_positions();
                for (index, (info, position)) in infos.iter().zip(positions).enumerate() {
                    let cluster = info.cluster as usize;
                    let next = infos[index + 1..]
                        .iter()
                        .map(|other| other.cluster as usize)
                        .find(|other| *other != cluster)
                        .unwrap_or(resolved.len());
                    let first = origins.partition_point(|(at, _)| *at < cluster);
                    let after = origins.partition_point(|(at, _)| *at < next);
                    let start = origins
                        .get(first)
                        .map_or(text.len(), |(_, range)| range.start);
                    let end = if after > first {
                        origins[after - 1].1.end
                    } else {
                        start
                    };
                    glyphs.push(ShapedGlyph {
                        id: info.glyph_id,
                        x_advance: position.x_advance,
                        x_offset: position.x_offset,
                        y_offset: position.y_offset,
                        text_range: start..end,
                    });
                    width_units += i64::from(position.x_advance);
                }
            }
        }
        let shaped = Rc::new(Shaped {
            glyphs,
            width_units,
        });
        self.cache
            .borrow_mut()
            .insert(text.to_string(), Rc::clone(&shaped));
        shaped
    }

    /// The width of `text` in points at `size`.
    pub fn width(&self, text: &str, size: f64) -> f64 {
        self.shape(text).width_units as f64 * size / self.units_per_em
    }
}
