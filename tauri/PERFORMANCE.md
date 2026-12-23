# Performance of the image view (SIDEREA-238)

The biggest technical risk of the Rust + Tauri rewrite (SIDEREA-229) is whether the web view gets large images fast enough. This
page records the measurement. The numbers are from the app of this folder; they are re-measured with the steps under "Repeat it".

## How the image reaches the window

The window never holds the image. Rust reads the file into an `ImageBuffer` (stack-io), derives the automatic stretch from the exact
median and MAD (stack-core `DisplayStretch::auto`) and builds a pyramid of 2x2 box means (`src-tauri/src/view.rs`, the model of Siderea
Show). Every view change sends **only the visible part in device pixels** (`outW * outH * 4` bytes of RGBA, no header, no JSON; Tauri's
raw `Response`), which the window puts on a canvas with `putImageData`. Below 100 % the pyramid level that is not finer than needed is
sampled with area weights, from 100 % up the image is sampled by nearest neighbour; the stretch and the sRGB conversion are
stack-core's `ImageBuffer::display_rgba8`, run in parallel on bands of rows. While the view changes, the last tile follows with a CSS
transform and the next sharp tile is requested as soon as the previous one has arrived (one request at a time, the newest view wins).

## Setup

- Apple M4 Pro, 12 cores, 24 GB; built-in Liquid Retina XDR display, **scale factor (devicePixelRatio) 2**.
- Dev build (`pnpm tauri dev`): the compute crates and `stack-app` itself run with `opt-level = 3` (root `Cargo.toml`), the rest is
  unoptimized. The web view is the system WebKit.
- Window 1280 x 768 CSS px, image area 1280 x 696 CSS px = **2560 x 1392 device pixels** (3.6 MP, 14.3 MB of RGBA per tile).
- Files: synthetic star fields written by `cargo run -p stack-app --example gen_fits` (mono and RGB, 24 MP = 6000 x 4000, 61 MP =
  9576 x 6388, Float32 FITS), and a real RGB stack, M58 (5838 x 3892, 22.7 MP, 273 MB, read from an external disk). The files were
  in the page cache except the real one (first read).
- Other work ran on the machine meanwhile (other builds), so single outliers are noise.

## Time to first image

From the call that opens the file to the frame after the first tile of the opened image has been drawn (fit view, 2560 x 1392).
Target: under 1 s at 24 MP.

| File | Read | Stretch (exact median + MAD) | Pyramid | Open command | **First image on screen** |
|---|---|---|---|---|---|
| mono 24 MP | 44 ms | 91 ms | 11 ms | 149 ms | **196 ms** |
| RGB 24 MP | 141 ms | 76 ms | 15 ms | 235 ms | **282 ms** |
| M58 real RGB, 22.7 MP | 371 ms | 127 ms | 13 ms | 514 ms | **553 ms** |
| mono 61 MP | 127 ms | 122 ms | 16 ms | 267 ms | **321 ms** |
| RGB 61 MP | 352 ms | 230 ms | 47 ms | 632 ms | **683 ms** |

The target is met with a wide margin, also for 61 MP RGB (735 MB file).

## Time per zoom and pan step

One step is one tile: the request, the render in Rust, the transfer (14.3 MB), `putImageData`. "Request + transfer + draw" is what the
app spends. The last column adds the wait for the next painted frame (two animation frames; the display runs at 60 Hz, so this
column cannot be below about 33 ms and says nothing about the cost, only that the tile was on screen two frames after it arrived).
Median of the steps of a group, in ms (the scripted run: 8 zoom-in steps of 1.3x around the centre, 100 %, 30 pans of 1/8 of the area, 8 zoom-out steps,
40 %, 20 pans at 40 %).

| File | Group | Steps | Request + transfer + draw, median | p95 | max | Painted, median |
|---|---|---|---|---|---|---|
| RGB 24 MP | zoom in | 8 | 11 | 15 | 15 | 33 |
| RGB 24 MP | pan at 100 % | 30 | 7 | 16 | 18 | 33 |
| RGB 24 MP | zoom out | 8 | 10.5 | 14 | 14 | 33 |
| RGB 24 MP | pan at 40 % | 20 | 7 | 11 | 11 | 33 |
| mono 61 MP | zoom in | 8 | 8 | 11 | 11 | 33 |
| mono 61 MP | pan at 100 % | 30 | 5 | 6 | 9 | 33 |
| mono 61 MP | pan at 40 % | 20 | 6 | 7 | 7 | 33 |
| RGB 61 MP | zoom in | 8 | 15 | 25 | 25 | 33 |
| RGB 61 MP | pan at 100 % | 30 | 7 | 10 | 10 | 33 |
| RGB 61 MP | zoom out | 8 | 11.5 | 15 | 15 | 33 |
| RGB 61 MP | pan at 40 % | 20 | 8 | 11 | 11 | 33 |
| M58 real RGB | pan at 100 % | 30 | 7 | 9 | 11 | 33 |
| M58 real RGB | pan at 40 % | 20 | 6.5 | 22 | 22 | 33 |

