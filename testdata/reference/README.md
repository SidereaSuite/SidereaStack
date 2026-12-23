# Reference results of the Swift core

Reference results of the Swift core (tag `v0.9.1`) for fixed synthetic inputs (SIDEREA-232), so that every computation ported to
Rust (epic SIDEREA-229) can be checked against the Swift original: a Rust test (`crates/reference`, `stack-reference`) loads a case,
runs its own code on the inputs and compares the result with the one stored here. This catches deviations that no ported unit test
covers.

**The sets are frozen.** The Swift generator (`SidereaReference`, `scripts/reference-data.sh`) and the checks of the other direction
(`scripts/check-*-swift.sh`: Swift reads what Rust wrote) were removed with the Swift code (SIDEREA-260). `small` (about 13 MB) is
committed and its tests run everywhere. `large` (384 × 256 instead of 48 × 48, about 110 MB) is git-ignored and exists only on the
maintainer's machine; the Rust tests that need it skip themselves when it is missing (`ReferenceSet::large_or_skip` in
`crates/reference`). No case can be added or regenerated any more; to look at the generator, check out the tag `v0.9.1`
(`Packages/SidereaKit/Sources/SidereaReference/`). The file and case names below that name Swift sources (`*Cases.swift`, `--verify-*`
options, the fingerprint tool) refer to that tag.

Camera RAW is compared without committed pixels: the fingerprint of the CC0 Nikon D40 file (`testdata/raw/`) is committed next to the
RAW tests in `crates/io/tests/data/raw/`.

## The synthetic data

Same approach as the Swift `SidereaBenchmark`: SplitMix64 with fixed seeds, a gentle background gradient with uniform noise
(±0.01) and Gaussian stars (σ = 1.5 px, FWHM 3.5 px), the second and third channel of a color image are the first at a
different level. The module and core inputs have their stars on a jittered grid (all far enough apart and unsaturated for
the modules that measure stars), the stacking inputs have them at random with a minimum distance. Size per preset:

| | small | large |
|---|---|---|
| modules and core operations | 48 × 48 (Color Calibration 64 × 64: its measuring ring must fit) | 384 × 256 |
| stacking (calibration, alignment, integration) | 64 × 64 | 384 × 256 |
| frames per integration, samples per pixel stack | 12 | 16 |

## Layout of a set

```
index.json                  preset, size, the cases (id, operation, file), the cases that could not be produced
cases/<id>.json             description of one case
data/inputs/<name>.f32      an input array; written once, shared by all cases that name it
data/<id>.<name>.f32        an expected output array
```

**Arrays** are raw Float32, little endian, without header. The shape is in the case file. `planar` (default) is the
`ImageBuffer` layout: all of channel 0 row by row with the top row first, then channel 1, and so on. `interleaved` has the
channels of a pixel next to each other (the display components). NaN means "no data" and must be NaN in the result too.

**Case file** (`format` 1):

```json
{
  "format": 1,
  "id": "core.gaussian-blur.sigma-2.0",
  "operation": "gaussianBlurred",
  "tolerance": "convolution",
  "values_tolerance": "measured",
  "parameters": { "sigma": 2.0 },
  "inputs": [
    { "name": "rgb", "file": "data/inputs/rgb.f32", "width": 48, "height": 48, "channels": 3,
      "layout": "planar", "metadata": { "bayer_pattern": "rggb" } }
  ],
  "outputs": [ { "name": "result", "file": "data/core.gaussian-blur.sigma-2.0.result.f32", "width": 48, "height": 48,
                 "channels": 3, "layout": "planar", "tolerance": "exact" } ],
  "values": { "count": 3, "stars": [ ] }
}
```

- `operation`: the Swift module id (`builtin.invert`) or function; it names the operation in every failure message.
- `tolerance`: the class (table below) for the arrays; an array may name its own, `values_tolerance` is the class of `values`.
- `parameters`: module parameters by id: numbers, option ids as strings, toggles as booleans, a curve as
  `{"master": [[x, y], …], "red": …, "green": …, "blue": …, "pivot": p}`, an image parameter as `{"image": "<input name>"}`
  (the pixels are that input), a spectral curve as `null`. Other operations list their arguments by name (`sigma`,
  `transform` with `scale`, `rotation` in radians, `tx`, `ty`, …).
- `metadata` of an array: what travels with the image (`bayer_pattern`, `exposure_time`, `frame_type`, `filter`, `gain`,
  `sensor_temperature`, `date_obs`, `has_wcs`, `header_cards`); only fields that are set.
