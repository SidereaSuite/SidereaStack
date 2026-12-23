//! Swift: `EditProject.swift` and `EditProjectFile.swift`. A saved editing state: where the original image comes from and the steps
//! that were applied to it, as the package folder `<name>.sidereaedit` of the Swift app (`project.json`, `original.fits` for an image
//! without a file, `masks/mask-<n>.sdmask` for painted masks).
//!
//! The file format is the Swift one, so a project written by either app opens in the other. Opening reads the original and runs the
//! steps again ([`crate::Session::replay`]); that is why module ids never change after a release.
//!
//! Differences from Swift: no security-scoped bookmark is made (the bookmark of a file written by Swift is kept and written back, but
//! never resolved). The `group` of a step (the paste it belongs to, SIDEREA-223) is kept, so one undo still takes back a whole paste
//! after a project is opened.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};
use stack_core::{
    ImageBuffer, PaintedMask, ParameterValue, ParameterValues, StepMask, StepMaskKind,
};
use stack_io::{FitsWriter, ImageWriter, PaintedMaskCodec};
use uuid::Uuid;

use crate::l10n::{tr, trf};
use crate::project_workspace::ProjectWorkspaceSource;
use crate::replay::AppliedStep;

/// Where the original image of an edit project comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditSource {
    /// The original is a file outside the project, found again by its path (and, in a file written by the Swift app, its bookmark).
    /// `raw_sensor_data` records that a camera RAW file was read as undeveloped sensor data, not developed.
    File {
        path: String,
        bookmark: Option<Vec<u8>>,
        raw_sensor_data: bool,
    },
    /// The original has no file (a finished stack, a companion image); the project holds a FITS copy of it.
    Embedded,
}

/// A saved editing state: where the original image comes from and the steps that were applied to it.
#[derive(Debug, Clone, PartialEq)]
pub struct EditProject {
    pub source: EditSource,
    pub steps: Vec<AppliedStep>,
    /// The mask painted on the image as it is now, `None` when there is none. The painted layers the steps ran through are in the
    /// steps' masks; this is the one the user goes on painting on. Stored as a file of its own in the package.
    pub painted_mask: Option<PaintedMask>,
}

impl EditProject {
    /// The source an image gets in a project's workspace (`ProjectWorkspaceSource::choose`): relative to the project folder when the
    /// file lies inside it.
    pub fn source_from(source: &ProjectWorkspaceSource, raw_sensor_data: bool) -> EditSource {
        match source {
            ProjectWorkspaceSource::Embedded => EditSource::Embedded,
            ProjectWorkspaceSource::File { path, .. } => EditSource::File {
                path: path.clone(),
                bookmark: None,
                raw_sensor_data,
            },
        }
    }
}

#[derive(Debug)]
pub enum EditProjectFileError {
    /// The project was written by a newer version of the app.
    UnsupportedVersion(i64),
    /// Not an edit project, or damaged.
    Unreadable,
    /// The original image of the project is gone, or the package lost its copy.
    OriginalMissing(String),
    /// A painted mask file the project names is gone or damaged (the name is the file's).
    PaintedMaskMissing(String),
    /// A file could not be written.
    Io(io::Error),
}

impl fmt::Display for EditProjectFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EditProjectFileError::UnsupportedVersion(version) => f.write_str(&trf(
                "This edit project was saved by a newer version of Siderea Stack (file format %lld). Update Siderea Stack to open it.",
                &[version],
            )),
            EditProjectFileError::Unreadable => f.write_str(&tr(
                "This is not a Siderea Stack edit project, or it is damaged. Choose another file, or restore it from a backup.",
            )),
            EditProjectFileError::OriginalMissing(path) => f.write_str(&trf(
                "The original image of this edit project was not found: %@. Put the file back in that place, or open the image again and save a new edit project.",
                &[path],
            )),
            EditProjectFileError::PaintedMaskMissing(name) => f.write_str(&trf(
                "The painted mask file of this edit project is missing or damaged: %@. Put the file back into the project, or open the image again and paint a new mask.",
                &[name],
            )),
            EditProjectFileError::Io(error) => {
                f.write_str(&trf("The edit project could not be saved: %@", &[error]))
            }
        }
    }
}

impl std::error::Error for EditProjectFileError {}

impl From<io::Error> for EditProjectFileError {
    fn from(error: io::Error) -> Self {
        EditProjectFileError::Io(error)
    }
}

/// Reads and writes the edit project package.
pub struct EditProjectFile;

