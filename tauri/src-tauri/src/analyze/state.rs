//! What the Analyze step needs of the app, in one place (SIDEREA-259): the stored measurements of the lights, the analysis that fills the
//! gaps on a thread of its own, the table and the chart, the edits the step makes (leave frames out, keep them, choose the reference) and
//! the reference frame's plate solve. No Tauri types: the commands call these functions, the tests call them on temp folders.
//!
//! One `FrameAnalyzer` per project folder does the measuring, and the Stack step's run gets the very same analyzer (`analyzer()`), so a
//! stack that finds a light being measured waits for it instead of measuring it twice. The analysis and a stack run exclude each other
//! (`Activity`), like `StackingModel.isRunning` and `AnalysisModel.isRunning` do in the Swift app; the stack queue works beside them but
//! the analysis does not start while it stacks this project (SIDEREA-157).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use stack_core::BayerPattern;
use stack_stacking::frame_table::FrameTile;
use stack_stacking::{
    AnalysisMetric, CancellationFlag, FrameAnalysisOutcome, FrameAnalysisStore, FrameAnalyzer,
    FrameGroup, FrameMetrics, FrameProject, FrameTableInputs, PreviewStretchGroups,
    PreviewStretchLight, ProjectFolder, ReferenceBlocker, RunProgress, StarMark,
};

use super::access::{ProjectAccess, change, read};
use super::chart::{self, ChartDto, ChartRequest};
use super::field::{FieldDto, FieldInput, FieldSink, FieldState, Measured, PlacedDto};
use super::preview::{AnalyzePreviews, StretchChoice};
use super::table::{AnalyzeRequest, RowDto, TableCache, TableDto, blocker_text};
use crate::frames::preview::{LoupeRequest, Picture};
use crate::frames::store::ProjectStore;
use crate::l10n::tr;
use crate::stack::activity::{Activity, Job};
use crate::workspace::{WorkspaceError, WorkspaceResult};

/// How long a stopped analysis waits for the lights already being measured, in steps of 50 ms (one minute).
const MEASURING_PATIENCE: usize = 1200;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn no_project() -> WorkspaceError {
    WorkspaceError(tr("No project is open."))
}

// MARK: Events

/// What the window hears while the analysis works on its own.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum AnalyzeEvent {
    /// How far the measuring is (also when it starts and ends).
    Progress {
        running: bool,
        done: usize,
        total: usize,
    },
    /// Measurements arrived: the table and the chart ask again.
    Changed,
    /// The analysis has measured every light that waited; the window announces it.
    Finished,
    /// The reference frame's plate solve moved on.
    Field,
}

pub type Sink = Arc<dyn Fn(AnalyzeEvent) + Send + Sync>;

// MARK: What the last stack run knows

/// What the last stack run left in the table's columns: the frames it skipped, the stars its alignment counted and the mosaic tile of each
/// light. The Stack step (its run, SIDEREA-259 part B) owns these; the Analyze step only shows them.
#[derive(Debug, Clone, Default)]
pub struct RunNotes {
    pub skipped: BTreeMap<PathBuf, String>,
    pub aligned_stars: BTreeMap<PathBuf, usize>,
    pub tiles: BTreeMap<PathBuf, FrameTile>,
}

/// Gives the table the notes of the last run; asked for at every rebuild of the table.
pub type NotesSource = Arc<dyn Fn() -> RunNotes + Send + Sync>;

// MARK: Outcomes

#[derive(Default)]
struct Outcomes {
    lights: Vec<PathBuf>,
    metrics: BTreeMap<PathBuf, FrameMetrics>,
    failures: BTreeMap<PathBuf, String>,
    /// Counts the changes, so the table knows when to ask again.
    version: u64,
}

impl Outcomes {
    fn has(&self, path: &Path) -> bool {
        self.metrics.contains_key(path) || self.failures.contains_key(path)
    }

    fn insert(&mut self, path: &Path, outcome: &FrameAnalysisOutcome) {
        match outcome {
            FrameAnalysisOutcome::Measured(measurement) => {
                self.failures.remove(path);
                self.metrics.insert(path.to_path_buf(), measurement.metrics);
            }
            FrameAnalysisOutcome::Failed(reason) => {
                self.metrics.remove(path);
                self.failures.insert(path.to_path_buf(), reason.clone());
            }
        }
    }

    /// Keeps only the entries of `lights` and notes them as the lights of the outcomes.
    fn prune(&mut self, lights: Vec<PathBuf>) {
        let keep: BTreeSet<&PathBuf> = lights.iter().collect();
        self.metrics.retain(|path, _| keep.contains(path));
        self.failures.retain(|path, _| keep.contains(path));
        self.lights = lights;
        self.version += 1;
    }
}

