//! The `results` folder of a project (Swift: `ProjectResults.swift`): every finished stack is saved here as a 32-bit float FITS
//! file, lossless and with its header, so closing Siderea does not lose it. The files are named after the project, the stack variant
//! and filter and the time.
//!
//! Next to a result lies the record of what went into it, `<name>.frames.json` (SIDEREA-112; `report_path` is the rule). This module
//! saves, reads and deletes it with the result (`save_report`, `report`, `has_report`, `report_candidate`, `delete`, and `save`, which
//! removes the stale record of an older result of the same name). Which results belong together is read from three fields of the
//! record only: `filter`, `variant` (`{"id", "name"}`) and `runID`, the run that made the stack, which the project's own stack and
//! those of its variants share.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

use serde::Deserialize;
use stack_core::ImageBuffer;
use stack_io::{FitsWriter, ImageFileError, ImageWriter};

use crate::master_naming::MasterNaming;
use crate::report::record::{FrameReportError, FrameReportRecord};
use crate::stack_variant::{StackVariantInfo, Uuid};
use crate::time::{CaptureTime, Moment};

/// A finished stack in the project's `results` folder (Swift: `ResultFile`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultFile {
    pub path: PathBuf,
    /// When the file was last changed; the epoch for a file that is not there (Swift: `distantPast`).
    pub modified: SystemTime,
    /// Bytes; 0 for a file that is not there.
    pub size: u64,
}

impl ResultFile {
    /// The file name without its extension, which is what the project's name and the time of the stack make up.
    pub fn name(&self) -> String {
        self.path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// The file name with its extension (Swift: `url.lastPathComponent`).
    pub fn file_name(&self) -> String {
        file_name_of(&self.path)
    }
}

/// What a result's file name is made of (see `ProjectResults::save`).
#[derive(Debug, Clone, Copy, Default)]
pub struct ResultName<'a> {
    pub project_name: &'a str,
    /// `StackedResult.filter`: the filter of one stack among several.
    pub filter: Option<&'a str>,
    /// A mosaic (`StackedResult.mosaic`, SIDEREA-156) puts `-mosaic` before the variant and the filter.
    pub mosaic: bool,
    /// The stack of a variant (`StackedResult.variant`, SIDEREA-159) as `StackVariantInfo::file_slug` writes its name.
    pub variant: Option<&'a str>,
}

/// A result that has been saved with the variant it is of: what the app puts side by side to compare.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariantResult {
    pub file: ResultFile,
    /// `None` for the stack of the project's own assignment.
    pub variant: Option<StackVariantInfo>,
}

/// The fields of a frame report that tell which results belong together: read without the rest of the record, which can be large.
#[derive(Deserialize)]
struct Stamp {
    filter: Option<String>,
    variant: Option<StackVariantInfo>,
    #[serde(rename = "runID")]
    run_id: Option<Uuid>,
}

/// The `results` folder of a project (Swift: `ProjectResults`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectResults {
    pub url: PathBuf,
}

/// The time of now as a `Moment` (whole seconds, rounded down), for `ProjectResults::save`.
pub fn current_moment() -> Moment {
    match SystemTime::now().duration_since(SystemTime::UNIX_EPOCH) {
        Ok(elapsed) => i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX),
        Err(before) => -i64::try_from(before.duration().as_secs().saturating_add(1)).unwrap_or(0),
    }
}

impl ProjectResults {
    pub fn new(url: impl Into<PathBuf>) -> ProjectResults {
        ProjectResults { url: url.into() }
    }

