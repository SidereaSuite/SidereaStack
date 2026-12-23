# Siderea Stack

The Tauri 2 app of the Rust rewrite (epic SIDEREA-229, ticket SIDEREA-238): Vue 3, TypeScript (strict), Vite, pnpm, and the Rust
crates of the workspace behind it. Since SIDEREA-260 it is the Siderea Stack app: product name "Siderea Stack", identifier
`de.kuhlmay.siderea.stack`. While it ran next to the Swift app it was "Siderea Stack Next" (`de.kuhlmay.siderea.stack.next`); on the first
start `identifier_migration.rs` copies that identifier's folder (settings, recent projects, master library, stack queue) to the new one and
keeps the old folder. The window's `localStorage` (the copies of appearance, text size and language, the Frames preview placement, the Analyze
metric) is not taken over: the three copies are rebuilt from the settings at the first start, the other two start with their defaults.

**Why the folder is called `tauri/`, not `app/`:** macOS file systems are case-insensitive, so `app/` was the Swift app's `App/` folder.
The folder keeps its name.

## Commands

```bash
cd tauri
pnpm install
pnpm tauri dev          # the app; the dev profile optimises the compute crates (root Cargo.toml)
pnpm test               # Vitest: view maths, appearance, formatting, workflow, tile grid, icons, curves, mask, history, commands, shortcuts, menu, input
pnpm typecheck          # vue-tsc --noEmit
pnpm gen:licenses       # src/assets/third-party-licenses.json for the About window: cargo-about (../about.toml) + npm + LibRaw and IBM Plex by hand; committed, run again after a dependency changed (needs cargo-about)
cargo test -p stack-app # the settings, projects, GraXpert, edit projects, the region renderer, the workspace (tests/workspace.rs), the mask overlay, the menu, the window size, tests/app_config.rs
```

`scripts/check-rust.sh` at the repo root checks the whole workspace including `tauri/src-tauri` (`stack-app`, which may depend on every
crate, see `scripts/check-crate-deps.sh`). `pnpm tauri build --bundles app` makes an unsigned `.app` (`target/release/bundle/macos/`).

## What it does

- Opens a file with the dialog (Cmd+O, "Open..."), by drag and drop, or from the Finder; every format of `ImageFormatRegistry::app()` (SIDEREA-265):
  FITS, XISF, TIFF, PNG, JPEG and camera RAW, developed to RGB by LibRaw. "Open Raw Sensor Data…" (File menu and the RAW tile of the Image section)
  reads a RAW file as the undeveloped Bayer mosaic instead; an edit project records which way a file was read (`rawSensorData`). The registry is
  also the one GraXpert results are read with, so a TIFF result opens.
