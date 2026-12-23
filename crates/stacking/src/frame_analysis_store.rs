//! Swift: `FrameAnalysisStore.swift` (SIDEREA-254). The measurements of a project's lights, one JSON file per light in
//! `<project>/cache/analysis/`. A record is only valid while the light is unchanged (path, modification time, size),
//! `FrameAnalysis::VERSION` is the same and the Bayer override it was measured with is the one asked for (SIDEREA-123: a mono frame
//! is measured debayered or not depending on it); anything else reads as "not measured", so a re-saved light is measured again and
//! opening a project never measures a light that is still as it was. A light has one record, the latest measurement. Failures are
//! stored too, so an unreadable light is not retried on every open.
//!
//! The files are the Swift app's own: a record the Swift app wrote is read, one written here is read by the Swift app, so the file
//! name (FNV-1a of the path), the key names and the stamp are the same. The stamp's `modified` is seconds since 2001-01-01 (Swift's
//! `Date.timeIntervalSinceReferenceDate`), and two stamps count as equal within `STAMP_TOLERANCE` seconds: the same time written as a
//! Swift `Double` and computed here differs in the last bits.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use stack_core::BayerPattern;

use crate::frame_analysis::{FrameAnalysis, FrameAnalysisOutcome, FrameMeasurement};
use crate::swift_json::{SwiftJsonStyle, to_swift_json};

/// Seconds between 1970-01-01 and 2001-01-01, the reference date of Swift's `Date`.
const REFERENCE_DATE_OFFSET: f64 = 978_307_200.0;

/// Two modification times closer than this are the same one (see the module's text).
const STAMP_TOLERANCE: f64 = 1e-5;

/// What identifies a light's content without reading it: where it is, when it was last written and how big it is (Swift:
/// `FileStamp`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnalysisStamp {
    pub path: String,
    /// Seconds since 2001-01-01 UTC.
    pub modified: f64,
    pub size: i64,
}

impl AnalysisStamp {
    /// A file that does not exist gets size -1, so it never equals the stamp of a file that did.
    pub fn of(path: &Path) -> AnalysisStamp {
        let text = path.to_string_lossy().into_owned();
        match std::fs::metadata(path) {
            Ok(metadata) => {
                let modified = metadata
                    .modified()
                    .ok()
                    .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                    .map_or(0.0, |duration| {
                        duration.as_secs() as f64 + f64::from(duration.subsec_nanos()) / 1e9
                            - REFERENCE_DATE_OFFSET
                    });
                AnalysisStamp {
                    path: text,
                    modified,
                    size: i64::try_from(metadata.len()).unwrap_or(i64::MAX),
                }
            }
            Err(_) => AnalysisStamp {
                path: text,
                modified: 0.0,
                size: -1,
            },
        }
    }

    pub(crate) fn matches(&self, other: &AnalysisStamp) -> bool {
        self.path == other.path
            && self.size == other.size
            && (self.modified - other.modified).abs() <= STAMP_TOLERANCE
    }
}

/// The file a record is kept in. Kept as a record per file rather than one index, so concurrent measurements never rewrite each
/// other's results.
#[derive(Serialize, Deserialize)]
struct Record {
    version: i64,
    stamp: AnalysisStamp,
    /// `BayerPattern` name of the stack's Bayer override the measurement was made with; absent for none.
    #[serde(
        default,
        rename = "bayerOverride",
        skip_serializing_if = "Option::is_none"
    )]
    bayer_override: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    measurement: Option<FrameMeasurement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    failure: Option<String>,
}

/// The stored measurements of a project's lights (Swift: `FrameAnalysisStore`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameAnalysisStore {
    pub folder: PathBuf,
}

impl FrameAnalysisStore {
    pub fn new(folder: impl Into<PathBuf>) -> FrameAnalysisStore {
        FrameAnalysisStore {
            folder: folder.into(),
        }
    }