- `values`: results that are not arrays (detected stars, statistics, histogram counts, the alignment transform, the
  rejections per frame). Integers are compared exactly, other numbers with the class tolerance.

## What is covered

| Case ids | Operation | Class |
|---|---|---|
| `module.<id>.default`, `.a`, `.b` | every module of `BuiltinModules.all` | per module, see below |
| `core.debayer.<pattern>` | `debayered(pattern:)`, all four patterns | convolution |
| `core.resample.bilinear`, `.lanczos3`, `.upscale-clamped`, `.integer-shift` | `resampled(by:…)` | interpolation, integer shift exact |
| `core.gaussian-blur.sigma-<σ>` | `gaussianBlurred(sigma:)` for 0.8, 2, 5 | convolution |
| `core.star-detection.default`, `.sensitive`, `.rgb` | `StarDetector.detect(in:)` | measured |
| `core.channel-statistics.edge`, `.mono` | `channelStatistics()` with out-of-range values and NaN | accumulation |
| `core.histogram.bins-<n>` | `histogram(binCount:)` for 1024, 256, 7 | exact |
| `core.display-stretch.linked`, `.unlinked` | `DisplayStretch.auto` and `displayComponents(stretch:)` | pointwise |
| `core.display-components.unstretched` | `displayComponents()` | exact |
| `stacking.calibration.*` | `subtracting(_:scaledBy:)`, `normalizedToMedian()` (with and without a Bayer pattern), `dividing(byFlat:)`, `correctingOutliers(sigma:)` (both), `CalibrationStep.calibrate` (dark without bias plus bias; dark with bias) | pointwise |
| `stacking.alignment.bilinear`, `.lanczos3` | `StarMatcher.transform(from:to:)` on detected stars, then `resampled(by:)` | interpolation, transform measured |
| `stacking.sigma-clipping.default`, `.tight` | `SigmaClipping.clip` on 64 (4096) pixel stacks with outliers, NaN, empty, flat and two-sample columns | accumulation, rejected counts exact |
| `stacking.integration.normalized`, `.not-normalized-tight` | `IntegrationStep.run` over FITS frames: mean, rejection map, coverage, rejections per frame | accumulation, rejections exact |
| `io.fits.*` (8 cases) | `FITSReader.read` of files written by `FITSWriter` and hand-built ones (BITPIX 8, 16 unsigned and scaled, 32, -64, both row orders, WCS from CD / CDELT+PC / CDELT+CROTA2 / SIP, pointing, header spellings) | exact (the Rust test compares the metadata with 1e-14 relative, see below) |
| `stacking.project.*` (20 cases, SIDEREA-246) | project management without the pipeline: `FrameProject` manifests of every version (older ones upgraded like `SessionMigration`), sessions, calibration matrix, warnings and start blockers, folder import, the listing tree, the master library and master matching, read from project folders in `data/stacking.project/` (`StackingProjectCases.swift`) | exact (views compared as JSON) |
| `stacking.mosaic.grid`, `.blend`, `.compose` (SIDEREA-255) | `MosaicGrid.make` (6 layouts, among them SIP, a reference tile in the middle, an unknown reference and tiles too far apart), the `MosaicBlend` weights with the weighted mean, and `MosaicComposer.compose` on three turned tiles, one with a plate solution that is off by 1.5 px (`MosaicCases.swift`) | exact (grid), pointwise (blend), interpolation (compose) |
| `stacking.analysis.measure`, `.stores` (SIDEREA-254) | `FrameAnalysis.measure` of a mono and an RGB field (also the mono field as a Bayer mosaic) with the first 12 star marks, and the record texts `FrameAnalysisStore.save` and `PlateSolveStore.save` write, with `PlateSolveStore.starIdentity` (`AnalysisCases.swift`) | measured for the numbers; the texts byte for byte |
| `stacking.queue.file` (SIDEREA-254) | `StackQueueFile.encode` of a queue with an entry in every status, and the statuses `decode` restores (a running entry waits again) | exact (the text byte for byte) |
| `stacking.variant.plans` (SIDEREA-254) | `StackingPipeline.stackBases(variant:)`, `variantEffects`, `steps` and the adoption of a variant, over header-only projects (`AnalysisCases.swift`) | exact |
| `stacking.results.variants`, `.slugs`, `.names` (SIDEREA-247) | the manifest text `FrameProject.encoded` writes for a project with every kind of variant choice, `StackVariantInfo.tag` and `.fileSlug`, and the file names `ProjectResults.save` gives (`StackResultsCases.swift`) | exact |
| `stacking.report.record`, `.csv`, `.model` (SIDEREA-254) | `FrameReportRecord.encoded()` of decoded records (Swift decodes the JSON the Rust port wrote), `FrameReport.csvData` (en_GB, as base64) and every text of the report model, overview and detailed (`ReportCases.swift`) | exact (texts byte for byte) |
| `stacking.overlay.coding`, `.layout`, `.placeholders`, `.presets`, `.compositor` (SIDEREA-254) | the export overlay: `Overlay.encoded()`, the layout with text measured as half the font size per character, the placeholders in English and German, the presets, and `OverlayCompositor.apply` with test rasterizers (Core Text pixels cannot match a Rust rasterizer) (`OverlayCases.swift`) | exact for texts, ids and counts; pointwise for the layout and the composited pixels |
| `session.canvas.*` (5 cases, SIDEREA-248) | image-window canvas: `CanvasLayout` (frames, z-order, placement, tile and cascade), `CanvasDesktops`, `SessionRestoreOrder` and the `CanvasSessionFile` session folder written by Swift in `data/session.canvas/` (`CanvasSessionCases.swift`) | exact (views compared as JSON) |
| `session.edit.files`, `.replay` (SIDEREA-250) | edit project packages written by Swift in `data/session.edit/` (steps, painted masks, embedded original, error names), and the image after `Replay` of a project with histogram stretch, saturation, arcsinh stretch and invert (`EditProjectCases.swift`). No curves step: the Swift app cannot replay one (`Replay.restoredValues` misses that parameter kind), Rust can | exact (files compared as JSON), pointwise (replayed image) |
| `core.paint-stroke.*`, `core.painted-mask.*`, `core.distance-transform.*`, `core.step-mask.*`, `core.mask-overlay.*`, `module.unsharp-mask.step-mask-*` (SIDEREA-244) | painting with the brush, resampling a painted mask, `DistanceTransform` with two caps, `StepMask` planes (stars, outside stars, painted, grown, softened), the mask overlay, and a module limited by a step mask (`MaskCases.swift`) | pointwise |
| `io.painted-mask.*` (3 cases) | `PaintedMaskCodec` bytes of a painted, a blank and a long-run mask: Rust must write the same bytes and decode them to the same values | exact |
| `io.xisf.*`, `io.raster.*` (14 cases) | `XISFReader.read` and ImageIO (`SidereaIOApple`) reading of XISF, TIFF (8/16-bit, float), PNG (8/16-bit) and JPEG files written by Swift; the file is in `data/io/` (`IORasterCases.swift`) | exact for XISF; TIFF, PNG and JPEG name their own `max_difference` in `parameters` (JPEG up to about 0.011) |
| `astrometry.*` (33 cases) | `StarCatalog`/`StarColors` cone searches on the bundled catalogs, catalog info, deep-sky and named-star cones, constellation lookup (J2000, B1950), the sky overlay (objects, labels), `PlateSolver` on stored star lists (11 solvable fields, wrong pointing without fallback, 3 unsolvable) | exact for counts, magnitudes and colors; positions 1e-12 deg (last-bit differences); solutions to 0.001 arcsec, scale 1e-7, rotation 1e-4 deg |