#[derive(Default)]
struct Run {
    /// A thread measures (it may be winding down after "Stop").
    running: bool,
    /// The person stopped the analysis: the step no longer measures missing lights on its own until it is resumed or another project is
    /// attached.
    stopped: bool,
    done: usize,
    total: usize,
    cancel: Option<CancellationFlag>,
    /// A request came in while the thread was busy; it runs once more when the thread ends, so lights added meanwhile are not lost.
    rerun: bool,
}

/// The first light of the kind of every light (`PreviewStretchGroups`), whose stretch the lights of that kind share.
struct StretchGroups {
    lights: Vec<PathBuf>,
    reference_of: HashMap<PathBuf, PathBuf>,
}

#[derive(Default)]
struct Inner {
    folder: Option<PathBuf>,
    bayer: Option<BayerPattern>,
    analyzer: Option<FrameAnalyzer>,
    outcomes: Outcomes,
    run: Run,
    table: Option<TableCache>,
    groups: Option<StretchGroups>,
    /// Counts the projects and Bayer overrides the state has been attached to, so a measurement that outlives them drops its result.
    generation: u64,
}

/// What the Analyze step reads of the store at the start of every answer.
struct Basis {
    folder: PathBuf,
    bayer: Option<BayerPattern>,
    lights: Vec<PathBuf>,
}

impl Basis {
    fn of(store: &ProjectStore) -> Basis {
        let project = store.project();
        Basis {
            folder: store.folder().url.clone(),
            bayer: project.stack_settings.bayer_override,
            lights: project.session[FrameGroup::Lights]
                .iter()
                .map(|frame| frame.url.clone())
                .collect(),
        }
    }
}

/// Makes the analyzer of a project's store of measurements.
pub type AnalyzerFactory = Arc<dyn Fn(FrameAnalysisStore) -> FrameAnalyzer + Send + Sync>;

pub struct AnalyzeState {
    access: Arc<dyn ProjectAccess>,
    factory: AnalyzerFactory,
    activity: Activity,
    inner: Mutex<Inner>,
    previews: AnalyzePreviews,
    field: Arc<FieldState>,
    notes: Mutex<Option<NotesSource>>,
    notes_revision: AtomicU64,
}

// MARK: Answers

/// The bar of the step: the counts, the progress of the measuring and who runs instead.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StatusDto {
    pub open: bool,
    pub name: String,
    pub has_lights: bool,
    /// Counts the changes of the project; the window asks again when it moves.
    pub revision: u64,
    pub analyzing: bool,
    pub stopped: bool,
    pub done: usize,
    pub total: usize,
    pub fraction: f64,
    /// "stack" or "queue" while that keeps the analysis from measuring.
    pub blocked_by: Option<&'static str>,
    /// The frame the stack aligns onto and who chose it.
    pub reference: Option<String>,
    pub reference_manual: bool,
    /// How many lights have no measurement yet.
    pub unmeasured: usize,
    /// The first light of the kind of each light in the table, by file, for the preview's shared stretch.
    pub stretch_references: HashMap<String, String>,
}

/// The menu of the selected lights.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MenuDto {
    /// Every selected frame is left out already: the item takes them back.
    pub excludes_all: bool,
    /// The marked lights among the selection ("Keep Anyway") and the kept ones ("Remove Keep"); an item appears only where it acts.
    pub keep: Vec<String>,
    pub unkeep: Vec<String>,
    /// "Use as Reference" for one frame, with the reason it is off.
    pub use_as_reference: Option<ReferenceItem>,
    /// The user's choice is in effect: "Automatic Reference".
    pub automatic_reference: bool,
    pub existing: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceItem {
    pub enabled: bool,
    pub reason: String,
}

/// What a frame's stars look like in the preview: circles at positions of the frame, with their FWHM.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StarsDto {
    pub width: usize,
    pub height: usize,
    /// x, y, FWHM of each star, in pixels of the frame.
    pub stars: Vec<[f64; 3]>,
}

/// What the edits of the step answer.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Edited {
    pub changed: usize,
}

impl AnalyzeState {
    pub fn new(
        access: Arc<dyn ProjectAccess>,
        activity: Activity,
        catalog_directory: Option<PathBuf>,
    ) -> AnalyzeState {
        AnalyzeState {
            access,
            factory: Arc::new(FrameAnalyzer::new),
            activity,
            inner: Mutex::new(Inner::default()),
            previews: AnalyzePreviews::default(),
            field: Arc::new(FieldState::new(catalog_directory)),
            notes: Mutex::new(None),
            notes_revision: AtomicU64::new(0),
        }
    }

