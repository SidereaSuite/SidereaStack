//! Swift: `PlateSolveStoreTests`, `ReferenceSolverTests` and the store-level parts of `ReferenceWorldTests` (SIDEREA-254). The stored
//! plate solutions, the solver around them (with an injected solve function: no sky needed) and the world coordinates a run takes
//! from the stores.
//!
//! The rest of `ReferenceWorldTests` runs the stacking pipeline with `settings.analysis`, which the Rust pipeline does not have yet
//! (the run takes no frame analysis, so a stack has no world coordinates of its own; see the report of SIDEREA-254).

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use common::TempDir;
use stack_astrometry::{DetectedStar, PlateSolution, PlateSolveFailure, SolveHints};
use stack_core::wcs::{Matrix, PixelPoint, Wcs};
use stack_core::{BayerPattern, ImageMetadata, SkyCoordinate};
use stack_stacking::{
    CancellationFlag, FrameAnalysisOutcome, FrameAnalysisStore, FrameMeasurement, FrameMetrics,
    PlateSolveOutcome, PlateSolveStore, ProjectCache, ReferenceSolver, ReferenceWorld, SolveAnswer,
    SolveFailureRecord, SolveRequest, SolveUserHints, SolvedPlate, StackingError, StarMark,
    StoredPlateSolve, TilePlate,
};

fn wcs(ra: f64, crpix: (f64, f64)) -> Wcs {
    Wcs {
        crval: SkyCoordinate { ra, dec: -5.4 },
        crpix: PixelPoint {
            x: crpix.0,
            y: crpix.1,
        },
        cd: Matrix {
            m11: -0.0009,
            m12: 0.0,
            m21: 0.0,
            m22: -0.0009,
        },
        sip: None,
    }
}

fn plate() -> SolvedPlate {
    SolvedPlate {
        wcs: wcs(83.8, (1499.5, 999.5)),
        matched_stars: 61,
        used_stars: 80,
        rms_arcsec: 0.8,
        pixel_scale: 3.24,
        solve_seconds: 2.5,
        used_hints: false,
    }
}

fn mark(x: f64, y: f64) -> StarMark {
    StarMark {
        x,
        y,
        fwhm: 3.0,
        elongation: 1.0,
    }
}

// MARK: - PlateSolveStoreTests

fn marks() -> Vec<StarMark> {
    (0..20)
        .map(|index| mark(f64::from(index) * 10.0 + 0.25, f64::from(index) * 7.0 + 0.5))
        .collect()
}

fn fixture() -> (TempDir, PathBuf, PlateSolveStore) {
    let root = TempDir::new();
    let light = root.join("light.fits");
    fs::write(&light, [0u8; 4]).expect("a light file");
    let store = PlateSolveStore::new(root.join("cache/analysis"));
    (root, light, store)
}

#[test]
fn a_solved_plate_is_read_back_with_its_hints() {
    let (_root, light, store) = fixture();
    let identity = PlateSolveStore::star_identity(&marks());
    let hints = SolveUserHints::new(Some(530.0), Some(3.76));

    store
        .save(
            &PlateSolveOutcome::Solved(plate()),
            &light,
            &identity,
            Some(hints),
        )
        .unwrap();

    assert_eq!(
        store.stored(&light, &identity),
        Some(StoredPlateSolve {
            outcome: PlateSolveOutcome::Solved(plate()),
            user_hints: Some(hints)
        })
    );
}

#[test]
fn a_failure_is_stored_so_it_is_not_retried_on_open() {
    let (_root, light, store) = fixture();
    let identity = PlateSolveStore::star_identity(&marks());
    let failure = SolveFailureRecord::from(PlateSolveFailure::NoMatch { quads_tried: 1234 });

    store
        .save(&PlateSolveOutcome::Failed(failure), &light, &identity, None)
        .unwrap();

    let stored = store.stored(&light, &identity).expect("a stored answer");
    assert_eq!(
        stored.outcome,
        PlateSolveOutcome::Failed(SolveFailureRecord {
            reason: "no-match".to_string(),
            stars: None,
            quads_tried: Some(1234)
        })
    );
    assert_eq!(stored.user_hints, None);
}

#[test]
fn a_changed_file_is_not_reused() {
    let (_root, light, store) = fixture();
    let identity = PlateSolveStore::star_identity(&marks());
    store
        .save(&PlateSolveOutcome::Solved(plate()), &light, &identity, None)
        .unwrap();

    fs::write(&light, [1u8; 10]).unwrap();

    assert_eq!(store.stored(&light, &identity), None);
}

