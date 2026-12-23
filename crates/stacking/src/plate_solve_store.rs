//! Swift: `PlateSolveStore.swift` (SIDEREA-254). The plate solutions of a project's images, one JSON file per image next to the frame
//! analyses in `<project>/cache/analysis/` (named `solve-<hash>.json`, so it never meets a `FrameAnalysisStore` file). Like those, a
//! record is valid only while the image is as it was (path, modification time, size), `VERSION` is the same and the star list it was
//! solved from is the same (`star_identity`: a different measurement, say with another Bayer override, finds different stars);
//! anything else reads as "not solved", so a re-saved image is solved again and opening a project never solves one that is still as
//! it was. Failures are stored too, so an image that cannot be solved is not tried on every open; a deliberate retry overwrites the
//! record. A cancelled solve is never stored.
//!
//! The hints that influenced a record are part of it (`user_hints`; what the file itself offers follows from the stamp), so a retry
//! with other hints is a different question than the stored answer.
//!
//! The files are the Swift app's own: the key names are those of Swift's synthesized `Codable`, the world coordinates are written the
//! way `WCS` encodes (`crval`, `crpix`, `cd` and the optional `sip`). The failure texts are English only (SIDEREA-252).

use crate::l10n::{tr, trf};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use stack_astrometry::{PlateSolution, PlateSolveFailure};
use stack_core::SkyCoordinate;
use stack_core::wcs::{Matrix, PixelPoint, Polynomial, Sip, SipInverse, Term, Wcs};

use crate::frame_analysis::StarMark;
use crate::frame_analysis_store::{AnalysisStamp, FrameAnalysisStore};
use crate::swift_json::{SwiftJsonStyle, to_swift_json};

/// What the user told the solver about one image when the solve did not find it by itself (Analyze step, "Try again with hints").
/// Both are the sensor's values: the pixel size is the camera's, without binning (the file's binning is applied on top, as for the
/// file's own values).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct SolveUserHints {
    #[serde(
        default,
        rename = "focalLengthMillimeters",
        skip_serializing_if = "Option::is_none"
    )]
    pub focal_length_millimeters: Option<f64>,
    #[serde(
        default,
        rename = "pixelSizeMicrons",
        skip_serializing_if = "Option::is_none"
    )]
    pub pixel_size_microns: Option<f64>,
}

impl SolveUserHints {
    pub fn new(
        focal_length_millimeters: Option<f64>,
        pixel_size_microns: Option<f64>,
    ) -> SolveUserHints {
        SolveUserHints {
            focal_length_millimeters,
            pixel_size_microns,
        }
    }

    /// Whether neither value is given (or both are unusable, not above 0).
    pub fn is_empty(&self) -> bool {
        self.normalized().is_none()
    }

    /// The hints without the values that are not above 0 (and not finite); `None` when nothing is left.
    pub fn normalized(&self) -> Option<SolveUserHints> {
        let usable =
            |value: Option<f64>| value.filter(|number| *number > 0.0 && number.is_finite());
        let result = SolveUserHints {
            focal_length_millimeters: usable(self.focal_length_millimeters),
            pixel_size_microns: usable(self.pixel_size_microns),
        };
        (result.focal_length_millimeters.is_some() || result.pixel_size_microns.is_some())
            .then_some(result)
    }
}

/// A plate solution as it is kept: the world coordinates and how good the fit was.
#[derive(Debug, Clone, PartialEq)]
pub struct SolvedPlate {
    pub wcs: Wcs,
    pub matched_stars: usize,
    pub used_stars: usize,
    pub rms_arcsec: f64,
    /// Arcseconds per pixel.
    pub pixel_scale: f64,
    pub solve_seconds: f64,
    /// Whether the hinted search found it (the file's pointing and scale, or the user's), not the blind one.
    pub used_hints: bool,
}

impl From<&PlateSolution> for SolvedPlate {
    fn from(solution: &PlateSolution) -> SolvedPlate {
        SolvedPlate {
            wcs: solution.wcs.clone(),
            matched_stars: solution.matched_stars,
            used_stars: solution.used_stars,
            rms_arcsec: solution.rms_arcsec,
            pixel_scale: solution.pixel_scale,
            solve_seconds: solution.solve_seconds,
            used_hints: solution.used_hints,
        }
    }
}