    /// A state whose analyzers measure another way (the tests count and gate the measurements).
    pub fn with_analyzer_factory(mut self, factory: AnalyzerFactory) -> AnalyzeState {
        self.factory = factory;
        self
    }

    pub fn previews(&self) -> &AnalyzePreviews {
        &self.previews
    }

    /// Where the Stack step's run provides what it left in the table (`RunNotes`).
    pub fn set_notes_source(&self, source: NotesSource) {
        *lock(&self.notes) = Some(source);
        self.notes_changed();
    }

    /// The Stack step's run ended or started: the table reads the notes again.
    pub fn notes_changed(&self) {
        self.notes_revision.fetch_add(1, Ordering::SeqCst);
    }

    /// The analyzer of the open project, which the Stack step's run measures with as well so nothing is measured twice.
    pub fn analyzer(&self) -> Option<FrameAnalyzer> {
        lock(&self.inner).analyzer.clone()
    }

    /// Whether the measuring runs now.
    pub fn is_analyzing(&self) -> bool {
        let inner = lock(&self.inner);
        inner.run.running && !inner.run.stopped
    }

    /// The measurements of the lights as the stack's run reads them: the same numbers the table shows.
    pub fn metrics(&self) -> BTreeMap<PathBuf, FrameMetrics> {
        lock(&self.inner).outcomes.metrics.clone()
    }

    // MARK: Attaching

    /// Makes the state follow the project of the store: another folder or another Bayer override is another set of measurements; the
    /// lights that came or went are read from the store of measurements.
    fn attach(&self, inner: &mut Inner, basis: &Basis) {
        let same_folder = inner.folder.as_ref() == Some(&basis.folder);
        if !same_folder || inner.bayer != basis.bayer || inner.analyzer.is_none() {
            inner.generation += 1;
            if let Some(cancel) = inner.run.cancel.take() {
                cancel.cancel();
            }
            inner.run = Run::default();
            inner.analyzer = Some((self.factory)(ProjectFolder::new(&basis.folder).analysis()));
            inner.outcomes = Outcomes::default();
            inner.table = None;
            inner.groups = None;
            if !same_folder {
                self.previews.clear();
            }
            self.field.reset();
            inner.folder = Some(basis.folder.clone());
            inner.bayer = basis.bayer;
        }
        if inner.outcomes.lights != basis.lights {
            let known: BTreeSet<&PathBuf> = inner.outcomes.lights.iter().collect();
            let new: Vec<PathBuf> = basis
                .lights
                .iter()
                .filter(|light| !known.contains(light))
                .cloned()
                .collect();
            let stored = inner
                .analyzer
                .as_ref()
                .map(|analyzer| analyzer.store().outcomes(&new, basis.bayer))
                .unwrap_or_default();
            for (path, outcome) in &stored {
                inner.outcomes.insert(path, outcome);
            }
            inner.outcomes.prune(basis.lights.clone());
        }
    }

    /// Runs `work` with the store and the attached state, locked in that order.
    fn view<T>(&self, work: impl FnOnce(&ProjectStore, &mut Inner) -> T) -> WorkspaceResult<T> {
        read(&*self.access, |store| {
            let basis = Basis::of(store);
            let mut inner = lock(&self.inner);
            self.attach(&mut inner, &basis);
            work(store, &mut inner)
        })
        .ok_or_else(no_project)
    }

    // MARK: Status

