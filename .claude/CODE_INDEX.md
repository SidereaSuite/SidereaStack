# Code index

Quick map for finding code without searching. `CLAUDE.md` explains *how* things work and why;
this file says *where* they are. The file map below is generated — run `scripts/code-index.sh`
after adding, removing or renaming files or top-level public items.

Crate folders: `crates/core` = `stack-core`, `io` = `stack-io`, and so on (`CLAUDE.md`, "Crates"). The Tauri app is `tauri/src-tauri` (Rust, crate
`stack-app`) and `tauri/src` (Vue/TypeScript window). The Swift reference (tag `v0.9.1`) is no longer in the tree; "Swift:" in a Rust doc comment names the type it was ported from.

## Entry points

| What | Where |
|---|---|
| App start, builder, command list (`generate_handler!`), setup | `tauri/src-tauri/src/lib.rs`, `main.rs` |
| Window start, routes (main, settings, help, stretch), global event wiring | `tauri/src/main.ts`, `tauri/src/App.vue` |
| Native menu (Mac) built from the window's menu data | `tauri/src-tauri/src/menu.rs`, `tauri/src/logic/menuModel.ts`, `commands.ts`, `components/MenuBar.vue` (Windows/Linux) |
| Quit confirmation | `tauri/src-tauri/src/quit_gate.rs`, `tauri/src/components/AppDialogs.vue` |
| Start dialog, recent projects | `tauri/src/components/StartView.vue`, `tauri/src/projectState.ts`, `crates/stacking/src/recent_projects.rs` |
| Main window layout: toolbar, step bar, tool panel, image area, status bar | `tauri/src/App.vue`, `components/StepBar.vue`, `Inspector.vue`, `ModuleTileGrid.vue`, `StatusBar.vue` |
| App state hub: open documents (image windows), active image, apply/undo, export | `tauri/src-tauri/src/documents.rs`, `workspace.rs`, `app_state.rs`; window side `tauri/src/state.ts`, `api.ts` |
| Open project, frames, sessions, masters, dirty flag | `tauri/src-tauri/src/frames/` (`state.rs`, `store.rs`), `crates/stacking/src/frame_project.rs`, `frame_project_file.rs` |
| Stacking run state (start/cancel, checks, progress, log) | `tauri/src-tauri/src/stack/` (`run.rs`, `host.rs`, `state.rs`), `tauri/src/stack/` |
| Analyze step state (chart metric, table, shown frame, preview) | `tauri/src-tauri/src/analyze/`, `tauri/src/analyze/` |
| Settings (file, window, compute threads) | `tauri/src-tauri/src/settings.rs`, `tauri/src/components/SettingsView.vue` |

## Where to look by task

| Task | Rust crates (logic) | Tauri app |
|---|---|---|
| New processing module | `crates/modules/src/<name>.rs` + `lib.rs` (`builtin_modules`), `crates/modules/ADDING_A_MODULE.md`, `crates/modules/tests/registry.rs`, `crates/core/src/module.rs` (`WorkflowStep`, categories), locale keys in `crates/modules/locales/` | none — `components/Inspector.vue` renders descriptors; icon in `tauri/src/assets/module-icons/`; docs page in `docs/modules/` |
| Parameter kinds, scales, units | `crates/core/src/parameters.rs`, `module.rs` | `tauri/src/components/NumberControl.vue`, `CurveEditor.vue`, `SpectralCurveControl.vue`, `MaskControl.vue`, `logic/imageParameters.ts` |
| Pixel buffer, metadata, WCS | `crates/core/src/image_buffer.rs`, `metadata.rs`, `wcs.rs` | – |
| Display stretch, histogram, statistics | `crates/core/src/stretch.rs`, `display.rs`, `histogram.rs`, `statistics.rs`, `midtones.rs`, `stretch_measurements.rs` | `components/HistogramView.vue`, `StretchPanel.vue`, `logic/histogram.ts`, `stretch.ts`, `src-tauri/src/stretch_window.rs`, `sampled_statistics.rs` |
| Star detection, trails, resampling, debayer | `crates/core/src/star_detection.rs`, `resampling.rs`, `debayer.rs`; `crates/stacking/src/trail_detection.rs` | – |
| Reference results of the Swift core (cases, format, tolerances) | `crates/reference/`, `testdata/reference/small/` (+ `README.md`) | – |
| File formats (read/write) | `crates/io/src/fits/`, `xisf/`, `raster/`, `raw/`, `format.rs` (`ImageFormatRegistry`), `file_header.rs`; LibRaw `crates/libraw/` | `src-tauri/src/documents.rs` (open), `snapshot.rs` |
| Export step | `crates/io/src/export/` (settings, pixels, file names, overlay), `crates/stacking/src/project_export_overlay.rs` | `src-tauri/src/export_step/`, `tauri/src/export/` |
| History, undo, live preview, edit projects | `crates/session/src/session.rs`, `history.rs`, `edit_project.rs`, `replay.rs`, `region_preview.rs` | `src-tauri/src/documents.rs`, `view.rs`; `tauri/src/components/HistoryStrip.vue`, `ImageView.vue`, `logic/history.ts` |
| Image windows, desktops, canvas session file, drops, compare | `crates/session/src/canvas_layout.rs`, `canvas_desktops.rs`, `canvas_session_file.rs`, `canvas_drop.rs`, `compare_group.rs`, `comparison_split.rs`, `session_restore_order.rs` | `tauri/src/components/ImageWindow.vue`, `DesktopSwitcher.vue`, `MinimizedBar.vue`, `CompareStrip.vue`, `logic/canvas.ts` |
| Workflow steps (seven, step bar) | `crates/core/src/module.rs` (`WorkflowStep`) | `tauri/src/logic/workflow.ts`, `components/StepBar.vue` |
| Project folder, manifest, frame import | `crates/stacking/src/frame_project.rs`, `frame_project_file.rs`, `project_folder.rs`, `frame_import.rs`, `stacking_session.rs`, `frame_relink.rs` | `src-tauri/src/frames/`, `tauri/src/frames/` |
| Frames step: table, statuses, sidebar, sort | `crates/stacking/src/frame_table.rs`, `frame_listing.rs` | `tauri/src/frames/components/` (`FramesStep`, `FramesTable`, `FramesSidebar`, `FramesMenu`), `src-tauri/src/frames/table.rs` |
| Analyze step: measuring, storage, scoring, night chart | `crates/stacking/src/frame_analysis.rs`, `frame_analysis_store.rs`, `frame_analyzer.rs`, `frame_assessment.rs`, `night_chart.rs`, `frame_review.rs`, `loupe.rs`, `analysis_settings.rs`; `crates/core/src/star_detection.rs`, `cropping.rs` | `src-tauri/src/analyze/`, `tauri/src/analyze/components/` |
| Reference frame from the analysis | `crates/stacking/src/pipeline_analysis.rs`, `frame_assessment.rs`, `stack_reference.rs`, `reference_solver.rs`, `reference_world.rs` | `src-tauri/src/analyze/field.rs` |
| Capture sessions (nights), assignment, migration | `crates/stacking/src/sessions.rs`, `session_editing.rs`, `session_migration.rs`, `session_calibration.rs` | `tauri/src/frames/components/FramesMenu.vue`, `src-tauri/src/frames/` |
| Manage Sessions window | `crates/stacking/src/session_manager.rs` | `tauri/src/frames/components/SessionManagerDialog.vue` |
| Sessions and Calibration window | `crates/stacking/src/calibration_matrix.rs` | `tauri/src/frames/components/CalibrationDialog.vue` |
| Which frames belong together (sets), which flat/dark/bias a light group gets | `crates/stacking/src/calibration_sets.rs` | – |
| Fit checks / warnings, start blockers | `crates/stacking/src/stacking_checks.rs`, `stack_start_blocker.rs` | `tauri/src/stack/components/StackQuestions.vue`, `src-tauri/src/stack/attention.rs` |
| Disk space estimate, free space check | `crates/stacking/src/stacking_space.rs` | `src-tauri/src/stack/` |
| Stacking pipeline (plan, step order, masters-only) | `crates/stacking/src/stacking_pipeline.rs`, `pipeline_plan.rs`, `pipeline_masters.rs`, `pipeline_analysis.rs`, `pipeline_variants.rs` | `src-tauri/src/stack/run.rs` |
| Step trait, run context, cache | `crates/stacking/src/step.rs`, `step_cache.rs`, `project_cache.rs` | – |
| Individual steps | `raw_conversion_step`, `master_frame_step`, `calibration_step` (+ `calibration_math`), `debayer_step`, `alignment` (+ `alignment_report`), `trail_removal_step`, `integration_step` (+ `sigma_clipping`), `tile_stack_step` in `crates/stacking/src/` | – |
| Master library, project masters, matching, naming | `crates/stacking/src/master_library.rs`, `project_masters.rs`, `master_matching.rs`, `master_naming.rs`, `master_listing.rs`, `master_validity.rs` | `src-tauri/src/frames/masters.rs`, `tauri/src/frames/library.ts`, `components/MastersPage.vue` |
| Stack run of a project folder without a window; settings for a run | `crates/stacking/src/project_stack_run.rs`, `project_stack_settings.rs`, `stacking_settings.rs` | `src-tauri/src/stack/run.rs` |
| Stack queue (SIDEREA-157) | `crates/stacking/src/stack_queue.rs`, `stack_queue_file.rs`, `stack_queue_estimate.rs`, `stack_queue_runner.rs` | `src-tauri/src/stack/queue.rs`, `tauri/src/stack/components/QueueDialog.vue` |
| Stack variants (SIDEREA-159) | `crates/stacking/src/stack_variant.rs`, `stack_variant_adoption.rs`, `stack_variant_cells.rs`, `plan_variant.rs`, `pipeline_variants.rs`, `project_results.rs` | `src-tauri/src/stack/variants.rs`, `tauri/src/stack/components/VariantsDialog.vue`, `CompareStrip.vue` |
| Mosaic mode (SIDEREA-156) | `crates/stacking/src/mosaic/`, `mosaic_tile.rs`, `tile_stack_step.rs` | `src-tauri/src/stack/mosaic.rs`, `tauri/src/stack/components/MosaicSection.vue` |
| Run log | `crates/stacking/src/stacking_log.rs`, `stacking_log_header.rs`, `stacking_log_writer.rs`, `project_logs.rs`, `log_text.rs` | `src-tauri/src/stack/activity.rs`, `tauri/src/stack/components/RunPanel.vue` |
| Stack step UI | `crates/stacking/src/stack_summary.rs`, `run_progress.rs` | `tauri/src/stack/components/StackStep.vue`, `StackSettings.vue`, `StackOverview.vue`, `src-tauri/src/stack/overview.rs` |
| Frame report of a stack (sidecar record, model, PDF, CSV, plan basis) | `crates/stacking/src/report/`, `stack_basis.rs`, `project_results.rs` | `src-tauri/src/export_step/report.rs` |
| Results folder, recent projects, sizes | `crates/stacking/src/project_results.rs`, `recent_projects.rs`, `folder_size.rs` | `src-tauri/src/stack/results.rs`, `tauri/src/stack/components/ResultsList.vue` |
| Plate solving, sky catalogs, overlays | `crates/astrometry/src/solver/`, `catalogs.rs`, `overlay.rs`, `label_placer.rs`; data in `crates/astrometry/catalogs/` | `src-tauri/src/catalogs.rs`, `analyze/field.rs` |
| Status bar resource readout | `crates/core/src/readout.rs` (pixel values) | `src-tauri/src/monitor/`, `tauri/src/monitor/ResourceReadout.vue` |
| Help viewer | – | `src-tauri/src/help/`, `tauri/src/help.ts`, `logic/help.ts`; content in `docs/` |
| Design tokens, icons, colors | – | `tauri/src/styles/`, `components/Icon.vue`, `ModuleIcon.vue`, `tauri/src/assets/`, `theme.ts`; rules in `DESIGN.md` |
| Localization | `crates/<crate>/locales/{en,de}.json`, `crates/core/tests/localization.rs` | `tauri/src/locales/`, `tauri/src/i18n/`, `src-tauri/src/l10n.rs` |
| iOS viewer | – | `AppMobile/`, `Packages/SidereaViewerKit/` |

