//! The frames the user collected for one stack (Swift: `StackingSession.swift`): files sorted into groups by their headers.
//! Pure data and header reads; nothing here touches pixels. The import of files and folders (`add`, `scan`, `FrameImport.swift`),
//! the fit checks (`StackingChecks.swift`) and the calibration sets (`CalibrationSets.swift`) are `impl StackingSession` blocks
//! of the modules that own them.

use crate::l10n::tr;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::ops::Index;
use std::path::{Path, PathBuf};

use stack_core::{FrameType, ImageMetadata};
use stack_io::{
    FitsImageInfo, FitsReader, ImageFileError, ImageFormatRegistry, ImageReader, XisfReader,
};

use crate::master_library::MasterKind;
use crate::session_calibration::SessionMap;
use crate::text_order::localized_standard_compare;
use crate::time::Zone;

/// The kinds of frames a session sorts its files into: the four a stack uses, and the frames of a project that nothing could
/// classify. The stacking pipeline never reads `Unsorted`. Declared in `FrameGroup.allCases` order, which `Ord` follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum FrameGroup {
    Lights,
    Darks,
    Flats,
    Bias,
    /// Frames without `IMAGETYP` in a folder that names no type; the user sorts them by hand.
    Unsorted,
}

impl FrameGroup {
    /// Swift: `allCases`.
    pub const ALL: [FrameGroup; 5] = [
        FrameGroup::Lights,
        FrameGroup::Darks,
        FrameGroup::Flats,
        FrameGroup::Bias,
        FrameGroup::Unsorted,
    ];

    /// The groups a stack is built from, in display order.
    pub const STACKABLE: [FrameGroup; 4] = [
        FrameGroup::Lights,
        FrameGroup::Darks,
        FrameGroup::Flats,
        FrameGroup::Bias,
    ];

