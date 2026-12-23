//! Swift: `OverlayPreset.swift` (SIDEREA-176). A named overlay the user can apply to any project. Bundled presets ship with the app and
//! cannot be changed; user presets live as files in an `OverlayPresetLibrary`.

use crate::l10n::{tr, tr_for, trf_for};
use std::cmp::Ordering;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use super::model::{
    Overlay, OverlayAnchor, OverlayBlock, OverlayBorder, OverlayColor, OverlayContent,
    OverlayPlacement, OverlayReference, OverlayText,
};
use super::placeholder::OverlayLanguage;

#[derive(Debug, Clone, PartialEq)]
pub struct OverlayPreset {
    pub id: Uuid,
    pub name: String,
    pub overlay: Overlay,
    /// Not stored in a file: a preset read from disk is never bundled.
    pub is_bundled: bool,
}

impl OverlayPreset {
    pub fn new(name: impl Into<String>, overlay: Overlay) -> OverlayPreset {
        OverlayPreset {
            id: Uuid::new_v4(),
            name: name.into(),
            overlay,
            is_bundled: false,
        }
    }
}

/// The presets that come with the app.
pub struct OverlayPresets;

impl OverlayPresets {
    /// Fixed, so a project can remember that it was set up from the starter.
    pub const STARTER_ID: Uuid = Uuid::from_u128(0x5D3A8B1E_6C0F_4E27_9A41_7B2C9D4F1A60);

    const STARTER_BLOCK_ID: Uuid = Uuid::from_u128(0xC4E1A7D2_3B58_4F90_8E6A_12D7B5C93F04);

    /// The picture on a black border, four lines of credit in the bottom border: 2 % border around, 10 % below; text of 1.6 % at a
    /// line height of 1.3, so four lines are 8.32 % and sit 0.9 % above the bottom edge, inside the border.
    pub fn starter(language: OverlayLanguage) -> OverlayPreset {
        let credit = tr_for("© Your Name", language.language());
        let name = tr_for("Starter", language.language());
        let text = OverlayText {
            text: [
                credit.as_str(),
                "{Objekt} · {Zeitraum}",
                "{Teleskop} · {Kamera}",
                "{Gesamtzeit} · {Filter}",
            ]
            .join("\n"),
            color: OverlayColor::WHITE,
            line_spacing: 1.3,
            ..OverlayText::default()
        };
        let block = OverlayBlock {
            id: Self::STARTER_BLOCK_ID,
            placement: OverlayPlacement::new(
                OverlayAnchor::BottomLeading,
                OverlayReference::Canvas,
                2.0,
                0.9,
                1.6,
            ),
            content: OverlayContent::Text(text),
        };
        OverlayPreset {
            id: Self::STARTER_ID,
            name: name.to_string(),
            overlay: Overlay::new(
                Some(OverlayBorder::new(OverlayColor::BLACK, 2.0, 2.0, 10.0, 2.0)),
                vec![block],
            ),
            is_bundled: true,
        }
    }

    pub fn bundled(language: OverlayLanguage) -> Vec<OverlayPreset> {
        vec![Self::starter(language)]
    }

    const LANGUAGES: [OverlayLanguage; 2] = [OverlayLanguage::English, OverlayLanguage::German];

    /// Every bundled preset as it reads in each language. The starter holds a localized text, so a project set up from it in one
    /// language holds that language's overlay for good.
    fn bundled_in_every_language() -> Vec<OverlayPreset> {
        Self::LANGUAGES
            .into_iter()
            .flat_map(Self::bundled)
            .collect()
    }

    /// The names of the bundled presets in every language; a user preset may not take one.
    pub fn bundled_names() -> Vec<String> {
        Self::bundled_in_every_language()
            .into_iter()
            .map(|preset| preset.name)
            .collect()
    }

