//! Swift: `StackingStep.swift`. One stage of a stacking run (calibrate, debayer, align, remove trails, integrate): it works on a
//! list of frame files and produces either new frame files or a single image. It sits next to `ProcessingModule`, which
//! transforms one image in memory; a step owns file access and never holds more than a few frames in memory at once.
//!
//! Differences from Swift, all on purpose: steps are plain blocking code (the work runs on rayon and OS threads, cancellation is
//! the [`CancellationFlag`] the context carries); the cache key is the `Debug` text of the step, so a field that must not be part
//! of it is a [`DisplayOnly`].
//!
//! A step has two names (SIDEREA-252, as in Swift): `name` is the title on the screen in the language of the interface ("Master
//! Flat CL · 21 Apr 2026", "Align · Tile 3"), `log_name` the name in the run log and in the step events, which is English and
//! built from language-neutral parts ("Master Flat CL · 2026-04-21", "Align · tile-3"). Steps of a run in progress are matched by
//! `log_name` or id, never by the title, which follows the language of the moment.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use stack_core::ImageBuffer;
use stack_io::{FitsWriter, ImageFileError, ImageFormatRegistry, ImageWriter};

use crate::alignment_report::{FrameAlignment, FrameNormalization};
use crate::cancellation::CancellationFlag;
use crate::error::StackingError;
use crate::log_text::LogText;
use crate::master_naming::MasterNaming;
use crate::step_cache::ConsumedFile;

/// How many values of one frame the integration threw away: `low` below the clipping window, `high` above it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameRejection {
    pub frame: PathBuf,
    pub low: usize,
    pub high: usize,
}

impl FrameRejection {
    pub fn new(frame: impl Into<PathBuf>, low: usize, high: usize) -> FrameRejection {
        FrameRejection {
            frame: frame.into(),
            low,
            high,
        }
    }
}

/// The two names of a step on the way through a run: the title for the screen and the `log_name` the step is matched by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepName {
    pub title: String,
    pub log: String,
}

impl StepName {
    pub fn of<S: StackingStep + ?Sized>(step: &S) -> StepName {
        StepName {
            title: step.name(),
            log: step.log_name(),
        }
    }

    pub fn new(title: impl Into<String>, log: impl Into<String>) -> StepName {
        StepName {
            title: title.into(),
            log: log.into(),
        }
    }

    /// `completed` of `total` frames of this step are done.
    pub fn progress(&self, completed: usize, total: usize) -> StackingEvent {
        StackingEvent::Progress {
            step: self.title.clone(),
            log_name: self.log.clone(),
            completed,
            total,
        }
    }
}

/// What a running stack tells its observer. Delivered on whatever thread the work runs on.
#[derive(Debug, Clone, PartialEq)]
pub enum StackingEvent {
    /// `completed` of `total` frames (or blocks) of `step` are done.
    Progress {
        /// The step's title for the screen.
        step: String,
        /// The step's `log_name`: what the step is matched by.
        log_name: String,
        completed: usize,
        total: usize,
    },
    /// The frame was left out of the run; the rest goes on without it.
    Skipped { frame: PathBuf, reason: LogText },
    /// Something worth a line in the log (e.g. a master frame was built).
    Message(LogText),
    /// A step begins on `frame_count` frames; `step` is its English `log_name`, because the log is the only reader of this event
    /// (the screen's progress list goes by `Progress`). Steps run one after another, so everything reported until `StepFinished`
    /// (or the end of the run) belongs to it.
    StepStarted { step: String, frame_count: usize },
    /// The step is done; `reused` when its files came from the cache instead of being computed.
    StepFinished { step: String, reused: bool },
    /// How many values of each integrated frame the integration rejected, `samples_per_frame` being all values of a frame.
    Rejections {
        counts: Vec<FrameRejection>,
        samples_per_frame: usize,
    },
    /// The alignment counted the stars of a frame (the first pass, which picks the reference).
    StarsDetected { frame: PathBuf, stars: usize },
    /// The frame the others are aligned onto, with its star count and median FWHM (pixels).
    ReferenceChosen {
        frame: PathBuf,
        stars: usize,
        fwhm: f64,
    },
    /// What the alignment made of one frame: stars found, stars matched, the transform, also for a frame it had to leave out.
    Aligned(FrameAlignment),
    /// How the integration matched each frame to the first before combining.
    Normalization(Vec<FrameNormalization>),
    /// The trail removal blanked `count` satellite or aircraft trails of the frame, `pixels` pixel positions in all (also
    /// reported with 0), and left `left_alone` straight lines alone that other frames have at the same place.
    TrailsMasked {
        frame: PathBuf,
        count: usize,
        pixels: usize,
        left_alone: usize,
    },
}

