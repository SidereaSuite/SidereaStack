//! The manifest `project.siderea` in the project folder (Swift: `FrameProjectFile.swift`): JSON with the project name, a format
//! version and one reference per frame. The frames themselves are never copied into it; a reference is the path plus, where the
//! platform has them, a bookmark that still finds the file after it was moved or renamed. Group assignment is stored as chosen, so
//! a frame the user moved stays there even if its `IMAGETYP` says otherwise.
//!
//! The block that belongs to another ticket (`exportOverlay`: SIDEREA-254) is read and written back as the JSON value it is. The
//! `variants` block is typed (`stack_variant.rs`, SIDEREA-247).

use crate::l10n::tr;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use stack_core::{BayerPattern, SkyCoordinate};
use stack_io::ImageFormatRegistry;

use crate::calibration_sets::MasterSlot;
use crate::frame_project::{FrameProject, MissingFrame};
use crate::master_library::MasterKind;
use crate::master_matching::MasterChoice;
use crate::mosaic_tile::MosaicTile;
use crate::project_folder::ProjectFolder;
use crate::project_stack_settings::ProjectStackSettings;
use crate::session_editing::FlatOverrideKey;
use crate::sessions::{CaptureScope, CaptureSession};
use crate::stack_variant::{StackVariant, VariantEntry};
use crate::stacking_session::{FrameGroup, SessionFrame, StackingSession};
use crate::swift_json::{SwiftJsonStyle, to_swift_json};
use crate::time::Zone;
use crate::untrusted_path::reaches_network_or_device;

/// The format version this code writes and the newest it reads.
pub const CURRENT_FILE_VERSION: i64 = 1;

/// Security-scoped bookmarks of files (Swift: `FileBookmarking` in SidereaIO). The Tauri app decides what stands behind them.
pub trait FileBookmarking {
    /// Bookmark data for a file the app may access right now, or `None` if none can be made.
    fn bookmark(&self, path: &Path) -> Option<Vec<u8>>;
    /// The current location of the file a bookmark points to, even if it was moved or renamed; `None` if the bookmark is stale
    /// beyond repair or the file is gone.
    fn resolve(&self, bookmark: &[u8]) -> Option<PathBuf>;
}

/// For platforms and tests without bookmarks: projects remember paths only.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoBookmarks;

impl FileBookmarking for NoBookmarks {
    fn bookmark(&self, _path: &Path) -> Option<Vec<u8>> {
        None
    }

    fn resolve(&self, _bookmark: &[u8]) -> Option<PathBuf> {
        None
    }
}

/// Why a project could not be opened, created or saved. The texts are the English ones of Swift's `errorDescription`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameProjectFileError {
    /// The manifest was written by a newer version of the app.
    UnsupportedVersion(i64),
    /// The manifest is not a Siderea project, or damaged.
    Unreadable,
    /// The folder has no `project.siderea`, so it is not a project.
    NotAProjectFolder,
    /// Creating a project into a folder that already is one would overwrite it.
    FolderAlreadyHoldsProject,
    /// A file or folder of the project could not be written; the text is what the system said.
    Io(String),
}

