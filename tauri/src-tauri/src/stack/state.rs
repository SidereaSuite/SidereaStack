//! Everything the Stack step's window asks for, without Tauri types (SIDEREA-259): the settings column and its checks, the run, the queue,
//! variants, results, the mosaic section and the readout of the machine. `commands.rs` is the thin layer over it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use stack_stacking::ProjectStackRun;
use stack_stacking::mosaic::settings::MosaicLimits;
use stack_stacking::project_stack_run::Configuration;

use super::activity::Activity;
use super::host::ProjectHost;
use super::mosaic::{self, MosaicDto};
use super::overview::{self, OverviewDto, OverviewInput, SettingsEdit};
use super::queue::{QueueEnvironment, QueueService};
use super::results::{self, ResultDto};
use super::run::{Emit, ResultOpener, RunDetails, RunState, StackRunner, StartRequest};
use super::tile_solver::{self, TileSolver};
use super::variants::{self, VariantEdit, VariantsDto};
use crate::l10n::tr;
use crate::monitor::{Monitor, Reading};

/// What the settings of the app say that a run needs.
#[derive(Debug, Clone)]
pub struct Options {
    pub configuration: Configuration,
}

impl Options {
    pub fn library_folder(&self) -> Option<&Path> {
        self.configuration.master_library_folder.as_deref()
    }

    pub fn limits(&self) -> MosaicLimits {
        self.configuration.mosaic_limits
    }
}

/// An edit of the mosaic section.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum MosaicEdit {
    Rename { tile: String, name: Option<String> },
    Reset,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StackSnapshot {
    pub overview: OverviewDto,
    pub mosaic: Option<MosaicDto>,
    pub results: Vec<ResultDto>,
}

pub struct StackState {
    /// The variant whose calibration "Use This Variant" made the project's (`adopted_variant`).
    adopted_variant: std::sync::Mutex<Option<String>>,
    host: Arc<dyn ProjectHost>,
    activity: Activity,
    runner: StackRunner,
    queue: QueueService,
    monitor: Monitor,
    emit: Emit,
    /// Solves the references of the mosaic tiles in the background.
    tile_solver: Arc<TileSolver>,
}

impl StackState {
    pub fn new(
        host: Arc<dyn ProjectHost>,
        activity: Activity,
        queue_file: PathBuf,
        queue_options: &Options,
        emit: Emit,
    ) -> StackState {
        StackState {
            adopted_variant: std::sync::Mutex::new(None),
            tile_solver: TileSolver::new(
                tile_solver::catalog_factory(queue_options.configuration.catalog_directory.clone()),
                Arc::clone(&emit),
            ),
            runner: StackRunner::new(Arc::clone(&host), activity.clone(), Arc::clone(&emit)),
            queue: QueueService::new(QueueEnvironment {
                file: queue_file,
                configuration: queue_options.configuration.clone(),
                activity: activity.clone(),
                emit: Arc::clone(&emit),
            }),
            host,
            activity,
            monitor: Monitor::new(),
            emit,
        }
    }

    /// Where the notes of a run go (the Frames and Analyze tables).
    pub fn with_notes_sink(mut self, sink: super::run::NotesSink) -> StackState {
        self.runner = self.runner.with_notes_sink(sink);
        self
    }

    /// Solves the tiles' references with `solve` instead of the catalogs (tests).
    pub fn with_tile_solve_function(mut self, solve: stack_stacking::SolveFunction) -> StackState {
        self.tile_solver =
            TileSolver::new(tile_solver::function_factory(solve), Arc::clone(&self.emit));
        self
    }

    /// Waits until no tile reference is waiting or being solved (tests).
    pub fn wait_for_tile_solves(&self) {
        self.tile_solver.wait_idle();
    }

    pub fn runner(&self) -> &StackRunner {
        &self.runner
    }

    pub fn queue(&self) -> &QueueService {
        &self.queue
    }

