//! Swift: `StackingCache.swift` (`FileStamp`, `ConsumedFile`, `StepRecord`, `StackingContext.cached`). What a step left in its
//! folder of the cache (`cache.json`): the key it ran under and what came out. The step is reused only if all of it still matches,
//! so the cache goes stale on its own when a frame, a setting or a file an earlier step wrote changes. A step that ran again
//! writes new files, whose stamps differ.
//!
//! The record is this crate's own JSON, not Swift's `cache.json` (the settings key is a Swift `String(reflecting:)` there): a run
//! therefore works in a folder of its own inside the project's `cache` (see `ProjectCache::STACK_FOLDER_NAME`), so a cache of the
//! Swift app is neither read nor deleted.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use crate::alignment_report::{FrameAlignment, FrameNormalization, ReferenceChoice};
use crate::error::StackingError;
use crate::l10n::tr_log_step;
use crate::log_text::LogText;
use crate::step::{FrameRejection, StackingContext, StackingEvent, StackingStep, StepName};
use crate::untrusted_path::reaches_network_or_device;

/// What identifies a file's content without reading it: where it is, when it was last written and how big it is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileStamp {
    pub path: String,
    /// Seconds since 1970.
    pub modified: f64,
    pub size: i64,
}

impl FileStamp {
    /// A file that does not exist gets size -1, so it never equals the stamp of a file that did. A file a step deleted to save disk
    /// space ([`ConsumedFile`]) keeps the stamp it had, so the steps that read or made it still count as intact.
    pub fn of(path: &Path) -> FileStamp {
        let text = path.to_string_lossy().into_owned();
        match std::fs::metadata(path) {
            Ok(metadata) => FileStamp {
                path: text,
                modified: metadata
                    .modified()
                    .ok()
                    .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                    .map_or(0.0, |duration| duration.as_secs_f64()),
                size: i64::try_from(metadata.len()).unwrap_or(i64::MAX),
            },
            Err(_) => {
                if let Some((modified, size)) = ConsumedFile::stamp(path) {
                    return FileStamp {
                        path: text,
                        modified,
                        size,
                    };
                }
                FileStamp {
                    path: text,
                    modified: 0.0,
                    size: -1,
                }
            }
        }
    }
}

/// A frame of an earlier step that was deleted as soon as the next step had made its own (`StackingSettings.saves_disk_space`): a
/// small marker next to it keeps what the file looked like, so a step that read it still finds its saved result intact. The frame
/// itself is gone: a step that has to run again cannot read it ([`StackingError::IntermediatesRemoved`]).
pub struct ConsumedFile;

#[derive(Serialize, Deserialize)]
struct Marker {
    modified: f64,
    size: i64,
}

impl ConsumedFile {
    fn marker_path(path: &Path) -> PathBuf {
        let mut text = path.as_os_str().to_os_string();
        text.push(".consumed");
        PathBuf::from(text)
    }

    /// Deletes `path` and leaves its marker. Only a FITS file inside `directory` (an intermediate of the run, never a frame of
    /// the user) that is not in `keeping`.
    pub fn consume(path: &Path, directory: &Path, keeping: &std::collections::BTreeSet<PathBuf>) {
        let is_fits = path
            .extension()
            .is_some_and(|extension| extension.to_string_lossy().eq_ignore_ascii_case("fits"));
        if !is_fits || keeping.contains(path) || !path.starts_with(directory) {
            return;
        }
        let stamp = FileStamp::of(path);
        if stamp.size < 0 {
            return;
        }
        let marker = Marker {
            modified: stamp.modified,
            size: stamp.size,
        };
        let Ok(data) = serde_json::to_vec(&marker) else {
            return;
        };
        if std::fs::write(Self::marker_path(path), data).is_err() {
            return;
        }
        let _ = std::fs::remove_file(path);
    }

    /// What the file looked like before it was consumed: `(modified, size)`.
    pub fn stamp(path: &Path) -> Option<(f64, i64)> {
        let data = std::fs::read(Self::marker_path(path)).ok()?;
        let marker: Marker = serde_json::from_slice(&data).ok()?;
        Some((marker.modified, marker.size))
    }

