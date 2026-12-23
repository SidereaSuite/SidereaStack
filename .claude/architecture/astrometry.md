# Astrometry catalogs and plate solving (SIDEREA-115)

Crate `stack-astrometry` (`crates/astrometry`, depends on `stack-core` only, plus `serde`/`serde_json` for the JSON catalogs) holds the
offline sky catalogs, the plate solver and the sky overlay geometry. It was ported from the Swift `SidereaAstrometry` (SIDEREA-245 and
neighbours); the Swift reference is tag `v0.9.1`. Data files and their licences: `crates/astrometry/catalogs/` (`CATALOG-LICENSES.md`);
byte layouts: `crates/astrometry/CATALOG-FORMAT.md` and `CATALOG-FORMAT-COLORS.md` (Swift type names inside).

## Catalogs

- **Six bundled files** in `crates/astrometry/catalogs/`, named by `resource_name::*`: `stars.sdrstars` (`StarCatalog`), `deepsky.json`
  (`DeepSkyCatalog`), `namedstars.json` (`NamedStarCatalog`), `tycho2-colors.sdrcolors` (`StarColorCatalog`),
  `constellation-boundaries.dat` and `constellation-names.json` (`ConstellationCatalog`).
- **The crate embeds nothing**: the caller names the folder. `AstrometryCatalogs::load_dir(dir)` reads the star, deep-sky and named-star
  files (stars as `Arc<StarCatalog>`, so a `PlateSolver` shares them); `AstrometryCatalogs::load_star_colors(dir)` reads the colors apart so
  the star catalog does not pay for them; every catalog also has `from_bytes`. `repository_resource_dir(root)` is the folder in a checkout.
  The Tauri app finds the folder with `catalog_directory` (`tauri/src-tauri/src/catalogs.rs`): `<resource dir>/catalogs` (the target of
  `bundle.resources`), else the checkout's folder.
- **Star file**: 180 declination bands of 1°, each cut into RA cells, 6 bytes per star
  (u16 dx, u16 dy inside the cell, i16 milli-magnitude), stars of a cell sorted by magnitude, CRC-32 and version checked on load, JSON header
  (`StarCatalogInfo`: source, citation, licence, epoch, magnitude limit). A format change bumps `SUPPORTED_FORMAT_VERSION`; readers refuse
  other versions. Errors: `CatalogError`.
- **Queries**: `StarCatalog::stars_in_cone(center, radius_degrees, magnitude_limit)`, `for_each_star_in_cone`, `for_each_star`;
  `DeepSkyCatalog::objects_in_cone`, `object_named`; `NamedStarCatalog::stars_in_cone`, `star_named`.
- **The source is exchangeable at build time**, the runtime knows only the binary format. Rebuild with
  `cargo run -q -p stack-astrometry --bin build-catalog -- <stars|colors|deepsky|names> …` (flags, downloads, German-name CSVs:
  `scripts/build-catalog/README.md`; the `--german-names` inputs live in `scripts/build-catalog/inputs/`, not read by the app). Source adapters
  (`StarSource`: `tycho2` default, `gaia-csv`, `neutral-csv`) and the OpenNGC / IAU parsers are in `src/importers/`, so tests cover them. The
  Tycho-2 originals (500 MB) sit in the git-ignored `catalog/tycho2/`, never committed.
- **Shipped data** (read from the files' headers): Tycho-2 to V = 11.0 (945 957 stars, epoch J2000, no proper motion, 5.8 MB), OpenNGC (12 579
  objects, CC BY-SA 4.0, with German names), IAU WGSN star names (449), colors (945 104 stars, 7.7 MB). Credits for the About text:
  `credits(language_code)` (`CREDITS_EN` / `CREDITS_DE`: attributions kept as two strings next to the sources they name, not catalog entries).
- Tycho-2 supplement-1 rows are at epoch 1991.25 despite the ReadMe; the importer moves them to J2000.

## Star colors (SIDEREA-198)

The Catalog mode of Color Calibration needs the color of real stars: `tycho2-colors.sdrcolors`, built from the same Tycho-2 files (a Gaia
version was dropped: ESA's archive terms are CC BY-NC 3.0 IGO). Same grid and checksum as the star file, 8 bytes per star (u16 dx, u16 dy,
i16 V, i16 color in milli-magnitudes, `colorName` "BT-VT"), magic `SDRCOLOR`; `src/star_colors.rs`, importer `importers/tycho2_colors.rs`
(shares the row parser with the star adapter, so the two cannot drift).

