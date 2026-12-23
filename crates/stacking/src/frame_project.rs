//! A named collection of frames in the `FrameGroup`s plus everything the user decided about them (Swift: `FrameProject.swift`).
//! The sorting, moving and removing is `StackingSession`'s; the project adds the name and the flat `FrameEntry` view of the frames.
//!
//! Left to other tickets, not ported here: `assessments(metrics:)` and `is_analyzed(outcomes:)` need the analysis types
//! (SIDEREA-254); `warnings(bayer_override:keeps_built_masters:)` is written by the checks agent as `impl FrameProject`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::Value;
use stack_core::{BayerPattern, SkyCoordinate};

use crate::calibration_sets::MasterSlot;
use crate::folder_size::FileSize;
use crate::master_matching::MasterChoice;
use crate::mosaic_tile::MosaicTile;
use crate::project_stack_settings::ProjectStackSettings;
use crate::session_editing::FlatOverrideKey;
use crate::sessions::{CaptureScope, CaptureSession};
use crate::stack_variant::StackVariant;
use crate::stacking_session::{FrameGroup, SessionFrame, StackingSession};
use crate::time::{CaptureTime, Moment, Zone};

/// One frame of a project as a flat row: where the file is, which group it sits in and what its header said. Built from header
/// data only (`SessionFrame::info`), so it is cheap to create for every frame on every change.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameEntry {
    pub url: PathBuf,
    pub group: FrameGroup,
    pub exposure_time: Option<f64>,
    pub gain: Option<f64>,
    pub sensor_temperature: Option<f64>,
    pub width: usize,
    pub height: usize,
    pub channel_count: usize,
    pub bayer_pattern: Option<BayerPattern>,
    pub filter: Option<String>,
    /// DATE-OBS as written by the capture program (ISO 8601 text, not parsed).
    pub date_obs: Option<String>,
    /// DATE-OBS as a point in time (`CaptureTime::parse`); `None` when it is missing or unreadable.
    pub captured_at: Option<Moment>,
    /// Camera RAW files carry the camera's wall-clock reading in DATE-OBS, not UTC (`StackingSession::uses_camera_clock`).
    pub uses_camera_clock: bool,
    /// Where the telescope pointed, from the header (`ImageMetadata::pointing`); `None` without one.
    pub pointing: Option<SkyCoordinate>,
}

impl FrameEntry {
    /// Swift: `init(frame:group:)`.
    pub fn new(frame: &SessionFrame, group: FrameGroup) -> FrameEntry {
        let info = &frame.info;
        FrameEntry {
            url: frame.url.clone(),
            group,
            exposure_time: info.metadata.exposure_time,
            gain: info.metadata.gain,
            sensor_temperature: info.metadata.sensor_temperature,
            width: info.width,
            height: info.height,
            channel_count: info.channel_count,
            bayer_pattern: info.metadata.bayer_pattern,
            filter: info.metadata.filter.clone(),
            date_obs: info.metadata.date_obs.clone(),
            captured_at: info
                .metadata
                .date_obs
                .as_deref()
                .and_then(CaptureTime::parse),
            uses_camera_clock: StackingSession::uses_camera_clock(&frame.url),
            pointing: info.metadata.pointing,
        }
    }
}

/// A frame of a saved project that could not be loaded: the file is gone, moved without a usable bookmark, or no longer
/// readable. The project keeps it, so saving again does not forget it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingFrame {
    pub url: PathBuf,
    pub group: FrameGroup,
    pub bookmark: Option<Vec<u8>>,
    /// How many loaded frames of the group stood before this one in the manifest, so saving writes it back to its place. `None`
    /// (a frame moved here, or added by hand) puts it at the end of the group.
    pub loaded_before: Option<usize>,
}

impl MissingFrame {
    pub fn new(url: impl Into<PathBuf>, group: FrameGroup) -> MissingFrame {
        MissingFrame {
            url: url.into(),
            group,
            bookmark: None,
            loaded_before: None,
        }
    }
}