    pub fn activity(&self) -> &Activity {
        &self.activity
    }

    /// The settings column, the checks and the master rows for the project as it is.
    pub fn overview(&self, options: &Options) -> Result<OverviewDto, String> {
        let current = self.host.current().ok_or_else(no_project)?;
        let mosaic_error = current
            .project
            .stack_settings
            .mosaic
            .then(|| {
                let pending = self.tile_solver.pending(&current.folder.url);
                mosaic::section(&current, options.limits(), &pending)
                    .dto
                    .blocking
            })
            .flatten();
        let queue_runs_it = self.queue.state().running_folder.is_some_and(|running| {
            stack_stacking::stack_queue::StackQueue::folder_key(Path::new(&running))
                == stack_stacking::stack_queue::StackQueue::folder_key(&current.folder.url)
        });
        Ok(overview::overview(&OverviewInput {
            current: &current,
            library_folder: options.library_folder(),
            is_running: self.runner.is_running() || queue_runs_it,
            is_importing: self.host.is_importing(),
            mosaic_error,
        }))
    }

    /// Changes a setting. Refused while a run uses the project.
    pub fn edit(&self, edit: &SettingsEdit, options: &Options) -> Result<(), String> {
        self.refuse_while_running()?;
        let current = self.host.current().ok_or_else(no_project)?;
        let candidates = ProjectStackRun::candidate_masters(
            Some(&current.folder),
            &ProjectStackRun::library(options.library_folder()),
        )
        .unwrap_or_default();
        let action = overview::undo_name(edit);
        self.host.edit(&current.folder.url, action, &mut |project| {
            overview::apply_edit(project, edit, &candidates);
        });
        Ok(())
    }

    /// The mosaic section; the tiles it adopts are stored with the project (they are saved with it, so they do not move later).
    pub fn mosaic(&self, options: &Options) -> Result<Option<MosaicDto>, String> {
        let current = self.host.current().ok_or_else(no_project)?;
        if !current.project.stack_settings.mosaic {
            return Ok(None);
        }
        let pending = self.tile_solver.pending(&current.folder.url);
        let section = mosaic::section(&current, options.limits(), &pending);
        if let Some(tiles) = section.adopted {
            self.host.edit(&current.folder.url, None, &mut |project| {
                project.tiles = tiles.clone()
            });
        }
        // The references nobody has solved yet are solved now; the window hears of each change.
        self.tile_solver.start(
            &current.folder,
            tile_solver::requests(&current.project, &current.folder, &section.unsolved, false),
        );
        Ok(Some(section.dto))
    }

    /// "Solve Again" of a tile whose reference could not be solved.
    pub fn solve_tile(&self, tile: &str, options: &Options) -> Result<(), String> {
        let current = self.host.current().ok_or_else(no_project)?;
        let pending = self.tile_solver.pending(&current.folder.url);
        let section = mosaic::section(&current, options.limits(), &pending);
        let references: BTreeMap<String, PathBuf> = section
            .references
            .into_iter()
            .filter(|(id, _)| id == tile)
            .collect();
        self.tile_solver.start(
            &current.folder,
            tile_solver::requests(&current.project, &current.folder, &references, true),
        );
        Ok(())
    }

    pub fn edit_mosaic(&self, edit: &MosaicEdit) -> Result<(), String> {
        self.refuse_while_running()?;
        let current = self.host.current().ok_or_else(no_project)?;
        self.host.edit(
            &current.folder.url,
            Some(&match edit {
                MosaicEdit::Rename { .. } => tr("Rename Tile"),
                MosaicEdit::Reset => tr("Detect Tiles Again"),
            }),
            &mut |project| match edit {
                MosaicEdit::Rename { tile, name } => project.rename_tile(tile, name.as_deref()),
                MosaicEdit::Reset => project.reset_tiles(),
            },
        );
        Ok(())
    }