/// A text that only names a step on the screen, such as the title of its session. The cache decides whether a step is the same by
/// its `Debug` text; this prints the same whatever it holds, so renaming a session leaves the saved result valid.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct DisplayOnly<T>(pub T);

impl<T> fmt::Debug for DisplayOnly<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("display only")
    }
}

/// The stack variant a per-frame step works for (SIDEREA-159). Its tag ("v1a2b3c4d", from the variant's id) is part of the step's
/// folder and of the cache key, so the variants of one run keep their calibrated, debayered and aligned frames apart; the title
/// (the variant's name) only names the step and prints nothing.
#[derive(Clone, PartialEq, Eq)]
pub struct StepVariant {
    pub tag: String,
    pub title: String,
}

impl fmt::Debug for StepVariant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.tag)
    }
}

/// The mosaic tile a per-light step works for (SIDEREA-255). Its id (`tile-3`) is part of the step's folder and of the cache key,
/// so every tile keeps its calibrated, debayered and aligned frames apart; the title (the user's name for the tile, else
/// "Tile 3") only names the step and prints nothing.
#[derive(Clone, PartialEq, Eq)]
pub struct StepTile {
    pub id: String,
    pub title: String,
}

impl fmt::Debug for StepTile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.id)
    }
}

/// How a step that runs once per set of frames (per filter, per exposure time) tells its runs apart: the set's label follows
/// the step's name ("Master Flat CL") and its id, which is the folder in the working directory and so keeps the cache of one set
/// apart from the others'.
pub struct StepLabel;

impl StepLabel {
    /// "master-flat-CL-2026-04-20": the base, then the set, the session and the variant tag, each as a part of a folder name.
    pub fn id(
        base: &str,
        set: Option<&str>,
        session: Option<&str>,
        variant: Option<&str>,
    ) -> String {
        Self::id_tiled(base, set, session, None, variant)
    }

    /// The same for a run of a mosaic tile (SIDEREA-255): the tile's id (`tile-3`) follows the set and the session, so every tile
    /// has folders and a cache of its own; the variant tag stays last.
    pub fn id_tiled(
        base: &str,
        set: Option<&str>,
        session: Option<&str>,
        tile: Option<&str>,
        variant: Option<&str>,
    ) -> String {
        let mut id = base.to_string();
        for label in [set, session, tile, variant].into_iter().flatten() {
            let part = Self::id_part(label);
            if !part.is_empty() {
                id.push('-');
                id.push_str(&part);
            }
        }
        id
    }

    /// A label as a part of a folder name: spaces dropped, and every character a file name cannot hold (and "%") written as %XX
    /// instead of being replaced by "-": a replacement would give "Ha/OIII" and "Ha-OIII" the same folder, and with it one cache
    /// and one set of files for two filters.
    fn id_part(label: &str) -> String {
        use unicode_segmentation::UnicodeSegmentation;
        let mut escaped = String::new();
        for character in label.graphemes(true) {
            if character == " " {
                continue;
            }
            if character == "%" || MasterNaming::is_forbidden(character) {
                for byte in character.bytes() {
                    escaped.push_str(&format!("%{byte:02X}"));
                }
            } else {
                escaped.push_str(character);
            }
        }
        MasterNaming::sanitized_default(&escaped)
    }

    /// What a set is called on the screen: the key text where it is a filter or an exposure, the words of the interface where it
    /// stands for "no filter" or "no exposure" (the key spells them in English, so folders and caches stay the same in every
    /// language).
    pub fn display_set(set: &str) -> String {
        use crate::l10n::tr;
        use crate::stacking_session::StackingSession;
        if set == StackingSession::NO_FILTER_NAME {
            tr("No filter")
        } else if set == StackingSession::NO_EXPOSURE_NAME {
            tr("No exposure")
        } else {
            set.to_string()
        }
    }

    /// "Master Flat CL · 20 Apr 2026": the set follows the name, the session's title follows the set, the stack variant's name
    /// comes last.
    pub fn name(
        base: &str,
        set: Option<&str>,
        session_title: Option<&str>,
        variant_title: Option<&str>,
    ) -> String {
        Self::name_tiled(base, set, session_title, None, variant_title)
    }

