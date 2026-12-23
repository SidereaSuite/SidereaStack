//! The plate solve of the stack's reference frame (SIDEREA-259, SIDEREA-115; Swift: `FieldSolveModel`): what the "Image content" panel
//! shows and the preview's "Show Objects" draws. The solving itself (the star list, the stored answer, the solver, what is stored) is
//! `stack_stacking::ReferenceSolver`; this decides *when* (the reference frame is measured and the analysis is done, or the person
//! asked), runs it on a thread of its own, one solve at a time, and keeps the state for the window.
//!
//! Solves only the current reference frame. When the reference, its star list or the project changes, the running solve is cancelled and
//! the new frame is looked up in the stored answers or solved; a frame that was tried is never tried again by itself (a failure is stored
//! too), only "Try Again" does. The hints the person types are passed with that retry and stored with the answer.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use stack_astrometry::{
    AstrometryCatalogs, ConstellationCatalog, LabelMetrics, OverlayRect, PlateSolver, SkyOverlay,
    SolveOptions, label_placer,
    overlay::{Shape, ViewTransform},
};
use stack_core::ImageMetadata;
use stack_core::l10n::language;
use stack_stacking::{
    CancellationFlag, PlateSolveOutcome, PlateSolveStore, ReferenceSolver, SolveFailureRecord,
    SolveRequest, SolveUserHints, SolvedField, StackingError, StarMark,
};

use crate::l10n::{tr, trf};

/// What the Analyze step knows when it asks the field to look at the reference frame again.
#[derive(Debug, Clone)]
pub struct FieldInput {
    /// The project folder, which also keeps the answer.
    pub project: PathBuf,
    /// The folder of the stored measurements, where the solutions are kept next to them.
    pub analysis_folder: PathBuf,
    /// The frame the stack aligns onto.
    pub reference: Option<PathBuf>,
    /// Its stars, size and header; `None` while it has no measurement or the measurement found no stars.
    pub measured: Option<Measured>,
    /// The analysis still measures, so the automatic reference may move to another frame.
    pub analyzing: bool,
    /// The project's setting names this frame as the reference.
    pub reference_is_chosen: bool,
    /// The stack queue stacks this project: the window asks again when it is through.
    pub blocked_by_queue: bool,
}