    /// FNV-1a 64 bit. A fixed algorithm, so the file name of a light is the same on the next run and on every platform.
    pub fn fnv1a64(bytes: &[u8]) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        hash
    }

    /// 16 lowercase hex digits of the path's hash and ".json".
    pub fn file_name(path: &Path) -> String {
        format!(
            "{:016x}.json",
            Self::fnv1a64(path.to_string_lossy().as_bytes())
        )
    }

    fn record_file(&self, path: &Path) -> PathBuf {
        self.folder.join(Self::file_name(path))
    }

    /// The stored result for `path` measured with `bayer_override`, or `None` when there is none, it is of another version or was
    /// measured with another override, the file is gone or has changed since it was measured, or the record cannot be read.
    pub fn outcome(
        &self,
        path: &Path,
        bayer_override: Option<BayerPattern>,
    ) -> Option<FrameAnalysisOutcome> {
        let data = std::fs::read(self.record_file(path)).ok()?;
        let record: Record = serde_json::from_slice(&data).ok()?;
        if record.version != FrameAnalysis::VERSION
            || record.bayer_override.as_deref() != bayer_override.map(BayerPattern::as_str)
            || record.stamp.size < 0
            || !record.stamp.matches(&AnalysisStamp::of(path))
        {
            return None;
        }
        if let Some(measurement) = record.measurement {
            return Some(FrameAnalysisOutcome::Measured(measurement));
        }
        record.failure.map(FrameAnalysisOutcome::Failed)
    }

    /// The stored results of those of `paths` that have a valid one. One small file per light (read, decode, compare its stamp):
    /// over all cores at once, so a project with hundreds of lights is read in a moment when it opens (SIDEREA-206).
    pub fn outcomes(
        &self,
        paths: &[PathBuf],
        bayer_override: Option<BayerPattern>,
    ) -> BTreeMap<PathBuf, FrameAnalysisOutcome> {
        let threads = stack_core::threads::limit().min(paths.len());
        if threads <= 1 {
            return paths
                .iter()
                .filter_map(|path| Some((path.clone(), self.outcome(path, bayer_override)?)))
                .collect();
        }
        let found = Mutex::new(BTreeMap::new());
        let chunk = paths.len().div_ceil(threads);
        std::thread::scope(|scope| {
            for part in paths.chunks(chunk) {
                let found = &found;
                scope.spawn(move || {
                    for path in part {
                        if let Some(outcome) = self.outcome(path, bayer_override) {
                            found
                                .lock()
                                .unwrap_or_else(|poisoned| poisoned.into_inner())
                                .insert(path.clone(), outcome);
                        }
                    }
                });
            }
        });
        found
            .into_inner()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Those of `paths` that have a record file, without reading it, so whether a record is still valid is only known from
    /// `outcomes`. One file-system lookup per light (SIDEREA-206).
    pub fn lights_with_record(&self, paths: &[PathBuf]) -> BTreeSet<PathBuf> {
        paths
            .iter()
            .filter(|path| self.record_file(path).exists())
            .cloned()
            .collect()
    }

    /// Stores `outcome` under the light's current stamp, replacing an earlier record atomically.
    pub fn save(
        &self,
        outcome: &FrameAnalysisOutcome,
        path: &Path,
        bayer_override: Option<BayerPattern>,
    ) -> io::Result<()> {
        self.save_with_stamp(outcome, path, &AnalysisStamp::of(path), bayer_override)
    }

    /// Stores `outcome` under `stamp`, the light's stamp from *before* it was measured: a light that changed while it was measured
    /// (or was still being written) then no longer matches and is measured again.
    pub fn save_with_stamp(
        &self,
        outcome: &FrameAnalysisOutcome,
        path: &Path,
        stamp: &AnalysisStamp,
        bayer_override: Option<BayerPattern>,
    ) -> io::Result<()> {
        let mut record = Record {
            version: FrameAnalysis::VERSION,
            stamp: stamp.clone(),
            bayer_override: bayer_override.map(|pattern| pattern.as_str().to_string()),
            measurement: None,
            failure: None,
        };
        match outcome {
            FrameAnalysisOutcome::Measured(measurement) => {
                record.measurement = Some(measurement.clone());
            }
            FrameAnalysisOutcome::Failed(reason) => record.failure = Some(reason.clone()),
        }
        let value = serde_json::to_value(&record)?;
        let text = to_swift_json(&value, SwiftJsonStyle::COMPACT);
        std::fs::create_dir_all(&self.folder)?;
        let target = self.record_file(path);
        let mut temporary = target.clone();
        // A name of its own, so two saves of the same light (two Bayer overrides) never write the same temporary file.
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        temporary.set_extension(format!(
            "json.{}.{}.tmp",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::write(&temporary, text)?;
        std::fs::rename(&temporary, &target).inspect_err(|_| {
            let _ = std::fs::remove_file(&temporary);
        })
    }
}

impl crate::project_folder::ProjectFolder {
    /// The measurements the Analyze step stored for this project's lights (Swift: `ProjectFolder.analysis`).
    pub fn analysis(&self) -> FrameAnalysisStore {
        FrameAnalysisStore::new(
            crate::project_cache::ProjectCache::new(self.cache_url()).analysis_url(),
        )
    }
}