## Other folders

| Folder | Content |
|---|---|
| `project.yml` | XcodeGen spec of the iOS viewer (`SidereaViewer`) |
| `Design/` | App icon (Icon Composer), design mockups |
| `docs/` | VitePress user docs, English (`guide/`, `modules/`) and German (`de/`); rules in `docs/README.md` |
| `scripts/` | `install-tauri.sh`, `package-tauri.sh`, `check-version.sh`, `tauri-icon.sh`, `install-ios.sh` (viewer to the iPhone Duo), `check-rust.sh` + `check-crate-deps.sh` (Rust workspace checks), `sync-carbon.sh`, `build-catalog/` (inputs and README of the catalog build), `code-index.sh` (this file), `hooks/commit-msg` (warns on one-language help pages) |
| `crates/` | Rust crates (SIDEREA-229, SIDEREA-231): `core`, `io`, `modules`, `astrometry`, `session`, `stacking`, `libraw`, `reference`, `benchmark` as `stack-*` crates (rule: `scripts/check-crate-deps.sh`); root `Cargo.toml`, `rust-toolchain.toml`, `deny.toml`, `about.toml` |
| `crates/libraw/vendor/LibRaw` | vendored LibRaw 0.22.2 — never edit |
| `testdata/` | `reference/small` (committed results of the Swift core), `reference/large` (local, ignored), `raw/` (RAW fixture) |
| `crates/*/tests` | integration tests, one file per topic (list below) |

## File map

<!-- BEGIN GENERATED FILE MAP -->
_Generated by `scripts/code-index.sh` — do not edit by hand. Rust paths are relative to `src/`; `+X` = extension of X (Swift)._

### crates/astrometry (Rust)

- `bin/build-catalog.rs` (181) — –
- `catalogs.rs` (73) — read_file, AstrometryCatalogs, repository_resource_dir
- `constellations.rs` (163) — Constellation, ConstellationCatalog
- `coordinate.rs` (59) — CatalogCoordinate
- `crc32.rs` (59) — checksum
- `credits.rs` (26) — CREDITS_EN, CREDITS_DE, credits
- `deep_sky.rs` (181) — DeepSkyType, DeepSkyObject, DeepSkyCatalog
- `error.rs` (43) — CatalogError
- `importers/ascii.rs` (100) — for_each_line, for_each_line_in_file, split, decimal, string
- `importers/iau_names.rs` (108) — IauStarNamesImport, IauImportResult
- `importers/mod.rs` (29) — text_lines
- `importers/openngc.rs` (190) — OpenNgcImport, OpenNgcResult, designation_from, sexagesimal
- `importers/star_sources.rs` (460) — StarImportResult, StarImportError, StarSource, NeutralCsvSource, GaiaCsvSource, Tycho2Layout, Tycho2LineResult, Tycho2Row, Tycho2RowResult, Tycho2Source
- `importers/tycho2_colors.rs` (130) — StarColorImportResult, Tycho2ColorLineResult, Tycho2ColorSource
- `json_catalog.rs` (62) — CatalogSourceInfo, decode, encode
- `json_util.rs` (24) — number, object_bytes
- `label_placer.rs` (258) — OverlayRect, LabelMetrics, LabelRequest, LabelPosition, PlacedLabel, CORE_SIZE, place, place_default
- `layout.rs` (185) — BAND_COUNT, StarCatalogLayout, le32, le16, read_u16s, read_i16s, read_u32s, padded_len, RawHeader, read_header, HEADER_SIZE
- `lib.rs` (43) — –
- `named_stars.rs` (95) — NamedStar, NamedStarCatalog
- `overlay.rs` (468) — Shape, OverlayObject, OverlayStar, SkyOverlayOptions, SkyOverlay, ViewTransform, common_name, pixel_direction
- `precession.rs` (47) — J2000_JULIAN_DAY, B1875_JULIAN_DAY, precess
- `solver/context.rs` (59) — SolveContext
- `solver/mod.rs` (220) — PlateSolver
- `solver/quad_index.rs` (469) — FIRST_DIAMETER, BAND_COUNT, DIAMETER_RATIO, STARS_PER_CELL, CELL_FRACTION, Thinning, QuadBandSpec, SkyRegion, QuadBand
- `solver/quad.rs` (197) — P2, CIRCLE_SLACK, QUANTIZED_LOW, QUANTIZED_SPAN, Labelled, Frame, frame_coordinates, labellings, quantize, quantize_code, ImageQuad, generate_image_quads
- `solver/refinement.rs` (500) — P2, LinearTan, StarMatch, MatchResult, match_stars, root_mean_square_linear, least_squares, RefinementResult, fit_linear, iterate, fit_distortion, root_mean_square_wcs
- `solver/run.rs` (562) — SolveRun
- `solver/types.rs` (174) — DetectedStar, SolveHints, SolveOptions, PlateSolution, PlateSolveFailure, SolveControl
- `solver/verification.rs` (164) — MagnitudeProfile, log10_false_alarm
- `star_catalog.rs` (355) — CatalogStar, StarCatalogInfo, StarCatalog, GridPosition, grid_position, assemble_file, cell_starts, encode_star_catalog
- `star_colors.rs` (356) — StarColor, StarColorCatalogInfo, StarColorCatalog, encode_star_color_catalog, TYCHO_VALID_COLOR_RANGE, tycho_temperature_kelvin
- `vec3.rs` (129) — Vec3, TangentFrame

### crates/benchmark (Rust)

- `lib.rs` (8) — –
- `main.rs` (46) — –
- `options.rs` (148) — Options, USAGE
- `random.rs` (145) — SeededGenerator
- `runner.rs` (444) — perform
- `star_field.rs` (122) — StarField
- `timing.rs` (105) — NAME_WIDTH, Measurement, padded

### crates/core (Rust)

- `analysis.rs` (22) — ImageAnalysis
- `aperture_photometry.rs` (106) — ApertureMeasurement, MINIMUM_BACKGROUND_PIXELS
- `catalog_color_fit.rs` (134) — MINIMUM_STARS, CatalogFitStar, CatalogFitResult, CatalogFitError, fit_catalog_colors
- `catalog_star_color.rs` (68) — CatalogStarColor, CatalogStarColorProvider, CatalogStarColorRegistry
- `channel_response.rs` (82) — ChannelResponse, FilterDoesNotOverlap
- `channel_shift.rs` (158) — MAX_MATCH_DISTANCE, MINIMUM_MATCHES, ChannelOffset, ChannelShift
- `core_texts.rs` (21) — catalog, trf
- `cropping.rs` (46) — –
- `debayer.rs` (68) — –
- `deconvolution.rs` (320) — DeconvolutionSettings, DeconvolutionError, Deconvolution
- `display.rs` (111) — DisplayComponents
- `distance_transform.rs` (76) — DistanceTransform
- `error.rs` (97) — ImageError
- `gaussian_blur.rs` (362) — GaussianBlur, check_plane, blurred_complete_into
- `gaussian_psf.rs` (210) — GaussianPsf, EllipticalKernel
- `histogram.rs` (130) — Histogram
- `image_blending.rs` (100) — –
- `image_buffer.rs` (208) — ImageBuffer
- `l10n.rs` (394) — Language, language, set_language, TextLanguage, DualText, fill, decimal, decimal_in, CatalogError, Catalog
- `lib.rs` (102) — –
- `mask_overlay.rs` (98) — MaskTint, MaskOverlay
- `metadata.rs` (293) — BayerPattern, RightAngleTransform, FrameType, PixelBinning, ImageMetadata, ImageMetadataField
- `midtones.rs` (20) — midtones_transfer
- `module.rs` (406) — ModuleCategory, WorkflowStep, ModuleError, ProcessingModule, CompanionImage, TransferCurveProviding, ChannelLinking, DuplicateModuleId, ModuleRegistry, ModuleInfo
- `paint_brush.rs` (221) — PaintMode, PaintBrush, PaintStroke
- `paint_history.rs` (155) — PaintEditKind, PaintEdit, PaintHistory
- `painted_mask.rs` (303) — MaskRegion, PaintedMask
- `parallel.rs` (58) — perform, map_ranges
- `parameters.rs` (630) — ParameterScale, ParameterUnit, HistogramMarker, ParameterChannel, CurveChannelSwitch, ParameterOption, ParameterCondition, ParameterKind, ParameterValue, ImageReference, ParameterDescriptor, ParameterValues
- `psf_estimation.rs` (205) — PsfEstimate, PsfEstimator
- `readout.rs` (84) — ReadoutChannel, PixelReadout
- `resampling.rs` (669) — SimilarityTransform, Interpolation, WarpGrid
- `richardson_lucy.rs` (357) — NoiseEstimate, RichardsonLucy
- `sky.rs` (187) — SkyCoordinate
- `spectral_curve.rs` (257) — SpectralCurveError, SpectralCurve, ImportedSpectralCurve
- `star_color_model.rs` (120) — StarColorRatios, StarColorModel
- `star_detection.rs` (522) — Star, StarDetector, BackgroundGrid, GridRow
- `star_mask.rs` (103) — StarMask
- `star_removal.rs` (613) — StarRemoval
- `starlet.rs` (265) — StarletTransform, smoothed
- `statistics.rs` (174) — ChannelStatistics, median
- `step_mask.rs` (352) — StepMaskKind, StepMask, MaskedResult, apply_reporting_mask
- `stretch_measurements.rs` (108) — ChannelExtremes, ClippingCount
- `stretch.rs` (109) — DEFAULT_SHADOWS_CLIPPING, DEFAULT_TARGET_BACKGROUND, StretchChannel, DisplayStretch
- `threads.rs` (92) — available, limit, set_limit, install
- `tone_curve.rs` (527) — CurvePoint, ToneCurveProblem, ToneCurve, CurveStrength, ToneCurveSet, CurveChannel
- `wcs.rs` (631) — PixelPoint, Matrix, Term, Polynomial, SipInverse, Sip, Wcs

### crates/io (Rust)

