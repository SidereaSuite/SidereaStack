//! The master library (Swift: `MasterLibrary.swift`): finished master frames kept for good, FITS copies plus an `index.json` in one
//! folder the caller chooses (the Tauri app picks it; the Swift app uses its Application Support folder).
//!
//! The index holds everything a listing shows, so listing reads no FITS files; headers are read when a master is added or the index
//! has to be repaired, never pixels. Every call reads the index afresh, so any number of instances over one folder agree, and a lock
//! keeps the calls of one instance apart. `index.json` is byte-compatible with the Swift app: same keys, `ISO 8601` dates
//! (`2026-04-20T22:15:03Z`), pretty-printed with sorted keys; Swift reads what Rust writes and the other way round.

use crate::l10n::tr;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value};
use stack_core::{FrameType, ImageMetadata};
use stack_io::{FitsImageInfo, FitsReader};

use crate::master_validity::MasterValidity;
use crate::project_masters::MasterOrigin;
use crate::swift_json::{SwiftJsonStyle, to_swift_json};
use crate::time::{CaptureTime, Moment};

/// The kind of a master frame (Swift: `MasterEntry.Kind`). Ordered as `MasterEntry.Kind.allCases`: bias, dark, flat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MasterKind {
    Bias,
    Dark,
    Flat,
}

impl MasterKind {
    /// Swift: `allCases`.
    pub const ALL: [MasterKind; 3] = [MasterKind::Bias, MasterKind::Dark, MasterKind::Flat];

    /// Swift: `rawValue` ("bias", "dark", "flat"), as the manifest and the library index write it.
    pub fn raw_value(self) -> &'static str {
        match self {
            MasterKind::Bias => "bias",
            MasterKind::Dark => "dark",
            MasterKind::Flat => "flat",
        }
    }

    /// Swift: `init(rawValue:)`.
    pub fn from_raw_value(raw: &str) -> Option<MasterKind> {
        MasterKind::ALL
            .into_iter()
            .find(|kind| kind.raw_value() == raw)
    }

    /// The name in the language of the interface (Swift: `name`).
    pub fn title(self) -> String {
        match self {
            MasterKind::Bias => tr("Bias"),
            MasterKind::Dark => tr("Dark"),
            MasterKind::Flat => tr("Flat"),
        }
    }

    /// The English name for file names and the log.
    pub fn name(self) -> &'static str {
        match self {
            MasterKind::Bias => "Bias",
            MasterKind::Dark => "Dark",
            MasterKind::Flat => "Flat",
        }
    }
}

/// A master frame kept in the library, as the index lists it (Swift: `MasterEntry`). The Swift memberwise initializer is
/// [`MasterEntry::new`] followed by field assignments.
#[derive(Debug, Clone, PartialEq)]
pub struct MasterEntry {
    /// Stable name of the library copy (its file name without extension); it never changes, not even by `rename`.
    pub id: String,
    /// What the user sees; starts as the file name the master came with.
    pub name: String,
    pub kind: MasterKind,
    /// `INSTRUME` of the frames; `None` for masters built before Siderea carried it into the header.
    pub camera: Option<String>,
    pub gain: Option<f64>,
    /// The ISO of a DSLR master; stands in for `gain` when a master names none. Older library indexes lack it.
    pub iso: Option<f64>,
    /// Sensor temperature in °C.
    pub temperature: Option<f64>,
    /// Seconds.
    pub exposure_time: Option<f64>,
    pub width: usize,
    pub height: usize,
    pub channel_count: usize,
    /// Only flats name one.
    pub filter: Option<String>,
    /// A dark with the bias removed (`BIASSUB`) can be scaled to other exposure times.
    pub is_bias_subtracted: bool,
    /// The `DATE` of the file, else its modification date (Unix seconds).
    pub created_at: Moment,
    /// `NCOMBINE`; `None` if the header has none.
    pub source_frame_count: Option<i64>,
    /// When the master's frames were taken: its `DATE-OBS` (that of the earliest frame integrated), in UTC; `None` if the header has
    /// none. Older library indexes lack it; the library fills it in from the header.
    pub captured_at: Option<Moment>,
    /// Whether `captured_at` is the camera's wall clock, not UTC: the master was made from camera RAW frames (`TIMESYS = 'LOCAL'`). Its
    /// night is read in UTC, like a RAW frame's; a master from FITS frames is read in the project's zone.
    pub uses_camera_clock: bool,
    /// The nights the master is valid for as the person set them (SIDEREA-217); `None` keeps the standard of its kind
    /// ([`MasterValidity::standard`], read through `effective_validity`).
    pub validity: Option<MasterValidity>,
    /// Where the master lives. Not stored in the library index: everything in the library is `Library`.
    pub origin: MasterOrigin,
}

impl MasterEntry {
    /// An entry with only what every master has; everything else is unset (no camera, gain, ... , created at 0). Name = id.
    pub fn new(id: impl Into<String>, kind: MasterKind) -> MasterEntry {
        let id = id.into();
        MasterEntry {
            name: id.clone(),
            id,
            kind,
            camera: None,
            gain: None,
            iso: None,
            temperature: None,
            exposure_time: None,
            width: 0,
            height: 0,
            channel_count: 1,
            filter: None,
            is_bias_subtracted: false,
            created_at: 0,
            source_frame_count: None,
            captured_at: None,
            uses_camera_clock: false,
            validity: None,
            origin: MasterOrigin::Library,
        }
    }

