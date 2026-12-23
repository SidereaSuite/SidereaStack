//! Helpers shared by the FITS tests: hand-built files, header cards, temporary folders.
#![allow(dead_code)]

pub mod raw;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{Value, json};
use stack_core::wcs::Polynomial;
use stack_core::{FrameType, ImageBuffer, ImageMetadata};
use stack_io::FitsReader;

/// Builds a minimal FITS file: header cards padded to 80 bytes and 2880-byte blocks, big-endian data.
pub fn make_fits(cards: &[String], data: &[u8]) -> Vec<u8> {
    let mut header: Vec<u8> = Vec::new();
    for card in cards.iter().map(String::as_str).chain(["END"]) {
        let mut padded = card.as_bytes().to_vec();
        padded.resize(80, b' ');
        header.extend(padded);
    }
    header.resize(header.len().div_ceil(2880) * 2880, b' ');
    let padding = (2880 - data.len() % 2880) % 2880;
    header.extend_from_slice(data);
    header.extend(std::iter::repeat_n(0u8, padding));
    header
}

/// `KEYWORD = value` in the fixed format: keyword in columns 1-8, "= " behind it.
pub fn card(keyword: &str, value: &str) -> String {
    format!("{keyword:<8}= {value}")
}

pub fn cards(list: &[(&str, &str)]) -> Vec<String> {
    list.iter().map(|(k, v)| card(k, v)).collect()
}

/// Cards of a 2-pixel-wide 8-bit mono file with `height` rows, then `extra`.
pub fn mono8_cards(height: usize, extra: &[String]) -> Vec<String> {
    let mut all = cards(&[
        ("SIMPLE", "T"),
        ("BITPIX", "8"),
        ("NAXIS", "2"),
        ("NAXIS1", "2"),
    ]);
    all.push(card("NAXIS2", &height.to_string()));
    all.extend_from_slice(extra);
    all
}

/// Decodes a 2-pixel-wide 8-bit mono file with `height` rows (all zero) and the given extra header cards.
pub fn decode_with(extra: &[String], height: usize) -> ImageBuffer {
    let fits = make_fits(&mono8_cards(height, extra), &vec![0; 2 * height]);
    FitsReader
        .decode(&fits)
        .unwrap_or_else(|error| panic!("{error}"))
}

pub fn decode_metadata(extra: &[String], height: usize) -> ImageMetadata {
    decode_with(extra, height).metadata
}

/// Big-endian bytes of Float32 values.
pub fn float_bytes(values: &[f32]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|v| v.to_bits().to_be_bytes())
        .collect()
}

pub fn int16_bytes(values: &[i16]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_be_bytes()).collect()
}

/// The cards of an encoded file up to and including the block that holds END, each as its 80 characters. Cards are cut
/// by position, so a card that is not exactly 80 bytes shows up as a wrong count or a shifted keyword.
pub fn header_cards(bytes: &[u8]) -> Vec<String> {
    let mut cards = Vec::new();
    let mut offset = 0;
    while offset + 80 <= bytes.len() {
        let card = String::from_utf8_lossy(&bytes[offset..offset + 80]).into_owned();
        cards.push(card.clone());
        offset += 80;
        if card.starts_with("END") {
            // The padding up to the block end as blank cards.
            while offset % 2880 != 0 && offset + 80 <= bytes.len() {
                cards.push(String::from_utf8_lossy(&bytes[offset..offset + 80]).into_owned());
                offset += 80;
            }
            break;
        }
    }
    cards
}

/// The cards as keyword and value field (columns 11-80, trimmed), blank padding cards left out.
pub fn header_entries(bytes: &[u8]) -> Vec<(String, String)> {
    header_cards(bytes)
        .into_iter()
        .filter_map(|line| {
            let keyword = line[..8].trim().to_string();
            if keyword.is_empty() {
                return None;
            }
            let value = if line[8..].starts_with("= ") {
                line[10..].trim().to_string()
            } else {
                String::new()
            };
            Some((keyword, value))
        })
        .collect()
}

pub fn entry(bytes: &[u8], keyword: &str) -> Option<String> {
    header_entries(bytes)
        .into_iter()
        .find(|(k, _)| k == keyword)
        .map(|(_, v)| v)
}

pub fn keywords(bytes: &[u8]) -> Vec<String> {
    header_entries(bytes).into_iter().map(|(k, _)| k).collect()
}