    /// Whether `overlay` is what `preset` holds. A bundled preset also counts when it matches the same preset in the other
    /// language, so a project set up in German is not "changed" after the app is switched to English.
    pub fn is_unchanged(overlay: &Overlay, preset: &OverlayPreset) -> bool {
        if &preset.overlay == overlay {
            return true;
        }
        preset.is_bundled
            && Self::bundled_in_every_language()
                .iter()
                .any(|bundled| bundled.id == preset.id && &bundled.overlay == overlay)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverlayPresetError {
    /// The file is not JSON or does not say it is an overlay preset.
    NotAPreset,
    /// It says it is a preset but its content cannot be read (damaged, or written by a version this one cannot follow).
    Unreadable,
    NameTaken,
    EmptyName,
    BundledReadOnly,
    NotFound,
    /// The folder or a file of the library could not be read or written.
    Io(String),
}

impl fmt::Display for OverlayPresetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OverlayPresetError::NotAPreset => {
                f.write_str(&tr("This file is not an overlay preset."))
            }
            OverlayPresetError::Unreadable => {
                f.write_str(&tr("The overlay preset could not be read."))
            }
            OverlayPresetError::NameTaken => {
                f.write_str(&tr("A preset with this name already exists."))
            }
            OverlayPresetError::EmptyName => f.write_str(&tr("A preset needs a name.")),
            OverlayPresetError::BundledReadOnly => f.write_str(&tr(
                "Built-in presets cannot be changed. Duplicate it first.",
            )),
            OverlayPresetError::NotFound => f.write_str(&tr("The preset no longer exists.")),
            OverlayPresetError::Io(reason) => f.write_str(reason),
        }
    }
}

impl std::error::Error for OverlayPresetError {}

/// What reading a preset file gave: the preset (with a fresh id), and what the reader could not follow.
#[derive(Debug, Clone, PartialEq)]
pub struct OverlayPresetImport {
    pub preset: OverlayPreset,
    /// The file was written by a newer version; it decoded, but may hold settings this version does not know.
    pub newer_version: bool,
    /// Key paths present in the file that this version does not keep (`overlay.blocks[0].placement.rotation`). An import tells the
    /// user about them instead of dropping them silently.
    pub ignored_fields: Vec<String>,
}

/// The preset as a file (`.json`): a small envelope around the `Overlay`, the logo embedded as base64.
#[derive(Debug, Serialize, Deserialize)]
pub struct OverlayPresetFile {
    pub format: String,
    pub version: u32,
    pub name: String,
    pub overlay: Overlay,
}

impl OverlayPresetFile {
    pub const FORMAT: &'static str = "siderea-overlay-preset";
    pub const CURRENT_VERSION: u32 = 1;

    pub fn encoded(preset: &OverlayPreset) -> Result<Vec<u8>, OverlayPresetError> {
        let file = OverlayPresetFile {
            format: Self::FORMAT.to_string(),
            version: Self::CURRENT_VERSION,
            name: preset.name.clone(),
            overlay: preset.overlay.clone(),
        };
        let value =
            serde_json::to_value(&file).map_err(|e| OverlayPresetError::Io(e.to_string()))?;
        serde_json::to_vec_pretty(&value).map_err(|e| OverlayPresetError::Io(e.to_string()))
    }

    pub fn decoded(data: &[u8]) -> Result<OverlayPresetImport, OverlayPresetError> {
        let object: Value =
            serde_json::from_slice(data).map_err(|_| OverlayPresetError::NotAPreset)?;
        if object.get("format").and_then(Value::as_str) != Some(Self::FORMAT) {
            return Err(OverlayPresetError::NotAPreset);
        }
        let file: OverlayPresetFile =
            serde_json::from_value(object.clone()).map_err(|_| OverlayPresetError::Unreadable)?;
        if file.name.trim().is_empty() {
            return Err(OverlayPresetError::Unreadable);
        }
        let preset = OverlayPreset::new(file.name.clone(), file.overlay.clone());
        let kept: Value = serde_json::from_slice(&Self::encoded(&preset)?)
            .map_err(|_| OverlayPresetError::Unreadable)?;
        Ok(OverlayPresetImport {
            newer_version: file.version > Self::CURRENT_VERSION,
            ignored_fields: missing_paths(&object, Some(&kept), ""),
            preset,
        })
    }
}