    /// Swift: `rawValue`, the name the manifest stores.
    pub fn raw_value(self) -> &'static str {
        match self {
            FrameGroup::Lights => "lights",
            FrameGroup::Darks => "darks",
            FrameGroup::Flats => "flats",
            FrameGroup::Bias => "bias",
            FrameGroup::Unsorted => "unsorted",
        }
    }

    /// Swift: `init(rawValue:)`.
    pub fn from_raw_value(raw: &str) -> Option<FrameGroup> {
        FrameGroup::ALL
            .into_iter()
            .find(|group| group.raw_value() == raw)
    }

    /// The kind of master this group's frames are made into; `None` for lights and unsorted frames (Swift: `calibrationKind`).
    pub fn calibration_kind(self) -> Option<MasterKind> {
        match self {
            FrameGroup::Darks => Some(MasterKind::Dark),
            FrameGroup::Flats => Some(MasterKind::Flat),
            FrameGroup::Bias => Some(MasterKind::Bias),
            FrameGroup::Lights | FrameGroup::Unsorted => None,
        }
    }

    /// The name in the language of the interface (Swift: `name`); the log, the CSV and file names keep [`name`](Self::name).
    pub fn title(self) -> String {
        match self {
            FrameGroup::Lights => tr("Lights"),
            FrameGroup::Darks => tr("Darks"),
            FrameGroup::Flats => tr("Flats"),
            FrameGroup::Bias => tr("Bias"),
            FrameGroup::Unsorted => tr("Unsorted"),
        }
    }

    /// The English name, which never depends on the language.
    pub fn name(self) -> &'static str {
        match self {
            FrameGroup::Lights => "Lights",
            FrameGroup::Darks => "Darks",
            FrameGroup::Flats => "Flats",
            FrameGroup::Bias => "Bias",
            FrameGroup::Unsorted => "Unsorted",
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// Size and capture information of a frame's header (Swift: `FITSImageInfo`; also the result of reading any other format).
#[derive(Debug, Clone, PartialEq)]
pub struct FrameInfo {
    pub width: usize,
    pub height: usize,
    pub channel_count: usize,
    pub metadata: ImageMetadata,
}

impl From<FitsImageInfo> for FrameInfo {
    fn from(info: FitsImageInfo) -> FrameInfo {
        FrameInfo {
            width: info.width,
            height: info.height,
            channel_count: info.channel_count,
            metadata: info.metadata,
        }
    }
}

/// A file of a session with the size and capture information of its header (the pixels are not read).
#[derive(Debug, Clone, PartialEq)]
pub struct SessionFrame {
    pub url: PathBuf,
    pub info: FrameInfo,
}

impl SessionFrame {
    pub fn new(url: impl Into<PathBuf>, info: FrameInfo) -> SessionFrame {
        SessionFrame {
            url: url.into(),
            info,
        }
    }
}

/// The frames the user collected for one stack, sorted into `FrameGroup`s by the file headers.
#[derive(Debug, Clone)]
pub struct StackingSession {
    frames: [Vec<SessionFrame>; 5],
    /// Which capture session each frame belongs to. Empty while the frames count as one session (a session built by hand, and
    /// every project whose lights are from one night).
    pub session_map: SessionMap,
    /// The night ("yyyy-MM-dd" of the evening) each flat was taken in, for the check that tells flats of several nights are
    /// merged into one master. Empty for a session built by hand; `FrameProject::stacked_session` fills it.
    pub capture_nights: BTreeMap<PathBuf, String>,
    /// The zone the nights of FITS frames are read in (camera RAW is always read in UTC). A session built by hand reads in UTC;
    /// `FrameProject::stacked_session` sets the project's zone. (Swift also keeps a `locale` here; the Rust core is English only.)
    pub time_zone: Zone,
}

impl Default for StackingSession {
    fn default() -> StackingSession {
        StackingSession::new()
    }
}

/// Like Swift's `==`: the frames of every group and the session map; the nights and the zone are derived data.
impl PartialEq for StackingSession {
    fn eq(&self, other: &Self) -> bool {
        self.frames == other.frames && self.session_map == other.session_map
    }
}

impl Index<FrameGroup> for StackingSession {
    type Output = [SessionFrame];

    fn index(&self, group: FrameGroup) -> &[SessionFrame] {
        &self.frames[group.index()]
    }
}

impl StackingSession {
    pub fn new() -> StackingSession {
        StackingSession {
            frames: Default::default(),
            session_map: SessionMap::default(),
            capture_nights: BTreeMap::new(),
            time_zone: Zone::utc(),
        }
    }

    /// The frames of a group (Swift: `session[group]`).
    pub fn frames_of(&self, group: FrameGroup) -> &[SessionFrame] {
        &self[group]
    }

    /// Every frame, group by group in `FrameGroup::ALL` order, each group in the order it was added (Swift: `frames.values.joined()`
    /// with a defined order).
    pub fn all_frames(&self) -> impl Iterator<Item = &SessionFrame> {
        self.frames.iter().flatten()
    }

    pub fn total_count(&self) -> usize {
        self.frames.iter().map(Vec::len).sum()
    }

    /// Moves the frames with these URLs into `group`, e.g. when IMAGETYP was wrong or missing. Moved frames follow the ones
    /// already in `group`, in the order of their former groups.
    pub fn move_frames(&mut self, urls: &BTreeSet<PathBuf>, group: FrameGroup) {
        let mut moved = Vec::new();
        for key in FrameGroup::ALL {
            if key == group {
                continue;
            }
            let list = std::mem::take(&mut self.frames[key.index()]);
            let (taken, kept): (Vec<_>, Vec<_>) = list
                .into_iter()
                .partition(|frame| urls.contains(&frame.url));
            moved.extend(taken);
            self.frames[key.index()] = kept;
        }
        self.frames[group.index()].extend(moved);
    }

    /// Puts a frame into `group` as it is, without looking at its `IMAGETYP`: a saved project keeps the group the user chose. The
    /// caller makes sure the file is not in the session yet.
    pub fn restore(&mut self, frame: SessionFrame, group: FrameGroup) {
        self.frames[group.index()].push(frame);
    }

    pub fn remove(&mut self, urls: &BTreeSet<PathBuf>) {
        for list in &mut self.frames {
            list.retain(|frame| !urls.contains(&frame.url));
        }
    }

    // MARK: Headers

    /// Extensions a session accepts: everything the registry reads (FITS and XISF with `ImageFormatRegistry::portable()`; camera
    /// RAW joins when it has a reader). Swift: `stackableExtensions` (FITS and LibRaw).
    pub fn stackable_extensions(formats: &ImageFormatRegistry) -> BTreeSet<String> {
        formats
            .readable_extensions()
            .into_iter()
            .map(str::to_string)
            .collect()
    }

    /// Whether a frame is FITS (Swift: `isFITS`).
    pub fn is_fits(file: &Path) -> bool {
        has_extension(file, FitsReader.file_extensions())
    }

    /// Whether a frame carries the camera's wall-clock reading in DATE-OBS, not UTC: every format that is neither FITS nor XISF,
    /// that is camera RAW. Where Swift asks `!isFITS` for this, the Rust code asks this (XISF has no Swift counterpart: its
    /// DATE-OBS is UTC like FITS).
    pub fn uses_camera_clock(file: &Path) -> bool {
        !Self::is_fits(file) && !has_extension(file, XisfReader.file_extensions())
    }

    /// The size and capture information of a frame. A FITS file is read from its header alone (no pixel is touched); another
    /// format is read through `formats` as a whole, because `ImageReader` has no header-only read yet (Swift: `readInfo(of:)`).
    pub fn read_info(
        file: &Path,
        formats: &ImageFormatRegistry,
    ) -> Result<FrameInfo, ImageFileError> {
        if Self::is_fits(file) {
            return FitsReader.read_info(file).map(FrameInfo::from);
        }
        let reader = formats.reader_for(file).ok_or_else(|| {
            ImageFileError::unsupported(format!(
                "{} is not a file format Siderea Stack reads",
                file.file_name()
                    .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
            ))
        })?;
        let image = reader.read(file)?;
        Ok(FrameInfo {
            width: image.width(),
            height: image.height(),
            channel_count: image.channel_count(),
            metadata: image.metadata,
        })
    }

    /// What the folders around a file say about it, for frames that carry no frame type themselves. The parent folder is asked
    /// first, then its parent, so both `.../Darks/IMG_0001.CR2` and `.../Darks/2026-10-24/IMG_0001.CR2` work. Names are matched
    /// case-insensitively: "dark" (or German "Dunkel") darks, "flat" flats, "bias" or "offset" bias frames, "light" lights; both
    /// "dark" and "flat" in one name make dark flats.
    pub fn frame_type_by_folder_of(file: &Path) -> Option<FrameType> {
        let parent = file.parent()?;
        for folder in [Some(parent), parent.parent()] {
            let Some(name) = folder
                .and_then(Path::file_name)
                .map(|name| name.to_string_lossy().to_lowercase())
            else {
                continue;
            };
            let is_dark = name.contains("dark") || name.contains("dunkel");
            if is_dark && name.contains("flat") {
                return Some(FrameType::DarkFlat);
            }
            if is_dark {
                return Some(FrameType::Dark);
            }
            if name.contains("flat") {
                return Some(FrameType::Flat);
            }
            if name.contains("bias") || name.contains("offset") {
                return Some(FrameType::Bias);
            }
            if name.contains("light") {
                return Some(FrameType::Light);
            }
        }
        None
    }

    /// What two paths must share to count as the same file: the path with `.` and `..` and symbolic links resolved, so a frame
    /// reached through a linked file or folder is recognised. The frame itself keeps the path it was found under. A part that
    /// does not exist is kept as it is (Swift: `duplicateKey`).
    pub fn duplicate_key(file: &Path) -> PathBuf {
        resolve_symlinks(file)
    }

    // MARK: Folder expansion

    /// Whether `path` is a folder, or a symbolic link to one.
    pub fn is_directory(path: &Path) -> bool {
        fs::metadata(path).is_ok_and(|metadata| metadata.is_dir())
    }

    /// All files with a stackable extension below `directory`, in natural name order (frame2 before frame10). Symbolic links are
    /// followed: a link to a file counts as that file, a link to a folder is searched like a folder, each folder at most once (a
    /// link back up would loop). Files keep the path they were found under. Hidden entries (a leading dot) are skipped.
    pub fn stackable_files(directory: &Path, extensions: &BTreeSet<String>) -> Vec<PathBuf> {
        let mut files = Vec::new();
        let mut searched = BTreeSet::new();
        collect_stackable_files(directory, extensions, &mut searched, &mut files);
        files.sort_by(|left, right| {
            localized_standard_compare(&left.to_string_lossy(), &right.to_string_lossy())
        });
        files
    }
}

fn has_extension(file: &Path, extensions: &[&str]) -> bool {
    file.extension().is_some_and(|extension| {
        let extension = extension.to_string_lossy().to_lowercase();
        extensions.contains(&extension.as_str())
    })
}

fn collect_stackable_files(
    directory: &Path,
    extensions: &BTreeSet<String>,
    searched: &mut BTreeSet<PathBuf>,
    files: &mut Vec<PathBuf>,
) {
    let target = resolve_symlinks(directory);
    let Ok(names) = fs::read_dir(&target) else {
        return;
    };
    if !searched.insert(target.clone()) {
        return;
    }
    let mut names: Vec<String> = names
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    for name in names.into_iter().filter(|name| !name.starts_with('.')) {
        let entry = target.join(&name);
        // `metadata` follows links; a dangling link has none.
        let Ok(metadata) = fs::metadata(&entry) else {
            continue;
        };
        if metadata.is_dir() {
            collect_stackable_files(&directory.join(&name), extensions, searched, files);
        } else if metadata.is_file() && has_extension_in(&entry, extensions) {
            files.push(directory.join(&name));
        }
    }
}

fn has_extension_in(file: &Path, extensions: &BTreeSet<String>) -> bool {
    file.extension()
        .is_some_and(|extension| extensions.contains(&extension.to_string_lossy().to_lowercase()))
}

/// The path made absolute, `.` and `..` removed and every symbolic link of the part that exists resolved.
fn resolve_symlinks(path: &Path) -> PathBuf {
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    if let Ok(real) = fs::canonicalize(&absolute) {
        return real;
    }
    // Resolve the longest existing prefix, keep the rest as it is.
    let mut rest: Vec<std::ffi::OsString> = Vec::new();
    let mut current = absolute.as_path();
    loop {
        if let Ok(real) = fs::canonicalize(current) {
            let mut result = real;
            for part in rest.iter().rev() {
                result.push(part);
            }
            return normalize(&result);
        }
        match (current.file_name(), current.parent()) {
            (Some(name), Some(parent)) => {
                rest.push(name.to_os_string());
                current = parent;
            }
            _ => return normalize(&absolute),
        }
    }
}

/// Removes `.` and resolves `..` lexically (Swift: `standardizedFileURL`).
pub(crate) fn normalize(path: &Path) -> PathBuf {
    use std::path::Component;
    let mut result = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !result.pop() {
                    result.push("..");
                }
            }
            other => result.push(other.as_os_str()),
        }
    }
    result
}

