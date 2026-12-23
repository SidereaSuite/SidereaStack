//! Swift: `SpectralCurveLibrary`. The camera responses and filter curves that ship with the app, read from
//! `data/spectral-curves.json` (a copy of the Swift `SpectralCurves.json`, embedded so the crate needs no file at runtime).
//! Every entry carries its `source` and `licence`; the bundled ones are constructed, nominal shapes, never measured data.

use std::sync::OnceLock;

use serde::Deserialize;
use stack_core::{ChannelResponse, SpectralCurve};

const FILE: &str = include_str!("../data/spectral-curves.json");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SpectralCurveKind {
    Camera,
    Filter,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpectralCurveEntry {
    /// Stable key, stored in a module's choice parameter; never changes once released.
    pub id: String,
    pub kind: SpectralCurveKind,
    /// The English name from the file; it is the name shown by the module (the front end translates it).
    pub name: String,
    pub source: String,
    pub licence: String,
    /// The three channel curves of a camera entry, `None` for a filter.
    pub camera: Option<ChannelResponse>,
    /// The transmission of a filter entry, `None` for a camera.
    pub filter: Option<SpectralCurve>,
}

#[derive(Deserialize)]
struct LibraryFile {
    entries: Vec<FileItem>,
}

#[derive(Deserialize)]
struct FileItem {
    id: String,
    name: String,
    kind: SpectralCurveKind,
    source: String,
    licence: String,
    channels: Option<FileChannels>,
    points: Option<Vec<(f64, f64)>>,
}

#[derive(Deserialize)]
struct FileChannels {
    red: Vec<(f64, f64)>,
    green: Vec<(f64, f64)>,
    blue: Vec<(f64, f64)>,
}

fn entry_of(item: FileItem) -> Option<SpectralCurveEntry> {
    let (camera, filter) = match item.kind {
        SpectralCurveKind::Camera => {
            let channels = item.channels?;
            let response = ChannelResponse::new(
                SpectralCurve::new(channels.red).ok()?,
                SpectralCurve::new(channels.green).ok()?,
                SpectralCurve::new(channels.blue).ok()?,
            );
            (Some(response), None)
        }
        SpectralCurveKind::Filter => (None, Some(SpectralCurve::new(item.points?).ok()?)),
    };
    Some(SpectralCurveEntry {
        id: item.id,
        kind: item.kind,
        name: item.name,
        source: item.source,
        licence: item.licence,
        camera,
        filter,
    })
}

/// The camera responses and filter curves that ship with the app.
pub struct SpectralCurveLibrary;

impl SpectralCurveLibrary {
    /// All entries of the file in file order. An unreadable file gives an empty list (a test reads it).
    pub fn entries() -> &'static [SpectralCurveEntry] {
        static ENTRIES: OnceLock<Vec<SpectralCurveEntry>> = OnceLock::new();
        ENTRIES.get_or_init(|| {
            serde_json::from_str::<LibraryFile>(FILE)
                .map(|file| file.entries.into_iter().filter_map(entry_of).collect())
                .unwrap_or_default()
        })
    }

    pub fn cameras() -> impl Iterator<Item = &'static SpectralCurveEntry> {
        Self::entries()
            .iter()
            .filter(|entry| entry.kind == SpectralCurveKind::Camera)
    }

    pub fn filters() -> impl Iterator<Item = &'static SpectralCurveEntry> {
        Self::entries()
            .iter()
            .filter(|entry| entry.kind == SpectralCurveKind::Filter)
    }

    pub fn camera(id: &str) -> Option<&'static ChannelResponse> {
        Self::cameras()
            .find(|entry| entry.id == id)
            .and_then(|entry| entry.camera.as_ref())
    }

    pub fn filter(id: &str) -> Option<&'static SpectralCurve> {
        Self::filters()
            .find(|entry| entry.id == id)
            .and_then(|entry| entry.filter.as_ref())
    }
}