    /// Whether `path` is gone because a step consumed it.
    pub fn is_consumed(path: &Path) -> bool {
        !path.exists() && Self::marker_path(path).exists()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StepSkipped {
    pub frame: String,
    /// The reason, in English.
    pub reason: String,
}

/// What the trail removal reported for one frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrailsMaskedRecord {
    pub frame: String,
    pub count: usize,
    pub pixels: usize,
    pub left_alone: usize,
}

/// What an integration reported about the values it threw away: per frame, how many on each side.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RejectionsRecord {
    pub frames: Vec<RejectionEntry>,
    pub samples_per_frame: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RejectionEntry {
    pub frame: String,
    pub low: usize,
    pub high: usize,
}

/// How an integration matched one frame to the first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NormalizedRecord {
    pub frame: String,
    pub scale: f64,
    pub offset: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepRecord {
    pub settings: String,
    /// How many of `inputs` are the step's frames (the rest are its `cache_inputs`).
    pub frame_count: usize,
    pub inputs: Vec<FileStamp>,
    pub outputs: Vec<FileStamp>,
    pub skipped: Vec<StepSkipped>,
    /// What an alignment found, replayed when the step is reused so the log and the app show the numbers of the run that made the
    /// files. `None` for every other step.
    pub alignment: Option<Vec<FrameAlignment>>,
    pub reference: Option<ReferenceChoice>,
    /// The same for the trail removal.
    pub trails: Option<Vec<TrailsMaskedRecord>>,
    /// The same for an integration: what it rejected and how it normalized.
    pub rejections: Option<RejectionsRecord>,
    pub normalization: Option<Vec<NormalizedRecord>>,
}

impl StepRecord {
    pub const FILE_NAME: &'static str = "cache.json";

    /// The record in a step's folder, `None` when there is none or it cannot be read.
    pub fn read(step_directory: &Path) -> Option<StepRecord> {
        let data = std::fs::read(step_directory.join(Self::FILE_NAME)).ok()?;
        serde_json::from_slice(&data).ok()
    }

    fn write(&self, step_directory: &Path) -> Result<(), StackingError> {
        let data = serde_json::to_vec(self).map_err(|error| {
            StackingError::Other(format!("The step record cannot be written: {error}"))
        })?;
        let target = step_directory.join(Self::FILE_NAME);
        let temporary = step_directory.join(format!("{}.tmp", Self::FILE_NAME));
        std::fs::write(&temporary, data)
            .and_then(|()| std::fs::rename(&temporary, &target))
            .map_err(|error| stack_io::ImageFileError::writing(&target, &error).into())
    }

    /// Whether every file the record names is as it was left.
    fn is_intact(&self, settings: &str, inputs: &[FileStamp]) -> bool {
        self.settings == settings
            && self.inputs == inputs
            && self.outputs.iter().all(|stamp| {
                !reaches_network_or_device(&stamp.path)
                    && FileStamp::of(Path::new(&stamp.path)) == *stamp
            })
    }
}

/// What a step reports while it runs, for its record.
#[derive(Default)]
struct Recorded {
    skipped: Vec<StepSkipped>,
    alignment: Vec<FrameAlignment>,
    reference: Option<ReferenceChoice>,
    trails: Vec<TrailsMaskedRecord>,
    rejections: Option<RejectionsRecord>,
    normalization: Option<Vec<NormalizedRecord>>,
}

fn path_text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

impl StackingContext {
    /// Runs `step` through `produce`, or takes its files from the cache when the step already ran with the same settings on the same
    /// inputs: `frames` plus the files the step names in `cache_inputs`. Returns the files and whether they came from the cache.
    ///
    /// A step reports `StepStarted` and, once its files are in place, `StepFinished` with whether they were reused. A reused step
    /// reports full progress and the frames it skipped, like the run that made the files. A step that is not reused first forgets
    /// its old result, so a run that fails or is cancelled leaves nothing half-done behind; the steps before it stay in the cache.
    pub fn cached<S: StackingStep + ?Sized>(
        &self,
        step: &S,
        frames: &[PathBuf],
        produce: impl FnOnce(&StackingContext) -> Result<Vec<PathBuf>, StackingError>,
    ) -> Result<(Vec<PathBuf>, bool), StackingError> {
        let directory = self.step_directory(&step.id());
        let settings = step.cache_key();
        let cache_inputs = step.cache_inputs();
        let name = StepName::of(step);
        let inputs: Vec<FileStamp> = frames
            .iter()
            .chain(cache_inputs.iter())
            .map(|file| FileStamp::of(file))
            .collect();
        self.report(StackingEvent::StepStarted {
            step: name.log.clone(),
            frame_count: frames.len(),
        });
        for line in step.log_details() {
            self.report(StackingEvent::Message(LogText::new(line)));
        }

        if let Some(record) = StepRecord::read(&directory)
            && record.is_intact(&settings, &inputs)
        {
            self.report(name.progress(frames.len(), frames.len()));
            self.replay(&record);
            self.report(StackingEvent::Message(tr_log_step(
                "%@: using the saved result",
                &name,
                &[],
            )));
            self.report(StackingEvent::StepFinished {
                step: name.log,
                reused: true,
            });
            let outputs = record
                .outputs
                .iter()
                .map(|stamp| PathBuf::from(&stamp.path))
                .collect();
            return Ok((outputs, true));
        }

        // The step has to run: what it reads must still be there.
        if frames
            .iter()
            .chain(cache_inputs.iter())
            .any(|file| ConsumedFile::is_consumed(file))
        {
            return Err(StackingError::IntermediatesRemoved);
        }
        let _ = std::fs::remove_dir_all(&directory);
        let recorded = Arc::new(Mutex::new(Recorded::default()));
        let forward = self.sink();
        let recording = {
            let recorded = Arc::clone(&recorded);
            self.rerouted(Arc::new(move |event| {
                if let Ok(mut recorded) = recorded.lock() {
                    recorded.record(&event);
                }
                forward(event);
            }))
        };
        let outcome = produce(&recording).and_then(|files| {
            std::fs::create_dir_all(&directory)
                .map_err(|error| stack_io::ImageFileError::writing(&directory, &error))?;
            let recorded = recorded
                .lock()
                .map_err(|_| StackingError::Other("A step record is unavailable.".to_string()))?;
            let record = StepRecord {
                settings,
                frame_count: frames.len(),
                inputs,
                outputs: files.iter().map(|file| FileStamp::of(file)).collect(),
                skipped: recorded.skipped.clone(),
                alignment: (!recorded.alignment.is_empty()).then(|| recorded.alignment.clone()),
                reference: recorded.reference.clone(),
                trails: (!recorded.trails.is_empty()).then(|| recorded.trails.clone()),
                rejections: recorded.rejections.clone(),
                normalization: recorded.normalization.clone(),
            };
            record.write(&directory)?;
            Ok(files)
        });
        match outcome {
            Ok(files) => {
                self.report(StackingEvent::StepFinished {
                    step: name.log,
                    reused: false,
                });
                Ok((files, false))
            }
            Err(error) => {
                let _ = std::fs::remove_dir_all(&directory);
                Err(error)
            }
        }
    }