/// A folder of its own under the system's temporary folder, removed when dropped.
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new() -> TempDir {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "siderea-io-tests-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).expect("a temporary folder");
        TempDir(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    /// Writes `bytes` to a file called `name` and returns its path.
    pub fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.file(name);
        std::fs::write(&path, bytes).expect("a file in the temporary folder");
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn polynomial_json(polynomial: &Polynomial) -> Value {
    let terms: Vec<Value> = polynomial
        .terms()
        .iter()
        .map(|term| json!([term.p, term.q, term.coefficient]))
        .collect();
    json!({ "order": polynomial.order(), "terms": terms })
}

/// Every field of the metadata as JSON, in the form `fullMetadataJSON` of the Swift reference
/// (`IOCases.swift`, tag v0.9.1) writes it: the reference cases compare with it.
pub fn metadata_json(metadata: &ImageMetadata) -> Value {
    let mut result = serde_json::Map::new();
    let mut put = |key: &str, value: Value| {
        result.insert(key.to_string(), value);
    };
    if let Some(value) = metadata.bayer_pattern {
        put("bayer_pattern", json!(value.as_str()));
    }
    if let Some(value) = metadata.exposure_time {
        put("exposure_time", json!(value));
    }
    if let Some(value) = metadata.frame_type {
        let name = match value {
            FrameType::Light => "light",
            FrameType::Dark => "dark",
            FrameType::Flat => "flat",
            FrameType::Bias => "bias",
            FrameType::DarkFlat => "darkFlat",
        };
        put("frame_type", json!(name));
    }
    if let Some(value) = metadata.gain {
        put("gain", json!(value));
    }
    if let Some(value) = metadata.electron_gain {
        put("electron_gain", json!(value));
    }
    if let Some(value) = metadata.iso {
        put("iso", json!(value));
    }
    if let Some(value) = metadata.sensor_temperature {
        put("sensor_temperature", json!(value));
    }
    if let Some(value) = &metadata.filter {
        put("filter", json!(value));
    }
    if let Some(value) = &metadata.date_obs {
        put("date_obs", json!(value));
    }
    if let Some(value) = metadata.pointing {
        put("pointing", json!({ "ra": value.ra, "dec": value.dec }));
    }
    if let Some(value) = &metadata.object_name {
        put("object_name", json!(value));
    }
    if let Some(value) = metadata.focal_length {
        put("focal_length", json!(value));
    }
    if let Some(value) = metadata.pixel_size {
        put("pixel_size", json!(value));
    }
    if let Some(value) = metadata.binning {
        put("binning", json!({ "x": value.x, "y": value.y }));
    }
    if let Some(wcs) = &metadata.wcs {
        let mut json = json!({
            "crval": { "ra": wcs.crval.ra, "dec": wcs.crval.dec },
            "crpix": { "x": wcs.crpix.x, "y": wcs.crpix.y },
            "cd": [wcs.cd.m11, wcs.cd.m12, wcs.cd.m21, wcs.cd.m22],
        });
        if let Some(sip) = &wcs.sip {
            let mut sip_json =
                json!({ "a": polynomial_json(&sip.a), "b": polynomial_json(&sip.b) });
            if let Some(inverse) = &sip.inverse {
                sip_json["ap"] = polynomial_json(&inverse.ap);
                sip_json["bp"] = polynomial_json(&inverse.bp);
            }
            json["sip"] = sip_json;
        }
        put("wcs", json);
    }
    put("header_cards", json!(metadata.header_cards));
    Value::Object(result)
}

/// Builds an XISF file by hand: signature, header length, reserved bytes, XML, padding up to `position`, then `data`
/// (Swift: `makeXISF`).
pub struct XisfFile<'a> {
    pub image_attributes: &'a str,
    pub children: &'a str,
    pub data: Vec<u8>,
    pub position: usize,
    pub extra_root: &'a str,
    pub location: Option<String>,
    pub prolog: &'a str,
}

impl<'a> XisfFile<'a> {
    pub fn new(image_attributes: &'a str, data: Vec<u8>) -> XisfFile<'a> {
        XisfFile {
            image_attributes,
            children: "",
            data,
            position: 4096,
            extra_root: "",
            location: None,
            prolog: "",
        }
    }

    pub fn bytes(&self) -> Vec<u8> {
        let location = self
            .location
            .clone()
            .unwrap_or_else(|| format!("attachment:{}:{}", self.position, self.data.len()));
        let xml = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>{}\n<xisf version=\"1.0\" xmlns=\"http://www.pixinsight.com/xisf\">\n<Image {} location=\"{}\">{}</Image>{}\n</xisf>",
            self.prolog, self.image_attributes, location, self.children, self.extra_root
        );
        xisf_bytes(xml.as_bytes(), self.position, &self.data)
    }
}

/// A file around any XML: preamble with the right length, the XML, zero padding up to `position`, then `data`.
pub fn xisf_bytes(xml: &[u8], position: usize, data: &[u8]) -> Vec<u8> {
    let mut bytes = b"XISF0100".to_vec();
    bytes.extend_from_slice(&(xml.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&[0; 4]);
    bytes.extend_from_slice(xml);
    bytes.resize(position.max(bytes.len()), 0);
    bytes.extend_from_slice(data);
    bytes
}

/// Little-endian bytes of UInt16 values.
pub fn little_endian_u16(values: &[u16]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// Little-endian bytes of Float32 values.
pub fn little_endian_f32(values: &[f32]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|v| v.to_bits().to_le_bytes())
        .collect()
}
