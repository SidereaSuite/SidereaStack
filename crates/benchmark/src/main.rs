//! Times the pixel math of the Rust core on synthetic star fields, the port of the Swift `SidereaBenchmark` (SIDEREA-256; the Swift
//! program is in the tag `v0.9.1`): the same data, the same measuring points under the same names, the same runs and
//! statistics, the same text report. Only a release build says anything:
//!
//!   cargo run --release -p stack-benchmark -- [options]
//!
//! Options (those of the Swift program, plus `--json` and `--threads`):
//!   --width N --height N   image size (default 6000 x 4000, a typical 24 MP sensor)
//!   --frames N             frames for the stacking benchmarks (default 20)
//!   --runs N               timed runs per benchmark; min and median are reported (default 3)
//!   --filter TEXT          only benchmarks whose name contains TEXT (case-insensitive)
//!   --skip-stacking        leave out the file-based stacking benchmarks
//!   --json FILE            also write the results as JSON
//!   --threads N            compute on at most N threads (`stack_core::threads`)
//!
//! The peak memory is not read here (that would take unsafe code, which the workspace forbids): run the program under
//! `/usr/bin/time -l`.

use std::process::ExitCode;

use stack_benchmark::options::{Options, USAGE};
use stack_benchmark::runner::perform;

fn main() -> ExitCode {
    if cfg!(debug_assertions) {
        eprintln!(
            "Debug build: the numbers would be meaningless. Run `cargo run --release -p stack-benchmark -- ...`."
        );
        return ExitCode::from(2);
    }
    let options = match Options::parse(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(message) => {
            eprintln!("{message}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match perform(options) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