impl EditProjectFile {
    pub const FILE_EXTENSION: &'static str = "sidereaedit";
    /// The type identifier the app exports for the package.
    pub const TYPE_IDENTIFIER: &'static str = "de.kuhlmay.siderea.edit-project";
    /// The newest file format this version reads. Version 2 added the `mask` of a step, version 3 the painted mask (`file` of a step's
    /// mask and `paintedMask` of the project, names in `masks/`); a project is written with the lowest version that holds what it has,
    /// so an older app still opens it and one that would drop a mask refuses the file instead.
    pub const CURRENT_VERSION: i64 = 3;
    const JSON_NAME: &'static str = "project.json";
    const ORIGINAL_NAME: &'static str = "original.fits";
    const MASKS_FOLDER: &'static str = "masks";

    /// Writes the package at `to`; an earlier package there is updated in place. `original` is written only for an embedded source.
    /// `project.json` is encoded first and replaced last, so a project that cannot be encoded leaves an earlier package untouched.
    pub fn write(
        project: &EditProject,
        original: Option<&ImageBuffer>,
        to: &Path,
    ) -> Result<(), EditProjectFileError> {
        let masks = MaskFiles::of(project);
        let json = serde_json::to_vec_pretty(
            &serde_json::to_value(Contents::of(project, &masks)).map_err(io::Error::other)?,
        )
        .map_err(io::Error::other)?;
        let is_new = !to.exists();
        let result = (|| -> Result<(), EditProjectFileError> {
            fs::create_dir_all(to)?;
            let original_path = to.join(Self::ORIGINAL_NAME);
            match &project.source {
                EditSource::Embedded => {
                    let original = original.ok_or(EditProjectFileError::Unreadable)?;
                    FitsWriter
                        .write(original, &original_path)
                        .map_err(|error| io::Error::other(error.to_string()))?;
                }
                EditSource::File { .. } => {
                    let _ = fs::remove_file(&original_path);
                }
            }
            // The painted masks are written before `project.json`, which is what names them; a folder of an earlier save goes first.
            let masks_path = to.join(Self::MASKS_FOLDER);
            let _ = fs::remove_dir_all(&masks_path);
            if !masks.files.is_empty() {
                fs::create_dir_all(&masks_path)?;
                for (name, mask) in &masks.files {
                    let bytes = PaintedMaskCodec::encode(mask)
                        .map_err(|error| io::Error::other(error.to_string()))?;
                    fs::write(masks_path.join(name), bytes)?;
                }
            }
            let temporary = to.join(format!("{}.tmp", Self::JSON_NAME));
            fs::write(&temporary, json)?;
            fs::rename(&temporary, to.join(Self::JSON_NAME))?;
            Ok(())
        })();
        if let Err(error) = result {
            if is_new {
                let _ = fs::remove_dir_all(to);
            }
            return Err(error);
        }
        Ok(())
    }

    /// The project in the package at `from`, without touching the original image.
    pub fn read(from: &Path) -> Result<EditProject, EditProjectFileError> {
        let data =
            fs::read(from.join(Self::JSON_NAME)).map_err(|_| EditProjectFileError::Unreadable)?;
        let contents: Contents =
            serde_json::from_slice(&data).map_err(|_| EditProjectFileError::Unreadable)?;
        if contents.version > Self::CURRENT_VERSION {
            return Err(EditProjectFileError::UnsupportedVersion(contents.version));
        }
        let mut loaded: BTreeMap<String, PaintedMask> = BTreeMap::new();
        let mut load = |name: &str| -> Result<PaintedMask, EditProjectFileError> {
            // The name comes from a file someone else may have written: only the names `write` makes, never a path. A mask that several
            // steps share is read once.
            if let Some(known) = loaded.get(name) {
                return Ok(known.clone());
            }
            let missing = || EditProjectFileError::PaintedMaskMissing(name.to_owned());
            if !is_mask_name(name) {
                return Err(missing());
            }
            let bytes =
                fs::read(from.join(Self::MASKS_FOLDER).join(name)).map_err(|_| missing())?;
            let mask = PaintedMaskCodec::decode(&bytes).map_err(|_| missing())?;
            loaded.insert(name.to_owned(), mask.clone());
            Ok(mask)
        };
        contents.project(&mut load)
    }