- `error.rs` (152) — ImageFileError
- `export/estimate.rs` (89) — ExportSizeEstimate, estimate, estimate_for_output
- `export/file_name.rs` (220) — MAX_FILE_NAME_BYTES, FALLBACK_NAME, MAXIMUM_BYTES, is_forbidden, sanitized_text, windows_safe, sanitized, default_name, file_name, resolve, resolve_together
- `export/mod.rs` (16) — –
- `export/overlay/compositor.rs` (307) — OverlayBitmap, OverlayTextRequest, OverlayTextRasterizer, bordered, padding_for, apply
- `export/overlay/export.rs` (105) — estimate_with_overlay
- `export/overlay/layout.rs` (138) — OverlayRect, OverlayBlockFrame, OverlayLayout
- `export/overlay/logo.rs` (260) — OverlayLogoDecoder, RasterLogoDecoder
- `export/overlay/mod.rs` (29) — –
- `export/overlay/model.rs` (710) — OverlayAnchor, Horizontal, Vertical, OverlayColor, OverlayReference, OverlayPlacement, OverlayTextAlignment, OverlayShadow, OverlayOutline, BUNDLED_FONT_FAMILY, OverlayText, OverlayLogo, OverlayLogoError, OverlayContent, OverlayBlock, OverlayBorder, OverlayError, BorderPixels, Overlay
- `export/overlay/placeholder.rs` (397) — OverlayLanguage, OverlayDay, OverlayContext, OverlayPlaceholder
- `export/overlay/preset.rs` (471) — OverlayPreset, OverlayPresets, OverlayPresetError, OverlayPresetImport, OverlayPresetFile, OverlayPresetLibrary, OverlayPresetListing
- `export/overlay/rasterizer.rs` (460) — PLEX_SANS_REGULAR, PLEX_SANS_BOLD, BundledFontRasterizer
- `export/pixels.rs` (39) — samples16, samples8
- `export/preparation.rs` (92) — fitted_size, displayed, resized, prepared
- `export/settings.rs` (216) — ExportStretch, ExportSize, ExportFormat, ExportSettings, ExportPreset
- `export/writer.rs` (60) — ExportWriter
- `file_header.rs` (165) — MAXIMUM_XISF_HEADER_BYTES, FileHeader
- `fits/header.rs` (389) — STRUCTURAL_KEYWORDS, Header, is_blank, trim_blanks, keywords_covered_by, raw_value_in_field, string_from_raw, finite_number, exposure, positive, metadata_from_header, cards_for, cards_with, push_number, card, number, quoted
- `fits/mod.rs` (19) — BLOCK_SIZE, CARD_SIZE, FILE_EXTENSIONS
- `fits/reader.rs` (435) — FitsReader, FitsImageInfo, read_header_bytes
- `fits/region.rs` (188) — FitsRegion
- `fits/world.rs` (340) — pointing, binning, world_coordinates, world_coordinate_keywords, world_coordinate_cards, hint_cards
- `fits/writer.rs` (128) — FitsWriter
- `format.rs` (165) — ImageReader, ImageWriter, ImageFormatRegistry, write_atomically, write_atomically_with
- `l10n.rs` (48) — catalog, tr, trf, trf_in, tr_dual, tr_for, trf_for
- `lib.rs` (24) — –
- `painted_mask_codec.rs` (308) — PaintedMaskCodecError, PaintedMaskCodec
- `raster/color.rs` (191) — srgb_encode, srgb_decode, Curve, Decoding
- `raster/decode.rs` (300) — –
- `raster/encode.rs` (290) — encode_tiff32, encode_tiff16, encode_png16, encode_jpeg, encode_tiff32_linear, encode_png16_linear
- `raster/icc.rs` (368) — Tone, decoding, profile
- `raster/mod.rs` (44) — Samples, ColorTag, Raster
- `raster/reader.rs` (113) — RasterReader, RasterWriter
- `raw/clock.rs` (224) — number, fits_string, iso_date, unix_time_of_exif_clock, camera_clock, host_offset, days_from_civil
- `raw/develop.rs` (184) — Development
- `raw/levels.rs` (280) — BlackLevels, validate_sensor, not_bayer_rgb
- `raw/mod.rs` (392) — LibRawReader, DevelopedRawReader
- `snapshot_file.rs` (181) — file_extension, silent_directory, base_name, next_name, file_name
- `spool.rs` (67) — SpoolTicket, ImageSpool
- `xisf/header.rs` (498) — SIGNATURE, PREAMBLE_SIZE, is_safe_xml, HeaderCard, cards_of_first_image
- `xisf/mod.rs` (14) — FILE_EXTENSIONS
- `xisf/reader.rs` (75) — XisfReader
- `xisf/writer.rs` (155) — XisfWriter

### crates/libraw (Rust)

- `lib.rs` (335) — FILE_UNSUPPORTED, UNSUFFICIENT_MEMORY, DATA_ERROR, IO_ERROR, TOO_BIG, LibRawError, RawInfo, RawBitmap, RawFile, host_local_time

### crates/modules (Rust)

- `arcsinh_stretch.rs` (234) — ArcsinhStretchModule
- `background_neutralization.rs` (212) — BackgroundNeutralizationModule
- `channel_shift.rs` (246) — ChannelShiftModule, formatted_offset
- `color_calibration.rs` (522) — SATURATION_LEVEL, MINIMUM_USABLE_STARS, CATALOG_MATCH_RADIUS, UsableStar, ColorCalibrationModule
- `crop.rs` (177) — CropAspect, CropModule
- `curves.rs` (112) — CurvesModule
- `debayer.rs` (106) — DebayerModule
- `deconvolution.rs` (216) — DeconvolutionModule
- `gradient_removal.rs` (470) — GradientRemovalModule
- `green_removal.rs` (116) — GreenRemovalModule
- `histogram_stretch.rs` (204) — HistogramStretchModule
- `invert.rs` (57) — InvertModule
- `l10n.rs` (38) — catalog, translate, tr, trf, tr_dual
- `lib.rs` (88) — builtin_modules, builtin_registry
- `luminance_combine.rs` (141) — LuminanceCombineModule
- `noise_reduction.rs` (249) — NoiseReductionModule
- `recombine_stars.rs` (155) — RecombineStarsModule
- `remove_stars.rs` (132) — RemoveStarsModule
- `resample.rs` (186) — ResampleModule
- `rotate.rs` (136) — RotateModule
- `saturation.rs` (131) — SaturationModule
- `spectral_curve_library.rs` (118) — SpectralCurveKind, SpectralCurveEntry, SpectralCurveLibrary
- `star_reduction.rs` (160) — StarReductionModule
- `unsharp_mask.rs` (113) — UnsharpMaskModule

### crates/reference (Rust)

- `case.rs` (470) — Preset, Layout, Array, LoadError, Skipped, ReferenceSet, Case
- `compare.rs` (541) — Deviation, ValueDeviation, CompareError, compare_arrays, compare_values
- `lib.rs` (27) — –
- `tolerance.rs` (109) — Tolerance, ToleranceClass

### crates/session (Rust)

- `apply_blocker.rs` (44) — ApplyBlocker
- `cancel.rs` (42) — CancelToken
- `canvas_desktops.rs` (275) — WindowDisposal, CanvasDesktops
- `canvas_drop.rs` (73) — EDIT_PROJECT_EXTENSION, SESSION_EXTENSION, DropItem, drop_items
- `canvas_layout.rs` (465) — CanvasRect, WindowState, CanvasWindow, CanvasLayout
- `canvas_session_file.rs` (397) — ViewState, CanvasSessionWindow, CanvasSessionPlacement, CanvasSessionContents, CanvasSessionFileError, CanvasSessionFile
- `compare_group.rs` (371) — LinkedView, CompareGroup, CompareGroups, BlinkSequence
- `comparison_split.rs` (316) — ComparisonSplit, ComparisonLayout, ZoomComparisonLayout
- `edit_project.rs` (503) — EditSource, EditProject, EditProjectFileError, EditProjectFile
- `external_tool_handoff.rs` (234) — HandoffError, ExternalToolHandoff, FileSettleDetector
- `history.rs` (53) — HistoryEntry, PaintedMaskChange
- `l10n.rs` (26) — catalog, tr, trf
- `lib.rs` (82) — lock
- `mask_painting.rs` (288) — PaintedState
- `project_workspace.rs` (242) — ProjectWorkspaceAction, SessionKind, ProjectWorkspacePolicy, ProjectWorkspaceSource, is_plain_relative_path
- `region_preview.rs` (236) — PreviewRegion, RegionPreviewError, preview_region
- `replay.rs` (170) — ImageLookup, EXTERNAL_STEP_PREFIX, AppliedStep, ReplayFailure, restored_step, restored_values
- `session_restore_order.rs` (109) — SessionRestoreNode, ImageCandidate, ImageMatch, match_reference, restore_order
- `session.rs` (1300) — SessionOptions, SessionError, ApplyOutcome, ApplyJob, PreviewRequest, State, Inner, Session
- `snapshot.rs` (110) — HistoryEntryInfo, RunningKind, RunningInfo, PreviewStatus, PreviewInfo, PaintInfo, SessionSnapshot
- `whats_new.rs` (559) — WhatsNewEntry, WhatsNewRelease, SUMMARY_LIMIT, release

### crates/stacking (Rust)