- Automatic display stretch (stack-core `DisplayStretch::auto`) per image window, switched by the "Auto" pill in the window title or View → Auto-Stretch
  (⇧⌘A), the channels linked or not by the toolbar switch or View → Linked Channels (`Workspace::set_auto_stretch`, `set_linked_channels`; the
  windows of a linked compare group follow the stretch switch); off shows the linear values. A new window starts as the settings Auto-stretch
  new images and Link channels say (`Documents::apply_settings`; Swift's defaults are off and on). Export "As displayed", the Share JPEG and
  the Export step bake in the stretch of the window as it is (`Workspace::display_stretch`, `export_step::state::Source::display`). Zoom with a pinch or Command/Ctrl and the wheel, pan by dragging, with two fingers or with the wheel, Fit (Cmd+0), 100 %
  (Cmd+1), double click toggles; the status bar shows the values of the pixel under the pointer (stack-core `PixelReadout`).
- Appearances System, Light, Dark and Red Light in the toolbar (stored in the web view's storage); the image area stays dark.
- The frame around the image (SIDEREA-249) follows the Swift app: the step bar in the title bar (Frames, Analyze, Stack, Linear, Stretch,
  Finish, Export; the open step decides the tool panel), the tool panel with the modules of the step (`stack_modules::builtin_modules()`) as
  square icon tiles, three per row, in the recommended order, and an "Image" section with Open, Export, RAW (Open Raw Sensor Data, SIDEREA-265) and GraXpert tiles (GraXpert works since SIDEREA-250) plus the capture facts and the file header window (Cmd+I).
  Frames, Analyze and Stack are placeholders until the stacking tickets; modules that combine two images (Recombine Stars, Luminance Combine)
  are offered while a second image is open and start on the first other window; Remove Stars opens its stars as a window of their own, also
  when the step is pasted (SIDEREA-266; `Documents::apply`, `resolving_images`, `open_companion` in `src-tauri/src/documents.rs`).
- The inspector draws its controls from the parameter descriptors, with no module-specific code: numbers, choices, toggles, curves (with
  the curve editor), images and spectral curves (CSV import); a histogram with markers for the levels a module names; Before/After; the mask
  choice with the paint tools (brush, eraser, size, hardness, opacity, own undo, coloured overlay painted in Rust into the tile). Dragging a
  slider runs the live preview of the session core (`stack-session`, on the shrunk image), Apply writes a history entry (through the mask),
  Cmd+Z / Shift+Cmd+Z undo and redo. The history strip shows the entries with the module icons (a click jumps there) and copies steps to
  another image (Copy Steps with check marks, Paste Steps, Shift+Cmd+V; pasting is all or nothing). Export writes TIFF 16 bit or PNG 16 bit
  (stretch baked in; Shift+Cmd+E for TIFF) through `stack_io::export`.
- **Stretch panel and crop rectangle (SIDEREA-272):** a module with a window of its own in the Swift app that names levels on the histogram
  (`isStretchModule`: Histogram Stretch, Arcsinh Stretch) gets `StretchPanel.vue` in the inspector in place of the plain histogram: the output
  histogram (of the live preview, which starts when the panel opens) and the input one with the module's transfer curve and the marker lines,
  triangle sliders under it, RGB/K · R · G · B with separate settings per channel, Autozero, "Clipped n · p %", zoom (wheel: x around the pointer,
  ⌥ + wheel: y, sideways: pan; the fine 65 536-bin histogram while zoomed in) and the LOG/LIN switch. The rules are `logic/stretchControls.ts` (a port
  of `StretchControls`, markers and channels read from the descriptors) and `logic/stretchPlot.ts` (viewport, geometry, paths), the pixels are read
  by `src-tauri/src/stretch_window.rs` (`ChannelExtremes`/`ClippingCount` in `stack-core`). Deviation: it sits in the inspector, not in a
  floating window. While Crop is open, `CropOverlay.vue` draws its four margins as a rectangle on the image (drag edges, corners, the body, draw a
  new one; 1:1, 2:3 and 3:4 keep their shape; thirds, centre cross, size plate) and writes them back to the number fields; the geometry is
  `logic/crop.ts` (a port of `CropRectangle`), the image size is the current one (`current_image_size`), and the live preview is off for Crop
  as in the Swift app. Both are drawn by pointer; the number fields are the keyboard way.
- **Image windows (SIDEREA-248):** every file opens in a window of its own on a dark surface (`canvas` colour): a 32 pt title bar with
  close, minimize, roll up and maximize, the title "name · Fit · n %", the `accent` border and `accentSoft` title bar for the active window,
  8 pt edge and corner strips that resize, a minimized bar below the surface, Tile and Cascade, nine desktops with names (switcher in the
  status bar, Ctrl+Option+1 to 9) and Move to Desktop. Every window has its own zoom, pan and session (history, preview, masks); the tools of
  the frame work on the active window, the clipboard of Copy Steps is shared. All rules (frames, z-order, states, placement, tile and
  cascade, desktops, dropped files, restore order, the session file, compare groups, blink, split divider) are in `crates/session`
  (`canvas_*.rs`, `compare_group.rs`, `comparison_split.rs`, `session_restore_order.rs`) and tested against the frozen results of the Swift core
  (`session.canvas.*` reference cases, `testdata/reference/`); the web view only draws them. The commands are in `src-tauri/src/lib.rs`, the registry of
  windows in `src-tauri/src/documents.rs`. Comparing windows: the Compare button forms a group of the windows of the desktop, Link makes
  them share zoom and position, Blink shows the images one after the other in the active window (Space holds, arrows step).
- **Session files:** Save Session (File menu) writes a `.sidereasession` folder with the arrangement (the same JSON as the Swift app) and
  one package per window; Open Session (Shift+Cmd+O, or a dropped session) restores windows, desktops, names and views. Since SIDEREA-250
  every window package is a real edit project (history, painted mask, embedded original for an image without a file; see below).
- **A Mac app on the Mac (SIDEREA-251):** one command table (`src/logic/commands.ts`: title, binding, ticket for what is not built yet) makes
  the menu bar and the key handler, so a shortcut cannot be in one and missing from the other. The bindings are those of the Swift app;
  Command on the Mac is Ctrl on Windows and Linux (`logic/shortcuts.ts` matches, shows and turns a binding into a menu accelerator; where
  Command and Control together have no Windows form the command has an `other` binding). The menu is data (`logic/menuModel.ts`): the Mac
  sends it to Rust as one message and `src-tauri/src/menu.rs` makes the native menu (app menu with About, Settings and Quit, File, Edit,
  View, Image, Frame, Stack, Window, Help); a chosen item returns as the event `menu-command`. Windows and Linux draw the same tree in the window
  (`MenuBar.vue`). The Frame menu holds the Analyze transport, or in the Frames step the commands for the selected frames (what the selection allows is
  asked from Rust, `frames.selectionFacts`); the Stack menu has Stack Variants… and Cancel Stack ⌘. from every step. Where the key and the menu both report one press, the
  first runs it (`DoubleRunGuard`).
  **Files from outside:** `bundle.fileAssociations` keeps the extensions and type identifiers of `project.yml` (`.sidereaedit`,
  `.sidereasession`, owner, packages) and offers FITS and XISF as an alternate viewer (never the default app); `RunEvent::Opened` (Finder) and
  the command line (Windows, Linux) feed `src-tauri/src/open_inbox.rs`, which holds files that arrive while the window loads. Drop onto the
  work surface works as before. **Input** (`logic/inputGestures.ts`): two fingers or the wheel move the image, a pinch (WebKit gesture
  events, or Ctrl and wheel on the other web views) zooms, Command or Option and the scroll zoom on the Mac, Ctrl and the wheel zoom
  elsewhere, Shift turns the wheel sideways. **Window:** opens at 1200 x 700 points, cut to the usable area of the screen
  (`window_fit.rs`), least size 900 x 560 scaled with the text size but never beyond the screen. **Release build:** no page context menu, and
  the keys of the web view (reload, find, print, page zoom, developer tools) do nothing (`logic/browserKeys.ts`, `browser_accelerator_keys`).
- **Start dialog, projects, settings, edit projects, GraXpert (SIDEREA-250):**
  - *Start dialog* (`StartView.vue`): shown while no project and no image is open. Continue Last Project, New Project…, Open Project…,
    Open Image…, the recent projects (path with `~`, date, "Project not available" dimmed, a button that removes the entry) and "New in
    <version>" from `docs/whats-new.md` / `docs/de/whats-new.md` (`stack_session::whats_new`, compiled into the app). A project is a folder
    with a manifest (`FrameProject`, as in the Swift app); its open windows are saved into `workspace.sidereasession` two seconds after a
    change, when the project is saved (Cmd+S) and when it is left, and come back when it is opened (`app_state.rs`, rules in
    `stack_session::ProjectWorkspacePolicy`: an automatic save waits until the saved windows are back).
  - *Settings* (Cmd+, / Ctrl+,): an own window (`#/settings`, label `settings`, own capability file) with Appearance, Text Size, Language, the
    switches of the Swift app and the master library, GraXpert and exchange folders. They are one JSON file, `settings.json`, in the app's
    config folder (`settings.rs`; a missing or broken file or value is the default). Every change is saved by Rust and sent to all windows
    (`settings-changed`); the toolbar's Appearance and Text Size use the same path. The switches that belong to features this app does not
    have yet are kept and shown, nothing reads them. Auto-stretch new images, Link channels and Preview size reach the image windows through
    `Documents::apply_settings` (at start and after every change: the first two decide how a window opened from then on starts, the size
    is read with every preview run, default 2048 like Swift); Live preview by default sets the Live Preview switch of the inspector when the
    app starts (`applySettings(…, true)`).
  - *Compute threads* (SIDEREA-256): `computeThreads` in `settings.json` (`null` = all cores, otherwise 1 up to the cores of the machine; the
    Settings window offers Automatic and 1…N, N from the `compute_cores` command). `AppState::apply_compute_threads` hands it to
    `stack_core::threads::set_limit` at startup (before any parallel work, so rayon's global pool takes the size) and after every change;
    the rayon loops (`install`) and the places with their own threads (`limit`) read it on every call, so the next calculation obeys it.
    A calculation that is already running, and a `StackingContext` or `FrameAnalyzer` that took the number when it was built, keep theirs, hence
    "Takes effect fully after a restart". `settingsSet` takes a part of the settings: `set_settings` merges it over the saved ones.
  - *First start on a Mac*: the Swift app's preferences (container plist first, then `~/Library/Preferences`) are read once (never
    written) for the settings and the recent projects; security-scoped bookmarks are dropped (`swift_import.rs`, tested with fixture files).
  - *Edit projects*: File ▸ Save Edit Project… / Open Edit Project… (or a dropped `.sidereaedit`): `EditProjectFile` in `stack-session`, the same
    package as the Swift app (`project.json` versions 1 to 3, `masks/`, `original.fits`), tested against the frozen results of
    the Swift core (`session.edit.*` reference cases). A step that was made in another program cannot be repeated:
    the window opens with the steps before it and says so.
  - *Snapshots*: Save Snapshot (Opt+Cmd+S) writes the copy next to the file without asking when that is allowed, Save Snapshot As… (Shift+Opt+Cmd+S)
    asks (`snapshot.rs`, `stack_io::snapshot_file`).
  - *GraXpert*: Image ▸ Open in GraXpert (Opt+Cmd+G, or the tile): found on the Mac (Applications), Windows (programs folders) and Linux (PATH,
    `~/.local/bin`, AppImage) or by the path in the settings (`graxpert.rs`; the program is started with an argument list, never through a
    shell). The image goes into an exchange folder, the result is waited for in the background and opens in a new window.
  - *Siderea Viewer* (Mac only, File ▸ Send to Siderea Viewer): the current image as a JPEG into the iCloud folder `Documents/<project>`
    and its `project.json` (`viewer_handoff.rs`); hidden on Windows and Linux. Tests use a temp folder.
  - *Questions before edits are discarded*: `Session::has_unsaved_edits` / `mark_saved` (stack-session, as `SidereaSession`) say which windows
    have steps or a painted mask that no export, edit project, session or project workspace holds (`Documents::unsaved_windows`, command
    `unsaved_windows`); undo back to the saved state counts as saved. The window asks (`AppDialogs.vue`, no native alert; Escape cancels, Return
    never discards) before closing such a window, removing a desktop with images (move or discard), opening a session over open windows,
    switching, creating or opening a project (New and Open after the folder was chosen), and quitting. Quit covers the window's close button
    and Cmd+Q: Rust holds them back (`quit_gate.rs`, event `quit-requested`) until the window calls `quit_app`. Quit in the app menu of the
    Mac is a command of ours, because the system's item ends the app without asking; Quit in the Dock and logging out still do (tao has no
    `applicationShouldTerminate`); then the exit event saves the project's frame changes without asking
    (`quit_gate::save_frames_on_unasked_exit`), and of the image windows only what the project's autosave wrote is kept. A failed save of the project's
    windows stops a project switch and keeps the windows.
  - All texts of these views are in `src/logic/texts.ts`, for the localisation (SIDEREA-252).
- **Development without a window in front:** `SIDEREA_NEXT_BACKGROUND=1 pnpm tauri dev` (debug builds only) starts the app as a macOS
  accessory app (no Dock icon, never active) and puts the window at the bottom, unfocused. A window behind other windows is not drawn, so
  the web view stops its timers after a while: the measurement (`SIDEREA_NEXT_BENCH`) waits through the Rust command `bench_sleep`.
  `SIDEREA_NEXT_BENCH=a.fits,b.fits,...` (several files, comma-separated) runs the multi-window measurement.
- **About** (SIDEREA-271, `components/AboutDialog.vue`, command `app.about`; the system's About panel is not used): name, version, GPL-3.0-or-later, the repository, the credits of the sky catalogs in the app's language (`stack_astrometry::credits` through the command `about_credits`), and a list of the licenses of the Rust crates, npm packages, LibRaw (LGPL 2.1) and IBM Plex Sans, loaded on demand. `src/logic/licenses.test.ts` checks the list against the allow list of `deny.toml`.
- The status bar shows file and size, CPU load and memory of the app (read through `ps`, no extra crate), the zoom and the pixel values.
- The Text Size setting (100, 115, 130, 150 %) scales the fonts and text-bound lengths live; appearances follow `DESIGN.md`.
- The live preview stays under 100 ms from slider value to tile (SIDEREA-263): the display stretch of the preview picture comes from a
  fixed sample (`src-tauri/src/sampled_statistics.rs`), the applied image and the export keep the exact one.
- Only the visible part of the image reaches the web view, in device pixels. Measurements: `PERFORMANCE.md`.

## Texts and languages (SIDEREA-252)

English and German, as in the Swift app, with the translations taken over from its String Catalogs (imported once, SIDEREA-252; the script went with the Swift code;
the JSON files are the source from then on, and new texts are written into them by hand in both languages).

| Where the text is shown | Catalog | How to use it |
|---|---|---|
| The window (Vue, TypeScript) | `tauri/src/locales/{en,de}.json` (`App/Localizable.xcstrings` plus the texts of the rewrite) | `t("Open Image…")`, `t("Frame %@ of %lld", name, count)` from `src/i18n` |
| The Rust side of the app (`tauri/src-tauri`) | the same files (`include_str!`) | `tr("…")`, `trf("…", &[&name, &count])` from `crate::l10n` |
| The core crates `io`, `modules`, `session`, `stacking` | `crates/<crate>/locales/{en,de}.json` (one per crate, as one catalog per Swift target) | `tr`, `trf`, `tr_dual` from the crate's own `src/l10n.rs` (`stack_core::l10n` holds the language, the catalog type and the lookup); stacking also has `tr_log` (the English text of a log line), `tr_en` and `tr_log_step` |

- **The key is the English text** or a symbolic key such as `files.menu.session`, exactly as in the xcstrings file. A text without a German entry
  shows in English, one without any entry shows as the key. Code does not write texts twice: it names the key.
- **Placeholders** in a value are `{1}`, `{2}`, ... (the position of the argument, 1-based, so German may reorder them), a literal brace is `{{`.
  The key still has `%@`/`%lld`; the argument order is the order in the key. A number with decimals is formatted by the caller
  (`decimalText(value, digits)` in the window, `stack_core::l10n::decimal(value, digits)` in Rust: decimal comma in German); whole numbers can be passed as they are.
- **Plural**: the window and the app catalog may hold `{ "plural": 2, "one": "…", "other": "…" }` (the counted argument by position); the catalogs
  of the core crates have plain texts only, a singular is a key of its own (`1 minute` next to `%lld minutes`).
- **A key the window translates later** is marked: `msg("…")` in TypeScript (a command table, a list of kinds; the window then calls `t(key)` with the
  `MessageKey`), `tr_key("…")` in Rust (a label Rust sends and the window shows through `translate(key)`, so it follows a change of the language
  without a new answer). A call whose key is not a literal is not allowed.
- **The check** (`cargo test -p stack-core --test localization`, scans `crates/*/src`, `tauri/src-tauri/src` and `tauri/src`, so new files are covered
  without a registration) fails on: a key of a call that is not in the catalog, a missing, empty or not translated German text, other placeholders in
  German than in English, a plural in a core crate, an unescaped brace, a call whose key is not a literal. Unused catalog entries are fine: later
  tickets (frames, stack, export) find their texts waiting.
- **Language**: Settings ▸ Language (System, English, Deutsch). "System" is the first of the system's preferred languages that the app has, English
  otherwise. The window decides it (`navigator.languages`, `pickLanguage`) and tells Rust at start and on `languagechange` (`set_system_language`);
  `AppState` turns setting plus system language into `stack_core::l10n::set_language` before it answers, and again after every `set_settings`. The
  window takes the language of the last run before its first paint (`startLanguage`) and then the one of the settings (`applySettings`); a change
  reads the module list and the desktop labels again (`refreshTranslated`), and the native menu is sent again because its titles are built with
  `t()`. Every window follows `settings-changed`. Numbers and dates the window writes itself: `decimalText`, `recentDate(…, language)`.
- **Core texts**: the names of modules, parameters and options are translated where the window gets them
  (`registry.infos_translated(&stack_modules::l10n::translate)`), so ids never change; errors, skip reasons and notes are translated where they are
  made (`tr`) and show the language of the moment.
- **What never depends on the language**: files, JSON, cache keys, manifests, CSV, the stacking log, mono readouts. A core text that goes to a file
  or a log is a `DualText` / `LogText` (localized for the screen, English for the log) or an English constant. A stacking step has a title for the
  screen (`StackingStep::name()`) and an English log name (`log_name()`): `Progress` and the step events carry both (`step`, `log_name`), and code
  that matches a step uses its id or log name, never the title. `FrameGroup::name()` and `MasterKind::name()` stay English (log, CSV, file names);
  `title()` is the localized one for screens. Dates and clock times follow the language (`stack_stacking::TextStyle::current()`: GB or DE style).
  Tests: `crates/stacking/tests/localization.rs` (a step cache, a project file and the log are the same in both languages),
  `tauri/src-tauri/tests/language.rs` (setting → core language, a settings file differs only in `language`), `src/projectLanguage.test.ts`,
  `src/logic/languageTexts.test.ts`, `src/i18n/i18n.test.ts`.
- **New text in the rewrite without a Swift counterpart**: add the key to `tauri/src/locales/en.json` and `de.json`, in the tone of the
  existing German entries (the English value is the key with `{1}`, `{2}` for `%@`/`%lld`).

## Frames step (SIDEREA-257)

The first step of a project: import and inspect frames, sessions, calibration and masters. The decisions are `stack-stacking`'s
(`FrameProject`, `FrameTable`, `CalibrationMatrix`, `SessionManager`, `MasterLibrary`); this joins them to the window and does not
change that crate.

- **Backend** (`src-tauri/src/frames/`, no Tauri types except `commands.rs`): `store.rs` (the project with its undo history, dirty and
  save), `state.rs` (`FramesState`: follows the app's open project, import worker with progress events `frames-event`, table cache
  by revision and request, the edits), `table.rs` and `views.rs` (the table and menus as DTOs), `masters.rs` (library and project
  masters, move/copy/leave empty when the folder changes), `preview.rs` (previews and the loupe with a full-resolution frame),
  `reveal.rs` (Show in Finder / Explorer / Files and the header of a frame), `zone.rs` (the system time zone), `commands.rs` (the
  thin `frames_*` commands, one per window question; the command list is in `lib.rs`).
- **Window** (`src/frames/`): `state.ts` (what the window decides: request, selection, pages of 100 rows, dialogs), `lifecycle.ts`
  (save before leaving, "Save Changes Before Quitting?"), `library.ts` (change the library folder, delete the library; used by the
  Master Library page and by the settings window), `logic/` (selection, virtual rows, request, matrix, validity, masters, loupe,
  reveal; each with tests) and `components/` (`FramesStep` and its sidebar, top bar, table, preview, menus, dialogs, matrix, session
  manager, masters pages). Texts go through `t()` (catalogs `src/locales`), Rust texts through `tr()`.
- **Time zone:** a manifest that names a zone keeps it; one that names none is read in the zone of the computer (`iana-time-zone`,
  mapped with `Zone::from_identifier`, UTC when unknown) and a new project writes it, like the Swift app's `TimeZone.current`. The
  app asks the system once (`FramesState::new(library, zone)`, `AppState::with_time_zone`), so the tests pass a zone of their own.
- **Tests:** `cargo test -p stack-app` (`tests/frames_state.rs`, `frames_sessions.rs`, `frames_masters.rs`, `frames_preview.rs`,
  `frames_reveal.rs`; temp folders and tiny synthetic FITS files from `tests/frames_support/`, never real data) and
  `pnpm --dir tauri test` (`src/frames/**`, `src/projectQuit.test.ts` for quitting with unsaved frames and unsaved images).
- **Performance:** `cargo test --release -p stack-app --test frames_perf -- --ignored --nocapture` (5,000 tiny FITS files). Measured
  on the Mac, release: import 229 ms, first table 114 ms, a sort 108–112 ms, a page of 100 rows plus all URLs 0.3–0.5 ms, snapshot
  13 ms. In a browser against a mocked backend: 26 DOM rows for 5,000 frames, 16.6 ms per scroll step (18.5 worst).
- **Deviations from the Swift app:** Show in Explorer selects one file (Explorer cannot select several) and Show in Files opens
  the folder of the first one; only the Mac selects them all. Delete Library does not yet wait for a running stack
  (no stack runs in this app yet). Left to SIDEREA-259: the skip and alignment notes in the table (`ParkedFrameNotes`; they are
  results of a stacking run, so there is nothing to show without one), the Results page, Review Selected Frames, the Stack and
  Analyze warnings, Try as Variant and mosaic tiles.

## Analyze and Export steps (SIDEREA-259)

Two pages of an open project next to the Frames step (Analyze needs a project; Export also works on the image that is open). The
decisions are the crates' (`stack-stacking`: `FrameAnalyzer`, `FrameTable`, `NightChart`, the reference solver and the frame report;
`stack-io`: export writers, the overlay and its presets; `stack-astrometry`: the catalogs); this joins them to the window.

- **Backend** (`src-tauri/src/analyze/`): `access.rs` (`ProjectAccess`: the store of the Frames step on loan; `frames_access.rs` is the
  app's adapter over `FramesState::with_project_store`, the tests use a bare store in a mutex), `state.rs` (`AnalyzeState`: the
  analysis on a thread of its own with progress events `analyze-event`, the table cache, edits, the previews, `RunNotes` for what only a
  stack run knows), `table.rs`, `chart.rs` (the night chart as numbers, limit line), `preview.rs` (previews, thumbnails, loupe; frames of
  one kind share a stretch), `field.rs` (plate solve of the reference, objects and labels), `commands.rs` (the `analyze_*` commands).
  `src-tauri/src/export_step/`: `state.rs` (options, overview and size estimate, write, preview with the overlay, overlay and presets),
  `report.rs` (frame report as PDF and CSV), `commands.rs` (the `export_*` commands). `src-tauri/src/catalogs.rs` finds the sky catalogs
  (`crates/astrometry/catalogs/` in a development run, the bundled `catalogs/` resource in the built app).
- **Busy state:** `stack::activity::Activity` (part of the Stack step) is the one gate: an analysis refuses to measure while a stack runs
  or the queue stacks the project, and says why in the top bar. The analysis uses `FrameAnalyzer` and saves into `cache/analysis`.
- **Window** (`src/analyze/`, `src/export/`): `state.ts` of each page (what the window decides), `logic/` (chart geometry, review,
  overlay editing, sizes; with tests), `components/`. Pictures are binary IPC answers (a few 32-bit numbers, then RGBA). The night chart
  is SVG drawn here (no chart library) with a text summary and a spoken name for each point; every action has a keyboard way.
  **Transport** (SIDEREA-270, `AnalyzeTransport.vue`, `analyze/logic/transport.ts`): Previous, Play/Pause, Next, a speed of 1 to 8 frames per second
  and Skip excluded, as in Swift; playback wraps at the end and ends when no other frame is left to show. ← → Space X (no modifier) act while the
  table or the image has the focus (the loupe moves with ⌥ and the arrows, which since SIDEREA-275 are the commands View → Move Loupe: `whileEnabled` commands, taken only while a loupe is open, so the pixel crosshair of an image and the words of a text field keep the key otherwise; View → Loupe at Center ⌥⌘L opens it; the spot is `analyze.loupe`); the Frame menu (⌘[ ⌘] ⇧⌘P ⌘E) works anywhere in the
  step. The preview keeps the pictures around the shown frame ready (`AnalyzePreview.vue`: 2 ahead while stepping, 6 while playing).
- **Export rules:** a file is never replaced without the question (Cancel / Replace / Keep Both); the question takes the focus on Keep
  Both, so Return keeps both. The overlay is burned into the exported picture only, never into the project's FITS result.
- **Tests:** `cargo test -p stack-app --test analyze_state --test export_step`, the catalog finder in `catalogs.rs`, and Vitest in
  `src/analyze/logic/`, `src/export/logic/` (temp folders and tiny synthetic FITS files, never real data).
- **Deviations from the Swift app:** no HTML report (the Rust core writes PDF and CSV); the overlay text editor offers only the bundled
  IBM Plex Sans (the core draws with it on every platform), so there is no font picker; the Analyze table's skip, aligned-stars and tile columns show what a stack run reports through `AnalyzeState::set_notes_source`.
- **Remembered and wired:** the export options are kept like Swift's `exportSettings` (key `exportSettings`, the Swift JSON format; Share
  when nothing or something unreadable is stored; taken over by the one-time import of the Swift preferences; `AppState` is the
  `OptionsMemory`). Review Selected Frames is an entry of the Frames menu (`reviewInAnalyze` in `FramesStep.vue`).
