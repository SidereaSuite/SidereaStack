//! Swift: `ProjectStackRun.swift`. The stack run of a project without a window (SIDEREA-157): the run of the Stack step minus the UI.
//! It runs the pipeline (or the masters-only run), writes the run log while it goes on, saves the stacks to the project's `results`
//! folder with the frame report's record next to each, and writes the final log.
//!
//! Two ways in. [`ProjectStackRun::run`] is the whole job for a project folder (what the stack queue does): it opens the project,
//! checks that a run can start, stacks and returns the files it saved. [`ProjectStackRun::perform`] is the second half, for a host
//! that has the project open and prepared the [`Inputs`] itself (the mosaic overview and the calibration matrix of the start).
//! Both stop when the [`CancellationFlag`] is cancelled.
//!
//! What a run with a project folder includes, as in Swift:
//! - the frame analysis (SIDEREA-254): the settings carry an analyzer on the project's `cache/analysis` store, so the run starts with
//!   the Analyze step and takes its reference from the scores; it never plate solves;
//! - the mosaic (SIDEREA-156, SIDEREA-255): a project in mosaic mode reads its overview from the stores first (`prepare`), takes the
//!   tiles it proposes into the project in memory, and fails with [`Failure::MosaicNotReady`] when the first mosaic check is an
//!   error; the results are saved as `<project>-mosaic-<filter>-<stamp>Z.fits`;
//! - the frame report's record (SIDEREA-112): built from the run's events and saved next to every result, the project's own stack
//!   and each variant's (a variant reads the events of its own pass), all of one run sharing a run id when there are variants.
//!
//! Differences from Swift: blocking code (the host runs it on a thread of its own); the texts are English; the catalogs the record's
//! sky summary names objects from are read from [`Configuration::catalog_directory`] (Swift loads the bundled ones), without it the
//! summary has no objects; [`Configuration`] has no locale (the texts are English).

use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use stack_core::ImageBuffer;
use stack_io::ImageFormatRegistry;

use crate::analysis_settings::AnalysisSettings;
use crate::calibration_matrix::CalibrationMatrix;
use crate::calibration_sets::MasterSlot;
use crate::cancellation::CancellationFlag;
use crate::error::StackingError;
use crate::frame_analysis::FrameAnalysisOutcome;
use crate::frame_analyzer::FrameAnalyzer;
use crate::frame_project::FrameProject;
use crate::frame_project_file::{FileBookmarking, FrameProjectFileError};
use crate::l10n::trf;
use crate::log_text::{ErrorText, LogText};
use crate::master_library::{MasterEntry, MasterLibrary, MasterLibraryError};
use crate::mosaic::overview::MosaicOverview;
use crate::mosaic::settings::{MosaicInfo, MosaicLimits, MosaicSettings};
use crate::mosaic::tile_layout::TileLayout;
use crate::plate_solve_store::PlateSolveStore;
use crate::project_cache::ProjectCache;
use crate::project_folder::ProjectFolder;
use crate::project_results::{ProjectResults, ResultFile, ResultName, current_moment};
use crate::report::FrameReportField;
use crate::report::record::{FrameReportRecord, PremadeMasterInfo, RecordSource};
use crate::run_progress::RunProgress;
use crate::stack_basis::StackRunEvents;
use crate::stack_start_blocker::StackStartBlocker;
use crate::stack_variant::{StackVariantInfo, Uuid};
use crate::stacking_checks::StackingWarning;
use crate::stacking_log::{Outcome as LogOutcome, StackingLog};
use crate::stacking_log_header::StackingLogHeader;
use crate::stacking_log_writer::StackingLogWriter;
use crate::stacking_pipeline::{BuiltMaster, StackingPipeline, stackable_frame_count};
use crate::stacking_session::{FrameGroup, StackingSession};
use crate::stacking_settings::StackingSettings;
use crate::step::StackingEvent;
use crate::time::{Moment, Zone};
use stack_astrometry::AstrometryCatalogs;

pub struct ProjectStackRun;

/// Everything the work of a run needs, taken when it starts: the project is a snapshot, later edits do not change the run.
#[derive(Debug, Clone)]
pub struct Inputs {
    pub project: FrameProject,
    pub session: StackingSession,
    pub folder: Option<ProjectFolder>,
    pub library: MasterLibrary,
    pub settings: StackingSettings,
    pub typed_names: BTreeMap<MasterSlot, String>,
    pub candidates: Vec<MasterEntry>,
    /// The calibration matrix at the start, for the frame reports; `None` for a masters-only run (and no record is saved then).
    pub report_matrix: Option<CalibrationMatrix>,
    pub masters_only: bool,
    /// The mosaic overview at the start (SIDEREA-156); `None` for a plain stack.
    pub mosaic_overview: Option<MosaicOverview>,
    /// The folder of the catalog files the record's sky summary reads its objects from (`Configuration::catalog_directory`).
    pub catalog_directory: Option<PathBuf>,
    /// The zone of the log's times.
    pub time_zone: Zone,
    /// The "Siderea Stack for macOS, bridge 1.0" line of the log's header.
    pub app_label: String,
}

