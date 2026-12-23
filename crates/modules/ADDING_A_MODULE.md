# Adding a module

A module is a pure function from an image and parameter values to an image. It has no UI: the inspector draws its
controls from the module's parameter descriptors (as JSON). Adding one is **one file in `src/` plus one line in
`builtin_modules()`** (`src/lib.rs`). This guide is the main one; `.claude/architecture/processing-modules.md` adds the window side; `src/histogram_stretch.rs` is the template to copy.

## Steps

1. **The file.** `src/<snake_name>.rs` with a struct that implements `stack_core::ProcessingModule`:
   `id`, `name`, `category`, `icon`, `parameters`, `apply`. The descriptors are built once in `new()` and the struct
   holds them; `parameters()` returns the slice. Copy `HistogramStretchModule` (it uses per-channel parameters, a
   condition, markers and a transfer curve) or write a smaller one.
2. **The registry line.** Add `Box::new(MyModule::new())` to `builtin_modules()` in `src/lib.rs`, and `mod` +
   `pub use` for the file.
3. **The id.** Put it into `IDS` in `tests/registry.rs`, in registry order. That test also runs the module on a mono and an
   RGB image with its default parameters and checks that the metadata survives, that parameter ids are unique and that
   every `shown_when` points at a choice of the same module — nothing to write for those.
4. **Tests** in `tests/<snake_name>.rs`. Every new test is seen
   red once, at an assertion (stub `apply` returning the input, run, then implement).
5. **Reference comparison.** Only the modules ported from the Swift app have cases in `testdata/reference/small/cases/`
   (`module.<kebab-name>.{default,a,b}.json`, the frozen results of the Swift core, tag `v0.9.1`); for those, `tests/reference.rs`
   has a `#[test]` that calls `check_module(id, kebab-name, &["default", "a", "b"])`: it reads the parameters of the case through the
   descriptors, runs the module and compares with the Swift result in the tolerance class the case names. The generator is gone, so a
   new module has no case; its tests state their expected values themselves.
6. **Icon, step, docs.** `icon` names an SVG of the window's icon set (`tauri/src/assets/icons/`; the coloured layers are in `module-icons/`). The workflow step is the one the category
   falls into (`ModuleCategory::workflow_step`); override `workflow_step()` only for a module the recommended order puts
   elsewhere. User documentation: `docs/modules/<kebab-name>.md` and `docs/de/modules/<kebab-name>.md` plus the index rows,
   as before (`docs/README.md`).

## Rules

- **`id` is `builtin.<kebab-name>` and never changes once released:** histories and edit projects store it. The
  registry test pins the list.
- **Names and labels are English texts** (`"Histogram Stretch"`, `"Shadows"`). They are also the keys of the
  translations in `locales/{en,de}.json` of this crate (`tests/localization.rs` checks them); do not translate in the module.
- **Metadata:** start from `image.clone()` and keep the metadata. A geometry-changing module must keep `metadata.wcs` in
  step (`Wcs::remapped` or `remove_world_coordinates()`), see `.claude/architecture/file-formats.md`.
- **Errors, not panics.** A value that makes no sense: `ModuleError::InvalidParameter { id, reason }` (the id of the
  offending parameter, `reason` a sentence for the user). Reading a missing or mistyped value gives
  `ModuleError::WrongParameter` through `?`: `parameters.number("id")?`, `.choice("id")?`, `.bool("id")?`,
  `.curves("id")?`. Values that come from `ParameterValues::from_defaults(descriptors)` never miss one.
- **Pure:** same input and parameters, same output; no file access, no shared state. `stack-modules` depends on
  `stack-core` only.
- **Mask:** `supports_mask()` is true for every module but the geometry ones. A module whose result has another size or
  channel count than its input must return `false`.
- Code comments in English; no abstraction for a hypothetical second user.

## Parameters

Built with the constructors of `ParameterDescriptor`, refined with builder methods:

| Kind | Constructor | Value | Read with |
|---|---|---|---|
| number (slider + field) | `number(id, label, min, max, default)` | `ParameterValue::Number` | `number(id)?` |
| choice (menu) | `choice(id, label, options, default_option)` | `Choice(option id)` | `choice(id)?` |
| toggle (switch) | `toggle(id, label, default)` | `Toggle` | `bool(id)?` |
| image (another open image) | `image(id, label)` | `Image(Option<ImageReference>)` | `resolved_image(id)` (pixels the app resolved) |
| curve (tone curves) | `curve(id, label, ToneCurveSet::start(), per_channel)` | `Curve` | `curves(id)?` |
| spectral curve (imported file) | `spectral_curve(id, label)` | `SpectralCurve(Option<…>)` | `get(id)` |