    /// Whether both are the same master frame: the same kind, camera, values, size, capture time and number of source frames. A copy in
    /// the library of a project's master is the same master under another id and name (SIDEREA-223).
    pub fn is_same_master(&self, other: &MasterEntry) -> bool {
        self.kind == other.kind
            && self.camera == other.camera
            && self.gain == other.gain
            && self.iso == other.iso
            && self.temperature == other.temperature
            && self.exposure_time == other.exposure_time
            && self.width == other.width
            && self.height == other.height
            && self.channel_count == other.channel_count
            && self.filter == other.filter
            && self.is_bias_subtracted == other.is_bias_subtracted
            && self.created_at == other.created_at
            && self.source_frame_count == other.source_frame_count
            && self.captured_at == other.captured_at
    }

    /// The entry as the library index stores it (Swift: the synthesized `Encodable`): a value that is not set is absent, `origin` is not
    /// stored.
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("id".into(), self.id.clone().into());
        map.insert("name".into(), self.name.clone().into());
        map.insert("kind".into(), self.kind.raw_value().into());
        if let Some(camera) = &self.camera {
            map.insert("camera".into(), camera.clone().into());
        }
        for (key, value) in [
            ("gain", self.gain),
            ("iso", self.iso),
            ("temperature", self.temperature),
            ("exposureTime", self.exposure_time),
        ] {
            if let Some(number) = value {
                map.insert(key.into(), number.into());
            }
        }
        map.insert("width".into(), self.width.into());
        map.insert("height".into(), self.height.into());
        map.insert("channelCount".into(), self.channel_count.into());
        if let Some(filter) = &self.filter {
            map.insert("filter".into(), filter.clone().into());
        }
        map.insert("isBiasSubtracted".into(), self.is_bias_subtracted.into());
        map.insert("createdAt".into(), iso8601(self.created_at).into());
        if let Some(count) = self.source_frame_count {
            map.insert("sourceFrameCount".into(), count.into());
        }
        if let Some(moment) = self.captured_at {
            map.insert("capturedAt".into(), iso8601(moment).into());
        }
        map.insert("usesCameraClock".into(), self.uses_camera_clock.into());
        if let Some(validity) = &self.validity {
            map.insert("validity".into(), validity.to_json());
        }
        Value::Object(map)
    }

    /// The entry of an index record (Swift: `init(from:)`); `None` where Swift's decoder throws: a required key is missing or a
    /// value has the wrong type. An index without `usesCameraClock`, `iso`, `capturedAt` or `validity` (older builds) still loads.
    pub fn from_json(value: &Value) -> Option<MasterEntry> {
        let object = value.as_object()?;
        let text = |key: &str| object.get(key).and_then(Value::as_str).map(str::to_string);
        // `decodeIfPresent`: absent or null is `None`, a value of the wrong type is an error.
        let optional_text = |key: &str| -> Option<Option<String>> {
            match object.get(key) {
                None | Some(Value::Null) => Some(None),
                Some(Value::String(text)) => Some(Some(text.clone())),
                Some(_) => None,
            }
        };
        let optional_number = |key: &str| -> Option<Option<f64>> {
            match object.get(key) {
                None | Some(Value::Null) => Some(None),
                Some(number @ Value::Number(_)) => Some(number.as_f64()),
                Some(_) => None,
            }
        };
        let integer = |value: Option<&Value>| -> Option<i64> {
            let number = value?.as_f64()?;
            (number.fract() == 0.0 && number.abs() < 9.0e15).then_some(number as i64)
        };
        let optional_moment = |key: &str| -> Option<Option<Moment>> {
            match object.get(key) {
                None | Some(Value::Null) => Some(None),
                Some(Value::String(text)) => parse_iso8601(text).map(Some),
                Some(_) => None,
            }
        };
        let kind = MasterKind::from_raw_value(object.get("kind")?.as_str()?)?;
        let is_bias_subtracted = object.get("isBiasSubtracted")?.as_bool()?;
        let uses_camera_clock = match object.get("usesCameraClock") {
            None | Some(Value::Null) => false,
            Some(Value::Bool(flag)) => *flag,
            Some(_) => return None,
        };
        let validity = match object.get("validity") {
            None | Some(Value::Null) => None,
            Some(value) => Some(MasterValidity::from_json(value)?),
        };
        let source_frame_count = match object.get("sourceFrameCount") {
            None | Some(Value::Null) => None,
            other => Some(integer(other)?),
        };
        Some(MasterEntry {
            id: text("id")?,
            name: text("name")?,
            kind,
            camera: optional_text("camera")?,
            gain: optional_number("gain")?,
            iso: optional_number("iso")?,
            temperature: optional_number("temperature")?,
            exposure_time: optional_number("exposureTime")?,
            width: usize::try_from(integer(object.get("width"))?).ok()?,
            height: usize::try_from(integer(object.get("height"))?).ok()?,
            channel_count: usize::try_from(integer(object.get("channelCount"))?).ok()?,
            filter: optional_text("filter")?,
            is_bias_subtracted,
            created_at: parse_iso8601(object.get("createdAt")?.as_str()?)?,
            source_frame_count,
            captured_at: optional_moment("capturedAt")?,
            uses_camera_clock,
            validity,
            origin: MasterOrigin::Library,
        })
    }
}