/// Where a run is, besides the events of its steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// The pipeline works (or builds the masters).
    Running,
    /// The stacks are written to the results folder.
    Saving,
}

/// What a run tells its host, in the order it happens.
#[derive(Debug, Clone)]
pub enum Update {
    /// The run begins on this many frames of the stackable groups.
    Started {
        frame_count: usize,
    },
    /// The names the steps report their `Progress` under, for the bar.
    Steps(Vec<String>),
    /// The run log's file, which exists from here on (`None`: the project has no folder, or the file could not be made).
    LogFile(Option<PathBuf>),
    Phase(Phase),
    Event(StackingEvent),
    /// The work is done (the stacks are made, not yet saved); `seconds` since the start.
    Done {
        seconds: f64,
    },
    Cancelled,
    Failed {
        message: String,
    },
    /// The final log is written and the run has nothing more to do; the last update of every run, also of a failed one.
    Finished,
}

pub type UpdateSink = Arc<dyn Fn(Update) + Send + Sync>;

/// One stacked image of a run in memory, with the file it was saved to.
#[derive(Debug, Clone)]
pub struct OutcomeStack {
    pub filter: Option<String>,
    pub frame_count: usize,
    pub image: ImageBuffer,
    pub rejection_map: Option<ImageBuffer>,
    /// The FITS file in the project's `results` folder; `None` when the project has no folder or saving failed.
    pub result_file: Option<PathBuf>,
    /// The record next to it (`<name>.frames.json`) the frame report is made from.
    pub report_file: Option<PathBuf>,
    /// The tiles of a mosaic (SIDEREA-156); `None` for a plain stack.
    pub mosaic: Option<MosaicInfo>,
    /// The stack variant this stack is of (SIDEREA-159); `None` for the stack of the project's own assignment.
    pub variant: Option<StackVariantInfo>,
}

/// What `perform` returns: the stacked images are in memory, `run` drops them after the files are saved.
#[derive(Debug, Clone)]
pub struct Outcome {
    pub stacks: Vec<OutcomeStack>,
    pub masters: Vec<BuiltMaster>,
    pub log_file: Option<PathBuf>,
    pub duration_seconds: f64,
    /// Things that went wrong after the stacks were made (a result that could not be saved); the stacks are still there.
    pub warnings: Vec<String>,
    /// The OBJECT keyword of the first light, for the title of a stack.
    pub object: Option<String>,
    /// The mosaic overview when the run started, for the result window's tile outlines; `None` for a plain stack.
    pub mosaic_overview: Option<MosaicOverview>,
}

/// What `run` hands back: the files that were saved, without the images.
#[derive(Debug, Clone)]
pub struct RunResult {
    /// The FITS file of every stack (one per filter, or per mosaic filter; the project's own first, then those of its variants), in
    /// the project's `results` folder.
    pub result_files: Vec<PathBuf>,
    /// The frame report's record next to each result.
    pub report_files: Vec<PathBuf>,
    /// The masters a masters-only run built.
    pub masters: Vec<BuiltMaster>,
    pub log_file: Option<PathBuf>,
    pub duration_seconds: f64,
    /// The lights the run stacked (0 for a masters-only run).
    pub light_count: usize,
    pub is_masters_only: bool,
    pub warnings: Vec<String>,
    /// The project as the run saw it (its name, settings and frames).
    pub project: FrameProject,
}

/// What `check` finds out about a project without stacking it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preflight {
    pub light_count: usize,
    pub is_masters_only: bool,
}

/// How a run is set up by the host.
#[derive(Debug, Clone)]
pub struct Configuration {
    /// The master library; `None` for none (masters built are then only kept in the project's `masters` folder).
    pub master_library_folder: Option<PathBuf>,
    /// What a mosaic run may take (SIDEREA-156).
    pub mosaic_limits: MosaicLimits,
    /// The folder of the bundled catalog files (`stars.sdrstars`, `deepsky.json`, `namedstars.json`), where the frame report names the
    /// objects of the sky a stack shows; `None` or an unreadable folder: the report describes the field without objects.
    pub catalog_directory: Option<PathBuf>,
    /// The zone of the log's times and of a project that stores none.
    pub time_zone: Zone,
    pub app_label: String,
}

