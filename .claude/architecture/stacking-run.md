# Stacking — run log, alignment, trail removal, disk space, results, masters, queue

Read this before changing the area. Code: `crates/stacking/src/` (crate `stack-stacking`) and the Tauri host `tauri/src-tauri/src/stack/`. Every module's `//!` header names
its Swift counterpart (tag `v0.9.1`). Steps, cache, sets, variants: `stacking-pipeline.md`.

## Run log (`stacking_log.rs`, `stacking_log_header.rs`, `stacking_log_writer.rs`, `project_logs.rs`)

Every run writes an English plain-text log like PixInsight WBPP's to `<project>/logs/stack-<yyyyMMdd-HHmmss>Z.log` (UTC start time, a second run in the same second gets a number; the
log's own times are local in the project zone, with the offset where the hour repeats when the clocks go back).
- `StackingLog` is a thread-safe collector fed with the run's `StackingEvent`s (`record`; progress is not logged; injectable `LogClock`) and renders on demand. `begin(StackingLogHeader)`
  sets the settings and frame groups (from headers alone), `conclude(Outcome::Finished|Failed|Cancelled)` ends it. What the log needs is an event, not a second channel
  (`StepStarted/StepFinished{reused}` come from `StackingContext::cached` and around the final integration, `Rejections` from `IntegrationStep`).
- `StackingLogWriter` writes it **while the run goes on**: `ProjectLogs::reserve` creates the file once the header is known, every event but `Progress` queues an atomic rewrite on a worker
  thread (`ProjectLogs::replace`; a burst costs one write), `flush()` after `conclude` writes the final text. An unconcluded log says `Status : Run in progress — last update <time>` and
  its open step `(running)` (`(interrupted)` once concluded). A run that ends before it has a writer still writes the log at the end (`ProjectLogs::write`).
- **English whatever the app language** (SIDEREA-122/252): a skip reason or `Message` is a `LogText` (`l10n::tr_log(key, args)`: screen text in the interface language + English); the log
  writes `english()` only, also for `Outcome::Failed` (`StackingError::english_description()`). Steps appear under their `log_name` (English,
  `2026-04-21`, `tile-3`, dot decimals); fixed lines like `CalibrationStep::log_details` are plain strings. A new log line needs an `en` and a `de` entry in `crates/stacking/locales/` (checked by `crates/core/tests/localization.rs`).
- The header prints per filter `Trail removal [<filter>] : on (9 lights, fewer than 10)` / `off (2 lights, too few to tell a trail from a fixed line)` / `off (12 lights, from 10 on the sigma
  clipping rejects trails)`, the mosaic mode and tiles, and one line per stack variant. Tauri: `Update::LogFile` is the live file for Show Log.

## Alignment numbers (`alignment_report.rs`)

`AlignmentStep` reports `StarsDetected` (pass 1), `ReferenceChosen{frame, stars, fwhm}` and in pass 2 `Aligned(FrameAlignment)` per frame: stars found, stars matched, `AlignmentGeometry` (shift of
the image **center**, rotation in degrees, scale; reference → frame) and an `AlignmentStatus` (`Detected`, `Reference`, `Aligned`, `NotMatched`; an unmatched frame carries its counts before it is
skipped). `reporting_originals` maps these to the user's files; `cached` stores `Aligned`/`ReferenceChosen` in the `StepRecord` and replays them on reuse. `AlignmentResults` is the pure reducer
(first-seen order; a star count never replaces a match result): the log renders the reference line and the "Star alignment" table per step; the Tauri run keeps one in `FrameNotes` (skipped frames +
alignments of the last run, `StackRunner::notes()`, published to the Frames and Analyze tables; column "Stars (aligned)"). `IntegrationStep` reports `Normalization` (`v' = v·scale + offset`, mean over channels; only with `normalizes`) and `Rejections` (per frame low/high counts); the log renders both as tables.

## Trail removal (SIDEREA-106) — `trail_detection.rs`, `trail_removal_step.rs`

