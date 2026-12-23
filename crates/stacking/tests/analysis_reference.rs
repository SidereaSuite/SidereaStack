//! Swift cross-check of the frame analysis and its stores (SIDEREA-254): the cases `stacking.analysis.*` of the committed reference
//! set (`AnalysisCases.swift`, written by the Swift reference, tag v0.9.1).

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use common::TempDir;
use serde_json::{Value, json};
use stack_astrometry::PlateSolveFailure;
use stack_core::wcs::{Matrix, PixelPoint, Polynomial, Sip, SipInverse, Term, Wcs};
use stack_core::{BayerPattern, ImageBuffer, SkyCoordinate};
use stack_reference::{Case, ReferenceSet};
use stack_stacking::{
    FrameAnalysis, FrameAnalysisOutcome, FrameAnalysisStore, FrameMeasurement, FrameMetrics,
    PlateSolveOutcome, PlateSolveStore, SolveFailureRecord, SolveUserHints, SolvedPlate, StarMark,
};

fn case(id: &str) -> Case {
    ReferenceSet::small()
        .expect("small reference set")
        .case(id)
        .unwrap_or_else(|error| panic!("{error}"))
}

fn image(case: &Case, name: &str) -> ImageBuffer {
    let input = case.input(name);
    ImageBuffer::new(
        input.width,
        input.height,
        input.channels,
        input.data.clone(),
    )
    .expect("a valid image")
}

// MARK: - Measuring

#[test]
fn the_measurement_of_a_light_matches_swift() {
    let case = case("stacking.analysis.measure");
    let mut measures = Vec::new();
    for expected in case.values.as_ref().unwrap()["measures"]
        .as_array()
        .unwrap()
    {
        let frame = image(&case, expected["input"].as_str().unwrap());
        let bayer = expected["bayer"]
            .as_str()
            .map(|text| BayerPattern::from_fits_value(text).expect("a pattern"));
        let measurement = FrameAnalysis::measure(&frame, bayer);
        let metrics = measurement.metrics;
        measures.push(json!({
            "name": expected["name"],
            "input": expected["input"],
            "bayer": expected["bayer"],
            "stars": metrics.stars,
            "fwhm": metrics.fwhm,
            "background": metrics.background,
            "roundness": metrics.roundness,
            "signal": metrics.signal,
            "marks": measurement.stars.iter().take(12).map(|mark| json!({
                "x": mark.x, "y": mark.y, "fwhm": f64::from(mark.fwhm), "elongation": f64::from(mark.elongation),
            })).collect::<Vec<_>>(),
        }));
    }
    case.assert_values(&json!({ "measures": measures }));
}

// MARK: - The stores

fn wcs(with_sip: bool) -> Wcs {
    let mut wcs = Wcs {
        crval: SkyCoordinate::new(83.82208, -5.39111),
        crpix: PixelPoint {
            x: 1500.5,
            y: 1000.25,
        },
        cd: Matrix {
            m11: -0.000288,
            m12: 0.0000121,
            m21: 0.0000119,
            m22: 0.000287,
        },
        sip: None,
    };
    if with_sip {
        let term = |p, q, coefficient| Term { p, q, coefficient };
        wcs.sip = Some(Sip {
            a: Polynomial::new(2, vec![term(2, 0, 1.5e-7), term(1, 1, -2.25e-8)]),
            b: Polynomial::new(2, vec![term(0, 2, 3e-7)]),
            inverse: Some(SipInverse {
                ap: Polynomial::new(2, vec![term(2, 0, -1.5e-7)]),
                bp: Polynomial::new(2, vec![term(0, 2, -3e-7)]),
            }),
        });
    }
    wcs
}

fn texts(folder: &Path) -> BTreeMap<String, String> {
    std::fs::read_dir(folder)
        .expect("a store folder")
        .flatten()
        .map(|entry| {
            (
                entry.file_name().to_string_lossy().into_owned(),
                std::fs::read_to_string(entry.path()).expect("a record"),
            )
        })
        .collect()
}

fn mark(x: f64, y: f64, fwhm: f32, elongation: f32) -> StarMark {
    StarMark {
        x,
        y,
        fwhm,
        elongation,
    }
}

