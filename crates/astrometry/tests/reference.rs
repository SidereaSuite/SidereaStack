//! SIDEREA-245: results of the Swift `SidereaAstrometry` (`astrometry.*` cases of `testdata/reference/small`, written by
//! the Swift reference, tag v0.9.1) that the Rust port must reproduce.

mod common;

use std::sync::Arc;

use common::{bundled, bundled_colors, bundled_constellations};
use serde_json::{Value, json};
use stack_astrometry::label_placer::place_default;
use stack_astrometry::{
    CatalogCoordinate, DetectedStar, LabelMetrics, LabelPosition, OverlayRect, PlateSolveFailure,
    PlateSolver, Shape, SkyOverlay, SkyOverlayOptions, SolveControl, SolveHints, SolveOptions,
    ViewTransform, tycho_temperature_kelvin,
};
use stack_core::SkyCoordinate;
use stack_reference::{Case, ReferenceSet, Tolerance, compare_values};

fn load_case(id: &str) -> Case {
    ReferenceSet::small()
        .expect("the small reference set")
        .case(id)
        .unwrap_or_else(|error| panic!("{error}"))
}

/// Star positions are compared to 1e-12 degrees, not bit for bit: `(cell + offset) * width` comes out one bit apart (about
/// 1.4e-14 degrees) in the Swift and the Rust build; the star counts, magnitudes and colors must be identical.
fn assert_positions_to_the_last_bit(case: &Case, actual: &Value) {
    let expected = case.values.as_ref().expect("a case with values");
    if let Err(error) = compare_values(
        &case.operation,
        actual,
        expected,
        Tolerance {
            abs: 1e-12,
            rel: 0.0,
        },
    ) {
        panic!("{}: {error}", case.id);
    }
}

fn number(value: &Value, key: &str) -> f64 {
    value[key]
        .as_f64()
        .unwrap_or_else(|| panic!("{key} is not a number in {value}"))
}

fn coordinate(case: &Case) -> CatalogCoordinate {
    CatalogCoordinate::new(
        number(&case.parameters, "ra"),
        number(&case.parameters, "dec"),
    )
}

fn star_json(ra: f64, dec: f64, magnitude: f64) -> Value {
    json!([ra, dec, magnitude])
}

fn optional(value: Option<f64>) -> Value {
    value.map_or(Value::Null, |v| json!(v))
}

fn optional_str(value: &Option<String>) -> Value {
    value.as_ref().map_or(Value::Null, |v| json!(v))
}

// MARK: Catalogs

#[test]
fn cone_queries_return_the_same_stars_as_swift() {
    for name in ["orion", "pole", "ra-zero", "south", "wide"] {
        let case = load_case(&format!("astrometry.catalog.cone.{name}"));
        let limit = case.parameters["magnitudeLimit"]
            .as_f64()
            .unwrap_or(f64::INFINITY);
        let mut stars = bundled().stars.stars_in_cone(
            coordinate(&case),
            number(&case.parameters, "radius"),
            limit,
        );
        stars.sort_by(|a, b| {
            a.magnitude
                .total_cmp(&b.magnitude)
                .then(a.ra_degrees.total_cmp(&b.ra_degrees))
                .then(a.dec_degrees.total_cmp(&b.dec_degrees))
        });
        let actual = json!({
            "count": stars.len(),
            "stars": stars.iter().map(|s| star_json(s.ra_degrees, s.dec_degrees, s.magnitude)).collect::<Vec<_>>(),
        });
        assert_positions_to_the_last_bit(&case, &actual);
    }
}

#[test]
fn the_star_catalog_header_matches_swift() {
    let stars = &bundled().stars;
    load_case("astrometry.catalog.info").assert_values(&json!({
        "count": stars.count,
        "checksum": stars.checksum,
        "sourceName": stars.info.source_name,
        "epoch": stars.info.epoch,
        "magnitudeLimit": stars.info.magnitude_limit,
    }));
}

#[test]
fn deep_sky_objects_match_swift() {
    let case = load_case("astrometry.catalog.deepsky");
    let catalog = &bundled().deep_sky;
    let mut objects =
        catalog.objects_in_cone(coordinate(&case), number(&case.parameters, "radius"));
    objects.sort_by(|a, b| a.designation.cmp(&b.designation));
    let list: Vec<Value> = objects
        .iter()
        .map(|o| {
            json!({
                "designation": o.designation,
                "messier": o.messier,
                "type": serde_json::to_value(o.kind).unwrap(),
                "ra": o.ra_degrees,
                "dec": o.dec_degrees,
                "magnitude": optional(o.magnitude),
                "major": optional(o.major_axis_arcmin),
                "minor": optional(o.minor_axis_arcmin),
                "angle": optional(o.position_angle_degrees),
                "constellation": optional_str(&o.constellation),
                "english": optional_str(&o.english_name),
                "german": optional_str(&o.german_name),
            })
        })
        .collect();
    case.assert_values(&json!({ "objectCount": catalog.objects.len(), "objects": list }));
}