`TrailDetector::detect(&ImageBuffer) → Vec<Trail>` is a pure function (Hough form θ/ρ, lit `segments`, `width` = FWHM, `coincides(other, tolerance)`); `masking_trails`/`masked_by_trails` set a strip
of 1.5 × width + 2 px across (ends padded by the half width), along the lit segments only, to NaN in every channel. Hough transformation after Duda & Hart 1972 (the only source). Pipeline
(defaults in `TrailDetector::default()`):
1. luminance (channel mean, NaN ignored) shrunk by a whole factor so the long side ≤ `max_working_dimension` 1024; 2. background per 32 px tile (median / 1.4826·MAD; tiles around a fully empty tile are
unknown); lit = above background + `detection_sigma` 3 σ; 3. `StarDetector` stars with a margin of 1.5 FWHM + 2 px are *unknown* (neither lit nor empty, they bridge a run) — the detector runs again on this
working copy on purpose, so `TrailDetector` stays a pure function of one image; 4. accumulator ρ in whole pixels, θ in steps of π/(π·diagonal/2), at most 60 000 voters, local maxima with ≥ 0.35 × minimum
length in votes, best 64; 5. per candidate the line is hill-climbed and sampled every pixel (lit if one of the three pixels across is lit); runs with ≤ `max_gap` 3 unlit samples, ≥ max(`min_length_fraction`
0.1 × diagonal, `min_length_pixels` 32) long, ≥ half known (`MIN_KNOWN_SHARE` 0.5: lit or empty, not star margin or NaN) and `min_fill` 0.6 of the *known* samples lit are segments (the known-share rule excludes
lined-up stars and merged-star blobs; a trail through a star field is not held against its stars); 6. refined in the full frame (`WorkingScale`: working pixel (x,y) is the mean of the box from factor·x,
centre at factor·x + (factor − 1)/2; segment ends lie up to ~a working pixel beyond the light, which the mask covers): the cross profile over the lit segments gives line, FWHM width and a ridge ≥ 5 × scatter;
dropped when length < `min_aspect` 15 × width (nebula streak, comet tail) or duplicate; at most `max_trails` 8, longest first.
- `TrailRemovalStep` (`remove-trails[-set]`, "Remove Trails") runs between alignment and integration, cached like the other per-frame steps (the `detector` is in the key). Two passes, one progress bar (0–50 %
  search, 50–100 % blanking): pass 1 finds the trails of every frame (an unreadable frame has none; pass 2 reports it skipped), then `transient_trails` drops every trail another frame has at the same place
  (`coincides`, tolerance max(3 px, width): a diffraction spike or hot column is in the sky or the camera, a satellite in one frame only — blanking those everywhere would leave NaN, i.e. 0); pass 2 masks the
  rest and rewrites every frame. `TrailsMasked{frame, count, pixels, left_alone}` is reported for every frame (also 0) and stored in `StepRecord.trails`; the log has a "Trail removal" table and a note "<file>: left
  alone N straight line(s) that other frames have at the same place (a diffraction spike, a hot column)". A step given fewer than `AUTOMATIC_FROM_LIGHTS` frames (alignment skipped some) blanks nothing and says so
  in a `Message`; a filter with no frame left is left out with a `Message`.
- **When it runs**: `StackingSettings::trail_removal` (`Automatic` default, `Off`; no UI) per filter from `AUTOMATIC_FROM_LIGHTS` (3) to fewer than `AUTOMATIC_BELOW_LIGHTS` (10) lights, counted from the headers
  (`Plan::removes_trails`; below 3 nothing tells a one-frame trail from a line in every frame, so a spike would be blanked everywhere). `StackingPipeline::steps` and `trail_removal()`
  (`TrailRemovalDecision`, printed in the log header) agree with the run. From 10 lights on the sigma clipping rejects trails.

## Disk space (SIDEREA-110) — `stacking_space.rs`

`StackingPipeline::space_plan(session, settings)` (in `stacking_pipeline.rs`, because it reads the private plan, so steps, ids and order are those of `steps` and `run`) lists per `SpaceStep` what it leaves in
its folder (`output_bytes` = frames × w × h × channels × 4 from headers; mono until the debayer makes it three channels), what it holds only while running (`transient_bytes`), what it deletes as it goes
(`consumed_bytes`, Save disk space), the steps it reads (`depends_on`) and `SpacePlan::final_bytes` (stacks saved to results, masters copied to `masters/`); variants add theirs. `StackingSpace::estimate(plan,
cache)` is pure: a step is **reused** (writes nothing) when its `CachedStep` is intact, was made for as many input files (`frame_count`; `None` for steps whose inputs are earlier steps' files, so a skipped frame
does not look like a change) and every `depends_on` step is reused; any other step deletes its old folder first, so those bytes count as freed; the need is the maximum over the steps of written + transient −
freed, and of the end state with `final_bytes`. `cached_steps(dir)` is the impure input (`cache.json` stamps, `FolderSize`); a changed *setting* of an intact step is not seen (later steps are caught through `depends_on`). `check/check_plan` make a `StackingWarning` without frames: warning when the need exceeds the free space, info when under a tenth would be left, naming the Save disk space switch
while it is off.  Free space comes through `VolumeSpaceProviding` (the app supplies it; `FixedVolumeSpace` in tests). **Write errors**: `ImageFileError::writing` maps `ENOSPC`/`EDQUOT` to
`OutOfSpace`; `process_frames` rethrows it like a cancellation, so the run ends `Failed` with that message, and `cached` deletes the half-written step folder.