- **Overlay on the preview:** the preview picture is drawn in Rust with the overlay burned in; `export_overlay_layout` answers where
  the blocks lie on that picture (`OverlayLayout`). `PreviewOverlay.vue` lays an interaction layer over the canvas like Swift's
  `ExportPreviewOverlayLayer`: pick up and drag a block (margins change, never the anchor, `movedPlacement`), arrow keys 0.1 % (Shift
  1 %), Tab / Shift-Tab select the next / previous block, the selected block is outlined at once and the picture catches up when it
  has been drawn again. A drag sends only the latest overlay (`pushOverlay`). Not done: VoiceOver actions of the Swift layer (the
  layer is a focusable application region with a live text of the selection).

## Stack step (SIDEREA-259, part B)

The Stack step of an open project: settings, checks, the run with progress and log, the queue, variants, results, the mosaic section and
the readout of the machine. The decisions are `stack-stacking`'s (`ProjectStackRun`, `StackQueueRunner`, `FrameProject::variant_*`); this
joins them to the window. State modules have no Tauri types (only `stack/commands.rs` has).

- **Rust** (`src-tauri/src/stack/`): `activity` (one gate: an analysis and a stack run never work on the project together; the queue is a
  separate flag and waits while the main window stacks), `host` (`ProjectHost`: the open project as a copy, edits applied under the Frames
  step's lock only after the files were read; `AccessHost` over the Frames store, `StoreHost` for tests), `overview` (settings column,
  checks, masters block, Start blocker, space warning from SIDEREA-110), `mosaic` (tile tables, checks, map), `run` (the run on a thread
  of its own, see below), `queue` (the queue service over `StackQueueRunner`, kept in `stack-queue.json` of the config folder), `variants`,
  `results`, `state` (what the window asks for), `commands` (the thin Tauri layer), `keep_awake` (macOS `NSProcessInfo` activity, safe
  API only; other systems just run). `src-tauri/src/monitor/`: CPU (share of all cores), memory and the free space of the project's disk
  with `sysinfo` (minimal features), only sampled when asked.
