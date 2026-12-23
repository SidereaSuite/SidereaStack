//! Swift: the master half of `StackingPipeline` (`Masters`, `RunFiles`, `prepareMasters`, `master`, `saveMasters`, `addToLibrary`).
//! The masters of a run: built (a step that runs once, or is taken from the cache) or finished ones as they are, saved to the
//! project's masters folder and added to the library as the settings ask.

use crate::l10n::{tr_log, tr_log_step};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use stack_io::ImageFileError;

use crate::calibration_sets::MasterSlot;
use crate::error::StackingError;
use crate::integration_step::IntegrationStep;
use crate::master_frame_step::{MasterFrameKind, MasterFrameStep};
use crate::master_library::MasterKind;
use crate::master_naming::MasterNaming;
use crate::pipeline_plan::{Plan, Source, needs_master};
use crate::project_masters::ProjectMasters;
use crate::session_calibration::SessionMap;
use crate::stacking_session::{SessionFrame, StackingSession};
use crate::stacking_settings::StackingSettings;
use crate::step::{EventSink, StackingContext, StackingEvent, StackingStep, StepName};

/// A master this run built: its slot, its file in the working directory and the number of frames it was built from.
#[derive(Debug, Clone, PartialEq)]
pub struct BuiltFile {
    pub slot: MasterSlot,
    pub url: PathBuf,
    pub frame_count: usize,
}

/// The masters of a run: the ones calibration uses, and the ones built in it with where they went.
#[derive(Debug, Default)]
pub struct Masters {
    /// By index into `FrameSets::bias_sets`, `darks` and `flats`, built in this run or used as they are.
    pub biases: BTreeMap<usize, PathBuf>,
    pub darks: BTreeMap<usize, PathBuf>,
    pub flats: BTreeMap<usize, PathBuf>,
    /// In build order.
    pub built: Vec<BuiltFile>,
    /// Built master -> its copy in the save folder.
    pub saved_to: BTreeMap<PathBuf, PathBuf>,
    pub added_to_library: BTreeSet<PathBuf>,
}

impl Masters {
    pub fn file_for(
        &self,
        source: Option<&Source>,
        sets: &BTreeMap<usize, PathBuf>,
    ) -> Option<PathBuf> {
        match source? {
            Source::Premade(file) => Some(file.clone()),
            Source::Set(index) => sets.get(index).cloned(),
        }
    }
}

/// The files of a run in the working directory and the file the user added for each, so a skipped frame is reported under the
/// user's file. Every step registers its outputs here.
#[derive(Debug, Default)]
pub struct RunFiles {
    origin_of: Mutex<BTreeMap<PathBuf, PathBuf>>,
    /// Camera RAW -> its FITS conversion; set once, before any step reads it.
    converted: Mutex<BTreeMap<PathBuf, PathBuf>>,
}

impl RunFiles {
    pub fn new() -> RunFiles {
        RunFiles::default()
    }

    pub fn register(&self, files: &[PathBuf], origins: &[PathBuf]) {
        if let Ok(mut map) = self.origin_of.lock() {
            for (file, origin) in files.iter().zip(origins) {
                map.insert(file.clone(), origin.clone());
            }
        }
    }

    pub fn origin(&self, file: &Path) -> Option<PathBuf> {
        self.origin_of.lock().ok()?.get(file).cloned()
    }

    pub fn register_conversion(&self, files: &[PathBuf], origins: &[PathBuf]) {
        self.register(files, origins);
        if let Ok(mut map) = self.converted.lock() {
            for (file, origin) in files.iter().zip(origins) {
                map.insert(origin.clone(), file.clone());
            }
        }
    }

    /// The FITS file to read for a frame the user added; `None` when its conversion failed.
    pub fn resolved(&self, url: &Path) -> Option<PathBuf> {
        if StackingSession::is_fits(url) {
            Some(url.to_path_buf())
        } else {
            self.converted.lock().ok()?.get(url).cloned()
        }
    }

    pub fn resolved_frames(&self, frames: &[SessionFrame]) -> Vec<SessionFrame> {
        frames
            .iter()
            .filter_map(|frame| {
                self.resolved(&frame.url)
                    .map(|url| SessionFrame::new(url, frame.info.clone()))
            })
            .collect()
    }
}