    /// Per-frame steps and others that return their files as a list.
    pub fn cached_files<S: StackingStep<Output = Vec<PathBuf>> + ?Sized>(
        &self,
        step: &S,
        frames: &[PathBuf],
    ) -> Result<Vec<PathBuf>, StackingError> {
        self.cached(step, frames, |context| step.run(frames, context))
            .map(|(files, _)| files)
    }

    /// Reports again what the run that made the files reported.
    fn replay(&self, record: &StepRecord) {
        for skipped in &record.skipped {
            self.report(StackingEvent::Skipped {
                frame: PathBuf::from(&skipped.frame),
                reason: LogText::new(skipped.reason.clone()),
            });
        }
        if let Some(reference) = &record.reference {
            self.report(StackingEvent::ReferenceChosen {
                frame: reference.frame.clone(),
                stars: reference.stars,
                fwhm: reference.fwhm,
            });
        }
        for alignment in record.alignment.iter().flatten() {
            self.report(StackingEvent::Aligned(alignment.clone()));
        }
        for trail in record.trails.iter().flatten() {
            self.report(StackingEvent::TrailsMasked {
                frame: PathBuf::from(&trail.frame),
                count: trail.count,
                pixels: trail.pixels,
                left_alone: trail.left_alone,
            });
        }
        if let Some(normalization) = &record.normalization {
            self.report(StackingEvent::Normalization(
                normalization
                    .iter()
                    .map(|entry| FrameNormalization {
                        frame: PathBuf::from(&entry.frame),
                        scale: entry.scale,
                        offset: entry.offset,
                    })
                    .collect(),
            ));
        }
        if let Some(rejections) = &record.rejections {
            self.report(StackingEvent::Rejections {
                counts: rejections
                    .frames
                    .iter()
                    .map(|entry| FrameRejection::new(&entry.frame, entry.low, entry.high))
                    .collect(),
                samples_per_frame: rejections.samples_per_frame,
            });
        }
    }
}

impl Recorded {
    fn record(&mut self, event: &StackingEvent) {
        match event {
            StackingEvent::Skipped { frame, reason } => self.skipped.push(StepSkipped {
                frame: path_text(frame),
                reason: reason.english().to_string(),
            }),
            StackingEvent::Aligned(found) => self.alignment.push(found.clone()),
            StackingEvent::ReferenceChosen { frame, stars, fwhm } => {
                self.reference = Some(ReferenceChoice {
                    frame: frame.clone(),
                    stars: *stars,
                    fwhm: *fwhm,
                });
            }
            StackingEvent::TrailsMasked {
                frame,
                count,
                pixels,
                left_alone,
            } => self.trails.push(TrailsMaskedRecord {
                frame: path_text(frame),
                count: *count,
                pixels: *pixels,
                left_alone: *left_alone,
            }),
            StackingEvent::Rejections {
                counts,
                samples_per_frame,
            } => {
                self.rejections = Some(RejectionsRecord {
                    frames: counts
                        .iter()
                        .map(|entry| RejectionEntry {
                            frame: path_text(&entry.frame),
                            low: entry.low,
                            high: entry.high,
                        })
                        .collect(),
                    samples_per_frame: *samples_per_frame,
                });
            }
            StackingEvent::Normalization(list) => {
                self.normalization = Some(
                    list.iter()
                        .map(|entry| NormalizedRecord {
                            frame: path_text(&entry.frame),
                            scale: entry.scale,
                            offset: entry.offset,
                        })
                        .collect(),
                );
            }
            _ => {}
        }
    }
}
