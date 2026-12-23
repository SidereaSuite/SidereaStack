# Processing modules — the extension point

A module is a `Send + Sync` struct implementing `stack_core::ProcessingModule` (`crates/core/src/module.rs`): stable `id`, English `name`,
`category`, `icon`, a slice of `ParameterDescriptor`s (`crates/core/src/parameters.rs`) and a pure
`apply(&ImageBuffer, &ParameterValues) -> Result<ImageBuffer, ModuleError>`. Modules have no UI: the inspector draws its controls from the
descriptors, which reach the window as JSON (`ModuleInfo`, `ModuleRegistry::infos`).

**The step-by-step guide, the rules (ids, errors, metadata, masks), the parameter table and the JSON shapes are in
`crates/modules/ADDING_A_MODULE.md` — read it first; this file only adds what it does not say.** The modules live in
`crates/modules/src/` (one file each) and are listed in `builtin_modules()` (`src/lib.rs`); the Swift originals are at tag `v0.9.1`.

## Where the front end plugs in

- **Workflow step and order**: the step is `ProcessingModule::workflow_step()` (default `ModuleCategory::workflow_step`: calibration/geometry →
  Linear, intensity → Stretch, color/detail → Finish). The recommended order is the table `RECOMMENDED_ORDER` in `tauri/src/logic/workflow.ts`
  (module ids per step; `modulesInStep`). A module without an entry still shows up, after the listed ones at the end of its step (registry
  order), so no UI code is needed — but add the id at the place it belongs. No test fails for a missing entry (ADDING_A_MODULE.md calls the
  workflow table "not ported"; it is this file, in TypeScript).
- **Icon**: `icon()` names an SVG. A plain icon is `tauri/src/assets/icons/<name>.svg` (16-unit grid, 1.5 stroke; Invert stays monochrome).
  A **coloured** module icon is an entry in `MODULE_ICONS` (`tauri/src/logic/moduleIcons.ts`: layers bottom to top, each a part file
  `tauri/src/assets/module-icons/<name>.<part>.svg`, painted neutral, with a colour token such as `iconRed` / `iconGeometry`, or a gradient);
  `moduleIcons.test.ts` fails for a listed part without a file and for a part file no entry uses. The meaning of the colours: `DESIGN.md`.
- **Docs**: `docs/modules/<kebab-name>.md` and `docs/de/modules/<kebab-name>.md` plus index rows and sidebar entries (`docs/README.md`), and the
  ticket's line in `docs/whats-new.md`. The inspector's help button opens the page by module id (`moduleTopic`, `tauri/src/logic/help.ts`).
- **Names and labels** (module name, parameter and option labels) stay English in the descriptors and are the keys of the translations in
  `crates/modules/locales/{en,de}.json`; the window gets them through `ModuleRegistry::infos_translated` (`l10n::translate`), so histories and
  files never hold a translation. `crates/modules/tests/localization.rs` fails for a name or label missing from the catalog; error `reason`s
  and notes are looked up when made (`tr`/`trf`). Add the English and German entries with the module.
- **Adding a parameter kind**: a case in `ParameterKind` and `ParameterValue` (`crates/core/src/parameters.rs`, serde shape pinned by
  `crates/core/tests/parameters.rs`), a constructor on `ParameterDescriptor`, the type in `tauri/src/logic/parameters.ts`, and a branch in
  `tauri/src/components/Inspector.vue`. Adding a **category**: a case in `ModuleCategory` plus its arm in `ModuleCategory::workflow_step`.
- **Number controls** (`NumberControl.vue`, `logic/parameters.ts`): a linear or logarithmic slider (`ParameterScale::position_of` /
  `value_at_position`; the Vue side mirrors them) and a field showing 0/1/2/3 decimals for a range span of ≥ 100 / ≥ 10 / ≥ 1 / less.
  **Gap:** the field ignores `step` and `unit: pixels` (no "px", no whole numbers); the pixel rescale itself works (below).
- **Pixel lengths** (`.pixels()`): the session rescales them for the downsampled live preview with `ParameterValues::scaling_pixels`
  (`crates/session/src/session.rs`; rounded to whole pixels only if `step` is a whole number, never below the range's lower bound;
  `has_pixels_below_lower_bound` says when it had to raise one).
- **Histogram markers**: `histogramLines` (`logic/parameters.ts`) turns the marked, currently shown number parameters into the lines
  `HistogramView.vue` draws above the controls; no module ids are involved.

## Per-channel parameters and the Stretch window (SIDEREA-199, 272)

The mechanics (the "channels" choice, `ParameterChannel::parameter_id`, `.for_channel`, `.shown_when`, `uses_separate_values`,
`TransferCurveProviding`) are in ADDING_A_MODULE.md. More rules:
- The ids of the per-channel copies (`shadows.red`) are permanent like every other id: histories and edit projects carry them. A value set
  without the "channels" key (a step saved before it existed; `replay` starts from `ParameterValues::from_defaults`) reads as linked, so old
  steps give the same pixels. Validation errors name the per-channel id (`InvalidParameter { id: "highlights.green", … }`).
