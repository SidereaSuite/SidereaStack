# File formats

Everything below lives in `crates/io` (`stack-io`) except the metadata types and the WCS, which are in `crates/core` (`metadata.rs`,
`wcs.rs`, `sky.rs`). The Rust code is a port of the Swift `SidereaIO`/`SidereaIOApple`/`SidereaIOLibRaw` (reference tag `v0.9.1`); the
doc comments still say "Swift: `X`" where a type has a Swift namesake.

`ImageFormatRegistry` (`src/format.rs`) maps lowercase extensions to `ImageReader`/`ImageWriter` trait objects:
`portable()` = FITS + XISF; `standard()` adds TIFF, PNG and JPEG for reading and TIFF and PNG for writing (no JPEG writer in the registry:
JPEG is written by the export only); `app()` = `standard()` + camera RAW developed to RGB (`DevelopedRawReader`); `raw_sensor()` = FITS, XISF
and `LibRawReader` (undeveloped mosaic; what the stacking pipeline reads). A new format is a type implementing the trait, added to the
registry that fits (`portable` if it is plain Rust). Writers write atomically (temporary file, rename: `write_atomically`).
Errors are `ImageFileError` with a dual (English/German) text from `src/l10n.rs`.

## FITS (`src/fits/`: `header.rs`, `world.rs`, `reader.rs`, `region.rs`, `writer.rs`)

- **Reader** (`FitsReader`): primary HDU only, BITPIX 8/16/32/−32/−64, NAXIS 2 or 3 (1 or 3 planes). Integers are scaled by BSCALE/BZERO and
  normalized by the type's unsigned range (16 bit → ÷65535), *not* by the image's min/max, so frames of one camera stay comparable for
  stacking. Rows are flipped (FITS is bottom-up) unless `ROWORDER = 'TOP-DOWN'`. Nothing in the header is trusted: claimed sizes are checked
  against the file length before pixel memory is reserved (a bad file is an error, never a panic), a header without END stops at 1000 blocks.
  Also: `decode(bytes)`, `read_info` (header only), `validate_data_section`, `read_rows` (block-wise stacking), `read_region` (downsampled
  or partial, band by band; `FitsRegion`).
- **Writer** (`FitsWriter`): BITPIX −32, unclamped, rows flipped back, `ROWORDER = 'BOTTOM-UP'`, so write → read round-trips exactly;
  `encoded_size` predicts the file size.
- **Metadata ↔ cards** (`header.rs`, shared with XISF): `metadata_from_header` / `cards_for`. `IMAGETYP` (else `FRAMETYP`) is normalized
  (`FrameType::from_fits_value`); numbers take `D` as exponent letter (`1.8D2`) and refuse NaN, infinity and — for EXPTIME/EXPOSURE —
  negative values (`finite_number`, `exposure`; such a card stays a raw card); `bayer_pattern` is always relative to the buffer's top-left
  pixel: BAYERPAT/XBAYROFF/YBAYROFF are shifted by the row flip on read and back on write, an unusable offset leaves the pattern unset
  and the three cards raw.
- **Gain fields**: `gain` (`GAIN`, the camera setting), `electron_gain` (`EGAIN`, e⁻/ADU, carried, never compared) and `iso` (`ISOSPEED`, also
  filled by the RAW reader) are separate; the fit checks and master matching compare `gain`, and `iso` only where neither side names a gain
  (`GainBasis` in `crates/stacking/src/stacking_checks.rs`), never a gain with an ISO. `sensor_temperature` (`CCD-TEMP`) is the sensor's
  reading only: LibRaw's housing temperature goes to the raw card `CAMTEMP`.
- **Writer normalization**: EXPOSURE is written as EXPTIME, FRAMETYP as IMAGETYP, XBAYROFF/YBAYROFF are folded into BAYERPAT; comments behind
  values and cards over 80 characters are dropped (COMMENT/HISTORY are not carried either); a typed keyword whose value fits no field (X-Trans
  BAYERPAT, non-numeric GAIN, IMAGETYP "Snapshot") stays a raw `header_cards` entry (`keywords_covered_by`). Number text follows the digits of
  Swift's `Double.description`, upper case, so files stay byte-identical to the Swift ones.

## XISF (`src/xisf/`)