impl Default for Configuration {
    fn default() -> Configuration {
        Configuration {
            master_library_folder: None,
            mosaic_limits: MosaicLimits::default(),
            catalog_directory: None,
            time_zone: Zone::utc(),
            app_label: "Siderea Stack".to_string(),
        }
    }
}

/// Why a project cannot be stacked without a window; the message is the user's text.
#[derive(Debug, Clone, PartialEq)]
pub enum Failure {
    /// `StackStartBlocker`: nothing to stack, nothing to do.
    CannotStart(String),
    /// The mosaic is not ready (the first problem of its checks) and a run without a window cannot make it ready.
    MosaicNotReady(String),
}

/// Why a run did not produce its result.
#[derive(Debug)]
pub enum ProjectRunError {
    Failure(Failure),
    Open(FrameProjectFileError),
    Library(MasterLibraryError),
    Stacking(StackingError),
}

impl ProjectRunError {
    pub fn is_cancelled(&self) -> bool {
        matches!(self, ProjectRunError::Stacking(error) if error.is_cancelled())
    }
}

impl fmt::Display for ProjectRunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProjectRunError::Failure(Failure::CannotStart(message)) => f.write_str(message),
            ProjectRunError::Failure(Failure::MosaicNotReady(message)) => f.write_str(&trf(
                "%@ A run without a window never plate solves: open the project and finish the Analyze step first.",
                &[message],
            )),
            ProjectRunError::Open(error) => error.fmt(f),
            ProjectRunError::Library(error) => error.fmt(f),
            ProjectRunError::Stacking(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for ProjectRunError {}

impl ErrorText for ProjectRunError {
    fn localized_text(&self) -> String {
        self.to_string()
    }

    /// The English of a stacking error; the message of a failure before the run is the text of the check that stopped it.
    fn english_text(&self) -> String {
        match self {
            ProjectRunError::Stacking(error) => error.english_description(),
            other => other.to_string(),
        }
    }
}

impl From<StackingError> for ProjectRunError {
    fn from(error: StackingError) -> ProjectRunError {
        ProjectRunError::Stacking(error)
    }
}

impl From<FrameProjectFileError> for ProjectRunError {
    fn from(error: FrameProjectFileError) -> ProjectRunError {
        ProjectRunError::Open(error)
    }
}

impl From<MasterLibraryError> for ProjectRunError {
    fn from(error: MasterLibraryError) -> ProjectRunError {
        ProjectRunError::Library(error)
    }
}

impl ProjectStackRun {
    // MARK: - Settings of a run

    /// The master library at `folder`, or a library that is certainly empty (a folder name made fresh for the process: nobody can
    /// have prepared it with master files, and nothing is ever created there).
    pub fn library(folder: Option<&std::path::Path>) -> MasterLibrary {
        match folder {
            Some(folder) => MasterLibrary::new(folder),
            None => MasterLibrary::new(std::env::temp_dir().join(format!(
                "SidereaStacking-no-master-library-{}",
                std::process::id()
            ))),
        }
    }

    /// The masters a project can use: its own `masters` folder, then the library.
    pub fn candidate_masters(
        folder: Option<&ProjectFolder>,
        library: &MasterLibrary,
    ) -> Result<Vec<MasterEntry>, MasterLibraryError> {
        let mut masters = folder.map_or_else(Vec::new, |folder| folder.masters().masters());
        masters.extend(library.masters()?);
        Ok(masters)
    }

    /// The settings a run (and the checks before it) uses: the project's choices completed with what depends on the project folder
    /// and the library. `typed_names` are the master names the user typed for this run. With an `analyzer` the run starts with the
    /// Analyze step; `mosaic_layout` (the tiles the mosaic overview read) makes it a mosaic run within `mosaic_limits` when the
    /// project is in mosaic mode.
    pub fn settings(
        project: &FrameProject,
        folder: Option<&ProjectFolder>,
        library: Option<&MasterLibrary>,
        typed_names: &BTreeMap<MasterSlot, String>,
        analyzer: Option<FrameAnalyzer>,
        mosaic_layout: Option<&TileLayout>,
        mosaic_limits: MosaicLimits,
    ) -> StackingSettings {
        let stacked = project.stacked_session();
        let mut settings = project
            .stack_settings
            .applied_to(&StackingSettings::default());
        // A reference that a run cannot align onto (removed, excluded, of another size) is picked automatically instead.
        if let Some(reference) = &settings.reference
            && !StackingPipeline::can_be_reference(reference, &stacked)
        {
            settings.reference = None;
        }
        if project.stack_settings.adds_masters_to_library
            && let Some(library) = library
        {
            settings.add_built_masters_to = Some(library.clone());
            // An unsaved project has no real name yet, which would only clutter the library.
            settings.built_master_name_prefix = folder.map(|_| project.name.clone());
        }
        let built =
            StackingPipeline::built_master_slots(&stacked, &project.accepted_master_slots());
        settings.built_master_names = stacked.built_master_names(&built, typed_names);
        // The steps keep their files in the project's cache, so a later run can reuse them.
        settings.cache_directory =
            folder.map(|folder| ProjectCache::new(folder.cache_url()).stack_url());
        // Built masters always go to the project's masters folder; the library is optional.
        settings.project_masters = folder.map(ProjectFolder::masters);
        settings.analysis = analyzer.map(|analyzer| {
            AnalysisSettings::new(
                analyzer,
                project.session[FrameGroup::Lights].to_vec(),
                project.kept.clone(),
            )
        });
        // The stack variants that are switched on (SIDEREA-159), so the checks and the space estimate count them; a mosaic has none. A
        // library that cannot be read leaves their masters unfound here, which `perform` asks again and reports.
        if !project.stack_settings.mosaic {
            let fallback = library.cloned().unwrap_or_else(|| Self::library(None));
            settings.variants = project
                .variant_runs(&fallback, settings.project_masters.as_ref())
                .unwrap_or_default();
        }
        if project.stack_settings.mosaic {
            // A mosaic has no rejection map (it would be one image per tile), and its tiles are the layout the mosaic overview read.
            settings.makes_rejection_map = false;
            settings.mosaic = mosaic_layout.map(|layout| {
                let mut mosaic = MosaicSettings::new(layout.clone());
                mosaic.limits = mosaic_limits;
                mosaic
            });
        }
        settings
    }

    /// The fit checks of the project's frames as the Stack step lists them (`FrameProject::warnings`).
    pub fn warnings(
        project: &FrameProject,
        folder: Option<&ProjectFolder>,
    ) -> Vec<StackingWarning> {
        let keeps = folder.is_some() || project.stack_settings.adds_masters_to_library;
        project.warnings_with(project.stack_settings.bayer_override, keeps)
    }

    /// The OBJECT keyword of the first light, without the quotes and padding of a FITS string.
    pub fn object(session: &StackingSession) -> Option<String> {
        let raw = session
            .frames_of(FrameGroup::Lights)
            .first()?
            .info
            .metadata
            .header_cards
            .get("OBJECT")?;
        let value =
            raw.trim_matches(|character: char| character == '\'' || character.is_whitespace());
        (!value.is_empty()).then(|| value.to_string())
    }

    // MARK: - A project folder, start to end

    /// Opens the project in `folder`, checks that a run can start and prepares it, as the Stack step's Start does. Nothing is stacked
    /// or written but the subfolders a project always has. Fails with a [`Failure`] (nothing to stack, mosaic not ready) or the
    /// error of opening.
    pub fn prepare(
        folder: &ProjectFolder,
        bookmarks: &dyn FileBookmarking,
        configuration: &Configuration,
    ) -> Result<Inputs, ProjectRunError> {
        let mut project = FrameProject::open(folder, bookmarks, &configuration.time_zone)?;
        let session = project.stacked_session();
        let stacked_count = stackable_frame_count(&session);
        let masters_only = session.builds_masters_only();
        if let Some(blocker) = StackStartBlocker::reason(
            false,
            false,
            stacked_count,
            StackingPipeline::has_work(&session, &StackingSettings::default()),
            None,
        ) {
            return Err(ProjectRunError::Failure(Failure::CannotStart(
                blocker.message(),
            )));
        }

        // The mosaic reads what the Analyze step stored; a tile whose reference is not solved stops the run, it is never solved here.
        let mut overview: Option<MosaicOverview> = None;
        if project.stack_settings.mosaic && !masters_only {
            let read = Self::mosaic_overview(&mut project, folder, configuration.mosaic_limits);
            if let Some(message) = read.blocking_message() {
                return Err(ProjectRunError::Failure(Failure::MosaicNotReady(message)));
            }
            overview = Some(read);
        }

        let library = Self::library(configuration.master_library_folder.as_deref());
        let candidates = Self::candidate_masters(Some(folder), &library)?;
        let settings = Self::settings(
            &project,
            Some(folder),
            configuration
                .master_library_folder
                .as_ref()
                .map(|_| &library),
            &BTreeMap::new(),
            Some(FrameAnalyzer::new(folder.analysis())),
            overview.as_ref().map(|overview| &overview.layout),
            configuration.mosaic_limits,
        );
        // The frame report of each stack tells what the project looked like at this moment, so the matrix is made before anything
        // changes.
        let report_matrix = (!masters_only).then(|| {
            project.calibration_matrix(
                &candidates,
                &Self::warnings(&project, Some(folder)),
                &|session, premade| StackingPipeline::built_master_slots(session, premade),
            )
        });
        Ok(Inputs {
            project,
            session,
            folder: Some(folder.clone()),
            library,
            settings,
            typed_names: BTreeMap::new(),
            candidates,
            report_matrix,
            masters_only,
            mosaic_overview: overview,
            catalog_directory: configuration.catalog_directory.clone(),
            time_zone: configuration.time_zone.clone(),
            app_label: configuration.app_label.clone(),
        })
    }

    /// Whether the project in `folder` can be stacked without a window, and how many lights it would stack: `prepare` without
    /// keeping the result. Reads every frame's header, so it takes a moment for a big project.
    pub fn check(
        folder: &ProjectFolder,
        bookmarks: &dyn FileBookmarking,
        configuration: &Configuration,
    ) -> Result<Preflight, ProjectRunError> {
        let inputs = Self::prepare(folder, bookmarks, configuration)?;
        Ok(Preflight {
            light_count: if inputs.masters_only {
                0
            } else {
                inputs.session.frames_of(FrameGroup::Lights).len()
            },
            is_masters_only: inputs.masters_only,
        })
    }

    /// Stacks the project in `folder` and saves what it makes into the project, as the Stack step does: the stacks to `results`, the
    /// masters, the run log. The result's images are dropped once saved, so a long queue never holds more than one run.
    ///
    /// `on_event` gets the events of the steps (from any thread). `on_progress` gets how far the run is, 0...1, and the name of the
    /// step that reported last. Cancelling `cancellation` stops the run and returns a cancelled error (the log then says
    /// "cancelled").
    pub fn run(
        folder: &ProjectFolder,
        bookmarks: &dyn FileBookmarking,
        configuration: &Configuration,
        cancellation: &CancellationFlag,
        on_event: impl Fn(StackingEvent) + Send + Sync + 'static,
        on_progress: impl Fn(f64, Option<String>) + Send + Sync + 'static,
    ) -> Result<RunResult, ProjectRunError> {
        cancellation.check()?;
        let inputs = Self::prepare(folder, bookmarks, configuration)?;
        // Preparing takes a while for a big project; a run cancelled meanwhile never starts (and leaves no log behind).
        cancellation.check()?;
        let tracker = ProgressTracker::default();
        let outcome = Self::perform(
            &inputs,
            current_moment(),
            cancellation,
            Arc::new(move |update| {
                if let Update::Event(event) = &update {
                    on_event(event.clone());
                }
                if let Some((fraction, name)) = tracker.handle(&update) {
                    on_progress(fraction, name);
                }
            }),
        )?;
        Ok(RunResult {
            result_files: outcome
                .stacks
                .iter()
                .filter_map(|stack| stack.result_file.clone())
                .collect(),
            report_files: outcome
                .stacks
                .iter()
                .filter_map(|stack| stack.report_file.clone())
                .collect(),
            masters: outcome.masters,
            log_file: outcome.log_file,
            duration_seconds: outcome.duration_seconds,
            light_count: if inputs.masters_only {
                0
            } else {
                inputs.session.frames_of(FrameGroup::Lights).len()
            },
            is_masters_only: inputs.masters_only,
            warnings: outcome.warnings,
            project: inputs.project,
        })
    }

    /// The overview of the mosaic for the project as it is now; the tiles it proposes are adopted into `project` (in memory: the
    /// manifest is the app's to write) and the overview is read again with them, as the Analyze step does.
    fn mosaic_overview(
        project: &mut FrameProject,
        folder: &ProjectFolder,
        limits: MosaicLimits,
    ) -> MosaicOverview {
        let analysis = folder.analysis();
        let solves = PlateSolveStore::new(analysis.folder.clone());
        let mut rounds = 0;
        loop {
            let run = Self::settings(
                project,
                Some(folder),
                None,
                &BTreeMap::new(),
                Some(FrameAnalyzer::new(analysis.clone())),
                None,
                MosaicLimits::default(),
            );
            let overview =
                MosaicOverview::load(project, &run, &analysis, &solves, &BTreeMap::new(), limits);
            let mut adopted = project.clone();
            adopted.adopt_proposed_tiles(&overview.layout);
            if adopted.tiles == project.tiles {
                return overview;
            }
            project.tiles = adopted.tiles;
            rounds += 1;
            if rounds >= 3 {
                return overview;
            }
        }
    }

    // MARK: - The work

    /// The Stack step's run without the window: returns what the run made. Fails with a cancelled error when `cancellation` was
    /// cancelled, with another error when the run failed; either way the log is concluded and written, and `update` has got
    /// `Finished`.
    pub fn perform(
        inputs: &Inputs,
        started_at: Moment,
        cancellation: &CancellationFlag,
        update: UpdateSink,
    ) -> Result<Outcome, ProjectRunError> {
        let started = Instant::now();
        update(Update::Started {
            frame_count: stackable_frame_count(&inputs.session),
        });

        let mut settings = inputs.settings.clone();
        // A failure here ends the run "failed" with a log line and a log file like any other.
        let mut premade_failure: Option<MasterLibraryError> = None;
        let mut premade_info: BTreeMap<PathBuf, PremadeMasterInfo> = BTreeMap::new();
        if !inputs.masters_only {
            // Which project or library masters replace building a kind; without lights they play no part.
            let mut premade = None;
            match inputs
                .project
                .premade_masters(&inputs.library, settings.project_masters.as_ref())
            {
                Ok(found) => {
                    // The names go to the masters this run really builds: a chosen master that is gone is built after all.
                    let built = StackingPipeline::built_master_slots(
                        &inputs.session,
                        &found.files.keys().cloned().collect(),
                    );
                    settings.premade_masters = found.clone();
                    settings.built_master_names = inputs
                        .session
                        .built_master_names(&built, &inputs.typed_names);
                    premade = Some(found);
                }
                Err(error) => premade_failure = Some(error),
            }
            // The variants the project has switched on, with the files of their finished masters (SIDEREA-159); a mosaic has none.
            if !inputs.project.stack_settings.mosaic {
                match inputs
                    .project
                    .variant_runs(&inputs.library, settings.project_masters.as_ref())
                {
                    Ok(variants) => settings.variants = variants,
                    Err(error) => {
                        premade_failure.get_or_insert(error);
                    }
                }
            }
            // The names and origins of the finished masters the run uses, for the frame reports.
            if let (Some(premade), None) = (&premade, &premade_failure) {
                let of_variants: Vec<PathBuf> = settings
                    .variants
                    .iter()
                    .flat_map(|run| run.masters.values().cloned())
                    .collect();
                premade_info = premade.infos(
                    &inputs.candidates,
                    settings.project_masters.as_ref(),
                    &inputs.library,
                    &of_variants,
                );
            }
        }

        let log = Arc::new(StackingLog::with_system_clock(inputs.time_zone.clone()));
        log.begin(StackingLogHeader::new(
            &inputs.session,
            &settings,
            Some(&inputs.project.name),
            Some(&inputs.app_label),
        ));
        update(Update::Steps(StackingPipeline::log_steps(
            &inputs.session,
            &settings,
        )));
        // From here on the log is a file that grows with the run, so a crash or a hang leaves what was done so far.
        let writer = inputs.folder.as_ref().and_then(|folder| {
            StackingLogWriter::new(Arc::clone(&log), folder.logs(), started_at).ok()
        });
        update(Update::LogFile(
            writer.as_ref().map(|writer| writer.url().to_path_buf()),
        ));
        update(Update::Phase(Phase::Running));
        let writer = writer.map(Arc::new);

        // What the frame report needs of the run: the frames it left out and what the alignment found.
        let events = Arc::new(StackRunEvents::new());
        let report: crate::step::EventSink = {
            let (writer, log, update, events) = (
                writer.clone(),
                Arc::clone(&log),
                Arc::clone(&update),
                Arc::clone(&events),
            );
            Arc::new(move |event: StackingEvent| {
                match &writer {
                    Some(writer) => writer.record(&event),
                    None => log.record(&event),
                }
                events.record(&event);
                update(Update::Event(event));
            })
        };

        // Writes the complete log of the run that is over: the file the run kept up to date, or a new one in the `logs` folder when
        // the run ended before it had one. A log that cannot be written is not worth failing the run for.
        let write_log = || -> Option<PathBuf> {
            if let Some(writer) = &writer {
                writer.flush();
                return Some(writer.url().to_path_buf());
            }
            inputs
                .folder
                .as_ref()
                .and_then(|folder| folder.logs().write(&log.render(), started_at).ok())
        };

        let result = Work {
            inputs,
            settings: &settings,
            cancellation,
            report: &report,
            log: &log,
            update: &update,
            writer: &writer,
            events: &events,
            premade_info,
            started,
            started_at,
        }
        .run(premade_failure);
        match result {
            Ok(mut outcome) => {
                outcome.log_file = write_log();
                update(Update::Finished);
                Ok(outcome)
            }
            Err(error) => {
                if error.is_cancelled() {
                    update(Update::Cancelled);
                    log.conclude(LogOutcome::Cancelled);
                } else {
                    update(Update::Failed {
                        message: error.to_string(),
                    });
                    log.conclude(LogOutcome::Failed(LogText::from_error(&error)));
                }
                let _ = write_log();
                update(Update::Finished);
                Err(error)
            }
        }
    }
}

/// What the work of one run holds: the run's inputs, the settings it ended up with and the sinks it reports to.
struct Work<'a> {
    inputs: &'a Inputs,
    settings: &'a StackingSettings,
    cancellation: &'a CancellationFlag,
    report: &'a crate::step::EventSink,
    log: &'a Arc<StackingLog>,
    update: &'a UpdateSink,
    writer: &'a Option<Arc<StackingLogWriter>>,
    /// What the run reported about its frames, for the frame report.
    events: &'a StackRunEvents,
    /// The names and origins of the finished masters the run used, by file.
    premade_info: BTreeMap<PathBuf, PremadeMasterInfo>,
    started: Instant,
    started_at: Moment,
}

