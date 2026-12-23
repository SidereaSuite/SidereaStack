# Stacking — pipeline, cache, sets

Read this before changing the area. Code: `crates/stacking/src/` (crate `stack-stacking`); Tauri host of the Stack step: `tauri/src-tauri/src/stack/`.
Every module's `//!` header names its Swift counterpart (tag `v0.9.1`, `Packages/SidereaKit/Sources/SidereaStacking`; `git show v0.9.1:<path>` explains an unclear rule). Run log, alignment reports, trails, disk space, results, masters, queue: `stacking-run.md`. Mosaic: `mosaic.md`. Sessions and
the calibration matrix: `sessions-calibration.md`.

## Steps and the run context (`step.rs`)

A `StackingStep` takes frame files and returns new frame files (`Output = Vec<PathBuf>`: raw conversion, calibrate, debayer, align, trails) or one result
(`IntegrationResult`; `MasterFrameStep` returns the master's `PathBuf`). Steps are plain blocking code on rayon/OS threads; cancellation is the
`CancellationFlag` in the `StackingContext`, checked between frames and blocks.
- `id()` is the step's folder in the working directory; `name()` the screen title (interface language); `log_name()` the English, language-neutral name
  (`Master Flat CL · 2026-04-21`, `Align · tile-3`; required). **Steps of a run are matched by `log_name`/id, never by the title.** `cache_key()` is the `Debug`
  text of the step; a field that must not be in it (a session's title, a variant's name) is a `DisplayOnly`. A new step with settings that are not fields of its
  struct, or files it reads besides its frames, must list them in `cache_inputs()` or the cache goes stale silently. `log_details()` adds lines to the log.
- `StepLabel::id/name` (+ `_tiled`): base + set + session + tile + variant tag. An id part drops spaces and writes characters a file name cannot hold, and `%`, as `%XX` ("Ha/OIII" and "Ha-OIII"
  never share a folder). A set label is only given when the run has more than one set of that kind; a single set keeps the plain names (`master-flat.fits`) and `StackedResult.filter` is `None`.
- `StackingContext`: `working_directory`, `formats`, `max_concurrent_frames` (`default_concurrent_frames()`: the `stack_core::threads` limit, at most physical memory / 1.5 GB, never below 2 unless
  the limit is 1), `consumes_inputs`, `cancellation`, an `EventSink` (`rerouted/silent` clone it with another sink).
- `process_frames(frames, step, transform)` reads each frame, applies `ImageBuffer → ImageBuffer`, writes FITS `<workdir>/<id>/<index:05>-<stem>.fits`, at most
  `max_concurrent_frames` in flight; a failing frame is a `Skipped` event, not an abort. **Fatal for the run** (`StackingError::is_fatal_for_run`): `Cancelled`,
  `IntermediatesRemoved`, `ImageFileError::OutOfSpace` — never turned into skips.
- `StackingEvent` (any thread): `Progress`, `Skipped{frame, reason: LogText}`, `Message`, `StepStarted/StepFinished{reused}`, `Rejections`, `StarsDetected`, `ReferenceChosen`, `Aligned`,
  `Normalization`, `TrailsMasked`. A `LogText` holds the screen text and the English log text (`l10n::tr_log`; keys in `crates/stacking/locales/{en,de}.json`).
- `StackingRun::perform`: the working directory is the project cache when `cache_directory` is set (kept), else a temp folder removed after success, error and cancellation. `RunFiles`
  (`pipeline_masters.rs`) maps working-directory files to the user's files; `reporting_originals` re-reports skips, rejections, alignment, normalization and trail events under the user's file.

## Cache (`step_cache.rs`, `project_cache.rs`)

`StackingContext::cached(step, frames, produce)` writes `<step id>/cache.json` (`StepRecord`: `settings` = `cache_key()`, `frame_count`, `FileStamp`s (path, mtime,
size; size −1 for a missing file) of inputs = frames + `cache_inputs` and of outputs, `skipped`, and for replay `alignment`/`reference`, `trails`,
`rejections`/`normalization`). A step is **reused** when key and input stamps equal and all output stamps match: it reports full progress, replays what the earlier
run reported and logs "<step>: using the saved result". Outputs of one step are inputs of the next, so a rerun upstream invalidates everything behind it. A step that
runs deletes its folder first (and again on error/cancellation). Cached: raw conversion, calibrate, debayer, align, trail removal, the master steps. Integration is not,
except `TileStackStep` (mosaic).
- **Folder**: `<project>/cache/stack-rust/` (`ProjectCache::STACK_FOLDER_NAME`, `stack_url()`). The name is historical — the record is this crate's own format; an old
  Swift `cache/stack` is neither read nor deleted.
- A master step keeps only its master in its folder: the bias-subtracted/normalized per-frame copies it makes are deleted once the master exists.
- `ProjectCache`: `sizes()`, `clear_stacking()` (keeps `history/` and `analysis/`, the Analyze step's measurements, so Clear Cache never costs a re-measurement), `clear_all_but_history()`.
  Tauri: `StackState::clear_cache` (refused while a run uses it).
- **Clear Project** (SIDEREA-147, File menu since SIDEREA-274): `FrameProject::remove_all_frames()` (frames and every decision about them; name, zone, other settings stay), `ProjectMasters::remove_all()`,
  `ProjectCache::clear_all_but_history()`. The app runs them in `tauri/src-tauri/src/frames/clear.rs` (`FramesState::clear_summary` for the question, `clear_project`: drops a running import, clears Undo, saves the
  manifest; the first failed deletion is the error after the project was cleared), commands `frames_clear_summary` / `frames_clear_project` (refused while a stack or the queue runs). The window asks first (`frames/logic/clear.ts`).

## The steps

- `RawConversionStep` (`raw`): camera RAW → FITS sensor data, only when the plan holds RAW files; everything after sees FITS.
- `MasterFrameStep` (`master-bias|dark|flat[-set[-session]]`): integrates un-debayered calibration frames through `IntegrationStep` with `normalizes: false`. Darks get the
  bias subtracted first → `BIASSUB = T` (scalable); flats bias-subtracted, then `normalized_to_median()` per Bayer cell. Masters carry `MASTER = T`, `NCOMBINE`, `DATE`, the
  median `EXPTIME` of their frames, the **mean** `CCD-TEMP`, and the earliest readable `DATE-OBS` (picked by the plan with the project zone, `StackingSession::earliest_date_obs`;
  `TIMESYS = 'LOCAL'` when that frame is camera RAW = wall clock, not UTC).
- `CalibrationStep` (`calibrate[-set…]`): `(light − dark [− bias]) / flat`, the flat only where above `MINIMUM_FLAT_VALUE` (0.05), then hot/cold pixels against same-colour neighbours (`cosmetic_sigma`
  5, `corrects_cosmetics` default on), all on Bayer data. A `BIASSUB` dark is scaled by the exposure ratio (1 if unknown) and the bias subtracted separately; any other dark already holds the bias.
  Pixel math: `calibration_math.rs` (`CalibrationMath` trait).
- `DebayerStep` (`debayer`): pattern = project override else header (neither: frame skipped); runs only for Bayer lights.
- `AlignmentStep` (`align[-set…]`): `StarDetector` (`stack-core`, `max_stars: 1500`) on every frame; `StarMatcher`: triangles (side-ratio invariants, `neighbor_count` 6,
  `tolerance` 0.015) from the brightest `star_count` 40 stars, seeded RANSAC (500 rounds, `inlier_distance` 2 px, `minimum_matches` 6; deterministic). Fewer than
  `confident_matches` (18) agreeing → repeat with `fallback_star_counts` 100, then 200; final fit and reported match count use up to `refinement_star_count` 1500 stars.
    `SimilarityTransform` reference → frame, `Interpolation::Bilinear`, NaN where the frame has no data. Matcher and detector are part of the cache key: changing a number invalidates alignment caches.
  Reference = `reference` field (any same-size file; a `cache_input`) else the sharpest frame (smallest median FWHM) among those with ≥ half the richest star count. Pass 1 counts stars, pass 2
  matches and resamples; an unmatched or differently sized frame is skipped. `automatic_reference` serves several filters.
- `TrailRemovalStep` (`remove-trails[-set]`): `stacking-run.md`.
- `IntegrationStep`: sigma-clipped mean (`sigma_clipping.rs`: median center, population σ, NaN ignored; `low_sigma` 4, `high_sigma` 3, ≤ 10 rounds, stops below 3 values; a pixel NaN in every frame
  becomes `empty_value`: 0 for a stack, NaN for a mosaic tile). It checks size and channels of every frame from the FITS header first, normalizes median/MAD of each frame to the first kept one (lights
  only; reads one whole frame at a time), then reads row blocks sized by `memory_budget` (an eighth of physical memory), at least `minimum_blocks` (24) so progress moves. Result: image with `NCOMBINE`,
  per-frame `rejections`, optional rejection map (divides by all integrated frames) and `coverage`. Sigma clipping only rejects a lone outlier from about 10 frames on.

## Sets (`calibration_sets.rs`, `stacking_session.rs`)

`FrameSets` is the one pure answer to "which frames belong together" — checks, matching, calibration matrix and pipeline all read it: lights per filter (`LightSet`) split by
exposure (`ExposureGroup`), flats per filter, darks per exposure, bias; with sessions each calibration set is also split by session (`FrameSet::sessions`, empty = All Sessions;
a session takes every frame assigned to it; sessions with equal frames share a set).
- **Exposure sets** (`exposure_groups`, SIDEREA-119): times sorted ascending; a set closes when a time is > 1 % (`EXPOSURE_TOLERANCE`) from the set's **first** time (60 / 60.4 one set,
  60 / 60.7 two, a chain 60 / 60.5 / 61 does not drift); independent of file order; sets with equal labels merge; `None`/non-finite times form the last set. A set's `exposure` is the
  **median** (`median_exposure`; also the master's `EXPTIME`); its label is `exposure_label` of it (three significant digits, integer digits never rounded away: `0.05`, `180`).  Excluded frames are named after the set they would join (`exposure_groups_joining`).
- **Key or display**: `exposure_label`, `MasterSlot` label, step ids, cache keys, file names and the log use keys (English, dot decimal, `NO_FILTER_NAME` "No filter", `NO_EXPOSURE_NAME`); anything
  shown goes through `exposure_text/exposure_number/gain_text` and `StepLabel::display_set`. Never build a key from a display text or show a key; changing how a label is made invalidates caches and
  master file names. The core formats numbers English (no locale parameter, unlike Swift); only words are localized.
- Lookups: `dark_set(exposure)` (nearest dark, the longer on a tie; `DarkMatch.matches` = within 1 %; a non-matching `BIASSUB` dark is scaled, else subtracted as it is, which the checks warn about),
  `flat_set(_in_session)` (a lone unnamed flat pairs with a lone filter; filters never mix; `runs_without_flat`), `bias_set(_for_sessions)`, each also `_in_session`. `CalibrationLookup::calibration` is what plan, `master_slots` and the matrix all ask. `MasterSlot` (kind + filter/exposure label +
  optional session key) keys `FrameProject::master_choices`, `PremadeMasters.files` and the Masters rows; filters compare trimmed and ignoring case.

## Plan and run (`pipeline_plan.rs`, `stacking_pipeline.rs`)

`StackingSession` (groups by IMAGETYP; `FrameGroup::STACKABLE` = lights, darks, flats, bias; `Unsorted` takes no part) and `StackingPipeline` are the non-UI side. `Plan::new`
decides from headers alone what a run does; `step_names/steps/log_steps`, `space_plan`, `stack_bases`, `trail_removal` and `run` all use it, so the list shown beforehand matches the run.
It keeps frames of the first light's size (others → `plan.skipped`), orders light sets biggest first, builds `LightGroup`s (filter × exposure × session, each with a `Source` — built set or finished
master file — per bias/dark/flat) and run units (per light set; per tile in a mosaic).
Order: raw conversion → masters (`prepare_masters`: built or finished-as-is, saved and added to the library as asked) → calibrate per group → debayer → (mosaic: `mosaic_tail`) →
reference → align per unit → trail removal per unit (filters with 3 to 9 lights) → integrate per unit. `run` returns one `StackedResult` per filter (`integration`, `basis: StackBasis` for the frame report, `variant`, `pass_events`, `world`, `mosaic`); all filters align onto one reference.
- **Reference**: `settings.reference`, else with `settings.analysis` the best-scored light of the biggest filter's main exposure group (`analysis_reference`), else the step "Find Reference"
  (`automatic_reference`, biggest filter); a single set picks its own while aligning. A skipped chosen reference, or an analysis with nothing assessable, is a `Message` and falls through. A filter none of
  whose frames aligned is left out with a `Message`; only a run with nothing left fails with `NoFrames`.
- **Analysis** (`pipeline_analysis.rs`): with `settings.analysis` a run starts with the Analyze step (only unmeasured lights); it never plate solves.

- **World coordinates** (`reference_world.rs`): the stack lies in the reference frame's pixel grid (nothing crops, scales or drizzles), so the reference's stored plate solution applies unchanged:
  `ReferenceWorld::stored` finds a valid, solved `PlateSolveStore` entry of the `ReferenceChosen` frame; `with_world_coordinates` sets `world` and `metadata.wcs`. No analysis, measurement or a
  failed/stale solve → none. A mosaic sets the canvas WCS.
- **IntermediatesRemoved** (Save disk space): `run` catches it once, logs a message, `remove_saved_steps` (every folder with a `cache.json`) and starts over from the user's frames.
- **Without lights** (`StackingSession::builds_masters_only`) `steps` lists only master steps; `build_masters` builds every set (one dark per exposure, one flat per filter), ignores `premade_masters` and
  returns `Vec<BuiltMaster>` (title, count, `saved_to`, `added_to_library`). Nothing to build → `has_work` is false and Start is blocked. A library add happens right after building, while the working
  directory exists; a failed add is a `Message`, never a failed stack.
- **`StackingSettings`** (`stacking_settings.rs`) holds the run's choices; `keeps_built_masters()` = `project_masters` or `add_built_masters_to`. Tests about something else pass `trail_removal: Off`.

## FrameProject and the manifest

`FrameProject` = name + `StackingSession` + `missing` + the user's decisions (`master_choices`, `variants`, sessions and scopes, `flat_overrides`, `stack_settings`, `export_overlay` as raw JSON,
tiles, `time_zone`, `excluded`, `kept`). `ProjectFolder`: `project.siderea` + `cache/ masters/ results/ export/ logs/` +
`workspace.sidereasession`. The manifest is Swift-compatible JSON (`swift_json.rs`, `CURRENT_FILE_VERSION` 1, newer → `UnsupportedVersion`): per frame `{path, bookmark, group}` (groups
stored, not re-derived; frames never copied); optional blocks only when non-default, so old and new files read each other. Loading resolves the bookmark before the path and moves unfindable
files into `missing`; a `MissingFrame` remembers `loaded_before`, so saving merges them back into file order. `FileBookmarking` is a trait; the app passes `NoBookmarks`.
- **Frames in**: `FrameImport::scan` is pure and cancellable (skips hidden entries, follows links, each folder once, identity `duplicate_key`); `FrameProject::merge` applies it; a project passes
  `UnrecognizedFrames::Unsorted`. Tauri: `tauri/src-tauri/src/frames/`.