    pub fn results(&self) -> Vec<ResultDto> {
        self.host
            .current()
            .map(|current| results::list(&current.folder))
            .unwrap_or_default()
    }

    pub fn results_of_run(&self, path: &Path) -> Vec<PathBuf> {
        self.host
            .current()
            .map(|current| results::run_of(&current.folder, path))
            .unwrap_or_default()
    }

    /// Deletes a result of the project. The result's file is the only thing removed.
    pub fn delete_result(&self, path: &Path) -> Result<(), String> {
        let current = self.host.current().ok_or_else(no_project)?;
        results::delete(&current.folder, path).map_err(|error| error.to_string())
    }

    pub fn variants(&self, options: &Options) -> Result<VariantsDto, String> {
        let current = self.host.current().ok_or_else(no_project)?;
        Ok(variants::dialog(&current, options.library_folder()))
    }

    pub fn edit_variants(&self, edit: &VariantEdit, options: &Options) -> Result<(), String> {
        self.refuse_while_running()?;
        let current = self.host.current().ok_or_else(no_project)?;
        // The cells the choices refer to are read from the files here, not under the project's lock.
        let prepared = variants::prepare(&current, options.library_folder());
        self.host.edit(
            &current.folder.url,
            Some(&tr("Stack Variants")),
            &mut |project| {
                variants::apply(project, edit, &prepared);
            },
        );
        Ok(())
    }

    /// The variant a result is of, for the strip of its window; `None` for the project's own stack.
    pub fn variant_tag(&self, path: &Path) -> Option<variants::VariantTagDto> {
        let current = self.host.current()?;
        let (id, name) = results::variant_of(&current.folder, path)?;
        let adopted = self
            .adopted_variant
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_deref()
            == Some(id.as_str())
            && current
                .undo_names
                .iter()
                .any(|name| *name == tr("Use Variant"));
        let has_others = adopted && !results::other_variants(&current.folder, path).is_empty();
        Some(variants::VariantTagDto {
            id,
            name,
            adopted,
            has_others,
        })
    }

    /// "Use This Variant": the variant's calibration becomes the project's (one step of Undo) and every variant is switched off.
    pub fn use_variant(&self, id: &str) -> Result<variants::AdoptionDto, String> {
        self.refuse_while_running()?;
        let current = self.host.current().ok_or_else(no_project)?;
        let variant = current
            .project
            .variants
            .iter()
            .find(|variant| variant.id.as_str() == id)
            .ok_or_else(|| tr("This variant is no longer in the project."))?;
        let adoption = current.project.adopting(variant);
        self.host.edit(
            &current.folder.url,
            Some(&tr("Use Variant")),
            &mut |project| *project = adoption.project.clone(),
        );
        *self
            .adopted_variant
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(id.to_string());
        Ok(variants::AdoptionDto::of(&adoption))
    }

    /// "Discard Other Variants": deletes the results of the other variants of the run of `path`; the files that went.
    pub fn discard_other_variants(&self, path: &Path) -> Result<Vec<String>, String> {
        let current = self.host.current().ok_or_else(no_project)?;
        results::delete_other_variants(&current.folder, path).map(|gone| {
            gone.into_iter()
                .map(|path| path.to_string_lossy().into_owned())
                .collect()
        })
    }

    /// "Try as Variant…" on a cell of the calibration matrix: a new variant, which the dialog selects with that cell marked.
    pub fn try_variant(
        &self,
        session: &str,
        column: &str,
        options: &Options,
    ) -> Result<variants::TriedVariant, String> {
        self.refuse_while_running()?;
        let current = self.host.current().ok_or_else(no_project)?;
        if current.project.stack_settings.mosaic {
            return Err(tr("Stack variants work on plain stacks, not on a mosaic."));
        }
        let prepared = variants::prepare(&current, options.library_folder());
        let slot = variants::slot_of_cell(&prepared, session, column)
            .ok_or_else(|| tr("No light needs this cell."))?;
        let mut made = None;
        self.host.edit(
            &current.folder.url,
            Some(&tr("Stack Variants")),
            &mut |project| made = Some(project.add_variant("").id.to_string()),
        );
        let id = made.ok_or_else(no_project)?;
        Ok(variants::TriedVariant {
            id,
            slot: variants::slot_text(&slot),
        })
    }

