//! Reference results of the Swift core and the comparison of the Rust port against them (SIDEREA-232).
//!
//! The Swift reference (tag v0.9.1) wrote cases (inputs, parameters, results) for fixed synthetic data into
//! `testdata/reference/<preset>/`. A test of a port loads a case, runs its own code on the inputs and compares with
//! [`Case::check_output`] or [`Case::check_values`]; on a deviation the error names the operation, the array, the channel
//! and position and the size of the largest deviation. Format, cases and tolerances: `testdata/reference/README.md`.
//!
//! This crate depends on no other workspace crate and is meant for `[dev-dependencies]` only, so the dependency rule of
//! the crates stays intact (`scripts/check-crate-deps.sh` allows it everywhere).
//!
//! ```no_run
//! use stack_reference::{Array, ReferenceSet};
//!
//! let set = ReferenceSet::small().unwrap();
//! let case = set.case("module.invert.default").unwrap();
//! let input = case.input("rgb");
//! let result = Array::planar(input.width, input.height, input.channels, input.data.iter().map(|v| 1.0 - v).collect());
//! case.assert_output("result", &result);
//! ```

mod case;
mod compare;
mod tolerance;

pub use case::{Array, Case, Layout, LoadError, Preset, ReferenceSet, Skipped};
pub use compare::{CompareError, Deviation, ValueDeviation, compare_arrays, compare_values};
pub use tolerance::{Tolerance, ToleranceClass};