impl fmt::Display for FrameProjectFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FrameProjectFileError::UnsupportedVersion(version) => write!(
                f,
                "This project was saved by a newer version of Siderea Stack (file format {version}). Update Siderea Stack to open it."
            ),
            FrameProjectFileError::Unreadable => f.write_str(
                &tr("This folder's project.siderea is not a valid Siderea Stack project, or it is damaged. Restore project.siderea from a backup, or choose another folder."),
            ),
            FrameProjectFileError::NotAProjectFolder => f.write_str(
                &tr("This folder is not a Siderea Stack project: it has no project.siderea file. Choose the project folder itself, the one that contains project.siderea."),
            ),
            FrameProjectFileError::FolderAlreadyHoldsProject => f.write_str(
                &tr("This folder already holds a Siderea Stack project. Choose another folder, or open that project instead."),
            ),
            FrameProjectFileError::Io(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for FrameProjectFileError {}

impl From<std::io::Error> for FrameProjectFileError {
    fn from(error: std::io::Error) -> FrameProjectFileError {
        FrameProjectFileError::Io(error.to_string())
    }
}

// MARK: - The JSON of the manifest (Swift: `ProjectFileContents`)

#[derive(Serialize, Deserialize)]
struct ProjectFileContents {
    version: i64,
    name: String,
    /// The IANA identifier of the zone that decides where a night ends (SIDEREA-116).
    #[serde(rename = "timeZone", default, skip_serializing_if = "Option::is_none")]
    time_zone: Option<String>,
    frames: Vec<FrameJson>,
    #[serde(
        rename = "masterChoices",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    master_choices: Option<Vec<MasterChoiceJson>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sessions: Option<Vec<SessionJson>>,
    #[serde(
        rename = "flatOverrides",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    flat_overrides: Option<Vec<FlatOverrideJson>>,
    #[serde(
        rename = "stackSettings",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    stack_settings: Option<StackSettingsJson>,
    #[serde(
        rename = "exportOverlay",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    export_overlay: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tiles: Option<Vec<TileJson>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    variants: Option<Vec<VariantEntry>>,
}

/// Just the version, read first: a file of a newer version may not match `ProjectFileContents` any more.
#[derive(Deserialize)]
struct ProjectFileVersion {
    version: i64,
}

#[derive(Serialize, Deserialize)]
struct FrameJson {
    path: String,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "base64_bytes"
    )]
    bookmark: Option<Vec<u8>>,
    #[serde(with = "group_name")]
    group: FrameGroup,
    /// Only written for an excluded frame (SIDEREA-83); absent means stacked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    excluded: Option<bool>,
    /// Only written for a frame the user keeps although the analysis marks it (SIDEREA-111).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    keep: Option<bool>,
    /// A session id or "all", only written for a frame the user assigned to one session or to all (SIDEREA-96).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    session: Option<String>,
    /// The ids of two sessions or more, only written for a frame assigned to a set of sessions (SIDEREA-105).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sessions: Option<Vec<String>>,
    /// The id of the tile the user put a light into (SIDEREA-156).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tile: Option<String>,
}

/// A tile of the mosaic (SIDEREA-156). `name` and `lastReference` are only written when set.
#[derive(Serialize, Deserialize)]
struct TileJson {
    id: String,
    number: i64,
    ra: f64,
    dec: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(
        rename = "lastReference",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    last_reference: Option<String>,
}

impl TileJson {
    fn new(tile: &MosaicTile) -> TileJson {
        TileJson {
            id: tile.id.clone(),
            number: tile.number,
            ra: tile.center.ra,
            dec: tile.center.dec,
            name: tile.name.clone(),
            last_reference: tile.last_reference.as_ref().map(|path| path_text(path)),
        }
    }