#[test]
fn a_different_star_list_is_not_reused() {
    let (_root, light, store) = fixture();
    store
        .save(
            &PlateSolveOutcome::Solved(plate()),
            &light,
            &PlateSolveStore::star_identity(&marks()),
            None,
        )
        .unwrap();

    let mut moved = marks();
    moved[3].x += 0.5;
    assert_eq!(
        store.stored(&light, &PlateSolveStore::star_identity(&moved)),
        None
    );
    let shorter = &marks()[..19];
    assert_eq!(
        store.stored(&light, &PlateSolveStore::star_identity(shorter)),
        None
    );
    // The same list always gives the same identity.
    assert_eq!(
        PlateSolveStore::star_identity(&marks()),
        PlateSolveStore::star_identity(&marks())
    );
}

#[test]
fn the_identity_of_a_star_list_is_a_fixed_digest() {
    // FNV-1a over the little-endian Int64 of the count and of every x and y times 100: the text the Swift app computes too.
    let identity = PlateSolveStore::star_identity(&marks());
    assert_eq!(identity.len(), 16);
    assert!(identity.chars().all(|c| c.is_ascii_hexdigit()));
    assert_eq!(identity, identity.to_lowercase());
    // The empty list hashes only its count of 0.
    assert_eq!(
        PlateSolveStore::star_identity(&[]),
        format!(
            "{:016x}",
            stack_stacking::FrameAnalysisStore::fnv1a64(&0i64.to_le_bytes())
        )
    );
}

#[test]
fn a_record_of_another_version_is_ignored() {
    let (_root, light, store) = fixture();
    let identity = PlateSolveStore::star_identity(&marks());
    store
        .save(&PlateSolveOutcome::Solved(plate()), &light, &identity, None)
        .unwrap();
    let record = store.folder.join(PlateSolveStore::file_name(&light));
    let text = fs::read_to_string(&record).unwrap();
    let version = format!("\"version\":{}", PlateSolveStore::VERSION);
    assert!(text.contains(&version));
    fs::write(&record, text.replace(&version, "\"version\":0")).unwrap();

    assert_eq!(store.stored(&light, &identity), None);
}

#[test]
fn a_record_that_cannot_be_read_is_ignored() {
    let (_root, light, store) = fixture();
    fs::create_dir_all(&store.folder).unwrap();
    fs::write(
        store.folder.join(PlateSolveStore::file_name(&light)),
        "not json",
    )
    .unwrap();

    assert_eq!(store.stored(&light, "x"), None);
}

#[test]
fn the_record_sits_next_to_the_frame_analysis_and_never_replaces_it() {
    let (_root, light, store) = fixture();
    let analysis = FrameAnalysisStore::new(store.folder.clone());
    let measurement = FrameMeasurement {
        metrics: FrameMetrics {
            stars: 5,
            fwhm: Some(3.0),
            background: 0.1,
            roundness: None,
            signal: None,
        },
        stars: marks(),
    };
    analysis
        .save(
            &FrameAnalysisOutcome::Measured(measurement.clone()),
            &light,
            None,
        )
        .unwrap();

    store
        .save(&PlateSolveOutcome::Solved(plate()), &light, "a", None)
        .unwrap();

    assert_ne!(
        PlateSolveStore::file_name(&light),
        FrameAnalysisStore::file_name(&light)
    );
    assert_eq!(
        analysis.outcome(&light, None),
        Some(FrameAnalysisOutcome::Measured(measurement))
    );
    assert_eq!(
        store.stored(&light, "a").map(|stored| stored.outcome),
        Some(PlateSolveOutcome::Solved(plate()))
    );
}

#[test]
fn clear_cache_keeps_the_solve() {
    let (root, light, store) = fixture();
    let cache = ProjectCache::new(root.join("cache"));
    fs::create_dir_all(&cache.url).unwrap();
    fs::write(cache.url.join("note.txt"), [0u8; 10]).unwrap();
    store
        .save(&PlateSolveOutcome::Solved(plate()), &light, "a", None)
        .unwrap();

    cache.clear_stacking().unwrap();

    assert_eq!(
        store.stored(&light, "a").map(|stored| stored.outcome),
        Some(PlateSolveOutcome::Solved(plate()))
    );
    assert!(!cache.url.join("note.txt").exists());
}