- **Excluding frames** (SIDEREA-83): `excluded` leaves frames out without moving them; `stacked_session()` = `session` minus excluded frames and excluded sessions' frames; checks, counts, reference,
  Bayer picker, pipeline and `master_slots`/`master_suggestions` read only that.
- **Locate Missing Frames** (`FrameRelink`): `matches` pairs missing URLs with candidates by file name and longest shared run of folder names (ties/double claims stay unmatched);
  `FrameProject::relink` loads them again and moves exclusions/sessions to the new URL.
- **Stack settings per project** (SIDEREA-131): `ProjectStackSettings` (Bayer override, reference, sigmas, normalize, rejection map, cosmetics, add masters to library, mirror results,
  mosaic, save disk space) is the optional `stackSettings` object; run state and typed master names are not saved. `StackStartBlocker` gives the reason Start is disabled.
- **Fit checks** (`stacking_checks.rs`, `StackingSession::warnings_with(bayer_override, keeps_built_masters)`): pure functions of the headers per set (size-matching frames only): per light
  exposure the dark it gets (a different time warns, only info for a `BIASSUB` dark, which is scaled; a dark nobody needs is info), each dark set's temperature, per light filter whether a flat
  exists (a warning naming the lights; no flats at all says nothing) and flats nobody needs (info), gain (`GainBasis`: lights' gain, else ISO; never compared with each other; `electronGain` not
  compared), flat/bias Bayer pattern, size and channels. A `StackingWarning` has a severity and its `frames`. Without lights the calibration frames are compared with the reference group (bias, else
  flats, else darks), and a run that keeps no masters warns. The disk-space warning (`stacking-run.md`) goes first.