**Save disk space** (`StackingSettings::saves_disk_space`, a project setting, off by default): `consumes_inputs` makes `process_frames` delete each input frame right after its output is written
(`ConsumedFile::consume`: only a FITS inside the working directory, never a user frame or a `cache_inputs` file such as the reference), so calibrate → debayer → align → trails never overlap in full. A
deleted file leaves `<name>.fits.consumed` with its stamp (`FileStamp::of` returns it for a missing file), so records stay intact and an unchanged run reuses everything. A step that must run on such a file
gets `IntermediatesRemoved`; `StackingPipeline::run` then starts over from the user's frames. A changed integration setting only integrates again.

## Results (`project_results.rs`, Tauri `stack/results.rs`)

A finished stack is saved right away as float FITS by `ProjectResults::save` into `<project>/results`: `<project>-<yyyyMMdd-HHmmss>Z.fits` (UTC, a clash gets a number; no name → "Stack"), `-<filter>` for one
filter among several, `-mosaic` after the project name for a mosaic, the variant's file slug (`StackVariantInfo::file_slug`) before the filter. `files()` lists newest first, `delete` only inside the folder. Next to
each result lies `<name>.frames.json`, the frame report's record (`report_path`, `save_report`, `report`; deleted with the result; older results have none). Which results belong together is read from three record
fields only: `filter`, `variant` (`{id, name}`) and `runID` (written only when the run had variants, shared by the project's stack and its variants): `variant_of`, `comparison_of` (project first, same run and
filter), `compared_files` ("Open with Its Variants"), `other_variant_results` ("Discard Other Variants": the other variants' results of that run in every filter, never the project's own stack nor the variant in
use), `report_candidate` (the result the Export step offers a report for). The Tauri host opens each finished stack as a window (`ResultOpener`; `stack_title`: "Stack · M31 · 48 frames", "Mosaic · M42 · 6 tiles",
`· <filter>`, variant name); the Stack window's `ResultsList.vue` lists, opens and deletes.

**Mirror for the viewer app (SIDEREA-138)** — `stack/mirror.rs`, `viewer_handoff.rs` (Mac only): after a run (`after_run`, unless the app-wide setting or `ProjectStackSettings::mirrors_results` is off)
`ProjectMirror::sync` copies per result `<name>.fits`, `<name>.jpg` (Share preset, long edge 2048, linear data auto-stretched) and its entry in `project.json` (manifest version 1, read by the viewer app `AppMobile/`
without stacking code) into `~/Library/Mobile Documents/iCloud~de~kuhlmay~siderea/Documents/<folder>/`; the folder is the sanitized project name plus ` (<FNV-1a of the original, 8 hex>)` when sanitizing changed
it, so "NGC/281" and "NGC-281" never share one. Exports (`export/`) go as `export-<name>.jpg` only (`hasFullFile` false). The open image is `current.jpg` (`viewer_handoff::update_current`).  It removes only files it wrote that no result owns. **Deleting in the viewer** (SIDEREA-149): `hiddenFileNames` wins over a result the Mac still has — `sync` reads it from disk first, neither copies
nor lists those, keeps a name only while the Mac still has that result (a later result with the same name shows again).  Unknown manifest keys stay. **Not ported**: the
report page `<name>.report.html` (no HTML renderer), the field picture `field.jpg` (an existing entry stays, none is made), `NSFileCoordinator` (needs `unsafe`; writes are single renames and the manifest is
re-read right before writing, but a phone change landing in that instant can be overwritten).

## Masters: library, project masters, listing

- `MasterLibrary` (`master_library.rs`): finished masters as FITS copies plus `index.json` (byte-compatible with the Swift format, `INDEX_VERSION` 1) in a folder the caller chooses (Tauri: setting
  `masterLibraryFolder`, `frames/masters.rs`). `add(file, name)` copies a `MASTER = T` FITS (else `NotAMaster`/`UnsupportedFrameType`); `masters()`, `master(id)`, `rename` (index only; `id` = file stem, never
  changes), `set_validity`, `remove(_all)`, `adopt` (a project master with its validity), `url_for`. A `MasterEntry` (type, camera, gain, `iso`, temperature, exposure, size, filter, `created_at` = `DATE`,
  `source_frame_count` = `NCOMBINE`, `captured_at` = `DATE-OBS`, `uses_camera_clock`, `validity` (`MasterValidity`, SIDEREA-217: nights it may be used for), `origin`) is filled from headers alone. Every call re-reads and repairs the index against the folder (missing files dropped, unlisted masters picked up, unreadable index rebuilt): the FITS files are the truth. An index from a newer
  version is neither repaired nor written (`IndexFromNewerVersion`; `masters()` lists from headers).