    /// The same for a run of a mosaic tile: the tile's title follows the session's ("Align CL · Tile 3").
    pub fn name_tiled(
        base: &str,
        set: Option<&str>,
        session_title: Option<&str>,
        tile_title: Option<&str>,
        variant_title: Option<&str>,
    ) -> String {
        let mut name = base.to_string();
        if let Some(set) = set {
            name.push(' ');
            name.push_str(set);
        }
        for title in [session_title, tile_title, variant_title]
            .into_iter()
            .flatten()
        {
            name.push_str(crate::session_calibration::SessionMap::SEPARATOR);
            name.push_str(title);
        }
        name
    }
}

/// One stage of a stacking run. `Output` is `Vec<PathBuf>` for the per-frame steps and an image for the integrations.
pub trait StackingStep: fmt::Debug + Send + Sync {
    type Output: Send;

    /// Stable identifier, also the name of the step's subfolder in the working directory.
    fn id(&self) -> String;

    /// The title for the screen, in the language of the interface (`StepLabel::name` of the translated base and titles).
    fn name(&self) -> String;

    /// The name for the run log and the step events: English, with language-neutral session, set and tile (`2026-04-21`,
    /// `tile-3`). It identifies the step of a run in progress; the title does not, because it follows the language.
    fn log_name(&self) -> String;

    /// Files besides the frames whose content changes the result, e.g. the master frames a calibration applies. The cache treats
    /// the step as stale when one of them changes.
    fn cache_inputs(&self) -> Vec<PathBuf> {
        Vec::new()
    }

    /// Lines for the log that say what the step works with, e.g. which masters a calibration applies. Reported when the step
    /// starts, whether it runs or is taken from the cache.
    fn log_details(&self) -> Vec<String> {
        Vec::new()
    }

    /// What the cache compares to decide that a step ran with the same settings. A new step with settings that are not fields
    /// of its struct (or files it reads besides its frames) must list them in `cache_inputs`, or the cache goes stale silently.
    fn cache_key(&self) -> String {
        format!("{self:?}")
    }

    fn run(
        &self,
        frames: &[PathBuf],
        context: &StackingContext,
    ) -> Result<Self::Output, StackingError>;
}

/// Where events go.
pub type EventSink = Arc<dyn Fn(StackingEvent) + Send + Sync>;

/// Shared services for the steps of one run: the working directory, file formats, cancellation and progress reporting.
#[derive(Clone)]
pub struct StackingContext {
    /// Private to this run and deleted when it ends, or the project cache that outlives it; see [`StackingRun::perform`].
    pub working_directory: PathBuf,
    pub formats: Arc<ImageFormatRegistry>,
    /// How many frames a step may hold in memory at once.
    pub max_concurrent_frames: usize,
    /// Deletes each frame a step reads from the working directory as soon as the step has written its own
    /// (`StackingSettings.saves_disk_space`). A frame of the user is never touched.
    pub consumes_inputs: bool,
    pub cancellation: CancellationFlag,
    report: EventSink,
}

impl fmt::Debug for StackingContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StackingContext")
            .field("working_directory", &self.working_directory)
            .field("max_concurrent_frames", &self.max_concurrent_frames)
            .field("consumes_inputs", &self.consumes_inputs)
            .finish_non_exhaustive()
    }
}

impl StackingContext {
    /// One frame per compute thread (`stack_core::threads::limit()`, all cores unless the setting "Compute threads" lowers it) so
    /// every step keeps its threads busy, but no more than about 1.5 GB of memory per frame in flight allows (a 24 MP colour frame
    /// is ~300 MB and a step holds a few copies of it); never fewer than 2 — except that it never exceeds the limit, so a limit of 1
    /// means one frame at a time.
    pub fn default_concurrent_frames() -> usize {
        let threads = stack_core::threads::limit();
        let by_memory = (physical_memory_bytes() / 1_500_000_000) as usize;
        threads.min(by_memory).max(2).min(threads)
    }

    pub fn new(
        working_directory: impl Into<PathBuf>,
        formats: Arc<ImageFormatRegistry>,
    ) -> StackingContext {
        StackingContext {
            working_directory: working_directory.into(),
            formats,
            max_concurrent_frames: Self::default_concurrent_frames(),
            consumes_inputs: false,
            cancellation: CancellationFlag::new(),
            report: Arc::new(|_| {}),
        }
    }