    pub fn start(
        &self,
        typed_names: BTreeMap<String, String>,
        options: &Options,
        opener: Arc<dyn ResultOpener>,
    ) -> Result<u64, String> {
        if self
            .queue
            .refusal_for_opening(&self.host.folder().unwrap_or_default())
            .is_some()
            && self.queue.state().running_folder.is_some()
        {
            return Err(tr("Not while a stack or the stack queue is running."));
        }
        self.runner.start(StartRequest {
            typed_names,
            configuration: options.configuration.clone(),
            opener,
        })
    }

    /// Tells the run and the queue where the results of a finished stack are mirrored to (iCloud Drive).
    pub fn with_mirror(mut self, root: super::mirror::MirrorRoot) -> StackState {
        self.queue.set_mirror(root.clone());
        self.runner = self.runner.with_mirror(root);
        self
    }

    pub fn run_state(&self) -> RunState {
        self.runner.state()
    }

    pub fn run_details(&self, log_from: usize) -> RunDetails {
        self.runner.details(log_from)
    }

    pub fn reading(&self) -> Reading {
        self.monitor.sample(self.host.folder().as_deref())
    }

    /// Deletes what the stacking steps keep in the project's cache (the undo history and the measurements stay). Refused while a run uses it.
    pub fn clear_cache(&self) -> Result<(), String> {
        self.refuse_while_running()?;
        let current = self.host.current().ok_or_else(no_project)?;
        stack_stacking::project_cache::ProjectCache::new(current.folder.cache_url())
            .clear_stacking()
            .map_err(|error| error.to_string())
    }

    /// Adds the open project, as it is saved in its folder, to the queue; the answer is what went wrong with it.
    pub fn add_open_project_to_queue(&self) -> Result<Vec<String>, String> {
        let current = self.host.current().ok_or_else(no_project)?;
        Ok(self
            .queue
            .add(&[(current.folder.url, Some(current.project.name))]))
    }

    /// Tells the queue which project is open (for "stacks the saved state" and for the refusal to open what it stacks).
    pub fn follow_project(&self) {
        let open = self
            .host
            .current()
            .map(|current| (current.folder.url, current.is_dirty));
        self.queue.set_open_project(open);
    }

    /// Why the project cannot be changed or left now.
    pub fn refuse_while_running(&self) -> Result<(), String> {
        if self.runner.is_running() {
            return Err(tr("Not while a stack or the stack queue is running."));
        }
        Ok(())
    }

    /// A short text for a stack that is running when the person wants to switch projects.
    pub fn switch_refusal(&self) -> Option<String> {
        self.runner.is_running().then(|| {
            tr("A stack is running. Cancel it or wait until it ends before switching projects.")
        })
    }

    /// What quitting must ask about: a run, or the queue.
    pub fn quit_lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        if self.runner.is_running() {
            lines.push(tr("A stack is still running. Quitting cancels it."));
        }
        if self.queue.is_running() {
            lines.push(tr("A stack queue is still running. Quitting cancels the running stack; waiting projects stay in the queue."));
        } else if self.queue.is_working() {
            lines.push(tr(
                "A stack queue is waiting to start. Quitting leaves its projects in the queue.",
            ));
        }
        lines
    }

    /// Quitting: cancels what runs and waits until it has stopped (no half results).
    pub fn stop_for_quit(&self) {
        self.runner.cancel();
        self.runner.wait();
        self.queue.stop_for_quit();
    }
}

fn no_project() -> String {
    tr("No project is open.")
}
