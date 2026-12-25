# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

**Code index: `.claude/CODE_INDEX.md`** — read it first to find where something lives (entry points, task → files,
and a generated map of every Rust crate file, the Tauri app and the viewer with their public items) instead of searching.
After adding, removing or renaming files or top-level public items, run `scripts/code-index.sh` and commit the updated index with the change.

## Project

**Siderea Stack** — a desktop app for stacking and processing astrophotography images ("Siderea" is the umbrella brand of an app suite;
the iPhone/iPad app is **Siderea Viewer**, SIDEREA-210). Inspired by professional astro processing tools, deliberately much smaller.
The core design goal: **new processing functions must be cheap to add** (one file plus one registry line, no UI code).

Since SIDEREA-260 the app is the **Rust + Tauri** app: Rust crates in `crates/` (the computation, file formats, sessions, stacking) and a
Tauri 2 + Vue 3 window in `tauri/`. It runs on macOS, Windows and Linux from one code base. The earlier Swift Mac app (SwiftUI), the WinUI
Windows app and the Swift package behind them are gone from `main`; their last state is the tag **`v0.9.1`** (the "Swift reference" the
Rust code was ported and measured against). Only the iPhone/iPad viewer stays Swift.

- Jira: project key `SIDEREA` (the instance and tools are in the global instructions).
  Epics: SIDEREA-1 Bildansicht, SIDEREA-2 Stacking (holds the agreed stacking decisions), SIDEREA-229 the Rust rewrite.
  Tickets are written in German.
