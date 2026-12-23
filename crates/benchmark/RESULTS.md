# Benchmark: Rust core against Swift core

Written by `scripts/benchmark-compare.mjs` (SIDEREA-256; the script and the Swift benchmark went with the Swift code, SIDEREA-260: a frozen record of the last run against the Swift core, tag `v0.9.1`). Both programs ran one after the other on the same Mac, in release
mode, on the same synthetic star fields (`SidereaBenchmark` and `stack-benchmark` print the same report).

| | |
|---|---|
| Date | 2026-12-23T09:12:50.770Z |
| Mac | MacBook Pro / Mac16,8, Apple M4 Pro, 12 logical cores, 24.00 GB, macOS 27.2.1 |
| Power | Now drawing from 'Battery Power' |
| Swift | Apple Swift version 6.4.2 (swiftlang-6.4.2.1.9 clang-2100.4.1.1) Target: arm64-apple-macosx27.2.0 |
| Rust | rustc 1.100.1 (20ddd0171 2026-11-25) (Homebrew), cargo 1.100.1 (3acc79c0c 2026-11-05) (Homebrew) |
| Commit | 81ce6a8a (with uncommitted changes) |
| Image | 6000 × 4000 (24.0 MP), 3 timed runs, 20 frames in the stacking points |
| Machine state | Swift: load 5.68 — **not quiet**; Rust: load 13.59 — **not quiet** |

## Time

The ratio is Rust divided by Swift: above 1 the Rust program is slower, and every ratio above 1.10 (the limit of the ticket) is in bold and marked.
The minimum of the runs decides the mark; the median is shown to see how steady the runs were.