    /// Where the original image of `project` (read from the package at `package`) is now: the FITS copy inside the package, or the
    /// file its path names. A relative path (a stack result of a project's workspace) is looked up below `project_folder`.
    pub fn original_path(
        project: &EditProject,
        package: &Path,
        project_folder: Option<&Path>,
    ) -> Result<PathBuf, EditProjectFileError> {
        match &project.source {
            EditSource::Embedded => {
                let embedded = package.join(Self::ORIGINAL_NAME);
                if embedded.is_file() {
                    Ok(embedded)
                } else {
                    Err(EditProjectFileError::OriginalMissing(
                        embedded.to_string_lossy().into_owned(),
                    ))
                }
            }
            EditSource::File { path: recorded, .. } => {
                let absolute = ProjectWorkspaceSource::absolute_path(recorded, project_folder)
                    .ok_or_else(|| EditProjectFileError::OriginalMissing(recorded.clone()))?;
                // The path comes from a file someone else may have written: never open one that reaches a server.
                if reaches_network_or_device(&absolute) || !Path::new(&absolute).is_file() {
                    return Err(EditProjectFileError::OriginalMissing(absolute));
                }
                Ok(PathBuf::from(absolute))
            }
        }
    }
}

/// Whether opening the path on Windows would reach for a server or a device (UNC, extended UNC, device paths); a local extended path
/// (`\\?\C:\…`) is fine. Always false elsewhere (Swift: `UntrustedPath.reachesNetworkOrDevice`).
fn reaches_network_or_device(path: &str) -> bool {
    if !cfg!(windows) {
        return false;
    }
    let unified = path.replace('/', "\\");
    let Some(rest) = unified.strip_prefix("\\\\") else {
        return false;
    };
    if let Some(after) = rest.strip_prefix("?\\") {
        let mut characters = after.chars();
        if characters.next().is_some() && characters.next() == Some(':') {
            return false;
        }
    }
    true
}

/// `mask-<digits>.sdmask`.
fn is_mask_name(name: &str) -> bool {
    name.strip_prefix("mask-")
        .and_then(|rest| rest.strip_suffix(".sdmask"))
        .is_some_and(|number| {
            !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
        })
}

/// The painted masks of a project with the file name each is written under: one file per distinct mask (by revision), numbered in the
/// order the project mentions them (steps first, then the mask on the image).
struct MaskFiles {
    files: Vec<(String, PaintedMask)>,
    names: BTreeMap<u64, String>,
}

impl MaskFiles {
    fn of(project: &EditProject) -> MaskFiles {
        let mut files = MaskFiles {
            files: Vec::new(),
            names: BTreeMap::new(),
        };
        for step in &project.steps {
            if let Some(mask) = step.mask.painted() {
                files.name_for(mask);
            }
        }
        if let Some(mask) = &project.painted_mask {
            files.name_for(mask);
        }
        files
    }

    fn name_for(&mut self, mask: &PaintedMask) -> String {
        if let Some(known) = self.names.get(&mask.revision()) {
            return known.clone();
        }
        let name = format!("mask-{}.sdmask", self.files.len() + 1);
        self.names.insert(mask.revision(), name.clone());
        self.files.push((name.clone(), mask.clone()));
        name
    }

    fn name_of(&self, mask: &PaintedMask) -> Option<String> {
        self.names.get(&mask.revision()).cloned()
    }
}

// MARK: JSON

#[derive(Serialize, Deserialize)]
struct SourceContents {
    kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    path: Option<String>,
    /// Base64, as the Swift `JSONEncoder` writes `Data`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    bookmark: Option<String>,
    #[serde(
        default,
        rename = "rawSensorData",
        skip_serializing_if = "Option::is_none"
    )]
    raw_sensor_data: Option<bool>,
}

/// `{"kind": "stars", "growth": 2, "softness": 0.5}`; the kind is the raw value of the Swift `StepMask.Kind`, so a new kind is a new
/// string. Growth and softness are absent for a kind that has no such settings.
#[derive(Serialize, Deserialize)]
struct MaskContents {
    kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    growth: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    softness: Option<f64>,
    /// The painted mask the step ran through (`masks/` name), for the painted kinds that had one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    file: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct StepContents {
    #[serde(rename = "moduleID")]
    module_id: String,
    #[serde(rename = "moduleName")]
    module_name: String,
    parameters: BTreeMap<String, ParameterValue>,
    /// Absent for a step without a mask and in every version 1 file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mask: Option<MaskContents>,
    /// The paste the step belongs to (SIDEREA-223); absent for an ordinary step and in every older file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    group: Option<Uuid>,
}