#[test]
fn the_failure_texts_name_the_reason() {
    let record = SolveFailureRecord::from;
    assert_eq!(
        record(PlateSolveFailure::NotEnoughStars { found: 3 }).message(),
        "Not enough stars found (3)"
    );
    assert_eq!(
        record(PlateSolveFailure::NoMatch { quads_tried: 9 }).message(),
        "No match in the catalog — the field may be too small or the stars too few"
    );
    assert_eq!(record(PlateSolveFailure::TimedOut).message(), "Timed out");
    assert_eq!(record(PlateSolveFailure::Cancelled).message(), "Cancelled");
    assert_eq!(
        record(PlateSolveFailure::NoMatch { quads_tried: 9 }).hint(),
        Some("Enter focal length and pixel size to help".to_string())
    );
    assert_eq!(
        record(PlateSolveFailure::NotEnoughStars { found: 3 }).hint(),
        None
    );
    assert_eq!(
        SolveFailureRecord::new("something-new").message(),
        "Not solved"
    );
}

#[test]
fn user_hints_drop_values_that_are_not_positive() {
    assert!(SolveUserHints::new(Some(0.0), Some(-1.0)).is_empty());
    assert_eq!(
        SolveUserHints::new(Some(400.0), None).normalized(),
        Some(SolveUserHints::new(Some(400.0), None))
    );
    assert_eq!(
        SolveUserHints::new(Some(400.0), Some(f64::NAN)).normalized(),
        Some(SolveUserHints::new(Some(400.0), None))
    );
}

/// A record the Swift app wrote (compact, sorted keys, `\/` in the path), with a distortion polynomial, is read as it is.
#[test]
fn a_record_written_by_the_swift_app_is_read() {
    let (_root, light, store) = fixture();
    fs::create_dir_all(&store.folder).unwrap();
    let stamp = stack_stacking::AnalysisStamp::of(&light);
    // JSON-escaped like the encoder does (a Windows path holds backslashes), then the slashes as Swift writes them.
    let path = serde_json::to_string(&stamp.path)
        .unwrap()
        .trim_matches('"')
        .replace('/', "\\/");
    let text = format!(
        "{{\"solved\":{{\"matchedStars\":61,\"pixelScale\":3.24,\"rmsArcsec\":0.8,\"solveSeconds\":2.5,\"usedHints\":true,\"usedStars\":80,\
\"wcs\":{{\"cd\":{{\"m11\":-0.0009,\"m12\":0,\"m21\":0,\"m22\":-0.0009}},\"crpix\":{{\"x\":1499.5,\"y\":999.5}},\
\"crval\":{{\"dec\":-5.4,\"ra\":83.8}},\"sip\":{{\"a\":{{\"order\":2,\"terms\":[{{\"coefficient\":1e-7,\"p\":2,\"q\":0}}]}},\
\"b\":{{\"order\":2,\"terms\":[]}}}}}}}},\"stamp\":{{\"modified\":{},\"path\":\"{}\",\"size\":{}}},\"starIdentity\":\"abc\",\
\"userHints\":{{\"focalLengthMillimeters\":530}},\"version\":1}}",
        stamp.modified, path, stamp.size
    );
    fs::write(store.folder.join(PlateSolveStore::file_name(&light)), text).unwrap();

    let stored = store.stored(&light, "abc").expect("the Swift record");
    assert_eq!(
        stored.user_hints,
        Some(SolveUserHints::new(Some(530.0), None))
    );
    let PlateSolveOutcome::Solved(read) = stored.outcome else {
        panic!("not solved");
    };
    assert!(read.used_hints && read.matched_stars == 61);
    assert_eq!(read.wcs.crpix.x, 1499.5);
    let sip = read.wcs.sip.expect("the distortion");
    assert_eq!(sip.a.order(), 2);
    assert_eq!(sip.a.terms().len(), 1);
    assert!(sip.inverse.is_none());

    // What Rust writes it reads back, and is the form Swift writes: slashes escaped, no spaces.
    store
        .save(&PlateSolveOutcome::Solved(plate()), &light, "abc", None)
        .unwrap();
    let written =
        fs::read_to_string(store.folder.join(PlateSolveStore::file_name(&light))).unwrap();
    assert!(
        written.starts_with("{\"solved\":{\"matchedStars\":61"),
        "{written}"
    );
    assert!(written.contains(&path) && !written.contains(": "));
}