/// What can go wrong with a master library (Swift: `MasterLibraryError`, plus the errors of the file system and of reading a header
/// that Swift passes through).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MasterLibraryError {
    /// The file is a FITS file, but not a master frame (its header lacks `MASTER = T`).
    NotAMaster(String),
    /// The master does not say that it is a bias, dark or flat.
    UnsupportedFrameType(String),
    NotFound(String),
    /// `index.json` was written by a newer version of Siderea. The masters are listed from their headers, but changing the library
    /// would overwrite that index, so it is refused.
    IndexFromNewerVersion,
    /// `transfer` was asked to bring a library into a folder that already holds a different one (another `index.json`).
    DestinationHoldsOtherLibrary,
    /// `transfer` was asked to bring a library whose `index.json` was written by a newer version of Siderea; its layout is unknown, so
    /// the names and settings in it could not be carried over. Refused before anything is copied.
    SourceIndexFromNewerVersion,
    /// Anything else: a file that cannot be read as FITS, a copy or a write that failed (the text of the underlying error).
    Failed(String),
}

impl fmt::Display for MasterLibraryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MasterLibraryError::NotAMaster(name) => write!(
                formatter,
                "{name} is not a master frame: its header lacks MASTER = T. Choose a finished master frame."
            ),
            MasterLibraryError::UnsupportedFrameType(name) => write!(
                formatter,
                "{name} is not a master bias, dark or flat. Choose a finished master bias, dark or flat."
            ),
            MasterLibraryError::NotFound(_) => formatter.write_str(
                &tr("This master frame is not in the library. Refresh the list, or import it again."),
            ),
            MasterLibraryError::IndexFromNewerVersion => formatter.write_str(
                &tr("The master library was saved by a newer version of Siderea Stack and is left unchanged. Update Siderea Stack to change it."),
            ),
            MasterLibraryError::DestinationHoldsOtherLibrary => formatter.write_str(
                &tr("The new folder already holds a different master library. Choose another folder, or start there without moving the masters."),
            ),
            MasterLibraryError::SourceIndexFromNewerVersion => formatter.write_str(
                &tr("The old master library was saved by a newer version of Siderea Stack, so its masters cannot be brought to the new folder. Update Siderea Stack, or start in the new folder without moving the masters."),
            ),
            MasterLibraryError::Failed(message) => formatter.write_str(message),
        }
    }
}

impl std::error::Error for MasterLibraryError {}

impl From<io::Error> for MasterLibraryError {
    fn from(error: io::Error) -> MasterLibraryError {
        MasterLibraryError::Failed(error.to_string())
    }
}

impl From<stack_io::ImageFileError> for MasterLibraryError {
    fn from(error: stack_io::ImageFileError) -> MasterLibraryError {
        MasterLibraryError::Failed(error.to_string())
    }
}

/// Finished master frames kept for good: FITS copies plus an `index.json` in one folder the caller chooses (Swift: `MasterLibrary`).
/// A lock keeps the calls of one instance apart; every call reads the index afresh.
#[derive(Debug)]
pub struct MasterLibrary {
    folder: PathBuf,
    lock: Mutex<()>,
}

impl Clone for MasterLibrary {
    fn clone(&self) -> MasterLibrary {
        MasterLibrary::new(self.folder.clone())
    }
}

impl PartialEq for MasterLibrary {
    fn eq(&self, other: &MasterLibrary) -> bool {
        self.folder == other.folder
    }
}

impl Eq for MasterLibrary {}

const FILE_EXTENSION: &str = "fits";
const INDEX_VERSION: i64 = 1;

impl MasterLibrary {
    pub const INDEX_FILE_NAME: &'static str = "index.json";