#[test]
fn named_stars_match_swift() {
    let case = load_case("astrometry.catalog.namedstars");
    let catalog = &bundled().named_stars;
    let mut stars = catalog.stars_in_cone(coordinate(&case), number(&case.parameters, "radius"));
    stars.sort_by(|a, b| a.name.cmp(&b.name));
    let list: Vec<Value> = stars
        .iter()
        .map(|s| {
            json!({
                "name": s.name,
                "designation": optional_str(&s.designation),
                "constellation": s.constellation,
                "ra": s.ra_degrees,
                "dec": s.dec_degrees,
                "magnitude": s.magnitude,
                "german": optional_str(&s.german_name),
                "de": s.display_name("de"),
                "en": s.display_name("en"),
            })
        })
        .collect();
    case.assert_values(&json!({ "starCount": catalog.stars.len(), "stars": list }));
}

#[test]
fn star_colors_match_swift() {
    let colors = bundled_colors();
    let case = load_case("astrometry.colors.info");
    case.assert_values(&json!({
        "count": colors.count,
        "checksum": colors.checksum,
        "colorName": colors.info.color_name,
        "epoch": colors.info.epoch,
    }));
    for name in ["orion", "ra-zero"] {
        let case = load_case(&format!("astrometry.colors.cone.{name}"));
        let mut stars = colors.stars_in_cone(coordinate(&case), number(&case.parameters, "radius"));
        stars.sort_by(|a, b| {
            a.magnitude
                .total_cmp(&b.magnitude)
                .then(a.ra_degrees.total_cmp(&b.ra_degrees))
                .then(a.dec_degrees.total_cmp(&b.dec_degrees))
        });
        assert_positions_to_the_last_bit(
            &case,
            &json!({
                "count": stars.len(),
                "stars": stars.iter().map(|s| json!([s.ra_degrees, s.dec_degrees, s.magnitude, s.color])).collect::<Vec<_>>(),
            }),
        );
    }
}

#[test]
fn color_temperatures_match_swift() {
    let case = load_case("astrometry.colors.temperature");
    let colors: Vec<f64> = case.parameters["colors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap())
        .collect();
    let kelvin: Vec<Value> = colors
        .iter()
        .map(|c| optional(tycho_temperature_kelvin(*c)))
        .collect();
    case.assert_values(&json!({ "kelvin": kelvin }));
}

#[test]
fn constellations_match_swift() {
    let catalog = bundled_constellations();
    let describe = |found: Option<&stack_astrometry::Constellation>| match found {
        None => json!({ "abbreviation": Value::Null }),
        Some(c) => {
            json!({ "abbreviation": c.abbreviation, "en": c.english_name, "de": c.german_name })
        }
    };
    let case = load_case("astrometry.constellation.lookup");
    let points = case.parameters["points"].as_array().unwrap();
    let found: Vec<Value> = points
        .iter()
        .map(|p| {
            describe(catalog.constellation(SkyCoordinate::new(
                p[0].as_f64().unwrap(),
                p[1].as_f64().unwrap(),
            )))
        })
        .collect();
    case.assert_values(&json!({ "constellations": found }));

    let case = load_case("astrometry.constellation.b1950");
    let jd = number(&case.parameters, "equinoxJulianDay");
    let found: Vec<Value> = case.parameters["points"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            catalog
                .constellation_at_equinox(
                    SkyCoordinate::new(p[0].as_f64().unwrap(), p[1].as_f64().unwrap()),
                    jd,
                )
                .map_or(Value::Null, |c| json!(c.abbreviation))
        })
        .collect();
    case.assert_values(&json!({ "abbreviations": found }));
}

// MARK: Overlay