    fn tile(&self) -> MosaicTile {
        MosaicTile {
            id: self.id.clone(),
            number: self.number,
            center: SkyCoordinate::new(self.ra, self.dec),
            name: self.name.clone().filter(|name| !name.is_empty()),
            last_reference: self.last_reference.as_ref().map(PathBuf::from),
        }
    }
}

/// A session the project stores itself: one made by hand, later a renamed night (SIDEREA-96).
#[derive(Serialize, Deserialize)]
struct SessionJson {
    id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    night: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    /// Only written for a session left out of the stack (SIDEREA-98).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    excluded: Option<bool>,
    /// Only written for a session with a note (SIDEREA-109).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    notes: Option<String>,
}

/// The lights of a session and filter that run without a flat (SIDEREA-98): `source` is "none". A session id there is a flat of
/// that session the lights used to take; loading turns it into an assignment and it is not written again.
#[derive(Serialize, Deserialize)]
struct FlatOverrideJson {
    session: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    filter: Option<String>,
    source: String,
}

/// What the project decided about project or library masters; `master` is absent for "declined".
#[derive(Serialize, Deserialize)]
struct MasterChoiceJson {
    kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    set: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    session: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    master: Option<String>,
}

/// The Stack step's settings (SIDEREA-131). Every field is optional: absent means the default. Floats are `f64` here because the
/// Swift `Float` is written in its shortest form (`0.1`, not `0.10000000149011612`).
#[derive(Serialize, Deserialize)]
struct StackSettingsJson {
    #[serde(
        rename = "bayerOverride",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    bayer_override: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reference: Option<String>,
    #[serde(rename = "lowSigma", default, skip_serializing_if = "Option::is_none")]
    low_sigma: Option<f64>,
    #[serde(rename = "highSigma", default, skip_serializing_if = "Option::is_none")]
    high_sigma: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    normalizes: Option<bool>,
    #[serde(
        rename = "makesRejectionMap",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    makes_rejection_map: Option<bool>,
    #[serde(
        rename = "correctsCosmetics",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    corrects_cosmetics: Option<bool>,
    #[serde(
        rename = "addsMastersToLibrary",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    adds_masters_to_library: Option<bool>,
    #[serde(
        rename = "mirrorsResults",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    mirrors_results: Option<bool>,
    /// Only written when on (SIDEREA-156).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mosaic: Option<bool>,
    /// Only written when on.
    #[serde(
        rename = "savesDiskSpace",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    saves_disk_space: Option<bool>,
}

impl StackSettingsJson {
    fn new(settings: &ProjectStackSettings) -> StackSettingsJson {
        StackSettingsJson {
            bayer_override: settings
                .bayer_override
                .map(|pattern| pattern.as_str().to_string()),
            reference: settings.reference.as_ref().map(|path| path_text(path)),
            low_sigma: Some(shortest(settings.low_sigma)),
            high_sigma: Some(shortest(settings.high_sigma)),
            normalizes: Some(settings.normalizes),
            makes_rejection_map: Some(settings.makes_rejection_map),
            corrects_cosmetics: Some(settings.corrects_cosmetics),
            adds_masters_to_library: Some(settings.adds_masters_to_library),
            mirrors_results: Some(settings.mirrors_results),
            mosaic: settings.mosaic.then_some(true),
            saves_disk_space: settings.saves_disk_space.then_some(true),
        }
    }

