//! Reads a frame report PDF back for `report_pdf.rs` (Swift: `PDFTestSupport.swift`): the pages' marked content with the text and the position
//! of every run, the structure tree with its attributes and the parent tree. The reading is lopdf's; the text of a run is decoded with the
//! ToUnicode map of its font.
#![allow(dead_code)]

use std::collections::BTreeMap;

use lopdf::content::Content;
use lopdf::{Dictionary, Document, Object, ObjectId};

/// One text object (`BT … ET`): where its baseline starts (y counted from the top of the page) and what it says.
#[derive(Debug, Clone)]
pub struct Run {
    pub x: f64,
    pub y: f64,
    pub size: f64,
    pub text: String,
}

/// One marked-content sequence of a page: content (with an MCID) or an artifact.
#[derive(Debug, Clone, Default)]
pub struct Marked {
    pub mcid: Option<i64>,
    pub is_artifact: bool,
    /// The artifact's `/Type` and `/Subtype`.
    pub artifact_type: Option<String>,
    pub artifact_subtype: Option<String>,
    pub actual_text: Option<String>,
    pub runs: Vec<Run>,
}

impl Marked {
    /// What is drawn: the lines of the runs, joined by a space.
    pub fn drawn_text(&self) -> String {
        self.runs
            .iter()
            .map(|run| run.text.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// What a reader takes it to say: its ActualText, or what is drawn.
    pub fn text(&self) -> String {
        self.actual_text
            .clone()
            .unwrap_or_else(|| self.drawn_text())
    }
}

/// An element of the structure tree.
#[derive(Debug, Clone)]
pub struct Node {
    pub number: ObjectId,
    pub role: String,
    pub children: Vec<Node>,
    /// The marked content it holds directly: (page index, MCID).
    pub content: Vec<(usize, i64)>,
    pub attributes: BTreeMap<String, Object>,
    pub title: Option<String>,
}

impl Node {
    pub fn descendants(&self) -> Vec<&Node> {
        let mut all = Vec::new();
        for child in &self.children {
            all.push(child);
            all.extend(child.descendants());
        }
        all
    }

    pub fn scope(&self) -> Option<String> {
        self.attributes
            .get("Scope")
            .and_then(|value| value.as_name().ok())
            .map(|name| String::from_utf8_lossy(name).into_owned())
    }

    pub fn col_span(&self) -> Option<i64> {
        self.attributes
            .get("ColSpan")
            .and_then(|value| value.as_i64().ok())
    }

    pub fn page_set(&self) -> Vec<usize> {
        let mut pages: Vec<usize> = self.content.iter().map(|(page, _)| *page).collect();
        pages.sort_unstable();
        pages.dedup();
        pages
    }
}

pub struct PdfFile {
    pub doc: Document,
    pub bytes: Vec<u8>,
    pub pages: Vec<ObjectId>,
    /// Per page, the font resource name → its ToUnicode map.
    fonts: Vec<BTreeMap<Vec<u8>, BTreeMap<u16, String>>>,
}

fn text_of(object: &Object) -> Option<String> {
    match object {
        Object::String(bytes, _) => Some(decode_text_string(bytes)),
        Object::Name(name) => Some(String::from_utf8_lossy(name).into_owned()),
        _ => None,
    }
}

fn decode_text_string(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let units: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_be_bytes(*pair))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    }
}

fn number(object: &Object) -> f64 {
    match object {
        Object::Integer(value) => *value as f64,
        Object::Real(value) => *value,
        _ => 0.0,
    }
}

fn hex_units(token: &str) -> String {
    let digits: Vec<u16> = token
        .as_bytes()
        .chunks(4)
        .filter_map(|chunk| u16::from_str_radix(std::str::from_utf8(chunk).ok()?, 16).ok())
        .collect();
    String::from_utf16_lossy(&digits)
}