#[derive(Debug, Clone)]
pub struct Measured {
    pub stars: Vec<StarMark>,
    pub width: usize,
    pub height: usize,
    pub metadata: ImageMetadata,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Idle {
    NoReference,
    NotMeasured,
    /// The analysis is still measuring, so the automatic reference may still change.
    WaitingForAnalysis,
    NoProject,
}

#[derive(Clone)]
enum Phase {
    Idle(Idle),
    Solving(f64),
    Solved(Arc<SolvedField>),
    Failed(SolveFailureRecord),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Key {
    url: PathBuf,
    star_identity: String,
    project: PathBuf,
}

struct Inner {
    key: Option<Key>,
    request: Option<SolveRequest>,
    analysis_folder: PathBuf,
    phase: Phase,
    reference: Option<PathBuf>,
    generation: u64,
    cancel: Option<CancellationFlag>,
    focal_length: Option<f64>,
    pixel_size: Option<f64>,
}

struct Catalogs {
    all: AstrometryCatalogs,
    constellations: Option<ConstellationCatalog>,
}

pub type FieldSink = Arc<dyn Fn() + Send + Sync>;

pub struct FieldState {
    inner: Mutex<Inner>,
    catalog_directory: Option<PathBuf>,
    catalogs: Mutex<Option<Arc<Catalogs>>>,
    /// One solve at a time: a cancelled one ends within a few milliseconds, then the next starts.
    gate: Mutex<()>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl FieldState {
    pub fn new(catalog_directory: Option<PathBuf>) -> FieldState {
        FieldState {
            inner: Mutex::new(Inner {
                key: None,
                request: None,
                analysis_folder: PathBuf::new(),
                phase: Phase::Idle(Idle::NoReference),
                reference: None,
                generation: 0,
                cancel: None,
                focal_length: None,
                pixel_size: None,
            }),
            catalog_directory,
            catalogs: Mutex::new(None),
            gate: Mutex::new(()),
        }
    }

    /// The catalogs, read once (a few megabytes).
    fn catalogs(&self) -> Result<Arc<Catalogs>, String> {
        let mut held = lock(&self.catalogs);
        if let Some(catalogs) = held.as_ref() {
            return Ok(Arc::clone(catalogs));
        }
        let directory = self
            .catalog_directory
            .as_ref()
            .ok_or_else(|| "no catalogs".to_string())?;
        let all = AstrometryCatalogs::load_dir(directory).map_err(|error| error.to_string())?;
        let constellations = ConstellationCatalog::load_dir(directory).ok();
        let catalogs = Arc::new(Catalogs {
            all,
            constellations,
        });
        *held = Some(Arc::clone(&catalogs));
        Ok(catalogs)
    }

    /// Drops everything of the open project (another project is opened).
    pub fn reset(&self) {
        let mut inner = lock(&self.inner);
        inner.generation += 1;
        if let Some(cancel) = inner.cancel.take() {
            cancel.cancel();
        }
        inner.key = None;
        inner.request = None;
        inner.reference = None;
        inner.phase = Phase::Idle(Idle::NoReference);
    }

    fn set_idle(&self, reason: Idle) {
        let mut inner = lock(&self.inner);
        if inner.key.is_some() || inner.reference.is_some() || inner.cancel.is_some() {
            inner.generation += 1;
            if let Some(cancel) = inner.cancel.take() {
                cancel.cancel();
            }
            inner.key = None;
            inner.request = None;
            inner.reference = None;
        }
        inner.phase = Phase::Idle(reason);
    }

    /// Called whenever the reference frame, the measurements or the project may have changed. Cheap when nothing did: the work is only
    /// started for a (frame, star list, project) combination that has not been looked at yet.
    pub fn refresh(self: &Arc<Self>, input: &FieldInput, changed: &FieldSink) {
        if input.blocked_by_queue {
            return;
        }
        let Some(url) = input.reference.clone() else {
            return self.set_idle(Idle::NoReference);
        };
        let Some(measured) = input
            .measured
            .as_ref()
            .filter(|measured| !measured.stars.is_empty())
        else {
            return self.set_idle(Idle::NotMeasured);
        };
        // While the analysis still measures, the automatic reference may move to another frame; solving each would waste the time.
        if input.analyzing && !input.reference_is_chosen {
            return self.set_idle(Idle::WaitingForAnalysis);
        }
        let key = Key {
            url: url.clone(),
            star_identity: PlateSolveStore::star_identity(&measured.stars),
            project: input.project.clone(),
        };
        {
            let mut inner = lock(&self.inner);
            if inner.key.as_ref() == Some(&key) {
                return;
            }
            inner.key = Some(key);
            inner.analysis_folder = input.analysis_folder.clone();
            inner.request = Some(SolveRequest::new(
                url,
                measured.stars.clone(),
                measured.width,
                measured.height,
                measured.metadata.clone(),
            ));
        }
        self.start(None, false, changed);
    }

    /// "Try Again", with the hints typed in the panel (none: the file's own values).
    pub fn retry(
        self: &Arc<Self>,
        focal_length: Option<f64>,
        pixel_size: Option<f64>,
        changed: &FieldSink,
    ) {
        if lock(&self.inner).key.is_none() {
            return;
        }
        let hints = SolveUserHints {
            focal_length_millimeters: focal_length,
            pixel_size_microns: pixel_size,
        }
        .normalized();
        self.start(hints, true, changed);
    }

    /// "Cancel" while a solve runs.
    pub fn cancel(&self) {
        let inner = lock(&self.inner);
        if matches!(inner.phase, Phase::Solving(_))
            && let Some(cancel) = &inner.cancel
        {
            cancel.cancel();
        }
    }

    fn start(
        self: &Arc<Self>,
        user_hints: Option<SolveUserHints>,
        retry: bool,
        changed: &FieldSink,
    ) {
        let (request, folder, flag, generation) = {
            let mut inner = lock(&self.inner);
            let Some(mut request) = inner.request.clone() else {
                return;
            };
            if let Some(previous) = inner.cancel.take() {
                previous.cancel();
            }
            request.user_hints = user_hints;
            request.retry = retry;
            inner.generation += 1;
            let flag = CancellationFlag::new();
            inner.cancel = Some(flag.clone());
            inner.reference = Some(request.path.clone());
            inner.phase = Phase::Solving(0.0);
            (
                request,
                inner.analysis_folder.clone(),
                flag,
                inner.generation,
            )
        };
        changed();
        let state = Arc::clone(self);
        let changed = Arc::clone(changed);
        std::thread::spawn(move || {
            let _one_at_a_time = lock(&state.gate);
            let phase = state.perform(&request, &folder, &flag, generation, &changed);
            let mut inner = lock(&state.inner);
            // A newer solve (another frame, a project change) has taken over: this one's result is of no interest.
            if inner.generation != generation {
                return;
            }
            inner.cancel = None;
            if let Phase::Solved(_) | Phase::Failed(_) = &phase {
                // The answer's own hints fill the fields of the panel.
            }
            inner.phase = phase;
            drop(inner);
            changed();
        });
    }

    fn perform(
        &self,
        request: &SolveRequest,
        folder: &Path,
        cancel: &CancellationFlag,
        generation: u64,
        changed: &FieldSink,
    ) -> Phase {
        if cancel.is_cancelled() {
            return Phase::Failed(SolveFailureRecord::new("cancelled"));
        }
        let catalogs = match self.catalogs() {
            Ok(catalogs) => catalogs,
            Err(_) => return Phase::Failed(SolveFailureRecord::new("error")),
        };
        let solver = ReferenceSolver::with_solver(
            PlateSolveStore::new(folder),
            Arc::new(PlateSolver::from_catalogs(&catalogs.all)),
            SolveOptions::default(),
        );
        // The solver reports many times a second: the window hears of about a hundred steps in all.
        let last = Mutex::new(-1.0_f64);
        let progress = |value: f64| {
            let mut last = lock(&last);
            if value - *last < 0.01 && value < 1.0 {
                return;
            }
            *last = value;
            drop(last);
            let mut inner = lock(&self.inner);
            if inner.generation == generation
                && let Phase::Solving(shown) = inner.phase
                && value > shown
            {
                inner.phase = Phase::Solving(value);
                drop(inner);
                changed();
            }
        };
        match solver.solve(request, cancel, &progress) {
            Ok(answer) => {
                {
                    let mut inner = lock(&self.inner);
                    if inner.generation == generation {
                        inner.focal_length = answer
                            .user_hints
                            .and_then(|hints| hints.focal_length_millimeters);
                        inner.pixel_size =
                            answer.user_hints.and_then(|hints| hints.pixel_size_microns);
                    }
                }
                match answer.outcome {
                    PlateSolveOutcome::Solved(plate) => Phase::Solved(Arc::new(SolvedField::new(
                        plate,
                        request.width,
                        request.height,
                        &catalogs.all,
                        catalogs.constellations.as_ref(),
                        language().code(),
                    ))),
                    PlateSolveOutcome::Failed(failure) => Phase::Failed(failure),
                }
            }
            // Stopped by the person ("Cancel"); a cancelled solve is not stored, so the next try starts fresh.
            Err(StackingError::Cancelled) => Phase::Failed(SolveFailureRecord::new("cancelled")),
            Err(_) => Phase::Failed(SolveFailureRecord::new("error")),
        }
    }

    /// The solved field, for the labels of the preview.
    fn solved(&self) -> Option<Arc<SolvedField>> {
        match &lock(&self.inner).phase {
            Phase::Solved(field) => Some(Arc::clone(field)),
            _ => None,
        }
    }

    // MARK: Answers for the window

    pub fn dto(&self) -> FieldDto {
        let inner = lock(&self.inner);
        let reference_name = inner.reference.as_ref().and_then(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
        });
        let mut dto = FieldDto {
            state: "idle",
            idle: None,
            fraction: 0.0,
            reference: inner
                .reference
                .as_ref()
                .map(|path| path.to_string_lossy().into_owned()),
            reference_name,
            failure: None,
            focal_length: inner.focal_length,
            pixel_size: inner.pixel_size,
            solved: None,
        };
        match &inner.phase {
            Phase::Idle(reason) => {
                dto.idle = Some(match reason {
                    Idle::NoReference => "noReference",
                    Idle::NotMeasured => "notMeasured",
                    Idle::WaitingForAnalysis => "waitingForAnalysis",
                    Idle::NoProject => "noProject",
                });
            }
            Phase::Solving(fraction) => {
                dto.state = "solving";
                dto.fraction = *fraction;
            }
            Phase::Solved(field) => {
                dto.state = "solved";
                dto.solved = Some(SolvedDto::of(field));
            }
            Phase::Failed(failure) => {
                dto.state = "failed";
                dto.failure = Some(FailureDto {
                    cancelled: failure.reason == "cancelled",
                    message: failure.message(),
                    hint: failure.hint(),
                });
            }
        }
        dto
    }