- **A long run keeps going when the window is hidden or minimized.** The run is on its own thread inside a user-initiated activity (no App
  Nap, no idle sleep); the queue holds one for as long as it works. The window gets at most five light events a second (`stack-event`:
  phase, overall progress, steps, the counts of log lines and alignments) and fetches the log by increments (`stack_run_details(logFrom)`),
  so it never floods the IPC and a window that comes back (`visibilitychange`, `focus`) asks once and gets everything it missed. Results
  the run opens are taken once by that call and adopted from any step (`StackQuestions.vue` listens for as long as the window lives).
- **Quitting and switching.** `stack_guard` answers the lines of the quit question (a run, a queue that works or waits) and the refusal to
  switch projects; `src/stack/lifecycle.ts` joins both to `quitApp` and `leaveProject` in `projectState.ts`. Quit cancels what runs and waits
  until it has stopped, so no half result stays in the project (the crate writes results only when they are whole).
- **Window** (`src/stack/`, `src/monitor/`): `StackStep` with top bar, overview, settings column, run panel, queue dialog, variants dialog,
  results list, mosaic section; `ResourceReadout` samples every two seconds only while shown and visible (`monitor/sampler.ts`). Start is
  ⌘Return, Cancel ⌘. (Ctrl on Windows and Linux); Return never triggers a destructive action; progress is a plain bar and one polite live
  region speaks only the start and the ends of a run.
