use std::fmt;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;

use crate::compare::{CompareError, compare_arrays, compare_values};
use crate::tolerance::ToleranceClass;

/// The format version this loader reads (`"format"` in every file).
const FORMAT: u32 = 1;

/// Which set of cases: the small one is committed, the large one is not committed (it was made by the Swift reference, tag v0.9.1, and lives only on one machine).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    Small,
    Large,
}

impl Preset {
    pub fn name(self) -> &'static str {
        match self {
            Preset::Small => "small",
            Preset::Large => "large",
        }
    }

    /// `testdata/reference/<preset>` at the root of the repository.
    pub fn dir(self) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testdata/reference")
            .join(self.name())
    }
}

/// How the values of an array are ordered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    /// All of channel 0 row by row (top row first), then channel 1, and so on: the `ImageBuffer` layout.
    #[default]
    Planar,
    /// The channels of one pixel next to each other (display components).
    Interleaved,
}

/// A Float32 array of a case with its shape.
#[derive(Debug, Clone, PartialEq)]
pub struct Array {
    pub name: String,
    pub width: usize,
    pub height: usize,
    pub channels: usize,
    pub layout: Layout,
    /// The class that applies to this array instead of the case's.
    pub tolerance: Option<ToleranceClass>,
    /// The metadata of the image (`bayer_pattern`, `exposure_time`, header cards, …); `Null` for plain arrays.
    pub metadata: Value,
    pub data: Vec<f32>,
}

impl Array {
    /// A result in the planar layout, for comparing with [`Case::check_output`].
    pub fn planar(width: usize, height: usize, channels: usize, data: Vec<f32>) -> Array {
        Array::new(width, height, channels, Layout::Planar, data)
    }

    /// A result in the interleaved layout.
    pub fn interleaved(width: usize, height: usize, channels: usize, data: Vec<f32>) -> Array {
        Array::new(width, height, channels, Layout::Interleaved, data)
    }

    fn new(width: usize, height: usize, channels: usize, layout: Layout, data: Vec<f32>) -> Array {
        assert_eq!(
            data.len(),
            width * height * channels,
            "the data does not fit {width}x{height}x{channels}"
        );
        Array {
            name: String::new(),
            width,
            height,
            channels,
            layout,
            tolerance: None,
            metadata: Value::Null,
            data,
        }
    }

    /// The value of `channel` at column `x`, row `y`.
    pub fn at(&self, channel: usize, x: usize, y: usize) -> f32 {
        self.data[self.index(channel, x, y)]
    }

    pub(crate) fn index(&self, channel: usize, x: usize, y: usize) -> usize {
        match self.layout {
            Layout::Planar => channel * self.width * self.height + y * self.width + x,
            Layout::Interleaved => (y * self.width + x) * self.channels + channel,
        }
    }

    /// Channel, column and row of the value at `index` of `data`.
    pub(crate) fn position(&self, index: usize) -> (usize, usize, usize) {
        match self.layout {
            Layout::Planar => {
                let plane = self.width * self.height;
                let within = index % plane;
                (index / plane, within % self.width, within / self.width)
            }
            Layout::Interleaved => {
                let pixel = index / self.channels;
                (
                    index % self.channels,
                    pixel % self.width,
                    pixel / self.width,
                )
            }
        }
    }

    /// A string of the image metadata, e.g. `bayer_pattern`.
    pub fn metadata_str(&self, key: &str) -> Option<&str> {
        self.metadata.get(key).and_then(Value::as_str)
    }
}

/// Why a reference file could not be loaded.
#[derive(Debug)]
pub enum LoadError {
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    Json {
        path: PathBuf,
        source: serde_json::Error,
    },
    Size {
        path: PathBuf,
        expected: usize,
        actual: usize,
    },
    Format {
        path: PathBuf,
        format: u32,
    },
    UnknownCase(String),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::Io { path, source } => write!(f, "cannot read {}: {source}", path.display()),
            LoadError::Json { path, source } => {
                write!(f, "cannot parse {}: {source}", path.display())
            }
            LoadError::Size {
                path,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "{} holds {actual} bytes, its description says {expected}",
                    path.display()
                )
            }
            LoadError::Format { path, format } => {
                write!(
                    f,
                    "{} has format {format}, this loader reads format {FORMAT}",
                    path.display()
                )
            }
            LoadError::UnknownCase(id) => write!(f, "no case \"{id}\" in the reference set"),
        }
    }
}