/// A named collection of frames in the four `FrameGroup`s (Swift: `FrameProject`). All fields are public, as in Swift where the
/// struct is a bag of values; `Swift: init(name:session:...)` is `FrameProject::new(name)` followed by field assignments.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameProject {
    pub name: String,
    pub session: StackingSession,
    /// Frames of a loaded project whose files could not be found; they are written again when the project is saved.
    pub missing: Vec<MissingFrame>,
    /// What the project decided about masters from the project's masters folder or the library, per slot. A slot without an entry
    /// is undecided.
    pub master_choices: BTreeMap<MasterSlot, MasterChoice>,
    /// The stack variants (SIDEREA-159): other calibration of the same lights that a run stacks along with the project's own
    /// assignment. Saved in the manifest as the optional `variants` block (`stack_variant.rs`).
    pub variants: Vec<StackVariant>,
    /// Sessions the project stores itself: those the user created, and renamed or excluded nights.
    pub capture_sessions: Vec<CaptureSession>,
    /// The frames the user assigned to a session (a light) or to a set of sessions (flats, darks and bias); every other frame
    /// follows the default rule.
    pub capture_scopes: BTreeMap<PathBuf, CaptureScope>,
    /// The lights of a session and filter that run without a flat although flats of that filter exist (SIDEREA-98).
    pub flat_overrides: BTreeSet<FlatOverrideKey>,
    /// What the user chose in the Stack step's settings column (SIDEREA-131); saved with the project.
    pub stack_settings: ProjectStackSettings,
    /// The Export step's overlay (SIDEREA-175) as the manifest's `exportOverlay` JSON value; `Null` is the default overlay (SIDEREA-254).
    pub export_overlay: Value,
    /// The tiles of the mosaic (SIDEREA-156), by number.
    pub tiles: Vec<MosaicTile>,
    /// The lights the user put into a tile by hand (tile id); every other light follows its position.
    pub tile_overrides: BTreeMap<PathBuf, String>,
    /// The zone that decides where a night ends. Stored in the manifest (SIDEREA-116). Swift defaults to the Mac's zone; the Rust
    /// core never reads the system zone, so a new project starts in UTC and the app passes its own.
    pub time_zone: Zone,
    /// The frames to leave out of the stack; they stay in their group and in the lists.
    pub excluded: BTreeSet<PathBuf>,
    /// The frames the user keeps although the analysis marks them.
    pub kept: BTreeSet<PathBuf>,
}

impl FrameProject {
    /// An empty project in UTC.
    pub fn new(name: impl Into<String>) -> FrameProject {
        FrameProject {
            name: name.into(),
            session: StackingSession::new(),
            missing: Vec::new(),
            master_choices: BTreeMap::new(),
            variants: Vec::new(),
            capture_sessions: Vec::new(),
            capture_scopes: BTreeMap::new(),
            flat_overrides: BTreeSet::new(),
            stack_settings: ProjectStackSettings::default(),
            export_overlay: Value::Null,
            tiles: Vec::new(),
            tile_overrides: BTreeMap::new(),
            time_zone: Zone::utc(),
            excluded: BTreeSet::new(),
            kept: BTreeSet::new(),
        }
    }

    /// The frames a stack is built from: `session` without the excluded frames and the frames of excluded sessions, and with the
    /// sessions the frames belong to when there is more than one. Stacking and the fit checks read this.
    pub fn stacked_session(&self) -> StackingSession {
        self.stacked_session_leaving(&self.frames_of_excluded_sessions(), false)
    }

    /// The frames a stack variant builds its stack from when it chooses its sessions (SIDEREA-225): the project's frames with
    /// exactly the sessions in `light_sessions` stacked, whether or not the project leaves them out. The frames the project
    /// excluded one by one stay out.
    pub fn stacked_session_with_light_sessions(
        &self,
        light_sessions: &BTreeSet<String>,
    ) -> StackingSession {
        let out: BTreeSet<String> = self
            .session_list()
            .into_iter()
            .map(|session| session.id)
            .filter(|id| !light_sessions.contains(id))
            .collect();
        let always_told = !self.stacked_session().session_map.is_empty();
        self.stacked_session_leaving(&self.frames_of_sessions_left_out(&out), always_told)
    }

    fn stacked_session_leaving(
        &self,
        session_frames: &BTreeSet<PathBuf>,
        always_told: bool,
    ) -> StackingSession {
        let mut session = self.session.clone();
        let leave_out: BTreeSet<PathBuf> = self.excluded.union(session_frames).cloned().collect();
        session.remove(&leave_out);
        session.session_map = self.session_map_for(&session, always_told);
        session.capture_nights = self.capture_nights_of(&session[FrameGroup::Flats]);
        session.time_zone = self.time_zone.clone();
        session
    }

    /// The night each frame was captured in; a frame without a readable DATE-OBS has none. FITS frames are read in the project's
    /// zone, camera RAW in UTC.
    pub fn capture_nights_of(&self, frames: &[SessionFrame]) -> BTreeMap<PathBuf, String> {
        let utc = Zone::utc();
        let mut nights = BTreeMap::new();
        for frame in frames {
            let Some(moment) = frame
                .info
                .metadata
                .date_obs
                .as_deref()
                .and_then(CaptureTime::parse)
            else {
                continue;
            };
            let zone = if StackingSession::uses_camera_clock(&frame.url) {
                &utc
            } else {
                &self.time_zone
            };
            nights.insert(frame.url.clone(), CaptureTime::night_of(moment, zone));
        }
        nights
    }

    pub fn is_excluded(&self, url: &Path) -> bool {
        self.excluded.contains(url)
    }

    /// Takes frames out of the stack or puts them back. Files and groups stay as they are.
    pub fn set_excluded(&mut self, urls: &BTreeSet<PathBuf>, is_excluded: bool) {
        if is_excluded {
            self.excluded.extend(urls.iter().cloned());
        } else {
            self.excluded.retain(|url| !urls.contains(url));
        }
    }

