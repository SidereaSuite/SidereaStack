# RAW spike (SIDEREA-241): LibRaw or a pure Rust library

**Result: LibRaw, the vendored 0.22.2 already used by the Swift package, behind its own crate `stack-libraw`.**

## What was compared

| | LibRaw via own crate `stack-libraw` | `rawler` 0.8 (dnglab) | `rawloader` 0.37 |
|---|---|---|---|
| Equal to the Swift `LibRawReader` | Same code: bit-identical (checked, below) | Own decoders, black/white levels and crops are its own tables. Equality would have to be proven per camera and would drift | same |
| Cameras | The same list as today (Canon CR2/CR3/CRW, Nikon, Sony, Fuji, Olympus, Panasonic, Pentax, Samsung, Hasselblad, Phase One, DNG ...) | Large and growing, strong on CR3/DNG, fewer old models | Older, less maintained |
| Metadata (ISO, shutter, temperature, EXIF clock, focal length) | `idata`/`other`/`makernotes`, exactly what the Swift code reads | ISO and shutter yes; sensor temperature and the unconverted EXIF clock not at the same fidelity | partial |
| Build effort | `cc` compiles 80 C++ files (about 25 s clean, once). Needs a C++17 compiler: Xcode tools on Mac, MSVC on Windows, g++ on Linux. No system library, no bindgen (flat C shim, no struct layout mirrored) | `cargo build` only | `cargo build` only |
| Licence | LibRaw: CDDL-1.0 or LGPL-2.1 (dual); Siderea uses it under the LGPL 2.1 (decided 2026-12-20, see below). Crate graph: only `cc` (MIT/Apache) | **LGPL-2.1**: not on the allow list of `deny.toml`; LGPL-2.1-only does not combine with GPL-3.0 | **LGPL-2.1**: same |
| `cargo deny check` | passes without any change to `deny.toml`: LibRaw is not a crates.io dependency, it is source in the repo | would fail on the licence | would fail on the licence |
| `unsafe` | one crate (`stack-libraw`), everything above stays `forbid` | none | none |

Existing `libraw-rs` (MIT/Apache, 0.0.4) was not considered: it binds an old LibRaw through bindgen and the system library, which is neither the vendored 0.22.2 nor Windows-friendly, and it would not give the `siderea_exif_clock.cpp` hook.

Why not rawler despite "pure Rust is nicer": the licence rules it out for a GPL-3.0 app under the existing `deny.toml` (LGPL-2.1 would need a new allow entry and a legal check; per the ticket that is a trade-off to report, not to edit), and the equality with the Swift reader, which is what stacking calibration depends on (black level, crop, Bayer phase), cannot be assumed from a different decoder.

Licence decision (Philipp, 2026-12-20): LibRaw is dual-licensed under the CDDL 1.0 and the LGPL 2.1. The FSF lists the CDDL as GPL-incompatible, so both apps now use LibRaw under the LGPL 2.1, which combines with the GPL 3.0; the sources stay unmodified.

## Equality with Swift (checked)

* CC0 Nikon D40 NEF (`testdata/raw`): size, every metadata field, the FNV-1a hash over the bit patterns of all 6.1 M pixels and six sample pixels equal Swift's, in `cargo test -p stack-io` (`reference_raw.rs`, committed fingerprint `crates/io/tests/data/raw/nikon-d40.fingerprint.json`, made with the Swift `SidereaReference --raw-fingerprint` of tag `v0.9.1`).
* Canon EOS 450D CR2 files of a real session (4 files, not in the repository; 2856 rows, RGGB, black 1024.25, white 14605): bit-identical with the Swift reading (`scripts/check-raw-swift.sh` of tag `v0.9.1`, removed with the Swift code, SIDEREA-260). Only this camera's CR2 files exist on the drive (the other folders hold FITS and TIFF), so Canon CR3, Sony, Fuji and others are covered by LibRaw being the same code, not by a real file.

## Developed image for viewing

Decision: **develop in our own core from the same sensor reading**, not through LibRaw's `dcraw_process`. `LibRawReader::read_developed`: camera white balance (`cam_mul`, green = 1) on the normalized mosaic, `ImageBuffer::debayered` (bilinear), then LibRaw's `rgb_cam` matrix to linear sRGB primaries; linear and unclamped like every `ImageBuffer`.

Reasons: one decoder and one black/white handling for viewing and stacking; works on every platform (Core Image exists on Apple only); LibRaw's postprocessing needs the `libraw_processed_image_t` memory API and its own 16-bit gamma output, which would have to be undone for a linear pipeline. Not done on purpose: tone curve, highlight recovery, lens corrections, noise reduction, the camera's orientation flag. The Mac app can keep Core Image for the nicer look; Windows and Linux get this one.

## Known limits (same as Swift)

X-Trans, Foveon, monochrome and four-colour sensors, linear DNG and lossy/deflate DNG (LibRaw is built without zlib and JPEG) are refused with `UnsupportedFormat`. Windows paths are passed as UTF-16 (`libraw_open_wfile`); this branch is written but only built on macOS.