#[derive(Serialize, Deserialize)]
struct Contents {
    version: i64,
    source: SourceContents,
    steps: Vec<StepContents>,
    /// The painted mask of the image (`masks/` name), absent when there is none.
    #[serde(
        default,
        rename = "paintedMask",
        skip_serializing_if = "Option::is_none"
    )]
    painted_mask: Option<String>,
}

impl Contents {
    fn of(project: &EditProject, masks: &MaskFiles) -> Contents {
        let has_painted = project.painted_mask.is_some()
            || project.steps.iter().any(|step| step.mask.is_painted());
        let version = if has_painted {
            3
        } else if project.steps.iter().any(|step| step.mask.is_active()) {
            2
        } else {
            1
        };
        let source = match &project.source {
            EditSource::Embedded => SourceContents {
                kind: "embedded".to_owned(),
                path: None,
                bookmark: None,
                raw_sensor_data: None,
            },
            EditSource::File {
                path,
                bookmark,
                raw_sensor_data,
            } => SourceContents {
                kind: "file".to_owned(),
                path: Some(path.clone()),
                bookmark: bookmark.as_deref().map(|bytes| STANDARD.encode(bytes)),
                raw_sensor_data: Some(*raw_sensor_data),
            },
        };
        let steps = project
            .steps
            .iter()
            .map(|step| StepContents {
                module_id: step.module_id.clone(),
                module_name: step.module_name.clone(),
                parameters: step.parameters.entries().clone(),
                mask: step.mask.is_active().then(|| MaskContents {
                    kind: kind_name(step.mask.kind()).to_owned(),
                    growth: step.mask.uses_star_settings().then(|| step.mask.growth()),
                    softness: step.mask.uses_star_settings().then(|| step.mask.softness()),
                    file: step.mask.painted().and_then(|mask| masks.name_of(mask)),
                }),
                group: step.group,
            })
            .collect();
        Contents {
            version,
            source,
            steps,
            painted_mask: project
                .painted_mask
                .as_ref()
                .and_then(|mask| masks.name_of(mask)),
        }
    }

    fn project(
        self,
        load: &mut dyn FnMut(&str) -> Result<PaintedMask, EditProjectFileError>,
    ) -> Result<EditProject, EditProjectFileError> {
        let source = match self.source.kind.as_str() {
            "embedded" => EditSource::Embedded,
            "file" => EditSource::File {
                path: self.source.path.ok_or(EditProjectFileError::Unreadable)?,
                bookmark: self
                    .source
                    .bookmark
                    .map(|text| {
                        STANDARD
                            .decode(text)
                            .map_err(|_| EditProjectFileError::Unreadable)
                    })
                    .transpose()?,
                raw_sensor_data: self.source.raw_sensor_data.unwrap_or(false),
            },
            _ => return Err(EditProjectFileError::Unreadable),
        };
        let mut steps = Vec::with_capacity(self.steps.len());
        for step in self.steps {
            let mask = match step.mask {
                Some(mask) => {
                    // An unknown kind means a damaged file: a newer format has a newer file version, refused before this runs.
                    let kind = kind_of(&mask.kind).ok_or(EditProjectFileError::Unreadable)?;
                    let layer = mask.file.as_deref().map(&mut *load).transpose()?;
                    StepMask::new(
                        kind,
                        mask.growth.unwrap_or(StepMask::DEFAULT_GROWTH),
                        mask.softness
                            .unwrap_or(stack_core::StarMask::DEFAULT_SOFTNESS),
                        layer,
                    )
                }
                None => StepMask::none(),
            };
            steps.push(AppliedStep {
                module_id: step.module_id,
                module_name: step.module_name,
                parameters: ParameterValues::from(step.parameters),
                mask,
                group: step.group,
            });
        }
        let painted_mask = self.painted_mask.as_deref().map(&mut *load).transpose()?;
        Ok(EditProject {
            source,
            steps,
            painted_mask,
        })
    }
}

fn kind_name(kind: StepMaskKind) -> &'static str {
    match kind {
        StepMaskKind::None => "none",
        StepMaskKind::Stars => "stars",
        StepMaskKind::OutsideStars => "outsideStars",
        StepMaskKind::Painted => "painted",
        StepMaskKind::OutsidePainted => "outsidePainted",
    }
}

fn kind_of(name: &str) -> Option<StepMaskKind> {
    [
        StepMaskKind::None,
        StepMaskKind::Stars,
        StepMaskKind::OutsideStars,
        StepMaskKind::Painted,
        StepMaskKind::OutsidePainted,
    ]
    .into_iter()
    .find(|kind| kind_name(*kind) == name)
}
