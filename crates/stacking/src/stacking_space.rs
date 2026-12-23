//! The disk space a run needs (Swift: `StackingSpace.swift`): an estimate from the plan of a run and what the cache holds, and the
//! warning when the disk of the working directory is too small. Free space is asked through `VolumeSpaceProviding`; the Swift
//! `FoundationVolumeSpace` is not ported (the Tauri app supplies the real query), `FixedVolumeSpace` serves the tests.
//!
//! The plan of a session is `StackingPipeline::space_plan`; [`StackingSpace::cached_steps`] reads the cache records,
//! [`StackingSpace::check`] puts both together. [`StackingSpace::check_plan`] takes plan and cache directly.

use crate::l10n::trf;
use std::collections::BTreeMap;
use std::path::Path;

use crate::folder_size::FolderSize;
use crate::project_cache::ProjectCache;
use crate::stacking_checks::{StackingWarning, WarningSeverity};
use crate::stacking_pipeline::StackingPipeline;
use crate::stacking_session::StackingSession;
use crate::stacking_settings::StackingSettings;
use crate::step_cache::{FileStamp, StepRecord};

/// What one step of a run writes into the working directory, estimated from the headers of the frames alone.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SpaceStep {
    /// The step's folder in the working directory (`StackingStep.id`).
    pub id: String,
    pub name: String,
    /// How many input files the step takes from the user's frames; `None` for a step whose inputs are the files of the steps
    /// before it, so a frame an earlier step skipped does not make a saved result look stale.
    pub frame_count: Option<usize>,
    /// Bytes the step's folder holds when it is done.
    pub output_bytes: i64,
    /// Bytes the step holds in addition while it runs and deletes at its end (the bias-subtracted copies of a master step).
    pub transient_bytes: i64,
    /// Bytes of the earlier steps' frames the step deletes one by one as it writes its own (`StackingSettings.savesDiskSpace`);
    /// they are free again by its end, and it needs room for the larger of the two, not both.
    pub consumed_bytes: i64,
    /// The steps whose files this one reads: it can be taken from the cache only if they are.
    pub depends_on: Vec<String>,
}

/// The steps of a run in run order, with what the run keeps besides them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SpacePlan {
    pub steps: Vec<SpaceStep>,
    /// Bytes written outside the steps' folders once they are done: the stacks saved to the project's results and the masters
    /// copied to its masters folder.
    pub final_bytes: i64,
}

/// What the working directory holds for one step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedStep {
    /// The step's record is there and every file it names (its inputs and its outputs) is as it was left.
    pub is_intact: bool,
    /// The number of input files the record was made for; `None` in a record written before it said.
    pub frame_count: Option<usize>,
    /// Bytes in the step's folder.
    pub bytes: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpaceEstimate {
    /// Bytes the run needs on top of what the disk holds now, at the worst moment.
    pub needed_bytes: i64,
    /// The steps the cache supplies, which write nothing.
    pub reused_steps: Vec<String>,
}

/// Namespace of the space functions (Swift: `enum StackingSpace`).
pub struct StackingSpace;

impl StackingSpace {
    /// The extra room a run of `plan` needs on its disk given what `cache` holds, at the worst moment of the run.
    ///
    /// A step the cache supplies (`StackingContext.cached`) writes nothing: its saved result is intact, was made for as many
    /// files as the step takes, and so are the steps it reads. Any other step deletes its old folder before it writes its new
    /// one, so the bytes that folder holds are free again from then on. The run needs the most at the end of some step —
    /// everything written so far, plus that step's copies, less the old folders deleted so far — or after the stacks are saved.
    pub fn estimate(plan: &SpacePlan, cache: &BTreeMap<String, CachedStep>) -> SpaceEstimate {
        let mut reused: Vec<String> = Vec::new();
        let mut written: i64 = 0;
        let mut freed: i64 = 0;
        let mut peak: i64 = 0;
        for step in &plan.steps {
            let saved = cache.get(&step.id);
            if let Some(saved) = saved
                && saved.is_intact
                && (saved.frame_count.is_none()
                    || step.frame_count.is_none()
                    || saved.frame_count == step.frame_count)
                && step.depends_on.iter().all(|id| reused.contains(id))
            {
                reused.push(step.id.clone());
                continue;
            }
            freed += saved.map_or(0, |saved| saved.bytes);
            peak = peak.max(
                written + step.transient_bytes + (step.output_bytes - step.consumed_bytes).max(0)
                    - freed,
            );
            written += step.output_bytes - step.consumed_bytes;
        }
        SpaceEstimate {
            needed_bytes: peak.max(written + plan.final_bytes - freed).max(0),
            reused_steps: reused,
        }
    }
}