/// The glyph → text map of a ToUnicode CMap (`bfchar` and `bfrange`).
fn parse_to_unicode(cmap: &str) -> BTreeMap<u16, String> {
    let mut map = BTreeMap::new();
    let mut rest = cmap;
    while let Some(start) = rest.find("beginbf") {
        let after = &rest[start..];
        let is_range = after.starts_with("beginbfrange");
        let end_marker = if is_range { "endbfrange" } else { "endbfchar" };
        let body_start = after.find('\n').map_or(0, |at| at + 1);
        let end = after.find(end_marker).unwrap_or(after.len());
        let body = &after[body_start.min(end)..end];
        // Tokens: <hex> or [ … ].
        let mut tokens: Vec<String> = Vec::new();
        let mut chars = body.chars().peekable();
        while let Some(character) = chars.next() {
            match character {
                '<' => {
                    let mut token = String::new();
                    for next in chars.by_ref() {
                        if next == '>' {
                            break;
                        }
                        token.push(next);
                    }
                    tokens.push(token);
                }
                '[' => tokens.push("[".to_string()),
                ']' => tokens.push("]".to_string()),
                _ => {}
            }
        }
        if is_range {
            let mut index = 0;
            while index + 2 < tokens.len() {
                let low = u32::from_str_radix(&tokens[index], 16).unwrap_or(0);
                let high = u32::from_str_radix(&tokens[index + 1], 16).unwrap_or(0);
                if tokens[index + 2] == "[" {
                    let mut at = index + 3;
                    let mut code = low;
                    while at < tokens.len() && tokens[at] != "]" {
                        map.insert(code as u16, hex_units(&tokens[at]));
                        code += 1;
                        at += 1;
                    }
                    index = at + 1;
                } else {
                    let base = hex_units(&tokens[index + 2]);
                    for code in low..=high {
                        let mut text = base.clone();
                        if let Some(last) = text.pop() {
                            text.push(char::from_u32(last as u32 + code - low).unwrap_or(last));
                        }
                        map.insert(code as u16, text);
                    }
                    index += 3;
                }
            }
        } else {
            for pair in tokens.as_chunks::<2>().0 {
                let code = u32::from_str_radix(&pair[0], 16).unwrap_or(0) as u16;
                map.insert(code, hex_units(&pair[1]));
            }
        }
        rest = &after[end.min(after.len())..];
        if let Some(skip) = rest.find('\n') {
            rest = &rest[skip..];
        } else {
            break;
        }
    }
    map
}

impl PdfFile {
    pub fn load(bytes: &[u8]) -> PdfFile {
        let doc = Document::load_mem(bytes).expect("the file is a PDF lopdf can read");
        let pages: Vec<ObjectId> = doc.get_pages().values().copied().collect();
        let fonts = pages
            .iter()
            .map(|page| Self::page_fonts(&doc, *page))
            .collect();
        PdfFile {
            doc,
            bytes: bytes.to_vec(),
            pages,
            fonts,
        }
    }

    fn resolve<'a>(doc: &'a Document, object: &'a Object) -> &'a Object {
        match object {
            Object::Reference(id) => doc.get_object(*id).unwrap_or(object),
            other => other,
        }
    }

    fn page_fonts(doc: &Document, page: ObjectId) -> BTreeMap<Vec<u8>, BTreeMap<u16, String>> {
        let mut fonts = BTreeMap::new();
        let Ok(dict) = doc.get_dictionary(page) else {
            return fonts;
        };
        let Some(resources) = dict
            .get(b"Resources")
            .ok()
            .map(|object| Self::resolve(doc, object))
            .and_then(|object| object.as_dict().ok())
        else {
            return fonts;
        };
        let Some(font_dict) = resources
            .get(b"Font")
            .ok()
            .map(|object| Self::resolve(doc, object))
            .and_then(|object| object.as_dict().ok())
        else {
            return fonts;
        };
        for (name, entry) in font_dict.iter() {
            let Some(font) = Self::resolve(doc, entry).as_dict().ok() else {
                continue;
            };
            let map = font
                .get(b"ToUnicode")
                .ok()
                .map(|object| Self::resolve(doc, object))
                .and_then(|object| object.as_stream().ok())
                .and_then(|stream| stream.decompressed_content().ok())
                .map(|content| parse_to_unicode(&String::from_utf8_lossy(&content)))
                .unwrap_or_default();
            fonts.insert(name.clone(), map);
        }
        fonts
    }

    pub fn catalog(&self) -> &Dictionary {
        let root = self
            .doc
            .trailer
            .get(b"Root")
            .and_then(Object::as_reference)
            .expect("the trailer names the catalog");
        self.doc.get_dictionary(root).expect("the catalog")
    }

    pub fn dictionary_of<'a>(&'a self, object: &'a Object) -> Option<&'a Dictionary> {
        Self::resolve(&self.doc, object).as_dict().ok()
    }

    pub fn page(&self, index: usize) -> &Dictionary {
        self.doc.get_dictionary(self.pages[index]).expect("a page")
    }

    pub fn page_index(&self, id: ObjectId) -> Option<usize> {
        self.pages.iter().position(|page| *page == id)
    }

