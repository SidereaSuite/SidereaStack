//! Helpers of the master tests (SIDEREA-246, masters): master FITS files with the header cards the library reads, and a few
//! file-system and index helpers. The Swift tests each have their own private `writeMaster`; this is the shared one.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde_json::Value;
use stack_core::{BayerPattern, FrameType, ImageBuffer, ImageMetadata};
use stack_io::{FitsWriter, ImageWriter};
use stack_stacking::master_library::parse_iso8601;
use stack_stacking::{MasterEntry, MasterKind, MasterLibrary};

/// A master (or, with `not_master`, a plain) frame as the stacking window would keep it: 4 x 4 pixels, mono, 120 s, gain 100, -10 °C,
/// the filter L for a flat. Chain what a test changes, then `write`.
#[derive(Debug, Clone)]
pub struct MasterFile {
    frame_type: FrameType,
    cards: BTreeMap<String, String>,
    is_master: bool,
    width: usize,
    height: usize,
    channels: usize,
    exposure: Option<f64>,
    gain: Option<f64>,
    temperature: Option<f64>,
    filter: Option<String>,
    date_obs: Option<String>,
}

impl MasterFile {
    pub fn new(frame_type: FrameType) -> MasterFile {
        MasterFile {
            frame_type,
            cards: BTreeMap::new(),
            is_master: true,
            width: 4,
            height: 4,
            channels: 1,
            exposure: Some(120.0),
            gain: Some(100.0),
            temperature: Some(-10.0),
            filter: (frame_type == FrameType::Flat).then(|| "L".to_string()),
            date_obs: None,
        }
    }

    pub fn dark() -> MasterFile {
        MasterFile::new(FrameType::Dark)
    }

    pub fn flat() -> MasterFile {
        MasterFile::new(FrameType::Flat)
    }

    pub fn bias() -> MasterFile {
        MasterFile::new(FrameType::Bias)
    }

    pub fn light() -> MasterFile {
        MasterFile::new(FrameType::Light)
    }

    pub fn cards(mut self, cards: &[(&str, &str)]) -> MasterFile {
        for (key, value) in cards {
            self.cards.insert((*key).to_string(), (*value).to_string());
        }
        self
    }

    pub fn not_master(mut self) -> MasterFile {
        self.is_master = false;
        self
    }

    pub fn size(mut self, width: usize, height: usize, channels: usize) -> MasterFile {
        self.width = width;
        self.height = height;
        self.channels = channels;
        self
    }

    pub fn exposure(mut self, seconds: Option<f64>) -> MasterFile {
        self.exposure = seconds;
        self
    }

    pub fn gain(mut self, gain: Option<f64>) -> MasterFile {
        self.gain = gain;
        self
    }

    pub fn temperature(mut self, celsius: Option<f64>) -> MasterFile {
        self.temperature = celsius;
        self
    }

    pub fn filter(mut self, filter: Option<&str>) -> MasterFile {
        self.filter = filter.map(str::to_string);
        self
    }

    pub fn date_obs(mut self, date_obs: &str) -> MasterFile {
        self.date_obs = Some(date_obs.to_string());
        self
    }

    /// Writes `<directory>/<name>` (the directory is created) and returns the path.
    pub fn write(&self, directory: &Path, name: &str) -> PathBuf {
        std::fs::create_dir_all(directory).expect("a master folder");
        let mut cards = self.cards.clone();
        if self.is_master {
            cards.insert("MASTER".to_string(), "T".to_string());
        }
        let metadata = ImageMetadata {
            bayer_pattern: (self.channels == 1).then_some(BayerPattern::Rggb),
            exposure_time: self.exposure,
            frame_type: Some(self.frame_type),
            gain: self.gain,
            sensor_temperature: self.temperature,
            filter: self.filter.clone(),
            date_obs: self.date_obs.clone(),
            header_cards: cards,
            ..ImageMetadata::default()
        };
        let image = ImageBuffer::filled(self.width, self.height, self.channels, 0.1)
            .expect("a valid test image")
            .with_metadata(metadata);
        let path = directory.join(name);
        FitsWriter.write(&image, &path).expect("a master file");
        path
    }
}

/// The header of a master with everything the library reads.
pub const FULL_HEADER: [(&str, &str); 4] = [
    ("NCOMBINE", "12"),
    ("INSTRUME", "'ZWO ASI294MC'"),
    ("DATE", "'2026-10-24T22:00:00'"),
    ("BIASSUB", "T"),
];

/// `2026-04-20T22:15:03Z` as the seconds since the epoch (Swift: `ISO8601DateFormatter().date(from:)`).
pub fn moment(text: &str) -> i64 {
    parse_iso8601(text).expect("an ISO 8601 date")
}

/// A master entry of the matching tests (Swift: the private `entry(...)` helpers): 4 x 4, mono, no camera.
pub fn entry(id: &str, kind: MasterKind) -> MasterEntry {
    let mut entry = MasterEntry::new(id, kind);
    entry.width = 4;
    entry.height = 4;
    entry
}

pub fn index_path(folder: &Path) -> PathBuf {
    folder.join(MasterLibrary::INDEX_FILE_NAME)
}

pub fn read_index(folder: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(index_path(folder)).expect("an index.json"))
        .expect("a JSON index")
}

pub fn write_index(folder: &Path, index: &Value) {
    std::fs::write(
        index_path(folder),
        serde_json::to_vec(index).expect("JSON bytes"),
    )
    .expect("an index.json");
}

/// Sets a file's modification time to `seconds` since the epoch.
pub fn set_modified(path: &Path, seconds: u64) {
    let time = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(seconds);
    std::fs::OpenOptions::new()
        .write(true)
        .open(path)
        .and_then(|file| file.set_modified(time))
        .expect("a modification time");
}

/// The modification time of a file in seconds since the epoch.
pub fn modified_seconds(path: &Path) -> i64 {
    let modified = std::fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .expect("a modification time");
    modified
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

/// The file names in a folder, sorted.
pub fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .map(|listing| {
            listing
                .filter_map(Result::ok)
                .map(|item| item.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}