/// The key paths of `original` that `kept` does not have. JSON `null` counts as absent: an optional field written as null is not a
/// lost setting.
fn missing_paths(original: &Value, kept: Option<&Value>, prefix: &str) -> Vec<String> {
    match original {
        Value::Object(entries) => {
            let other = kept.and_then(Value::as_object);
            // The keys sorted, like the Swift reader reports them.
            let mut keys: Vec<&String> = entries.keys().collect();
            keys.sort();
            keys.into_iter()
                .flat_map(|key| {
                    let path = if prefix.is_empty() {
                        key.clone()
                    } else {
                        format!("{prefix}.{key}")
                    };
                    let value = &entries[key];
                    if value.is_null() {
                        return Vec::new();
                    }
                    match other.and_then(|other| other.get(key)) {
                        None => vec![path],
                        Some(matching) => missing_paths(value, Some(matching), &path),
                    }
                })
                .collect()
        }
        Value::Array(items) => {
            let other = kept.and_then(Value::as_array);
            items
                .iter()
                .enumerate()
                .flat_map(|(index, value)| {
                    missing_paths(
                        value,
                        other.and_then(|other| other.get(index)),
                        &format!("{prefix}[{index}]"),
                    )
                })
                .collect()
        }
        _ => Vec::new(),
    }
}

/// The user's presets: one `<uuid>.json` per preset in a folder the app chooses (created on the first save).
#[derive(Debug, Clone)]
pub struct OverlayPresetLibrary {
    pub folder: PathBuf,
}

/// What `listing` found: the presets by name, and the files that could not be read.
#[derive(Debug, Clone, PartialEq)]
pub struct OverlayPresetListing {
    pub presets: Vec<OverlayPreset>,
    pub skipped: Vec<String>,
}

impl OverlayPresetLibrary {
    pub fn new(folder: impl Into<PathBuf>) -> OverlayPresetLibrary {
        OverlayPresetLibrary {
            folder: folder.into(),
        }
    }

    /// Where the app keeps the user's presets: `Siderea/OverlayPresets` inside the platform's application data folder.
    pub fn default_folder(app_support: &Path) -> PathBuf {
        app_support.join("Siderea").join("OverlayPresets")
    }