impl std::error::Error for LoadError {}

#[derive(Deserialize)]
struct IndexFile {
    format: u32,
    preset: String,
    cases: Vec<IndexEntry>,
    #[serde(default)]
    skipped: Vec<Skipped>,
}

#[derive(Deserialize)]
struct IndexEntry {
    id: String,
    file: String,
}

/// A case the Swift tool could not produce (a module that refuses the parameters, say).
#[derive(Debug, Clone, Deserialize)]
pub struct Skipped {
    pub id: String,
    pub reason: String,
}

#[derive(Deserialize)]
struct ArrayFile {
    name: String,
    file: String,
    width: usize,
    height: usize,
    channels: usize,
    #[serde(default)]
    layout: Layout,
    tolerance: Option<ToleranceClass>,
    #[serde(default)]
    metadata: Value,
}

#[derive(Deserialize)]
struct CaseFile {
    format: u32,
    id: String,
    operation: String,
    tolerance: ToleranceClass,
    values_tolerance: Option<ToleranceClass>,
    #[serde(default)]
    parameters: Value,
    inputs: Vec<ArrayFile>,
    outputs: Vec<ArrayFile>,
    values: Option<Value>,
}

/// One folder of cases (`index.json`, `cases/`, `data/`).
pub struct ReferenceSet {
    root: PathBuf,
    preset: String,
    ids: Vec<String>,
    files: Vec<String>,
    skipped: Vec<Skipped>,
}

impl ReferenceSet {
    pub fn open(root: impl AsRef<Path>) -> Result<ReferenceSet, LoadError> {
        let root = root.as_ref().to_path_buf();
        let index: IndexFile = read_json(&root.join("index.json"))?;
        if index.format != FORMAT {
            return Err(LoadError::Format {
                path: root.join("index.json"),
                format: index.format,
            });
        }
        Ok(ReferenceSet {
            root,
            preset: index.preset,
            ids: index.cases.iter().map(|case| case.id.clone()).collect(),
            files: index.cases.into_iter().map(|case| case.file).collect(),
            skipped: index.skipped,
        })
    }

    /// The committed set of small cases.
    pub fn small() -> Result<ReferenceSet, LoadError> {
        ReferenceSet::open(Preset::Small.dir())
    }

    /// The large set, or `None` after printing a hint when it has not been generated; a test that needs it returns early:
    ///
    /// ```ignore
    /// let Some(set) = ReferenceSet::large_or_skip("my_test") else { return };
    /// ```
    pub fn large_or_skip(test: &str) -> Option<ReferenceSet> {
        ReferenceSet::open_or_skip(Preset::Large.dir(), test)
    }

    /// Like [`ReferenceSet::large_or_skip`] for any folder; only a missing set is skipped, a broken one panics.
    pub fn open_or_skip(root: impl AsRef<Path>, test: &str) -> Option<ReferenceSet> {
        let root = root.as_ref();
        if !root.join("index.json").exists() {
            eprintln!(
                "SKIPPED {test}: no reference data in {} (the large set is not committed and cannot be regenerated).",
                root.display()
            );
            return None;
        }
        Some(ReferenceSet::open(root).unwrap_or_else(|error| panic!("{test}: {error}")))
    }

    /// `"small"` or `"large"`, as the Swift tool wrote it.
    pub fn preset(&self) -> &str {
        &self.preset
    }

    /// The ids of all cases, sorted.
    pub fn case_ids(&self) -> &[String] {
        &self.ids
    }

    /// The cases the Swift tool could not produce, with the reason.
    pub fn skipped(&self) -> &[Skipped] {
        &self.skipped
    }

    pub fn case(&self, id: &str) -> Result<Case, LoadError> {
        let position = self
            .ids
            .iter()
            .position(|known| known == id)
            .ok_or_else(|| LoadError::UnknownCase(id.to_string()))?;
        let path = self.root.join(&self.files[position]);
        let file: CaseFile = read_json(&path)?;
        if file.format != FORMAT {
            return Err(LoadError::Format {
                path,
                format: file.format,
            });
        }
        let load = |arrays: Vec<ArrayFile>| -> Result<Vec<Array>, LoadError> {
            arrays
                .into_iter()
                .map(|array| self.load_array(array))
                .collect()
        };
        Ok(Case {
            id: file.id,
            operation: file.operation,
            tolerance: file.tolerance,
            values_tolerance: file.values_tolerance.unwrap_or(file.tolerance),
            parameters: file.parameters,
            inputs: load(file.inputs)?,
            outputs: load(file.outputs)?,
            values: file.values,
        })
    }

