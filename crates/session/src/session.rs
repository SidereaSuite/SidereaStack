//! Swift: `SidereaSession` (history, undo, redo, apply, live preview, step masks and the painted mask), without the spool and
//! the other previews.
//!
//! Threading: a [`Session`] is a cheap clone of one shared state behind a mutex. Every module runs on a thread of its own
//! (Apply, live preview) or on the thread that calls [`Session::replay`]; the mutex is never held while a module runs. A job
//! is identified by an id (apply, replay) or a generation (live preview): when it finishes it delivers only if it is still
//! the current one and the image it started from is still the current image. That is how a stale job is discarded.

use std::collections::BTreeMap;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Duration;

use stack_core::{
    CompanionImage, ImageAnalysis, ImageBuffer, ImageReference, ModuleCategory, ModuleError,
    ModuleRegistry, PaintedMask, ParameterValue, ParameterValues, ProcessingModule, StepMask,
};
use uuid::Uuid;

use crate::apply_blocker::ApplyBlocker;
use crate::cancel::CancelToken;
use crate::history::{HistoryEntry, PaintedMaskChange};
use crate::l10n::trf;
use crate::lock;
use crate::mask_painting::PaintedState;
use crate::region_preview::{PreviewRegion, RegionPreviewError, preview_region};
use crate::replay::{AppliedStep, ImageLookup, ReplayFailure, restored_step};
use crate::snapshot::{
    HistoryEntryInfo, PreviewInfo, PreviewStatus, RunningInfo, RunningKind, SessionSnapshot,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionOptions {
    /// How long a live preview waits for a newer request before it starts to compute (Swift: 120 ms), so dragging a slider
    /// does not start a run per value.
    pub preview_debounce: Duration,
}

impl Default for SessionOptions {
    fn default() -> SessionOptions {
        SessionOptions {
            preview_debounce: Duration::from_millis(120),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum SessionError {
    /// No image is open, or another operation is running (see [`ApplyBlocker`]).
    Blocked(ApplyBlocker),
    UnknownModule(String),
    /// `jump_to` asked for an entry that does not exist: `position` is larger than the number of entries.
    OutOfRange {
        position: usize,
        entries: usize,
    },
    /// The preview size (the longer side in pixels) must be positive.
    InvalidPreviewSize,
    /// The operating system refused to start a thread.
    CannotStartThread(String),
}

impl std::fmt::Display for SessionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SessionError::Blocked(blocker) => write!(f, "{blocker}"),
            SessionError::UnknownModule(id) => f.write_str(&trf(
                "This version of Siderea Stack has no module “%@”.",
                &[id],
            )),
            SessionError::OutOfRange { position, entries } => {
                write!(
                    f,
                    "There is no history entry {position}: the history has {entries}."
                )
            }
            SessionError::InvalidPreviewSize => f.write_str("The preview size must be positive."),
            SessionError::CannotStartThread(reason) => write!(f, "Cannot start a thread: {reason}"),
        }
    }
}

impl std::error::Error for SessionError {}

/// How an Apply ended.
#[derive(Debug, Clone, PartialEq)]
pub enum ApplyOutcome {
    /// The step is in the history and its image is the current one.
    Applied,
    /// The module refused its values; the history is untouched.
    Failed(ModuleError),
    /// The job was cancelled or another image was opened meanwhile; its result was dropped.
    Cancelled,
}

#[derive(Default)]
struct JobShared {
    outcome: Mutex<Option<ApplyOutcome>>,
    finished: Condvar,
    /// The second image of a step that makes one (Remove Stars), kept for the front end to open.
    companion: Mutex<Option<CompanionImage>>,
}

impl JobShared {
    /// The first outcome counts: a job that was cancelled stays cancelled when its thread ends later.
    fn resolve(&self, outcome: ApplyOutcome) {
        let mut slot = lock(&self.outcome);
        if slot.is_none() {
            *slot = Some(outcome);
            self.finished.notify_all();
        }
    }
}

/// A running Apply. Dropping the handle does not cancel the job.
pub struct ApplyJob {
    id: u64,
    session: Session,
    shared: Arc<JobShared>,
}

impl ApplyJob {
    /// Blocks until the job has ended.
    pub fn wait(&self) -> ApplyOutcome {
        let mut slot = lock(&self.shared.outcome);
        loop {
            if let Some(outcome) = slot.clone() {
                return outcome;
            }
            slot = self
                .shared
                .finished
                .wait(slot)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
    }

    pub fn outcome(&self) -> Option<ApplyOutcome> {
        lock(&self.shared.outcome).clone()
    }

    /// The module's companion image (`ProcessingModule::companion`), made from the image before the step and its (masked)
    /// result; `None` for a module without one, while the job runs, and when the step was not applied. The session does not
    /// keep it: the front end opens it as an image of its own, and undo takes back the step in this image only.
    pub fn companion(&self) -> Option<CompanionImage> {
        lock(&self.shared.companion).clone()
    }

    /// Ends the job at once and frees the session for the next Apply. The module cannot be interrupted, so it finishes on its
    /// thread; the result is dropped.
    pub fn cancel(&self) {
        self.session.inner.cancel_job(self.id);
        self.shared.resolve(ApplyOutcome::Cancelled);
    }
}

/// What a live preview runs: `module_id` with `parameters` on a copy of the current image shrunk to `max_dimension`
/// pixels on its longer side. With a `region`, a module that previews at full resolution
/// (`previews_full_resolution_region`) runs on that part of the image instead; any other module ignores it.
#[derive(Debug, Clone)]
pub struct PreviewRequest {
    pub module_id: String,
    pub parameters: ParameterValues,
    pub max_dimension: usize,
    pub region: Option<PreviewRegion>,
    /// The step mask the preview shows the result through (computed on the shrunk copy, its pixel lengths scaled like the
    /// parameters); a painted kind without a layer gets the one of the open image. A region preview ignores it.
    pub mask: StepMask,
}

impl PreviewRequest {
    pub fn new(
        module_id: impl Into<String>,
        parameters: ParameterValues,
        max_dimension: usize,
    ) -> PreviewRequest {
        PreviewRequest {
            module_id: module_id.into(),
            parameters,
            max_dimension,
            region: None,
            mask: StepMask::none(),
        }
    }

    pub fn with_mask(mut self, mask: StepMask) -> PreviewRequest {
        self.mask = mask;
        self
    }

    pub fn with_region(mut self, region: PreviewRegion) -> PreviewRequest {
        self.region = Some(region);
        self
    }
}

struct Running {
    id: u64,
    kind: RunningKind,
    module_id: String,
    cancel: Arc<CancelToken>,
}

struct PreviewSource {
    token: u64,
    max_dimension: usize,
    image: Arc<ImageBuffer>,
}

struct RegionFrame {
    region: PreviewRegion,
    image: Arc<ImageBuffer>,
}

struct Preview {
    /// Changes with every request and every end of the preview; a job delivers only for the generation it started with.
    generation: u64,
    cancel: Option<Arc<CancelToken>>,
    module_id: Option<String>,
    status: PreviewStatus,
    error: Option<String>,
    is_approximate: bool,
    /// The image as it is, shrunk like the preview (the left half of a before/after comparison).
    before: Option<Arc<ImageBuffer>>,
    after: Option<Arc<ImageBuffer>>,
    region: Option<RegionFrame>,
    revision: u64,
}

pub(crate) struct State {
    next_id: u64,
    revision: u64,
    /// Identifies the original; the token of the current image while no step is applied.
    image_id: u64,
    original: Option<Arc<ImageBuffer>>,
    original_analysis: Option<Arc<ImageAnalysis>>,
    /// Every entry ever applied since the redo stack was last cleared; the first `active` of them are applied, the rest
    /// can be redone (Swift keeps those in a separate redo stack).
    entries: Vec<HistoryEntry>,
    active: usize,
    /// The token of the current image at the last [`Session::mark_saved`]; `None` when nothing was saved since the image opened.
    saved_token: Option<u64>,
    running: Option<Running>,
    last_error: Option<String>,
    shows_before: bool,
    preview: Preview,
    preview_source: Option<PreviewSource>,
    /// The mask painted on the open image, its undo and the stroke in progress (`mask_painting.rs`).
    pub(crate) painted: PaintedState,
}

impl State {
    fn new() -> State {
        State {
            next_id: 1,
            revision: 0,
            image_id: 0,
            original: None,
            original_analysis: None,
            entries: Vec::new(),
            active: 0,
            saved_token: None,
            running: None,
            last_error: None,
            shows_before: false,
            preview: Preview {
                generation: 0,
                cancel: None,
                module_id: None,
                status: PreviewStatus::Idle,
                error: None,
                is_approximate: false,
                before: None,
                after: None,
                region: None,
                revision: 0,
            },
            preview_source: None,
            painted: PaintedState::default(),
        }
    }

    fn new_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub(crate) fn current_image(&self) -> Option<Arc<ImageBuffer>> {
        match self.active.checked_sub(1) {
            Some(index) => Some(self.entries.get(index)?.result.clone()),
            None => self.original.clone(),
        }
    }

    /// `target` moved to the edge of the group it would split (SIDEREA-223): position `p` is inside a group when the step before
    /// it and the step after it are of the same paste. Moving back ends before the group, moving forward after it.
    fn outside_group(&self, target: usize) -> usize {
        let group_at = |index: usize| self.entries.get(index).and_then(|entry| entry.group);
        let Some(group) = target.checked_sub(1).and_then(group_at) else {
            return target;
        };
        if group_at(target) != Some(group) {
            return target;
        }
        if target < self.active {
            let mut start = target - 1;
            while start > 0 && group_at(start - 1) == Some(group) {
                start -= 1;
            }
            start
        } else {
            let mut end = target;
            while group_at(end) == Some(group) {
                end += 1;
            }
            end
        }
    }

    /// Width and height of the current image.
    pub(crate) fn current_size(&self) -> Option<(usize, usize)> {
        let image = self.current_image()?;
        Some((image.width(), image.height()))
    }

    fn current_analysis(&self) -> Option<Arc<ImageAnalysis>> {
        match self.active.checked_sub(1) {
            Some(index) => Some(self.entries.get(index)?.analysis.clone()),
            None => self.original_analysis.clone(),
        }
    }

    /// Changes whenever the current image does (Swift: `currentImageToken`).
    fn current_token(&self) -> Option<u64> {
        self.original.as_ref()?;
        match self.active.checked_sub(1) {
            Some(index) => Some(self.entries.get(index)?.id),
            None => Some(self.image_id),
        }
    }

    fn blocker(&self) -> Option<ApplyBlocker> {
        ApplyBlocker::reason(self.original.is_some(), self.running.is_some())
    }

    fn owns(&self, job_id: u64) -> bool {
        self.running
            .as_ref()
            .is_some_and(|running| running.id == job_id && !running.cancel.is_cancelled())
    }

    /// Ends a live preview in progress, so it delivers nothing. With `clear` the pictures and the state go too.
    fn end_preview(&mut self, clear: bool) {
        if let Some(cancel) = self.preview.cancel.take() {
            cancel.cancel();
        }
        self.preview.generation += 1;
        if clear {
            let revision = self.preview.revision;
            self.preview = Preview {
                generation: self.preview.generation,
                revision,
                ..State::new().preview
            };
        }
    }

    /// The current image changed: a preview of the old one is wrong.
    fn image_changed(&mut self) {
        self.end_preview(true);
    }

    /// Forgets everything that belongs to the open image.
    fn reset(&mut self) {
        if let Some(running) = self.running.take() {
            running.cancel.cancel();
        }
        self.end_preview(true);
        self.original = None;
        self.original_analysis = None;
        self.entries.clear();
        self.active = 0;
        self.saved_token = None;
        self.last_error = None;
        self.preview_source = None;
        self.painted.reset();
    }

    fn snapshot(&self) -> SessionSnapshot {
        let image = self.current_image();
        SessionSnapshot {
            revision: self.revision,
            has_image: self.original.is_some(),
            image_token: self.current_token(),
            width: image.as_ref().map(|image| image.width()),
            height: image.as_ref().map(|image| image.height()),
            history: self
                .entries
                .iter()
                .map(|entry| HistoryEntryInfo {
                    id: entry.id,
                    module_id: entry.module_id.clone(),
                    module_name: entry.module_name.clone(),
                    parameters: entry.parameters.clone(),
                    note: entry.note.clone(),
                    mask: entry.mask.clone(),
                    width: entry.width(),
                    height: entry.height(),
                })
                .collect(),
            active: self.active,
            can_undo: self.active > 0 && self.running.is_none(),
            can_redo: self.active < self.entries.len() && self.running.is_none(),
            apply_blocker: self.blocker(),
            running: self.running.as_ref().map(|running| RunningInfo {
                kind: running.kind,
                module_id: running.module_id.clone(),
            }),
            last_error: self.last_error.clone(),
            shows_before: self.shows_before,
            preview: PreviewInfo {
                module_id: self.preview.module_id.clone(),
                status: self.preview.status,
                error: self.preview.error.clone(),
                is_approximate: self.preview.is_approximate,
                region: self.preview.region.as_ref().map(|frame| frame.region),
                has_picture: self.preview.after.is_some() || self.preview.region.is_some(),
                revision: self.preview.revision,
            },
            paint: self.painted.info(),
        }
    }
}

type Listener = Arc<dyn Fn(&SessionSnapshot) + Send + Sync>;

pub(crate) struct Inner {
    registry: Arc<ModuleRegistry>,
    options: SessionOptions,
    pub(crate) state: Mutex<State>,
    listener: Mutex<Option<Listener>>,
}

impl Inner {
    /// Runs `change` on the state; when it reports a change, the revision counts up and the listener hears of the new
    /// snapshot (after the lock is released, so a listener may call the session).
    pub(crate) fn change<R>(&self, change: impl FnOnce(&mut State) -> (R, bool)) -> R {
        let (result, snapshot) = {
            let mut state = lock(&self.state);
            let (result, changed) = change(&mut state);
            if changed {
                state.revision += 1;
                (result, Some(state.snapshot()))
            } else {
                (result, None)
            }
        };
        if let Some(snapshot) = snapshot {
            let listener = lock(&self.listener).clone();
            if let Some(listener) = listener {
                listener(&snapshot);
            }
        }
        result
    }

    fn cancel_job(&self, job_id: u64) {
        self.change(|state| {
            let ours = state
                .running
                .as_ref()
                .is_some_and(|running| running.id == job_id);
            if ours && let Some(running) = state.running.take() {
                running.cancel.cancel();
            }
            ((), ours)
        });
    }

    /// Puts `computed` into the history as the next step, when job `job_id` is still the running one (not cancelled, no other
    /// image opened) and still started from the current image `input_token`. `release` ends the job (an Apply); a replay keeps
    /// it for its next step. Returns whether the step was added.
    fn commit(
        &self,
        job_id: u64,
        input_token: u64,
        computed: Computed,
        parameters: ParameterValues,
        group: Option<Uuid>,
        release: bool,
    ) -> bool {
        self.change(|state| {
            if !state.owns(job_id) || state.current_token() != Some(input_token) {
                return (false, false);
            }
            if release {
                state.running = None;
            }
            let id = state.new_id();
            // A new step clears what could be redone.
            let active = state.active;
            state.entries.truncate(active);
            // A geometry step carries the painted mask along; the entry remembers both sides so undo restores exactly that.
            if let Some(change) = &computed.painted {
                state.painted.carry(change.after.clone());
            }
            state.entries.push(HistoryEntry {
                id,
                module_id: computed.module_id,
                module_name: computed.module_name,
                parameters: parameters.stripping_resolved_images(),
                result: computed.image,
                analysis: computed.analysis,
                note: computed.note,
                mask: computed.mask,
                group,
                painted_mask_change: computed.painted,
            });
            state.active += 1;
            state.image_changed();
            (true, true)
        })
    }

    /// An Apply whose module refused its values: the history stays, the reason is kept for the UI.
    fn fail(&self, job_id: u64, input_token: u64, error: &ModuleError) -> bool {
        self.change(|state| {
            if !state.owns(job_id) || state.current_token() != Some(input_token) {
                return (false, false);
            }
            state.running = None;
            state.last_error = Some(error.to_string());
            (true, true)
        })
    }

    fn release(&self, job_id: u64) {
        self.change(|state| {
            let ours = state
                .running
                .as_ref()
                .is_some_and(|running| running.id == job_id);
            if ours {
                state.running = None;
            }
            ((), ours)
        });
    }
}

/// A module run: the new image with what the history keeps of it.
struct Computed {
    module_id: String,
    module_name: String,
    image: Arc<ImageBuffer>,
    analysis: Arc<ImageAnalysis>,
    note: Option<String>,
    /// The mask that really shaped the result (`ProcessingModule::apply_reporting_mask`).
    mask: StepMask,
    /// Set by a geometry step: the painted mask before it and the one it carried along.
    painted: Option<PaintedMaskChange>,
    companion: Option<CompanionImage>,
}

/// What a step needs from the session when it starts: the mask it runs through, with the painted layer of the open image
/// attached when it is a painted kind that has none yet (a step that was recorded with its layer keeps that layer), and the
/// painted mask a geometry step carries along. A module that takes no mask runs without one.
struct StepStart {
    mask: StepMask,
    layer_before: Option<PaintedMask>,
}

impl StepStart {
    fn of(state: &State, module: &dyn ProcessingModule, mask: &StepMask) -> StepStart {
        StepStart {
            mask: if !module.supports_mask() {
                StepMask::none()
            } else {
                attached(mask, state.painted.layer())
            },
            layer_before: state.painted.committed(),
        }
    }
}

/// `mask` with `layer` attached when it is a painted kind that has none yet; any other mask as it is.
fn attached(mask: &StepMask, layer: Option<PaintedMask>) -> StepMask {
    if mask.is_painted() && mask.painted().is_none() {
        mask.attaching(layer)
    } else {
        mask.clone()
    }
}

/// `parameters` carrying the pixels of the images the step's image parameters point at, found by `images`. A reference it does not
/// find ends the replay at this step with the name of the image (Swift: `Session.unresolvedImageFailure`).
fn resolved_images(
    parameters: ParameterValues,
    step: &AppliedStep,
    position: usize,
    images: &dyn Fn(&ImageReference) -> ImageLookup,
) -> Result<ParameterValues, ReplayFailure> {
    let mut found = BTreeMap::new();
    for (id, value) in parameters.entries() {
        let ParameterValue::Image(Some(reference)) = value else {
            continue;
        };
        let reason = match images(reference) {
            ImageLookup::Found(image) => {
                found.insert(id.clone(), image);
                continue;
            }
            ImageLookup::Ambiguous => trf(
                "The image “%@” is ambiguous: more than one open image has the same file or name. Close the others, then open this again.",
                &[&reference.title],
            ),
            ImageLookup::Missing => trf(
                "The image “%@” is not open. Open it first, then open this again.",
                &[&reference.title],
            ),
        };
        return Err(ReplayFailure::StepFailed {
            position,
            name: step.module_name.clone(),
            reason,
        });
    }
    Ok(parameters.resolving_shared_images(found))
}

fn compute(
    module: &dyn ProcessingModule,
    parameters: &ParameterValues,
    input: &ImageBuffer,
    start: &StepStart,
) -> Result<Computed, ModuleError> {
    let masked = module.apply_reporting_mask(input, parameters, &start.mask, 1.0)?;
    let painted = if module.category() == ModuleCategory::Geometry {
        let after = start
            .layer_before
            .as_ref()
            .map(|layer| module.carrying(layer, input, parameters))
            .transpose()?;
        Some(PaintedMaskChange {
            before: start.layer_before.clone(),
            after,
        })
    } else {
        None
    };
    let companion = module.companion(input, &masked.image, parameters);
    let analysis = Arc::new(ImageAnalysis::of(&masked.image));
    Ok(Computed {
        module_id: module.id().to_string(),
        module_name: module.name().to_string(),
        image: Arc::new(masked.image),
        analysis,
        note: masked.note,
        mask: masked.applied_mask,
        painted,
        companion,
    })
}

/// The open image, its processing history with undo and redo, and the live preview. Clone it to share it between threads.
#[derive(Clone)]
pub struct Session {
    pub(crate) inner: Arc<Inner>,
}

impl Session {
    /// A session without an image that runs the modules of `registry`.
    pub fn new(registry: Arc<ModuleRegistry>) -> Session {
        Session::with_options(registry, SessionOptions::default())
    }

    pub fn with_options(registry: Arc<ModuleRegistry>, options: SessionOptions) -> Session {
        Session {
            inner: Arc::new(Inner {
                registry,
                options,
                state: Mutex::new(State::new()),
                listener: Mutex::new(None),
            }),
        }
    }

    /// `listener` is called after every change of the session, on the thread that made it (a job's thread, or the caller's),
    /// with the new snapshot. It is not called with the lock held. A UI emits the snapshot as an event.
    pub fn set_listener(&self, listener: impl Fn(&SessionSnapshot) + Send + Sync + 'static) {
        *lock(&self.inner.listener) = Some(Arc::new(listener));
    }

    // MARK: State

    pub fn snapshot(&self) -> SessionSnapshot {
        lock(&self.inner.state).snapshot()
    }

    /// The snapshot as JSON: the camelCase form of [`SessionSnapshot`].
    pub fn state_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(&self.snapshot())
    }

    pub fn original_image(&self) -> Option<Arc<ImageBuffer>> {
        lock(&self.inner.state).original.clone()
    }

    pub fn current_image(&self) -> Option<Arc<ImageBuffer>> {
        lock(&self.inner.state).current_image()
    }

    pub fn current_analysis(&self) -> Option<Arc<ImageAnalysis>> {
        lock(&self.inner.state).current_analysis()
    }

    /// Changes whenever the current image does; `None` without an image.
    pub fn current_token(&self) -> Option<u64> {
        lock(&self.inner.state).current_token()
    }

    /// True while the image has applied steps that no export, edit project or session holds yet, or a painted mask that was changed since it
    /// was last saved. Undo back to the saved state counts as saved again, as in the Swift `hasUnsavedEdits`.
    pub fn has_unsaved_edits(&self) -> bool {
        let state = lock(&self.inner.state);
        (state.active > 0 && state.saved_token != state.current_token())
            || state.painted.is_edited()
    }

    /// Remembers the current state as saved: after an export, a saved edit project, a saved session or a project's workspace, and when
    /// an edit project was opened (the window then shows what is on disk). It is no change of the session, so no listener is called.
    pub fn mark_saved(&self) {
        let mut state = lock(&self.inner.state);
        state.saved_token = state.current_token();
        state.painted.mark_saved();
    }

    /// The entries of the history, applied ones first (`snapshot().active` of them), then those that can be redone.
    pub fn history(&self) -> Vec<HistoryEntry> {
        lock(&self.inner.state).entries.clone()
    }

    /// The applied steps as an edit project stores them.
    pub fn applied_steps(&self) -> Vec<AppliedStep> {
        let state = lock(&self.inner.state);
        state.entries[..state.active]
            .iter()
            .map(|entry| AppliedStep {
                module_id: entry.module_id.clone(),
                module_name: entry.module_name.clone(),
                parameters: entry.parameters.clone(),
                mask: entry.mask.clone(),
                group: entry.group,
            })
            .collect()
    }

    pub fn can_undo(&self) -> bool {
        self.snapshot().can_undo
    }

    pub fn can_redo(&self) -> bool {
        self.snapshot().can_redo
    }

    /// Why Apply is disabled, `None` when it works.
    pub fn apply_blocker(&self) -> Option<ApplyBlocker> {
        lock(&self.inner.state).blocker()
    }

    // MARK: Image

    /// Makes `image` the new original: empty history, nothing to redo, no running job and no live preview. A job that is
    /// still running delivers nothing afterwards.
    pub fn start(&self, image: ImageBuffer) {
        let analysis = Arc::new(ImageAnalysis::of(&image));
        self.inner.change(|state| {
            state.reset();
            state.image_id = state.new_id();
            state.original = Some(Arc::new(image));
            state.original_analysis = Some(analysis);
            ((), true)
        });
    }

    /// Forgets the image and its history.
    pub fn close(&self) {
        self.inner.change(|state| {
            state.reset();
            ((), true)
        });
    }

    // MARK: History

    /// Runs the module `module_id` on the current image on a thread of its own and appends the result to the history. A
    /// running job blocks a second Apply ([`ApplyBlocker::Busy`]). The returned job tells how it ended; the session's
    /// listener hears of every change meanwhile.
    pub fn apply(
        &self,
        module_id: &str,
        parameters: ParameterValues,
    ) -> Result<ApplyJob, SessionError> {
        self.apply_masked(module_id, parameters, StepMask::none())
    }

    /// [`Session::apply`] through a step mask: the step changes the image only where the mask lets it
    /// (`ProcessingModule::apply_with_mask`). The mask that really shaped the result is recorded with the step (none when the
    /// module takes no mask or returned another size or channel count), and a painted kind without a layer gets the painted
    /// mask of the open image as it is when the step starts. A geometry step carries the painted mask along; undo and redo
    /// take it back and forth with the image. The job hands over the module's companion image ([`ApplyJob::companion`]).
    pub fn apply_masked(
        &self,
        module_id: &str,
        parameters: ParameterValues,
        mask: StepMask,
    ) -> Result<ApplyJob, SessionError> {
        let Some(module) = self.inner.registry.module(module_id) else {
            return Err(SessionError::UnknownModule(module_id.to_string()));
        };
        let cancel = CancelToken::new();
        let (job_id, input, token, start) = self.inner.change(|state| {
            if let Some(blocker) = state.blocker() {
                return (Err(SessionError::Blocked(blocker)), false);
            }
            let (Some(input), Some(token)) = (state.current_image(), state.current_token()) else {
                return (Err(SessionError::Blocked(ApplyBlocker::NoImage)), false);
            };
            let id = state.new_id();
            state.running = Some(Running {
                id,
                kind: RunningKind::Apply,
                module_id: module_id.to_string(),
                cancel: cancel.clone(),
            });
            state.last_error = None;
            let start = StepStart::of(state, module, &mask);
            (Ok((id, input, token, start)), true)
        })?;
        let shared = Arc::new(JobShared::default());
        let worker = {
            let inner = self.inner.clone();
            let shared = shared.clone();
            let module_id = module_id.to_string();
            move || {
                let computed = match inner.registry.module(&module_id) {
                    Some(module) => compute(module, &parameters, &input, &start),
                    None => Err(ModuleError::InvalidParameter {
                        id: "module".to_string(),
                        reason: trf(
                            "This version of Siderea Stack has no module “%@”.",
                            &[&module_id],
                        ),
                    }),
                };
                let outcome = match computed {
                    Ok(mut computed) => {
                        let companion = computed.companion.take();
                        if inner.commit(job_id, token, computed, parameters, None, true) {
                            *lock(&shared.companion) = companion;
                            ApplyOutcome::Applied
                        } else {
                            ApplyOutcome::Cancelled
                        }
                    }
                    Err(error) => {
                        if inner.fail(job_id, token, &error) {
                            ApplyOutcome::Failed(error)
                        } else {
                            ApplyOutcome::Cancelled
                        }
                    }
                };
                shared.resolve(outcome);
            }
        };
        if let Err(error) = thread::Builder::new().name("apply".into()).spawn(worker) {
            self.inner.release(job_id);
            return Err(SessionError::CannotStartThread(error.to_string()));
        }
        Ok(ApplyJob {
            id: job_id,
            session: self.clone(),
            shared,
        })
    }

    /// Cancels whatever blocks Apply (an Apply or a replay), if anything.
    pub fn cancel_running(&self) {
        self.inner.change(|state| match state.running.take() {
            Some(running) => {
                running.cancel.cancel();
                ((), true)
            }
            None => ((), false),
        });
    }

    /// Takes back the newest applied step; it can be redone. Nothing to undo changes nothing.
    pub fn undo(&self) -> Result<(), SessionError> {
        self.move_to(|state| state.active.saturating_sub(1))
    }

    /// Puts back the step the last undo took back. Nothing to redo changes nothing.
    pub fn redo(&self) -> Result<(), SessionError> {
        self.move_to(|state| (state.active + 1).min(state.entries.len()))
    }

    /// Makes the image after `position` steps the current one: 0 is the original, `history().len()` the newest step. Steps
    /// behind it stay in the history and can be redone; a step applied from there replaces them.
    pub fn jump_to(&self, position: usize) -> Result<(), SessionError> {
        let entries = lock(&self.inner.state).entries.len();
        if position > entries {
            return Err(SessionError::OutOfRange { position, entries });
        }
        self.move_to(|_| position)
    }

    fn move_to(&self, target: impl FnOnce(&State) -> usize) -> Result<(), SessionError> {
        self.inner.change(|state| {
            if state.running.is_some() {
                return (Err(SessionError::Blocked(ApplyBlocker::Busy)), false);
            }
            let target = state.outside_group(target(state).min(state.entries.len()));
            if target == state.active {
                return (Ok(()), false);
            }
            // Undo and redo of a geometry step bring the painted mask back with the image.
            if target < state.active {
                for index in (target..state.active).rev() {
                    if let Some(change) = state.entries[index].painted_mask_change.clone() {
                        state.painted.carry(change.before);
                    }
                }
            } else {
                for index in state.active..target {
                    if let Some(change) = state.entries[index].painted_mask_change.clone() {
                        state.painted.carry(change.after);
                    }
                }
            }
            state.active = target;
            let size = state.current_size();
            state.painted.discard_mismatched(size);
            state.image_changed();
            (Ok(()), true)
        })
    }

    /// Applies `steps` one after another to the current image, on the calling thread, and stops at the first step whose
    /// module is unknown or fails; the steps before it stay applied. Blocks Apply while it runs, like an Apply does. A step
    /// that points at another image fails: this replay finds none ([`Session::replay_with`]).
    pub fn replay(&self, steps: &[AppliedStep]) -> Result<(), ReplayFailure> {
        self.replay_with(steps, &|_| ImageLookup::Missing)
            .map(|_| ())
    }

    /// [`Session::replay`] for an app with several open images: `images` finds the image a saved reference points at (a step
    /// whose image it does not find fails, naming the image), and the result is the companion images the steps made, in step
    /// order (the stars of a Remove Stars step), for the front end to open as images of their own. When the replay fails the
    /// companions of the steps before it are dropped with the error: the caller takes those steps back.
    pub fn replay_with(
        &self,
        steps: &[AppliedStep],
        images: &dyn Fn(&ImageReference) -> ImageLookup,
    ) -> Result<Vec<CompanionImage>, ReplayFailure> {
        let cancel = CancelToken::new();
        let job_id = self.inner.change(|state| {
            if let Some(blocker) = state.blocker() {
                return (Err(ReplayFailure::Blocked(blocker)), false);
            }
            let id = state.new_id();
            state.running = Some(Running {
                id,
                kind: RunningKind::Replay,
                module_id: String::new(),
                cancel: cancel.clone(),
            });
            state.last_error = None;
            (Ok(id), true)
        })?;
        let result = self.replay_steps(job_id, steps, images);
        self.inner.release(job_id);
        result
    }

    fn replay_steps(
        &self,
        job_id: u64,
        steps: &[AppliedStep],
        images: &dyn Fn(&ImageReference) -> ImageLookup,
    ) -> Result<Vec<CompanionImage>, ReplayFailure> {
        let mut companions = Vec::new();
        for (index, step) in steps.iter().enumerate() {
            let position = index + 1;
            let (module, parameters) = restored_step(step, position, &self.inner.registry)?;
            let parameters = resolved_images(parameters, step, position, images)?;
            let cancelled = || ReplayFailure::Cancelled {
                position,
                name: step.module_name.clone(),
            };
            let (input, token, start) =
                self.inner
                    .change(|state| {
                        let start = if state.owns(job_id) {
                            state.current_image().zip(state.current_token()).map(
                                |(image, token)| {
                                    (image, token, StepStart::of(state, module, &step.mask))
                                },
                            )
                        } else {
                            None
                        };
                        (start, false)
                    })
                    .ok_or_else(cancelled)?;
            let mut computed = compute(module, &parameters, &input, &start).map_err(|error| {
                ReplayFailure::StepFailed {
                    position,
                    name: step.module_name.clone(),
                    reason: error.to_string(),
                }
            })?;
            let companion = computed.companion.take();
            if !self
                .inner
                .commit(job_id, token, computed, parameters, step.group, false)
            {
                return Err(cancelled());
            }
            companions.extend(companion);
        }
        Ok(companions)
    }

    // MARK: Live preview

    /// Starts the live preview of a module, replacing the one in progress (whose result is dropped): after the debounce the
    /// module runs on a thread of its own on the shrunk copy of the current image, or on `request.region` at full
    /// resolution. The picture lands in the session (`preview_after_image`) and the listener hears of it; the module
    /// refusing its values shows as `preview.status == Failed` with the old picture kept. A result is dropped when another
    /// request, [`Session::cancel_live_preview`], or a change of the current image (apply, undo, redo, a new image) comes first.
    pub fn start_live_preview(&self, request: PreviewRequest) -> Result<(), SessionError> {
        if request.max_dimension == 0 {
            return Err(SessionError::InvalidPreviewSize);
        }
        if self.inner.registry.module(&request.module_id).is_none() {
            return Err(SessionError::UnknownModule(request.module_id));
        }
        let cancel = CancelToken::new();
        let job = self.inner.change(|state| {
            let (Some(image), Some(token)) = (state.current_image(), state.current_token()) else {
                return (Err(SessionError::Blocked(ApplyBlocker::NoImage)), false);
            };
            // The old picture stays until the new one lands (the canvas keeps the last good image).
            state.end_preview(false);
            state.preview.cancel = Some(cancel.clone());
            state.preview.module_id = Some(request.module_id.clone());
            state.preview.status = PreviewStatus::Running;
            state.preview.error = None;
            let cached = state
                .preview_source
                .as_ref()
                .filter(|source| {
                    source.token == token && source.max_dimension == request.max_dimension
                })
                .map(|source| source.image.clone());
            let job = PreviewJob {
                generation: state.preview.generation,
                token,
                image,
                cached,
                cancel: cancel.clone(),
                mask: attached(&request.mask, state.painted.layer()),
            };
            (Ok(job), true)
        })?;
        let inner = self.inner.clone();
        let generation = job.generation;
        let spawned = thread::Builder::new()
            .name("live-preview".into())
            .spawn(move || run_preview(&inner, job, &request));
        if let Err(error) = spawned {
            self.inner.change(|state| {
                let ours = state.preview.generation == generation;
                if ours {
                    state.end_preview(true);
                }
                ((), ours)
            });
            return Err(SessionError::CannotStartThread(error.to_string()));
        }
        Ok(())
    }

    /// Ends the live preview: a running or waiting job delivers nothing, and the preview pictures are dropped (the canvas
    /// shows the current image again).
    pub fn cancel_live_preview(&self) {
        self.inner.change(|state| {
            state.end_preview(true);
            ((), true)
        });
    }

    /// Turns the before/after comparison on or off: with it on, [`Session::displayed_preview_image`] is the image as it is.
    pub fn set_shows_before(&self, shows_before: bool) {
        self.inner.change(|state| {
            let changed = state.shows_before != shows_before;
            state.shows_before = shows_before;
            ((), changed)
        });
    }

    /// The processed picture of the live preview (shrunk like the preview); `None` without a preview.
    pub fn preview_after_image(&self) -> Option<Arc<ImageBuffer>> {
        lock(&self.inner.state).preview.after.clone()
    }

    /// The current image shrunk like the preview: the "before" of the comparison. Shared between the previews of one image
    /// and size, so it is made once.
    pub fn preview_before_image(&self) -> Option<Arc<ImageBuffer>> {
        lock(&self.inner.state).preview.before.clone()
    }

    /// The picture the canvas shows while a preview is on: the "before" while the comparison is toggled to it, else the
    /// "after".
    pub fn displayed_preview_image(&self) -> Option<Arc<ImageBuffer>> {
        let state = lock(&self.inner.state);
        if state.shows_before {
            state.preview.before.clone()
        } else {
            state.preview.after.clone()
        }
    }

    /// The full-resolution region picture of a region preview and where it lies in the image.
    pub fn preview_region_image(&self) -> Option<(PreviewRegion, Arc<ImageBuffer>)> {
        lock(&self.inner.state)
            .preview
            .region
            .as_ref()
            .map(|frame| (frame.region, frame.image.clone()))
    }
}

struct PreviewJob {
    generation: u64,
    token: u64,
    image: Arc<ImageBuffer>,
    cached: Option<Arc<ImageBuffer>>,
    cancel: Arc<CancelToken>,
    /// The request's mask with the painted layer of the open image attached when it needs one.
    mask: StepMask,
}

enum Delivery {
    /// The shrunk copy (`source`) and the module's result on it.
    Frame {
        source: Arc<ImageBuffer>,
        processed: Arc<ImageBuffer>,
        is_approximate: bool,
    },
    Region(PreviewRegion, Arc<ImageBuffer>),
    /// The module (or the preparation) failed; `source` is there when the shrunk copy was made.
    Failed {
        source: Option<Arc<ImageBuffer>>,
        message: String,
    },
}

fn run_preview(inner: &Inner, job: PreviewJob, request: &PreviewRequest) {
    if job
        .cancel
        .wait_cancelled_for(inner.options.preview_debounce)
    {
        return;
    }
    let Some(module) = inner.registry.module(&request.module_id) else {
        return;
    };
    let delivery = match request.region {
        Some(region) if module.previews_full_resolution_region() => {
            match preview_region(module, &request.parameters, &job.image, region, &job.cancel) {
                Ok(image) => Delivery::Region(region, Arc::new(image)),
                Err(RegionPreviewError::Cancelled) => return,
                Err(error) => Delivery::Failed {
                    source: None,
                    message: error.to_string(),
                },
            }
        }
        _ => match preview_shrunk(module, request, &job) {
            Some(delivery) => delivery,
            None => return,
        },
    };
    if job.cancel.is_cancelled() {
        return;
    }
    inner.change(|state| {
        // Stale: a newer request or the end of the preview came first, or the image changed under the job.
        if state.preview.generation != job.generation || state.current_token() != Some(job.token) {
            return ((), false);
        }
        match delivery {
            Delivery::Frame {
                source,
                processed,
                is_approximate,
            } => {
                state.preview_source = Some(PreviewSource {
                    token: job.token,
                    max_dimension: request.max_dimension,
                    image: source.clone(),
                });
                state.preview.before = Some(source);
                state.preview.after = Some(processed);
                state.preview.region = None;
                state.preview.is_approximate = is_approximate;
                state.preview.status = PreviewStatus::Ready;
                state.preview.error = None;
                state.preview.revision += 1;
            }
            Delivery::Region(region, image) => {
                state.preview.region = Some(RegionFrame { region, image });
                state.preview.is_approximate = false;
                state.preview.status = PreviewStatus::Ready;
                state.preview.error = None;
                state.preview.revision += 1;
            }
            Delivery::Failed { source, message } => {
                if let Some(source) = source {
                    state.preview_source = Some(PreviewSource {
                        token: job.token,
                        max_dimension: request.max_dimension,
                        image: source.clone(),
                    });
                    state.preview.before = Some(source);
                }
                state.preview.status = PreviewStatus::Failed;
                state.preview.error = Some(message);
            }
        }
        ((), true)
    });
}

/// The module run on the shrunk copy of the image, its pixel lengths scaled to the copy; `None` when cancelled meanwhile.
fn preview_shrunk(
    module: &dyn ProcessingModule,
    request: &PreviewRequest,
    job: &PreviewJob,
) -> Option<Delivery> {
    let source = match &job.cached {
        Some(source) => source.clone(),
        None => match job.image.downsampled(request.max_dimension) {
            Ok(source) => Arc::new(source),
            Err(error) => {
                return Some(Delivery::Failed {
                    source: None,
                    message: error.to_string(),
                });
            }
        },
    };
    if job.cancel.is_cancelled() {
        return None;
    }
    // Pixel parameters are lengths in the full-size image; the source is smaller, so scale them to match.
    let factor = source.width() as f64 / job.image.width() as f64;
    let is_approximate = request
        .parameters
        .has_pixels_below_lower_bound(module.parameters(), factor);
    // A second image of the same size shrinks like this one; one of another size stays as it is, so the module still sees that
    // the sizes differ (two different sizes can shrink to the same one).
    let scaled = request
        .parameters
        .scaling_pixels(module.parameters(), factor)
        .mapping_images(|other| {
            if other.width() == job.image.width() && other.height() == job.image.height() {
                other
                    .downsampled(request.max_dimension)
                    .unwrap_or_else(|_| other.clone())
            } else {
                other.clone()
            }
        });
    match module.apply_with_mask(&source, &scaled, &job.mask, factor) {
        Ok(processed) => Some(Delivery::Frame {
            source,
            processed: Arc::new(processed),
            is_approximate,
        }),
        Err(error) => Some(Delivery::Failed {
            source: Some(source),
            message: error.to_string(),
        }),
    }
}