// MARK: - ReferenceSolverTests

type Call = (Vec<DetectedStar>, SolveHints);

/// Counts what the injected solver is asked and answers with a canned result.
struct FakeSolver {
    calls: Mutex<Vec<Call>>,
    result: Mutex<Result<PlateSolution, PlateSolveFailure>>,
}

impl FakeSolver {
    fn new(result: Result<PlateSolution, PlateSolveFailure>) -> Arc<FakeSolver> {
        Arc::new(FakeSolver {
            calls: Mutex::new(Vec::new()),
            result: Mutex::new(result),
        })
    }

    fn calls(&self) -> Vec<Call> {
        self.calls.lock().unwrap().clone()
    }

    fn set(&self, result: Result<PlateSolution, PlateSolveFailure>) {
        *self.result.lock().unwrap() = result;
    }

    fn solver(self: &Arc<FakeSolver>, store: PlateSolveStore) -> ReferenceSolver {
        let fake = Arc::clone(self);
        ReferenceSolver::new(
            store,
            Arc::new(move |stars, _, _, hints, _, progress| {
                fake.calls
                    .lock()
                    .unwrap()
                    .push((stars.to_vec(), hints.clone()));
                progress(0.5);
                fake.result.lock().unwrap().clone()
            }),
        )
    }
}

fn solution() -> PlateSolution {
    PlateSolution {
        wcs: wcs(83.8, (1499.5, 999.5)),
        matched_stars: 61,
        used_stars: 80,
        rms_arcsec: 0.8,
        pixel_scale: 3.24,
        solve_seconds: 2.5,
        used_hints: true,
        quads_tried: 40,
        candidates_checked: 0,
    }
}

fn solver_marks() -> Vec<StarMark> {
    (0..30)
        .map(|index: u32| {
            mark(
                f64::from(index) * 90.0 + 0.25,
                f64::from(index * index % 17) * 100.0 + 0.5,
            )
        })
        .collect()
}

struct SolverFixture {
    root: TempDir,
    light: PathBuf,
    fake: Arc<FakeSolver>,
    solver: ReferenceSolver,
}

fn solver_fixture(result: Result<PlateSolution, PlateSolveFailure>) -> SolverFixture {
    let root = TempDir::new();
    let light = root.join("light.fits");
    fs::write(&light, [0u8; 4]).unwrap();
    let fake = FakeSolver::new(result);
    let solver = fake.solver(PlateSolveStore::new(root.join("cache/analysis")));
    SolverFixture {
        root,
        light,
        fake,
        solver,
    }
}

fn request(light: &Path) -> SolveRequest {
    SolveRequest::new(
        light,
        solver_marks(),
        3000,
        2000,
        ImageMetadata {
            pointing: Some(SkyCoordinate {
                ra: 84.0,
                dec: -5.0,
            }),
            focal_length: Some(500.0),
            pixel_size: Some(3.76),
            ..ImageMetadata::default()
        },
    )
}

fn solve(fixture: &SolverFixture, request: &SolveRequest) -> Result<SolveAnswer, StackingError> {
    fixture
        .solver
        .solve(request, &CancellationFlag::new(), &|_| {})
}

fn hinted(light: &Path, hints: SolveUserHints) -> SolveRequest {
    SolveRequest {
        user_hints: Some(hints),
        ..request(light)
    }
}

fn is_solved(outcome: &PlateSolveOutcome) -> bool {
    matches!(outcome, PlateSolveOutcome::Solved(_))
}

#[test]
fn a_solve_is_stored_and_the_next_ask_is_answered_from_the_store() {
    let fixture = solver_fixture(Ok(solution()));

    let first = solve(&fixture, &request(&fixture.light)).unwrap();
    let second = solve(&fixture, &request(&fixture.light)).unwrap();

    assert_eq!(fixture.fake.calls().len(), 1);
    assert!(!first.from_cache);
    assert!(second.from_cache);
    assert_eq!(second.outcome, first.outcome);
    let PlateSolveOutcome::Solved(plate) = second.outcome else {
        panic!("not solved");
    };
    assert_eq!(plate.wcs, solution().wcs);
    assert_eq!(plate.matched_stars, 61);
}