- `alignment_report.rs` (188) — AlignmentGeometry, AlignmentStatus, FrameAlignment, ReferenceChoice, FrameNormalization, AlignmentResults
- `alignment.rs` (785) — StarMatcher, Pair, AlignmentStep
- `analysis_presumption.rs` (50) — AnalysisPresumption
- `analysis_settings.rs` (150) — AnalysisSettings, StoredAnalysis
- `calibration_math.rs` (262) — MINIMUM_FLAT_VALUE, CalibrationMath
- `calibration_matrix.rs` (1494) — Origin, Column, CellId, Action, FrameChoice, MasterOption, WithoutFlatChoice, Popover, Cell, Row, Check, MatrixResult, BuiltMasterSlots, CalibrationMatrix, built_master_slots
- `calibration_sets.rs` (2088) — MasterSlot, ExposureGroup, ExposureSetKey, FrameSet, LightSet, DarkMatch, FrameSets, CalibrationLookup, CalibrationCellState
- `calibration_step.rs` (195) — CalibrationStep
- `cancellation.rs` (39) — CancellationFlag
- `capture_clock.rs` (125) — –
- `debayer_step.rs` (71) — DebayerStep
- `error.rs` (148) — StackingError
- `folder_size.rs` (58) — FolderSize, FileSize
- `frame_analysis_store.rs` (257) — AnalysisStamp, FrameAnalysisStore
- `frame_analysis.rs` (186) — StarMark, FrameMetrics, FrameMeasurement, FrameAnalysisOutcome, FrameAnalysis
- `frame_analyzer.rs` (306) — MeasureFn, FrameAnalyzer
- `frame_assessment.rs` (611) — AnalysisMetric, AnalysisReason, AnalysisGroupKey, FrameAssessment
- `frame_import.rs` (243) — UnrecognizedFrames, FrameImport
- `frame_listing.rs` (872) — FrameSelection, DetailOptions, ListingRow, NodeLevel, ListingNode, ListingHeader, ListingItem, ListingGroup, SessionMenuChoice, SessionMenu, SessionNodeMenu, FrameListing
- `frame_project_file.rs` (783) — CURRENT_FILE_VERSION, FileBookmarking, NoBookmarks, FrameProjectFileError
- `frame_project.rs` (366) — FrameEntry, MissingFrame, FrameProject
- `frame_relink.rs` (190) — RelinkMatch, RelinkFound, FrameRelink
- `frame_review.rs` (59) — FrameReview
- `frame_table.rs` (972) — TableMetric, TableMark, FrameTableMetrics, FrameTableAssessment, ReferenceRole, FrameTile, FrameTableInputs, FrameStatus, FrameTableRow, FrameTableFilter, FrameSortKey, FrameSort, FrameTableSummary, SidebarSession, SidebarGroup, FrameSidebar, FrameTable, review_step
- `image_content.rs` (253) — ImageContentRow, ImageContent, SolvedField
- `integration_step.rs` (611) — IntegrationResult, IntegrationStep
- `l10n.rs` (53) — catalog, tr, trf, tr_en, tr_log, tr_log_step
- `lib.rs` (212) — –
- `log_text.rs` (88) — LogText, ErrorText
- `loupe.rs` (230) — LoupeRegion, LoupeMode, Loupe
- `master_frame_step.rs` (381) — MasterFrameKind, MasterFrameStep
- `master_library.rs` (1162) — MasterKind, MasterEntry, MasterLibraryError, MasterLibrary, is_master, master_uses_camera_clock, is_bias_subtracted, entry_from_header, camera_in, iso8601, parse_iso8601
- `master_listing.rs` (160) — MasterListRow, MasterListSection, MasterListing
- `master_matching.rs` (1064) — MasterMatchReference, MatchCriterion, MatchOutcome, MasterMatchReason, MasterMatch, MasterChoice, MasterSuggestion, MasterMatcher, PremadeMasters, MasterFiles
- `master_naming.rs` (325) — MasterNaming
- `master_validity.rs` (133) — MasterValidity
- `mosaic_tile.rs` (3) — –
- `mosaic/background.rs` (808) — BoxIndex, PairKey, BoxStatistics, Plane, BackgroundModel, MosaicBackground, LeastSquares
- `mosaic/blend.rs` (225) — MosaicBlend
- `mosaic/checks.rs` (698) — SolveFailure, TileSolveState, MosaicCheckTile, Severity, MosaicCheck, MosaicChecks
- `mosaic/composer.rs` (544) — MosaicTileInput, TilePlacement, ComposedMosaic, MosaicComposer, parked_directory
- `mosaic/frame_positions.rs` (194) — FramePositions
- `mosaic/grid.rs` (224) — IntPoint, PixelRect, MosaicError, TileFootprint, MosaicGrid
- `mosaic/mod.rs` (43) — TileId
- `mosaic/overview.rs` (402) — TileOutline, MosaicMap, unmatched_frames, MosaicOverview
- `mosaic/placement.rs` (529) — SeamCorrection, StarMatch, Refinement, MosaicPlacement
- `mosaic/plan.rs` (368) — RunUnit
- `mosaic/project_tiles.rs` (115) — –
- `mosaic/reference_world.rs` (60) — TilePlate, ReferenceWorld, MosaicAnalysis
- `mosaic/run.rs` (896) — MosaicLogSummary, MosaicLogTile
- `mosaic/settings.rs` (74) — MosaicLimits, MosaicSettings, MosaicInfo
- `mosaic/tile_exposure.rs` (170) — TileExposureRow, TileExposure
- `mosaic/tile_layout.rs` (346) — MosaicTile, FramePosition, TileSource, TileLayout
- `night_chart.rs` (632) — NightChartPoint, NightChartSegment, TimeLabel, NightChartRun, LabelAlignment, AxisLabel, LimitStep, AudioGraphEntry, AudioGraphSeries, AudioGraph, NightChart
- `parked_frame_notes.rs` (97) — ParkedFrameNotes
- `pipeline_analysis.rs` (173) — –
- `pipeline_masters.rs` (518) — BuiltFile, Masters, RunFiles, prepare_masters, save_masters
- `pipeline_plan.rs` (751) — needs_master, Source, LightGroup, Plan
- `pipeline_variants.rs` (518) — VariantPass, VariantEffect, VariantRawConversion
- `plan_variant.rs` (362) — GroupKey, VariantState
- `plate_solve_store.rs` (509) — SolveUserHints, SolvedPlate, SolveFailureRecord, PlateSolveOutcome, StoredPlateSolve, PlateSolveStore
- `preview_stretch_groups.rs` (89) — PreviewStretchLight, PreviewStretchGroups
- `project_cache.rs` (104) — ProjectCache, CacheSizes
- `project_copy.rs` (130) — –
- `project_export_overlay.rs` (155) — ProjectExportOverlay
- `project_folder.rs` (184) — ProjectFolder, SizePart, SizeBreakdown
- `project_logs.rs` (83) — ProjectLogs
- `project_masters.rs` (273) — MasterOrigin, ProjectMasters
- `project_results.rs` (384) — ResultFile, ResultName, VariantResult, ProjectResults, current_moment
- `project_stack_run.rs` (1002) — ProjectStackRun, Inputs, Phase, Update, UpdateSink, OutcomeStack, Outcome, RunResult, Preflight, Configuration, Failure, ProjectRunError, ProgressTracker
- `project_stack_settings.rs` (214) — ProjectStackSettings
- `raw_conversion_step.rs` (55) — RawConversionStep
- `recent_projects.rs` (196) — RecentProject, RecentProjects
- `reference_solver.rs` (220) — SolveFunction, SolveRequest, SolveAnswer, ReferenceSolver
- `reference_world.rs` (67) — –
- `report/csv.rs` (186) — csv, csv_data, quoted, safe
- `report/field.rs` (210) — FrameReportObject, FrameReportField, degrees_text, pixel_scale_text
- `report/mod.rs` (22) — –
- `report/model.rs` (867) — ReportLevel, Tile, NightRow, TileRow, MatrixCellText, MatrixRowText, CalibrationTable, AssignmentRow, FieldLines, StatusKind, FileRow, FileBlock, NightSection, Headings, SectionTitles, FrameReport, DASH, natural_precedes, status_text, session_title, zone_of
- `report/paper.rs` (205) — –
- `report/pdf_layout.rs` (1862) — –
- `report/pdf_text.rs` (188) — –
- `report/pdf.rs` (408) — FrameReportPdfError, FrameReportPdf
- `report/record.rs` (970) — Status, SessionInfo, File, MasterUse, CalibrationSource, CalibrationUse, TileRecord, Assignment, MatrixColumn, MatrixCell, MatrixRow, Matrix, FrameReportRecord, FrameReportError, PremadeMasterInfo, RecordSource, origin_of_code
- `report/wire.rs` (78) — –
- `run_progress.rs` (115) — RunProgress
- `session_calibration.rs` (859) — SessionMap, FlatPick, OverviewCell, OverviewRow, SessionOverview, SoleSession
- `session_editing.rs` (368) — FlatOverrideKey
- `session_manager.rs` (1132) — SessionKind, SessionRow, TileId, SessionTile, CalibrationPart, WithoutFlat, CalibrationLine, FrameSetLine, MergeTarget, SessionDetail, SessionAction, SessionManager
- `session_migration.rs` (146) — –
- `sessions.rs` (684) — CaptureScope, CaptureSession, SessionChoiceMode, SessionSortKey
- `sigma_clipping.rs` (195) — SigmaClipping, ClipResult, LANES, SortingNetwork
- `stack_basis.rs` (201) — BasisCalibration, BasisGroup, StackBasis, StackRunEvents
- `stack_queue_estimate.rs` (99) — StackQueueEstimate, Measurement
- `stack_queue_file.rs` (205) — StackQueueFile, StackQueueStore
- `stack_queue_runner.rs` (449) — Outcome, RunError, Progress, Run, project_run, Callbacks, StackQueueRunner
- `stack_queue.rs` (301) — EntryStatus, StackQueueEntry, StackQueue
- `stack_reference.rs` (181) — StackReference, ReferenceBlocker
- `stack_start_blocker.rs` (165) — StackStartBlocker
- `stack_summary.rs` (145) — GroupLine, LightColors, LightFormat, FilterLine, StackSummary
- `stack_variant_adoption.rs` (429) — VariantAdoption
- `stack_variant_cells.rs` (512) — VariantOption, VariantCellRow, VariantSessionRow
- `stack_variant.rs` (589) — Uuid, VariantSlot, VariantChoice, StackVariant, StackVariantInfo, StackVariantRun, VariantEntry
- `stacking_checks.rs` (1270) — StackingWarning, WarningSeverity
- `stacking_log_header.rs` (703) — Entry, Group, StackingLogHeader
- `stacking_log_writer.rs` (128) — StackingLogWriter
- `stacking_log.rs` (737) — LogClock, Outcome, StackingLog, duration
- `stacking_pipeline.rs` (1347) — REFERENCE_STEP_NAME, ANALYZE_STEP_NAME, reference_step, analyze_step, TrailRemovalDecision, BuiltMaster, StackedResult, PassEvents, UnitFiles, StackingPipeline, PlannedCalibration, stackable_frame_count
- `stacking_session.rs` (623) — FrameGroup, FrameInfo, SessionFrame, StackingSession, normalize, FrameGroupSummary
- `stacking_settings.rs` (108) — TrailRemoval, StackingSettings
- `stacking_space.rs` (547) — SpaceStep, SpacePlan, CachedStep, SpaceEstimate, StackingSpace, VolumeSpace, VolumeSpaceProviding, FixedVolumeSpace, file_byte_text
- `step_cache.rs` (451) — FileStamp, ConsumedFile, StepSkipped, TrailsMaskedRecord, RejectionsRecord, RejectionEntry, NormalizedRecord, StepRecord
- `step.rs` (651) — FrameRejection, StepName, StackingEvent, DisplayOnly, StepVariant, StepTile, StepLabel, StackingStep, EventSink, StackingContext, trace, StackingRun
- `swift_json.rs` (205) — SwiftJsonStyle, to_swift_json
- `text_order.rs` (92) — localized_standard_compare
- `tile_stack_step.rs` (127) — TileStackStep
- `time.rs` (981) — Moment, Zone, OffsetMarking, TextStyle, CaptureTime, is_night
- `trail_detection.rs` (1220) — TrailSegment, Trail, masking_trails, masked_by_trails, TrailDetector, WorkingScale
- `trail_removal_step.rs` (246) — TrailRemovalStep
- `undo_history.rs` (113) — UndoEntry, UndoHistory
- `untrusted_path.rs` (61) — reaches_network_or_device, reaches_network_or_device_on_windows

### tauri/src-tauri (Rust, the Tauri app)