impl StackingContext {
    /// The same context, except that an event about a frame whose original `files` knows is reported under the user's file:
    /// `Skipped`, the rejections, the alignment, the normalization and the trail events. Everything else passes through.
    pub fn reporting_originals(&self, files: Arc<RunFiles>) -> StackingContext {
        let report = self.sink();
        let original =
            move |frame: &Path| files.origin(frame).unwrap_or_else(|| frame.to_path_buf());
        let sink: EventSink = Arc::new(move |event| {
            let event = match event {
                StackingEvent::Skipped { frame, reason } => StackingEvent::Skipped {
                    frame: original(&frame),
                    reason,
                },
                StackingEvent::Rejections {
                    counts,
                    samples_per_frame,
                } => StackingEvent::Rejections {
                    counts: counts
                        .into_iter()
                        .map(|mut count| {
                            count.frame = original(&count.frame);
                            count
                        })
                        .collect(),
                    samples_per_frame,
                },
                StackingEvent::StarsDetected { frame, stars } => StackingEvent::StarsDetected {
                    frame: original(&frame),
                    stars,
                },
                StackingEvent::ReferenceChosen { frame, stars, fwhm } => {
                    StackingEvent::ReferenceChosen {
                        frame: original(&frame),
                        stars,
                        fwhm,
                    }
                }
                StackingEvent::Aligned(mut alignment) => {
                    alignment.frame = original(&alignment.frame);
                    StackingEvent::Aligned(alignment)
                }
                StackingEvent::Normalization(mut list) => {
                    for entry in &mut list {
                        entry.frame = original(&entry.frame);
                    }
                    StackingEvent::Normalization(list)
                }
                StackingEvent::TrailsMasked {
                    frame,
                    count,
                    pixels,
                    left_alone,
                } => StackingEvent::TrailsMasked {
                    frame: original(&frame),
                    count,
                    pixels,
                    left_alone,
                },
                other => other,
            };
            report(event);
        });
        self.rerouted(sink)
    }
}

/// The masters of a plan inside a working directory whose camera RAW is converted: built (a step that runs once, or taken from
/// the cache), or finished ones as they are, saved and added to the library as the settings ask.
pub fn prepare_masters(
    plan: &Plan,
    settings: &StackingSettings,
    context: &StackingContext,
    files: &RunFiles,
) -> Result<Masters, StackingError> {
    // Bias first, because darks and flats are corrected with it. A finished master replaces building.
    let mut masters = Masters::default();
    // A variant's plan shares masters with the project's: what both use or build is the project's step, which the variant does not
    // announce again (no second "started", "using the saved result" or "using X as it is" for it).
    let silent = context.silent();
    let scoped = |step: &MasterFrameStep| -> &StackingContext {
        if plan.variant.is_some() && step.variant.is_none() {
            &silent
        } else {
            context
        }
    };
    let announced = |file: &Path| -> &StackingContext {
        if plan
            .variant
            .as_ref()
            .is_some_and(|state| state.project_premades.contains(file))
        {
            &silent
        } else {
            context
        }
    };
    for (slot, file) in plan.premade_uses(MasterKind::Bias) {
        use_as_it_is(
            &file,
            &plan.used_step(MasterFrameKind::Bias, &slot, 1),
            announced(&file),
        );
    }
    for &index in &plan.bias_indexes {
        let set = &plan.sets.bias_sets[index];
        let step = plan.bias_step(index);
        let slot = MasterSlot::new(MasterKind::Bias, None, set.session().as_deref());
        if let Some(url) = master(
            &step,
            &slot,
            &files.resolved_frames(&set.frames),
            scoped(&step),
            &mut masters.built,
        )? {
            masters.biases.insert(index, url);
        }
    }
    // The bias a set of calibration frames is corrected with: that of its own session(s), else the one of All Sessions.
    let bias_file = |masters: &Masters, sessions: &[String]| -> Option<PathBuf> {
        let Some(index) = plan.sets.bias_set_for_sessions(sessions) else {
            return plan
                .premade
                .files
                .get(&MasterSlot::new(MasterKind::Bias, None, None))
                .cloned();
        };
        let slot = MasterSlot::new(
            MasterKind::Bias,
            None,
            plan.sets.bias_sets[index].session().as_deref(),
        );
        plan.premade
            .files
            .get(&slot)
            .cloned()
            .or_else(|| masters.biases.get(&index).cloned())
    };
    for kind in [MasterKind::Dark, MasterKind::Flat] {
        let uses = plan.premade_uses(kind);
        for (slot, file) in &uses {
            let step_kind = if kind == MasterKind::Dark {
                MasterFrameKind::Dark { bias: None }
            } else {
                MasterFrameKind::Flat { bias: None }
            };
            use_as_it_is(
                file,
                &plan.used_step(step_kind, slot, uses.len()),
                announced(file),
            );
        }
        let indexes = if kind == MasterKind::Dark {
            &plan.dark_indexes
        } else {
            &plan.flat_indexes
        };
        for &index in indexes {
            let set = if kind == MasterKind::Dark {
                &plan.sets.darks[index]
            } else {
                &plan.sets.flats[index]
            };
            let bias = bias_file(&masters, &set.sessions);
            let step = if kind == MasterKind::Dark {
                plan.dark_step(index, bias)
            } else {
                plan.flat_step(index, bias)
            };
            let slot = MasterSlot::new(kind, set.label.as_deref(), set.session().as_deref());
            let built = master(
                &step,
                &slot,
                &files.resolved_frames(&set.frames),
                scoped(&step),
                &mut masters.built,
            )?;
            if let Some(url) = built {
                if kind == MasterKind::Dark {
                    masters.darks.insert(index, url);
                } else {
                    masters.flats.insert(index, url);
                }
            }
        }
    }
    if let Some(folder) = settings
        .project_masters
        .as_ref()
        .map(|masters| &masters.url)
        && !masters.built.is_empty()
    {
        masters.saved_to = save_masters(
            &masters.built,
            folder,
            &settings.built_master_names,
            &plan.session_map,
        )?;
        context.report(StackingEvent::Message(tr_log(
            "Master frames saved to %@",
            &[&folder
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default()],
        )));
    }
    if let Some(library) = &settings.add_built_masters_to
        && !masters.built.is_empty()
    {
        masters.added_to_library = add_to_library(
            &masters.built,
            library,
            settings.built_master_name_prefix.as_deref(),
            &settings.built_master_names,
            &plan.session_map,
            context,
        );
    }
    Ok(masters)
}