    pub fn is_kept(&self, url: &Path) -> bool {
        self.kept.contains(url)
    }

    /// Marks frames as kept anyway or takes the keep back. Files and groups stay as they are.
    pub fn set_kept(&mut self, urls: &BTreeSet<PathBuf>, is_kept: bool) {
        if is_kept {
            self.kept.extend(urls.iter().cloned());
        } else {
            self.kept.retain(|url| !urls.contains(url));
        }
    }

    /// The files of the frames that were found when the project was opened; missing frames are not in it.
    pub fn frame_urls(&self) -> BTreeSet<PathBuf> {
        self.session
            .all_frames()
            .map(|frame| frame.url.clone())
            .collect()
    }

    /// Disk space the linked frames take, counted from the files themselves (the project folder holds no copies). Missing frames
    /// count as nothing, a frame in two groups once.
    pub fn linked_frames_bytes(&self) -> i64 {
        self.linked_frames_bytes_cancellable(&|| false)
    }

    /// `linked_frames_bytes`, stopping with what was counted as soon as `is_cancelled` returns true (Swift: `Task.isCancelled`).
    pub fn linked_frames_bytes_cancellable(&self, is_cancelled: &dyn Fn() -> bool) -> i64 {
        let mut total = 0;
        for url in self.frame_urls() {
            if is_cancelled() {
                break;
            }
            total += FileSize::bytes(&url);
        }
        total
    }

    /// Every frame, group by group in `FrameGroup::ALL` order, each group in the order it was added.
    pub fn entries(&self) -> Vec<FrameEntry> {
        FrameGroup::ALL
            .into_iter()
            .flat_map(|group| self.entries_in(group))
            .collect()
    }

    pub fn entries_in(&self, group: FrameGroup) -> Vec<FrameEntry> {
        self.session[group]
            .iter()
            .map(|frame| FrameEntry::new(frame, group))
            .collect()
    }

    /// Moves loaded and missing frames with these URLs into `group`. Files on disk are not touched. A frame keeps its session
    /// assignment, except that a light takes only one session: moving frames with several into the lights drops it.
    pub fn move_frames(&mut self, urls: &BTreeSet<PathBuf>, group: FrameGroup) {
        self.session.move_frames(urls, group);
        if group == FrameGroup::Lights || group == FrameGroup::Unsorted {
            for url in urls {
                if self
                    .capture_scopes
                    .get(url)
                    .is_some_and(|scope| scope.single_session().is_none())
                {
                    self.capture_scopes.remove(url);
                }
            }
        }
        // A tile is a light's; a frame that leaves the lights takes nothing of it along.
        if group != FrameGroup::Lights {
            for url in urls {
                self.tile_overrides.remove(url);
            }
        }
        // A missing frame already in `group` keeps its place; one moved here goes to the end of the group.
        for frame in &mut self.missing {
            if urls.contains(&frame.url) && frame.group != group {
                *frame = MissingFrame {
                    url: frame.url.clone(),
                    group,
                    bookmark: frame.bookmark.take(),
                    loaded_before: None,
                };
            }
        }
    }

    /// Takes loaded and missing frames with these URLs out of the project. Files on disk are not touched.
    pub fn remove(&mut self, urls: &BTreeSet<PathBuf>) {
        self.session.remove(urls);
        self.missing.retain(|frame| !urls.contains(&frame.url));
        self.excluded.retain(|url| !urls.contains(url));
        self.kept.retain(|url| !urls.contains(url));
        for url in urls {
            self.capture_scopes.remove(url);
            self.tile_overrides.remove(url);
        }
        for tile in &mut self.tiles {
            if tile
                .last_reference
                .as_ref()
                .is_some_and(|reference| urls.contains(reference))
            {
                tile.last_reference = None;
            }
        }
    }

    /// Empties the project for a fresh start: every frame, loaded or missing, and what was decided about them (exclusions,
    /// sessions, the flats that run without, the chosen masters, the reference frame). Name, time zone and the other stack
    /// settings stay. Files on disk are not touched.
    pub fn remove_all_frames(&mut self) {
        let mut all = self.frame_urls();
        all.extend(self.missing.iter().map(|frame| frame.url.clone()));
        self.remove(&all);
        self.master_choices.clear();
        self.variants.clear();
        self.capture_sessions.clear();
        self.flat_overrides.clear();
        self.stack_settings.reference = None;
        // The tiles were cut from the sky positions of these frames; a fresh start has none (the mosaic switch stays).
        self.tiles.clear();
        self.tile_overrides.clear();
    }

    /// The frames of this group whose files were not found when the project was opened.
    pub fn missing_in(&self, group: FrameGroup) -> Vec<&MissingFrame> {
        self.missing
            .iter()
            .filter(|frame| frame.group == group)
            .collect()
    }
}