    fn load_array(&self, file: ArrayFile) -> Result<Array, LoadError> {
        let path = self.root.join(&file.file);
        let bytes = std::fs::read(&path).map_err(|source| LoadError::Io {
            path: path.clone(),
            source,
        })?;
        let expected = file.width * file.height * file.channels * 4;
        if bytes.len() != expected {
            return Err(LoadError::Size {
                path,
                expected,
                actual: bytes.len(),
            });
        }
        let data = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|chunk| f32::from_le_bytes(*chunk))
            .collect();
        Ok(Array {
            name: file.name,
            width: file.width,
            height: file.height,
            channels: file.channels,
            layout: file.layout,
            tolerance: file.tolerance,
            metadata: file.metadata,
            data,
        })
    }
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, LoadError> {
    let bytes = std::fs::read(path).map_err(|source| LoadError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    serde_json::from_slice(&bytes).map_err(|source| LoadError::Json {
        path: path.to_path_buf(),
        source,
    })
}

/// One reference case: the inputs and parameters the Swift core ran with and what it returned.
#[derive(Debug, Clone)]
pub struct Case {
    pub id: String,
    /// The Swift operation (module id or function), named in every failure message.
    pub operation: String,
    /// The class of the arrays (unless an array names its own).
    pub tolerance: ToleranceClass,
    /// The class of `values`.
    pub values_tolerance: ToleranceClass,
    /// The parameters as the Swift tool wrote them: numbers, option ids, toggles, curves (README).
    pub parameters: Value,
    pub inputs: Vec<Array>,
    pub outputs: Vec<Array>,
    /// Structured results (star lists, statistics, histogram counts, transforms).
    pub values: Option<Value>,
}

impl Case {
    /// The input called `name`; panics with the names there are, which is what a test wants.
    pub fn input(&self, name: &str) -> &Array {
        self.inputs
            .iter()
            .find(|array| array.name == name)
            .unwrap_or_else(|| {
                let names: Vec<&str> = self
                    .inputs
                    .iter()
                    .map(|array| array.name.as_str())
                    .collect();
                panic!(
                    "case {} has no input \"{name}\" (inputs: {names:?})",
                    self.id
                )
            })
    }

    /// The expected output called `name`; panics with the names there are.
    pub fn output(&self, name: &str) -> &Array {
        self.outputs
            .iter()
            .find(|array| array.name == name)
            .unwrap_or_else(|| {
                let names: Vec<&str> = self
                    .outputs
                    .iter()
                    .map(|array| array.name.as_str())
                    .collect();
                panic!(
                    "case {} has no output \"{name}\" (outputs: {names:?})",
                    self.id
                )
            })
    }

    /// Compares `actual` with the expected output `name` using the tolerance of its class.
    pub fn check_output(&self, name: &str, actual: &Array) -> Result<(), CompareError> {
        let expected = self.output(name);
        let class = expected.tolerance.unwrap_or(self.tolerance);
        compare_arrays(&self.operation, name, actual, expected, class.tolerance())
            .map_err(|error| error.in_case(&self.id))
    }

    /// [`Case::check_output`] that panics with the message of the error, for use in a test.
    pub fn assert_output(&self, name: &str, actual: &Array) {
        if let Err(error) = self.check_output(name, actual) {
            panic!("{error}");
        }
    }

    /// Compares structured results with the case's `values`. Integers must be equal, other numbers within the tolerance.
    pub fn check_values(&self, actual: &Value) -> Result<(), CompareError> {
        let expected = self
            .values
            .as_ref()
            .unwrap_or_else(|| panic!("case {} has no values", self.id));
        compare_values(
            &self.operation,
            actual,
            expected,
            self.values_tolerance.tolerance(),
        )
        .map_err(|error| error.in_case(&self.id))
    }

    /// [`Case::check_values`] that panics with the message of the error, for use in a test.
    pub fn assert_values(&self, actual: &Value) {
        if let Err(error) = self.check_values(actual) {
            panic!("{error}");
        }
    }
}