- **Provider and registry**: `CatalogStarColor`, `CatalogStarColorProvider` and `CatalogStarColorRegistry` live in `stack-core`
  (`catalog_star_color.rs`): `stack-modules` and `stack-astrometry` must not know each other. `Arc<StarColorCatalog>::star_color_provider()`
  turns a cone query into `CatalogStarColor`s with `tycho_temperature_kelvin`, dropping stars without a temperature (about 74 % have one);
  `install_in(&registry)` sets it. The Color Calibration module reads `CatalogStarColorRegistry::shared()` when it is applied.
  Tests use own registry instances (they run in parallel).
  **Gap:** nothing in `tauri/src-tauri` calls `load_star_colors` / `install_in` yet (grep finds only tests), so in the app the Catalog mode
  has no provider until the app installs one at startup.
- **BT-VT to temperature**: `tycho_temperature_kelvin(bt_minus_vt)`, Casagrande, Ramírez, Meléndez, Bessell & Asplund 2010, A&A 512, A54 (arXiv:1001.3142), eq. 3, Table 4 row (B − V)T, [Fe/H] = 0: `theta = 0.5839 + 0.4000 X − 0.0067 X²`, `Teff = 5040 / theta`; valid for 0.19 … 1.49 (`TYCHO_VALID_COLOR_RANGE`), `None` outside. Scatter 79 K; the catalog's colour is observed, the paper's dereddened (0.1 mag of reddening reads ~250 K too cool), metallicity assumed solar; the fit takes a median over many stars. After rebuilding `stars.sdrstars`, rebuild the colors too.

## Constellations

`ConstellationCatalog` (`constellations.rs`): `constellation(sky)` (J2000) and `constellation_at_equinox(sky, julian_day)` answer "which constellation?" for the Image content
panel. `constellation-boundaries.dat` is CDS VI/42 `data.dat` unchanged (Delporte 1930, IAU boundaries, as tabulated by Roman 1987, PASP 99,
695): 357 rows `RA low, RA up (hours), Dec low (degrees), abbreviation`, equinox B1875.0, sorted from the north pole down; the 88 names
(English, German) are `constellation-names.json`. The position is precessed to B1875 (`precession.rs`: IAU 1976 angles ζ, z, θ, Lieske et al.
1977 / 1979; precession only, no nutation, aberration or proper motion), then the first row whose declination limit is reached and whose RA range
holds it wins (lower limit in, upper out). A position within a few arcseconds of a border may fall either side. The lookup rule is implemented
from the paper's description, never from its Fortran/C program. `Constellation::name(language_code)`: "de" German, else English.

## Plate solver (SIDEREA-115 stage 2)

`PlateSolver` (`src/solver/`) turns `DetectedStar`s (0-based top-down pixel centres + flux; only the flux order matters) into a `PlateSolution`
(`Wcs` with crpix at the image centre, matched/used stars, `rms_arcsec`, `pixel_scale`, `used_hints`, `quads_tried`, `candidates_checked`) or a
`PlateSolveFailure` (`NotEnoughStars`, `NoMatch`, `TimedOut`, `Cancelled`; `reason()` is a stable code such as `no-match`). `solve` is a **blocking call** (`&self`, thread safe); `SolveControl` carries a cancel `AtomicBool` and a progress
callback 0…1, `SolveOptions::time_limit` (30 s, index builds included) is checked every few milliseconds. `SolveHints::from_metadata` takes
pointing (radius 15°) and `approximate_pixel_scale` (range scale/2 … scale×2); without a scale `DEFAULT_SCALE_RANGE` is 0.5 … 30 "/px. Method:
Lang, Hogg, Mierle, Blanton & Roweis 2010, AJ 139, 1782 (a paper, implemented from its description).

- **Quads**: A, B the farthest pair, C, D inside the circle with diameter AB (3 % slack: `CIRCLE_SLACK`); code = (xC, yC, xD, yD) in the frame A = (0, 0), B = (1, 1), made unique by xC ≤ xD and xC + xD ≤ 1 (near those borders the other labelling is tried too). The image is looked up as it is and mirrored.
- **Index**: not shipped, built on demand per scale band: quad diameter 0.35° × 2^k (k = 0 … 6, `BAND_COUNT` 7, ratio 2.1 = 5 % overlap), per
  cell of 0.5 × the band's smallest diameter the 2 brightest catalog stars, quads of bright neighbours (whole sky `Thinning::WHOLE_SKY`: ≤ 2
  partners × 3 inner stars per star; hinted patch `PATCH`: 4 × 4), 16-bit quantised codes in a bucket grid. Whole-sky bands are cached in
  the solver, patches (cone around the pointing, rounded outward) in a 12-entry cache; a hinted search never uses the thin whole-sky index.
  `clear_caches` drops them (a blind index is hundreds of MB).