- `analyze/access.rs` (56) — ProjectAccess, read, change
- `analyze/chart.rs` (394) — TIME_CHARACTER_WIDTH, metric_of, value_text, axis_title, PointDto, SegmentDto, LabelDto, ChartDto, ChartTick, ChartRequest, series_of, make, beyond, stepped, dragged
- `analyze/commands.rs` (394) — EVENT, analyze_status, analyze_table, analyze_rows, analyze_urls, analyze_menu, analyze_chart, analyze_beyond, analyze_limit_step, analyze_limit_drag, analyze_exclude, analyze_keep, analyze_exclude_marked, analyze_exclude_beyond, analyze_set_reference, analyze_start, analyze_stop, analyze_resume, analyze_preview, analyze_thumbnail, analyze_prefetch, analyze_loupe, analyze_close_loupe, analyze_leave, analyze_stars, analyze_field_refresh, analyze_field, analyze_field_retry, analyze_field_cancel, analyze_labels, analyze_marker, make_state
- `analyze/field.rs` (661) — FieldInput, Measured, Idle, FieldSink, FieldState, FailureDto, FieldDto, ContentRowDto, ObjectDto, StarDto, SolvedDto, PlacedDto, unavailable_reason
- `analyze/frames_access.rs` (15) — FramesAccess
- `analyze/mod.rs` (15) — –
- `analyze/preview.rs` (347) — PREVIEW_SIZE, THUMBNAIL_SIZE, CACHE_LIMIT, READERS, StretchChoice, AnalyzePreviews
- `analyze/state.rs` (1122) — AnalyzeEvent, Sink, RunNotes, NotesSource, AnalyzerFactory, AnalyzeState, StatusDto, MenuDto, ReferenceItem, StarsDto, Edited
- `analyze/table.rs` (268) — AnalyzeRequest, blocker_text, DeviationDto, RowDto, TableDto, TableCache
- `app_commands.rs` (577) — SETTINGS_WINDOW, Exchanges, compute_cores, about_credits, home_folder, unsaved_windows, settings_get, settings_set, set_system_language, settings_open, recent_projects, forget_recent_project, project_current, project_new, project_open, project_save_as, project_close, project_restore, project_save, EditOpenedDto, edit_project_open, edit_project_save, snapshot_plan, snapshot_exists, SnapshotSavedDto, snapshot_save, GraxpertStatusDto, graxpert_status, graxpert_send, graxpert_cancel, viewer_available, viewer_send, WhatsNewDto, WhatsNewEntryDto, whats_new_release, make_state
- `app_state.rs` (369) — ProjectInfo, RecentEntryDto, SavedWorkspace, AppState
- `catalogs.rs` (99) — BUNDLED_FOLDER, repository_root, find_catalog_directory, catalog_directory
- `documents.rs` (1352) — id_text, parse_id, SessionSink, OpenedDto, WindowViewDto, SavedViewDto, RestoredWindowDto, RestoredDto, DropItemDto, Documents, LinkedViewDto, FollowDto, GroupDto, BlinkDto
- `export_step/commands.rs` (218) — export_options, export_set_options, export_preset_options, export_change_format, export_overview, export_plan, export_write, export_preview, export_overlay_layout, export_overlay, export_overlay_enabled, export_overlay_set, export_logo_block, PresetAction, export_preset, export_report_overview, export_report_write
- `export_step/mod.rs` (8) — –
- `export_step/report.rs` (120) — LevelDto, ResultDto, ReportOverview, overview, WrittenReport, write
- `export_step/state.rs` (956) — CUSTOM_EDGE_RANGE, Source, ImageSource, FormatDto, OptionsDto, OverviewDto, PlanDto, Conflict, Written, OverlayDto, PresetDto, PlaceholderDto, LayoutDto, RectDto, FrameDto, OptionsMemory, ExportState, ActiveImage
- `frames/clear.rs` (60) — ClearGroupDto, ClearSummaryDto, summary_of, clear
- `frames/commands.rs` (427) — EVENT, make_state, frames_snapshot, frames_table, frames_rows, frames_urls, frames_menu, frames_session_menu, frames_edit, frames_undo, frames_redo, frames_save, frames_add, frames_cancel_import, frames_locate, frames_matrix, frames_sessions, frames_session_action, frames_library, frames_project_masters, frames_rename_master, frames_master_validity, frames_import_masters, frames_remove_master, frames_remove_library, frames_master_to_library, frames_reveal, frames_clear_summary, frames_clear_project, frames_show_logs, frames_header, frames_folder_holds_library, frames_change_library_folder, frames_preview, frames_prefetch, frames_loupe, frames_close_loupe
- `frames/masters.rs` (374) — library_folder, holds_library, Transfer, MasterRowDto, MasterSectionDto, MastersDto, LibraryDto, library_view, project_masters_view, library_masters, candidates, ValidityDto, rename, set_library_validity, import, remove_library_master, remove_library, change_folder, set_project_validity, remove_project_master, copy_to_library, move_to_library, kinds
- `frames/mod.rs` (16) — –
- `frames/preview.rs` (237) — PREVIEW_SIZE, CACHE_LIMIT, Picture, LoupeRequest, Previews
- `frames/reveal.rs` (118) — Platform, reveal_command, reveal, open_folder_command, show_logs, has_header, header_of
- `frames/state.rs` (1110) — FramesEvent, Sink, FramesSnapshot, EditAction, Edited, FramesState, rejected_message, picture_bytes, loupe
- `frames/store.rs` (261) — ProjectStore
- `frames/table.rs` (280) — FilterDto, SortDto, TableRequest, scope_of_key, StatusDto, RowDto, SummaryDto, TableDto, TableCache
- `frames/views.rs` (760) — ActionList, SidebarSessionDto, SidebarGroupDto, SidebarDto, sidebar_of, summary_of, MenuGroupDto, MenuSessionDto, MenuTileDto, MenuDto, menu_of, SessionNodeMenuDto, session_node_menu_of, ColumnDto, ChoiceDto, PopoverDto, CellDto, MatrixRowDto, CheckDto, MatrixDto, matrix_of, SessionRowDto, TileDto, PartDto, LineDto, FrameSetDto, MergeTargetDto, DetailDto, SessionsDto, sessions_of
- `frames/zone.rs` (32) — zone_named, system_zone
- `graxpert.rs` (243) — DOWNLOAD_URL, Os, Environment, FileProbe, RealFiles, Located, locate, LaunchPlan, launch_plan, Launcher, ProcessLauncher, exchange_folder
- `help/bridge.rs` (133) — STATE_PATH, PageHistory, parse_history, with_bridge, HelpAction, HelpWindowDto, HelpWindowState
- `help/files.rs` (183) — HelpResponse, BUNDLED_FOLDER, find_help_root, respond, with_red_light
- `help/mod.rs` (8) — –
- `help/pages.rs` (80) — Step, Topic, page
- `help/window.rs` (203) — HELP_WINDOW, SCHEME, page_url, is_help_url, browser_command, on_window_event, handle_request, update_title, show_page, help_action, help_window_state, help_open
- `identifier_migration.rs` (85) — OLD_IDENTIFIER, old_folder_of, copy_if_new, take_over_app_folders
- `l10n.rs` (45) — catalog, tr, trf, fn, tr_dual
- `lib.rs` (1302) — CommandError, CommandResult, open_path, open_raw_sensor_path, render_view, render_view_before, pixel_at, readable_extensions, raw_sensor_extensions, modules, session_state, start_preview, cancel_preview, apply_module, undo, redo, jump_to, set_shows_before, set_auto_stretch, set_linked_channels, histogram, current_image_size, stretch_extremes, stretch_clipping, stretch_histogram, stretch_curve, begin_stroke, extend_stroke, end_stroke, fill_mask, clear_mask, undo_paint, redo_paint, copyable_steps, copy_steps, clipboard_len, paste_steps, file_header, import_spectral_curve, auto_curve_pivot, usage, export_image, bench_file, bench_out, bench_log, bench_sleep, bench_exit, canvas_state, set_canvas_size, activate_window, close_window, move_window, set_window_frame, nudge_window, toggle_roll_up, toggle_maximize, minimize_window, restore_window, tile_windows, cascade_windows, activate_neighbour, add_desktop, select_desktop, remove_desktop, rename_desktop, move_window_to_desktop, move_window_to_new_desktop, classify_drop, save_session, open_session, compare_form, compare_set, compare_link, compare_unlink, compare_leave, compare_groups, blink_start, blink_tick, blink_toggle, blink_set_interval, blink_step, blink_stop, split_layout, split_dragged, split_moved, split_keep_visible, split_start, set_menu, take_opened_paths, quit_app, set_minimum_size, background_mode, run
- `main.rs` (6) — –
- `mask_overlay.rs` (129) — MaskTintDto, composite_mask
- `menu.rs` (235) — PredefinedDto, ItemDto, RoleDto, MenuDto, build
- `monitor/mod.rs` (301) — HIGH_LOAD_FRACTION, ByteStyle, cpu_reading, is_high, byte_text, DiskReading, Reading, Monitor, SystemVolumes
- `open_inbox.rs` (157) — OpenInbox, paths_of_urls, paths_of_args
- `quit_gate.rs` (29) — QuitGate, save_frames_on_unasked_exit
- `sampled_statistics.rs` (225) — SAMPLE_PER_CHANNEL, sampled_channel_statistics
- `settings.rs` (212) — Appearance, Language, TEXT_SIZES, PREVIEW_DIMENSIONS, MOSAIC_MEMORY_GB, Settings, SettingsStore
- `snapshot.rs` (92) — SnapshotPlan, plan, target, write
- `stack/activity.rs` (153) — Job, Activity, JobGuard
- `stack/attention.rs` (196) — Dock, RunAttention
- `stack/commands.rs` (505) — make_state, stack_snapshot, stack_overview, stack_mosaic, stack_edit, stack_edit_mosaic, stack_solve_tile, stack_start, stack_cancel, stack_run_state, stack_run_details, stack_save_rejection_map, stack_clear_cache, stack_variants, stack_variants_edit, stack_variant_tag, stack_use_variant, stack_discard_other_variants, stack_try_variant, stack_results_run, stack_results_delete, stack_attention_clear, stack_monitor_sample, GuardDto, stack_guard, stack_stop_for_quit, queue_state, queue_add, queue_add_open_project, queue_remove, queue_clear_finished, queue_start, queue_stop_after_current, queue_cancel_all, queue_cancel
- `stack/host.rs` (160) — Current, ProjectHost, StoreHost, AccessHost
- `stack/keep_awake.rs` (124) — while_awake, Awake
- `stack/mirror.rs` (518) — Input, Preview, ProjectMirror, MirrorRoot, preview_jpeg, mirror_project, after_run
- `stack/mod.rs` (17) — –
- `stack/mosaic.rs` (289) — load_adopting, load_adopting_pending, frame_tiles, TileRowDto, TileTableDto, MosaicCheckDto, OutlineDto, MapDto, MosaicDto, Section, section
- `stack/overview.rs` (595) — SIGMA_RANGE, SettingsEdit, SettingsDto, slot_key, apply_edit, undo_name, GroupDto, FilterDto, FormatDto, SummaryDto, CheckDto, BlockerDto, MasterRowDto, BuiltMasterDto, CacheDto, LightDto, SessionRowDto, CellDto, OverviewDto, OverviewInput, overview, typed_names, light_paths
- `stack/queue.rs` (458) — EVENT, EntryDto, QueueDto, QueueEnvironment, QueueService, duration_text, blocked_note
- `stack/results.rs` (96) — ResultDto, list, run_of, variant_of, other_variants, delete_other_variants, delete
- `stack/run.rs` (900) — EVENT, Emit, ResultOpener, NoOpener, StepRow, LogLine, ResultInfo, BuiltInfo, AlignmentRow, SkippedRow, RejectionMapInfo, RunPhase, RunState, RunDetails, duration_text, StartRequest, FrameNotes, NotesSink, StackRunner, prepare_live, stack_title
- `stack/state.rs` (457) — Options, MosaicEdit, StackSnapshot, StackState
- `stack/tile_solver.rs` (222) — EVENT, SolverFactory, catalog_factory, function_factory, requests, TileSolver
- `stack/variants.rs` (399) — OptionDto, CellDto, SessionChoiceDto, VariantDto, VariantsDto, VariantEdit, slot_text, Prepared, prepare, AdoptionDto, VariantTagDto, TriedVariant, slot_of_cell, dialog, apply, first_variant_id
- `stretch_window.rs` (192) — ExtremesDto, ClipLevelDto, ClippingDto, StretchSource, StretchHistogramRequest, ImageSizeDto
- `swift_import.rs` (113) — DOMAIN, Imported, candidate_paths, import_first, read
- `view.rs` (601) — MAX_OUTPUT_PIXELS, MAX_OUTPUT_EDGE, ViewRequest, ViewError, Pyramid, render_rgba
- `viewer_handoff.rs` (188) — CURRENT_FILE_NAME, MANIFEST_NAME, MANIFEST_VERSION, WRITE_LOCK, is_available, icloud_folder, folder_name, iso8601, Input, update_current, write_replacing
- `window_fit.rs` (85) — Size, DEFAULT_SIZE, BASE_MINIMUM, minimum_size, initial_size
- `workspace.rs` (1197) — DEFAULT_PREVIEW_MAX_DIMENSION, PREVIEW_DEBOUNCE_MS, WorkspaceError, WorkspaceResult, raw_sensor_extensions, DocumentDto, DisplaySettings, FieldDto, capture_fields, RenderRequestDto, ChannelDto, ReadoutDto, ExportKind, export_pixels, Clipboard, Workspace, BrushDto, BrushMode, HistogramDto, CopyableStepDto, HeaderDto, HeaderCardDto, UsageDto, parse_ps_usage, cpu_percent_between, process_usage

### tauri/src (window: TypeScript and Vue)