- Changing the folder (SIDEREA-219): a folder with an `index.json` (`holds_library`) is taken over as it is; otherwise `MasterLibrary::transfer(source, dest, moving)` copies the FITS files (never other files)
  and writes the destination index from the masters that arrived. A *different* `index.json` there → `DestinationHoldsOtherLibrary`, a newer source index → `SourceIndexFromNewerVersion`, both before anything is
  copied. It never replaces a file; with `moving` a source file goes only after every copy and the index succeeded, and only if copied or byte-identical there.
- `ProjectMasters` (`<project>/masters`): masters a run built, named by `MasterNaming` ("<name> – Dark 180 s.fits", replaced only by a build with the same name) or `master-bias|dark|flat[-set].fits`; any master the
  user puts there is listed. Files are the truth (no index; `validity.json` holds validity); an entry's `id` is `project:<file stem>`. Library and project masters take part in matching (`master_matching.rs`:
  `MasterMatcher`, `MasterSuggestion`, `MasterChoice` Accepted/Declined). `MasterListing::sections` groups a list by kind into `MasterListRow`s (`is_used_by_project`) for the Frames step's pages
  (`frames/masters.rs`); the Stack step's per-slot state (accepted with misfit text, declined, proposed with reasons, no fit, empty) is `stack/overview.rs::master_row` — accepting/declining happens there.
- "Add new masters to the library" (`ProjectStackSettings::adds_masters_to_library`) sets `add_built_masters_to` (+ `built_master_name_prefix` = project name); built masters always also go to the project's
  `masters` folder (`save_masters`); naming: `MasterNaming::saved_file_name/library_name/master_title`.

## Project run without a window and the stack queue (SIDEREA-157)

`ProjectStackRun` (`project_stack_run.rs`) is the Stack step's Start minus the UI. `perform(inputs, started_at, cancellation, update)` is the work: premade masters and variant runs resolved, log and writer,
`StackingPipeline::run` or `build_masters`, `ProjectResults::save` + the frame report record (`report/record.rs`), the final log; it ends with `Update::Finished` also when cancelled/failed. Its `Update` enum
(`Started`, `Steps`, `LogFile`, `Phase`, `Event`, `Done`, `Cancelled`, `Failed`, `Finished`) is all it tells;  `ProgressTracker`/`RunProgress::overall` make one bar (mean of the steps' shares,
unreported = 0). `Inputs` are prepared by the host: the Tauri run  (`stack/run.rs::prepare_live`) builds them from the project as the window has it, saved or not. `run(folder, bookmarks, configuration,
on_event, on_progress)` is the whole job for a project folder: `prepare` opens it, applies `StackStartBlocker` (`Failure::CannotStart`), reads the mosaic overview from stored measurements/plate solves (tiles it proposes are adopted in memory only; a blocking check → `Failure::MosaicNotReady`; it never solves), builds settings and matrix, then `perform`; the result lists files, not images. `check` is
`prepare` without running (the queue pre-checks every added folder at once);   The headless run never writes the manifest and has no typed master names.
- **Tauri host** (`stack/run.rs`): the run works on its own thread; progress arrives from pipeline threads at any rate, so the run keeps the state and a ticker emits at most five light `stack-event`s a second
  (phase, overall progress, step rows, counts of log lines and alignments) plus every phase change at once; the window fetches log/lists when a count moved, so a hidden window catches up in one call. Phases
  `idle/running/saving/done/failed/cancelled`.  `activity.rs`: an Analyze run and a stack run exclude each other (the queue waits while the main window stacks); `keep_awake.rs` keeps App Nap and sleep off during a run; `attention.rs` bounces
  the Dock when a run ends in the background.
- `StackQueue` (`stack_queue.rs`) is a pure value: entries (id, folder, name, `Status` waiting/running(fraction, step)/finished(result paths)/failed/cancelled, light count, `warnings`, timestamps); `add` refuses a
  folder that waits or runs (`folder_key`: links resolved, case-folded on macOS/Windows), `remove` refuses the running one, one running entry at most, `restored()` turns running back into waiting.
  `StackQueueStore` is the only part that touches the file (Tauri: `stack-queue.json` in the config folder; versioned, damaged or newer → empty queue). `StackQueueRunner` works through it on a worker thread
  with an injected `run` (`project_run`), one entry at a time: a failing (or panicking) entry is `failed` and the next starts, `cancel_current/cancel(id)` cancel only the running entry, `stop(after_current)`,
  `is_blocked` (polled every 500 ms) waits while the main window stacks, progress is coalesced and never goes back, `on_change` gets the whole queue after each change; callbacks run under the runner's lock
  and must not call it.  `StackQueueEstimate`: running entry `elapsed / fraction − elapsed`, waiting ones lights × `Measurement::seconds_per_light` (runs under 1 s per 100 lights were cache hits, ignored); anything
  unknown makes it `None`. Tauri `stack/queue.rs`: "stacks the saved state" for an open project with unsaved changes, refusal to open a folder the queue stacks,
  quit cancels the running entry.