    /// A library over `folder` (nothing is read or created yet).
    pub fn new(folder: impl Into<PathBuf>) -> MasterLibrary {
        MasterLibrary {
            folder: folder.into(),
            lock: Mutex::new(()),
        }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The FITS copy of a master.
    pub fn url_for(&self, entry: &MasterEntry) -> PathBuf {
        self.file_path(&entry.id, None)
    }

    /// All masters, newest first.
    pub fn masters(&self) -> Result<Vec<MasterEntry>, MasterLibraryError> {
        let _guard = self.guard();
        self.load_index(true)
    }

    pub fn master(&self, id: &str) -> Result<Option<MasterEntry>, MasterLibraryError> {
        Ok(self.masters()?.into_iter().find(|entry| entry.id == id))
    }

    /// Copies a master frame into the library and lists it. `name` is the display name; it defaults to the file name. Fails if the
    /// file is no FITS file, no master, or neither bias, dark nor flat. A file name that is taken gets a number appended, so adding
    /// the `master-dark.fits` of two runs keeps both.
    pub fn add(
        &self,
        master_file: &Path,
        name: Option<&str>,
    ) -> Result<MasterEntry, MasterLibraryError> {
        // The headers of a master are FITS by definition (Swift: `FITSReader` directly); a master in another format is refused here.
        let info = FitsReader.read_info(master_file)?;
        let file_name = file_name_of(master_file);
        if !is_master(&info.metadata) {
            return Err(MasterLibraryError::NotAMaster(file_name));
        }
        if kind_of(&info.metadata).is_none() {
            return Err(MasterLibraryError::UnsupportedFrameType(file_name));
        }

        let _guard = self.guard();
        let mut entries = self.load_index(true)?;
        fs::create_dir_all(&self.folder)?;
        let taken: BTreeSet<String> = entries.iter().map(|entry| entry.id.clone()).collect();
        let stem = stem_of(master_file);
        let mut id = stem.clone();
        let mut number = 2;
        let files = self.fits_files();
        while taken.contains(&id) || self.file_path(&id, Some(&files)).symlink_metadata().is_ok() {
            id = format!("{stem}-{number}");
            number += 1;
        }
        let destination = self.file_path(&id, Some(&files));
        copy_new(master_file, &destination)?;
        // A master without a DATE card is dated by its file's modification time (`entry`), and the same master must keep that time in
        // the library. A file system that refuses to set it is no reason to fail.
        if let Ok(modified) = fs::metadata(master_file).and_then(|metadata| metadata.modified()) {
            let _ = fs::OpenOptions::new()
                .write(true)
                .open(&destination)
                .and_then(|file| file.set_modified(modified));
        }
        let result = (|| {
            let trimmed = name.map_or("", |name| name.trim_matches(is_swift_whitespace_or_newline));
            let display = if trimmed.is_empty() { &stem } else { trimmed };
            let entry = entry_from_header(&id, display, &info, &destination)
                .ok_or_else(|| MasterLibraryError::UnsupportedFrameType(file_name.clone()))?;
            entries.push(entry.clone());
            self.save_index(&entries)?;
            Ok(entry)
        })();
        if result.is_err() {
            let _ = fs::remove_file(&destination);
        }
        result
    }

    /// Copies a master of a project into the library (SIDEREA-223) under the name it has there, with the validity the person set for
    /// it. `file` is the master's file in the project's `masters` folder (`ProjectMasters::url_for`).
    pub fn adopt(
        &self,
        master: &MasterEntry,
        file: &Path,
    ) -> Result<MasterEntry, MasterLibraryError> {
        let mut entry = self.add(file, Some(&master.name))?;
        if let Some(validity) = &master.validity {
            self.set_validity(&entry.id, Some(validity.clone()))?;
            entry.validity = Some(validity.normalized());
        }
        Ok(entry)
    }

    /// Whether `folder` already holds a master library (an `index.json`), which a library moved there takes over as it is.
    pub fn holds_library(folder: &Path) -> bool {
        folder.join(Self::INDEX_FILE_NAME).exists()
    }

    /// Brings the masters of the library in `source` into `destination` (SIDEREA-219): the FITS copies and an index of the masters that
    /// arrived, never anything else in the folder. A file that is already in `destination` is never replaced. The destination's
    /// `index.json` is written from the entries of the masters that arrived (copied, or already there with the same bytes), not copied
    /// from `source`: a master whose name clashes with a *different* file in `destination` is not listed from the source index, so that
    /// file never shows up with the metadata of a master it is not. A `destination` that already holds a different library (another
    /// `index.json`) is refused with `DestinationHoldsOtherLibrary` before anything is copied; one with the byte-identical index is
    /// fine. An index of `source` written by a newer version is refused with `SourceIndexFromNewerVersion` before anything is copied,
    /// and `source` is only read, never repaired. A second run after a name clash is refused too: the first run left an index in
    /// `destination` that lists only what arrived, so it differs from the source index. Nothing changes on either side.
    /// With `moving`, a file in `source` is deleted only when it is safely on the other side: it was copied, or the destination holds a
    /// byte-identical file. A file whose name clashes stays in `source` (and so does the source index while any master remains there),
    /// so a name clash never costs a master. Nothing is deleted before every copy and the destination index have been written, so a
    /// failure leaves the old library whole. Returns how many masters were really copied (not those skipped or already present).
    pub fn transfer(
        source: &Path,
        destination: &Path,
        moving: bool,
    ) -> Result<usize, MasterLibraryError> {
        if standardized(source) == standardized(destination) {
            return Ok(0);
        }
        let source_index = source.join(Self::INDEX_FILE_NAME);
        let destination_index = destination.join(Self::INDEX_FILE_NAME);
        let source_library = MasterLibrary::new(source);
        // The names and settings of an index of a newer version cannot be carried over, so it is refused before anything is copied.
        if source_library.index_is_from_newer_version() {
            return Err(MasterLibraryError::SourceIndexFromNewerVersion);
        }
        let mut identical_index = false;
        if destination_index.exists() {
            identical_index = contents_equal(&source_index, &destination_index);
            if !identical_index {
                return Err(MasterLibraryError::DestinationHoldsOtherLibrary);
            }
        }
        // Sorted, so a failure part-way leaves a predictable set of copies behind.
        let mut master_names: Vec<String> = fs::read_dir(source)
            .map(|listing| {
                listing
                    .flatten()
                    .map(|entry| entry.file_name().to_string_lossy().into_owned())
                    .filter(|name| name.to_lowercase().ends_with(&format!(".{FILE_EXTENSION}")))
                    .collect()
            })
            .unwrap_or_default();
        master_names.sort();
        fs::create_dir_all(destination)?;
        let mut count = 0;
        // Masters that are on the destination side now, with the same bytes.
        let mut safe: BTreeSet<String> = BTreeSet::new();
        for name in &master_names {
            let from = source.join(name);
            let target = destination.join(name);
            if target.exists() {
                if contents_equal(&from, &target) {
                    safe.insert(name.clone());
                }
            } else {
                copy_new(&from, &target)?;
                safe.insert(name.clone());
                count += 1;
            }
        }
        // The destination index lists what arrived. With an identical index there already and no clash, it stays as it is; with a
        // clash it is written again, or it would keep listing the other file under the metadata of the source master.
        let all_safe = master_names.iter().all(|name| safe.contains(name));
        if !identical_index || !all_safe {
            let arrived_ids: BTreeSet<String> =
                safe.iter().map(|name| stem_of(Path::new(name))).collect();
            // Read without repairing: copying must not change the old library.
            let arrived: Vec<MasterEntry> = {
                let _guard = source_library.guard();
                source_library.load_index(false)?
            }
            .into_iter()
            .filter(|entry| arrived_ids.contains(&entry.id))
            .collect();
            // In the order of the source index, not the newest-first order of reading it: a later run compares the two files byte
            // for byte, and a reordered copy would be taken for another library.
            let source_order: Vec<String> = source_library
                .read_index()
                .unwrap_or_default()
                .into_iter()
                .map(|entry| entry.id)
                .collect();
            let mut arrived = arrived;
            arrived.sort_by_key(|entry| {
                source_order
                    .iter()
                    .position(|id| *id == entry.id)
                    .unwrap_or(usize::MAX)
            });
            if !arrived.is_empty() || identical_index {
                let target = MasterLibrary::new(destination);
                let _guard = target.guard();
                target.save_index(&arrived)?;
            }
        }
        if moving {
            // The index goes last and only if every master went: with a master left behind it still needs its index here.
            for name in master_names.iter().filter(|name| safe.contains(*name)) {
                let _ = remove_item(&source.join(name));
            }
            if all_safe {
                let _ = remove_item(&source_index);
            }
        }
        Ok(count)
    }

    /// Changes the display name only; the FITS file stays as it is. An empty name becomes the id.
    pub fn rename(&self, id: &str, name: &str) -> Result<(), MasterLibraryError> {
        let _guard = self.guard();
        let mut entries = self.load_index(true)?;
        let entry = entries
            .iter_mut()
            .find(|entry| entry.id == id)
            .ok_or_else(|| MasterLibraryError::NotFound(id.to_string()))?;
        let trimmed = name.trim_matches(is_swift_whitespace_or_newline);
        entry.name = if trimmed.is_empty() { id } else { trimmed }.to_string();
        self.save_index(&entries)
    }

    /// Sets the nights the master is valid for; `None` goes back to the standard of its kind ([`MasterValidity::standard`]). The FITS
    /// file stays as it is.
    pub fn set_validity(
        &self,
        id: &str,
        validity: Option<MasterValidity>,
    ) -> Result<(), MasterLibraryError> {
        let _guard = self.guard();
        let mut entries = self.load_index(true)?;
        let entry = entries
            .iter_mut()
            .find(|entry| entry.id == id)
            .ok_or_else(|| MasterLibraryError::NotFound(id.to_string()))?;
        entry.validity = validity.map(|validity| validity.normalized());
        self.save_index(&entries)
    }

    /// Deletes every master the library lists and then its `index.json` (SIDEREA-221); every other file in the folder stays, FITS files
    /// that are no masters (a light frame, a stack result) included. Returns how many masters were really removed. A master that cannot
    /// be deleted (locked file, drive gone) does not stop the others; the index then stays, so the masters that remain keep their names
    /// and settings, and the first error is returned. The index goes even when a newer version wrote it: this is the person asking for
    /// an empty library.
    pub fn remove_all(&self) -> Result<usize, MasterLibraryError> {
        let _guard = self.guard();
        let mut removed = 0;
        let mut first_error: Option<io::Error> = None;
        let entries = self.load_index(true)?;
        let files = self.fits_files();
        for entry in &entries {
            let file = self.file_path(&entry.id, Some(&files));
            if file.symlink_metadata().is_err() {
                continue;
            }
            match remove_item(&file) {
                Ok(()) => removed += 1,
                Err(error) => {
                    first_error.get_or_insert(error);
                }
            }
        }
        if let Some(error) = first_error {
            return Err(error.into());
        }
        let index = self.index_path();
        if index.exists() {
            remove_item(&index)?;
        }
        Ok(removed)
    }

    /// Deletes the FITS copy and the index entry.
    pub fn remove(&self, id: &str) -> Result<(), MasterLibraryError> {
        let _guard = self.guard();
        let mut entries = self.load_index(true)?;
        if !entries.iter().any(|entry| entry.id == id) {
            return Err(MasterLibraryError::NotFound(id.to_string()));
        }
        entries.retain(|entry| entry.id != id);
        // The entry goes first: a file left behind is picked up again as an unlisted master, a dangling entry is not.
        self.save_index(&entries)?;
        let _ = remove_item(&self.file_path(id, None));
        Ok(())
    }

    // MARK: Index

    fn guard(&self) -> std::sync::MutexGuard<'_, ()> {
        // A panic in another call must not lock the library for good: the guard protects no data.
        self.lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn index_path(&self) -> PathBuf {
        self.folder.join(Self::INDEX_FILE_NAME)
    }

    /// The FITS file of a master: the file the folder really holds under that id (the extension may be upper case, `X.FITS`, which a
    /// case-sensitive file system does not find under the other spelling), else the usual `<id>.fits` for a new file. Reads the whole
    /// folder unless `files` is given: a loop reads the listing once and passes it.
    fn file_path(&self, id: &str, files: Option<&BTreeMap<String, PathBuf>>) -> PathBuf {
        let owned;
        let files = match files {
            Some(files) => files,
            None => {
                owned = self.fits_files();
                &owned
            }
        };
        files
            .get(id)
            .cloned()
            .unwrap_or_else(|| self.folder.join(format!("{id}.{FILE_EXTENSION}")))
    }

    /// The FITS files in the folder by id (file name without extension).
    fn fits_files(&self) -> BTreeMap<String, PathBuf> {
        let listing: Vec<PathBuf> = fs::read_dir(&self.folder)
            .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
            .unwrap_or_default();
        Self::files_by_id(&listing)
    }

    /// The FITS files of a folder listing by id; the extension is matched without regard to case. Of several spellings of one id the
    /// usual `<id>.fits` wins, else the first in name order, so the choice never depends on the order of the listing.
    pub fn files_by_id(listing: &[PathBuf]) -> BTreeMap<String, PathBuf> {
        let mut sorted: Vec<&PathBuf> = listing.iter().collect();
        sorted.sort_by(|left, right| left.file_name().cmp(&right.file_name()));
        let mut files: BTreeMap<String, PathBuf> = BTreeMap::new();
        // In name order upper case comes first, so the usual lower-case spelling has to be preferred explicitly.
        for url in sorted {
            let extension = url
                .extension()
                .map(|text| text.to_string_lossy().into_owned());
            let Some(extension) = extension else { continue };
            if extension.to_lowercase() != FILE_EXTENSION {
                continue;
            }
            let id = stem_of(url);
            if !files.contains_key(&id) || extension == FILE_EXTENSION {
                files.insert(id, url.clone());
            }
        }
        files
    }

    /// The index, repaired against the FITS files in the folder: entries whose file is gone are dropped, masters that are in the
    /// folder but not in the index are added from their headers, and an unreadable index is rebuilt from all of them (display names are
    /// lost then). A repair is written back if possible. With `writing_back` false the repair is only applied to the returned list; the
    /// index file stays as it is (reading a library that is not to be changed, as `transfer` does with the old one).
    fn load_index(&self, writing_back: bool) -> Result<Vec<MasterEntry>, MasterLibraryError> {
        let files = self.fits_files();
        let decoded = self.read_index();
        // An index of a newer version is not repaired, so `save_index` has to keep its hands off it.
        let mut entries: Vec<MasterEntry> = decoded
            .iter()
            .flatten()
            .filter(|entry| files.contains_key(&entry.id))
            .cloned()
            .collect();
        let mut changed = match &decoded {
            None => !files.is_empty(),
            Some(decoded) => entries.len() != decoded.len(),
        };
        // Entries of an index written before capture dates existed: read them from the header once. One whose header has no DATE-OBS
        // stays `None` and is looked at again on every call: it costs one header read (never pixels) per such master.
        for entry in entries
            .iter_mut()
            .filter(|entry| entry.captured_at.is_none())
        {
            let Some(url) = files.get(&entry.id) else {
                continue;
            };
            let Ok(info) = FitsReader.read_info(url) else {
                continue;
            };
            let Some(captured) = info
                .metadata
                .date_obs
                .as_deref()
                .and_then(CaptureTime::parse)
            else {
                continue;
            };
            entry.captured_at = Some(captured);
            changed = true;
        }
        let listed: BTreeSet<String> = entries.iter().map(|entry| entry.id.clone()).collect();
        for (id, url) in &files {
            if listed.contains(id) {
                continue;
            }
            let Ok(info) = FitsReader.read_info(url) else {
                continue;
            };
            if !is_master(&info.metadata) {
                continue;
            }
            let Some(entry) = entry_from_header(id, id, &info, url) else {
                continue;
            };
            entries.push(entry);
            changed = true;
        }
        // Newest first, equal times by ascending id.
        entries.sort_by(|left, right| {
            right
                .created_at
                .cmp(&left.created_at)
                .then_with(|| left.id.as_bytes().cmp(right.id.as_bytes()))
        });
        if changed && writing_back {
            let _ = self.save_index(&entries);
        }
        Ok(entries)
    }

    /// `None` if there is no index or it cannot be understood: damaged, or written by a newer version (see
    /// `index_is_from_newer_version`).
    fn read_index(&self) -> Option<Vec<MasterEntry>> {
        let data = fs::read(self.index_path()).ok()?;
        let json: Value = serde_json::from_slice(&data).ok()?;
        let object = json.as_object()?;
        let version = object.get("version")?.as_i64()?;
        let masters = object.get("masters")?.as_array()?;
        // Swift decodes the whole structure before it looks at the version: an entry it cannot read makes the index unreadable.
        let entries: Option<Vec<MasterEntry>> =
            masters.iter().map(MasterEntry::from_json).collect();
        let entries = entries?;
        (version <= INDEX_VERSION).then_some(entries)
    }

    /// Whether the index file is readable JSON of a version this build does not know. Its layout may differ, so it is told apart by the
    /// version alone, and it must never be overwritten.
    fn index_is_from_newer_version(&self) -> bool {
        let Ok(data) = fs::read(self.index_path()) else {
            return false;
        };
        let Ok(json) = serde_json::from_slice::<Value>(&data) else {
            return false;
        };
        json.get("version")
            .and_then(Value::as_i64)
            .is_some_and(|version| version > INDEX_VERSION)
    }

    fn save_index(&self, entries: &[MasterEntry]) -> Result<(), MasterLibraryError> {
        if self.index_is_from_newer_version() {
            return Err(MasterLibraryError::IndexFromNewerVersion);
        }
        fs::create_dir_all(&self.folder)?;
        let mut contents = Map::new();
        contents.insert("version".into(), INDEX_VERSION.into());
        contents.insert(
            "masters".into(),
            Value::Array(entries.iter().map(MasterEntry::to_json).collect()),
        );
        let text = to_swift_json(
            &Value::Object(contents),
            SwiftJsonStyle::PRETTY_UNESCAPED_SLASHES,
        );
        write_atomically(&self.index_path(), text.as_bytes())?;
        Ok(())
    }
}

// MARK: Header -> entry

/// Whether a frame read from disk is a master frame (Swift: `MasterFrameStep.isMaster`): `MASTER = T`.
pub fn is_master(metadata: &ImageMetadata) -> bool {
    metadata
        .header_cards
        .get("MASTER")
        .is_some_and(|value| value == "T")
}

/// Whether a master's DATE-OBS is the camera's wall clock (`TIMESYS = 'LOCAL'`, any letter case) and not UTC (Swift:
/// `MasterFrameStep.usesCameraClock`).
pub fn master_uses_camera_clock(metadata: &ImageMetadata) -> bool {
    metadata.header_cards.get("TIMESYS").is_some_and(|value| {
        value
            .trim_matches(|character: char| character == '\'' || character == ' ')
            .to_uppercase()
            == "LOCAL"
    })
}

/// Whether a dark has the bias removed (`BIASSUB`), so it can be scaled to another exposure time (Swift:
/// `MasterFrameStep.isBiasSubtracted`).
pub fn is_bias_subtracted(metadata: &ImageMetadata) -> bool {
    metadata
        .header_cards
        .get("BIASSUB")
        .is_some_and(|value| value == "T")
}

fn kind_of(metadata: &ImageMetadata) -> Option<MasterKind> {
    match metadata.frame_type {
        Some(FrameType::Bias) => Some(MasterKind::Bias),
        Some(FrameType::Dark) => Some(MasterKind::Dark),
        Some(FrameType::Flat) => Some(MasterKind::Flat),
        _ => None,
    }
}

/// The entry for a master file; `None` if it is neither bias, dark nor flat. `file` is the library copy, whose modification date stands
/// in for a missing `DATE` (Swift: `MasterLibrary.entry(id:name:info:file:)`).
pub fn entry_from_header(
    id: &str,
    name: &str,
    info: &FitsImageInfo,
    file: &Path,
) -> Option<MasterEntry> {
    let metadata = &info.metadata;
    let kind = kind_of(metadata)?;
    let modified = fs::metadata(file)
        .and_then(|metadata| metadata.modified())
        .ok();
    // Whole seconds, like the index stores them, so an entry equals itself after a round trip.
    let created = metadata
        .header_cards
        .get("DATE")
        .and_then(|raw| CaptureTime::parse(&unquoted(raw)))
        .unwrap_or_else(|| unix_seconds(modified.unwrap_or_else(SystemTime::now)));
    Some(MasterEntry {
        id: id.to_string(),
        name: name.to_string(),
        kind,
        camera: camera_in(metadata),
        gain: metadata.gain,
        iso: metadata.iso,
        temperature: metadata.sensor_temperature,
        exposure_time: metadata.exposure_time,
        width: info.width,
        height: info.height,
        channel_count: info.channel_count,
        filter: metadata.filter.clone(),
        is_bias_subtracted: is_bias_subtracted(metadata),
        created_at: created,
        source_frame_count: metadata
            .header_cards
            .get("NCOMBINE")
            .and_then(|raw| raw.trim_matches(is_swift_whitespace).parse::<i64>().ok()),
        captured_at: metadata.date_obs.as_deref().and_then(CaptureTime::parse),
        uses_camera_clock: master_uses_camera_clock(metadata),
        validity: None,
        origin: MasterOrigin::Library,
    })
}

/// `INSTRUME` of a frame; `None` if the header has none or it is empty (Swift: `MasterLibrary.camera(in:)`).
pub fn camera_in(metadata: &ImageMetadata) -> Option<String> {
    metadata
        .header_cards
        .get("INSTRUME")
        .map(|raw| unquoted(raw))
        .filter(|text| !text.is_empty())
}

/// A raw header value without its quotes, as in `'ZWO ASI294MC'`.
fn unquoted(raw: &str) -> String {
    if raw.starts_with('\'') && raw.ends_with('\'') && raw.chars().count() >= 2 {
        let inner = &raw[1..raw.len() - 1];
        inner
            .replace("''", "'")
            .trim_matches(is_swift_whitespace)
            .to_string()
    } else {
        raw.to_string()
    }
}

/// Swift's `CharacterSet.whitespaces`: spaces and tabs (no line breaks).
fn is_swift_whitespace(character: char) -> bool {
    character.is_whitespace()
        && !matches!(
            character,
            '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}'
        )
}

/// Swift's `CharacterSet.whitespacesAndNewlines`.
fn is_swift_whitespace_or_newline(character: char) -> bool {
    character.is_whitespace()
}

fn unix_seconds(time: SystemTime) -> Moment {
    match time.duration_since(UNIX_EPOCH) {
        Ok(after) => after.as_secs() as i64,
        Err(before) => {
            let duration = before.duration();
            // Rounded down, like `Date.rounded(.down)`.
            -(duration.as_secs() as i64) - i64::from(duration.subsec_nanos() > 0)
        }
    }
}

// MARK: Dates

/// `2026-04-20T22:15:03Z`: what Swift's `.iso8601` date encoding writes (UTC, whole seconds).
pub fn iso8601(moment: Moment) -> String {
    let day = moment.div_euclid(86_400);
    let second = moment.rem_euclid(86_400);
    let (year, month, day_of_month) = CaptureTime::civil_from_days(day);
    format!(
        "{year:04}-{month:02}-{day_of_month:02}T{:02}:{:02}:{:02}Z",
        second / 3600,
        second % 3600 / 60,
        second % 60
    )
}

/// What Swift's `.iso8601` date decoding reads: `yyyy-MM-ddTHH:mm:ss` followed by `Z` or an offset `+HH:MM`.
pub fn parse_iso8601(text: &str) -> Option<Moment> {
    let bytes = text.as_bytes();
    if bytes.len() < 20 {
        return None;
    }
    let number = |from: usize, to: usize| -> Option<i64> {
        let digits = bytes.get(from..to)?;
        digits.iter().all(u8::is_ascii_digit).then(|| {
            digits
                .iter()
                .fold(0i64, |sum, byte| sum * 10 + i64::from(byte - b'0'))
        })
    };
    let at = |index: usize, expected: u8| bytes.get(index) == Some(&expected);
    if !at(4, b'-') || !at(7, b'-') || !at(10, b'T') || !at(13, b':') || !at(16, b':') {
        return None;
    }
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    let (hour, minute, second) = (number(11, 13)?, number(14, 16)?, number(17, 19)?);
    if !(1..=12).contains(&month)
        || !(1..=CaptureTime::days_in_month(year, month)).contains(&day)
        || hour > 23
        || minute > 59
        || second > 59
    {
        return None;
    }
    let offset = match &bytes[19..] {
        b"Z" => 0,
        [sign @ (b'+' | b'-'), rest @ ..] if rest.len() == 5 && rest[2] == b':' => {
            let hours = number(20, 22)?;
            let minutes = number(23, 25)?;
            let value = hours * 3600 + minutes * 60;
            if *sign == b'+' { value } else { -value }
        }
        _ => return None,
    };
    Some(
        CaptureTime::days_from_civil(year, month, day) * 86_400
            + hour * 3600
            + minute * 60
            + second
            - offset,
    )
}

// MARK: Files

fn file_name_of(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The file name without its extension.
fn stem_of(path: &Path) -> String {
    path.file_stem()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Copies a file to a path that must not exist yet (Swift: `copyItem` refuses an existing item, a dangling symbolic link included).
fn copy_new(from: &Path, to: &Path) -> io::Result<()> {
    if to.symlink_metadata().is_ok() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("{} already exists", to.display()),
        ));
    }
    fs::copy(from, to).map(|_| ())
}