#[test]
fn the_solver_gets_the_stars_brightest_first_and_the_files_hints() {
    let fixture = solver_fixture(Ok(solution()));
    let marks = solver_marks();

    solve(&fixture, &request(&fixture.light)).unwrap();

    let calls = fixture.fake.calls();
    let (stars, hints) = calls.first().expect("a call");
    assert_eq!(stars.len(), 30);
    assert!(stars[0].x == marks[0].x && stars[0].y == marks[0].y);
    assert!(stars.windows(2).all(|pair| pair[0].flux >= pair[1].flux));
    assert_eq!(
        hints.pointing,
        Some(SkyCoordinate {
            ra: 84.0,
            dec: -5.0
        })
    );
    // 206.265 * 3.76 / 500 = 1.551 "/px, widened by a factor of 2 each way.
    let range = hints.pixel_scale_arcsec.clone().expect("a scale range");
    assert!((range.start() - 1.551 / 2.0).abs() < 0.01);
    assert!((range.end() - 1.551 * 2.0).abs() < 0.02);
}

#[test]
fn the_users_focal_length_and_pixel_size_take_the_files_place() {
    let fixture = solver_fixture(Ok(solution()));

    solve(
        &fixture,
        &hinted(&fixture.light, SolveUserHints::new(Some(1000.0), Some(5.0))),
    )
    .unwrap();

    // 206.265 * 5 / 1000 = 1.031 "/px.
    let calls = fixture.fake.calls();
    let range = calls[0]
        .1
        .pixel_scale_arcsec
        .clone()
        .expect("a scale range");
    assert!((range.start() - 1.031 / 2.0).abs() < 0.01);
    assert!((range.end() - 1.031 * 2.0).abs() < 0.02);
}

#[test]
fn a_failure_is_stored_and_not_tried_again_until_retry() {
    let fixture = solver_fixture(Err(PlateSolveFailure::NoMatch { quads_tried: 77 }));

    let first = solve(&fixture, &request(&fixture.light)).unwrap();
    let second = solve(&fixture, &request(&fixture.light)).unwrap();

    assert_eq!(
        first.outcome,
        PlateSolveOutcome::Failed(SolveFailureRecord {
            reason: "no-match".to_string(),
            stars: None,
            quads_tried: Some(77)
        })
    );
    assert!(second.from_cache && second.outcome == first.outcome);
    assert_eq!(fixture.fake.calls().len(), 1);

    // "Try again" asks the solver once more and overwrites the failure with the answer.
    fixture.fake.set(Ok(solution()));
    let retried = solve(
        &fixture,
        &SolveRequest {
            retry: true,
            ..request(&fixture.light)
        },
    )
    .unwrap();
    assert_eq!(fixture.fake.calls().len(), 2);
    assert!(!retried.from_cache);
    assert!(is_solved(&retried.outcome));
    let afterwards = solve(&fixture, &request(&fixture.light)).unwrap();
    assert!(afterwards.from_cache);
    assert!(is_solved(&afterwards.outcome));
    assert_eq!(fixture.fake.calls().len(), 2);
}

#[test]
fn new_hints_are_a_new_question_and_an_earlier_entry_stays_valid_for_a_request_without_hints() {
    let fixture = solver_fixture(Err(PlateSolveFailure::NoMatch { quads_tried: 1 }));
    solve(&fixture, &request(&fixture.light)).unwrap();
    fixture.fake.set(Ok(solution()));
    let focal_length = SolveUserHints::new(Some(800.0), None);

    let answer = solve(&fixture, &hinted(&fixture.light, focal_length)).unwrap();
    assert!(!answer.from_cache);
    assert_eq!(fixture.fake.calls().len(), 2);

    // The same hints again: stored. No hints: the stored answer, with its hints.
    let same = solve(&fixture, &hinted(&fixture.light, focal_length)).unwrap();
    let none = solve(&fixture, &request(&fixture.light)).unwrap();
    assert!(same.from_cache && none.from_cache);
    assert_eq!(none.user_hints, Some(focal_length));
    assert_eq!(fixture.fake.calls().len(), 2);
}

