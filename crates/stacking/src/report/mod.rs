//! Swift: `SidereaStacking/Report` (SIDEREA-112, ported with SIDEREA-254). The frame report of one stack: the record the run saves next
//! to its result ([`record`]), the model of ready-made texts made from it ([`model`]), and the two files the app writes, the CSV
//! ([`csv`]) and the PDF ([`pdf`]). The record is JSON compatible with the Swift app's `<result>.frames.json`.
//!
//! Deviations from Swift: the texts are English (localization is SIDEREA-252); the report has no HTML (the Swift print layout is
//! replaced by the PDF, and the screen layout is the UI's job, which draws the model); the PDF is made by krilla and not by the
//! hand-written PDF writer of the Swift package.

pub mod csv;
pub mod field;
pub mod model;
mod paper;
pub mod pdf;
mod pdf_layout;
mod pdf_text;
pub mod record;
mod wire;

pub use field::{FrameReportField, FrameReportObject};
pub use model::{FrameReport, ReportLevel};
pub use pdf::{FrameReportPdf, FrameReportPdfError};
pub use record::{FrameReportError, FrameReportRecord, PremadeMasterInfo, RecordSource};
