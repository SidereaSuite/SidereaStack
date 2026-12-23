//! The benchmark program (SIDEREA-256) without its refusal to run in a debug build, so that tests can run it on tiny images: the options, the random numbers and star
//! field of the Swift program (`SidereaBenchmark`), and the timing statistics and the text lines both programs print.

pub mod options;
pub mod random;
pub mod runner;
pub mod star_field;
pub mod timing;