**Modules.** Set `default` is the module's default parameters. `a` and `b` are derived from the parameter descriptors, so a
new parameter is covered without touching the tool: in `a` every number is at a quarter of its range (on its own scale,
snapped to its step), every choice takes the first option that is not the default, every toggle is flipped and a curve
gets the strong preset; in `b` the numbers are at three quarters, choices take the last option that is not the default,
toggles keep their default and a curve gets another pivot. A set equal to one already written is left out (Invert has no
parameters, so it has only `default`). `ModuleCases.swift` replaces values by hand where the derived ones are refused or
would show nothing (histogram stretch needs shadows below highlights, crop margins in pixels, remove stars on a small image,
color calibration, resample). Modules that take a second image get it as the input `second`. Debayer runs on the RGGB mosaic
(input `mosaic`), Color Calibration on `rgb-wide`, all others on `rgb`.

The class of a module: pointwise (invert, histogram stretch, arcsinh stretch, green removal, saturation, luminance combine,
star recombine, curves), interpolation (rotate, resample, channel shift), convolution (debayer, noise reduction, unsharp
mask, star reduction), iterative (deconvolution), exact (crop), accumulation (everything that measures the whole image:
gradient removal, remove stars, background neutralization, color calibration).

Cases `module.<name>.mono-default|mono-a|mono-b` run invert, arcsinh stretch, curves and luminance combine (Mix, with the
input `second-mono`) on the mono field (input `mono`); the color-only modules refuse a mono image and have none.