    /// Where the labels of the objects go for an image drawn `scale` times as large as its pixels in a view of `width` x `height`
    /// points. The emphasised marker always gets a place first.
    pub fn labels(
        &self,
        scale: f64,
        width: f64,
        height: f64,
        highlighted: Option<&str>,
    ) -> Vec<PlacedDto> {
        let Some(field) = self.solved() else {
            return Vec::new();
        };
        if !scale.is_finite() || !width.is_finite() || scale <= 0.0 || width <= 0.0 {
            return Vec::new();
        }
        let overlay: &SkyOverlay = &field.overlay;
        let metrics = LabelMetrics::new(6.4, 17.0, 4.0);
        let mut requests = overlay.label_requests(ViewTransform::new(scale), metrics, 4.0);
        if let Some(highlighted) = highlighted
            && let Some(request) = requests
                .iter_mut()
                .find(|request| request.id == highlighted)
        {
            request.priority = f64::INFINITY;
        }
        let placed = label_placer::place(
            &requests,
            OverlayRect::new(0.0, 0.0, width, height),
            3.0,
            1.0,
            60,
        );
        placed
            .into_iter()
            .filter_map(|label| {
                let text = if let Some(star) = label.id.strip_prefix("star:") {
                    overlay.stars.iter().find(|s| s.id == star)?.label.clone()
                } else {
                    overlay
                        .objects
                        .iter()
                        .find(|o| o.id == label.id)?
                        .label
                        .clone()
                };
                Some(PlacedDto {
                    id: label.id,
                    text,
                    x: label.rect.x,
                    y: label.rect.y,
                    width: label.rect.width,
                    height: label.rect.height,
                })
            })
            .collect()
    }