// MARK: - The JSON of a plate: Swift's synthesized `Codable` of `SolvedPlate` and `WCS`

#[derive(Serialize, Deserialize)]
struct SkyRecord {
    ra: f64,
    dec: f64,
}

#[derive(Serialize, Deserialize)]
struct PointRecord {
    x: f64,
    y: f64,
}

#[derive(Serialize, Deserialize)]
struct MatrixRecord {
    m11: f64,
    m12: f64,
    m21: f64,
    m22: f64,
}

#[derive(Serialize, Deserialize)]
struct TermRecord {
    p: u32,
    q: u32,
    coefficient: f64,
}

#[derive(Serialize, Deserialize)]
struct PolynomialRecord {
    order: u32,
    terms: Vec<TermRecord>,
}

impl From<&Polynomial> for PolynomialRecord {
    fn from(polynomial: &Polynomial) -> PolynomialRecord {
        PolynomialRecord {
            order: polynomial.order(),
            terms: polynomial
                .terms()
                .iter()
                .map(|term| TermRecord {
                    p: term.p,
                    q: term.q,
                    coefficient: term.coefficient,
                })
                .collect(),
        }
    }
}

impl From<PolynomialRecord> for Polynomial {
    fn from(record: PolynomialRecord) -> Polynomial {
        Polynomial::new(
            record.order,
            record
                .terms
                .into_iter()
                .map(|term| Term {
                    p: term.p,
                    q: term.q,
                    coefficient: term.coefficient,
                })
                .collect(),
        )
    }
}

#[derive(Serialize, Deserialize)]
struct SipInverseRecord {
    ap: PolynomialRecord,
    bp: PolynomialRecord,
}

#[derive(Serialize, Deserialize)]
struct SipRecord {
    a: PolynomialRecord,
    b: PolynomialRecord,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    inverse: Option<SipInverseRecord>,
}

#[derive(Serialize, Deserialize)]
struct WcsRecord {
    crval: SkyRecord,
    crpix: PointRecord,
    cd: MatrixRecord,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sip: Option<SipRecord>,
}

impl From<&Wcs> for WcsRecord {
    fn from(wcs: &Wcs) -> WcsRecord {
        WcsRecord {
            crval: SkyRecord {
                ra: wcs.crval.ra,
                dec: wcs.crval.dec,
            },
            crpix: PointRecord {
                x: wcs.crpix.x,
                y: wcs.crpix.y,
            },
            cd: MatrixRecord {
                m11: wcs.cd.m11,
                m12: wcs.cd.m12,
                m21: wcs.cd.m21,
                m22: wcs.cd.m22,
            },
            sip: wcs.sip.as_ref().map(|sip| SipRecord {
                a: PolynomialRecord::from(&sip.a),
                b: PolynomialRecord::from(&sip.b),
                inverse: sip.inverse.as_ref().map(|inverse| SipInverseRecord {
                    ap: PolynomialRecord::from(&inverse.ap),
                    bp: PolynomialRecord::from(&inverse.bp),
                }),
            }),
        }
    }
}