    /// Writes `image` as `<project name>-<yyyyMMdd-HHmmss>Z.fits` (the time `moment` in UTC, `CaptureTime::file_stamp`), or
    /// `<project name>-<filter>-<stamp>Z.fits` for the stack of one filter among several; a second stack with the same name gets a
    /// number behind the time. A mosaic puts `-mosaic` after the project name: `<project name>-mosaic-<filter>-<stamp>Z.fits`. The
    /// stack of a variant carries its name before the filter: `<project name>-<variant>[-<filter>]-<stamp>Z.fits`. A project without a
    /// name is "Stack". Creates the folder if it is missing. A frame report record that lies there under the new name belongs to an
    /// older result of it (a deleted one whose record stayed) and is removed.
    pub fn save(
        &self,
        image: &ImageBuffer,
        name: &ResultName,
        moment: Moment,
    ) -> Result<ResultFile, ImageFileError> {
        fs::create_dir_all(&self.url)
            .map_err(|error| ImageFileError::writing(&self.url, &error))?;
        let project = name.project_name.replace(['/', ':'], "-");
        let filter = MasterNaming::sanitized_default(name.filter.unwrap_or(""));
        let variant = MasterNaming::sanitized_default(name.variant.unwrap_or(""));
        let mut base = if project.is_empty() {
            "Stack".to_string()
        } else {
            project
        };
        if name.mosaic {
            base.push_str("-mosaic");
        }
        if !variant.is_empty() {
            base.push('-');
            base.push_str(&variant);
        }
        if !filter.is_empty() {
            base.push('-');
            base.push_str(&filter);
        }
        base.push('-');
        base.push_str(&CaptureTime::file_stamp(moment));
        let mut target = self.url.join(format!("{base}.fits"));
        let mut number = 2;
        while target.exists() {
            target = self.url.join(format!("{base}-{number}.fits"));
            number += 1;
        }
        // A frame report that is there for this name belongs to an older result of it.
        let _ = fs::remove_file(Self::report_path(&target));
        FitsWriter.write(image, &target)?;
        Ok(self.file_at(&target))
    }