Over all files: the render in Rust takes a median of 1.7 to 3.9 ms (max 56 ms, once, in the first run while another build was running),
the whole step 5 to 15 ms, so a sharp tile follows a drag at the frame rate of the display. The complete numbers of every group and
file come out of the log of a run (see below); the pixel readout under the pointer (`pixel_at`) is below the 1 ms resolution of the
timer.

## What this means

- **The WebView is not the bottleneck.** Moving a 14 MB RGBA tile over the Tauri IPC and drawing it costs 4 to 10 ms, also at 61 MP
  (the cost depends on the size of the tile, not of the image).
- The image size matters only for opening (read, stretch, pyramid: 0.2 to 0.7 s) and memory (RGB 61 MP: 735 MB of pixels plus 245 MB of
  pyramid).
- The exact median/MAD of the stretch is cheap enough (76 to 230 ms) that no sampling shortcut is needed.

## Narrow path: live preview, apply, undo, export (SIDEREA-239)

The path through all layers: open FITS, Histogram Stretch with live preview while a slider moves, Apply, Undo, Redo, export. The
history, the preview and the undo are the session core (`stack-session`); the window only draws its snapshot. The live preview runs
Histogram Stretch on a copy of the image shrunk to 1600 px on the longer side (Swift's default size), and the window draws that
picture through the same tile renderer as the image (`workspace.rs` builds the pyramid and the display stretch of the preview
picture again whenever the session delivers a new one).

Same machine and window as above (2560 x 1392 device pixels would be the full window; with the side panel the image area was
1920 x 1392 device pixels), RGB 24 MP (6000 x 4000, 288 MB FITS), dev build. The live preview waits 25 ms for a newer value
before it starts (the Swift app waits 120 ms), so a drag does not start a run per value. Other builds ran on the machine
meanwhile; the two runs differ by that.

| What | Run 1 | Run 2 |
|---|---|---|
| Slider value changed -> preview picture is in the session (one value at a time, 30 steps, includes the 25 ms wait), median / p95 | 34 / 35 ms | 34 / 37 ms |
| Slider value changed -> new sharp tile on the canvas (one value at a time), median / p95 / max | **70** / 124 / 138 ms | 106 / 217 / 255 ms |
| Last value of a drag (60 values, one every 16 ms) -> tile on the canvas, median of 5 drags | **108** ms (84 to 143) | **71** ms (59 to 94) |
| Apply on 24 MP: command until the step is in the history, then the new tile | 217 ms, 49 ms | 176 ms, 42 ms |
| Undo / Redo including the new tile | 100 / 145 ms | 42 / 38 ms |
| Export TIFF 16 bit / PNG 16 bit of 24 MP RGB (stretch baked in, sRGB) | 0.73 s / 3.3 s | 1.3 s / 3.5 s |

What the target (< 100 ms on the downsampled image) says: the computation of the preview is cheap (Histogram Stretch on 1.7 MP,
about 9 ms; the picture is in the session after 34 ms with the 25 ms wait). The rest goes into showing it: the exact median and
MAD of the display stretch of the new picture (31 to 43 ms on a quiet machine, 67 ms once), the pyramid (3 to 15 ms, outliers up to
150 ms while other builds ran), render and transfer of the 11 MB tile (10 to 15 ms). So the median is around the target and the
spread is too wide when the machine is busy. The cheap fix, not done here: take the display stretch of the preview from a coarser
pyramid level (a quarter of the pixels) or from the stretch of the image it was made from. Undo and redo are a tile and a cached
analysis; Apply is dominated by the module on 24 MP (about 170 ms). PNG 16 bit is slow (3 s) because of the deflate of 144 MB; TIFF
is uncompressed.

## Live preview under 100 ms (SIDEREA-263)

Hold-point of SIDEREA-239: slider value to new tile below 100 ms, also on a busy Mac. Three changes, all in `tauri/src-tauri`:

- **Display stretch from a sample** (`sampled_statistics.rs`). The stretch of the live preview picture takes the median and MAD of at
  most 262144 values per channel (every n-th value of the plane, n the smallest prime that gets under that; a prime cannot line up with
  a Bayer or X-Trans pattern or a row length) instead of every pixel. A coarser pyramid level (the ticket's first idea) was dropped: the mean of 2x2 pixels has half the noise of a pixel, so the MAD, and with it the black point, would be wrong. The sample
  keeps the distribution. The applied image (the view of the current state, undo, redo) and the export keep the exact median and MAD
  of every pixel; only the throw-away picture of the live preview is sampled.
  **Tolerance** (test `the_stretch_of_the_sample_stays_within_the_tolerance`): over a whole 1.7 MP picture of noise, gradient and
  stars (RGB, weak noise, mono) no 8-bit display value differs by more than **2 of 255** from the exact stretch; the measured
  difference is 1 (mean 0.01). The statistics themselves: median within 1 % of sigma, MAD within 2 %. At 131072 values the same test
  measured 5 of 255 on one picture, which is why the sample is not smaller.
- **Pyramid levels on demand** (`view.rs`, `Pyramid::lazy`). The preview picture is drawn at Fit from its own pixels (1600 px wide
  against a 1920 px area), so its coarser levels were built and never read. They are now made when a view first samples them. The
  picture of the open image still builds them at once (`Pyramid::new`), so the time to first image is as before.
- **Debounce 25 ms -> 8 ms** (`PREVIEW_DEBOUNCE_MS`). With the picture ready after 9 ms of module and about 10 ms of session, the 25 ms wait was
  the largest single part of the one-value-at-a-time latency. A slider still sends a value per frame (16 ms); a run that a newer value
  replaces is dropped by the session. Measured with 60 values every 16 ms: the last value is on screen after 29 to 32 ms, so the
  shorter wait does not make a drag slower. Set the constant back to 25 if a slower machine shows a run per value in the CPU use.

What the window does per new picture (Rust, `[bench] picture rebuilt`, 24 MP RGB, preview picture 1600 x 1067): stretch 14.5 ms -> 2.1 ms,
pyramid 1.5 ms -> 0 ms. The rest after the picture is in the session is the render of the 1920 x 1392 tile and its 10.7 MB transfer
(about 10 ms). Not changed: a smaller tile while a slider moves would save a few ms but shows a blurry picture; it was not needed.

Same file, same window (1920 x 1392 device pixels), dev build, same bench (`previewBench`), one run each. The machine was **not quiet**: the
load average was 10 to 18 (other builds ran), so these are the numbers of a busy Mac.

| Slider value changed -> | Before (239) | Sample + lazy levels, 25 ms wait | + 8 ms wait, run 1 | + 8 ms wait, run 2 |
|---|---|---|---|---|
| picture in the session, median / p95 | 35 / 36 ms | 36 / 43 ms | 18 / 20 ms | 18 / 21 ms |
| new tile on the canvas, one value at a time, median / p95 / max | 63 / 72 / 72 ms | 51 / 119 / 137 ms (two outliers) | **29** / **40** / 40 ms | **28** / **31** / 32 ms |
| last value of a drag (60 values, 16 ms apart) -> tile, median of 5 (range) | 68 (61 to 102) ms | 54 (46 to 58) ms | 31 (27 to 32) ms | 29 (25 to 32) ms |

Median and p95 are both under 100 ms with a wide margin, on a busy machine. The 239 column was measured in this session's first run
before any change; the two outliers of the middle column are single tiles of 137 and 119 ms in a run with load 17, without a
cause in the code (the rebuilt picture took 2 ms each time).
The bench measured the last value of a drag wrongly once the wait was short (a picture of an earlier value of the drag counted); it now
reads the picture number right before the last value. Apply, undo and redo are unchanged (155 to 180 ms, 41 to 49 ms including the tile).

Test files are written by `gen_fits` into a scratch folder and deleted afterwards. The measurement is the end of `devBench.ts`
(`previewBench`); `SIDEREA_NEXT_BENCH_OUT=<folder>` adds the export files.

## Six image windows (SIDEREA-248)

Six 24 MP RGB files (6000 x 4000, 3 channels, 288 MB each as FITS) open as six windows on a 1200 x 800 surface, tiled (areas 400 x 368
points, 800 x 736 device pixels at 2x). Measured by `examples/bench_windows.rs` (Rust side: `Documents`, the same `render` as the
`render_view` command, tiles of all windows asked for together on threads as `spawn_blocking` runs them), release build, Retina Mac. **The
machine was not quiet**: load average 46 to 80 (other builds and test runs), so three runs are given, not one.

| What | Run 1 | Run 2 | Run 3 |
|---|---|---|---|
| Open one 24 MP RGB file into a window (read, stretch, pyramid; run 1: all six, runs 2 and 3: the first file) | 550 to 770 ms | 615 ms | 695 ms |
| Resident memory with six windows open (`ps` RSS, before: 8 MB) | 1586 MB | 1492 MB | 1391 MB |
| Move a window (the command that answers the arrangement), 1000 calls | 0.009 ms | 0.004 ms | 0.004 ms |
| Zoom in on all six windows at once (10 steps from 0.1 to 1.06): the six tiles together, median / p95 | 45 / 107 ms | 51 / 165 ms | 69 / 117 ms |
| The same, second pass (pyramid levels already built): median / p95 | - | 35 / 147 ms | 66 / 102 ms |
| One tile of the six (median) | 42 ms | 42 ms | 52 ms |

One further run of the same program, while the load was low for a moment, gave 15 ms median / 32 ms p95 for the six tiles together in the
first pass (12 ms / 15 ms in the second) and 12 to 15 ms for one tile, which is what a tile costs without the other processes: the numbers above are dominated by the load of the machine, not by the code
(a tile of the visible part of a pyramid level is a few ms of work, `[bench] render` of the single image measurement above).

What the numbers say: moving a window costs nothing the user can feel (it is a rectangle in a list, the web view moves the window with CSS
and does not re-render the image); a zoom step of all six windows at once stays within about two frames even on a loaded machine and
within one frame on a quiet one; the image data of six 24 MP RGB images is 6 x 24 MP x 3 x 4 bytes = 1.7 GB plus the pyramids and the
stretched copies, which is what the 1.4 to 1.6 GB resident (the system compresses idle pages) shows. Six images of this size are the
limit of a 16 GB Mac; the memory of a window is `stack-session`'s one image plus its history entries (no copy per window beyond that).

With the web view (`SIDEREA_NEXT_BENCH=a.fits,b.fits,...`, several files separated by commas, runs `runWindows` in `devBench.ts`): in the
background mode (`SIDEREA_NEXT_BACKGROUND=1`) the window lies behind all others and macOS does not draw it, so WebKit stops the timers and
the layout of the page after a few seconds, and the scripted run hangs. What worked before that, with the window never in front: six files
opened in 320 to 540 ms each, the six areas laid out 318 x 308 points, 200 `move_window` calls answered with a median of under 1 ms
(timer resolution of the web view: 1 ms). **Not measured: the drawing of six tiles in the web view and the feel of dragging a window
under the trackpad.** Philipp: run `SIDEREA_NEXT_BENCH=<six files> pnpm tauri dev 2>&1 | grep '\[bench\]'` once in the foreground
(without `SIDEREA_NEXT_BACKGROUND`) to get the lines `zoom step n: 6 tiles together ... ms`, `drag of one window` and the summary of the
pan with six windows open.

## Release bundle

`pnpm tauri build --bundles app` produces `target/release/bundle/macos/Siderea Stack.app` (4.8 MB, unsigned) in about 2 minutes
on a warm cache; `target/release` is 1.1 GB afterwards. Started once with `open -g` (in the background): it runs.

## Not measured

- A Windows or Linux web view (WebView2, WebKitGTK); the macOS WebKit above is the one this was measured on.
- A non-Retina display (scale factor 1: the tile is a quarter of the size, so it can only be faster).
- Feel at the trackpad: the numbers are the cost per tile; a person still has to judge "smooth" by hand.

## Repeat it

```bash
cargo run -p stack-app --example gen_fits -- /tmp/mono-24mp.fits 6000 4000 1      # also 9576 6388, and 3 channels
cd tauri
SIDEREA_NEXT_BENCH=/tmp/mono-24mp.fits pnpm tauri dev 2>&1 | grep '\[bench\]'
```

`SIDEREA_NEXT_BENCH=<file>` works in development builds only: the window opens the file, runs the scripted steps of
`src/devBench.ts` and quits (`SIDEREA_NEXT_BENCH_HOLD=1` keeps it open on the last image). The lines `[bench] render ...` come from
Rust, `[bench] step ...`, `open ...` and `summary ...` from the window. Run it on the display that is to be measured: the file
reports its `devicePixelRatio` in the line `environment`.