## Stack variants (SIDEREA-159, 225)

Files: `stack_variant.rs` (model, manifest `variants` block), `plan_variant.rs` (`for_variant`, `mark_deviations`), `pipeline_variants.rs`, `stack_variant_adoption.rs`, `stack_variant_cells.rs`,
Tauri `stack/variants.rs`. A `StackVariant` (id, name, `stacks`, `choices`, `light_sessions`) says per calibration-matrix cell what it takes instead of the project's
assignment: `Frames{session,label}`, `Master(id)` or `None` (a cell equal to the project's is never stored). `VariantSlot` = kind + filter/exposure label **of the lights** + light session
(`None` = all; a session's cell beats the one for all). **Everything that builds a run for a variant goes through `FrameProject::variant_runs`/`variant_run`** (they apply
`light_sessions`).
- `run` returns the project's results first, then each variant's that changes something (`variant_passes`; a variant without deviation adds no steps and no result; unmet cells are one
  `Message` up front). A mosaic with variants → `StackingError::VariantsInMosaic`. All passes share **one** working directory.
- Steps of a variant get `-v<first 8 of the id>` (`StackVariantInfo::tag`, stable under renaming) on `id` and `· <name>` on `name`/`log_name`; `StepVariant`'s `Debug` prints only the tag.
  Steps equal in id **and** frames are shared with the project (masters; calibrations of a group whose `StackBasis` group equals the project's); other masters a variant builds carry the tag, and a
  variant never writes the project's masters folder or the library. A unit whose group keys differ from the project's runs tagged. RAW only a variant reads goes into `raw-<tag>`, so the project's conversion never depends on which variants are on.
- Every variant aligns onto the project's reference file (`Stacked.reference`; where the project picked its own, the user's file of its `ReferenceChosen`, via `before_alignment` if the
  variant lacks that frame). No rejection map for variants (a run holds all stacks in memory). A failing variant is a `Message`; cancel, full disk and `IntermediatesRemoved` end the run.
- A variant's pass records into its own `StackRunEvents` (`StackedResult.pass_events`) and does not pass `StarsDetected/ReferenceChosen/Aligned` on, so it never overwrites the project's
  report data or the app's alignment table; shared steps run on a silent context, so the log shows each once. Result names and `runID`: `stacking-run.md`.
- **Adopting** (`adopting` → `VariantAdoption{project, unadopted, excluded}`): sessions first, then each cell as the edit the user would make by hand; a cell is kept only if the project's real plan
  then calibrates every light group as the variant's plan does; the rest is `unadopted`; all `stacks` go off.

## Host and tests

Mosaic: `mosaic/`, `mosaic_tile.rs`, `tile_stack_step.rs`, `mosaic.md`. The Stack step's host (`stack/run.rs`, `state.rs`, `overview.rs`, `commands.rs`) computes what the settings column shows from a copy of the project, so a run, the Frames step and the view
never wait for each other; the window is `tauri/src/stack/`.

Tests: `crates/stacking/tests/` (`pipeline_*`, `step_*`, `align_*`, `integ_*`, `trail_*`, `masters_*`, `session_*`, `variant_*`, …). The `*_reference.rs` files compare with the committed
reference results of the Swift core (the Swift generator is gone, so they cannot be regenerated). Speed: `crates/stacking/PERFORMANCE.md`.

No Rust counterpart: `FoundationVolumeSpace` (the app supplies the disk query through `VolumeSpaceProviding`), the C bridge (`sb_*`, `skipVariants`), `@TaskLocal` language forcing (`LogText`
carries both languages).