/// Announces a finished master in the log. It is read by the calibration like a master built in this run, so `BIASSUB` and the
/// exposure time in its header decide how it is applied.
fn use_as_it_is(file: &Path, step: &MasterFrameStep, context: &StackingContext) {
    context.report(StackingEvent::Message(tr_log_step(
        "%@: using %@ as it is",
        &StepName::of(step),
        &[&file_name(file)],
    )));
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Builds the master of one set, or uses the single master file as it is. `None` without frames. The inner integration reports
/// under its own name ("Integrate"), which belongs to the final step, so its progress is replaced by one start and one end event
/// under the master's name.
fn master(
    step: &MasterFrameStep,
    slot: &MasterSlot,
    frames: &[SessionFrame],
    context: &StackingContext,
    built: &mut Vec<BuiltFile>,
) -> Result<Option<PathBuf>, StackingError> {
    if frames.is_empty() {
        return Ok(None);
    }
    if !needs_master(frames) {
        use_as_it_is(&frames[0].url, step, context);
        return Ok(Some(frames[0].url.clone()));
    }
    let integration_name = IntegrationStep::default().log_name();
    let report = context.sink();
    let master_context = context.rerouted(Arc::new({
        let report = Arc::clone(&report);
        move |event| {
            if let StackingEvent::Progress { log_name, .. } = &event
                && *log_name == integration_name
            {
                return;
            }
            report(event);
        }
    }));
    let name = StepName::of(step);
    context.report(name.progress(0, frames.len()));
    let urls: Vec<PathBuf> = frames.iter().map(|frame| frame.url.clone()).collect();
    // The master of an earlier run is used again when its frames and settings are unchanged.
    let (outputs, reused) =
        master_context.cached(step, &urls, |inner| Ok(vec![step.run(&urls, inner)?]))?;
    let url = outputs.into_iter().next().ok_or(StackingError::NoFrames)?;
    if !reused {
        context.report(name.progress(frames.len(), frames.len()));
        context.report(StackingEvent::Message(if frames.len() == 1 {
            tr_log_step("%@ built from 1 frame", &name, &[])
        } else {
            tr_log_step("%@ built from %lld frames", &name, &[&frames.len()])
        }));
    }
    built.push(BuiltFile {
        slot: slot.clone(),
        url: url.clone(),
        frame_count: frames.len(),
    });
    Ok(Some(url))
}

/// Adds the masters this run built to the library, each under a name like "M31 - Dark 180 s", and returns the ones that went in.
/// The name is the slot's entry in `names`, else `name_prefix`. A master that cannot be added is a log line, not a failed run: the
/// integrated image is what the user asked for, and a masters-only run reports it in its result.
fn add_to_library(
    masters: &[BuiltFile],
    library: &crate::master_library::MasterLibrary,
    name_prefix: Option<&str>,
    names: &BTreeMap<MasterSlot, String>,
    sessions: &SessionMap,
    context: &StackingContext,
) -> BTreeSet<PathBuf> {
    let mut added = BTreeSet::new();
    for built in masters {
        let typed = MasterNaming::sanitized(
            names.get(&built.slot).map_or("", String::as_str),
            MasterNaming::MAX_FILE_STEM_BYTES,
        );
        let session_label = built
            .slot
            .session
            .as_deref()
            .and_then(|key| sessions.label_of_key(key));
        let name = MasterNaming::library_name(
            &built.url,
            if typed.is_empty() {
                name_prefix
            } else {
                Some(&typed)
            },
            session_label.as_deref(),
        );
        let label = name.clone().unwrap_or_else(|| {
            built
                .url
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_default()
        });
        match library.add(&built.url, name.as_deref()) {
            Ok(_) => {
                added.insert(built.url.clone());
                context.report(StackingEvent::Message(tr_log(
                    "%@ added to the master library",
                    &[&label],
                )));
            }
            Err(error) => context.report(StackingEvent::Message(tr_log(
                "%@ could not be added to the master library: %@",
                &[&label, &error],
            ))),
        }
    }
    added
}

/// "<stem> 2.fits", the stem cut so that the whole name still fits a file system.
fn numbered(stem: &str, number: usize) -> String {
    let suffix = format!(" {number}");
    format!(
        "{}{suffix}.fits",
        MasterNaming::sanitized(stem, MasterNaming::MAX_FILE_STEM_BYTES - suffix.len())
    )
}

/// Copies the masters into `folder` under `MasterNaming::saved_file_name` with the name of their slot, replacing a file of the same
/// name, and returns each master's copy.
pub fn save_masters(
    masters: &[BuiltFile],
    folder: &Path,
    names: &BTreeMap<MasterSlot, String>,
    sessions: &SessionMap,
) -> Result<BTreeMap<PathBuf, PathBuf>, StackingError> {
    let writing = |path: &Path, error: &std::io::Error| -> StackingError {
        ImageFileError::writing(path, error).into()
    };
    std::fs::create_dir_all(folder).map_err(|error| writing(folder, &error))?;
    let mut copies = BTreeMap::new();
    let mut taken: BTreeSet<String> = BTreeSet::new();
    for built in masters {
        let session_label = built
            .slot
            .session
            .as_deref()
            .and_then(|key| sessions.label_of_key(key));
        let mut file_name = MasterNaming::saved_file_name(
            &built.url,
            names.get(&built.slot).map(String::as_str),
            session_label.as_deref(),
        );
        // A file of an earlier run is replaced, but two masters of this run never share a name: the second would delete the first.
        if taken.contains(&file_name.to_lowercase()) {
            let stem = file_name
                .strip_suffix(".fits")
                .unwrap_or(&file_name)
                .to_string();
            let mut number = 2;
            while taken.contains(&numbered(&stem, number).to_lowercase()) {
                number += 1;
            }
            file_name = numbered(&stem, number);
        }
        taken.insert(file_name.to_lowercase());
        let target = folder.join(&file_name);
        if target.exists() {
            std::fs::remove_file(&target).map_err(|error| writing(&target, &error))?;
        }
        std::fs::copy(&built.url, &target).map_err(|error| writing(&target, &error))?;
        // The file is a new master now: it does not keep the validity set for the one it replaced (SIDEREA-217). Failing to rewrite
        // validity.json must not lose the master that was just saved, so the cleanup is not fatal.
        let _ = ProjectMasters::new(folder).clear_validity(&file_name);
        copies.insert(built.url.clone(), target);
    }
    Ok(copies)
}