    pub fn with_max_concurrent_frames(mut self, count: usize) -> StackingContext {
        self.max_concurrent_frames = count.max(1);
        self
    }

    pub fn with_consumes_inputs(mut self, consumes: bool) -> StackingContext {
        self.consumes_inputs = consumes;
        self
    }

    pub fn with_cancellation(mut self, cancellation: CancellationFlag) -> StackingContext {
        self.cancellation = cancellation;
        self
    }

    pub fn with_report(
        mut self,
        report: impl Fn(StackingEvent) + Send + Sync + 'static,
    ) -> StackingContext {
        self.report = Arc::new(report);
        self
    }

    pub fn with_sink(mut self, report: EventSink) -> StackingContext {
        self.report = report;
        self
    }

    pub fn report(&self, event: StackingEvent) {
        (self.report)(event);
    }

    /// The sink, to wrap it in a context of its own.
    pub fn sink(&self) -> EventSink {
        Arc::clone(&self.report)
    }

    /// The same context with another sink (same folder, formats, limits and cancellation).
    pub fn rerouted(&self, sink: EventSink) -> StackingContext {
        StackingContext {
            report: sink,
            ..self.clone()
        }
    }

    /// The same context that reports nothing.
    pub fn silent(&self) -> StackingContext {
        self.rerouted(Arc::new(|_| {}))
    }