#[test]
fn a_changed_reference_or_star_list_solves_again() {
    let fixture = solver_fixture(Ok(solution()));
    let other = fixture.root.join("other.fits");
    fs::write(&other, [0u8; 4]).unwrap();
    solve(&fixture, &request(&fixture.light)).unwrap();

    solve(&fixture, &request(&other)).unwrap();
    assert_eq!(fixture.fake.calls().len(), 2);

    let mut fewer = request(&fixture.light);
    fewer.stars.pop();
    solve(&fixture, &fewer).unwrap();
    assert_eq!(fixture.fake.calls().len(), 3);

    // Back to the first reference: still stored.
    let again = solve(&fixture, &request(&other)).unwrap();
    assert!(again.from_cache);
    assert_eq!(fixture.fake.calls().len(), 3);
}

#[test]
fn a_cancelled_solve_stores_nothing() {
    let fixture = solver_fixture(Err(PlateSolveFailure::Cancelled));

    let result = solve(&fixture, &request(&fixture.light));

    assert!(matches!(result, Err(StackingError::Cancelled)));
    let identity = PlateSolveStore::star_identity(&solver_marks());
    assert_eq!(fixture.solver.store.stored(&fixture.light, &identity), None);
    // The next ask solves again.
    fixture.fake.set(Ok(solution()));
    let next = solve(&fixture, &request(&fixture.light)).unwrap();
    assert!(!next.from_cache);
    assert_eq!(fixture.fake.calls().len(), 2);
}

#[test]
fn a_run_that_is_cancelled_before_it_starts_does_not_solve() {
    let fixture = solver_fixture(Ok(solution()));
    let cancel = CancellationFlag::new();
    cancel.cancel();

    let result = fixture
        .solver
        .solve(&request(&fixture.light), &cancel, &|_| {});

    assert!(matches!(result, Err(StackingError::Cancelled)));
    assert!(fixture.fake.calls().is_empty());
}

#[test]
fn too_few_stars_is_an_outcome_with_the_count() {
    let fixture = solver_fixture(Err(PlateSolveFailure::NotEnoughStars { found: 3 }));

    let answer = solve(&fixture, &request(&fixture.light)).unwrap();

    assert_eq!(
        answer.outcome,
        PlateSolveOutcome::Failed(SolveFailureRecord {
            reason: "not-enough-stars".to_string(),
            stars: Some(3),
            quads_tried: None
        })
    );
}

#[test]
fn progress_is_passed_on() {
    let fixture = solver_fixture(Ok(solution()));
    let seen = Mutex::new(Vec::new());

    fixture
        .solver
        .solve(
            &request(&fixture.light),
            &CancellationFlag::new(),
            &|value| {
                seen.lock().unwrap().push(value);
            },
        )
        .unwrap();

    assert_eq!(*seen.lock().unwrap(), vec![0.5]);
}

// MARK: - ReferenceWorldTests (the store-level parts)

struct WorldFixture {
    _root: TempDir,
    light: PathBuf,
    analysis: FrameAnalysisStore,
    solves: PlateSolveStore,
    measurement: FrameMeasurement,
}

/// A light of 96 x 72 pixels whose measurement (stars spread over the frame) is stored; nothing is solved yet.
fn world_fixture(bayer_override: Option<BayerPattern>) -> WorldFixture {
    let root = TempDir::new();
    let light = root.join("light0.fits");
    fs::write(&light, [0u8; 4]).unwrap();
    let folder = root.join("cache/analysis");
    let analysis = FrameAnalysisStore::new(folder.clone());
    let measurement = FrameMeasurement {
        metrics: FrameMetrics {
            stars: 4,
            fwhm: Some(3.0),
            background: 0.12,
            roundness: Some(1.0),
            signal: None,
        },
        stars: vec![
            mark(12.5, 10.25),
            mark(60.0, 20.0),
            mark(80.5, 60.75),
            mark(30.0, 45.0),
        ],
    };
    analysis
        .save(
            &FrameAnalysisOutcome::Measured(measurement.clone()),
            &light,
            bayer_override,
        )
        .unwrap();
    WorldFixture {
        _root: root,
        light,
        analysis,
        solves: PlateSolveStore::new(folder),
        measurement,
    }
}

fn world_plate() -> SolvedPlate {
    SolvedPlate {
        wcs: wcs(80.0, (47.5, 35.5)),
        ..plate()
    }
}

fn stored_world(
    fixture: &WorldFixture,
    bayer_override: Option<BayerPattern>,
    width: usize,
    height: usize,
) -> Option<ReferenceWorld> {
    ReferenceWorld::stored(
        &fixture.light,
        &fixture.analysis,
        &fixture.solves,
        bayer_override,
        width,
        height,
    )
}