- **Docs per ticket**: user documentation lives in `docs/` (VitePress, English + German), published as a
  website (https://docs.siderea.de, Dokploy) and bundled into the app as offline help. A ticket that changes what users see or do updates both
  languages in the same commit and adds its line to the "What's new" page (`docs/whats-new.md`) — rules in `docs/README.md`.
- CI (SIDEREA-262): `.github/workflows/ci.yml` checks every push and pull request on macOS, Windows and Linux (the repository is public, so
  the runners are free). Still run `scripts/check-rust.sh` locally before a commit; keep tests focused on pixel math and file formats rather
  than broad coverage. The local branch `windows-ci` holds an older plan for this and is left alone.
- GitHub: `SidereaSuite/SidereaStack`, **public** (GPL-3.0-or-later) since SIDEREA-261, with a fresh history. The private history up to then
  lives in `SidereaSuite/SidereaStack-history` (remote `history`, read only). Commits use the GitHub noreply address.
- "Stackr" was the original working title, dropped because the name is taken.
  The desktop app is "Siderea Stack" (Tauri product name, bundle id `de.kuhlmay.siderea.stack`, `Siderea Stack.app`; until SIDEREA-260 the
  Tauri build ran next to the Swift app as "Siderea Stack Next", `de.kuhlmay.siderea.stack.next`, and `identifier_migration.rs` copies its folder
  on the first start). The viewer is "Siderea Viewer" (target and scheme `SidereaViewer`, bundle id `de.kuhlmay.siderea.viewer`); it has its own small
  Swift package `SidereaViewerKit` (SIDEREA-233). Kept on purpose from the old name: the iCloud container `iCloud.de.kuhlmay.siderea`
  (folder iCloud Drive/Siderea, shared by both apps), the UTType identifiers, file extensions, `Application Support/Siderea` folder names.
- Versions are `1.x`; the release tag is `v<version>`, checked by `scripts/check-version.sh`. Pushing it runs `.github/workflows/release.yml`:
  signed and notarized macOS dmg and `.app.tar.gz`, Windows setup and portable ZIP (unsigned), Linux AppImage and `.deb`, `SHA256SUMS.txt` and
  `latest.json`, all in a **draft** release that Philipp publishes. Tags only after Philipp's OK. Details and secrets: `docs/release.md`;
  `scripts/package-tauri.sh` still builds the Mac disk image locally.
- **Siderea Launcher** installs and updates the app from `latest.json` (`.../releases/latest/download/latest.json`) and checks the
  signatures against the public key in its `catalog.json`. The updater key (secret `TAURI_SIGNING_PRIVATE_KEY`, public half in
  `tauri/src-tauri/tauri.release.conf.json`) must never change, and the shape of `latest.json` must stay, or installed launchers refuse every
  Stack update.

## Tech stack

- **Rust** (edition 2024, toolchain pinned in `rust-toolchain.toml`), one Cargo workspace: `crates/*` and `tauri/src-tauri` (`stack-app`).
  Pixel math is plain Rust on the CPU with rayon (portable); SIMD or GPU paths only where profiling shows a bottleneck, always with a portable fallback.
  The workspace forbids `unsafe` (`[workspace.lints]`); only `stack-libraw` (vendored LibRaw, `crates/libraw/vendor/LibRaw`) may have it.
- **Tauri 2 + Vue 3 + TypeScript (strict) + Vite**, pnpm, tests with Vitest, in `tauri/` (not `app/`: `app/` would be the old Swift `App/` on case-insensitive macOS)
- Own FITS and XISF readers/writers, TIFF/PNG/JPEG through Rust crates, camera RAW through LibRaw (`stack-io` → `stack-libraw`)
- Docs: VitePress 1.6 in `docs/` (pnpm), Carbon theme in `docs/.vitepress/theme/carbon.css`
- **Viewer app** (iOS, Swift 6, SwiftUI, XcodeGen `project.yml`, generated `.xcodeproj` gitignored): `AppMobile/` + `Packages/SidereaViewerKit`
- UI language English, localized in both languages: the crates and the window have `locales/{en,de}.json` catalogs (`crates/<crate>/locales/`,
  `tauri/src/locales/`), checked by `crates/core/tests/localization.rs` (missing or empty German values,
  placeholders that differ between the two); the rules are in `tauri/README.md`. A key is the English text, except symbolic keys where the same English
  word gets an entry per place so it can be translated differently later. The viewer uses String Catalogs: `AppMobile/Localizable.xcstrings` and
  `Packages/SidereaViewerKit/Sources/SidereaViewerKit/Resources/Localizable.xcstrings`; its `LocalizationTests` checks both (missing or empty German
  values, placeholder parity). Catalog credits (`stack_astrometry::credits`) are attributions kept as an English and a German string next to
  the sources they name, not locale entries; a test checks that both name every source.

## Commands

```bash
scripts/check-rust.sh                               # the whole Rust workspace: fmt, clippy -D warnings, tests, crate dependency rule (SIDEREA-231)
cargo test --workspace                              # tests of the Rust crates; `cargo deny check` checks licences and advisories
cargo test -p stack-stacking                        # one crate; add a test name to filter
pnpm --dir tauri install                            # once; then:
pnpm --dir tauri tauri dev                          # the app (the dev profile optimises the compute crates)
pnpm --dir tauri test / typecheck                   # Vitest / vue-tsc; cargo test -p stack-app for the Rust side of the app
scripts/install-tauri.sh [<ref>]                    # Release build of the Tauri app (origin/main or <ref>) → /Applications/Siderea Stack.app
                                                    # (own worktree, cargo target in ~/Library/Caches/Siderea-tauri.noindex, ad hoc signed)
scripts/package-tauri.sh <version>                  # notarized universal disk image of tag v<version> → releases/<version>/ (Developer ID; setup in the release skill)
scripts/check-version.sh [<tag>]                    # Cargo.toml, Cargo.lock, tauri/package.json, tauri.conf.json (and the tag) name the same version
scripts/tauri-icon.sh                               # Design/AppIcon/AppIcon.icon → tauri/src-tauri/icons/ (run when the icon changes)
scripts/sync-carbon.sh                              # copy the generated Carbon tokens from ../SidereaDesign (CSS, Swift of the viewer, docs); never edit the copies
cargo run --release -p stack-benchmark -- --json out.json [--threads N]   # timings of the pixel math on synthetic 24 MP data; always release
cargo test --release -p stack-stacking --test pipeline_benchmark -- --ignored --nocapture   # the Rust pipeline (20 frames × 24 MP)
cargo run -p stack-astrometry --bin build-catalog   # rebuild the sky catalogs in crates/astrometry/catalogs/ (scripts/build-catalog/README.md)

xcodegen generate                                   # the viewer: after editing project.yml or adding/removing files in AppMobile/
xcodebuild -project SidereaStack.xcodeproj -scheme SidereaViewer -destination 'generic/platform=iOS Simulator' \
  -derivedDataPath build.noindex CODE_SIGNING_ALLOWED=NO build   # CLI build check of the viewer (SIDEREA-138; builds against Packages/SidereaViewerKit only)
swift test --package-path Packages/SidereaViewerKit   # tests of the viewer's own package (SIDEREA-233, ~30 s, one slow memory test)
scripts/install-ios.sh                              # Release build of origin/main → the development iPhone (SIDEREA_IOS_DEVICE=<udid|name> picks another device; an unreachable one is skipped)

pnpm --dir docs dev                                 # docs site with hot reload
pnpm --dir docs build                               # → docs/.vitepress/dist, bundled into the app as Help
```

The Tauri build (`beforeBuildCommand`) builds the docs it bundles as help and the front end.

## Architecture

Where each file lives: `.claude/CODE_INDEX.md`. Details per area: `.claude/architecture/` (table below).

### Crates (`crates/`, SIDEREA-229)

| Crate | What |
|---|---|
| `stack-core` (`core`) | `ImageBuffer`, metadata, WCS, the `ProcessingModule` trait and parameters, pixel math (stretch, histogram, statistics, star detection, resampling, debayer, deconvolution, …), `threads`, `l10n` |
| `stack-io` (`io`) | readers/writers per format (FITS, XISF, TIFF/PNG/JPEG, camera RAW), `ImageFormatRegistry`, export, file header, snapshot files |
| `stack-modules` (`modules`) | the built-in processing modules and `builtin_modules()` |
| `stack-astrometry` (`astrometry`) | sky catalogs, plate solving, coordinate maths, overlays, the `build-catalog` binary |
| `stack-session` (`session`) | history/undo, live preview orchestration, edit projects, image windows (canvas layout, desktops, session file), compare groups |
| `stack-stacking` (`stacking`) | the stacking pipeline (calibration, debayer, alignment, trails, integration), frame projects and analysis, sessions, masters, mosaic, reports, queue |
| `stack-libraw` (`libraw`) | vendored LibRaw 0.22.2 (`vendor/LibRaw`, unmodified, never edit; dual-licensed, used under the LGPL 2.1, which combines with the GPL 3.0) and its shim; the only crate with unsafe code |
| `stack-reference` (`reference`) | loads and compares the frozen reference results in `testdata/reference/` (dev-dependency only) |
| `stack-benchmark` (`benchmark`) | timings of the pixel math and the pipeline (`crates/benchmark/README.md`) |
| `stack-app` (`tauri/src-tauri`) | the Tauri app: commands, state, menu, windows; may use every crate |

Dependency rule, enforced by `scripts/check-crate-deps.sh`: `stack-core` depends on nothing; `stack-io` on core + libraw; `stack-session` on core + io;
`stack-modules` and `stack-astrometry` only on core and never on each other; `stack-stacking` on core + io + astrometry (it reads and writes frames,
so it is not a module). Modules must not read files, readers must not process. Every crate builds on macOS, Windows and Linux.

**Threads:** every parallel calculation obeys one limit, `stack_core::threads` (the app's "Compute threads" setting; all cores by default):
rayon loops run inside `threads::install`, code that spawns its own threads asks `threads::limit()`, never `available_parallelism`.

**Reference data:** `testdata/reference/small` (committed) holds results of the Swift core (tag `v0.9.1`) for fixed synthetic inputs; Rust tests load them
through `stack-reference` and compare. The generator is gone with the Swift code, so the sets are frozen and no new case can be added. `testdata/reference/large` (110 MB)
is git-ignored and local only; tests that need it skip when it is missing. `testdata/raw/` holds a small RAW fixture. Details: `testdata/reference/README.md`.

### ImageBuffer — the one pixel format

Linear **f32, planar** (all of channel 0, then channel 1, …), rows top-down, 1 (mono) or 3 (RGB) channels (`stack-core` `image_buffer.rs`).
Values are nominally 0…1 but may leave that range mid-pipeline; only the display and export code clamps (`display.rs`, `stack-io` export).
Every reader converts into this, every module consumes and returns it. `ImageMetadata` rides along (Bayer pattern, exposure, frame type, gain,
electron gain, ISO, sensor temperature, filter, DATE-OBS, plus raw header cards); modules keep it by starting from a clone of the input — a test checks every builtin module.

### Processing modules — the extension point

A module is a struct implementing `ProcessingModule` (`crates/core/src/module.rs`); it has no UI, the inspector renders controls from its `ParameterDescriptor`s
(`parameters.rs`). Adding one is a file in `crates/modules/src/` plus a line in `builtin_modules()` (`lib.rs`). Hard rules: `id` is `builtin.<kebab-name>` and never changes once
released; user-facing strings come from the crate's `locales/{en,de}.json`. The step (workflow order), parameter kinds, categories, `pixels`/`logarithmic` parameters, icon
and docs page: `crates/modules/ADDING_A_MODULE.md` — **read it before adding or changing a module** — and `.claude/architecture/processing-modules.md`.

### File formats

`ImageFormatRegistry` (`crates/io/src/format.rs`) maps lowercase extensions to readers/writers: `portable()` (FITS, XISF), `standard()` (portable + TIFF/PNG/JPEG),
`app()` (+ camera RAW, what the app opens), `raw_sensor()` (FITS + the undeveloped Bayer mosaic from LibRaw). Per-format details (FITS, world coordinates, pointing
hints, RAW, XISF, file header): `.claude/architecture/file-formats.md` — **read it before changing a reader, writer or header field.** Any geometry-changing
operation must keep `ImageMetadata.wcs` in step (`remapped`) or remove it (`remove_world_coordinates`).

### The Tauri app (`tauri/`)

Rust side `tauri/src-tauri/src/` (`stack-app`): `lib.rs` (commands, setup), `app_state.rs`, `documents.rs` (registry of image windows), `workspace.rs`, `settings.rs`, `menu.rs`,
`view.rs` (region renderer), and the step modules `frames/`, `analyze/`, `stack/`, `export_step/`, `monitor/`, `help/`. Window side `tauri/src/`: `App.vue`, `components/`, `logic/` (pure rules, with Vitest
tests next to them), per step `frames/`, `analyze/`, `stack/`, `export/`, `locales/`, `styles/`, `assets/` (icons, module icons). Layout, commands, the Carbon token
copy and measurements: `tauri/README.md`, `tauri/PERFORMANCE.md`. The app layer in detail: `.claude/architecture/app-layer.md`.

The web view only draws: every rule that decides something (window frames, z-order, history, project files, stretch, checks) lives in a crate, so it is tested without a window.

### Design

The window follows the "Carbon" design — step bar in the toolbar, tool panel with module tiles, image centered, history strip, status bar. It is the suite's
design: rules and values live in the sibling repo `../SidereaDesign`, and the app carries generated copies made by `scripts/sync-carbon.sh`
(`tauri/src/styles/carbon-tokens.css`, `AppMobile/Design/Carbon*.swift` for the viewer, `docs/.vitepress/theme/carbon-tokens.css`; never edited by hand).
Rules and what is specific to this app: `DESIGN.md`. Icons are SVG files drawn directly in `tauri/src/assets/icons` (single colour, 16-unit grid, 1.5 stroke) and
`tauri/src/assets/module-icons` (coloured layers); a module names its icon with `ProcessingModule::icon`. The app icon is an Icon Composer document
(`Design/AppIcon/AppIcon.icon`, one SVG per layer: three frames and the star); `scripts/tauri-icon.sh` makes the Tauri icons from it.

### Stacking — the multi-frame extension point

Details live in `.claude/architecture/` — **read the matching file before changing that area**:

| Area | File |
|---|---|
| Stack pipeline, step cache, `FrameSets`, masters-only run, `FrameProject` manifest, fit checks | `.claude/architecture/stacking-pipeline.md` |
| Sessions (SIDEREA-96/97/98/105), lights without a flat, calibration matrix (107), Manage Sessions (109), project masters | `.claude/architecture/sessions-calibration.md` |
| Sky catalogs for plate solving (SIDEREA-115): binary star catalog, deep-sky and named-star JSON, build tool, licences | `.claude/architecture/astrometry.md` |
| Run log, alignment numbers, trail removal (106), disk space (110), results, master library, excluding frames | `.claude/architecture/stacking-run.md` |
| Workflow steps bar, Frames (102), Analyze (111), Stack (103), Export (101) steps, frame report (112) | `.claude/architecture/workflow-steps.md` |
| Mosaic mode (SIDEREA-156): tile assignment and manifest, canvas, placement, leveling, blending, fixed limits, per-tile cache, pipeline integration, start checks, known limits | `.claude/architecture/mosaic.md` |
| Image file formats: FITS, world coordinates, pointing hints, RAW, XISF, file header | `.claude/architecture/file-formats.md` |
| Writing a processing module: steps, parameter kinds, categories, pixel/log parameters | `.claude/architecture/processing-modules.md` |
| App layer: the Tauri app (state, windows, settings, projects, live preview, help) and the iOS viewer | `.claude/architecture/app-layer.md` |

### Viewer app (iOS)

`SidereaViewer` (`AppMobile/`, SIDEREA-138) links `Packages/SidereaViewerKit` only (image buffer and display stretch, FITS reader, mirror manifest); it does not use the Rust crates.
A fix in one of the Swift files that has a Rust twin is a separate fix on each side. Details: `.claude/architecture/app-layer.md`.

## Planned direction

- **Stacking** (SIDEREA-2) is built, see "Stacking — the multi-frame extension point". Still planned: SIMD/GPU fast paths, only where profiling shows a bottleneck and always with a portable fallback.
- Debayering (bilinear) lives in `stack-core` (`debayer.rs`) so the Debayer module (workflow step Linear) and the stacking `DebayerStep` share it; `downsampled` keeps a Bayer mosaic intact for the live preview.