- **Tests:** `cargo test -p stack-app` (`tests/stack_run.rs` end to end: project folder, run, result file, window; a cancelled run leaves
  no result; `stack_queue.rs`, `stack_state.rs`; temp folders and tiny synthetic FITS files from `tests/stack_support/`, never real data)
  and `pnpm --dir tauri test` (`src/stack/**`, `src/monitor/**`).
- **Variants.** "Try as Variant…" (context menu of a calibration cell in the Frames step's dialog) makes a variant for that cell and opens
  the Variants dialog on it; "Use This Variant" and "Discard Other Variants" sit in the compare strip of a variant's result window (the
  strip also shows for a lone variant result, and the results of one run open as a comparison group from the results list). What the
  adoption could not take over is asked and told in alert dialogs; Return never confirms the discard (Cancel is the primary button).
- **Notes in the tables.** The run hands its skip and alignment notes to the Frames and Analyze tables (`StackRunner::with_notes_sink`,
  `FramesState::set_run_notes`, `AnalyzeState::set_notes_source`); the Frames table has the Tile column and "Set Tile" in mosaic mode; the
  master library cannot be deleted during a run; a project the queue is stacking cannot be opened (`project_open`).
- **Queue everywhere.** File ▸ Add to Stack Queue… and Window ▸ Stack Queue (`file.addToStackQueue`, `window.stackQueue`); the dialog is
  mounted in `StackQuestions.vue`, so it shows over every step, and project folders dropped on the window while it is open join the queue
  (`openFromOutside.ts`).