- **Search**: the 60 brightest stars (`maximum_stars`; blends within 3 px dropped) make quads with AB between 0.2 × diagonal
  (`SMALLEST_QUAD_FRACTION`) and the diagonal, progressive order (faintest member). Code tolerance
  0.01 + centroid noise / AB + a gnomonic term for big quads (cap 0.06). A hit is rejected when its scale lies outside the hint range, then by
  a quick test (3 of the next 10 stars must have a catalog star where the transform puts them), then verified: 3 refinement rounds against
  the catalog stars of the field, accept at log10 false alarm ≤ −10 (`ACCEPTANCE_LOG_FALSE_ALARM`, binomial tail against a uniform
  background) and ≥ 8 matches (`MINIMUM_MATCHES`); fewer than 8 stars fail at once (`MINIMUM_STARS`).
- **Final fit**: up to 300 stars (`refinement_stars`), 6 rounds of match / least-squares TAN fit (radius 3 × RMS, floor max(2 px, 3 ×
  `centroid_error_pixels`)), then SIP order 2 only with ≥ 25 matches and RMS better by > 10 % (no AP/BP written).
- **Limits**: the catalog (V ≤ 11, ~23 stars per square degree) needs about 30 catalog stars in the frame: 1 × 0.7° solves in an average sky,
  0.5° does not (no-match). A wrong hinted pointing falls back to the blind search (`SolveOptions::blind_fallback`).

## Sky overlay and the reference frame (stages 4b, 4c)

- **`SkyOverlay::make(wcs, width, height, deep_sky, named_stars, language_code, options)`** (`overlay.rs`, pure geometry in image pixels) gives
  `OverlayObject`s and `OverlayStar`s. An object counts when its outline (cross: its centre) touches the image. Half axis in px = arcmin × 30 /
  pixel scale; the position angle is walked 20″ through the WCS (rotation, mirroring, projection included); without an angle an oval is a
  circle of the mean axis; cross when the full major axis is under `cross_below_pixels` (6). **Filter** (`SkyOverlayOptions`): Messier or
  named, or magnitude ≤ 14, or (no magnitude) ≥ 3′, or ≥ 10 % of the field's shorter side; at most 60 objects and 20 named stars.
  **Prominence** `(16 − mag) + 2·log10(major′) + 3 (Messier) + 1.5 (named)` (13 and 0.5′ for missing values); a star's is `12 − mag`.
  Labels "M 42 · Orionnebel" / "NGC 1977" / "Alnitak · ζ Ori"; names follow the language.
- **`label_placer::place`** (view space; `SkyOverlay` builds the `LabelRequest`s from `ViewTransform`/`LabelMetrics`): by priority (ties by id) each
  label tries right, left, above, below its marker, then — only for a marker bigger than `CORE_SIZE` (8) — inside it; the spot must be in the
  bounds, free of placed labels and clear of other markers' cores; no spot = dropped; at most 60 labels.
- **`PlateSolveStore`** (`crates/stacking/src/plate_solve_store.rs`; `<project>/cache/analysis/solve-<hash>.json`, next to the
  `FrameAnalysisStore` files, so Clear Cache keeps it): `VERSION`, file stamp (path, mtime, size), `star_identity` (hash of the star count
  and positions to 0.01 px: another measurement, e.g. with a Bayer override, is another question), the user's hints (`SolveUserHints`: focal
  length mm, pixel size µm) and the `SolvedPlate` or a `SolveFailureRecord`. Anything else reads as "not solved". Failures are stored (not
  retried on open); a cancelled solve is not. The file layout is the Swift app's (its `Codable` key names), so existing projects keep opening.
- **`ReferenceSolver`** (`crates/stacking/src/reference_solver.rs`; `with_solver(store, Arc<PlateSolver>, options)`): `solve(SolveRequest)`
  consults the store first; `SolveRequest::retry` skips it ("Try Again"); a request with hints only accepts a stored answer made with the same
  hints. The stars are the Analyze step's 200 brightest `StarMark`s, already in the file's pixel space (no crop or scale), turned into fluxes by `detected_stars`.
- **Analyze field** (`tauri/src-tauri/src/analyze/field.rs`, `FieldState`): solves only the current reference frame, when it is measured and the analysis is done (or the reference is the user's choice), one solve at a time on a thread of its own, a fresh `PlateSolver` per solve; a new key (reference, star identity, project) cancels the running one. It builds `SolvedField` (`crates/stacking/src/image_content.rs`).
- **`ReferenceWorld::stored`** (`crates/stacking/src/reference_world.rs`): a stack takes the reference frame's stored solution as its own WCS
  (the stack's grid is the reference's, nothing crops or scales), the frame report summarises it (`crates/stacking/src/report/field.rs`).
  Both read the store and never solve. In mosaic mode every tile's reference frame needs a stored solution before the start; the app solves
  them, the pipeline only looks them up and fails with `StackingError::MosaicTileNotSolved`. So the catalog limit (≈ 0.7°) is also the smallest tile. Details: `mosaic.md`, `stacking-pipeline.md`; the writers store `metadata.wcs` (`file-formats.md`).