Builder methods (number unless said otherwise): `.step(x)` (linear scale only), `.logarithmic()` (slider works on
log(value), range needs `min > 0`; the number field keeps the real value), `.pixels()` (a length in image pixels: the
app shows "px" and whole numbers and rescales it for the downsampled live preview with
`ParameterValues::scaling_pixels`, so the module needs no preview code), `.histogram_marker(Shadows | Midtones |
Highlights)` (the app draws the image histogram above the controls with a line per marked parameter),
`.for_channel(Some(channel))` and `.shown_when(Some(condition))` (any kind).

Descriptor mistakes (default not among the options, logarithmic range from 0, `.step()` on a choice) panic when the
module is built; the registry test constructs every module, so they cannot reach a release.

**Per-channel parameters** (Histogram Stretch, Arcsinh Stretch): declare a choice `ChannelLinking::PARAMETER_ID`
("channels", options `LINKED` / `SEPARATE`, default linked) and one copy of every per-channel parameter, id
`ParameterChannel::parameter_id(base, Some(channel))` ("shadows.red"), `.for_channel(…)` and
`.shown_when(ParameterCondition::new("channels", "separate"))`. In `apply`, `ChannelLinking::uses_separate_values(values,
image.channel_count())` says which set counts (a mono image always uses the linked one, a file without the choice reads
as linked). Implement `TransferCurveProviding` and return `Some(self)` from `transfer_curve()` for a module whose
result per value is a function of that value, so the Stretch window can draw it.

## JSON

- **Descriptors and modules** serialize with `serde_json` (`ModuleInfo::of(module)`, `ModuleRegistry::infos()`): camelCase
  keys, `kind` tagged by `type` (`number` with `min`/`max`/`step`/`scale`, `choice` with `options`, `toggle`, `image`,
  `curve`, `spectralCurve`), the default under `default`, unset options left out. The tests in
  `crates/core/tests/parameters.rs` and `module.rs` pin the shape; the UI draws its controls from it.
- **Values** (`ParameterValues`) are the map id → one-key object that the app stores in histories and edit
  projects: `{"number": 1.5}`, `{"choice": "rggb"}`, `{"toggle": true}`, `{"image": {"title": "…", "path": "…"}}`
  (`{"image": null}` for none), `{"curve": {…}}`, `{"spectralCurve": {"name": "…", "samples": [[nm, value], …]}}`. Do not
  change a kind's key or shape: saved files must stay readable.

## Step masks, painted masks and companion images

A module never sees a mask: `apply` always works on the whole image. The caller limits the step with a `StepMask`
(none, stars, outside the stars, painted, outside the painted) through `ProcessingModule::apply_with_mask(image,
parameters, &mask, scale)`, which runs the module and blends its result into the input with `mask * (processed -
input)`; `apply_reporting_mask` also returns the mask that really ran (none for a module that takes none, or a result of
another size). `scale` is the size of the image relative to the full one (a live preview of a shrunk copy), so the star
mask grows by the same share of the picture. A module that needs nothing special gets all of this for free. The
session records the applied mask with the history entry (`Session::apply_masked`).

- **Painted masks follow geometry steps.** `carrying(mask, image, parameters)` returns the painted mask after the step. The
  default runs the mask as a one-channel image through `apply` (so crop, rotate, flip, bin and scale move it with the
  picture) and leaves it alone for every module that is not a geometry one. A geometry module whose `apply` cannot take a
  one-channel image overrides it.
- **Companion images.** `companion(input, result, parameters)` returns a second image a step produces besides its result
  (Remove Stars: the stars) with a title suffix; the default is `None`. It is called with the input and the (masked)
  result, so the second image holds exactly what the step took away. The session hands it over through
  `ApplyJob::companion`; it does not keep it.
- Tests of a module through a mask: `apply_with_mask(&image, &parameters, &StepMask::of_kind(StepMaskKind::Stars), 1.0)`
  and the reference case `module.unsharp-mask.step-mask-*` (`tests/reference.rs`). A painted mask's bytes are
  `stack_io::PaintedMaskCodec`.

## Not ported yet

Left out of the Rust interface until a module needs it: the workflow table: the recommended order of the modules in a step is `RECOMMENDED_ORDER` in `tauri/src/logic/workflow.ts`, a new module goes there too.
The module that needs more adds it to `ProcessingModule` with a default. Ported with SIDEREA-242: `apply_noting` (a note for the history, as the
second element of the result), the region-preview flags (`previews_full_resolution_region`, `previews_zoomed_region`,
`shows_channel_tiles`, `parameters_for_region_preview`; the three flags are part of the module's JSON). Ported with
SIDEREA-243: `hint` (a note on the image statistics before applying, default `None`).