// MARK: - Summary

/// What the header line of a group needs: how many frames, which exposure times, how long in total.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameGroupSummary {
    pub count: usize,
    /// The distinct exposure times in seconds, ascending; frames without one are not listed.
    pub exposure_times: Vec<f64>,
    /// Seconds, summed over the frames that name an exposure time.
    pub total_exposure: f64,
}

impl StackingSession {
    pub fn summary(&self, group: FrameGroup) -> FrameGroupSummary {
        let frames = &self[group];
        let exposures: Vec<f64> = frames
            .iter()
            .filter_map(|frame| frame.info.metadata.exposure_time)
            .collect();
        let mut distinct = exposures.clone();
        distinct.sort_by(f64::total_cmp);
        distinct.dedup();
        FrameGroupSummary {
            count: frames.len(),
            exposure_times: distinct,
            total_exposure: exposures.iter().sum(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(name: &str, exposure: Option<f64>) -> SessionFrame {
        SessionFrame::new(
            name,
            FrameInfo {
                width: 4,
                height: 3,
                channel_count: 1,
                metadata: ImageMetadata {
                    exposure_time: exposure,
                    ..ImageMetadata::default()
                },
            },
        )
    }

    fn urls(names: &[&str]) -> BTreeSet<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn group_raw_values_round_trip_and_stackable_leaves_out_unsorted() {
        for group in FrameGroup::ALL {
            assert_eq!(FrameGroup::from_raw_value(group.raw_value()), Some(group));
        }
        assert_eq!(FrameGroup::from_raw_value("nonsense"), None);
        assert!(!FrameGroup::STACKABLE.contains(&FrameGroup::Unsorted));
        assert_eq!(FrameGroup::Darks.calibration_kind(), Some(MasterKind::Dark));
        assert_eq!(FrameGroup::Lights.calibration_kind(), None);
        assert_eq!(FrameGroup::Bias.name(), "Bias");
    }

    #[test]
    fn move_puts_frames_behind_the_ones_of_the_new_group() {
        let mut session = StackingSession::new();
        session.restore(frame("l1", None), FrameGroup::Lights);
        session.restore(frame("d1", None), FrameGroup::Darks);
        session.restore(frame("f1", None), FrameGroup::Flats);
        session.move_frames(&urls(&["f1", "l1"]), FrameGroup::Darks);
        let names = |group| {
            session[group]
                .iter()
                .map(|f| f.url.to_string_lossy().into_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(names(FrameGroup::Darks), vec!["d1", "l1", "f1"]);
        assert!(session[FrameGroup::Lights].is_empty() && session[FrameGroup::Flats].is_empty());
        assert_eq!(session.total_count(), 3);
    }

    #[test]
    fn remove_takes_frames_out_of_every_group() {
        let mut session = StackingSession::new();
        session.restore(frame("a", None), FrameGroup::Lights);
        session.restore(frame("b", None), FrameGroup::Bias);
        session.remove(&urls(&["b", "unknown"]));
        assert_eq!(session.total_count(), 1);
        assert_eq!(
            session
                .all_frames()
                .map(|f| f.url.clone())
                .collect::<Vec<_>>(),
            vec![PathBuf::from("a")]
        );
    }

    #[test]
    fn equality_looks_at_frames_and_session_map_only() {
        let mut left = StackingSession::new();
        let mut right = StackingSession::new();
        left.restore(frame("a", None), FrameGroup::Lights);
        right.restore(frame("a", None), FrameGroup::Lights);
        right.capture_nights.insert("a".into(), "2026-04-20".into());
        assert_eq!(left, right);
        right.restore(frame("b", None), FrameGroup::Darks);
        assert_ne!(left, right);
    }

    #[test]
    fn a_summary_lists_distinct_times_ascending_and_the_total() {
        let mut session = StackingSession::new();
        for (name, exposure) in [
            ("a", Some(180.0)),
            ("b", Some(60.0)),
            ("c", Some(180.0)),
            ("d", None),
        ] {
            session.restore(frame(name, exposure), FrameGroup::Lights);
        }
        let summary = session.summary(FrameGroup::Lights);
        assert_eq!(summary.count, 4);
        assert_eq!(summary.exposure_times, vec![60.0, 180.0]);
        assert_eq!(summary.total_exposure, 420.0);
        assert_eq!(
            session.summary(FrameGroup::Darks),
            FrameGroupSummary {
                count: 0,
                exposure_times: vec![],
                total_exposure: 0.0
            }
        );
    }

    #[test]
    fn the_folder_names_decide_for_frames_without_a_type() {
        // Swift: looksAtParentAndGrandparentFolderOnly
        let by_folder = |path: &str| StackingSession::frame_type_by_folder_of(Path::new(path));
        assert_eq!(by_folder("/data/darks/night 1/session/IMG_0001.CR2"), None);
        assert_eq!(
            by_folder("/data/Flat_Frames/IMG_0001.CR2"),
            Some(FrameType::Flat)
        );
        assert_eq!(
            by_folder("/data/FlatDark/IMG_0001.CR2"),
            Some(FrameType::DarkFlat)
        );
        assert_eq!(
            by_folder("/data/Dunkel/IMG_0001.CR2"),
            Some(FrameType::Dark)
        );
        assert_eq!(
            by_folder("/data/Offset/IMG_0001.CR2"),
            Some(FrameType::Bias)
        );
        assert_eq!(
            by_folder("/data/darks/2026-10-24/IMG_0001.CR2"),
            Some(FrameType::Dark)
        );
        assert_eq!(
            by_folder("/data/M31/Lights/IMG_0001.CR2"),
            Some(FrameType::Light)
        );
        assert_eq!(by_folder("IMG_0001.CR2"), None);
    }

    #[test]
    fn extensions_decide_fits_and_the_camera_clock() {
        assert!(StackingSession::is_fits(Path::new("/a/light.FITS")));
        assert!(StackingSession::is_fits(Path::new("/a/light.fit")));
        assert!(!StackingSession::is_fits(Path::new("/a/light.cr2")));
        assert!(!StackingSession::uses_camera_clock(Path::new(
            "/a/light.fits"
        )));
        assert!(!StackingSession::uses_camera_clock(Path::new(
            "/a/light.xisf"
        )));
        assert!(StackingSession::uses_camera_clock(Path::new(
            "/a/IMG_1.CR2"
        )));
    }

    #[test]
    #[cfg(unix)]
    fn the_duplicate_key_resolves_dots_and_keeps_missing_parts() {
        let key = StackingSession::duplicate_key(Path::new("/nonexistent-siderea/a/./b/../c.fits"));
        assert_eq!(key, PathBuf::from("/nonexistent-siderea/a/c.fits"));
    }
}