#[test]
fn the_records_of_the_stores_are_the_same_text_as_swift_writes() {
    let case = case("stacking.analysis.stores");
    let folder = case.parameters["frameFolder"].as_str().unwrap().to_string();
    // Foundation hands the path of a file URL back decomposed (NFD): the path of the frame whose name has accents is given the same
    // way here, as the file system of a Mac gives it. The hash is made of the bytes.
    let url = |name: &str| PathBuf::from(format!("{folder}/{name}"));
    let accented = "sub folder/u\u{308}ni\u{308}.fit";
    let root = TempDir::new();
    let frames = FrameAnalysisStore::new(root.join("frames"));
    let solves = PlateSolveStore::new(root.join("solves"));

    let marks = vec![mark(10.25, 20.5, 2.1, 1.05), mark(300.0, 4.125, 3.2, 1.3)];
    let mut metrics = FrameMetrics::new(120, Some(2.4), 0.0825);
    metrics.roundness = Some(1.12);
    metrics.signal = Some(18_250.5);
    let measured =
        |metrics, stars| FrameAnalysisOutcome::Measured(FrameMeasurement { metrics, stars });
    frames
        .save(
            &measured(metrics, marks.clone()),
            &url("light-1.fits"),
            None,
        )
        .unwrap();
    frames
        .save(
            &measured(FrameMetrics::new(0, None, 0.5), Vec::new()),
            &url("light-2.fits"),
            Some(BayerPattern::Rggb),
        )
        .unwrap();
    frames
        .save(
            &FrameAnalysisOutcome::Failed("Cannot read the file: unsupported format".to_string()),
            &url("light-3.fits"),
            None,
        )
        .unwrap();
    frames
        .save(
            &FrameAnalysisOutcome::Failed("Ünï / “quoted”".to_string()),
            &url(accented),
            None,
        )
        .unwrap();

    let identity = PlateSolveStore::star_identity(&marks);
    let plate = |with_sip, matched, used, rms, scale, seconds, hints| SolvedPlate {
        wcs: wcs(with_sip),
        matched_stars: matched,
        used_stars: used,
        rms_arcsec: rms,
        pixel_scale: scale,
        solve_seconds: seconds,
        used_hints: hints,
    };
    let failure = |failure| PlateSolveOutcome::Failed(SolveFailureRecord::from(failure));
    solves
        .save(
            &PlateSolveOutcome::Solved(plate(true, 42, 57, 0.8125, 1.04, 0.75, true)),
            &url("light-1.fits"),
            &identity,
            None,
        )
        .unwrap();
    solves
        .save(
            &PlateSolveOutcome::Solved(plate(false, 20, 20, 1.5, 2.0, 12.0, false)),
            &url("light-2.fits"),
            "0000000000000001",
            Some(SolveUserHints::new(Some(530.0), Some(3.76))),
        )
        .unwrap();
    solves
        .save(
            &failure(PlateSolveFailure::NotEnoughStars { found: 3 }),
            &url("light-3.fits"),
            &identity,
            None,
        )
        .unwrap();
    solves
        .save(
            &failure(PlateSolveFailure::NoMatch { quads_tried: 1234 }),
            &url(accented),
            &identity,
            Some(SolveUserHints::new(Some(0.0), Some(5.0))),
        )
        .unwrap();
    solves
        .save(
            &failure(PlateSolveFailure::TimedOut),
            &url("late.fits"),
            &identity,
            None,
        )
        .unwrap();

    let expected = case.values.as_ref().unwrap();
    for (key, folder) in [
        ("frameFiles", &frames.folder),
        ("solveFiles", &solves.folder),
    ] {
        let actual = texts(folder);
        let wanted: BTreeMap<String, String> = expected[key]
            .as_object()
            .unwrap()
            .iter()
            .map(|(name, text)| (name.clone(), text.as_str().unwrap().to_string()))
            .collect();
        assert_eq!(
            actual.keys().collect::<Vec<_>>(),
            wanted.keys().collect::<Vec<_>>(),
            "{key}: the file names"
        );
        for (name, text) in &wanted {
            assert_eq!(&actual[name], text, "{key}: {name}");
        }
    }

    for entry in expected["identities"].as_array().unwrap() {
        let stars: Vec<StarMark> = entry["stars"]
            .as_array()
            .unwrap()
            .iter()
            .map(|pair| {
                mark(
                    pair[0].as_f64().unwrap(),
                    pair[1].as_f64().unwrap(),
                    2.0,
                    1.0,
                )
            })
            .collect();
        assert_eq!(
            Value::String(PlateSolveStore::star_identity(&stars)),
            entry["identity"],
            "{stars:?}"
        );
    }
}