- `analyze/api.ts` (63) — status, table, rows, urls, menu, chart, beyond, limitStep, limitDrag, exclude, keep, excludeMarked, excludeBeyond, setReference, start, stop, resume, preview, thumbnail, prefetch, loupe, closeLoupe, leave, stars, fieldRefresh, field, fieldRetry, fieldCancel, labels, marker, onEvent
- `analyze/components/AnalyzePreview.vue` (519) — –
- `analyze/components/AnalyzeStep.vue` (97) — –
- `analyze/components/AnalyzeTable.vue` (340) — –
- `analyze/components/AnalyzeTopBar.vue` (90) — –
- `analyze/components/AnalyzeTransport.vue` (109) — –
- `analyze/components/ContentPanel.vue` (182) — –
- `analyze/components/NightChart.vue` (369) — –
- `analyze/components/Thumbnail.vue` (52) — –
- `analyze/logic/chart.ts` (126) — Plot, plotOf, xOf, yOf, valueAt, Rect, pointsIn, nearest, distanceFromWorseEdge, afterMarquee, Shape, SHAPES, shapeOf, markerPath, limitText, handleTop
- `analyze/logic/review.ts` (17) — reviewRequest, isReview, toggleSort
- `analyze/logic/transport.ts` (87) — FrameRef, SPEED, clampSpeed, playbackInterval, stepIndex, nextFrame, playbackTarget, preloadWindow, TransportAction, KeyPress, transportAction
- `analyze/state.ts` (400) — METRIC_CHOICES, analyze, adoptProject, startAnalyze, scheduleRefresh, refresh, refreshChart, setPlotWidth, chooseMetric, setLimit, stepLimit, excludeBeyond, sortBy, reviewFrames, showAll, selectedUrls, selectRow, contextRow, moveSelection, selectEverything, selectUrls, rowOf, shownUrl, stepFrame, setPlaying, setSpeed, togglePlaying, toggleExcludeShown, runTransport, centerLoupe, moveLoupe, setExcluded, setKept, setReference, excludeMarked, menuFor, stopAnalysis, resumeAnalysis, refreshField, setShowObjects, retryField, cancelField, loadStars, leaveAnalyze
- `analyze/types.ts` (217) — Metric, METRICS, SortKey, SortRequest, TableRequest, Status, RowStatus, Deviation, Row, TableAnswer, Menu, ChartPoint, ChartSegment, ChartLabel, Chart, Stars, Picture, LoupePicture, LoupeRequest, ContentRow, SkyObject, Solved, Field, Placed, AnalyzeEvent
- `api.ts` (336) — DocumentDto, RenderRequest, ReadoutDto, errorText, OpenedDto, openPath, pixelAt, readableExtensions, openRawSensorPath, rawSensorExtensions, renderView, renderViewBefore, modules, sessionState, startPreview, cancelPreview, applyModule, undo, redo, jumpTo, setShowsBefore, setAutoStretch, setLinkedChannels, histogram, autoCurvePivot, beginStroke, extendStroke, endStroke, fillMask, clearMask, undoPaint, redoPaint, copyableSteps, copySteps, clipboardLength, pasteSteps, FileHeaderDto, fileHeader, importSpectralCurve, UsageDto, usage, ExportKind, exportImage, benchSleep, benchFile, benchOut, benchLog, benchExit, canvasState, setCanvasSize, activateWindow, closeWindow, moveWindow, setWindowFrame, nudgeWindow, toggleRollUp, toggleMaximize, minimizeWindow, restoreWindow, tileWindows, cascadeWindows, activateNeighbour, addDesktop, selectDesktop, removeDesktop, renameDesktop, moveWindowToDesktop, moveWindowToNewDesktop, DropItemDto, classifyDrop, SavedView, saveSession, RestoredDto, openSession, LinkedView, Follow, BlinkDto, GroupDto, compareForm, compareSet, compareLink, compareUnlink, compareLeave, compareGroups, blinkStart, blinkTick, blinkToggle, blinkSetInterval, blinkStep, blinkStop, SplitLayout, splitStart, splitLayout, splitDragged, splitMoved, splitKeepVisible, setMenu, takeOpenedPaths, quitApp, setMinimumSize, computeCores, homeFolder, aboutCredits, unsavedWindows, setSystemLanguage, settingsGet, settingsSet, settingsOpen, helpOpen, helpAction, helpWindowState, RecentProjectDto, ProjectInfo, recentProjects, forgetRecentProject, projectCurrent, projectNew, projectOpen, projectSaveAs, projectClose, projectRestore, SavedWorkspace, projectSave, EditOpenedDto, editProjectOpen, editProjectSave, SnapshotPlan, snapshotPlan, snapshotExists, snapshotSave, GraxpertStatus, graxpertStatus, graxpertSend, graxpertCancel, GraxpertResult, viewerAvailable, viewerSend, WhatsNew, whatsNewRelease
- `App.vue` (126) — –
- `assets/iconFiles.ts` (20) — iconUrl, iconPartUrl, iconNames, iconPartNames
- `commands.ts` (415) — platform, shortcutText, withShortcut, menuContext, menuBar, runCommand, startCommands, stopCommands
- `components/AboutDialog.vue` (226) — –
- `components/AppDialogs.vue` (237) — –
- `components/CompareStrip.vue` (124) — –
- `components/ComparisonDivider.vue` (201) — –
- `components/CopyStepsDialog.vue` (98) — –
- `components/CropOverlay.vue` (283) — –
- `components/CurveEditor.vue` (210) — –
- `components/DesktopSwitcher.vue` (182) — –
- `components/HeaderDialog.vue` (173) — –
- `components/HelpButton.vue` (36) — –
- `components/HistogramView.vue` (62) — –
- `components/HistoryStrip.vue` (110) — –
- `components/Icon.vue` (30) — –
- `components/ImageSection.vue` (132) — –
- `components/ImageView.vue` (500) — –
- `components/ImageWindow.vue` (315) — –
- `components/Inspector.vue` (226) — –
- `components/MaskControl.vue` (85) — –
- `components/MenuBar.vue` (203) — –
- `components/MinimizedBar.vue` (93) — –
- `components/ModuleIcon.vue` (73) — –
- `components/ModuleTileGrid.vue` (84) — –
- `components/NumberControl.vue` (72) — –
- `components/SettingsView.vue` (243) — –
- `components/SpectralCurveControl.vue` (90) — –
- `components/SquareTile.vue` (41) — –
- `components/StartView.vue` (227) — –
- `components/StatusBar.vue` (92) — –
- `components/StepBar.vue` (115) — –
- `components/StretchAxis.vue` (36) — –
- `components/StretchPanel.vue` (354) — –
- `components/StretchPlot.vue` (160) — –
- `components/StretchTriangles.vue` (153) — –
- `components/Surface.vue` (94) — –
- `components/TileGrid.vue` (49) — –
- `components/Toolbar.vue` (149) — –
- `components/ToolPanel.vue` (103) — –
- `devBench.ts` (335) — runBenchIfRequested
- `export/api.ts` (30) — options, setOptions, presetOptions, changeFormat, overview, plan, write, preview, overlayLayout, overlay, setEnabled, setOverlay, logoBlock, preset, reportOverview, reportWrite
- `export/components/ExportStep.vue` (244) — –
- `export/components/OverlayEditor.vue` (351) — –
- `export/components/PreviewOverlay.vue` (204) — –
- `export/logic/overlay.ts` (126) — WHITE, MARGIN_RANGE, BORDER_RANGE, SIZE_RANGE, LOGO_SIZE_RANGE, SPACING_RANGE, clamp, isText, newText, addBlock, removeBlock, moveBlock, canMove, replaceBlock, withPlacement, withText, insertAt, withBorder, hasBorder, colorHex, colorFromHex, movedPlacement, screenOffset, neighbourBlock
- `export/logic/size.ts` (30) — LONG_EDGES, CUSTOM_RANGE, sizeChoice, parseEdge, sizeText
- `export/state.ts` (193) — exportStep, destination, startExport, refreshOverview, setOptions, choosePreset, chooseFormat, chooseFolder, runExport, answerQuestion, pushOverlay, setOverlayEnabled, setOverlay, presetAction, chooseReport, writeReport
- `export/types.ts` (146) — Format, FORMATS, PresetName, Options, Overview, Plan, Conflict, Written, Anchor, ANCHORS, Color, Placement, TextContent, LogoContent, Block, Border, Overlay, PresetInfo, OverlayAnswer, PresetAction, ReportOverview, ReportLevel, WrittenReport, Preview, Rect, Layout
- `frames/api.ts` (91) — snapshot, table, rows, urls, menu, sessionMenu, edit, undo, redo, save, add, cancelImport, locate, matrix, sessions, sessionAction, library, projectMasters, renameMaster, masterValidity, importMasters, removeMaster, removeLibrary, masterToLibrary, changeLibraryFolder, reveal, frameHeader, folderHoldsLibrary, preview, prefetch, loupe, closeLoupe, onEvent, clearSummary, clearProject, showLogs
- `frames/components/CalibrationDialog.vue` (500) — –
- `frames/components/FramePreview.vue` (406) — –
- `frames/components/FramesDialog.vue` (79) — –
- `frames/components/FramesMenu.vue` (160) — MenuEntry
- `frames/components/FramesQuestions.vue` (86) — –
- `frames/components/FramesSidebar.vue` (190) — –
- `frames/components/FramesStep.vue` (267) — –
- `frames/components/FramesTable.vue` (307) — –
- `frames/components/FramesTopBar.vue` (119) — –
- `frames/components/MastersPage.vue` (381) — –
- `frames/components/NameDialog.vue` (43) — –
- `frames/components/SessionManagerDialog.vue` (504) — –
- `frames/components/ValidityDialog.vue` (90) — –
- `frames/library.ts` (46) — changeLibraryFolder, askDeleteLibrary
- `frames/lifecycle.ts` (50) — hasUnsavedFrames, saveBeforeLeaving, saveFrames, askBeforeQuit
- `frames/logic/clear.ts` (22) — ClearQuestion, clearQuestion
- `frames/logic/lifecycle.ts` (34) — SaveAnswer, QuestionButton, questionButtons, saveQuestionKey
- `frames/logic/loupe.ts` (82) — Box, Corner, PANEL_PADDING, PANEL_HYSTERESIS, PANEL_MAX, PANEL_MIN, PANEL_STEP, ZOOMS, DEFAULT_ZOOM, fit, panelSide, positionAt, markerBox, panelBox, chooseCorner, movedLoupe
- `frames/logic/masters.ts` (22) — asksForTransfer, TRANSFERS, destructiveKey, folderName
- `frames/logic/matrix.ts` (59) — MATRIX, rowHeight, scrolls, borderOf, cellKey, isMarked, toggleMark, ORIGIN_TITLE
- `frames/logic/request.ts` (54) — ALL_SESSIONS, emptyFilter, emptyRequest, pickSession, pickGroup, showAll, isFiltered, toggleSort, ariaSort, sessionChosen, groupChosen, pruneFilter, sameRequest
- `frames/logic/reveal.ts` (7) — revealKey
- `frames/logic/selection.ts` (72) — Selection, NO_SELECTION, Modifiers, click, contextClick, move, selectAll, prune, ordered
- `frames/logic/selectionMenu.ts` (32) — MOVE_GROUPS, MoveGroup, SelectionFacts, selectionFacts
- `frames/logic/validity.ts` (54) — isNight, ValidityForm, formOf, validityOf, isReversed, isSavable, todayIn
- `frames/logic/virtual.ts` (37) — Window, visibleWindow, scrollToReveal, missingPages
- `frames/projectCommands.ts` (153) — followProject, newStack, reviewAllFrames, addToProject, openCalibration, openSessionManager, askClearProject, importMasterFrames, showLogs, moveSelectedTo, toggleExcludeSelected, removeSelected, openFrameAsImage, openSelectedAsImage, revealFrames, revealSelected
- `frames/state.ts` (400) — PAGE_SIZE, FramesPage, Placement, PLACEMENTS, frames, pageVersion, rowAt, selectedUrls, rowCount, refresh, ensureRows, chooseSession, chooseGroup, chooseAll, sortBy, reviewFrames, selectRow, contextRow, moveSelection, selectEverything, setPlacement, edit, askDeleteSession, undo, redo, saveProjectFrames, removeFrames, locateMissing, refreshSelectionFacts, menuFor, addPaths, addFramesDialog, addFoldersDialog, cancelImport, startFrames, resetFrames, adoptProject, loadMasters
- `frames/types.ts` (322) — GroupId, GROUPS, SidebarSession, SidebarGroup, Sidebar, FramesSnapshot, FilterRequest, SortKey, SortRequest, TableRequest, StatusKind, FrameRow, TableAnswer, FrameMenu, SessionNodeMenu, EditAction, Edited, FramesEvent, OriginId, ORIGINS, Choice, Popover, MatrixCell, Matrix, SessionRow, CalibrationPart, CalibrationLine, SessionDetail, Sessions, MasterRow, MastersList, Library, Validity, Transfer, Picture, LoupePicture, LoupeRequest, ClearSummary
- `help.ts` (25) — helpWindow, takeHelpWindow, openHelp
- `i18n/index.ts` (124) — LANGUAGES, Language, MessageKey, Arg, messagesOf, isLanguage, pickLanguage, systemLanguage, language, setLanguage, resolveLanguage, startLanguage, rememberLanguageSetting, fill, textIn, decimalIn, decimalText, t, translate, APP_NAME, msg
- `logic/about.ts` (19) — LICENSE_ID, SOURCE_URL, LicenseSection, loadLicenses
- `logic/browserKeys.ts` (34) — isBrowserKey
- `logic/canvas.ts` (143) — Rect, WindowMode, CanvasWindowDto, LayoutDto, CanvasDto, EMPTY_CANVAS, activeLayout, visibleWindows, minimizedWindows, desktopOf, hasWindows, Edge, resizedFrame, EDGE_CURSOR, windowTitle, ViewState, viewStateOf, viewFromState
- `logic/commands.ts` (223) — Command, COMMANDS, commandById, shortcutOf, bindingsOf, stepCommandId, plannedCommands
- `logic/comparison.ts` (22) — KEY_STEP, comparisonView, clipRightInset
- `logic/contextMenu.ts` (6) — suppressesContextMenu
- `logic/crop.ts` (293) — CROP_MODULE_ID, MINIMUM_SIZE, CropAspect, SQUARE, TWO_BY_THREE, THREE_BY_FOUR, aspectRatio, sameAspect, CropRect, sameRect, CropHandle, ImageSize, widthOf, heightOf, rectFromMargins, Margins, marginsOf, isFull, thirdsLines, effectiveTolerance, CENTRE_CROSS_MAX_ARM_SHARE, centreCrossArm, handleAt, dragged, drawn, fitted, marginsFromValues, valuesWithRect, aspectOfValues
- `logic/crosshair.ts` (89) — Pixel, CrosshairKeyLike, CROSSHAIR_STEP, CROSSHAIR_JUMP, crosshairKey, clampToImage, visibleCenterPixel, movedCrosshair, viewKeepingVisible, crosshairPath, crosshairSpokenText, crosshairReadoutText
- `logic/curves.ts` (183) — CurvePoint, ToneCurve, ToneCurveSet, CurveChannel, POINT_COUNT, MINIMUM_POINT_GAP, DEFAULT_PIVOT, PIVOT_RANGE, identityCurve, isIdentity, sCurve, sCurves, PRESETS, Preset, applyingPreset, withPivot, resetting, valueAt, pointIndexNear, insertingPointAtInput, removingPoint, movingPoint, steppingPoint, curvePath
- `logic/format.ts` (54) — formatZoom, formatSize, fileNameOf, isOpenable, cpuReading, isHighLoad, memoryText
- `logic/help.ts` (42) — HelpTopic, HOME_TOPIC, WHATS_NEW_TOPIC, moduleTopic, stepTopic, HelpWindowState, NO_HELP_WINDOW, helpKeysActing
- `logic/histogram.ts` (29) — plotMaximum, columnsPath, markerX, channelColor
- `logic/history.ts` (97) — HistoryEntryInfo, SessionSnapshot, PaintInfo, StripItem, stripItems, CopyableStep, preselected, toggled, historyShownFrom
- `logic/imageParameters.ts` (59) — ImageWindow, ImageChoices, imageParametersOf, isOffered, otherImages, referenceTo, chosenWindow, withDefaultImages, openChoices
- `logic/inputGestures.ts` (79) — WheelLike, WheelAction, wheelAction, gestureFactor, ZOOM_LADDER, nextZoomStop
- `logic/keymap.ts` (43) — commandForKey, DoubleRunGuard
- `logic/mask.ts` (92) — MaskKind, MASK_KINDS, MaskChoice, GROWTH_RANGE, SOFTNESS_RANGE, NO_MASK, usesStars, isPainted, isActive, stepMaskPayload, overlayWorksOutside, maskTint, BrushMode, Brush, BRUSH_SIZE, BRUSH_OPACITY, DEFAULT_BRUSH, clampBrush, brushPayload, brushCursorSize
- `logic/menuModel.ts` (338) — PredefinedItem, MenuNode, Menu, MenuContext, NO_CONTEXT, isCommandEnabled, buildMenuBar, commandIdsOf
- `logic/moduleIcons.ts` (71) — IconPaint, IconLayer, IconGradient, COLOR_TOKENS, GRADIENTS, MODULE_ICONS, layersOf, colorVariable, gradientStops
- `logic/parameters.ts` (142) — ParameterScale, ParameterKind, ImageReference, ImportedSpectralCurve, ParameterValue, ParameterValues, HistogramMarker, ParameterDescriptor, ModuleInfo, defaultValues, needsOtherImage, isShown, sliderPosition, valueAtPosition, formatNumber, numberOf, HistogramLine, histogramLines, curvePerChannel
- `logic/platform.ts` (13) — Platform, detectPlatform, isMac
- `logic/scale.ts` (34) — TEXT_SIZES, DEFAULT_TEXT_SIZE, parseTextSize, SCALED_TOKENS, scaledTokens
- `logic/settings.ts` (103) — Language, Settings, DEFAULT_SETTINGS, computeThreadChoices, languageChoices, appearanceLabel, PREVIEW_DIMENSIONS, MOSAIC_MEMORY_GB, abbreviatePath, baseName, recentDate, recentMenuTitle, isFileNameAllowed
- `logic/shortcuts.ts` (92) — Shortcut, KeyLike, codeOf, matches, display, ACCELERATOR_KEYS, accelerator
- `logic/squareTileGrid.ts` (30) — SquareTileGrid, tileSize, gridWidth, focusTarget, MODULE_GRID, IMAGE_GRID
- `logic/stretchControls.ts` (287) — StretchChannel, STRETCH_CHANNELS, CHANNELS_PARAMETER, LINKED, SEPARATE, MARKER_GAP, StretchHandle, MarkerLevel, ClipLevels, ChannelExtremes, ControlState, isStretchModule, channelParameterId, hasChannelSets, hasChannelsChoice, usesSeparateChannels, markerLevels, visibleParameters, handles, copyingLinkedToChannels, synced, selecting, movingMarker, hasExtent, autozero, clipLevels
- `logic/stretchPlot.ts` (171) — StretchViewport, MAX_X_ZOOM, MAX_Y_ZOOM, initialViewport, isInitialViewport, spanOf, rangeOf, zoomX, zoomY, pan, levelX, levelAtX, inRange, SMALL_STEP, LARGE_STEP, pickHandle, axisDecimals, axisTicks, zoomRatio, plotPeak, columnsLine, columnsArea, curveLine, ClippingCount, clippedSummary
- `logic/syncViews.ts` (11) — canSyncViews, syncFollowers
- `logic/texts.ts` (298) — TEXTS
- `logic/theme.ts` (25) — Appearance, DataTheme, APPEARANCES, dataTheme, parseAppearance, imageAreaTheme
- `logic/undoTarget.ts` (75) — UndoTarget, HistoryOffer, ProjectHistoryOffer, UndoInputs, UndoItem, undoTarget, undoItem
- `logic/unsaved.ts` (31) — DiscardKind, unsavedAmong, questionKey, RemovalChoice, removalKey, removalOptions
- `logic/viewport.ts` (110) — View, Size, MARGIN, MIN_ZOOM, MAX_ZOOM, KEEP_VISIBLE, fitView, zoomAt, actualSize, imagePosition, imagePixel, imageToScreen, renderRequest, liveTransform, clampPan, wheelFactor, tileCssSize
- `logic/workflow.ts` (97) — WorkflowStepId, WORKFLOW_STEPS, isProcessing, stepShowsImageWindows, stepNumber, stepTitle, nextStep, RECOMMENDED_ORDER, WorkflowModule, stepOfModule, modulesInStep, WorkflowProgress, isDone
- `main.ts` (24) — –
- `monitor/ResourceReadout.vue` (50) — –
- `monitor/sampler.ts` (39) — SAMPLE_INTERVAL_MS, startSampling
- `openFromOutside.ts` (32) — openDroppedFiles
- `projectState.ts` (374) — applySettings, saveSetting, refreshRecents, startApp, startVisible, newProjectDialog, saveProjectAsDialog, openProjectDialog, openProject, continueLastProject, forgetRecent, switchProject, saveProject, quitApp, openImageFromStart, openEditProjectDialog, saveEditProjectDialog, saveSnapshot, refreshSnapshotExists, chooseSnapshotFolder, confirmSnapshot, openInGraxpert, stopWaitingForGraxpert, sendToViewer
- `stack/api.ts` (48) — snapshot, overview, mosaic, edit, editMosaic, solveTile, start, cancel, runState, runDetails, saveRejectionMap, clearCache, variants, editVariants, tryVariant, variantTag, useVariant, discardOtherVariants, resultsOfRun, deleteResult, monitorSample, attentionClear, guard, stopForQuit, queueState, queueAdd, queueAddOpenProject, queueRemove, queueClearFinished, queueStart, queueStopAfterCurrent, queueCancelAll, queueCancel, onRunEvent, onQueueEvent, onMosaicEvent
- `stack/components/MosaicSection.vue` (152) — –
- `stack/components/QueueDialog.vue` (162) — –
- `stack/components/ResultsList.vue` (104) — –
- `stack/components/RunPanel.vue` (240) — –
- `stack/components/StackOverview.vue` (253) — –
- `stack/components/StackQuestions.vue` (70) — –
- `stack/components/StackSettings.vue` (190) — –
- `stack/components/StackStep.vue` (78) — –
- `stack/components/StackTopBar.vue` (75) — –
- `stack/components/VariantsDialog.vue` (187) — –
- `stack/lifecycle.ts` (40) — quitQuestion, refuseSwitchWhileStacking, askStackBeforeQuit
- `stack/logic/format.ts` (26) — bytesText, clockText, percentText, barWidth
- `stack/logic/run.ts` (49) — durationText, announcement, stepFraction, grownLog, needsDetails
- `stack/state.ts` (456) — stack, isRunning, catchUp, listenToStack, startRun, cancelRun, saveRejectionMap, refresh, enterStack, continueFromStack, change, changeMosaic, solveTileAgain, clearCache, openResult, openComparison, refreshTag, useVariant, discardOtherVariants, tryAsVariant, deleteResult, loadVariants, changeVariants, showVariants, refreshQueue, showQueue, addDroppedToQueue, addFoldersToQueue, addOpenProjectToQueue, queueCommand, guard
- `stack/types.ts` (348) — Severity, SettingsDto, GroupDto, FilterDto, FormatDto, SummaryDto, CheckDto, BlockerDto, MasterRowDto, BuiltMasterDto, CacheDto, CellDto, SessionRowDto, OverviewDto, SettingsEdit, TileRowDto, TileTableDto, MosaicDto, MosaicEdit, RunPhase, StepRow, LogLine, ResultInfo, BuiltInfo, AlignmentRow, SkippedRow, RunState, RunDetails, ResultDto, StackSnapshot, VariantOption, VariantCell, VariantSession, VariantDto, TriedVariant, VariantTag, Adoption, VariantsDto, VariantEdit, EntryStatus, QueueEntry, QueueDto, Guard, Reading
- `state.ts` (1150) — WindowState, state, viewControl, TileTiming, activeWindow, setBox, setDpr, fit, showActualSize, zoomBy, panTo, refreshCrosshairReadout, showCrosshair, moveCrosshair, hideCrosshair, toggleCrosshair, adoptOpened, openFile, openDialog, openRawSensorDialog, takeCanvas, setSurfaceSize, activateWindow, closeWindow, askDiscard, answerQuestion, requestRemoveDesktop, confirmRemoveDesktop, requestQuit, closeActiveWindow, toggleMaximize, toggleRollUp, minimizeWindow, restoreWindow, tileWindows, cascadeWindows, activateNeighbour, nudgeWindow, addDesktop, selectDesktop, renameDesktop, removeDesktop, moveWindowToDesktop, moveWindowToNewDesktop, dragWindowTo, setWindowFrame, savedViews, saveSessionAs, openSession, takeRestored, openSessionDialog, openEditProject, openDropped, toggleSyncViews, toggleHistory, compareWindows, toggleComparison, toggleLink, stopBlink, toggleBlink, toggleBlinkRunning, setBlinkInterval, stepBlink, refreshHistogram, refreshTranslated, startSession, selectedModule, selectModule, closeInspector, otherImageWindows, setImage, setValue, setValues, resetValues, setMask, setShowsBefore, setLivePreview, setAutoStretch, setLinkedChannels, toggleAutoStretch, toggleLinkedChannels, applySelected, setBrush, setPaintMode, strokeStart, strokeMove, strokeEnd, fillMask, clearMask, undoPaint, redoPaint, openCopySteps, toggleCopyStep, confirmCopySteps, pasteSteps, undo, redo, showStep, jumpTo, exportAs, historyKey, refreshUsage, showHeader, showHeaderOf, setTextSize
- `stretch.ts` (41) — PlotSource, PlotRequest, currentImageSize, stretchExtremes, stretchClipping, stretchHistogram, stretchCurve
- `theme.ts` (55) — storedAppearance, showAppearance, startTheme, storedTextSize, showTextSize