Monolithic files only, first `<Image>` with planar UInt8/UInt16/Float32 (mono or RGB, `colorSpace` Gray/RGB) as an `attachment:` block.
Refused with a message (`UnsupportedFormat`): compression, interleaved storage, big-endian 16/32-bit samples, other sample formats, a
`<!DOCTYPE`/`<!ENTITY` in the header (entity tricks). Rows are top-down, no flip. The header is parsed with `quick-xml`.
`<FITSKeyword>` elements go through the FITS header code (XBAYROFF/YBAYROFF honoured without a row flip; the writer folds the pattern into
BAYERPAT and writes both offsets as 0). `<Property>`s (`Instrument:ExposureTime`, `Instrument:Sensor:Temperature`, `Instrument:Filter:Name`,
`Observation:Time:Start`, `Observation:Center:RA/Dec`, `Instrument:Telescope:FocalLength` in meters, `Instrument:Sensor:XPixelSize`) only fill
fields no keyword set; `Instrument:Camera:Gain` is e⁻/ADU and fills `electron_gain`, never `gain`. `XisfWriter` writes Float32
unclamped, little-endian, data on a 4096-byte boundary, so write → read round-trips exactly.

## TIFF, PNG, JPEG and export (`src/raster/`, `src/export/`)

Replace ImageIO/CoreGraphics of the Mac app. `raster/` reads TIFF (`tiff`), PNG (`png`), JPEG (`zune-jpeg`) into linear light: gray stays
mono, everything else RGB, alpha dropped, palettes expanded. Integer files are sRGB unless an embedded ICC profile or a PNG `sRGB`/`gAMA`
chunk says otherwise; float data is linear unless a profile says otherwise. Writing: `RasterWriter` (TIFF/PNG, clamped, tagged linear, what
`ImageIOWriter` did); `export/` = settings (`ExportFormat`: Fits32, Xisf32, Tiff32, Tiff16, Png16, Jpeg8; `ExportStretch`, `ExportSize`,
presets), preparation (display stretch, box-average then bilinear resize, bit depth), `ExportWriter`, size estimate, file names.
Float TIFF is clamped to 0…1 and tagged linear; the integer files (16-bit TIFF and PNG, 8-bit JPEG) are sRGB-encoded and tagged sRGB.
TIFF is written by hand with an embedded ICC profile from the small own `raster/icc.rs`; JPEG via `image` with only the `jpeg` feature
(`jpeg-encoder` is IJG-licensed and fails `cargo deny`). `export/overlay/` (SIDEREA-254) draws border, text blocks with placeholders and logos
into an export (JSON-compatible with the Swift app's model; text rasterized in pure Rust with the bundled IBM Plex Sans, SIL OFL).
Other helpers: `snapshot_file.rs` (`<name>_v01.fits` copies), `spool.rs` (parks images as FITS for the undo history), `painted_mask_codec.rs`
(`.sdmask`), `file_header.rs`. Not ported from Swift: Mirror (iCloud), `FileBookmarking`.

## World coordinates (`stack_core::wcs::Wcs`; cards in `src/fits/world.rs`, shared by FITS and XISF)

`ImageMetadata.wcs` is a TAN projection (`crval`, `crpix`, 2×2 `cd` in degrees/pixel, optional SIP polynomials A/B up to order 9 and AP/BP)
after Greisen & Calabretta 2002 (Paper I), Calabretta & Greisen 2002 (Paper II) and Shupe et al. 2005 (papers only).
**Pixel space in memory: 0-based, rows top-down, pixel centres at integers** (like a star centroid). Files count 1-based from the bottom;
`Wcs::from_fits` / `for_fits` is the one place that converts (shift by 1, vertical flip: CRPIX2 → height − CRPIX2, second CD column and the
SIP coefficients change sign). XISF keywords follow the FITS convention too (rows counted from the bottom although the rows are top-down).
- **Read**: `CTYPE` `RA---TAN`/`DEC--TAN` (`-SIP` suffix needs `A_ORDER`+`B_ORDER`, `AP`/`BP` both or neither), matrix as `CD`, `CDELT`+`PC` or
  `CDELT`+`CROTA2` (`CD` wins); only ICRS/FK5 J2000, degrees, default `LONPOLE`. Anything else (partial, another projection, singular matrix)
  gives `wcs == None` and the cards stay raw. **Write**: always the `CD` form, `RADESYS 'ICRS'`, `CUNIT 'deg'`; `world_coordinate_keywords`
  lists what a WCS replaces, so no raw WCS card is written twice. `Wcs::pixel(sky)` solves SIP by Newton's method (AP/BP only as a start).
- **Geometry follows the pixels in one place per operation**: `Wcs::remapped(matrix, offset)` (old = M·new + offset) is behind `ImageBuffer::cropped`
  (`Wcs::cropped`), `downsampled` / binning (`Wcs::binned`), `resampled` (any similarity transform), the rotate/flip module
  (`Wcs::transformed`, `flipped_vertically`). Without a WCS they call `ImageMetadata::remove_world_coordinates()`, which also removes raw WCS
  cards, so no stale one survives; `warped` (non-similarity) always removes it. **A new geometry module must do the same.**

## Pointing and optics hints (all optional, never required)

`ImageMetadata`: `pointing` (`SkyCoordinate`; FITS `RA`/`DEC` as degrees or sexagesimal text, else `OBJCTRA`/`OBJCTDEC`: sexagesimal is
hours/degrees, a single number is degrees; XISF `Observation:Center:RA/Dec` only fill a missing one), `object_name` (`OBJECT`), `focal_length`
(mm, `FOCALLEN`), `pixel_size` (µm, `XPIXSZ`, else `PIXSIZE1`/`PIXSIZE`), `binning` (`XBINNING`/`YBINNING`, one counts for both). Values that
are zero, negative or not numbers stay raw cards. `approximate_pixel_scale()` = 206.265 · pixel size · binning / focal length (missing binning
counts as 1; some capture programs' `XPIXSZ` already includes the binning). Parsing is `SkyCoordinate::parse_right_ascension` /
`parse_declination` / `from_texts` (a sign in front belongs to the whole value: `-00 30 00` is −0.5°). The writer emits `RA`/`DEC` in degrees
plus `OBJCTRA`/`OBJCTDEC` text.

## Camera RAW (`src/raw/`, crate `stack-libraw`)

LibRaw, not a pure-Rust decoder (decision and reasons: `crates/io/RAW-SPIKE.md`). The vendored, unmodified LibRaw 0.22.2 in
`crates/libraw/vendor/LibRaw` (dual-licensed, used under the LGPL 2.1; never edit its files, Siderea's own `src/siderea_exif_clock.cpp` sits
beside them) is compiled in place by `crates/libraw` (`stack-libraw`, a flat C++ shim, the only crate with `unsafe_code = "allow"`; only
`stack-io` may depend on it).
- `LibRawReader::read` (`raw_sensor()` registry, the Stack step): the undebayered visible sensor area as `(raw − black) / (white − black)`
  (per-colour black levels), one channel, `bayer_pattern` set, unclamped. Cameras LibRaw knows with red/green/blue Bayer filters only:
  X-Trans, Foveon, monochrome, four-colour sensors, linear DNG, lossy/deflate DNG (LibRaw is built without zlib/JPEG) give `UnsupportedFormat`.
  Header cards `BLACKLVL`, `WHITELVL`, `INSTRUME`, `CAMTEMP`. `ISOSPEED` fills `iso`; `focal_length` comes from the EXIF focal length (> 0, finite).
  The stacking pipeline first converts RAW frames to FITS (`RawConversionStep`). Frames without IMAGETYP are sorted into stacking groups by
  their folder name (`stacking_session.rs`).
- `LibRawReader::read_developed` (`app()` registry, image windows): camera white balance, `ImageBuffer::debayered`, LibRaw's `rgb_cam` to
  linear sRGB, unclamped; no tone curve, lens or noise corrections (`develop.rs`). `read_info` reads size and metadata without unpacking.
- `DATE-OBS` is the camera's wall clock: the EXIF capture clock is kept as text (`siderea_exif_clock.cpp`), so a reading the host's zone skips
  (02:30 on the spring change day, which LibRaw's `mktime` moves to 03:30) reads as written; without the text, or if it disagrees by more than
  two hours, LibRaw's timestamp plus the host offset is used (`raw/clock.rs`).
- Tests on real camera files read `SIDEREA_RAW_TEST_DIR` and skip without it; the rest use the CC0 Nikon D40 fixture in `testdata/raw`.

## File header (`src/file_header.rs`)

`FileHeader::read(path)`: every card of a FITS or XISF header in file order (header only, never pixels; an XISF header over 16 MiB is refused);
the front end only draws it (`HeaderCard`, XISF properties appear with their id as keyword and their type as comment).

## Checks against the Swift reference

`testdata/reference/small` (committed, 13 MB) and `large` (110 MB, git-ignored, local only) hold golden results of the Swift core; the
`io.fits.*`, `io.xisf.*` and `io.raster.*` cases are compared by `crates/io/tests/reference*.rs` through `stack-reference`. The Swift side
is gone (tag `v0.9.1` has it): the data can no longer be regenerated, and the `scripts/check-*-swift.sh` round-trip scripts no longer exist.
A change that alters a file format's output on purpose therefore updates the Rust tests, not the golden data.
