//! The switches of `SidereaBenchmark` (`--width`, `--height`, `--frames`, `--runs`, `--filter`, `--skip-stacking`) plus `--json`
//! and `--threads`.

use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    pub width: usize,
    pub height: usize,
    /// Frames for the stacking benchmarks.
    pub frames: usize,
    /// Timed runs per benchmark.
    pub runs: usize,
    /// Only benchmarks whose name contains this text, lowercase.
    pub filter: Option<String>,
    pub skip_stacking: bool,
    /// Where the results go as JSON.
    pub json: Option<PathBuf>,
    /// Limit of the compute threads (`stack_core::threads`); all cores when absent.
    pub threads: Option<usize>,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            width: 6000,
            height: 4000,
            frames: 20,
            runs: 3,
            filter: None,
            skip_stacking: false,
            json: None,
            threads: None,
        }
    }
}

pub const USAGE: &str = "Usage: stack-benchmark [--width N] [--height N] [--frames N] [--runs N] [--filter TEXT] [--skip-stacking] \
[--json FILE] [--threads N]";

impl Options {
    /// Parses the arguments after the program name.
    pub fn parse<I: IntoIterator<Item = String>>(arguments: I) -> Result<Options, String> {
        let mut options = Options::default();
        let mut arguments = arguments.into_iter();
        while let Some(argument) = arguments.next() {
            let mut number = |flag: &str| -> Result<usize, String> {
                arguments
                    .next()
                    .and_then(|text| text.parse::<usize>().ok())
                    .filter(|value| *value > 0)
                    .ok_or_else(|| format!("{flag} needs a positive number"))
            };
            match argument.as_str() {
                "--width" => options.width = number(&argument)?,
                "--height" => options.height = number(&argument)?,
                "--frames" => options.frames = number(&argument)?,
                "--runs" => options.runs = number(&argument)?,
                "--threads" => options.threads = Some(number(&argument)?),
                "--filter" => {
                    options.filter = Some(
                        arguments
                            .next()
                            .ok_or("--filter needs a text")?
                            .to_lowercase(),
                    );
                }
                "--skip-stacking" => options.skip_stacking = true,
                "--json" => {
                    options.json = Some(PathBuf::from(
                        arguments.next().ok_or("--json needs a file")?,
                    ));
                }
                other => return Err(format!("Unknown option {other}")),
            }
        }
        Ok(options)
    }

    /// Whether a benchmark of this name is to run (case-insensitive, like the Swift program).
    pub fn selects(&self, name: &str) -> bool {
        self.filter
            .as_ref()
            .is_none_or(|filter| name.to_lowercase().contains(filter))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(arguments: &[&str]) -> Result<Options, String> {
        Options::parse(arguments.iter().map(|text| text.to_string()))
    }

    #[test]
    fn defaults_are_the_ones_of_the_swift_program() {
        let options = parse(&[]).unwrap();
        assert_eq!((options.width, options.height), (6000, 4000));
        assert_eq!((options.frames, options.runs), (20, 3));
        assert_eq!(options.filter, None);
        assert!(!options.skip_stacking);
    }

    #[test]
    fn every_switch_is_read() {
        let options = parse(&[
            "--width",
            "60",
            "--height",
            "40",
            "--frames",
            "5",
            "--runs",
            "2",
            "--filter",
            "Gauss",
            "--skip-stacking",
            "--json",
            "out.json",
            "--threads",
            "3",
        ])
        .unwrap();
        assert_eq!((options.width, options.height), (60, 40));
        assert_eq!((options.frames, options.runs), (5, 2));
        assert_eq!(options.filter.as_deref(), Some("gauss"));
        assert!(options.skip_stacking);
        assert_eq!(options.json, Some(PathBuf::from("out.json")));
        assert_eq!(options.threads, Some(3));
    }

    #[test]
    fn a_number_that_is_missing_or_not_positive_is_refused() {
        assert!(parse(&["--runs"]).is_err());
        assert!(parse(&["--runs", "0"]).is_err());
        assert!(parse(&["--frames", "many"]).is_err());
        assert!(parse(&["--bogus"]).is_err());
    }

    #[test]
    fn the_filter_ignores_case_like_swift() {
        let options = parse(&["--filter", "GAUSSIAN"]).unwrap();
        assert!(options.selects("gaussianBlurred σ=2 RGB"));
        assert!(!options.selects("channelStatistics RGB"));
        assert!(parse(&[]).unwrap().selects("anything"));
    }
}