- A parameter that must stay shared gets no channel copy: Arcsinh Stretch separates only the black points, because one `stretch` factor keeps
  the colour ratios; with separate black points one scale `1 / (1 − largest black point)` serves all channels (a per-channel gain would tint the
  picture; linked stays `1 / (1 − black point)`, bit for bit).
- `transfer(x, channel, channel_count, parameters)` must use the same expression as `apply` (for a linked colour image Arcsinh returns the
  curve of the intensity); a parameter set `apply` would reject gets a step function, never a panic.
- **What opens the Stretch window is `has_own_window()`** (a `TransferCurveProviding` module or a `Curve` parameter), not a module id. The
  panel logic (visible parameters in place of their linked twin, handles, channel sync, Autozero, clip levels) is
  `tauri/src/logic/stretchControls.ts` and `StretchPanel.vue`. The pixel measurements it needs are in `crates/core/src/stretch_measurements.rs`
  (`channel_extremes`, `clipping_count(s)`, NaN-safe) and `ImageBuffer::histogram_with_bins` with `Histogram::FINE_BIN_COUNT` (65 536).

## Notes, hints, region preview, companion

- **Hint** (`hint(&[ChannelStatistics])`, SIDEREA-195): a note under the parameters from the open image's statistics (Deconvolution: it
  already looks stretched); never blocks.
- **Step note** (`apply_noting`, SIDEREA-200): returned with the result, stored by the session as `HistoryEntry.note`, shown after the module name
  in the history strip; the live preview never asks for it. Color Calibration's **Automatic** mode (the default; explicit Stars/Catalog/Manual
  unchanged, Catalog never falls back) notes "Automatic → Catalog, N stars" or "Automatic → Stars (reason)".
- **Full-resolution region preview**: a module whose result depends on the pixel size (`previews_full_resolution_region`) is not previewed on
  the shrunk copy but on the visible `PreviewRegion` of the full image (`crates/session/src/region_preview.rs`: `CONTEXT_MARGIN` 64 px,
  `MAXIMUM_PIXELS` 3 MP), after `parameters_for_region_preview` settled what depends on the whole picture (Deconvolution measures the PSF on
  all stars and hands it over as Manual PSF; Background Neutralization is `previews_zoomed_region`; Channel Shift `shows_channel_tiles`).
  Deconvolution's maths is in `stack-core` (`psf_estimation`, `gaussian_psf` — round below ellipticity 1.05 —, `richardson_lucy`,
  `deconvolution`), the module is a thin wrapper.
- **Companion** (`companion(input, result, parameters)`, SIDEREA-168, Remove Stars): called by the session once per applied step with the
  input and the *masked* result, never for the live preview or `replay`; the app opens it as an image of its own named "<name> – <suffix>"
  (`documents.rs: open_companion`); undo takes back the step in the processed image only. Return `None` when nothing was taken away.
- **Step mask / painted mask** (SIDEREA-165, 167): done by the trait's default methods, a module needs no code; see ADDING_A_MODULE.md. A module
  with another output size or channel count must return `supports_mask() == false` (Debayer does), because the UI would offer a mask that
  does nothing. A geometry module's painted mask moves with `carrying`; override it only when the geometry depends on the picture's content
  (automatic Crop). The session records the mask before and after every geometry step so undo and redo restore exactly that state.

## Spectral curve parameter (SIDEREA-196)

`ParameterValue::SpectralCurve(Option<ImportedSpectralCurve>)`: a curve over the wavelength from a CSV (`wavelength,value` lines). **The front
end reads the file**: `SpectralCurveControl.vue` → the `import_spectral_curve` command (`SpectralCurve::from_csv`) → the samples travel as the
value (`{"spectralCurve": {"name", "samples": [[nm, value], …]}}`, `null` for none) and are stored with the step, so history, undo, edit
projects and replay need no file and the module never reads one. A step saved without the key reads as none imported. Color Calibration's
`ownCurve` is the only user; the bundled curves are `crates/modules/data/spectral-curves.json` (`SpectralCurveLibrary`).

## Color Calibration's catalog mode needs the app

The module reads star colors from `CatalogStarColorRegistry::shared()` when it is applied (`ColorCalibrationModule::new()`;
`with_catalog_star_colors(provider_or_none)` overrides it, tests use own instances). The app must install the provider once at startup (see `astrometry.md`, "Star colors");
**gap:** `tauri/src-tauri` does not do this yet, so Catalog mode has no colors and Automatic notes "Automatic → Stars (no catalog star colors
installed)".