fn solve_light(fixture: &WorldFixture) {
    fixture
        .solves
        .save(
            &PlateSolveOutcome::Solved(world_plate()),
            &fixture.light,
            &PlateSolveStore::star_identity(&fixture.measurement.stars),
            None,
        )
        .unwrap();
}

#[test]
fn a_solved_and_measured_frame_gives_its_world_coordinates() {
    let fixture = world_fixture(None);
    solve_light(&fixture);

    let world = stored_world(&fixture, None, 96, 72).expect("a world");

    assert_eq!(world.frame, fixture.light);
    assert_eq!(world.plate, TilePlate::from(&world_plate()));
    // A stack's own coordinates are the plate's.
    assert_eq!(world.wcs, world_plate().wcs);
}

#[test]
fn a_frame_without_a_solve_has_no_world_coordinates() {
    let fixture = world_fixture(None);

    assert_eq!(stored_world(&fixture, None, 96, 72), None);
}

#[test]
fn a_failed_solve_gives_no_world_coordinates() {
    let fixture = world_fixture(None);
    fixture
        .solves
        .save(
            &PlateSolveOutcome::Failed(SolveFailureRecord {
                reason: "no-match".to_string(),
                stars: None,
                quads_tried: Some(120),
            }),
            &fixture.light,
            &PlateSolveStore::star_identity(&fixture.measurement.stars),
            None,
        )
        .unwrap();

    assert_eq!(stored_world(&fixture, None, 96, 72), None);
}

#[test]
fn a_solve_of_a_file_that_changed_since_gives_no_world_coordinates() {
    let fixture = world_fixture(None);
    solve_light(&fixture);
    // The file is touched after the solve: the stamp (path, modification time, size) no longer matches.
    fs::write(&fixture.light, [0u8; 9]).unwrap();

    assert_eq!(stored_world(&fixture, None, 96, 72), None);
}

#[test]
fn a_solve_made_from_another_star_list_gives_no_world_coordinates() {
    let fixture = world_fixture(None);
    fixture
        .solves
        .save(
            &PlateSolveOutcome::Solved(world_plate()),
            &fixture.light,
            &PlateSolveStore::star_identity(&[mark(10.0, 10.0)]),
            None,
        )
        .unwrap();

    assert_eq!(stored_world(&fixture, None, 96, 72), None);
}

#[test]
fn a_measurement_made_with_another_bayer_override_is_not_the_one_that_was_solved() {
    // Solved from the plain measurement; a stack that debayers with an override finds no measurement of its own.
    let fixture = world_fixture(None);
    solve_light(&fixture);

    let plain = stored_world(&fixture, None, 96, 72);
    let overridden = stored_world(&fixture, Some(BayerPattern::Rggb), 96, 72);

    assert_eq!(
        plain.map(|world| world.plate),
        Some(TilePlate::from(&world_plate()))
    );
    assert_eq!(overridden, None);
}

#[test]
fn a_stack_of_another_grid_than_the_solved_stars_live_in_is_left_without_world_coordinates() {
    let fixture = world_fixture(None);
    solve_light(&fixture);
    let farthest = fixture
        .measurement
        .stars
        .iter()
        .map(|star| star.x)
        .fold(0.0, f64::max);
    assert!(farthest > 48.0);

    let same = stored_world(&fixture, None, 96, 72);
    // A grid that is half as wide would not hold the stars the solution was made from: no guess at how it relates.
    let narrower = stored_world(&fixture, None, 48, 72);

    assert!(same.is_some());
    assert_eq!(narrower, None);
}

#[test]
fn a_stored_world_takes_the_plates_wcs_and_residual_and_a_mosaic_may_set_its_own_wcs() {
    let canvas = wcs(81.0, (10.0, 20.0));
    let mut world = ReferenceWorld::new(PathBuf::from("/lights/a.fits"), TilePlate::from(&plate()));
    assert_eq!(world.wcs, plate().wcs);
    assert_eq!(world.plate.wcs, plate().wcs);
    assert_eq!(world.plate.rms_arcsec, 0.8);
    assert_eq!(world.frame, PathBuf::from("/lights/a.fits"));
    world.wcs = canvas.clone();
    assert_eq!(world.wcs, canvas);
    assert_eq!(world.plate.wcs, plate().wcs);
}