    /// The decoded operators of a page's content stream.
    pub fn operations(&self, index: usize) -> Vec<lopdf::content::Operation> {
        let bytes = self.doc.get_page_content(self.pages[index]);
        Content::decode(&bytes)
            .expect("a content stream")
            .operations
    }

    /// The marked-content sequences of a page in the order drawn, and the operators that are drawn outside any (there must be none).
    pub fn marked(&self, index: usize) -> (Vec<Marked>, Vec<String>) {
        let mut sequences: Vec<Marked> = Vec::new();
        let mut unmarked: Vec<String> = Vec::new();
        let mut open: Option<usize> = None;
        let mut font: Option<(Vec<u8>, f64)> = None;
        let mut position = (0.0, 0.0);
        let fonts = &self.fonts[index];
        let mut depth = 0usize;
        for operation in self.operations(index) {
            match operation.operator.as_str() {
                "BDC" | "BMC" => {
                    let mut marked = Marked::default();
                    let tag = operation
                        .operands
                        .first()
                        .and_then(|object| object.as_name().ok())
                        .map(|name| String::from_utf8_lossy(name).into_owned())
                        .unwrap_or_default();
                    marked.is_artifact = tag == "Artifact";
                    if let Some(Object::Dictionary(properties)) = operation.operands.get(1) {
                        marked.mcid = properties.get(b"MCID").ok().and_then(|id| id.as_i64().ok());
                        marked.actual_text = properties.get(b"ActualText").ok().and_then(text_of);
                        marked.artifact_type = properties.get(b"Type").ok().and_then(text_of);
                        marked.artifact_subtype = properties.get(b"Subtype").ok().and_then(text_of);
                    }
                    sequences.push(marked);
                    open = Some(sequences.len() - 1);
                    depth += 1;
                }
                "EMC" => {
                    open = None;
                    depth = depth.saturating_sub(1);
                }
                "Tf" => {
                    if let (Some(name), Some(size)) =
                        (operation.operands.first(), operation.operands.get(1))
                    {
                        font = Some((name.as_name().unwrap_or_default().to_vec(), number(size)));
                    }
                }
                "Tm" => {
                    if operation.operands.len() == 6 {
                        position = (
                            number(&operation.operands[4]),
                            number(&operation.operands[5]),
                        );
                    }
                }
                "TJ" | "Tj" => {
                    let Some(at) = open else {
                        unmarked.push(operation.operator.clone());
                        continue;
                    };
                    let Some((name, size)) = font.clone() else {
                        continue;
                    };
                    let map = fonts.get(&name);
                    let mut text = String::new();
                    let mut take = |bytes: &[u8]| {
                        for pair in bytes.as_chunks::<2>().0 {
                            let code = u16::from_be_bytes([pair[0], pair[1]]);
                            if let Some(decoded) = map.and_then(|map| map.get(&code)) {
                                text.push_str(decoded);
                            }
                        }
                    };
                    for operand in &operation.operands {
                        match operand {
                            Object::String(bytes, _) => take(bytes),
                            Object::Array(items) => {
                                for item in items {
                                    if let Object::String(bytes, _) = item {
                                        take(bytes);
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                    sequences[at].runs.push(Run {
                        x: position.0,
                        y: position.1,
                        size,
                        text,
                    });
                }
                "f" | "S" | "re" | "m" | "l" | "c" | "h" | "q" | "Q" | "cm" | "rg" | "RG" | "w"
                | "BT" | "ET" | "Tr" | "Td" | "gs" | "f*" | "B" | "b" => {
                    if matches!(operation.operator.as_str(), "f" | "S" | "f*" | "B" | "b")
                        && depth == 0
                    {
                        unmarked.push(operation.operator.clone());
                    }
                }
                other => unmarked.push(other.to_string()),
            }
        }
        (sequences, unmarked)
    }

    /// The element of the structure tree root, `Document`.
    pub fn structure(&self) -> Option<Node> {
        let root = self.catalog().get(b"StructTreeRoot").ok()?;
        let root = self.dictionary_of(root)?;
        let kids = root.get(b"K").ok()?;
        let first = match Self::resolve(&self.doc, kids) {
            Object::Array(items) => items.first()?.as_reference().ok()?,
            _ => kids.as_reference().ok()?,
        };
        self.node(first, None)
    }

    fn node(&self, id: ObjectId, inherited_page: Option<usize>) -> Option<Node> {
        let dict = self.doc.get_dictionary(id).ok()?;
        let role = dict
            .get(b"S")
            .ok()
            .and_then(|object| object.as_name().ok())
            .map(|name| String::from_utf8_lossy(name).into_owned())?;
        let page = dict
            .get(b"Pg")
            .ok()
            .and_then(|object| object.as_reference().ok())
            .and_then(|id| self.page_index(id))
            .or(inherited_page);
        let mut node = Node {
            number: id,
            role,
            children: Vec::new(),
            content: Vec::new(),
            attributes: BTreeMap::new(),
            title: dict.get(b"T").ok().and_then(text_of),
        };
        if let Ok(attributes) = dict.get(b"A") {
            let resolved = Self::resolve(&self.doc, attributes);
            let list: Vec<&Object> = match resolved {
                Object::Array(items) => items.iter().collect(),
                other => vec![other],
            };
            for entry in list {
                if let Some(attributes) = self.dictionary_of(entry) {
                    for (key, value) in attributes.iter() {
                        node.attributes
                            .insert(String::from_utf8_lossy(key).into_owned(), value.clone());
                    }
                }
            }
        }
        if let Ok(kids) = dict.get(b"K") {
            let items: Vec<Object> = match Self::resolve(&self.doc, kids) {
                Object::Array(items) if !matches!(kids, Object::Reference(_)) => items.clone(),
                Object::Array(items) => items.clone(),
                _ => vec![kids.clone()],
            };
            for kid in items {
                match &kid {
                    Object::Integer(mcid) => {
                        if let Some(page) = page {
                            node.content.push((page, *mcid));
                        }
                    }
                    Object::Reference(child) => {
                        let target = self.doc.get_object(*child).ok();
                        if target.is_some_and(|object| {
                            object.as_dict().is_ok_and(|dict| {
                                dict.get(b"Type").is_ok_and(|kind| {
                                    kind.as_name().is_ok_and(|name| name == b"MCR")
                                })
                            })
                        }) {
                            if let Some(dict) = target.and_then(|object| object.as_dict().ok()) {
                                self.take_reference(dict, page, &mut node);
                            }
                        } else if let Some(child) = self.node(*child, page) {
                            node.children.push(child);
                        }
                    }
                    Object::Dictionary(dict) => self.take_reference(dict, page, &mut node),
                    _ => {}
                }
            }
        }
        Some(node)
    }

    fn take_reference(&self, dict: &Dictionary, page: Option<usize>, node: &mut Node) {
        let page = dict
            .get(b"Pg")
            .ok()
            .and_then(|object| object.as_reference().ok())
            .and_then(|id| self.page_index(id))
            .or(page);
        if let (Some(page), Some(mcid)) =
            (page, dict.get(b"MCID").ok().and_then(|id| id.as_i64().ok()))
        {
            node.content.push((page, mcid));
        }
    }

    /// The parent tree: per page index the struct element of each MCID.
    pub fn parent_tree(&self) -> BTreeMap<usize, Vec<ObjectId>> {
        let mut result = BTreeMap::new();
        let Some(root) = self
            .catalog()
            .get(b"StructTreeRoot")
            .ok()
            .and_then(|object| self.dictionary_of(object))
        else {
            return result;
        };
        let Some(tree) = root
            .get(b"ParentTree")
            .ok()
            .and_then(|object| self.dictionary_of(object))
        else {
            return result;
        };
        let Some(Object::Array(nums)) = tree
            .get(b"Nums")
            .ok()
            .map(|object| Self::resolve(&self.doc, object))
        else {
            return result;
        };
        for pair in nums.as_chunks::<2>().0 {
            let key = pair[0].as_i64().unwrap_or(-1);
            let ids = match Self::resolve(&self.doc, &pair[1]) {
                Object::Array(items) => items
                    .iter()
                    .filter_map(|item| item.as_reference().ok())
                    .collect(),
                _ => Vec::new(),
            };
            result.insert(key as usize, ids);
        }
        result
    }

    pub fn info_title(&self) -> Option<String> {
        let info = self.doc.trailer.get(b"Info").ok()?;
        self.dictionary_of(info)?
            .get(b"Title")
            .ok()
            .and_then(text_of)
    }

    /// The XMP packet as text.
    pub fn xmp(&self) -> Option<String> {
        let metadata = self.catalog().get(b"Metadata").ok()?;
        let stream = Self::resolve(&self.doc, metadata).as_stream().ok()?;
        let content = stream
            .decompressed_content()
            .unwrap_or_else(|_| stream.content.clone());
        Some(String::from_utf8_lossy(&content).into_owned())
    }
}