    pub fn status(&self) -> StatusDto {
        let closed = StatusDto {
            open: false,
            name: String::new(),
            has_lights: false,
            revision: 0,
            analyzing: false,
            stopped: false,
            done: 0,
            total: 0,
            fraction: 0.0,
            blocked_by: None,
            reference: None,
            reference_manual: false,
            unmeasured: 0,
            stretch_references: HashMap::new(),
        };
        self.view(|store, inner| {
            let project = store.project();
            let missing_lights = project.missing_in(FrameGroup::Lights).len();
            let lights = inner.outcomes.lights.len();
            let reference = self
                .table_of(store, inner, &AnalyzeRequest::default())
                .all()
                .iter()
                .find(|row| row.reference_role.is_some())
                .map(|row| {
                    (
                        row.url.to_string_lossy().into_owned(),
                        row.reference_role
                            == Some(stack_stacking::frame_table::ReferenceRole::Manual),
                    )
                });
            let groups = Self::groups_of(project, inner);
            let references: HashMap<String, String> = groups
                .reference_of
                .iter()
                .map(|(light, reference)| {
                    (
                        light.to_string_lossy().into_owned(),
                        reference.to_string_lossy().into_owned(),
                    )
                })
                .collect();
            let unmeasured = inner
                .outcomes
                .lights
                .iter()
                .filter(|light| !inner.outcomes.has(light))
                .count();
            StatusDto {
                open: true,
                name: project.name.clone(),
                has_lights: lights > 0 || missing_lights > 0,
                revision: store
                    .revision()
                    .wrapping_mul(1 << 20)
                    .wrapping_add(self.outcomes_revision(inner)),
                analyzing: inner.run.running && !inner.run.stopped,
                stopped: inner.run.stopped,
                done: inner.run.done,
                total: inner.run.total,
                fraction: RunProgress::share(inner.run.done, inner.run.total),
                blocked_by: self.blocked_by(),
                reference_manual: reference.as_ref().is_some_and(|(_, manual)| *manual),
                reference: reference.map(|(url, _)| url),
                unmeasured,
                stretch_references: references,
            }
        })
        .unwrap_or(closed)
    }

