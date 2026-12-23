//! Reading a batch of files and folders into a session or project (Swift: `FrameImport.swift`): sorts frames by `IMAGETYP`, then
//! by the name of their folder, reports what was left out and merges the result without adding a file twice.

use crate::l10n::tr;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use stack_core::FrameType;
use stack_io::ImageFormatRegistry;

use crate::frame_project::FrameProject;
use crate::stacking_session::{FrameGroup, SessionFrame, StackingSession, normalize};

/// What `StackingSession::scan` does with a frame that has no `IMAGETYP` and sits in a folder that names no frame type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnrecognizedFrames {
    /// It is a light. What the stacking window does.
    AsLight,
    /// It goes to `FrameGroup::Unsorted`, where the user can see it. What a project does.
    Unsorted,
}

/// The outcome of reading a batch of files and folders: the frames to add with their group, and what was left out.
#[derive(Debug, Clone, Default)]
pub struct FrameImport {
    pub added: Vec<(SessionFrame, FrameGroup)>,
    /// Files that could not be added, with the reason.
    pub rejected: Vec<(PathBuf, String)>,
    /// Files that were already known, or named twice in the batch.
    pub duplicates: usize,
    /// The scan was cancelled; `added` holds what was read until then.
    pub was_cancelled: bool,
    /// `StackingSession::duplicate_key` of every added frame, worked out by the scan, so merging resolves links only for frames
    /// that came in after the scan started.
    keys: BTreeMap<PathBuf, PathBuf>,
    known_at_scan: BTreeSet<PathBuf>,
    known_keys: BTreeSet<PathBuf>,
}

impl FrameImport {
    pub fn new() -> FrameImport {
        FrameImport::default()
    }

    /// The key the scan worked out for an added frame; resolved now for a result put together by hand (Swift: `key(of:)`).
    fn key_of(&self, url: &Path) -> PathBuf {
        self.keys
            .get(url)
            .cloned()
            .unwrap_or_else(|| StackingSession::duplicate_key(url))
    }
}

impl StackingSession {
    /// `scan_with` for a caller that neither cancels nor follows the progress.
    pub fn scan(
        urls: &[PathBuf],
        known: &BTreeSet<PathBuf>,
        unrecognized: UnrecognizedFrames,
        formats: &ImageFormatRegistry,
    ) -> FrameImport {
        StackingSession::scan_with(
            urls,
            known,
            unrecognized,
            formats,
            &|| false,
            &mut |_, _| {},
        )
    }

    /// Reads the headers of files and, recursively, of the frame files inside folders, and decides each frame's group: `IMAGETYP`
    /// first, else the name of its folder (see `frame_type_by_folder_of`), else `unrecognized`. Pure: nothing is added anywhere, so
    /// it can run off the main thread on a copy of what is known and be merged afterwards. `known` are the files already
    /// collected; they and repeated files count as `duplicates`. `formats` decides which files count as frames (every extension it
    /// reads). `progress` is called with `(0, total)` once the files are listed and after each file, whether it could be read or
    /// not. `is_cancelled` is asked before every file (Swift: `Task.isCancelled`), so a cancelled scan keeps what was read.
    pub fn scan_with(
        urls: &[PathBuf],
        known: &BTreeSet<PathBuf>,
        unrecognized: UnrecognizedFrames,
        formats: &ImageFormatRegistry,
        is_cancelled: &dyn Fn() -> bool,
        progress: &mut dyn FnMut(usize, usize),
    ) -> FrameImport {
        let mut result = FrameImport::new();
        result.known_at_scan = known.clone();
        result.known_keys = known
            .iter()
            .map(|url| StackingSession::duplicate_key(url))
            .collect();
        let mut known = result.known_keys.clone();
        let stackable = StackingSession::stackable_extensions(formats);

        let mut candidates: Vec<PathBuf> = Vec::new();
        for url in urls {
            if StackingSession::is_directory(url) {
                candidates.extend(StackingSession::stackable_files(url, &stackable));
            } else if url.extension().is_some_and(|extension| {
                stackable.contains(&extension.to_string_lossy().to_lowercase())
            }) {
                candidates.push(url.clone());
            } else {
                // Swift also has "Only FITS and camera RAW files can be stacked" for a file the registry reads but a stack does not
                // take; here `formats` decides both, so every file that is not stackable is not readable either.
                let reason = tr("Not a FITS or camera RAW file");
                result.rejected.push((url.clone(), reason.to_string()));
            }
        }

        // Listing a large folder stops early when cancelled; say so even if no file was found before that.
        if is_cancelled() {
            result.was_cancelled = true;
        }
        let total = candidates.len();
        progress(0, total);
        for (index, file) in candidates.into_iter().enumerate() {
            if is_cancelled() {
                result.was_cancelled = true;
                break;
            }
            let key = StackingSession::duplicate_key(&file);
            if known.insert(key.clone()) {
                match StackingSession::read_info(&file, formats) {
                    Ok(info) => {
                        let frame_type = info
                            .metadata
                            .frame_type
                            .or_else(|| StackingSession::frame_type_by_folder_of(&file));
                        let group = match frame_type {
                            Some(FrameType::Light) => Some(FrameGroup::Lights),
                            Some(FrameType::Dark) => Some(FrameGroup::Darks),
                            Some(FrameType::Flat) => Some(FrameGroup::Flats),
                            Some(FrameType::Bias) => Some(FrameGroup::Bias),
                            None => Some(match unrecognized {
                                UnrecognizedFrames::AsLight => FrameGroup::Lights,
                                UnrecognizedFrames::Unsorted => FrameGroup::Unsorted,
                            }),
                            Some(FrameType::DarkFlat) => None,
                        };
                        match group {
                            Some(group) => {
                                result.keys.insert(file.clone(), key);
                                result.added.push((SessionFrame::new(file, info), group));
                            }
                            None => result
                                .rejected
                                .push((file, tr("Dark flats are not supported yet"))),
                        }
                    }
                    Err(error) => result.rejected.push((file, error.to_string())),
                }
            } else {
                result.duplicates += 1;
            }
            progress(index + 1, total);
        }
        result
    }