    /// The FITS files in the folder (whatever the case of the extension), newest first, files of the same time by name. An empty
    /// list if the folder does not exist.
    pub fn files(&self) -> Vec<ResultFile> {
        let Ok(entries) = fs::read_dir(&self.url) else {
            return Vec::new();
        };
        let mut files: Vec<ResultFile> = entries
            .filter_map(Result::ok)
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .to_lowercase()
                    .ends_with(".fits")
            })
            .map(|entry| self.file_at(&entry.path()))
            .collect();
        files.sort_by(|left, right| {
            right
                .modified
                .cmp(&left.modified)
                .then_with(|| left.file_name().cmp(&right.file_name()))
        });
        files
    }

    /// Deletes the file and its frame report record (SIDEREA-112). Only files of this folder can be deleted; any other is left
    /// alone without an error.
    pub fn delete(&self, file: &ResultFile) -> io::Result<()> {
        // Compared as paths, `.` and `..` resolved without asking the disk.
        if file.path.parent().map(normalized) != Some(normalized(&self.url)) {
            return Ok(());
        }
        fs::remove_file(&file.path)?;
        let report = Self::report_path(&file.path);
        if report.exists() {
            fs::remove_file(report)?;
        }
        Ok(())
    }

    /// The result file at `path` with its size and time; the numbers are zero (the epoch) for a file that is not there.
    pub fn file_at(&self, path: &Path) -> ResultFile {
        let metadata = fs::metadata(path).ok();
        ResultFile {
            path: path.to_path_buf(),
            modified: metadata
                .as_ref()
                .and_then(|metadata| metadata.modified().ok())
                .unwrap_or(SystemTime::UNIX_EPOCH),
            size: metadata.map_or(0, |metadata| metadata.len()),
        }
    }

    /// Where the record of what went into a result is kept: next to it, `<name>.frames.json`.
    pub fn report_path(result: &Path) -> PathBuf {
        result.with_extension("frames.json")
    }

    // MARK: Frame report (SIDEREA-112)

    /// Saves the record of what went into `file`. A result that already has one gets it replaced (written to a file of its own first
    /// and renamed over the record, so a crash leaves the old one whole).
    pub fn save_report(&self, record: &FrameReportRecord, file: &ResultFile) -> io::Result<()> {
        let target = Self::report_path(&file.path);
        let temporary = target.with_extension("json.tmp");
        fs::write(&temporary, record.encoded())?;
        fs::rename(&temporary, &target).inspect_err(|_| {
            let _ = fs::remove_file(&temporary);
        })
    }

    /// Whether `file` has a frame report: results of older versions do not.
    pub fn has_report(&self, file: &ResultFile) -> bool {
        Self::report_path(&file.path).exists()
    }

    /// The result the Export step offers for a frame report: `preferred` (the file of the active image) when it is one of `files` and
    /// has a report, else the newest of `files` that has one (`files()` lists newest first), else `None`. Paths are compared as files,
    /// so a link or a trailing slash does not hide a match.
    pub fn report_candidate(
        files: &[ResultFile],
        with_report: &BTreeSet<PathBuf>,
        preferred: Option<&Path>,
    ) -> Option<ResultFile> {
        let reported: Vec<&ResultFile> = files
            .iter()
            .filter(|file| with_report.contains(&file.path))
            .collect();
        if let Some(preferred) = preferred {
            let wanted = resolved(preferred);
            if let Some(found) = reported.iter().find(|file| resolved(&file.path) == wanted) {
                return Some((*found).clone());
            }
        }
        reported.first().map(|file| (*file).clone())
    }

    /// The record of what went into `file`; `None` when there is none (or the file cannot be read at all). An error when the record
    /// is there but damaged or of a newer version.
    pub fn report(&self, file: &ResultFile) -> Result<Option<FrameReportRecord>, FrameReportError> {
        let Ok(data) = fs::read(Self::report_path(&file.path)) else {
            return Ok(None);
        };
        FrameReportRecord::decoding(&data).map(Some)
    }

    // MARK: Stack variants (SIDEREA-159)

    fn stamp_of(&self, file: &ResultFile) -> Option<Stamp> {
        let data = fs::read(Self::report_path(&file.path)).ok()?;
        serde_json::from_slice(&data).ok()
    }

    /// The variant `file` is of, from its frame report; `None` for the project's own stack, for a result of an earlier version and
    /// for one whose report is gone or unreadable.
    pub fn variant_of(&self, file: &ResultFile) -> Option<StackVariantInfo> {
        self.stamp_of(file)?.variant
    }

    /// The results of the run that made `file` for the same filter, the project's own first, then the variants in the order of their
    /// files' times: what the app puts side by side to compare. Only `file` for a result without a report or from a run that made no
    /// variants.
    pub fn comparison_of(&self, file: &ResultFile) -> Vec<VariantResult> {
        let Some(own) = self.stamp_of(file) else {
            return vec![VariantResult {
                file: file.clone(),
                variant: None,
            }];
        };
        let Some(run) = own.run_id.as_ref() else {
            return vec![VariantResult {
                file: file.clone(),
                variant: None,
            }];
        };
        let mut found: Vec<VariantResult> = Vec::new();
        for other in self.files().into_iter().rev() {
            let Some(theirs) = self.stamp_of(&other) else {
                continue;
            };
            if theirs.run_id.as_ref() != Some(run) || theirs.filter != own.filter {
                continue;
            }
            found.push(VariantResult {
                file: other,
                variant: theirs.variant,
            });
        }
        let (project, variants): (Vec<_>, Vec<_>) = found
            .into_iter()
            .partition(|result| result.variant.is_none());
        project.into_iter().chain(variants).collect()
    }

    /// Whether `comparison_of` has something to compare `file` with: another result of its run for the same filter.
    pub fn has_comparison(&self, file: &ResultFile) -> bool {
        self.comparison_of(file).len() > 1
    }

    /// The results that have another result of their run for the same filter to be compared with, found in one pass over the folder.
    pub fn compared_files(&self) -> BTreeSet<PathBuf> {
        let mut by_run: BTreeMap<(Uuid, Option<String>), Vec<PathBuf>> = BTreeMap::new();
        for file in self.files() {
            let Some(found) = self.stamp_of(&file) else {
                continue;
            };
            let Some(run) = found.run_id else {
                continue;
            };
            by_run
                .entry((run, found.filter))
                .or_default()
                .push(file.path);
        }
        by_run
            .into_values()
            .filter(|paths| paths.len() > 1)
            .flatten()
            .collect()
    }

    /// The results "Discard Other Variants" deletes after the variant of `file` was adopted: the results of the other variants of the
    /// run that made `file`, in every filter the run stacked. The project's own stack of the run (the project's assignment before
    /// the adoption, which is also what the variant's filters that it did not change still are) and the results of the variant in
    /// use stay.
    pub fn other_variant_results(&self, file: &ResultFile) -> Vec<ResultFile> {
        let Some(own) = self.stamp_of(file) else {
            return Vec::new();
        };
        let Some(run) = own.run_id.as_ref() else {
            return Vec::new();
        };
        let own_variant = own.variant.as_ref().map(|variant| &variant.id);
        self.files()
            .into_iter()
            .filter(|other| {
                if other.path == file.path {
                    return false;
                }
                let Some(theirs) = self.stamp_of(other) else {
                    return false;
                };
                if theirs.run_id.as_ref() != Some(run) {
                    return false;
                }
                theirs
                    .variant
                    .is_some_and(|variant| Some(&variant.id) != own_variant)
            })
            .collect()
    }
}

fn file_name_of(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The path with links resolved, else as it is written (`.` and `..` resolved by the text).
fn resolved(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| normalized(path))
}

/// The path with `.` and `..` resolved by the text alone.
fn normalized(path: &Path) -> PathBuf {
    let mut result = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                result.pop();
            }
            other => result.push(other.as_os_str()),
        }
    }
    result
}