#[test]
fn overlays_and_label_placement_match_swift() {
    for name in ["orion", "orion-mirrored-de", "andromeda", "pole"] {
        let case = load_case(&format!("astrometry.overlay.{name}"));
        let p = &case.parameters;
        let width = number(p, "width") as usize;
        let height = number(p, "height") as usize;
        let wcs = common::synthetic_wcs(
            SkyCoordinate::new(number(p, "ra"), number(p, "dec")),
            number(p, "scale"),
            number(p, "rotation"),
            p["mirrored"].as_bool().unwrap(),
            width,
            height,
            None,
        );
        let language = p["language"].as_str().unwrap();
        let overlay = SkyOverlay::make(
            &wcs,
            width,
            height,
            &bundled().deep_sky,
            &bundled().named_stars,
            language,
            &SkyOverlayOptions::default(),
        );
        let objects: Vec<Value> = overlay
            .objects
            .iter()
            .map(|o| {
                json!({
                    "id": o.id, "label": o.label, "name": optional_str(&o.name),
                    "shape": if o.shape == Shape::Ellipse { "ellipse" } else { "cross" },
                    "x": o.x, "y": o.y, "semiMajor": o.semi_major, "semiMinor": o.semi_minor, "angle": o.angle,
                    "prominence": o.prominence, "type": serde_json::to_value(o.kind).unwrap(),
                })
            })
            .collect();
        let stars: Vec<Value> = overlay
            .stars
            .iter()
            .map(|s| json!({ "id": s.id, "label": s.label, "x": s.x, "y": s.y, "prominence": s.prominence }))
            .collect();
        let transform = ViewTransform {
            scale: number(p, "viewScale"),
            origin_x: number(p, "originX"),
            origin_y: number(p, "originY"),
        };
        let requests = overlay.label_requests(transform, LabelMetrics::new(7.0, 18.0, 4.0), 4.0);
        let bounds = OverlayRect::new(
            0.0,
            0.0,
            number(p, "boundsWidth"),
            number(p, "boundsHeight"),
        );
        let placed = place_default(&requests, bounds);
        let requests_json: Vec<Value> = requests
            .iter()
            .map(|r| {
                json!({
                    "id": r.id, "anchorX": r.anchor_x, "anchorY": r.anchor_y, "halfWidth": r.marker_half_width,
                    "halfHeight": r.marker_half_height, "width": r.width, "height": r.height, "priority": r.priority,
                })
            })
            .collect();
        let placed_json: Vec<Value> = placed
            .iter()
            .map(|l| {
                let position = match l.position {
                    LabelPosition::Right => "right",
                    LabelPosition::Left => "left",
                    LabelPosition::Above => "above",
                    LabelPosition::Below => "below",
                    LabelPosition::Inside => "inside",
                };
                json!({
                    "id": l.id, "x": l.rect.x, "y": l.rect.y, "width": l.rect.width, "height": l.rect.height,
                    "position": position,
                })
            })
            .collect();
        case.assert_values(&json!({
            "objects": objects, "stars": stars, "requests": requests_json, "placed": placed_json,
        }));
    }
}

// MARK: Plate solving

fn detected_stars(case: &Case) -> Vec<DetectedStar> {
    case.parameters["stars"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| DetectedStar {
            x: s[0].as_f64().unwrap(),
            y: s[1].as_f64().unwrap(),
            flux: s[2].as_f64().unwrap(),
        })
        .collect()
}

fn hints(case: &Case) -> SolveHints {
    let p = &case.parameters;
    SolveHints {
        pointing: p
            .get("pointing")
            .map(|v| SkyCoordinate::new(number(v, "ra"), number(v, "dec"))),
        pointing_radius_degrees: number(p, "pointingRadiusDegrees"),
        pixel_scale_arcsec: p
            .get("pixelScaleArcsec")
            .map(|v| v[0].as_f64().unwrap()..=v[1].as_f64().unwrap()),
    }
}

fn options(case: &Case) -> SolveOptions {
    let p = &case.parameters;
    SolveOptions {
        time_limit: number(p, "timeLimit"),
        blind_fallback: p["blindFallback"].as_bool().unwrap(),
        fit_distortion: p["fitDistortion"].as_bool().unwrap(),
        ..SolveOptions::default()
    }
}

/// How far the Rust solution is from Swift's, in the same terms the solver tests check the truth.
struct Deviation {
    center_arcsec: f64,
    scale_relative: f64,
    rotation_degrees: f64,
}

fn solve_case(
    id: &str,
) -> (
    Case,
    Result<stack_astrometry::PlateSolution, PlateSolveFailure>,
) {
    let case = load_case(id);
    let solver = PlateSolver::new(Arc::clone(&bundled().stars));
    let result = solver.solve(
        &detected_stars(&case),
        number(&case.parameters, "width") as usize,
        number(&case.parameters, "height") as usize,
        &hints(&case),
        &options(&case),
        &SolveControl::default(),
    );
    (case, result)
}