    /// Adds files and, recursively, the frame files inside folders. Each header is read once and decides the group: `IMAGETYP`
    /// light, dark, flat or bias goes to the lights, darks, flats or bias. A file without `IMAGETYP` is sorted by the name of its
    /// folder instead (see `frame_type_by_folder_of`); if that names nothing either, it is a light (a project uses `scan` and keeps
    /// such frames unsorted). Files already in the session are ignored. Returns every file that could not be added, with the
    /// reason (Swift: `add(_:formats:)`).
    pub fn add(
        &mut self,
        urls: &[PathBuf],
        formats: &ImageFormatRegistry,
    ) -> Vec<(PathBuf, String)> {
        let known: BTreeSet<PathBuf> = self.all_frames().map(|frame| frame.url.clone()).collect();
        let result = StackingSession::scan(urls, &known, UnrecognizedFrames::AsLight, formats);
        self.merge(&result);
        result.rejected
    }

    /// Puts the frames of a scan into their groups. Files already in the session are ignored. The keys come from the scan; only
    /// frames the scan did not know about yet have their links resolved here.
    pub fn merge(&mut self, result: &FrameImport) {
        let mut known = result.known_keys.clone();
        for frame in self.all_frames() {
            if !result.known_at_scan.contains(&normalize(&frame.url))
                && !result.known_at_scan.contains(&frame.url)
            {
                known.insert(StackingSession::duplicate_key(&frame.url));
            }
        }
        for (frame, group) in &result.added {
            if known.insert(result.key_of(&frame.url)) {
                self.restore(frame.clone(), *group);
            }
        }
    }
}

impl FrameProject {
    /// Every loaded file of the project, as standardized paths: what `StackingSession::scan` skips as known. Missing files are left
    /// out on purpose, so a file that is back can be added again.
    pub fn known_urls(&self) -> BTreeSet<PathBuf> {
        self.session
            .all_frames()
            .map(|frame| normalize(&frame.url))
            .collect()
    }

    /// Adds a scan to the project. A missing frame whose file was found again by the scan is no longer missing and goes back into
    /// the group the project had for it, not the one its header or folder suggests.
    pub fn merge(&mut self, result: &FrameImport) {
        let mut result = result.clone();
        // Resolving the links of every missing frame costs a few file system calls each; skip it when nothing came in.
        let mut returning: BTreeMap<PathBuf, FrameGroup> = BTreeMap::new();
        if !result.added.is_empty() {
            for frame in &self.missing {
                returning
                    .entry(StackingSession::duplicate_key(&frame.url))
                    .or_insert(frame.group);
            }
        }
        let regrouped: Vec<(SessionFrame, FrameGroup)> = result
            .added
            .iter()
            .map(|(frame, group)| {
                let group = returning
                    .get(&result.key_of(&frame.url))
                    .copied()
                    .unwrap_or(*group);
                (frame.clone(), group)
            })
            .collect();
        result.added = regrouped;
        self.session.merge(&result);
        if returning.is_empty() {
            return;
        }
        let found: BTreeSet<PathBuf> = result
            .added
            .iter()
            .map(|(frame, _)| result.key_of(&frame.url))
            .collect();
        self.missing
            .retain(|frame| !found.contains(&StackingSession::duplicate_key(&frame.url)));
    }
}