// MARK: - Free space on the disk

/// What a disk has to offer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VolumeSpace {
    pub available_bytes: i64,
    /// The name the disk shows in the file manager; `None` when the system does not tell.
    pub name: Option<String>,
}

impl VolumeSpace {
    pub fn new(available_bytes: i64, name: Option<&str>) -> VolumeSpace {
        VolumeSpace {
            available_bytes,
            name: name.map(str::to_string),
        }
    }
}

/// Where the free space of a disk comes from: a platform's own call (the Tauri app supplies it).
pub trait VolumeSpaceProviding {
    /// The disk the file or folder at `path` is on (or would be on: it need not exist); `None` when it cannot be asked.
    fn space(&self, path: &Path) -> Option<VolumeSpace>;
}

/// A disk with a fixed free size, for tests and for a front end that already knows the number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixedVolumeSpace(pub Option<VolumeSpace>);

impl VolumeSpaceProviding for FixedVolumeSpace {
    fn space(&self, _path: &Path) -> Option<VolumeSpace> {
        self.0.clone()
    }
}

/// The text of a number of bytes in decimal units with one decimal, none from 100 on ("36.0 GB", "100 MB", "999 B"; Swift:
/// `ProcessUsage.byteText(_:style: .file)`, English).
pub fn file_byte_text(bytes: i64) -> String {
    const BASE: f64 = 1000.0;
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes.max(0) as f64;
    let mut unit = 0;
    while value >= BASE && unit < UNITS.len() - 1 {
        value /= BASE;
        unit += 1;
    }
    if unit == 0 {
        return format!("{} B", value as i64);
    }
    // Round to one decimal first; rounding can reach the next unit (999.96 KB reads 1000.0), then show 1.0 of it.
    let tenths = |value: f64| (value * 10.0).round() / 10.0;
    if tenths(value) >= BASE && unit < UNITS.len() - 1 {
        value = tenths(value) / BASE;
        unit += 1;
    }
    // From 100 on (after rounding, so 99.97 reads "100") no decimal is shown.
    let decimals = if tenths(value) >= 100.0 { 0 } else { 1 };
    format!("{value:.decimals$} {}", UNITS[unit])
}

impl StackingSpace {
    /// The warning for a run that needs `needed` more bytes on the disk of `folder`, or `None` when there is room to spare: a
    /// warning when the disk has less than that, a note when it has it with less than a tenth to spare.
    pub fn warning(
        needed: i64,
        space: &VolumeSpace,
        folder: &Path,
        saves_disk_space: bool,
    ) -> Option<StackingWarning> {
        if needed <= 0 || space.available_bytes - needed >= needed / 10 {
            return None;
        }
        let disk = space
            .name
            .clone()
            .unwrap_or_else(|| folder.to_string_lossy().into_owned());
        let needed_text = file_byte_text(needed);
        let free_text = file_byte_text(space.available_bytes);
        if space.available_bytes < needed {
            // With Save Disk Space already on, the hint to switch it on would be no help.
            let advice = if saves_disk_space {
                "Clear the cache in the settings or put the project folder on another drive."
            } else {
                "Clear the cache or switch on Save Disk Space in the settings, or put the project folder on another drive."
            };
            return Some(StackingWarning::new(
                WarningSeverity::Warning,
                format!(
                    "This stack needs about {needed_text} of additional disk space on \u{201C}{disk}\u{201D}, but only {free_text} are free. {advice}"
                ),
            ));
        }
        Some(StackingWarning::new(
            WarningSeverity::Info,
            trf(
                "Disk space on “%1$@” is tight: this stack needs about %2$@ more and %3$@ are free.",
                &[&disk, &needed_text, &free_text],
            ),
        ))
    }