fn compare_solution(case: &Case, solution: &stack_astrometry::PlateSolution) -> Deviation {
    let values = case.values.as_ref().unwrap();
    let width = number(&case.parameters, "width") as usize;
    let height = number(&case.parameters, "height") as usize;
    let swift_center = SkyCoordinate::new(number(values, "centerRa"), number(values, "centerDec"));
    let center = solution.wcs.center(width, height);
    assert_eq!(
        values["mirrored"].as_bool().unwrap(),
        solution.wcs.is_mirrored(),
        "{}",
        case.id
    );
    assert_eq!(
        values["usedHints"].as_bool().unwrap(),
        solution.used_hints,
        "{}",
        case.id
    );
    assert_eq!(
        values["hasSip"].as_bool().unwrap(),
        solution.wcs.sip.is_some(),
        "{}",
        case.id
    );
    Deviation {
        center_arcsec: center.angular_separation(&swift_center) * 3600.0,
        scale_relative: (solution.pixel_scale / number(values, "pixelScale") - 1.0).abs(),
        rotation_degrees: common::angle_difference(
            solution.wcs.rotation_degrees(),
            number(values, "rotation"),
        ),
    }
}

const SOLVED: [&str; 11] = [
    "orion-hinted",
    "orion-mirrored",
    "orion-blind-scale",
    "no-hints",
    "pole",
    "ra-zero",
    "wide-field",
    "one-degree",
    "sip",
    "sip-off",
    "wrong-pointing",
];

#[test]
fn solutions_agree_with_swift_for_the_same_stars() {
    for name in SOLVED {
        let id = format!("astrometry.solve.{name}");
        let (case, result) = solve_case(&id);
        let solution = result.unwrap_or_else(|failure| panic!("{id}: {failure}"));
        let deviation = compare_solution(&case, &solution);
        println!(
            "{id}: centre {:.4} arcsec, scale {:.2e}, rotation {:.5} deg, matched {} vs {}",
            deviation.center_arcsec,
            deviation.scale_relative,
            deviation.rotation_degrees,
            solution.matched_stars,
            case.values.as_ref().unwrap()["matchedStars"]
        );
        // Same algorithm, same stars: measured on all eleven fields the solutions agree to rounding (centre below
        // 1e-4 arcsec, scale 1e-15, rotation 1e-5 deg) and match the same number of stars. The limits leave room for
        // another platform's libm, not for another solution.
        assert!(
            deviation.center_arcsec < 0.001,
            "{id}: centre {} arcsec",
            deviation.center_arcsec
        );
        assert!(
            deviation.scale_relative < 1e-7,
            "{id}: scale {}",
            deviation.scale_relative
        );
        assert!(
            deviation.rotation_degrees < 1e-4,
            "{id}: rotation {}",
            deviation.rotation_degrees
        );
        assert_eq!(
            solution.matched_stars as u64,
            case.values.as_ref().unwrap()["matchedStars"]
                .as_u64()
                .unwrap(),
            "{id}: matched stars"
        );
    }
}

#[test]
fn the_distortion_fit_agrees_with_swift() {
    let (case, result) = solve_case("astrometry.solve.sip");
    let solution = result.unwrap();
    let sip = solution.wcs.sip.as_ref().expect("a distortion fit");
    let values = case.values.as_ref().unwrap();
    for (key, polynomial) in [("sipA", &sip.a), ("sipB", &sip.b)] {
        let swift_terms = values[key]["terms"].as_array().unwrap();
        assert_eq!(swift_terms.len(), polynomial.terms().len(), "{key}");
        for (swift, term) in swift_terms.iter().zip(polynomial.terms()) {
            assert_eq!(
                (
                    swift[0].as_u64().unwrap() as u32,
                    swift[1].as_u64().unwrap() as u32
                ),
                (term.p, term.q)
            );
            let expected = swift[2].as_f64().unwrap();
            assert!(
                (term.coefficient - expected).abs() <= 1e-3 * expected.abs() + 1e-12,
                "{key} u^{}v^{}: {} vs {expected}",
                term.p,
                term.q,
                term.coefficient
            );
        }
    }
    // Swift's residual and Rust's agree.
    let swift_rms = number(values, "rmsArcsec");
    assert!(
        (solution.rms_arcsec - swift_rms).abs() < 0.02 * swift_rms + 0.01,
        "{} vs {swift_rms}",
        solution.rms_arcsec
    );
}

#[test]
fn unsolvable_fields_fail_with_the_same_reason_as_swift() {
    for id in [
        "astrometry.solve.wrong-pointing-no-fallback",
        "astrometry.unsolvable.half-degree",
        "astrometry.unsolvable.noise",
        "astrometry.unsolvable.five-stars",
    ] {
        let (case, result) = solve_case(id);
        let values = case.values.as_ref().unwrap();
        assert!(
            !values["solved"].as_bool().unwrap(),
            "{id} is a failure case"
        );
        let failure = result
            .err()
            .unwrap_or_else(|| panic!("{id} must not solve"));
        assert_eq!(failure.reason(), values["reason"].as_str().unwrap(), "{id}");
        if let PlateSolveFailure::NotEnoughStars { found } = failure {
            assert_eq!(found as u64, values["found"].as_u64().unwrap());
        }
    }
}