/// Deletes a file or a folder with everything in it (Swift: `removeItem`).
fn remove_item(path: &Path) -> io::Result<()> {
    if fs::symlink_metadata(path)?.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

/// Whether two files hold the same bytes (Swift: `contentsEqual`); `false` if either cannot be read.
fn contents_equal(left: &Path, right: &Path) -> bool {
    fn same(left: &Path, right: &Path) -> io::Result<bool> {
        let (mut first, mut second) = (fs::File::open(left)?, fs::File::open(right)?);
        if first.metadata()?.len() != second.metadata()?.len() {
            return Ok(false);
        }
        let (mut a, mut b) = (vec![0u8; 1 << 16], vec![0u8; 1 << 16]);
        loop {
            let read = first.read(&mut a)?;
            if read == 0 {
                return Ok(true);
            }
            second.read_exact(&mut b[..read])?;
            if a[..read] != b[..read] {
                return Ok(false);
            }
        }
    }
    same(left, right).unwrap_or(false)
}

/// The path as far as it can be told without the file system (Swift: `standardizedFileURL`); an existing path is resolved.
fn standardized(path: &Path) -> PathBuf {
    fs::canonicalize(path)
        .unwrap_or_else(|_| std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()))
}

/// Writes next to the target and renames, so a failed write never leaves a half-written file under the target's name.
fn write_atomically(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let temporary = path.with_file_name(format!(
        ".{}.{}.tmp",
        file_name_of(path),
        std::process::id()
    ));
    fs::write(&temporary, bytes)?;
    fs::rename(&temporary, path).inspect_err(|_| {
        let _ = fs::remove_file(&temporary);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_values_round_trip_and_order_is_bias_dark_flat() {
        for kind in MasterKind::ALL {
            assert_eq!(MasterKind::from_raw_value(kind.raw_value()), Some(kind));
        }
        assert_eq!(MasterKind::from_raw_value("light"), None);
        assert!(MasterKind::Bias < MasterKind::Dark && MasterKind::Dark < MasterKind::Flat);
    }

    #[test]
    fn iso8601_round_trips_and_matches_the_swift_text() {
        // 2026-10-24T22:00:00 UTC.
        assert_eq!(iso8601(1_792_879_200), "2026-10-24T22:00:00Z");
        assert_eq!(parse_iso8601("2026-10-24T22:00:00Z"), Some(1_792_879_200));
        assert_eq!(
            parse_iso8601("2026-10-24T23:00:00+01:00"),
            Some(1_792_879_200)
        );
        assert_eq!(parse_iso8601("2026-10-24T22:00:00"), None);
        assert_eq!(parse_iso8601("2026-10-24T22:00:00.5Z"), None);
        assert_eq!(parse_iso8601("not a date"), None);
        assert_eq!(parse_iso8601("2026-02-30T00:00:00Z"), None);
    }

    #[test]
    fn unquoted_strips_quotes_and_doubles() {
        assert_eq!(unquoted("'ZWO ASI294MC'"), "ZWO ASI294MC");
        assert_eq!(unquoted("'It''s  '"), "It's");
        assert_eq!(unquoted("''"), "");
        assert_eq!(unquoted("T"), "T");
        assert_eq!(unquoted("'"), "'");
    }

    #[test]
    fn the_usual_spelling_wins_when_two_spellings_of_one_master_lie_side_by_side() {
        let usual = PathBuf::from("/library/dark.fits");
        let upper = PathBuf::from("/library/dark.FITS");
        let mixed = PathBuf::from("/library/dark.Fits");
        for listing in [
            [usual.clone(), upper.clone()],
            [upper.clone(), usual.clone()],
        ] {
            let found = MasterLibrary::files_by_id(&listing);
            assert_eq!(found["dark"].file_name().unwrap(), "dark.fits");
        }
        // Without the usual spelling the choice is still the same one for every order.
        for listing in [
            [upper.clone(), mixed.clone()],
            [mixed.clone(), upper.clone()],
        ] {
            let found = MasterLibrary::files_by_id(&listing);
            assert_eq!(found["dark"].file_name().unwrap(), "dark.FITS");
        }
    }
}