### AppMobile (viewer, Swift)

- `Design/Carbon.swift` (313) — CarbonColor, CarbonTheme, CarbonPalette, CarbonDensity, CarbonSpace, CarbonSize, CarbonShadow, CarbonEffect, CarbonEasing, CarbonMotion, CarbonFont
- `Design/CarbonColors.swift` (106) — +Color, CarbonMode, IncreasedContrast, +Animation, +View, +CarbonColor, +NSColor, +UIColor
- `FITSImageStore.swift` (120) — StretchMode, RenderedLayer, OpenedImage, FITSImageStore
- `HistogramOverlay.swift` (37) — HistogramOverlay
- `ICloudAccess.swift` (99) — ICloudAccess, DownloadProgressQuery
- `ImageCanvasView.swift` (108) — ImageCanvasView
- `ImageLoading.swift` (29) — ImageLoading
- `ImageViewerView.swift` (174) — ImageViewerView, ImageStage, ResultSummaryPill, ImageControls, FullResolutionStatus, FullScreenImageView
- `InfoView.swift` (91) — InfoView
- `Palette.swift` (22) — Palette
- `PreviewThumbnail.swift` (45) — PreviewThumbnail
- `ProjectListView.swift` (124) — ProjectListView, ProjectRow, ProjectFormat
- `ProjectResultsView.swift` (151) — ProjectResultsView, ResultRow, ResultDeletion, ResultStrip, ResultFormat
- `ReportSheet.swift` (61) — ReportSheet, ReportWebView
- `RootView.swift` (116) — RootView, CompactLayout, SplitLayout, SplitDetailView
- `SidereaViewerApp.swift` (18) — SidereaViewerApp
- `ViewerLayout.swift` (20) — ViewerLayout
- `ViewerModel.swift` (301) — Route, ViewerModel