| Measuring point | Swift min (s) | Rust min (s) | Rust / Swift | Swift median (s) | Rust median (s) | Rust / Swift | |
|---|---:|---:|---:|---:|---:|---:|---|
| downsampled(factor: 4) RGB | 0.037 | 0.031 | 0.84 | 0.038 | 0.033 | 0.87 | faster |
| channelStatistics RGB | 0.109 | 0.039 | 0.36 | 0.114 | 0.043 | 0.38 | faster |
| gaussianBlurred σ=2 RGB | 0.077 | 0.029 | 0.38 | 0.077 | 0.038 | 0.49 | faster |
| gaussianBlurred σ=8 RGB | 0.141 | 0.065 | 0.46 | 0.149 | 0.068 | 0.46 | faster |
| starletTransform 5 layers, 1 channel | 0.036 | 0.029 | 0.81 | 0.054 | 0.032 | 0.59 | faster |
| resampled bilinear (rotate 0.5°) RGB | 0.193 | 0.115 | 0.60 | 0.208 | 0.119 | 0.57 | faster |
| resampled lanczos3 (rotate 0.5°) RGB | 0.597 | 0.152 | 0.25 | 0.624 | 0.170 | 0.27 | faster |
| debayered RGGB | 0.356 | 0.240 | 0.67 | 0.360 | 0.245 | 0.68 | faster |
| StarDetector.detect mono | 0.107 | 0.075 | 0.70 | 0.108 | 0.077 | 0.71 | faster |
| StarRemoval.starless RGB (397 stars) | 0.092 | 0.052 | 0.57 | 0.103 | 0.053 | 0.51 | faster |
| StarRemoval.starless RGB dense (14051 stars) | 2.582 | 1.648 | 0.64 | 2.623 | 1.784 | 0.68 | faster |
| PSFEstimator via detect + measure mono | 0.118 | 0.076 | 0.64 | 0.131 | 0.078 | 0.60 | faster |
| NoiseEstimate.sigma mono | 0.025 | 0.013 | 0.52 | 0.036 | 0.014 | 0.39 | faster |
| RichardsonLucy 1 iteration, 1 channel | 0.162 | 0.064 | 0.40 | 0.203 | 0.067 | 0.33 | faster |
| Deconvolution.apply mono, defaults | 1.027 | 0.320 | 0.31 | 1.284 | 0.327 | 0.25 | faster |
| Deconvolution.apply RGB luminance, defaults | 1.156 | 0.338 | 0.29 | 1.293 | 0.340 | 0.26 | faster |
| Deconvolution.apply mono, elliptical PSF 1.3 (manual) | 1.330 | 0.814 | 0.61 | 1.714 | 0.825 | 0.48 | faster |
| Deconvolution.apply mono, round PSF (manual) | 1.173 | 0.339 | 0.29 | 1.325 | 0.342 | 0.26 | faster |
| Deconvolution preview crop 1800×1200 RGB, manual PSF | 0.120 | 0.046 | 0.38 | 0.121 | 0.048 | 0.40 | faster |
| module invert | 0.041 | 0.009 | 0.22 | 0.041 | 0.009 | 0.22 | faster |
| module histogram-stretch | 0.127 | 0.025 | 0.20 | 0.128 | 0.025 | 0.20 | faster |
| module arcsinh-stretch | 0.107 | 0.111 | 1.04 | 0.109 | 0.111 | 1.02 | on par |
| module debayer | 0.353 | 0.235 | 0.67 | 0.374 | 0.237 | 0.63 | faster |
| module crop | 0.006 | 0.004 | 0.67 | 0.006 | 0.004 | 0.67 | faster |
| module rotate | 0.405 | 0.253 | 0.62 | 0.408 | 0.258 | 0.63 | faster |
| module resample | 0.061 | 0.042 | 0.69 | 0.063 | 0.042 | 0.67 | faster |
| module channel-shift | 1.152 | 0.542 | 0.47 | 1.187 | 0.543 | 0.46 | faster |
| module gradient-removal | 1.174 | 0.477 | 0.41 | 1.175 | 0.478 | 0.41 | faster |
| module noise-reduction | 0.636 | 0.306 | 0.48 | 0.652 | 0.310 | 0.48 | faster |
| module unsharp-mask | 0.088 | 0.026 | 0.30 | 0.089 | 0.026 | 0.29 | faster |
| module star-reduction | 0.179 | 0.121 | 0.68 | 0.187 | 0.131 | 0.70 | faster |
| module remove-stars | 0.218 | 0.137 | 0.63 | 0.224 | 0.137 | 0.61 | faster |
| module background-neutralization | 0.427 | 0.151 | 0.35 | 0.429 | 0.151 | 0.35 | faster |
| module color-calibration | 0.130 | 0.095 | 0.73 | 0.135 | 0.095 | 0.70 | faster |
| module deconvolution | 0.900 | 0.318 | 0.35 | 0.902 | 0.328 | 0.36 | faster |
| module green-removal | 0.022 | 0.014 | 0.64 | 0.022 | 0.014 | 0.64 | faster |
| module saturation | 0.024 | 0.012 | 0.50 | 0.024 | 0.012 | 0.50 | faster |
| module curves | 0.125 | 0.123 | 0.98 | 0.127 | 0.123 | 0.97 | on par |
| IntegrationStep normalized, sigma clip | 1.619 | 0.637 | 0.39 | 1.639 | 0.638 | 0.39 | faster |
| IntegrationStep no normalization | 0.893 | 0.370 | 0.41 | 0.898 | 0.385 | 0.43 | faster |
| AlignmentStep (detect, match, resample) | 3.978 | 2.423 | 0.61 | 4.237 | 2.793 | 0.66 | faster |

41 points compared, geometric mean of the ratios 0.49; 0 slower than 1.10:

None.

## Peak memory

`/usr/bin/time -l` around each program, the same measure for both: "peak memory footprint" (phys_footprint). The first row is the programs with the
synthetic images only (no point selected, no stacking); the 24 MP mono, RGB and Bayer images and the dense star field stay alive in both programs, so the
columns "above the bare images" show what the run itself adds. 50 frames of 6000 × 4000.

| Run | Swift peak footprint (GB) | Rust peak footprint (GB) | Rust / Swift | Swift above the bare images (GB) | Rust above the bare images (GB) | |
|---|---:|---:|---:|---:|---:|---|
| bare images | 1.01 | 0.81 | 0.80 | — | — |  |
| Integration, 50 frames | 3.45 | 2.31 | 0.67 | 2.44 | 1.50 | not higher |
| Alignment, 50 frames | 3.41 | 2.97 | 0.87 | 2.40 | 2.16 | not higher |
