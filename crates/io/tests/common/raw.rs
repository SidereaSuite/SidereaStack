//! The fingerprint of a camera RAW file made by `RawCases.swift` of the Swift reference (tag v0.9.1): size, metadata, a hash over the
//! bit patterns of all pixels and a few sample pixels. Keys and hash are those of the Swift side.
#![allow(dead_code)]

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use stack_io::{ImageFileError, LibRawReader};

use super::metadata_json;

/// The CC0 Nikon D40 file the Swift tests use; it lives in the Swift package and is committed there.
pub fn nikon_fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/raw/nikon-d40.nef")
}

/// FNV-1a over the little-endian bytes of every pixel's bit pattern.
pub fn pixel_hash(pixels: &[f32]) -> String {
    let mut hash: u64 = 14_695_981_039_346_656_037;
    for value in pixels {
        for byte in value.to_bits().to_le_bytes() {
            hash = (hash ^ u64::from(byte)).wrapping_mul(1_099_511_628_211);
        }
    }
    format!("{hash:x}")
}

pub fn fingerprint(path: &Path) -> Result<Value, ImageFileError> {
    let reader = LibRawReader;
    let image = stack_io::ImageReader::read(&reader, path)?;
    let info = reader.read_info(path)?;
    let (width, height) = (image.width(), image.height());
    let positions = [
        (0, 0),
        (0, 1),
        (1, 0),
        (1, 1),
        (height / 2, width / 2),
        (height - 1, width - 1),
    ];
    let samples: Vec<Value> = positions
        .iter()
        .map(|&(row, column)| json!([row, column, image.pixels()[row * width + column].to_bits()]))
        .collect();
    Ok(json!({
        "width": width,
        "height": height,
        "channels": image.channel_count(),
        "metadata": metadata_json(&image.metadata),
        "info_metadata": metadata_json(&info.metadata),
        "pixel_hash": pixel_hash(image.pixels()),
        "samples": samples,
    }))
}

/// The folder with Philipp's camera files, from `SIDEREA_RAW_TEST_DIR`; `None` (the test skips itself) without it.
pub fn camera_files() -> Option<PathBuf> {
    let folder = PathBuf::from(std::env::var_os("SIDEREA_RAW_TEST_DIR")?);
    folder.is_dir().then_some(folder)
}

/// Up to `count` RAW files below `folder`, in directory order, looking at most four levels deep.
pub fn find_raw_files(folder: &Path, count: usize) -> Vec<PathBuf> {
    fn walk(folder: &Path, depth: usize, found: &mut Vec<PathBuf>, count: usize) {
        let Ok(entries) = std::fs::read_dir(folder) else {
            return;
        };
        let mut entries: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
        entries.sort();
        for path in entries {
            if found.len() >= count {
                return;
            }
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase();
            if name.starts_with('.') {
                continue;
            }
            if path.is_dir() {
                if depth < 4 {
                    walk(&path, depth + 1, found, count);
                }
            } else if [
                "cr2", "cr3", "nef", "arw", "dng", "raf", "orf", "rw2", "pef",
            ]
            .iter()
            .any(|extension| name.ends_with(&format!(".{extension}")))
            {
                found.push(path);
            }
        }
    }
    let mut found = Vec::new();
    walk(folder, 0, &mut found, count);
    found
}