- **Run attention** (`stack/attention.rs`, Swift `RunAttention`): when a run (or the queue, once nothing waits) ends while no window of the
  app is focused, the Dock icon gets a badge (✓ or !) and one bounce (`set_badge_label`, `request_user_attention`); the next focus clears it
  (`stack_attention_clear`). Windows and Linux get the taskbar flash of `request_user_attention`; the badge exists on macOS only (Tauri).
  A cancelled run says nothing.
- **Mirror to iCloud Drive** (`stack/mirror.rs`, next to `viewer_handoff.rs`; Swift `ProjectMirror.sync`, `ResultsMirror`): after a run and
  after a queue entry, results, their preview JPEGs, the exports (as previews), `project.json` with unknown keys kept, the viewer's
  deletions (`hiddenFileNames`) honored, one writer at a time (`WRITE_LOCK`, shared with `update_current`). The switch shows only on a Mac
  with the iCloud folder. Tests (`tests/stack_mirror.rs`) use temp folders only. **Not done:** the frame report page (no HTML renderer for
  the record in the crates), the field picture (`FieldImage`), and `NSFileCoordinator`, which needs `unsafe` (forbidden here): the
  manifest is read again right before it is written, but a change the phone makes inside that last instant can still be overwritten.
- **Deviations from the Swift app:** Tile solving of a mosaic reads the solves the Analyze step stored; the Stack step does not start a
  solve (`TileSolveModel` is not ported: it needs a queue over `ReferenceSolver` and `PlateSolver::from_catalogs`, and the overview's
  `pending` map). The master rows show no "Show Frames" list. The queue is a dialog, not a window of its own. "Try as Variant…" opens the
  Variants dialog on the Stack step instead of a sheet over the Frames step. The Analyze table's Tile column stays empty (tiles are
  computed in the Frames table only). The frame report mirrored to the phone is missing (see above), although the setting's hint names it.
