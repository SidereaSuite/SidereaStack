//! Solves the reference frame of each mosaic tile in the background (SIDEREA-259; Swift: `MosaicModel`). The answers go into the
//! project's `PlateSolveStore`, so the next read of the mosaic overview finds them; while a tile waits or is solved it is passed to the
//! overview as pending, and the window is told with `stack-mosaic-changed` whenever a tile's state changes.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::Value;
use stack_astrometry::{AstrometryCatalogs, PlateSolver, SolveOptions};
use stack_stacking::mosaic::checks::{SolveFailure, TileSolveState};
use stack_stacking::plate_solve_store::PlateSolveStore;
use stack_stacking::stacking_session::FrameGroup;
use stack_stacking::{
    CancellationFlag, FrameAnalysisOutcome, FrameProject, ProjectFolder, ReferenceSolver,
    SolveFunction, SolveRequest, StackingError,
};

use super::run::Emit;

/// What the window is told when a tile's solving state changed.
pub const EVENT: &str = "stack-mosaic-changed";

/// Makes the solver over the project's store: the catalogs of the app, or a function of a test.
pub type SolverFactory =
    Arc<dyn Fn(PlateSolveStore) -> Result<ReferenceSolver, String> + Send + Sync>;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The solver over the bundled catalogs, which are read once on the first solve.
pub fn catalog_factory(directory: Option<PathBuf>) -> SolverFactory {
    let solver: Mutex<Option<Arc<PlateSolver>>> = Mutex::new(None);
    Arc::new(move |store| {
        let mut held = lock(&solver);
        if held.is_none() {
            let directory = directory
                .as_ref()
                .ok_or_else(|| "no catalogs".to_string())?;
            let catalogs =
                AstrometryCatalogs::load_dir(directory).map_err(|error| error.to_string())?;
            *held = Some(Arc::new(PlateSolver::from_catalogs(&catalogs)));
        }
        let solver = held
            .as_ref()
            .map(Arc::clone)
            .ok_or_else(|| "no catalogs".to_string())?;
        Ok(ReferenceSolver::with_solver(
            store,
            solver,
            SolveOptions::default(),
        ))
    })
}

/// A solver that runs `solve`.
pub fn function_factory(solve: SolveFunction) -> SolverFactory {
    Arc::new(move |store| Ok(ReferenceSolver::new(store, Arc::clone(&solve))))
}

/// The requests for the tiles whose reference is measured: the stars of the analysis, the size and metadata of the light.
pub fn requests(
    project: &FrameProject,
    folder: &ProjectFolder,
    references: &BTreeMap<String, PathBuf>,
    retry: bool,
) -> Vec<(String, SolveRequest)> {
    let analysis = folder.analysis();
    let bayer = project.stack_settings.bayer_override;
    references
        .iter()
        .filter_map(|(tile, url)| {
            let Some(FrameAnalysisOutcome::Measured(measurement)) = analysis.outcome(url, bayer)
            else {
                return None;
            };
            let light = project.session[FrameGroup::Lights]
                .iter()
                .find(|frame| &frame.url == url)?;
            let mut request = SolveRequest::new(
                url.clone(),
                measurement.stars,
                light.info.width,
                light.info.height,
                light.info.metadata.clone(),
            );
            request.retry = retry;
            Some((tile.clone(), request))
        })
        .collect()
}

#[derive(Default)]
struct Inner {
    /// The project the states belong to; another project drops them.
    folder: Option<PathBuf>,
    cancel: CancellationFlag,
    /// Tiles that wait, are being solved, or ended without a stored answer (cancelled, no catalogs).
    states: BTreeMap<String, TileSolveState>,
    /// Batches that have not finished.
    running: usize,
}

pub struct TileSolver {
    factory: SolverFactory,
    emit: Emit,
    inner: Mutex<Inner>,
    idle: Condvar,
    /// One solve at a time: the catalogs are searched with every core.
    gate: Mutex<()>,
}

impl TileSolver {
    pub fn new(factory: SolverFactory, emit: Emit) -> Arc<TileSolver> {
        Arc::new(TileSolver {
            factory,
            emit,
            inner: Mutex::new(Inner::default()),
            idle: Condvar::new(),
            gate: Mutex::new(()),
        })
    }

    /// The tiles that are not decided by a stored answer, for the overview. Another project than the one the states are of drops them
    /// (and stops what is being solved).
    pub fn pending(&self, folder: &Path) -> BTreeMap<String, TileSolveState> {
        let mut inner = lock(&self.inner);
        if inner.folder.as_deref() != Some(folder) {
            inner.cancel.cancel();
            inner.cancel = CancellationFlag::new();
            inner.states.clear();
            inner.folder = Some(folder.to_path_buf());
        }
        inner.states.clone()
    }

    /// Solves `tiles` one after the other in the background. A tile that already waits, is solved or ended without an answer is left
    /// alone unless the request is a retry ("Solve Again").
    pub fn start(self: &Arc<Self>, folder: &ProjectFolder, tiles: Vec<(String, SolveRequest)>) {
        let (batch, cancel) = {
            let mut inner = lock(&self.inner);
            if inner.folder.as_deref() != Some(folder.url.as_path()) {
                return;
            }
            let batch: Vec<(String, SolveRequest)> = tiles
                .into_iter()
                .filter(|(tile, request)| request.retry || !inner.states.contains_key(tile))
                .collect();
            if batch.is_empty() {
                return;
            }
            for (tile, _) in &batch {
                inner.states.insert(tile.clone(), TileSolveState::Waiting);
            }
            inner.running += 1;
            (batch, inner.cancel.clone())
        };
        (self.emit)(EVENT, Value::Null);
        let solver = Arc::clone(self);
        let store = PlateSolveStore::new(folder.analysis().folder);
        let project = folder.url.clone();
        std::thread::spawn(move || {
            {
                let _one_at_a_time = lock(&solver.gate);
                for (tile, request) in batch {
                    solver.solve(&project, &store, &cancel, tile, &request);
                }
            }
            lock(&solver.inner).running -= 1;
            solver.idle.notify_all();
        });
    }

    fn solve(
        &self,
        project: &Path,
        store: &PlateSolveStore,
        cancel: &CancellationFlag,
        tile: String,
        request: &SolveRequest,
    ) {
        let set = |state: Option<TileSolveState>| {
            let mut inner = lock(&self.inner);
            // The person went to another project meanwhile: nothing of this is of interest any more.
            if inner.folder.as_deref() != Some(project) {
                return;
            }
            match state {
                Some(state) => inner.states.insert(tile.clone(), state),
                None => inner.states.remove(&tile),
            };
            drop(inner);
            (self.emit)(EVENT, Value::Null);
        };
        set(Some(TileSolveState::Solving));
        let outcome = (self.factory)(store.clone())
            .map_err(|_| "error")
            .and_then(|solver| match solver.solve(request, cancel, &|_| {}) {
                Ok(_) => Ok(()),
                Err(StackingError::Cancelled) => Err("cancelled"),
                Err(_) => Err("error"),
            });
        // A solved or failed answer is stored and read from there; only what is not stored stays as the tile's state.
        set(outcome
            .err()
            .map(|reason| TileSolveState::Failed(SolveFailure::new(reason))));
    }

    /// Waits until nothing waits or is solved any more (tests).
    pub fn wait_idle(&self) {
        let mut inner = lock(&self.inner);
        while inner.running > 0 {
            inner = self
                .idle
                .wait_timeout(inner, Duration::from_secs(30))
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }
}