    /// What the working directory holds for each step: one entry per step folder (`StackingStep::id`), whether the step's record is
    /// intact and how many bytes the folder takes. Reads the records and stamps the files they name; touches no pixel.
    pub fn cached_steps(directory: &Path) -> BTreeMap<String, CachedStep> {
        let Ok(entries) = std::fs::read_dir(directory) else {
            return BTreeMap::new();
        };
        let mut steps = BTreeMap::new();
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let folder = entry.path();
            if name == ProjectCache::HISTORY_NAME
                || name == ProjectCache::ANALYSIS_NAME
                || !folder.is_dir()
            {
                continue;
            }
            let record = StepRecord::read(&folder);
            let is_intact = record.as_ref().is_some_and(|record| {
                record
                    .inputs
                    .iter()
                    .chain(&record.outputs)
                    .all(|stamp| FileStamp::of(Path::new(&stamp.path)) == *stamp)
            });
            steps.insert(
                name,
                CachedStep {
                    is_intact,
                    frame_count: record.map(|record| record.frame_count),
                    bytes: FolderSize::bytes(&folder),
                },
            );
        }
        steps
    }

    /// Whether a run of `session` fits on the disk of its working directory (the project's cache, else the temporary folder), from
    /// the headers of the frames, what the cache already holds and the free space `volumes` reports. `None` when it does, and when the
    /// disk cannot be asked. Reads the cache folder.
    pub fn check(
        session: &StackingSession,
        settings: &StackingSettings,
        volumes: &dyn VolumeSpaceProviding,
    ) -> Option<StackingWarning> {
        let plan = StackingPipeline::space_plan(session, settings);
        if plan.steps.is_empty() {
            return None;
        }
        let folder = settings
            .cache_directory
            .clone()
            .unwrap_or_else(std::env::temp_dir);
        let cache = settings
            .cache_directory
            .as_deref()
            .map(Self::cached_steps)
            .unwrap_or_default();
        Self::check_plan(&plan, &cache, &folder, volumes, settings.saves_disk_space)
    }

    /// Whether the run of `plan` fits on the disk of `folder` (its working directory: the project's cache, else the temporary
    /// folder), given what the cache holds and the free space `volumes` reports. `None` when it does, when the plan has no step
    /// and when the disk cannot be asked (Swift: `check(for:settings:volumes:locale:)`, which makes the plan from the session).
    pub fn check_plan(
        plan: &SpacePlan,
        cache: &BTreeMap<String, CachedStep>,
        folder: &Path,
        volumes: &dyn VolumeSpaceProviding,
        saves_disk_space: bool,
    ) -> Option<StackingWarning> {
        if plan.steps.is_empty() {
            return None;
        }
        let space = volumes.space(folder)?;
        Self::warning(
            Self::estimate(plan, cache).needed_bytes,
            &space,
            folder,
            saves_disk_space,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn step(id: &str, bytes: i64, transient: i64, after: &[&str]) -> SpaceStep {
        SpaceStep {
            id: id.into(),
            name: id.into(),
            output_bytes: bytes,
            transient_bytes: transient,
            depends_on: after.iter().map(|s| s.to_string()).collect(),
            ..SpaceStep::default()
        }
    }

    fn chain() -> SpacePlan {
        SpacePlan {
            steps: vec![
                SpaceStep {
                    id: "calibrate".into(),
                    name: "Calibrate".into(),
                    frame_count: Some(4),
                    output_bytes: 100,
                    ..SpaceStep::default()
                },
                SpaceStep {
                    id: "debayer".into(),
                    name: "Debayer".into(),
                    output_bytes: 300,
                    depends_on: vec!["calibrate".into()],
                    ..SpaceStep::default()
                },
                SpaceStep {
                    id: "align".into(),
                    name: "Align".into(),
                    output_bytes: 300,
                    depends_on: vec!["debayer".into()],
                    ..SpaceStep::default()
                },
            ],
            final_bytes: 50,
        }
    }

    fn cache(entries: &[(&str, CachedStep)]) -> BTreeMap<String, CachedStep> {
        entries
            .iter()
            .map(|(id, step)| (id.to_string(), step.clone()))
            .collect()
    }

    fn saved(is_intact: bool, frame_count: Option<usize>, bytes: i64) -> CachedStep {
        CachedStep {
            is_intact,
            frame_count,
            bytes,
        }
    }

    #[test]
    fn adds_up_every_step_and_what_the_run_keeps_besides() {
        let estimate = StackingSpace::estimate(&chain(), &BTreeMap::new());
        assert_eq!(estimate.needed_bytes, 750);
        assert!(estimate.reused_steps.is_empty());
    }

    #[test]
    fn a_step_from_the_cache_writes_nothing_and_one_behind_a_rerun_step_is_redone() {
        // Calibrate is reused: only the steps behind it count.
        let reused = StackingSpace::estimate(
            &chain(),
            &cache(&[("calibrate", saved(true, Some(4), 100))]),
        );
        assert_eq!(reused.needed_bytes, 650);
        assert_eq!(reused.reused_steps, vec!["calibrate"]);

        // The saved debayer result is intact, but the calibration it was made from is not there any more.
        let behind_rerun =
            StackingSpace::estimate(&chain(), &cache(&[("debayer", saved(true, None, 300))]));
        assert!(behind_rerun.reused_steps.is_empty());
        assert_eq!(behind_rerun.needed_bytes, 750 - 300);
    }

    #[test]
    fn a_saved_result_of_other_frames_or_with_changed_files_is_not_reused() {
        let other = saved(true, Some(5), 100);
        let changed = saved(false, Some(4), 100);
        assert!(
            StackingSpace::estimate(&chain(), &cache(&[("calibrate", other)]))
                .reused_steps
                .is_empty()
        );
        assert!(
            StackingSpace::estimate(&chain(), &cache(&[("calibrate", changed)]))
                .reused_steps
                .is_empty()
        );
    }

    #[test]
    fn a_step_that_runs_again_frees_its_old_folder_first() {
        // The old calibration (100 bytes) is deleted before the new one is written, and so on step by step.
        let old = cache(&[
            ("calibrate", saved(false, Some(4), 100)),
            ("debayer", saved(false, None, 300)),
            ("align", saved(false, None, 300)),
        ]);
        assert_eq!(StackingSpace::estimate(&chain(), &old).needed_bytes, 50);
    }

    #[test]
    fn a_master_steps_copies_count_while_it_runs_and_go_afterwards() {
        let plan = SpacePlan {
            steps: vec![
                step("master-flat", 10, 500, &[]),
                step("calibrate", 100, 0, &["master-flat"]),
            ],
            final_bytes: 0,
        };
        // 500 + 10 at the master, then 10 + 100 once the copies are gone.
        assert_eq!(
            StackingSpace::estimate(&plan, &BTreeMap::new()).needed_bytes,
            510
        );
    }

    #[test]
    fn consumed_frames_are_freed_by_the_end_of_the_step_that_deletes_them() {
        // Save Disk Space: the second step deletes the first one's frames as it writes its own.
        let plan = SpacePlan {
            steps: vec![
                step("calibrate", 100, 0, &[]),
                SpaceStep {
                    consumed_bytes: 100,
                    ..step("align", 100, 0, &["calibrate"])
                },
            ],
            final_bytes: 0,
        };
        assert_eq!(
            StackingSpace::estimate(&plan, &BTreeMap::new()).needed_bytes,
            100
        );
    }

    fn folder() -> PathBuf {
        PathBuf::from("/Volumes/AstroDrive/Project/cache")
    }

    #[test]
    fn warns_with_what_is_needed_what_is_free_and_the_name_of_the_disk() {
        let space = VolumeSpace::new(100_000_000, Some("AstroDrive"));
        let warning =
            StackingSpace::warning(36_000_000_000, &space, &folder(), true).expect("a warning");
        assert_eq!(warning.severity, WarningSeverity::Warning);
        assert!(warning.message.contains("36.0 GB"));
        assert!(warning.message.contains("100 MB"));
        assert!(warning.message.contains("AstroDrive"));
        assert!(warning.frames.is_empty());
        assert_eq!(
            warning.message,
            "This stack needs about 36.0 GB of additional disk space on \u{201C}AstroDrive\u{201D}, but only 100 MB are free. Clear the cache in the settings or put the project folder on another drive."
        );
        // With Save Disk Space off the message advises to switch it on.
        let off =
            StackingSpace::warning(36_000_000_000, &space, &folder(), false).expect("a warning");
        assert!(off.message.contains("switch on Save Disk Space"));
    }

    #[test]
    fn a_note_when_less_than_a_tenth_is_left_over_and_nothing_when_there_is_room() {
        let tight = StackingSpace::warning(
            1_000_000_000,
            &VolumeSpace::new(1_050_000_000, Some("AstroDrive")),
            &folder(),
            true,
        )
        .expect("a note");
        assert_eq!(tight.severity, WarningSeverity::Info);
        assert!(tight.message.contains("1.0 GB"));
        assert_eq!(
            tight.message,
            "Disk space on \u{201C}AstroDrive\u{201D} is tight: this stack needs about 1.0 GB more and 1.1 GB are free."
        );

        assert_eq!(
            StackingSpace::warning(
                1_000_000_000,
                &VolumeSpace::new(1_100_000_000, Some("AstroDrive")),
                &folder(),
                true
            ),
            None
        );
        assert_eq!(
            StackingSpace::warning(0, &VolumeSpace::new(0, None), &folder(), true),
            None
        );
    }

    #[test]
    fn names_the_folder_when_the_system_tells_no_disk_name() {
        let warning = StackingSpace::warning(5_000, &VolumeSpace::new(10, None), &folder(), true)
            .expect("a warning");
        assert!(
            warning
                .message
                .contains("/Volumes/AstroDrive/Project/cache")
        );
    }

    #[test]
    fn checks_the_plan_against_the_free_space_of_the_disk() {
        // Three copies of 80 000 bytes and a result of 20 000, as four mono lights of 100 x 50 pixels make.
        let plan = SpacePlan {
            steps: ["calibrate", "align", "remove-trails"]
                .iter()
                .map(|id| step(id, 80_000, 0, &[]))
                .collect(),
            final_bytes: 20_000,
        };
        let full = FixedVolumeSpace(Some(VolumeSpace::new(100_000, Some("AstroDrive"))));
        let roomy = FixedVolumeSpace(Some(VolumeSpace::new(10_000_000, None)));
        let cache = BTreeMap::new();

        let warning =
            StackingSpace::check_plan(&plan, &cache, &folder(), &full, true).expect("a warning");
        assert_eq!(warning.severity, WarningSeverity::Warning);
        assert!(warning.message.contains("260 KB"));
        assert!(warning.message.contains("100 KB"));
        assert_eq!(
            StackingSpace::check_plan(&plan, &cache, &folder(), &roomy, true),
            None
        );
        assert_eq!(
            StackingSpace::check_plan(&plan, &cache, &folder(), &FixedVolumeSpace(None), true),
            None
        );
        assert_eq!(
            StackingSpace::check_plan(&SpacePlan::default(), &cache, &folder(), &full, true),
            None
        );
    }

    #[test]
    fn byte_text_rounds_like_swift() {
        assert_eq!(file_byte_text(0), "0 B");
        assert_eq!(file_byte_text(999), "999 B");
        assert_eq!(file_byte_text(1_000), "1.0 KB");
        assert_eq!(file_byte_text(99_970), "100 KB");
        assert_eq!(file_byte_text(999_960), "1.0 MB");
        assert_eq!(file_byte_text(-5), "0 B");
    }
}