impl From<WcsRecord> for Wcs {
    fn from(record: WcsRecord) -> Wcs {
        Wcs {
            // Decoded as stored: Swift's `Codable` does not run the normalizing initializer either.
            crval: SkyCoordinate {
                ra: record.crval.ra,
                dec: record.crval.dec,
            },
            crpix: PixelPoint {
                x: record.crpix.x,
                y: record.crpix.y,
            },
            cd: Matrix {
                m11: record.cd.m11,
                m12: record.cd.m12,
                m21: record.cd.m21,
                m22: record.cd.m22,
            },
            sip: record.sip.map(|sip| Sip {
                a: sip.a.into(),
                b: sip.b.into(),
                inverse: sip.inverse.map(|inverse| SipInverse {
                    ap: inverse.ap.into(),
                    bp: inverse.bp.into(),
                }),
            }),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct PlateRecord {
    wcs: WcsRecord,
    #[serde(rename = "matchedStars")]
    matched_stars: usize,
    #[serde(rename = "usedStars")]
    used_stars: usize,
    #[serde(rename = "rmsArcsec")]
    rms_arcsec: f64,
    #[serde(rename = "pixelScale")]
    pixel_scale: f64,
    #[serde(rename = "solveSeconds")]
    solve_seconds: f64,
    #[serde(rename = "usedHints")]
    used_hints: bool,
}

impl From<&SolvedPlate> for PlateRecord {
    fn from(plate: &SolvedPlate) -> PlateRecord {
        PlateRecord {
            wcs: WcsRecord::from(&plate.wcs),
            matched_stars: plate.matched_stars,
            used_stars: plate.used_stars,
            rms_arcsec: plate.rms_arcsec,
            pixel_scale: plate.pixel_scale,
            solve_seconds: plate.solve_seconds,
            used_hints: plate.used_hints,
        }
    }
}

impl From<PlateRecord> for SolvedPlate {
    fn from(record: PlateRecord) -> SolvedPlate {
        SolvedPlate {
            wcs: record.wcs.into(),
            matched_stars: record.matched_stars,
            used_stars: record.used_stars,
            rms_arcsec: record.rms_arcsec,
            pixel_scale: record.pixel_scale,
            solve_seconds: record.solve_seconds,
            used_hints: record.used_hints,
        }
    }
}

// MARK: - Failures and outcomes

/// Why an image was not solved, in the form it is kept: the solver's stable reason code and the numbers that went with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SolveFailureRecord {
    pub reason: String,
    /// How many stars there were (`not-enough-stars`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stars: Option<usize>,
    /// How many star patterns were looked up (`no-match`).
    #[serde(
        default,
        rename = "quadsTried",
        skip_serializing_if = "Option::is_none"
    )]
    pub quads_tried: Option<usize>,
}

impl SolveFailureRecord {
    pub fn new(reason: &str) -> SolveFailureRecord {
        SolveFailureRecord {
            reason: reason.to_string(),
            stars: None,
            quads_tried: None,
        }
    }

    /// The reason in plain words: "Not enough stars found (3)", "No match in the catalog — …", "Timed out", "Cancelled".
    pub fn message(&self) -> String {
        match self.reason.as_str() {
            "not-enough-stars" => trf("Not enough stars found (%lld)", &[&self.stars.unwrap_or(0)]),
            "no-match" => {
                tr("No match in the catalog — the field may be too small or the stars too few")
            }
            "timed-out" => tr("Timed out"),
            "cancelled" => tr("Cancelled"),
            _ => tr("Not solved"),
        }
    }

    /// What may help, for the reasons where more information could: `None` for too few stars (a hint does not make stars) and for a
    /// cancel.
    pub fn hint(&self) -> Option<String> {
        match self.reason.as_str() {
            "no-match" | "timed-out" => Some(tr("Enter focal length and pixel size to help")),
            _ => None,
        }
    }
}

impl From<PlateSolveFailure> for SolveFailureRecord {
    fn from(failure: PlateSolveFailure) -> SolveFailureRecord {
        let mut record = SolveFailureRecord::new(failure.reason());
        match failure {
            PlateSolveFailure::NotEnoughStars { found } => record.stars = Some(found),
            PlateSolveFailure::NoMatch { quads_tried } => record.quads_tried = Some(quads_tried),
            PlateSolveFailure::TimedOut | PlateSolveFailure::Cancelled => {}
        }
        record
    }
}

/// How a solve of one image ended.
#[derive(Debug, Clone, PartialEq)]
pub enum PlateSolveOutcome {
    Solved(SolvedPlate),
    Failed(SolveFailureRecord),
}

/// A stored solve with the hints it was made with.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredPlateSolve {
    pub outcome: PlateSolveOutcome,
    /// What the user entered for this solve; `None` for the file's own values.
    pub user_hints: Option<SolveUserHints>,
}

#[derive(Serialize, Deserialize)]
struct Record {
    version: i64,
    stamp: AnalysisStamp,
    #[serde(rename = "starIdentity")]
    star_identity: String,
    #[serde(default, rename = "userHints", skip_serializing_if = "Option::is_none")]
    user_hints: Option<SolveUserHints>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    solved: Option<PlateRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    failure: Option<SolveFailureRecord>,
}