impl Work<'_> {
    fn run(self, premade_failure: Option<MasterLibraryError>) -> Result<Outcome, ProjectRunError> {
        let Work {
            inputs,
            settings,
            cancellation,
            report,
            log,
            update,
            writer,
            events,
            premade_info,
            started,
            started_at,
        } = self;
        if let Some(error) = premade_failure {
            return Err(error.into());
        }
        let formats = Arc::new(ImageFormatRegistry::raw_sensor());
        if inputs.masters_only {
            let masters = StackingPipeline::build_masters(
                &inputs.session,
                settings,
                formats,
                cancellation,
                Arc::clone(report),
            )?;
            log.conclude(LogOutcome::masters_built(&masters));
            let seconds = started.elapsed().as_secs_f64();
            update(Update::Done { seconds });
            return Ok(Outcome {
                stacks: Vec::new(),
                masters,
                log_file: None,
                duration_seconds: seconds,
                warnings: Vec::new(),
                object: None,
                mosaic_overview: None,
            });
        }

        let results = StackingPipeline::run(
            &inputs.session,
            settings,
            formats,
            cancellation,
            Arc::clone(report),
        )?;
        update(Update::Phase(Phase::Saving));
        update(Update::Done {
            seconds: started.elapsed().as_secs_f64(),
        });
        log.conclude(LogOutcome::stacked(&results));
        if let Some(writer) = writer {
            writer.flush(); // the outcome is in the file before the results are saved
        }

        let mut warnings = Vec::new();
        let mut saved: Vec<Option<ResultFile>> = vec![None; results.len()];
        if let Some(folder) = &inputs.folder {
            let results_folder = ProjectResults::new(folder.results_url());
            let variant_slugs: Vec<Option<String>> = results
                .iter()
                .map(|result| result.variant.as_ref().map(StackVariantInfo::file_slug))
                .collect();
            for (index, result) in results.iter().enumerate() {
                let name = ResultName {
                    project_name: &inputs.project.name,
                    filter: result.filter.as_deref(),
                    mosaic: result.mosaic.is_some(),
                    variant: variant_slugs[index].as_deref(),
                };
                match results_folder.save(result.image(), &name, started_at) {
                    Ok(file) => saved[index] = Some(file),
                    Err(error) => warnings.push(error.to_string()),
                }
            }
        }
        log.set_saved_results(
            saved
                .iter()
                .flatten()
                .map(|file| file.path.clone())
                .collect(),
        );

        // The record of what went into each stack (SIDEREA-112): the plan's basis, what the run reported about the frames, and the
        // measurements the run stored by now.
        let mut report_files: Vec<Option<PathBuf>> = vec![None; results.len()];
        // The stacks of a run share an id only where there are variants to tell together (SIDEREA-159).
        let run_id = results
            .iter()
            .any(|result| result.variant.is_some())
            .then(Uuid::generate);
        if let (Some(folder), Some(matrix)) = (&inputs.folder, &inputs.report_matrix)
            && saved.iter().any(Option::is_some)
        {
            let results_folder = ProjectResults::new(folder.results_url());
            let metrics = Self::stored_metrics(inputs, folder);
            let tile_of = settings
                .mosaic
                .as_ref()
                .map(|mosaic| mosaic.layout.tile_of.clone())
                .unwrap_or_default();
            // The catalogs are a few megabytes; they are read once, when the first stack has a sky to describe.
            let catalogs: OnceCell<Option<AstrometryCatalogs>> = OnceCell::new();
            for (index, file) in saved.iter().enumerate() {
                let Some(file) = file else { continue };
                let result = &results[index];
                let Some(basis) = result.basis.as_ref() else {
                    continue;
                };
                let field = result.world.as_ref().and_then(|_| {
                    let catalogs = catalogs.get_or_init(|| {
                        inputs
                            .catalog_directory
                            .as_deref()
                            .and_then(|directory| AstrometryCatalogs::load_dir(directory).ok())
                    });
                    FrameReportField::of_result(result, catalogs.as_ref())
                });
                let skipped = events.skipped_for(result);
                let alignments = events.alignments_for(result);
                let mut source = RecordSource::new(
                    &inputs.project,
                    basis,
                    file.file_name(),
                    &skipped,
                    &alignments,
                );
                source.filter.clone_from(&result.filter);
                source.metrics = metrics.clone();
                source.matrix = Some(matrix);
                source.premade = premade_info.clone();
                source.field = field;
                // A mosaic lists its tiles and names the tile of every light (SIDEREA-156).
                source.mosaic = result.mosaic.as_ref();
                source.tile_of = tile_of.clone();
                source.variant.clone_from(&result.variant);
                source.run_id.clone_from(&run_id);
                source.created_at = current_moment();
                let record = FrameReportRecord::new(source);
                match results_folder.save_report(&record, file) {
                    Ok(()) => report_files[index] = Some(ProjectResults::report_path(&file.path)),
                    Err(error) => warnings.push(error.to_string()),
                }
            }
        }
        let stacks = results
            .iter()
            .zip(saved)
            .zip(report_files)
            .map(|((result, file), report_file)| OutcomeStack {
                filter: result.filter.clone(),
                frame_count: result.frame_count(),
                image: result.integration.image.clone(),
                rejection_map: result.integration.rejection_map.clone(),
                result_file: file.map(|file| file.path),
                report_file,
                mosaic: result.mosaic.clone(),
                variant: result.variant.clone(),
            })
            .collect();
        Ok(Outcome {
            stacks,
            masters: Vec::new(),
            log_file: None,
            duration_seconds: started.elapsed().as_secs_f64(),
            warnings,
            object: ProjectStackRun::object(&inputs.session),
            mosaic_overview: inputs.mosaic_overview.clone(),
        })
    }

    /// The measurements the Analyze step stored for the project's lights (`FrameTableInputs.stored(project:folder:).metrics`).
    fn stored_metrics(
        inputs: &Inputs,
        folder: &ProjectFolder,
    ) -> BTreeMap<PathBuf, crate::frame_analysis::FrameMetrics> {
        let lights: Vec<PathBuf> = inputs.project.session[FrameGroup::Lights]
            .iter()
            .map(|frame| frame.url.clone())
            .collect();
        folder
            .analysis()
            .outcomes(&lights, inputs.project.stack_settings.bayer_override)
            .into_iter()
            .filter_map(|(url, outcome)| match outcome {
                FrameAnalysisOutcome::Measured(measurement) => Some((url, measurement.metrics)),
                FrameAnalysisOutcome::Failed(_) => None,
            })
            .collect()
    }
}

