# stack-benchmark (SIDEREA-256)

Times the Rust core on synthetic data: 24 MP star fields, the same measuring points under the same names as the Swift `SidereaBenchmark` it was
built to compare with (removed with the Swift code, SIDEREA-260; `RESULTS.md` keeps the last side-by-side run against the Swift core, tag `v0.9.1`),
no warm-up, minimum and median of `--runs` runs, a text report. Only release builds say anything; a debug build refuses to run.

```bash
cargo run --release -p stack-benchmark -- [--width N] [--height N] [--frames N] [--runs N] [--filter TEXT] [--skip-stacking] [--json FILE] [--threads N]
```

`--threads N` limits the compute threads (`stack_core::threads`), `--json FILE` writes the results (also the skipped and failed points).
Needs 14 to 30 GB free for the defaults; every run is refused when less than 5 GB would stay free.

**Peak memory** is not read inside the program (that takes unsafe code, which the workspace forbids). By hand:

```bash
/usr/bin/time -l target/release/stack-benchmark --frames 50 --runs 1 --filter "IntegrationStep normalized" 2>&1 | grep -E "peak memory|maximum resident"
```

The mono, RGB and Bayer test images (and the dense star field) are created before any point runs, whatever `--filter` says, so a run with a
filter that matches nothing is the baseline.