    /// Where a marker is, as a fraction of the image (the loupe moves there).
    pub fn position_of(&self, id: &str) -> Option<(f64, f64)> {
        let field = self.solved()?;
        let (x, y) = field.overlay.position_of_marker(id)?;
        Some((
            (x + 0.5) / field.width as f64,
            (y + 0.5) / field.height as f64,
        ))
    }
}

// MARK: Data for the window

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FailureDto {
    pub cancelled: bool,
    pub message: String,
    pub hint: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FieldDto {
    /// "idle", "solving", "solved" or "failed".
    pub state: &'static str,
    pub idle: Option<&'static str>,
    pub fraction: f64,
    pub reference: Option<String>,
    pub reference_name: Option<String>,
    pub failure: Option<FailureDto>,
    pub focal_length: Option<f64>,
    pub pixel_size: Option<f64>,
    pub solved: Option<SolvedDto>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ContentRowDto {
    pub id: String,
    pub title: String,
    pub details: String,
    pub spoken: String,
    pub is_star: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ObjectDto {
    pub id: String,
    /// "ellipse" or "cross".
    pub shape: &'static str,
    pub x: f64,
    pub y: f64,
    pub semi_major: f64,
    pub semi_minor: f64,
    pub angle: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StarDto {
    pub id: String,
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SolvedDto {
    pub width: usize,
    pub height: usize,
    pub center: String,
    pub constellation: Option<String>,
    pub field_size: String,
    pub rotation: String,
    pub pixel_scale: String,
    pub solution: String,
    pub rows: Vec<ContentRowDto>,
    pub objects: Vec<ObjectDto>,
    pub stars: Vec<StarDto>,
}

impl SolvedDto {
    fn of(field: &SolvedField) -> SolvedDto {
        let content = &field.content;
        let rms = format!("{:.1}", field.plate.rms_arcsec);
        SolvedDto {
            width: field.width,
            height: field.height,
            center: content.center_text.clone(),
            constellation: content.constellation_text.clone(),
            field_size: content.field_size_text.clone(),
            rotation: [
                Some(content.rotation_text.clone()),
                content.mirrored_text.clone(),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · "),
            pixel_scale: content.pixel_scale_text.clone(),
            solution: trf(
                "%lld of %lld stars matched, %@″ rms",
                &[&field.plate.matched_stars, &field.plate.used_stars, &rms],
            ),
            rows: content
                .rows
                .iter()
                .map(|row| ContentRowDto {
                    id: row.id.clone(),
                    title: row.title.clone(),
                    details: [
                        Some(row.type_text.clone()),
                        row.magnitude_text.clone(),
                        row.size_text.clone(),
                    ]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(" · "),
                    spoken: row.spoken_text(),
                    is_star: row.is_star,
                })
                .collect(),
            objects: field
                .overlay
                .objects
                .iter()
                .map(|object| ObjectDto {
                    id: object.id.clone(),
                    shape: match object.shape {
                        Shape::Ellipse => "ellipse",
                        Shape::Cross => "cross",
                    },
                    x: object.x,
                    y: object.y,
                    semi_major: object.semi_major,
                    semi_minor: object.semi_minor,
                    angle: object.angle,
                })
                .collect(),
            stars: field
                .overlay
                .stars
                .iter()
                .map(|star| StarDto {
                    id: format!("star:{}", star.id),
                    x: star.x,
                    y: star.y,
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlacedDto {
    pub id: String,
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// "Objects can not be shown" reasons, for the tooltip of the switch.
pub fn unavailable_reason(dto: &FieldDto) -> Option<String> {
    match dto.state {
        "solved" => None,
        "solving" => Some(tr("The reference frame is being solved.")),
        "failed" => Some(tr(
            "The reference frame could not be solved. The Image content panel says why.",
        )),
        _ => Some(tr(
            "The reference frame has not been solved yet. That happens once it has been measured.",
        )),
    }
}