    /// The user presets by name, and the files that could not be read. A damaged file never hides the others.
    pub fn listing(&self) -> Result<OverlayPresetListing, OverlayPresetError> {
        if !self.folder.exists() {
            return Ok(OverlayPresetListing {
                presets: Vec::new(),
                skipped: Vec::new(),
            });
        }
        let entries = fs::read_dir(&self.folder).map_err(io_error)?;
        let mut presets = Vec::new();
        let mut skipped = Vec::new();
        for entry in entries {
            let path = entry.map_err(io_error)?.path();
            let is_json = path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("json"));
            if !is_json {
                continue;
            }
            match self.read(&path) {
                Ok(preset) => presets.push(preset),
                Err(_) => skipped.push(file_name(&path)),
            }
        }
        presets.sort_by(|a, b| localized_standard_compare(&a.name, &b.name));
        skipped.sort();
        Ok(OverlayPresetListing { presets, skipped })
    }

    pub fn save(&self, preset: &OverlayPreset) -> Result<(), OverlayPresetError> {
        if preset.is_bundled {
            return Err(OverlayPresetError::BundledReadOnly);
        }
        let name = preset.name.trim().to_string();
        if name.is_empty() {
            return Err(OverlayPresetError::EmptyName);
        }
        let mut taken: Vec<String> = self
            .listing()?
            .presets
            .into_iter()
            .filter(|other| other.id != preset.id)
            .map(|other| other.name)
            .collect();
        taken.extend(OverlayPresets::bundled_names());
        if taken.iter().any(|other| equal_ignoring_case(other, &name)) {
            return Err(OverlayPresetError::NameTaken);
        }
        let mut stored = preset.clone();
        stored.name = name;
        fs::create_dir_all(&self.folder).map_err(io_error)?;
        let data = OverlayPresetFile::encoded(&stored)?;
        crate::format::write_atomically(&self.url(preset.id), &data)
            .map_err(|error| OverlayPresetError::Io(error.to_string()))
    }

    /// Removing a preset that is already gone is not an error.
    pub fn delete(&self, id: Uuid) -> Result<(), OverlayPresetError> {
        let path = self.url(id);
        if !path.exists() {
            return Ok(());
        }
        fs::remove_file(path).map_err(io_error)
    }

    pub fn rename(&self, id: Uuid, name: &str) -> Result<(), OverlayPresetError> {
        let path = self.url(id);
        if !path.exists() {
            return Err(OverlayPresetError::NotFound);
        }
        let mut preset = self.read(&path)?;
        preset.name = name.to_string();
        self.save(&preset)
    }

    /// A user copy named "<name> copy" (made unique); works for bundled presets too.
    pub fn duplicate(
        &self,
        id: Uuid,
        language: OverlayLanguage,
    ) -> Result<OverlayPreset, OverlayPresetError> {
        let source = if let Some(bundled) = OverlayPresets::bundled(language)
            .into_iter()
            .find(|preset| preset.id == id)
        {
            bundled
        } else if self.url(id).exists() {
            self.read(&self.url(id))?
        } else {
            return Err(OverlayPresetError::NotFound);
        };
        let base = trf_for("%@ copy", language.language(), &[&source.name]);
        let names: Vec<String> = self
            .listing()?
            .presets
            .into_iter()
            .map(|p| p.name)
            .collect();
        let copy = OverlayPreset::new(Self::unique_name(&base, &names), source.overlay);
        self.save(&copy)?;
        Ok(copy)
    }

    /// `base`, or `base 2`, `base 3` … the first one no name in `names` has (compared without regard to case).
    pub fn unique_name(base: &str, names: &[String]) -> String {
        let taken = |candidate: &str| {
            names
                .iter()
                .any(|name| equal_ignoring_case(name, candidate))
        };
        if !taken(base) {
            return base.to_string();
        }
        let mut number = 2;
        while taken(&format!("{base} {number}")) {
            number += 1;
        }
        format!("{base} {number}")
    }

    fn url(&self, id: Uuid) -> PathBuf {
        self.folder.join(format!(
            "{}.json",
            id.hyphenated().to_string().to_uppercase()
        ))
    }

    /// The preset in one file; its id is the file's name, not part of the content.
    fn read(&self, path: &Path) -> Result<OverlayPreset, OverlayPresetError> {
        let id = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .and_then(|stem| Uuid::parse_str(stem).ok())
            .ok_or(OverlayPresetError::NotAPreset)?;
        let data = fs::read(path).map_err(io_error)?;
        let mut preset = OverlayPresetFile::decoded(&data)?.preset;
        preset.id = id;
        Ok(preset)
    }
}

fn io_error(error: std::io::Error) -> OverlayPresetError {
    OverlayPresetError::Io(error.to_string())
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn equal_ignoring_case(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// Finder-like name order (`localizedStandardCompare`): without regard to case, a run of digits counts as its number.
fn localized_standard_compare(a: &str, b: &str) -> Ordering {
    fn chunks(text: &str) -> Vec<(bool, String)> {
        let mut result: Vec<(bool, String)> = Vec::new();
        for c in text.to_lowercase().chars() {
            let digit = c.is_ascii_digit();
            match result.last_mut() {
                Some((is_digit, run)) if *is_digit == digit => run.push(c),
                _ => result.push((digit, c.to_string())),
            }
        }
        result
    }
    let (left, right) = (chunks(a), chunks(b));
    for (x, y) in left.iter().zip(&right) {
        let order = if x.0 && y.0 {
            let (nx, ny) = (x.1.trim_start_matches('0'), y.1.trim_start_matches('0'));
            nx.len().cmp(&ny.len()).then_with(|| nx.cmp(ny))
        } else {
            x.1.cmp(&y.1)
        };
        if order != Ordering::Equal {
            return order;
        }
    }
    left.len().cmp(&right.len())
}
