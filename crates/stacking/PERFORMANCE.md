# Performance of the stacking pipeline (SIDEREA-247)

Measured on the development Mac (12 cores), release builds, 20 mono frames of 6000x4000 (24 MP) as FITS on disk, synthetic star field
with a random shift of up to 6 px per frame.

| Step | Rust (`stack-stacking`) | Swift (`SidereaStacking`, tag `v0.9.1`) |
|---|---|---|
| Alignment (detect stars, match, resample, write) | 3.2 s | 5.25 s (min of 3, `AlignmentStep`) |
| Integration (normalized, sigma clipping) | 1.7 s | 1.71 s (min of 3, `IntegrationStep`) |
| Whole pipeline, `saves_disk_space`, no trail removal | 4.9 s | not measured as one run (sum of the two steps: 6.96 s) |

The Rust pipeline is not slower than Swift in either step.

Reproduce the Rust column (the Swift column was measured with `SidereaBenchmark` of the tag `v0.9.1`; it can no longer be reproduced from `main`):

```bash
cargo test --release -p stack-stacking --test pipeline_benchmark -- --ignored --nocapture      # SIDEREA_BENCH_FRAMES=20 by default
```

It writes its frames to the temporary folder (about 2 GB for 20 frames) and deletes them afterwards. The Swift benchmark had no
calibration or debayer step to compare, so those are not part of the table.