/// How far a run is, from its updates: the mean over the steps of the share each has completed (`RunProgress::overall`), and the
/// name of the step that reported last. Thread safe, the pipeline reports from any thread.
#[derive(Default)]
pub struct ProgressTracker {
    state: Mutex<TrackerState>,
}

#[derive(Default)]
struct TrackerState {
    steps: Vec<String>,
    progress: BTreeMap<String, (usize, usize)>,
}

impl ProgressTracker {
    /// The new position after `update`, `None` when it does not move the bar.
    pub fn handle(&self, update: &Update) -> Option<(f64, Option<String>)> {
        let mut state = self.state.lock().ok()?;
        match update {
            Update::Steps(names) => {
                state.steps.clone_from(names);
                Some((0.0, None))
            }
            Update::Event(StackingEvent::Progress {
                step,
                log_name,
                completed,
                total,
            }) => {
                // Frames finish out of order; the bar never goes back. The steps are told apart by their log names, which do
                // not follow the language.
                let previous = state.progress.get(log_name).map_or(0, |entry| entry.0);
                state
                    .progress
                    .insert(log_name.clone(), ((*completed).max(previous), *total));
                Some((
                    RunProgress::overall(&state.steps, &state.progress),
                    Some(step.clone()),
                ))
            }
            _ => None,
        }
    }
}