    fn settings(&self) -> ProjectStackSettings {
        let defaults = ProjectStackSettings::default();
        ProjectStackSettings {
            bayer_override: self.bayer_override.as_deref().and_then(|name| {
                BayerPattern::ALL
                    .into_iter()
                    .find(|pattern| pattern.as_str() == name)
            }),
            reference: self
                .reference
                .as_deref()
                .filter(|path| !reaches_network_or_device(path))
                .map(PathBuf::from),
            low_sigma: self
                .low_sigma
                .map_or(defaults.low_sigma, |value| value as f32),
            high_sigma: self
                .high_sigma
                .map_or(defaults.high_sigma, |value| value as f32),
            normalizes: self.normalizes.unwrap_or(defaults.normalizes),
            makes_rejection_map: self
                .makes_rejection_map
                .unwrap_or(defaults.makes_rejection_map),
            corrects_cosmetics: self
                .corrects_cosmetics
                .unwrap_or(defaults.corrects_cosmetics),
            adds_masters_to_library: self
                .adds_masters_to_library
                .unwrap_or(defaults.adds_masters_to_library),
            mirrors_results: self.mirrors_results.unwrap_or(defaults.mirrors_results),
            mosaic: self.mosaic.unwrap_or(defaults.mosaic),
            saves_disk_space: self.saves_disk_space.unwrap_or(defaults.saves_disk_space),
        }
    }
}

/// An `f32` as the `f64` with the same shortest decimal text (0.1f32 becomes 0.1, not 0.10000000149011612).
fn shortest(value: f32) -> f64 {
    value
        .to_string()
        .parse()
        .unwrap_or_else(|_| f64::from(value))
}

fn path_text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// `Data` as the base64 text `JSONEncoder` writes; text that is no base64 makes the whole manifest unreadable, as in Swift.
mod base64_bytes {
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(
        bytes: &Option<Vec<u8>>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        match bytes {
            Some(bytes) => serializer.serialize_str(&STANDARD.encode(bytes)),
            None => serializer.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<Vec<u8>>, D::Error> {
        match Option::<String>::deserialize(deserializer)? {
            Some(text) => STANDARD
                .decode(text)
                .map(Some)
                .map_err(serde::de::Error::custom),
            None => Ok(None),
        }
    }
}

/// `FrameGroup` as its raw value; a name this version does not know makes the manifest unreadable, as in Swift.
mod group_name {
    use serde::{Deserialize, Deserializer, Serializer};

    use crate::stacking_session::FrameGroup;

    pub fn serialize<S: Serializer>(group: &FrameGroup, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(group.raw_value())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<FrameGroup, D::Error> {
        let name = String::deserialize(deserializer)?;
        FrameGroup::from_raw_value(&name)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown frame group {name}")))
    }
}

// MARK: - Writing and reading

impl FrameProject {
    pub const CURRENT_FILE_VERSION: i64 = CURRENT_FILE_VERSION;

    /// The text the manifest stores as the `source` of a lights override that runs without a flat.
    pub const WITHOUT_FLAT_VALUE: &'static str = "none";

    /// What the manifest says about the sessions of a frame: its one session or "all" in `session`, two or more in `sessions`.
    fn session_fields(&self, url: &Path) -> (Option<String>, Option<Vec<String>>) {
        let Some(scope) = self.capture_scopes.get(url) else {
            return (None, None);
        };
        if scope.session_ids.len() > 1 {
            return (None, Some(scope.sorted_ids()));
        }
        (
            Some(
                scope
                    .single_session()
                    .map_or_else(|| CaptureScope::ALL_VALUE.to_string(), str::to_string),
            ),
            None,
        )
    }

    fn frame_json(&self, url: &Path, bookmark: Option<Vec<u8>>, group: FrameGroup) -> FrameJson {
        let (session, sessions) = self.session_fields(url);
        FrameJson {
            path: path_text(url),
            bookmark,
            group,
            excluded: self.is_excluded(url).then_some(true),
            keep: self.is_kept(url).then_some(true),
            session,
            sessions,
            tile: self.tile_overrides.get(url).cloned(),
        }
    }

    /// The project manifest as JSON text, written the way Swift writes it (sorted keys, pretty printed). A bookmark is made for
    /// every frame that is loaded; missing frames keep theirs.
    pub fn encoded(
        &self,
        bookmarks: &dyn FileBookmarking,
    ) -> Result<Vec<u8>, FrameProjectFileError> {
        let mut frames = Vec::new();
        for group in FrameGroup::ALL {
            // Loaded and missing frames go out in the order the file had them.
            let loaded = &self.session[group];
            let gone = self.missing_in(group);
            for index in 0..=loaded.len() {
                for frame in &gone {
                    if frame
                        .loaded_before
                        .map_or(loaded.len(), |before| before.min(loaded.len()))
                        == index
                    {
                        frames.push(self.frame_json(&frame.url, frame.bookmark.clone(), group));
                    }
                }
                if let Some(frame) = loaded.get(index) {
                    frames.push(self.frame_json(&frame.url, bookmarks.bookmark(&frame.url), group));
                }
            }
        }
        let choices: Vec<MasterChoiceJson> = self
            .master_choices
            .iter()
            .map(|(slot, choice)| MasterChoiceJson {
                kind: slot.kind.raw_value().to_string(),
                set: slot.label.clone(),
                session: slot.session.clone(),
                master: match choice {
                    MasterChoice::Accepted(id) => Some(id.clone()),
                    MasterChoice::Declined => None,
                },
            })
            .collect();
        let sessions: Vec<SessionJson> = self
            .capture_sessions
            .iter()
            .map(|session| SessionJson {
                id: session.id.clone(),
                night: session.night.clone(),
                name: session.name.clone(),
                excluded: session.is_excluded.then_some(true),
                notes: session.notes.clone().filter(|notes| !notes.is_empty()),
            })
            .collect();
        let overrides: Vec<FlatOverrideJson> = self
            .flat_overrides
            .iter()
            .map(|key| FlatOverrideJson {
                session: key.session.clone(),
                filter: key.filter.clone(),
                source: Self::WITHOUT_FLAT_VALUE.to_string(),
            })
            .collect();
        let mut tiles: Vec<&MosaicTile> = self.tiles.iter().collect();
        tiles.sort_by_key(|tile| tile.number);
        let tile_entries: Vec<TileJson> = tiles.into_iter().map(TileJson::new).collect();
        let contents = ProjectFileContents {
            version: CURRENT_FILE_VERSION,
            name: self.name.clone(),
            time_zone: Some(self.time_zone.identifier().to_string()),
            frames,
            master_choices: (!choices.is_empty()).then_some(choices),
            sessions: (!sessions.is_empty()).then_some(sessions),
            flat_overrides: (!overrides.is_empty()).then_some(overrides),
            stack_settings: (self.stack_settings != ProjectStackSettings::default())
                .then(|| StackSettingsJson::new(&self.stack_settings)),
            export_overlay: (!self.export_overlay.is_null()).then(|| self.export_overlay.clone()),
            tiles: (!tile_entries.is_empty()).then_some(tile_entries),
            variants: (!self.variants.is_empty())
                .then(|| self.variants.iter().map(VariantEntry::new).collect()),
        };
        let value = serde_json::to_value(&contents)
            .map_err(|error| FrameProjectFileError::Io(error.to_string()))?;
        Ok(to_swift_json(&value, SwiftJsonStyle::PRETTY_UNESCAPED_SLASHES).into_bytes())
    }

    /// Reads a project from its manifest (Swift: `init(decoding:bookmarks:timeZone:)`). Only the headers of the frames are read,
    /// never their pixels. A frame whose file cannot be found or read ends up in `missing` instead of failing the whole project.
    /// `time_zone` is the zone of a manifest that stores none (or an unknown one), which is the Mac's zone in the app.
    pub fn decode(
        data: &[u8],
        bookmarks: &dyn FileBookmarking,
        time_zone: &Zone,
    ) -> Result<FrameProject, FrameProjectFileError> {
        Self::decode_with_formats(data, bookmarks, time_zone, &ImageFormatRegistry::portable())
    }

    /// `decode` with the readers `formats` names for the headers of the frames.
    pub fn decode_with_formats(
        data: &[u8],
        bookmarks: &dyn FileBookmarking,
        time_zone: &Zone,
        formats: &ImageFormatRegistry,
    ) -> Result<FrameProject, FrameProjectFileError> {
        let version = serde_json::from_slice::<ProjectFileVersion>(data)
            .map_err(|_| FrameProjectFileError::Unreadable)?
            .version;
        if version > CURRENT_FILE_VERSION {
            return Err(FrameProjectFileError::UnsupportedVersion(version));
        }
        let contents: ProjectFileContents =
            serde_json::from_slice(data).map_err(|_| FrameProjectFileError::Unreadable)?;

        let mut session = StackingSession::new();
        let mut missing: Vec<MissingFrame> = Vec::new();
        let mut known: BTreeSet<PathBuf> = BTreeSet::new();
        let mut excluded = BTreeSet::new();
        let mut kept = BTreeSet::new();
        let mut scopes: BTreeMap<PathBuf, CaptureScope> = BTreeMap::new();
        let mut tile_of_light: BTreeMap<PathBuf, String> = BTreeMap::new();
        for frame in &contents.frames {
            // The bookmark first: it knows where a moved file is now, and resolving it opens the sandbox scope.
            let url = frame
                .bookmark
                .as_deref()
                .and_then(|bookmark| bookmarks.resolve(bookmark))
                .unwrap_or_else(|| PathBuf::from(&frame.path));
            if !known.insert(StackingSession::duplicate_key(&url)) {
                continue;
            }
            // A path that reaches a server would be opened by `read_info` below: a hostile project could collect the user's
            // NTLM hash. Such a frame is listed as missing and never touched.
            let reaches_network = reaches_network_or_device(&frame.path);
            if frame.excluded == Some(true) {
                excluded.insert(url.clone());
            }
            if frame.keep == Some(true) {
                kept.insert(url.clone());
            }
            if let Some(ids) = frame.sessions.as_ref().filter(|ids| !ids.is_empty()) {
                scopes.insert(
                    url.clone(),
                    CaptureScope::new(ids.iter().cloned().collect()),
                );
            } else if let Some(value) = frame.session.as_deref().filter(|value| !value.is_empty()) {
                scopes.insert(url.clone(), CaptureScope::from_manifest_value(value));
            }
            if frame.group == FrameGroup::Lights
                && let Some(tile) = frame.tile.as_ref().filter(|tile| !tile.is_empty())
            {
                tile_of_light.insert(url.clone(), tile.clone());
            }
            let info = if reaches_network {
                None
            } else {
                StackingSession::read_info(&url, formats).ok()
            };
            if let Some(info) = info {
                session.restore(SessionFrame::new(url, info), frame.group);
            } else {
                missing.push(MissingFrame {
                    url,
                    group: frame.group,
                    bookmark: frame.bookmark.clone(),
                    loaded_before: Some(session[frame.group].len()),
                });
            }
        }
        let mut choices: BTreeMap<MasterSlot, MasterChoice> = BTreeMap::new();
        for choice in contents.master_choices.iter().flatten() {
            // A kind this version does not know is dropped.
            let Some(kind) = MasterKind::from_raw_value(&choice.kind) else {
                continue;
            };
            let slot = MasterSlot::new(kind, choice.set.as_deref(), choice.session.as_deref());
            choices.insert(
                slot,
                choice
                    .master
                    .clone()
                    .map_or(MasterChoice::Declined, MasterChoice::Accepted),
            );
        }
        let mut without_flat = BTreeSet::new();
        let mut legacy_flat_sources: Vec<(FlatOverrideKey, String)> = Vec::new();
        for entry in contents.flat_overrides.iter().flatten() {
            let key = FlatOverrideKey::new(entry.session.clone(), entry.filter.as_deref());
            if entry.source == Self::WITHOUT_FLAT_VALUE {
                without_flat.insert(key);
            } else {
                legacy_flat_sources.push((key, entry.source.clone()));
            }
        }
        // A tile id twice keeps the first; an override into a tile the manifest does not have is dropped.
        let mut tiles: Vec<MosaicTile> = Vec::new();
        for entry in contents.tiles.iter().flatten() {
            if !tiles.iter().any(|tile| tile.id == entry.id) {
                tiles.push(entry.tile());
            }
        }
        tiles.sort_by_key(|tile| tile.number);
        let tile_ids: BTreeSet<&str> = tiles.iter().map(|tile| tile.id.as_str()).collect();
        let tile_overrides: BTreeMap<PathBuf, String> = tile_of_light
            .into_iter()
            .filter(|(_, tile)| tile_ids.contains(tile.as_str()))
            .collect();
        // A variant id twice keeps the first; an entry without a readable id is dropped.
        let mut variants: Vec<StackVariant> = Vec::new();
        for entry in contents.variants.iter().flatten() {
            if let Some(variant) = entry.variant()
                && !variants.iter().any(|known| known.id == variant.id)
            {
                variants.push(variant);
            }
        }
        // The stored zone wins over the Mac's: a project keeps its nights wherever it is opened (SIDEREA-116).
        let stored_zone = contents.time_zone.as_deref().and_then(Zone::stored);
        let zone_is_stored = stored_zone.is_some();
        let mut project = FrameProject::new(contents.name.clone());
        project.session = session;
        project.missing = missing;
        project.master_choices = choices;
        project.excluded = excluded;
        project.kept = kept;
        project.capture_sessions = contents
            .sessions
            .iter()
            .flatten()
            .map(|entry| CaptureSession {
                id: entry.id.clone(),
                night: entry.night.clone(),
                name: entry.name.clone(),
                is_excluded: entry.excluded == Some(true),
                notes: entry.notes.clone().filter(|notes| !notes.is_empty()),
            })
            .collect();
        project.capture_scopes = scopes;
        project.flat_overrides = without_flat;
        project.stack_settings = contents
            .stack_settings
            .as_ref()
            .map(StackSettingsJson::settings)
            .unwrap_or_default();
        project.export_overlay = contents.export_overlay.clone().unwrap_or(Value::Null);
        project.variants = variants;
        project.tiles = tiles;
        project.tile_overrides = tile_overrides;
        project.time_zone = stored_zone.unwrap_or_else(|| time_zone.clone());
        project.migrate_session_assignments(legacy_flat_sources, zone_is_stored);
        Ok(project)
    }

    /// Creates a project in the folder: the manifest and the subfolders. Refuses a folder that already is a project.
    pub fn create(
        folder: &ProjectFolder,
        name: &str,
        bookmarks: &dyn FileBookmarking,
    ) -> Result<FrameProject, FrameProjectFileError> {
        if folder.has_manifest() {
            return Err(FrameProjectFileError::FolderAlreadyHoldsProject);
        }
        let project = FrameProject::new(name);
        project.write(folder, bookmarks)?;
        Ok(project)
    }

    /// Writes the manifest into the folder, creating the folder and any missing subfolder first. The file is replaced atomically.
    pub fn write(
        &self,
        folder: &ProjectFolder,
        bookmarks: &dyn FileBookmarking,
    ) -> Result<(), FrameProjectFileError> {
        folder.ensure_subfolders()?;
        let data = self.encoded(bookmarks)?;
        let manifest = folder.manifest_url();
        let temporary = folder
            .url
            .join(format!("{}.tmp", ProjectFolder::MANIFEST_NAME));
        fs::write(&temporary, data)?;
        fs::rename(&temporary, &manifest).inspect_err(|_| {
            let _ = fs::remove_file(&temporary);
        })?;
        Ok(())
    }

    /// Opens the project folder: checks the manifest, reads it like `decode` and creates any subfolder that is missing (Swift:
    /// `init(opening:bookmarks:timeZone:)`).
    pub fn open(
        folder: &ProjectFolder,
        bookmarks: &dyn FileBookmarking,
        time_zone: &Zone,
    ) -> Result<FrameProject, FrameProjectFileError> {
        if !folder.has_manifest() {
            return Err(FrameProjectFileError::NotAProjectFolder);
        }
        let data =
            fs::read(folder.manifest_url()).map_err(|_| FrameProjectFileError::Unreadable)?;
        let project = FrameProject::decode(&data, bookmarks, time_zone)?;
        folder.ensure_subfolders()?;
        Ok(project)
    }

    /// How many lights the manifest lists that a stack would use (not excluded), counted from the JSON alone: no frame is opened,
    /// so it is cheap enough for a queue entry, and a light whose file is gone still counts. `None` for data that is no manifest
    /// of this or an older version (Swift: `stackedLightCount(inManifest:)`).
    pub fn stacked_light_count_in_manifest(data: &[u8]) -> Option<usize> {
        let version = serde_json::from_slice::<ProjectFileVersion>(data)
            .ok()?
            .version;
        if version > CURRENT_FILE_VERSION {
            return None;
        }
        let contents: ProjectFileContents = serde_json::from_slice(data).ok()?;
        Some(
            contents
                .frames
                .iter()
                .filter(|frame| frame.group == FrameGroup::Lights && frame.excluded != Some(true))
                .count(),
        )
    }
}