### Not covered yet

- **Color Calibration, Catalog mode on the bundled Tycho-2 colors**: the cases `module.color-calibration.catalog` and
  `catalog-automatic` use a synthetic provider (the detected stars of `rgb-wide` at their sky position, with temperatures that
  differ per star; the plate solution and the list are stored as `values.wcs` and `values.catalog`), not the bundled catalog.
- **Modules with an imported spectral curve** (Color Calibration "own curve"): a file the app reads, not a parameter the tool can set.
- `companion(of:result:parameters:)` images (the star image of Remove Stars) and `carrying(_:through:parameters:)`: Rust
  tests them against ported Swift tests, not against reference cases. Masked steps are covered for Unsharp Mask only.
- **Stacking:** `AlignmentStep` as a whole is covered by `stacking.alignstep.*` and the run by `stacking.pipeline.*`; the master frame
  step is only reached through the run. Not in the set: the Analyze step of a run (`settings.analysis`: the reference by score, the
  stored measurements reused, the world coordinates of the stack) and the mosaic run on the real analysis stores (SIDEREA-254, tested
  in Rust only: `pipeline_analysis.rs`, `pipeline_reference_world.rs`, `mosaic_pipeline_stores.rs`, since a Swift run would need
  stores filled by the Swift analyzer on real files), and the frame report PDF.
- **File formats**: camera RAW has no cases in the set (see the fingerprint above). The FITS cases carry the file as
  `data/io/<id>.fits` (named in `parameters.fits_file`), the buffer Swift read as output `result` and the complete metadata
  as `values.metadata` (`fullMetadataJSON` in `IOCases.swift`). Infinity is not in the cases (the array comparison cannot tell
  two infinities apart); NaN is.
- **SidereaSession** (history, replay, canvas layout).

## Tolerances

`|actual - expected| <= abs + rel * |expected|` per value; NaN must match NaN. The class is named in the case (and in
`ToleranceClass` in `crates/reference`, which a test keeps equal to this table). The numbers are chosen against the
Float32 epsilon of 1.19e-7 and the way the Swift code computes: wide enough that a correct port with another libm, another
summation order or fused multiply-add passes, narrow enough that a wrong formula, a shifted pixel or a wrong border rule
does not (the smallest module effects in the cases are 1e-3 and larger).

| Class | abs | rel | Operations and why |
|---|---|---|---|
| `exact` | 0 | 0 | Copies, clamping, whole-pixel shifts, crop, histogram counts, rejection counts: nothing is rounded, values must be identical. |
| `pointwise` | 1e-6 | 1e-5 | One to three Float32 operations per value (inversion, levels, curve lookup, saturation, subtraction, division). 1e-6 is about 8 ulp at 1.0; 1e-5 relative is about 80 ulp and covers a different `powf`, `exp`, `log` or `asinh` of a libm and a chain of them. |
| `convolution` | 1e-5 | 1e-5 | Weighted sums of a neighbourhood in Float32 (blur, debayer, unsharp mask, wavelets, star reduction): up to a few hundred taps, summed in another order the error grows with the square root of the count, about 1e-6 at most; passes in two directions and iterations of the kernel get the rest. |
| `accumulation` | 1e-5 | 1e-4 | Sums, medians and fits over a plane or many frames (statistics, gradient surface, background levels, color factors, integration means, normalization of frames to a reference): Swift sums in Double where it matters, a port in Float32 may lose 1e-6 relative on 1e5 values; relative 1e-4 leaves room for the fit's conditioning. A value that sits on a clipping threshold can flip between rejected and kept in either implementation; the rejection counts are compared exactly, so such a flip is reported and has to be looked at, not tolerated. |
| `interpolation` | 2e-5 | 1e-4 | Resampling: weights from `sin`/`cos`, positions in Double, one weighted sum of up to 36 taps per value; Lanczos weights times a star gradient of up to 0.2 per pixel turn a 1e-7 weight error into 2e-8, the rest is rounding of the sum. A port that computes positions in Float32 would be off by 1e-3 near stars and fails. |
| `iterative` | 1e-4 | 1e-3 | Richardson-Lucy: the multiplicative update feeds its rounding errors back for the iterations, and damping near zero amplifies them. |
| `measured` | 1e-3 | 1e-4 | Detected stars (centroid in pixels, flux, FWHM, SNR, angle), the alignment transform (scale, rotation, translation in pixels): weighted sums over a few dozen pixels and a least-squares fit; counts and match numbers are integers and compared exactly. |