- **`prepare_live`** (`stack/run.rs`) repeats what `ProjectStackRun::prepare` does after `FrameProject::open`, so the window can stack its
  open (possibly unsaved) project; `tests/stack_prepare.rs` compares both field by field. The crate should offer
  `ProjectStackRun::prepare_project(project, &folder, &configuration, typed_names)`, which `prepare` then calls; `prepare_live` goes.

## Help (SIDEREA-258)

The user documentation of `docs/` (VitePress, English and German) is the app's offline help.

- **Bundled**: `tauri.conf.json` lists `"../../docs/.vitepress/dist": "help"` in `bundle.resources`, and `beforeBuildCommand` builds the docs before the
  front end. `build.rs` creates an empty `docs/.vitepress/dist` when there is none, so `cargo build` and the tests work without a docs build.
- **Served** by the custom scheme `siderea-help` (`siderea-help://localhost/…`, on Windows `http://siderea-help.localhost/…`) from `src/help/files.rs`:
  clean URLs, `404.html` for a missing page, no path outside the site, Red Light injected into the page. The root is the bundled `help` folder, in
  a development run `docs/.vitepress/dist` of the checkout; with neither, the window says how to build the docs.
- **Opened** in one window (`help`, `src/help/window.rs`) by the command `help_open` with a topic (`src/help/pages.rs`: home, what's new, a module, a
  step). Links that leave the docs open in the browser, new windows are denied. Opened by the Help menu, `HelpButton.vue` (steps, module settings) and
  "See All Changes" on the start page; the window title follows the language setting.