// MARK: - The store

/// The stored plate solutions of a project's images (Swift: `PlateSolveStore`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlateSolveStore {
    pub folder: PathBuf,
}

impl PlateSolveStore {
    /// Bumped when the solver or the record's meaning changes in a way that makes an old answer wrong.
    pub const VERSION: i64 = 1;

    pub fn new(folder: impl Into<PathBuf>) -> PlateSolveStore {
        PlateSolveStore {
            folder: folder.into(),
        }
    }

    pub fn file_name(path: &Path) -> String {
        format!("solve-{}", FrameAnalysisStore::file_name(path))
    }

    /// A short fixed digest of a star list: positions to a hundredth of a pixel, in order. The same list gives the same text on every
    /// run and platform.
    pub fn star_identity(stars: &[StarMark]) -> String {
        let mut bytes: Vec<u8> = Vec::with_capacity(8 + stars.len() * 16);
        bytes.extend_from_slice(&(stars.len() as i64).to_le_bytes());
        for star in stars {
            bytes.extend_from_slice(&((star.x * 100.0).round() as i64).to_le_bytes());
            bytes.extend_from_slice(&((star.y * 100.0).round() as i64).to_le_bytes());
        }
        format!("{:016x}", FrameAnalysisStore::fnv1a64(&bytes))
    }

    fn record_file(&self, path: &Path) -> PathBuf {
        self.folder.join(Self::file_name(path))
    }

    /// The stored answer for `path` solved from the stars with `star_identity`, or `None` when there is none, it is of another
    /// version or another star list, the file is gone or has changed since, or the record cannot be read.
    pub fn stored(&self, path: &Path, star_identity: &str) -> Option<StoredPlateSolve> {
        let data = std::fs::read(self.record_file(path)).ok()?;
        let record: Record = serde_json::from_slice(&data).ok()?;
        if record.version != Self::VERSION
            || record.star_identity != star_identity
            || record.stamp.size < 0
            || !record.stamp.matches(&AnalysisStamp::of(path))
        {
            return None;
        }
        let outcome = if let Some(solved) = record.solved {
            PlateSolveOutcome::Solved(solved.into())
        } else {
            PlateSolveOutcome::Failed(record.failure?)
        };
        Some(StoredPlateSolve {
            outcome,
            user_hints: record.user_hints,
        })
    }

    /// Stores `outcome` under the image's current stamp, replacing an earlier record atomically.
    pub fn save(
        &self,
        outcome: &PlateSolveOutcome,
        path: &Path,
        star_identity: &str,
        user_hints: Option<SolveUserHints>,
    ) -> io::Result<()> {
        self.save_with_stamp(
            outcome,
            path,
            &AnalysisStamp::of(path),
            star_identity,
            user_hints,
        )
    }

    /// Stores `outcome` under `stamp`, the image's stamp from *before* it was solved: an image that changed meanwhile then no longer
    /// matches.
    pub fn save_with_stamp(
        &self,
        outcome: &PlateSolveOutcome,
        path: &Path,
        stamp: &AnalysisStamp,
        star_identity: &str,
        user_hints: Option<SolveUserHints>,
    ) -> io::Result<()> {
        let mut record = Record {
            version: Self::VERSION,
            stamp: stamp.clone(),
            star_identity: star_identity.to_string(),
            user_hints: user_hints.and_then(|hints| hints.normalized()),
            solved: None,
            failure: None,
        };
        match outcome {
            PlateSolveOutcome::Solved(plate) => record.solved = Some(PlateRecord::from(plate)),
            PlateSolveOutcome::Failed(failure) => record.failure = Some(failure.clone()),
        }
        let value = serde_json::to_value(&record)?;
        let text = to_swift_json(&value, SwiftJsonStyle::COMPACT);
        std::fs::create_dir_all(&self.folder)?;
        let target = self.record_file(path);
        let mut temporary = target.clone();
        // A name of its own, so two saves of the same image never write the same temporary file.
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        temporary.set_extension(format!(
            "json.{}.{}.tmp",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::write(&temporary, text)?;
        std::fs::rename(&temporary, &target).inspect_err(|_| {
            let _ = std::fs::remove_file(&temporary);
        })
    }
}