    /// Reads a frame with the reader for its extension.
    pub fn read(&self, frame: &Path) -> Result<ImageBuffer, StackingError> {
        if ConsumedFile::is_consumed(frame) {
            return Err(StackingError::IntermediatesRemoved);
        }
        let Some(reader) = self.formats.reader_for(frame) else {
            return Err(ImageFileError::unsupported(
                frame
                    .extension()
                    .map(|extension| extension.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            )
            .into());
        };
        Ok(reader.read(frame)?)
    }

    /// The folder of a step in the working directory.
    pub fn step_directory(&self, step_id: &str) -> PathBuf {
        self.working_directory.join(step_id)
    }

    /// Runs `transform` on every frame and writes each result as FITS into the step's subfolder. At most `max_concurrent_frames`
    /// frames are in flight. A frame that fails to read or transform is reported as skipped and left out; cancellation stops the
    /// run between frames, and so does a full disk, which no frame is to blame for. Returns the written files in input order.
    pub fn process_frames<S: StackingStep + ?Sized>(
        &self,
        frames: &[PathBuf],
        step: &S,
        transform: impl Fn(&Path, ImageBuffer) -> Result<ImageBuffer, StackingError> + Sync,
    ) -> Result<Vec<PathBuf>, StackingError> {
        let directory = self.step_directory(&step.id());
        std::fs::create_dir_all(&directory).map_err(|error| io_error(&directory, &error))?;
        let name = StepName::of(step);
        self.report(name.progress(0, frames.len()));

        let cache_inputs: std::collections::BTreeSet<PathBuf> =
            step.cache_inputs().into_iter().collect();
        let next = AtomicUsize::new(0);
        let state = Mutex::new(FrameLoop {
            outputs: vec![None; frames.len()],
            completed: 0,
            failure: None,
        });
        let workers = self.max_concurrent_frames.min(frames.len()).max(1);
        std::thread::scope(|scope| {
            for _ in 0..workers {
                scope.spawn(|| {
                    loop {
                        let index = next.fetch_add(1, Ordering::SeqCst);
                        if index >= frames.len() {
                            return;
                        }
                        if state.lock().is_ok_and(|state| state.failure.is_some()) {
                            return;
                        }
                        let outcome = self.process_one(
                            index,
                            &frames[index],
                            &directory,
                            &cache_inputs,
                            &transform,
                        );
                        let Ok(mut state) = state.lock() else {
                            return;
                        };
                        match outcome {
                            Ok(output) => {
                                state.outputs[index] = output;
                                state.completed += 1;
                                self.report(name.progress(state.completed, frames.len()));
                            }
                            Err(error) => {
                                state.failure.get_or_insert(error);
                                return;
                            }
                        }
                    }
                });
            }
        });
        let state = state
            .into_inner()
            .map_err(|_| StackingError::Other("A frame worker panicked.".to_string()))?;
        if let Some(error) = state.failure {
            return Err(error);
        }
        Ok(state.outputs.into_iter().flatten().collect())
    }

    /// One frame of `process_frames`: `Ok(None)` is a frame that was skipped (and reported), `Err` ends the run.
    fn process_one(
        &self,
        index: usize,
        source: &Path,
        directory: &Path,
        cache_inputs: &std::collections::BTreeSet<PathBuf>,
        transform: &(impl Fn(&Path, ImageBuffer) -> Result<ImageBuffer, StackingError> + Sync),
    ) -> Result<Option<PathBuf>, StackingError> {
        self.cancellation.check()?;
        let target = directory.join(Self::file_name(index, source));
        let attempt = self
            .read(source)
            .and_then(|image| transform(source, image))
            .and_then(|result| {
                FitsWriter.write(&result, &target)?;
                Ok(())
            });
        match attempt {
            Ok(()) => {
                if self.consumes_inputs {
                    ConsumedFile::consume(source, &self.working_directory, cache_inputs);
                }
                Ok(Some(target))
            }
            // A cancelled transform ends the run; it is not a broken frame. Neither is a full disk: the next frame would fail the
            // same way, so the run ends with that message instead of skipping every frame.
            Err(error) if error.is_fatal_for_run() => Err(error),
            Err(error) => {
                self.report(StackingEvent::Skipped {
                    frame: source.to_path_buf(),
                    reason: LogText::from_error(&error),
                });
                Ok(None)
            }
        }
    }

    /// Index prefix keeps the order visible and frames with equal names from different folders apart.
    fn file_name(index: usize, source: &Path) -> String {
        let stem = source
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default();
        format!("{index:05}-{stem}.fits")
    }
}

struct FrameLoop {
    outputs: Vec<Option<PathBuf>>,
    completed: usize,
    failure: Option<StackingError>,
}

fn io_error(path: &Path, error: &std::io::Error) -> StackingError {
    ImageFileError::writing(path, error).into()
}

fn physical_memory_bytes() -> u64 {
    #[cfg(target_os = "macos")]
    {
        if let Ok(output) = std::process::Command::new("sysctl")
            .args(["-n", "hw.memsize"])
            .output()
            && let Ok(text) = String::from_utf8(output.stdout)
            && let Ok(bytes) = text.trim().parse::<u64>()
        {
            return bytes;
        }
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(text) = std::fs::read_to_string("/proc/meminfo") {
            for line in text.lines() {
                if let Some(rest) = line.strip_prefix("MemTotal:")
                    && let Some(kilobytes) = rest.split_whitespace().next()
                    && let Ok(kilobytes) = kilobytes.parse::<u64>()
                {
                    return kilobytes * 1024;
                }
            }
        }
    }
    // Unknown: assume a machine that holds a few frames.
    8_000_000_000
}

/// The origin of every file a step wrote. `process_frames` names its outputs "<index of the input>-<name>.fits", so the index tells
/// which inputs survived.
pub fn trace(origins: &[PathBuf], outputs: &[PathBuf]) -> Vec<PathBuf> {
    outputs
        .iter()
        .filter_map(|output| {
            let name = output.file_name()?.to_string_lossy().into_owned();
            let digits: String = name.chars().take_while(char::is_ascii_digit).collect();
            let index: usize = digits.parse().ok()?;
            origins.get(index).cloned()
        })
        .collect()
}

/// Owns the lifetime of a run's working directory.
pub struct StackingRun;

impl StackingRun {
    /// Hands `body` a context whose working directory is `cache_directory`, the project cache, which keeps what the steps wrote so
    /// a later run can reuse it ([`StackingContext::cached`]). Without one, a fresh directory under `parent` is used and removed
    /// afterwards, after success, errors and cancellation alike.
    pub fn perform<T>(
        parent: &Path,
        cache_directory: Option<&Path>,
        context: StackingContext,
        body: impl FnOnce(&StackingContext) -> Result<T, StackingError>,
    ) -> Result<T, StackingError> {
        let (directory, temporary) = match cache_directory {
            Some(directory) => (directory.to_path_buf(), false),
            None => (parent.join(format!("Siderea-{}", unique_suffix())), true),
        };
        std::fs::create_dir_all(&directory).map_err(|error| io_error(&directory, &error))?;
        let context = StackingContext {
            working_directory: directory.clone(),
            ..context
        };
        let result = body(&context);
        if temporary {
            let _ = std::fs::remove_dir_all(&directory);
        }
        result
    }
}

fn unique_suffix() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    format!(
        "{}-{nanos}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    )
}