    fn blocked_by(&self) -> Option<&'static str> {
        if self.activity.is_stack_running() {
            Some("stack")
        } else if self.activity.is_queue_working() {
            Some("queue")
        } else {
            None
        }
    }

    fn outcomes_revision(&self, inner: &Inner) -> u64 {
        (inner.outcomes.version & 0xF_FFFF) ^ (self.notes_revision.load(Ordering::SeqCst) << 10)
    }

    fn groups_of<'a>(project: &FrameProject, inner: &'a mut Inner) -> &'a StretchGroups {
        let entries = project.entries_in(FrameGroup::Lights);
        let lights: Vec<PathBuf> = entries.iter().map(|entry| entry.url.clone()).collect();
        if inner
            .groups
            .as_ref()
            .is_none_or(|groups| groups.lights != lights)
        {
            let kinds: Vec<PreviewStretchLight> = entries
                .iter()
                .map(|entry| {
                    PreviewStretchLight::new(
                        entry.filter.as_deref(),
                        entry.exposure_time,
                        entry.gain,
                    )
                })
                .collect();
            let indices = PreviewStretchGroups::reference_indices(&kinds);
            inner.groups = Some(StretchGroups {
                reference_of: entries
                    .iter()
                    .zip(&indices)
                    .map(|(entry, index)| (entry.url.clone(), entries[*index].url.clone()))
                    .collect(),
                lights,
            });
        }
        inner.groups.as_ref().expect("the groups were just made")
    }

    // MARK: Table

    fn table_inputs(&self, store: &ProjectStore, inner: &Inner) -> FrameTableInputs {
        let project = store.project();
        // The folder is a project's, so the run keeps what it builds (`keeps_built_masters`).
        let warnings = project.warnings_with(project.stack_settings.bayer_override, true);
        let mut inputs = FrameTableInputs::with_warnings(&warnings);
        inputs.failures = inner.outcomes.failures.clone();
        let mut inputs = inputs.with_analysis(project, &inner.outcomes.metrics);
        let source = lock(&self.notes).clone();
        if let Some(source) = source {
            let notes = source();
            inputs.skipped = notes.skipped;
            inputs.aligned_stars = notes.aligned_stars;
            inputs.tiles = notes.tiles;
        }
        inputs
    }

    fn table_of<'a>(
        &self,
        store: &ProjectStore,
        inner: &'a mut Inner,
        request: &AnalyzeRequest,
    ) -> &'a TableCache {
        let revision = store.revision();
        let outcomes = self.outcomes_revision(inner);
        if !inner
            .table
            .as_ref()
            .is_some_and(|table| table.is_for(revision, outcomes, request))
        {
            let inputs = self.table_inputs(store, inner);
            inner.table = Some(TableCache::build(
                store.project(),
                &inputs,
                revision,
                outcomes,
                request,
            ));
        }
        inner.table.as_ref().expect("the table was just built")
    }

    pub fn table(&self, request: &AnalyzeRequest) -> WorkspaceResult<TableDto> {
        self.view(|store, inner| self.table_of(store, inner, request).dto())
    }

    pub fn rows(
        &self,
        request: &AnalyzeRequest,
        start: usize,
        end: usize,
    ) -> WorkspaceResult<Vec<RowDto>> {
        self.view(|store, inner| self.table_of(store, inner, request).slice(start, end))
    }

    pub fn urls(&self, request: &AnalyzeRequest) -> WorkspaceResult<Vec<String>> {
        self.view(|store, inner| self.table_of(store, inner, request).urls())
    }

    /// The menu of the selected lights.
    pub fn menu(&self, urls: &[String], request: &AnalyzeRequest) -> WorkspaceResult<MenuDto> {
        let wanted: BTreeSet<PathBuf> = urls.iter().map(PathBuf::from).collect();
        self.view(|store, inner| {
            let table = self.table_of(store, inner, request);
            let project = store.project();
            let selected: Vec<_> = table
                .all()
                .iter()
                .filter(|row| wanted.contains(&row.url))
                .collect();
            let single = (wanted.len() == 1)
                .then(|| selected.first().copied())
                .flatten();
            let paths = |keep: &dyn Fn(&&stack_stacking::FrameTableRow) -> bool| -> Vec<String> {
                selected
                    .iter()
                    .filter(|row| keep(row))
                    .map(|row| row.url.to_string_lossy().into_owned())
                    .collect()
            };
            MenuDto {
                excludes_all: !wanted.is_empty()
                    && wanted.iter().all(|url| project.is_excluded(url)),
                keep: paths(&|row| row.is_marked()),
                unkeep: paths(&|row| row.is_kept),
                use_as_reference: single
                    .filter(|row| {
                        row.reference_role
                            != Some(stack_stacking::frame_table::ReferenceRole::Manual)
                    })
                    .map(|row| {
                        let blocker = ReferenceBlocker::of(row);
                        ReferenceItem {
                            enabled: blocker.is_none(),
                            reason: blocker.map(blocker_text).unwrap_or_default(),
                        }
                    }),
                automatic_reference: table.all().iter().any(|row| {
                    row.reference_role == Some(stack_stacking::frame_table::ReferenceRole::Manual)
                }),
                existing: paths(&|row| row.url.exists()),
            }
        })
    }

    // MARK: Chart

    pub fn chart(
        &self,
        request: &AnalyzeRequest,
        chart_request: &ChartRequest,
    ) -> WorkspaceResult<ChartDto> {
        let (metric, name) = metric_named(&chart_request.metric)?;
        self.view(|store, inner| {
            let table = self.table_of(store, inner, request);
            chart::make(
                table.rows(),
                table.all(),
                metric,
                name,
                chart_request.plot_width,
            )
        })
    }

    /// The frames that lie beyond the limit line on the worse side of the metric and are still in the stack.
    pub fn beyond_limit(
        &self,
        request: &AnalyzeRequest,
        metric: &str,
        limit: f64,
    ) -> WorkspaceResult<Vec<String>> {
        let (metric, _) = metric_named(metric)?;
        self.view(|store, inner| {
            let table = self.table_of(store, inner, request);
            chart::beyond(table.rows(), metric, limit)
                .into_iter()
                .map(|path| path.to_string_lossy().into_owned())
                .collect()
        })
    }

    /// The limit after one step of the handle's keys (`None` removes the line).
    pub fn stepped_limit(
        &self,
        request: &AnalyzeRequest,
        metric: &str,
        current: Option<f64>,
        increase: bool,
    ) -> WorkspaceResult<Option<f64>> {
        let (metric, _) = metric_named(metric)?;
        self.view(|store, inner| {
            let table = self.table_of(store, inner, request);
            chart::stepped(table.rows(), metric, current, increase)
        })
    }

    // MARK: Edits

    /// Leaves frames out of the stack, or takes them back.
    pub fn set_excluded(&self, urls: &[String], excluded: bool) -> WorkspaceResult<Edited> {
        let urls: BTreeSet<PathBuf> = urls.iter().map(PathBuf::from).collect();
        change(&*self.access, |store| {
            store.set_excluded(&urls, excluded);
            Edited {
                changed: urls.len(),
            }
        })
        .ok_or_else(no_project)
    }

    /// Keeps marked frames in the stack anyway, or takes the keep back.
    pub fn set_kept(&self, urls: &[String], kept: bool) -> WorkspaceResult<Edited> {
        let urls: BTreeSet<PathBuf> = urls.iter().map(PathBuf::from).collect();
        change(&*self.access, |store| {
            store.set_kept(&urls, kept);
            Edited {
                changed: urls.len(),
            }
        })
        .ok_or_else(no_project)
    }

    /// Leaves the frames the analysis marks out of the stack; a kept frame stays.
    pub fn exclude_marked(&self, request: &AnalyzeRequest) -> WorkspaceResult<Edited> {
        let marked = self.view(|store, inner| {
            stack_stacking::FrameTable::marked_to_exclude(
                self.table_of(store, inner, request).rows(),
            )
        })?;
        change(&*self.access, |store| {
            store.set_excluded(&marked, true);
            Edited {
                changed: marked.len(),
            }
        })
        .ok_or_else(no_project)
    }

    /// Chooses the frame the stack aligns onto, or none for Automatic (the one setting the Stack step's picker edits as well).
    pub fn set_reference(&self, url: Option<&str>) -> WorkspaceResult<()> {
        let url = url.map(PathBuf::from);
        change(&*self.access, |store| {
            store.update_without_undo(|project| {
                project.stack_settings = project.stack_settings.choosing_reference(url.clone());
            });
        })
        .ok_or_else(no_project)
    }

    // MARK: Stars

    /// The stars the analysis found in a frame, for the circles of the preview; none without a measurement.
    pub fn stars(&self, url: &str) -> WorkspaceResult<StarsDto> {
        let path = PathBuf::from(url);
        self.view(|store, inner| {
            let size = store
                .project()
                .entries_in(FrameGroup::Lights)
                .into_iter()
                .find(|entry| entry.url == path)
                .map_or((0, 0), |entry| (entry.width, entry.height));
            let marks = Self::stars_of(inner, &path);
            StarsDto {
                width: size.0,
                height: size.1,
                stars: marks
                    .iter()
                    .map(|mark| [mark.x, mark.y, f64::from(mark.fwhm)])
                    .collect(),
            }
        })
    }

    fn stars_of(inner: &Inner, path: &Path) -> Vec<StarMark> {
        let Some(analyzer) = inner.analyzer.as_ref() else {
            return Vec::new();
        };
        match analyzer.store().outcome(path, inner.bayer) {
            Some(FrameAnalysisOutcome::Measured(measurement)) => measurement.stars,
            _ => Vec::new(),
        }
    }

    // MARK: Pictures

    fn stretch_choice(&self, url: &Path, shared: bool) -> StretchChoice {
        if !shared {
            return StretchChoice::Own;
        }
        let inner = lock(&self.inner);
        match inner
            .groups
            .as_ref()
            .and_then(|groups| groups.reference_of.get(url))
        {
            Some(reference) if reference != url => StretchChoice::Shared(reference.clone()),
            _ => StretchChoice::Own,
        }
    }

    pub fn preview(&self, url: &str, shared_stretch: bool) -> WorkspaceResult<Picture> {
        let path = PathBuf::from(url);
        let choice = self.stretch_choice(&path, shared_stretch);
        self.previews.preview(&path, &choice)
    }

    pub fn thumbnail(&self, url: &str) -> WorkspaceResult<Arc<Picture>> {
        self.previews.thumbnail(&PathBuf::from(url))
    }

    pub fn loupe(&self, request: &LoupeRequest, shared_stretch: bool) -> WorkspaceResult<Picture> {
        let choice = self.stretch_choice(Path::new(&request.url), shared_stretch);
        self.previews.loupe(request, &choice)
    }

    // MARK: The analysis

    /// Measures the lights that have no valid stored measurement, on a thread of its own. Called when the step opens, when lights come
    /// in and when the stack queue is through; a call while the thread is busy is remembered. Does nothing while the person stopped the
    /// analysis, while a stack runs or while the queue stacks this project.
    pub fn analyze_missing(self: &Arc<Self>, sink: &Sink) {
        let Some(basis) = read(&*self.access, Basis::of) else {
            return;
        };
        let (analyzer, generation, cancel) = {
            let mut inner = lock(&self.inner);
            self.attach(&mut inner, &basis);
            if inner.run.stopped {
                return;
            }
            if inner.run.running {
                inner.run.rerun = true;
                return;
            }
            if self.activity.is_queue_working() {
                return;
            }
            let Some(analyzer) = inner.analyzer.clone() else {
                return;
            };
            let missing = basis.lights.iter().any(|light| !inner.outcomes.has(light));
            // Whether a stored measurement is still valid is only known from the store: the thread reads it. Lights that have an outcome
            // in memory are the common case, so the thread is not started for a project that is complete.
            if !missing {
                return;
            }
            let Ok(guard) = self.activity.begin(Job::Analysis) else {
                return;
            };
            let cancel = CancellationFlag::new();
            inner.run = Run {
                running: true,
                stopped: false,
                done: 0,
                total: 0,
                cancel: Some(cancel.clone()),
                rerun: false,
            };
            let generation = inner.generation;
            let state = Arc::clone(self);
            let sink = Arc::clone(sink);
            let thread_basis = Basis {
                folder: basis.folder.clone(),
                bayer: basis.bayer,
                lights: basis.lights.clone(),
            };
            let thread_analyzer = analyzer.clone();
            let thread_cancel = cancel.clone();
            std::thread::spawn(move || {
                state.measure(
                    &thread_analyzer,
                    &thread_basis,
                    generation,
                    &thread_cancel,
                    &sink,
                );
                drop(guard);
                state.finish_run(generation, &sink);
            });
            (analyzer, generation, cancel)
        };
        let _ = (analyzer, generation, cancel);
        sink(AnalyzeEvent::Progress {
            running: true,
            done: 0,
            total: 0,
        });
    }

    fn measure(
        &self,
        analyzer: &FrameAnalyzer,
        basis: &Basis,
        generation: u64,
        cancel: &CancellationFlag,
        sink: &Sink,
    ) {
        // What the store no longer holds a valid record for is stale in memory too, and is measured again.
        let stored = analyzer.store().outcomes(&basis.lights, basis.bayer);
        let missing: Vec<PathBuf> = {
            let mut seen = BTreeSet::new();
            basis
                .lights
                .iter()
                .filter(|light| !stored.contains_key(*light) && seen.insert((*light).clone()))
                .cloned()
                .collect()
        };
        {
            let mut inner = lock(&self.inner);
            if inner.generation != generation {
                return;
            }
            inner
                .outcomes
                .metrics
                .retain(|path, _| stored.contains_key(path));
            inner
                .outcomes
                .failures
                .retain(|path, _| stored.contains_key(path));
            for (path, outcome) in &stored {
                inner.outcomes.insert(path, outcome);
            }
            inner.outcomes.version += 1;
            inner.run.done = 0;
            inner.run.total = missing.len();
        }
        sink(AnalyzeEvent::Changed);
        if missing.is_empty() {
            return;
        }
        sink(AnalyzeEvent::Progress {
            running: true,
            done: 0,
            total: missing.len(),
        });
        let result = analyzer.analyze(&missing, basis.bayer, cancel, &mut |path, outcome| {
            let progress = {
                let mut inner = lock(&self.inner);
                if inner.generation != generation {
                    return;
                }
                if !inner.outcomes.has(path) || !stored.contains_key(path) {
                    inner.run.done = (inner.run.done + 1).min(inner.run.total);
                }
                inner.outcomes.insert(path, outcome);
                inner.outcomes.version += 1;
                (inner.run.done, inner.run.total)
            };
            sink(AnalyzeEvent::Progress {
                running: true,
                done: progress.0,
                total: progress.1,
            });
            sink(AnalyzeEvent::Changed);
        });
        if let Ok(outcomes) = result {
            let mut inner = lock(&self.inner);
            if inner.generation == generation {
                for (path, outcome) in &outcomes {
                    inner.outcomes.insert(path, outcome);
                }
                inner.outcomes.version += 1;
                inner.run.done = inner.run.total;
            }
            return;
        }
        // Stopped: the lights already being measured finish and are stored, but nobody listens to them any more. Wait for them
        // (a stack that starts meanwhile shares them) and take what the store holds.
        for _ in 0..MEASURING_PATIENCE {
            if !analyzer.is_measuring() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let stored = analyzer.store().outcomes(&basis.lights, basis.bayer);
        let mut inner = lock(&self.inner);
        if inner.generation == generation {
            for (path, outcome) in &stored {
                inner.outcomes.insert(path, outcome);
            }
            inner.outcomes.version += 1;
        }
    }

    fn finish_run(self: &Arc<Self>, generation: u64, sink: &Sink) {
        let (announce, rerun) = {
            let mut inner = lock(&self.inner);
            if inner.generation != generation {
                return;
            }
            let announce = inner.run.running && !inner.run.stopped && inner.run.total > 0;
            let rerun = inner.run.rerun && !inner.run.stopped;
            inner.run.running = false;
            inner.run.cancel = None;
            inner.run.rerun = false;
            if !inner.run.stopped {
                inner.run.done = 0;
                inner.run.total = 0;
            }
            (announce, rerun)
        };
        sink(AnalyzeEvent::Progress {
            running: false,
            done: 0,
            total: 0,
        });
        sink(AnalyzeEvent::Changed);
        if announce {
            sink(AnalyzeEvent::Finished);
        }
        if rerun {
            self.analyze_missing(sink);
        }
    }

    /// Stops the running analysis: lights that wait for a slot are dropped, the few already being measured finish and are stored (the
    /// analyzer shares them with a stack). What was measured so far stays; `resume` goes on.
    pub fn stop(&self, sink: &Sink) {
        {
            let mut inner = lock(&self.inner);
            if !inner.run.running {
                return;
            }
            inner.run.stopped = true;
            inner.run.rerun = false;
            inner.run.done = 0;
            inner.run.total = 0;
            if let Some(cancel) = &inner.run.cancel {
                cancel.cancel();
            }
        }
        sink(AnalyzeEvent::Progress {
            running: false,
            done: 0,
            total: 0,
        });
    }

    /// Measures the lights that still have no measurement after `stop`.
    pub fn resume(self: &Arc<Self>, sink: &Sink) {
        {
            let mut inner = lock(&self.inner);
            inner.run.stopped = false;
            if inner.run.running {
                // The old thread is still winding down: it starts the next round when it ends.
                inner.run.rerun = true;
                return;
            }
        }
        self.analyze_missing(sink);
    }

    // MARK: The reference frame's solve

    /// Looks at the reference frame again (cache first, then a solve); cheap when nothing changed.
    pub fn refresh_field(self: &Arc<Self>, sink: &Sink) {
        let input = self.view(|store, inner| {
            let project = store.project();
            let table = self.table_of(store, inner, &AnalyzeRequest::default());
            let reference = table
                .all()
                .iter()
                .find(|row| row.reference_role.is_some())
                .map(|row| row.url.clone());
            let measured = reference.as_ref().and_then(|url| {
                let analyzer = inner.analyzer.as_ref()?;
                let Some(FrameAnalysisOutcome::Measured(measurement)) =
                    analyzer.store().outcome(url, inner.bayer)
                else {
                    return None;
                };
                let entry = project.session[FrameGroup::Lights]
                    .iter()
                    .find(|frame| frame.url == *url)?;
                Some(Measured {
                    stars: measurement.stars,
                    width: entry.info.width,
                    height: entry.info.height,
                    metadata: entry.info.metadata.clone(),
                })
            });
            FieldInput {
                project: store.folder().url.clone(),
                analysis_folder: store.folder().analysis().folder,
                reference_is_chosen: reference.is_some()
                    && project.stack_settings.reference == reference,
                reference,
                measured,
                analyzing: inner.run.running && !inner.run.stopped,
                blocked_by_queue: self.activity.is_queue_working(),
            }
        });
        let Ok(input) = input else {
            self.field.reset();
            return;
        };
        let changed: FieldSink = {
            let sink = Arc::clone(sink);
            Arc::new(move || sink(AnalyzeEvent::Field))
        };
        self.field.refresh(&input, &changed);
        sink(AnalyzeEvent::Field);
    }

    pub fn retry_field(
        self: &Arc<Self>,
        focal_length: Option<f64>,
        pixel_size: Option<f64>,
        sink: &Sink,
    ) {
        let changed: FieldSink = {
            let sink = Arc::clone(sink);
            Arc::new(move || sink(AnalyzeEvent::Field))
        };
        self.field.retry(focal_length, pixel_size, &changed);
    }

    pub fn cancel_field(&self) {
        self.field.cancel();
    }

    pub fn field(&self) -> FieldDto {
        self.field.dto()
    }

    pub fn labels(
        &self,
        scale: f64,
        width: f64,
        height: f64,
        highlighted: Option<&str>,
    ) -> Vec<PlacedDto> {
        self.field.labels(scale, width, height, highlighted)
    }

    /// Where a marker of the image content is, as a fraction across and down the reference frame.
    pub fn marker_position(&self, id: &str) -> Option<(f64, f64)> {
        self.field.position_of(id)
    }

    /// Another project is opened or the project closes: nothing of the old one is worth keeping.
    pub fn close(&self) {
        let mut inner = lock(&self.inner);
        inner.generation += 1;
        if let Some(cancel) = inner.run.cancel.take() {
            cancel.cancel();
        }
        *inner = Inner {
            generation: inner.generation,
            ..Inner::default()
        };
        self.field.reset();
        self.previews.clear();
    }

    /// The store of measurements of the open project (for the tests).
    pub fn store_of(folder: &Path) -> FrameAnalysisStore {
        ProjectFolder::new(folder).analysis()
    }
}

fn metric_named(name: &str) -> WorkspaceResult<(AnalysisMetric, &'static str)> {
    let metric =
        chart::metric_of(name).ok_or_else(|| WorkspaceError(format!("Unknown metric: {name}")))?;
    let name = match metric {
        AnalysisMetric::Stars => "stars",
        AnalysisMetric::Fwhm => "fwhm",
        AnalysisMetric::Roundness => "roundness",
        AnalysisMetric::Signal => "signal",
        AnalysisMetric::Background => "background",
    };
    Ok((metric, name))
}