- **Back, Forward, Find** (SIDEREA-276, `src/help/bridge.rs`, `bridge.js`): the pages have no IPC, so a script that `with_bridge` puts into every page
  reports the window's history (Navigation API, else counted entries in `history.state`) to `siderea-help://localhost/__help/state`, which the scheme
  handler answers itself; Rust keeps it with the focus in `HelpWindowState` and emits `help-state` to the main window, which makes the Help menu from it
  (`logic/help.ts` `helpKeysActing`: on the Mac only while the help window is key, and the Frame menu gives ⌘[ ⌘] up meanwhile; elsewhere while it is
  open). The items run `help_action`, which evals `history.back()`, `history.forward()` or `__helpFind` (opens the docs' local search) in the page.
  On Windows and Linux the same script takes Alt+←/→ and Ctrl+F in the help window; on the Mac the system menu has the keys. The commands carry
  `scope: "help"`, so the key handler of the main window never takes them.
- **Tests**: `tests/help_bridge.rs`, `src/logic/helpBridge.test.ts` (runs `bridge.js` against a stand-in page), `tests/help_pages.rs` (the topic → page mapping, pinned against the Swift `HelpPage` (tag `v0.9.1`), and that every page and anchor exists in both languages),
  `tests/help_files.rs` (path → file), `tests/help_window.rs` (URLs, browser commands); `src/logic/help.test.ts`, `src/help.test.ts` in the window.
- **Looking at it**: in a debug build `SIDEREA_NEXT_HELP_PAGE=de/guide/window cargo run -p stack-app` opens the help window on that page at start.

## Carbon tokens

`src/styles/carbon-tokens.css` is generated: `scripts/sync-carbon.sh` (repo root) copies `dist/carbon.css` of `../SidereaDesign` into it,
next to the viewer's Swift and the docs copies. Never edit it by hand.

## Layout

| Path | What |
|---|---|
| `src/logic/` | Pure functions with tests: `viewport.ts` (zoom, pan, fit, tile request, live transform), `theme.ts`, `format.ts` |
| `src/state.ts`, `src/api.ts` | The window's state and one function per Rust command |
| `src/components/` | `ImageView.vue` (canvas, tile loop, pointer of one window), `Surface.vue`, `ImageWindow.vue`, `CompareStrip.vue`, `MinimizedBar.vue`, `DesktopSwitcher.vue`, `Toolbar.vue`, `StatusBar.vue` |
| `src/commands.ts`, `src/logic/commands.ts` | The command table, what each command does at run time, the menu and the keys (`shortcuts.ts`, `keymap.ts`, `menuModel.ts`, `platform.ts`, `inputGestures.ts`, `browserKeys.ts`, each with tests) |
| `src-tauri/src/menu.rs`, `open_inbox.rs`, `window_fit.rs` | The native menu from the menu data, the files the system opens, the window size on the screen |
| `src/logic/canvas.ts` | Window DTOs, resize by edge, title text, view state of the session file (with tests) |
| `src/devBench.ts` | The scripted measurement (development builds only, `SIDEREA_NEXT_BENCH`) |
| `src-tauri/src/workspace.rs` | The open image: session, picture shown (image or live preview), export; no Tauri types, tested in `tests/workspace.rs` (also against the frozen reference results) |
| `src/logic/` (frame) | `workflow.ts` (steps, order), `squareTileGrid.ts`, `moduleIcons.ts` (layer table), `scale.ts` (Text Size), `curves.ts`, `mask.ts`, `histogram.ts`, `parameters.ts`, `history.ts`, each with tests |
| `src/components/` (frame) | `StepBar`, `ToolPanel`, `ImageSection`, `ModuleTileGrid`, `TileGrid`, `SquareTile`, `Icon`, `ModuleIcon`, `Inspector`, `NumberControl`, `CurveEditor`, `SpectralCurveControl`, `MaskControl`, `HistogramView`, `HistoryStrip`, `CopyStepsDialog`, `HeaderDialog` |
| `src/assets/` | The SVG icons (`icons/` single colour, `module-icons/` coloured layers), drawn here directly on the 16-unit grid with a 1.5 stroke (DESIGN.md); `iconFiles.ts` maps names to URLs |
| `src/styles/icons.css`, `layout.css` | The module icon colours per appearance, the lengths of the frame that the tokens do not name |
| `src-tauri/src/documents.rs` | The open windows: one workspace each, desktops, compare groups, blink, session save and restore; no Tauri types, tested in `tests/documents.rs` |
| `src-tauri/src/lib.rs` | Commands: `open_path`, `render_view`, `pixel_at`, the session commands (preview, apply, undo, masks, copy and paste, header, usage) and the dev-only `bench_*` |
| `src-tauri/src/app_commands.rs`, `app_state.rs` | The commands of SIDEREA-250 (settings, projects, edit projects, snapshots, GraXpert, Viewer, What's new) and the state they share (settings file, recent projects, open project) |
| `src-tauri/src/settings.rs`, `swift_import.rs`, `graxpert.rs`, `snapshot.rs`, `viewer_handoff.rs` | The settings file, the take-over of the Swift preferences, finding and starting GraXpert, the snapshot names, the hand-over to Siderea Viewer; tested in `tests/settings.rs`, `graxpert.rs`, `viewer_handoff.rs`, `edit_projects.rs`, `edit_project_reference.rs` |
| `src/projectState.ts`, `src/logic/settings.ts`, `src/logic/texts.ts` | The window's side of them, the settings shape and path rules, the collected texts |
| `src/components/` (SIDEREA-250) | `StartView`, `SettingsView`, `AppDialogs` (snapshot dialog, GraXpert not found) |
| `src-tauri/src/mask_overlay.rs` | The painted mask laid over a tile in its tint |
| `src-tauri/src/view.rs` | Pyramid (eager or lazy) and region renderer (`render_rgba`) |
| `src-tauri/src/sampled_statistics.rs` | Median and MAD from a fixed sample, for the stretch of the live preview picture |
| `src-tauri/examples/gen_fits.rs` | Writes synthetic FITS files of any size for the measurements |

## Taken from Siderea Planets and Siderea Show

Same author, GPL-3.0-or-later; both live next to this repository.

- **Show, image view:** the zoom and pan maths `src/logic/viewport.ts` and its tests are copied unchanged (`fitView`, `zoomAt`, `actualSize`,
  `clampPan`, `renderRequest`, `liveTransform`, `tileCssSize`, `wheelFactor`); the idea of `ImageView.vue` (a canvas with the last tile
  moved by a CSS transform until the sharp one arrives, the pixel ratio watched through a media query, a ResizeObserver for the area)
  and the region renderer `src-tauri/src/view.rs`, ported from Show's `crates/core/src/render.rs`: the pyramid by 2x2 box means, the
  taps per axis (nearest from 100 %, area weights below), the transparent area outside the image. It differs by running on
  stack-core's `ImageBuffer`, `DisplayStretch` and `display_rgba8` instead of Show's own stretch tables, and by having no channel
  views, no debayer and no `Normaliser`.
- **Show, bridge to Rust:** the raw `tauri::ipc::Response` for the tile (no JSON, no header), a `CommandError` that rejects with a text, blocking
  work in `spawn_blocking`, the capability and CSP files, the Vite and Tauri configuration (fixed port, `strictPort`, `devCsp`);
  dropped files through `getCurrentWebview().onDragDropEvent`. Left out: the epoch and "newest request wins" bookkeeping on the Rust
  side (the window sends one request at a time and checks the image generation), settings, folder browsing, comparison, export,
  updater.
- **Show, theme switching:** `data-theme` on `<html>`, following `prefers-color-scheme`, `imageAreaTheme` (the image area stays dark and
  follows only Red Light). Instead of Show's System-or-Red-Light switch there are four choices (System, Light, Dark, Red Light) in a
  segmented control, kept in `localStorage`.
- **Planets:** the layout of the Tauri project (`src-tauri` as a member of the root workspace, `stack_app_lib` plus `main.rs`, the
  `[profile.dev.package.*] opt-level = 3` entries so the dev build of the compute crates is fast) and the idea of a dev-only bench
  command (`bench_*`) that the window drives.
