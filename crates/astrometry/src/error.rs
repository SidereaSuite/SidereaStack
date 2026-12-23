//! Swift: `CatalogError`. Why a catalog file could not be read.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CatalogError {
    /// The data does not start with the expected magic bytes: not a Siderea catalog of this kind.
    NotACatalog,
    /// The file was written by a format version this build does not know.
    UnsupportedVersion { found: u32, supported: u32 },
    /// The data ends before the header or a table says it should.
    Truncated,
    /// The checksum in the header does not match the data: the file is damaged.
    ChecksumMismatch,
    /// Header and tables contradict each other.
    Malformed(String),
    /// A catalog file could not be read from disk (Swift: `resourceMissing`, there the file is a package resource).
    Io { path: String, message: String },
}

impl fmt::Display for CatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CatalogError::NotACatalog => write!(f, "The file is not a Siderea star catalog."),
            CatalogError::UnsupportedVersion { found, supported } => write!(
                f,
                "The catalog uses format version {found}; this build reads version {supported}."
            ),
            CatalogError::Truncated => write!(f, "The catalog file is incomplete."),
            CatalogError::ChecksumMismatch => {
                write!(f, "The catalog file is damaged (checksum mismatch).")
            }
            CatalogError::Malformed(reason) => {
                write!(f, "The catalog file is inconsistent: {reason}.")
            }
            CatalogError::Io { path, message } => {
                write!(f, "The catalog file {path} cannot be read: {message}.")
            }
        }
    }
}

impl std::error::Error for CatalogError {}