### Packages/SidereaViewerKit/Sources (viewer package, Swift)

- `SidereaViewerKit/FITS/FITSHeader.swift` (179) — FITSHeader
- `SidereaViewerKit/FITS/FITSReader.swift` (260) — FITSReader, FITSImageInfo
- `SidereaViewerKit/FITS/FITSRegionReader.swift` (99) — FITSRegion, +FITSReader
- `SidereaViewerKit/FITS/FITSWorldCoordinates.swift` (209) — +FITSHeader
- `SidereaViewerKit/FITS/ImageFileError.swift` (29) — ImageFileError
- `SidereaViewerKit/Image/ChannelStatistics.swift` (164) — ChannelStatistics, +ImageBuffer
- `SidereaViewerKit/Image/Cropping.swift` (21) — +ImageBuffer
- `SidereaViewerKit/Image/DisplayBytes.swift` (37) — +ImageBuffer
- `SidereaViewerKit/Image/DisplayComponents.swift` (29) — +ImageBuffer
- `SidereaViewerKit/Image/DisplayStretch.swift` (73) — DisplayStretch
- `SidereaViewerKit/Image/Histogram.swift` (94) — Histogram, +Histogram, +ImageBuffer
- `SidereaViewerKit/Image/ImageAnalysis.swift` (11) — ImageAnalysis
- `SidereaViewerKit/Image/ImageBuffer.swift` (99) — ImageBuffer, +ImageBuffer
- `SidereaViewerKit/Image/ImageMetadata.swift` (219) — BayerPattern, RightAngleTransform, FrameType, ImageMetadata, PixelBinning, ImageMetadataField, +ImageMetadata
- `SidereaViewerKit/Image/ImageViewport.swift` (201) — ViewportPoint, ViewportSize, ViewportRect, ImageViewport
- `SidereaViewerKit/Image/MidtonesTransfer.swift` (15) — MidtonesTransfer
- `SidereaViewerKit/Image/ParallelRows.swift` (31) — ParallelRows
- `SidereaViewerKit/Image/SkyCoordinate.swift` (130) — SkyCoordinate, +SkyCoordinate
- `SidereaViewerKit/Image/TextLanguage.swift` (87) — TextLanguage, +Bundle, EnglishDescribedError, DualText
- `SidereaViewerKit/Image/WCS.swift` (416) — WCS, +WCS, +WCS.SIP
- `SidereaViewerKit/Mirror/MirrorEditor.swift` (29) — MirrorEditor
- `SidereaViewerKit/Mirror/MirrorLibrary.swift` (121) — MirrorProject, MirrorLibrary, MirrorScanner
- `SidereaViewerKit/Mirror/MirrorManifest.swift` (165) — MirrorManifest, MirrorManifestError, +MirrorManifest

### Tests

- `crates/astrometry/tests`: build_catalog, bundled_catalogs, constellations, importers, overlay, reference, solver, star_catalog
- `crates/benchmark/tests`: smoke
- `crates/core/tests`: aperture_photometry, cropping, curve_values, debayer, deconvolution, display, distance_transform, gaussian_blur, histogram, image_blending, image_buffer, l10n, large_stars, localization, mask_overlay, mask_reference, metadata, module, painted_mask, parallel, parameters, readout, reference, resampling, similarity_fit, sky, spectral_curve, star_color, star_detection, star_mask, star_removal, starlet, statistics, step_mask, stretch_measurements, stretch, threads_global, threads, tone_curve, warp, wcs
- `crates/io/tests`: export_settings, export_writer, file_header, fits_reader, fits_region, fits_robustness, fits_world, fits_writer, localization, overlay_compositor, overlay_layout, overlay_logo, overlay_placeholder, overlay_presets, overlay_reference, overlay_rendering, raster, raw_reader, reference_raster, reference_raw, reference, registry, snapshot_file, spool, xisf_reader, xisf_writer
- `crates/libraw/tests`: open
- `crates/modules/tests`: arcsinh_stretch, background_neutralization, channel_shift, color_calibration, crop, curves, debayer, deconvolution, gradient_removal, green_removal, histogram_stretch, invert, localization, luminance_combine, noise_reduction, painted_mask_geometry, recombine_stars, reference, registry, remove_stars, resample, rotate, saturation, spectral_curve_library, star_reduction, unsharp_mask
- `crates/reference/tests`: reference_set, trivial_ports
- `crates/session/tests`: apply_blocker, canvas_desktops, canvas_drop, canvas_layout, canvas_session_file, compare_group, comparison_split, edit_project_reference, edit_project, external_tool_handoff, history, live_preview, localization, mask_painting, paste_group, project_workspace, reference, region_preview, replay_images, replay, snapshot, step_mask, unsaved_edits
- `crates/stacking/tests`: align_cancellation, align_matcher, align_reference, align_results, align_stack_reference, align_step, analysis_analyzer, analysis_assessment, analysis_image_content, analysis_loupe, analysis_measure, analysis_night_chart, analysis_plate_solve, analysis_preview_stretch, analysis_reference, analysis_small, analysis_store, cache_foundation, calibration_matrix, calibration_reference, checks_reference, concurrent_frames_limit, fit_warnings, frame_import, frame_listing, frame_project, frame_reference, frame_relink, frame_table, frame_tree, integ_bench, integ_reference, integ_sigma_clipping, integ_step, localization, log_english, log_project_logs, log_stacking_log, log_writer, masters_capture_night, masters_choice, masters_library_transfer, masters_library, masters_listing, masters_matching, masters_naming, masters_project, masters_reference, masters_validity, mosaic_background, mosaic_blend, mosaic_checks, mosaic_composer, mosaic_frame_positions, mosaic_grid, mosaic_overview, mosaic_pipeline_stores, mosaic_pipeline, mosaic_placement, mosaic_project_tiles, mosaic_reference, mosaic_tile_exposure, mosaic_tile_layout, pipeline_analysis, pipeline_benchmark, pipeline_capture_night, pipeline_masters, pipeline_premade, pipeline_reference_world, pipeline_reference, pipeline_run, pipeline_sets, pipeline_variant_run, project_copy, project_export_overlay, project_file, project_folder, project_round_trip, project_sessions_reference, project_stack_run_mosaic, project_stack_run, queue_estimate, queue_file, queue_model, queue_runner, report_csv, report_field, report_model, report_mosaic, report_pdf, report_record, report_reference, results_reference, results_report, results_save, results_summary, results_variants, run_foundation, session_calibration, session_management, session_manager, session_manifest, session_sets, sessions, step_calibration_math, step_calibration_reference, step_calibration_step, step_debayer, step_master, step_raw, trail_detection, trail_masking, trail_reference, trail_removal, variant_cells, variant_plan, variant_reference, variant_steps
- `tauri/src-tauri/tests`: analyze_state, app_config, companion_images, compute_threads, display_settings, documents, edit_project_reference, edit_projects, export_step, frames_clear, frames_masters, frames_perf, frames_preview, frames_reveal, frames_sessions, frames_state, graxpert, help_bridge, help_files, help_pages, help_window, identifier_migration, image_formats, language, project_copy, quit_gate, settings, stack_frames_notes, stack_mirror, stack_mosaic_solve, stack_prepare, stack_queue, stack_run, stack_state, stack_variants_use, stretch_window, viewer_handoff, workspace
- `tauri/src`: Vitest suites sit next to the file they test (`*.test.ts`)
- `Packages/SidereaViewerKit/Tests/SidereaViewerKitTests`: DisplayBytesTests, FITSReaderTests, FITSRegionReaderTests, FITSWriter, HeaderNumberTests, ImageBufferTests, ImageMetadataFieldsTests, ImageViewportTests, LocalizationTests, MirrorLibraryTests, MirrorManifestTests, SkyCoordinateTests, StretchTests, TextLanguageTests, WCSTests, WorldCoordinateTests
<!-- END GENERATED FILE MAP -->
