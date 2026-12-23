//! Swift: SkyOverlayTests and LabelPlacerTests.

mod common;

use common::{Random, synthetic_wcs};
use stack_astrometry::label_placer::{place, place_default};
use stack_astrometry::{
    CatalogSourceInfo, DeepSkyCatalog, DeepSkyObject, DeepSkyType, LabelMetrics, LabelPosition,
    LabelRequest, NamedStar, NamedStarCatalog, OverlayRect, Shape, SkyOverlay, SkyOverlayOptions,
    ViewTransform,
};
use stack_core::SkyCoordinate;
use stack_core::wcs::Wcs;

const WIDTH: usize = 3000;
const HEIGHT: usize = 2000;

fn center() -> SkyCoordinate {
    SkyCoordinate::new(83.8, -5.4)
}

fn info() -> CatalogSourceInfo {
    CatalogSourceInfo {
        citation: String::new(),
        license: String::new(),
        source_name: "test".to_string(),
        source_url: String::new(),
    }
}

fn wcs(rotation: f64, mirrored: bool) -> Wcs {
    synthetic_wcs(center(), 3.24, rotation, mirrored, WIDTH, HEIGHT, None)
}

struct Spec {
    designation: &'static str,
    at: SkyCoordinate,
    major: Option<f64>,
    minor: Option<f64>,
    angle: Option<f64>,
    magnitude: Option<f64>,
    messier: Option<u32>,
    english: Option<&'static str>,
    german: Option<&'static str>,
}

impl Default for Spec {
    fn default() -> Spec {
        Spec {
            designation: "NGC 1",
            at: center(),
            major: Some(30.0),
            minor: Some(20.0),
            angle: Some(0.0),
            magnitude: Some(8.0),
            messier: None,
            english: None,
            german: None,
        }
    }
}

fn object(spec: Spec) -> DeepSkyObject {
    let mut object = DeepSkyObject::new(
        spec.designation,
        DeepSkyType::EmissionNebula,
        spec.at.ra,
        spec.at.dec,
    );
    object.messier = spec.messier;
    object.magnitude = spec.magnitude;
    object.major_axis_arcmin = spec.major;
    object.minor_axis_arcmin = spec.minor;
    object.position_angle_degrees = spec.angle;
    object.english_name = spec.english.map(String::from);
    object.german_name = spec.german.map(String::from);
    object
}

fn overlay_with(
    objects: Vec<DeepSkyObject>,
    stars: Vec<NamedStar>,
    wcs: &Wcs,
    language: &str,
    options: &SkyOverlayOptions,
) -> SkyOverlay {
    SkyOverlay::make(
        wcs,
        WIDTH,
        HEIGHT,
        &DeepSkyCatalog::new(objects, info()),
        &NamedStarCatalog::new(stars, info()),
        language,
        options,
    )
}

fn overlay(objects: Vec<DeepSkyObject>) -> SkyOverlay {
    overlay_with(
        objects,
        vec![],
        &wcs(0.0, false),
        "en",
        &SkyOverlayOptions::default(),
    )
}

/// The sky position `north` and `east` arcminutes of the field centre.
fn offset(north: f64, east: f64) -> SkyCoordinate {
    SkyCoordinate::new(
        center().ra + east / 60.0 / center().dec.to_radians().cos(),
        center().dec + north / 60.0,
    )
}

fn named_star(
    name: &str,
    designation: Option<&str>,
    constellation: &str,
    ra: f64,
    dec: f64,
    magnitude: f64,
) -> NamedStar {
    NamedStar {
        catalog_id: None,
        constellation: constellation.to_string(),
        dec_degrees: dec,
        designation: designation.map(String::from),
        german_name: None,
        hipparcos: None,
        magnitude,
        name: name.to_string(),
        ra_degrees: ra,
    }
}

// MARK: Ellipses

#[test]
fn an_ellipse_has_the_catalog_size_in_pixels_and_north_is_up() {
    // 30' x 20' at 3.24 "/px: half axes of 30 * 30 / 3.24 = 277.8 and 185.2 pixels.
    let result = overlay(vec![object(Spec::default())]).objects.remove(0);
    assert_eq!(result.shape, Shape::Ellipse);
    assert!((result.semi_major - 277.78).abs() < 0.1);
    assert!((result.semi_minor - 185.19).abs() < 0.1);
    // The object is at the image centre.
    assert!((result.x - 1499.5).abs() < 0.5 && (result.y - 999.5).abs() < 0.5);
    // Position angle 0 (north): the major axis runs up and down.
    assert!((result.half_extent_y() - result.semi_major).abs() < 0.5);
    assert!((result.half_extent_x() - result.semi_minor).abs() < 0.5);
    assert!((result.angle.abs() - std::f64::consts::FRAC_PI_2).abs() < 0.01);
}

#[test]
fn position_angle_runs_from_north_through_east_and_east_is_left() {
    // Position angle 45: towards the north-east, which is up and to the left in a normal picture.
    let result = overlay(vec![object(Spec {
        angle: Some(45.0),
        ..Spec::default()
    })])
    .objects
    .remove(0);
    assert!((result.angle - (-1.0_f64).atan2(-1.0)).abs() < 0.02);
    // Position angle 90 (east): the major axis lies horizontally.
    let east = overlay(vec![object(Spec {
        angle: Some(90.0),
        ..Spec::default()
    })])
    .objects
    .remove(0);
    assert!((east.half_extent_x() - east.semi_major).abs() < 0.5);
    assert!((east.half_extent_y() - east.semi_minor).abs() < 0.5);
}

#[test]
fn a_mirrored_image_mirrors_the_position_angle() {
    // North is still up but east is on the right: north-east is up and to the right.
    let result = overlay_with(
        vec![object(Spec {
            angle: Some(45.0),
            ..Spec::default()
        })],
        vec![],
        &wcs(0.0, true),
        "en",
        &SkyOverlayOptions::default(),
    )
    .objects
    .remove(0);
    assert!((result.angle - (-1.0_f64).atan2(1.0)).abs() < 0.02);
}

#[test]
fn a_rotated_image_turns_the_major_axis_with_it() {
    // North is turned 30 degrees counterclockwise from up: up-left (-sin 30, -cos 30). Position angle 0 follows north.
    let result = overlay_with(
        vec![object(Spec {
            angle: Some(0.0),
            ..Spec::default()
        })],
        vec![],
        &wcs(30.0, false),
        "en",
        &SkyOverlayOptions::default(),
    )
    .objects
    .remove(0);
    let expected = (-(30.0_f64.to_radians()).cos()).atan2(-(30.0_f64.to_radians()).sin());
    assert!((result.angle - expected).abs() < 0.02);
}

#[test]
fn without_a_position_angle_an_oval_object_is_drawn_as_a_circle_of_the_mean_axis() {
    let result = overlay(vec![object(Spec {
        major: Some(30.0),
        minor: Some(10.0),
        angle: None,
        ..Spec::default()
    })])
    .objects
    .remove(0);
    assert!((result.semi_major - 20.0 * 30.0 / 3.24).abs() < 0.1);
    assert_eq!(result.semi_major, result.semi_minor);
    // A round object needs no angle.
    let round = overlay(vec![object(Spec {
        major: Some(30.0),
        minor: Some(30.0),
        angle: None,
        ..Spec::default()
    })])
    .objects
    .remove(0);
    assert!((round.semi_major - 30.0 * 30.0 / 3.24).abs() < 0.1);
}

#[test]
fn a_missing_minor_axis_makes_a_circle() {
    let result = overlay(vec![object(Spec {
        major: Some(12.0),
        minor: None,
        angle: Some(30.0),
        ..Spec::default()
    })])
    .objects
    .remove(0);
    assert_eq!(result.semi_major, result.semi_minor);
}

// MARK: Crosses

#[test]
fn an_object_under_six_pixels_is_a_cross_and_over_that_an_ellipse() {
    // 0.3' is 5.6 pixels across, 0.4' is 7.4.
    let tiny = overlay(vec![object(Spec {
        designation: "NGC 2",
        major: Some(0.3),
        minor: Some(0.3),
        angle: None,
        ..Spec::default()
    })])
    .objects
    .remove(0);
    let small = overlay(vec![object(Spec {
        designation: "NGC 3",
        major: Some(0.4),
        minor: Some(0.4),
        angle: None,
        ..Spec::default()
    })])
    .objects
    .remove(0);
    assert_eq!(tiny.shape, Shape::Cross);
    assert_eq!(small.shape, Shape::Ellipse);
}

#[test]
fn an_object_without_a_size_is_a_cross() {
    let result = overlay(vec![object(Spec {
        major: None,
        minor: None,
        angle: None,
        ..Spec::default()
    })])
    .objects
    .remove(0);
    assert_eq!(result.shape, Shape::Cross);
}

// MARK: What is inside

#[test]
fn objects_outside_the_image_are_left_out() {
    let far = offset(600.0, 0.0); // 10 degrees away
    let inside = offset(10.0, 10.0);
    let result = overlay(vec![
        object(Spec {
            designation: "NGC 10",
            at: far,
            ..Spec::default()
        }),
        object(Spec {
            designation: "NGC 11",
            at: inside,
            ..Spec::default()
        }),
        // the opposite side of the sky
        object(Spec {
            designation: "NGC 12",
            at: SkyCoordinate::new(center().ra + 180.0, -center().dec),
            ..Spec::default()
        }),
    ]);
    let ids: Vec<&str> = result.objects.iter().map(|o| o.id.as_str()).collect();
    assert_eq!(ids, ["NGC 11"]);
}

#[test]
fn an_object_that_straddles_the_border_is_kept_even_with_its_centre_outside() {
    // The field is 3000 x 3.24 " = 162' wide, so 81' is the half width. A circle of 80' diameter centred 100' east of the
    // centre (to the left) reaches 60' in and has its centre outside.
    let straddling = object(Spec {
        designation: "NGC 20",
        at: offset(0.0, 100.0),
        major: Some(80.0),
        minor: Some(80.0),
        angle: None,
        ..Spec::default()
    });
    let result = overlay(vec![straddling]).objects.remove(0);
    assert!(result.x < -0.5); // the centre is left of the image
    assert!(result.x + result.half_extent_x() > 0.0); // but the outline reaches into it

    // The same object a bit further out does not touch the image.
    let beyond = object(Spec {
        designation: "NGC 21",
        at: offset(0.0, 125.0),
        major: Some(80.0),
        minor: Some(80.0),
        angle: None,
        ..Spec::default()
    });
    assert!(overlay(vec![beyond]).objects.is_empty());
}

#[test]
fn a_cross_needs_its_centre_inside_the_image() {
    let tiny = |designation, east| {
        object(Spec {
            designation,
            at: offset(0.0, east),
            major: Some(0.3),
            minor: Some(0.3),
            angle: None,
            ..Spec::default()
        })
    };
    let result = overlay(vec![tiny("NGC 30", 40.0), tiny("NGC 31", 85.0)]);
    let ids: Vec<&str> = result.objects.iter().map(|o| o.id.as_str()).collect();
    assert_eq!(ids, ["NGC 30"]);
}

// MARK: The filter

#[test]
fn a_faint_unnamed_object_is_left_out_but_messier_named_and_big_ones_stay() {
    let faint = |designation, north, major, magnitude: Option<f64>| Spec {
        designation,
        at: offset(north, 0.0),
        major: Some(major),
        minor: Some(major),
        angle: None,
        magnitude,
        ..Spec::default()
    };
    let objects = vec![
        object(faint("NGC 40", 0.0, 2.0, Some(16.0))),
        object(Spec {
            messier: Some(99),
            ..faint("NGC 41", 3.0, 2.0, Some(16.0))
        }),
        object(Spec {
            english: Some("Some Nebula"),
            ..faint("NGC 42", 6.0, 2.0, Some(16.0))
        }),
        object(faint("NGC 43", 9.0, 10.0, Some(16.0))), // 10' of 2.7 degrees: under 10 %
        object(faint("NGC 44", 12.0, 60.0, Some(16.0))), // 60' is more than 10 % of the shorter side
        object(faint("NGC 45", 15.0, 2.0, Some(13.9))),
        object(faint("NGC 46", 18.0, 4.0, None)), // no magnitude, 4' is at least 3'
        object(faint("NGC 47", 21.0, 1.0, None)),
    ];
    let result = overlay(objects);
    let mut ids: Vec<&str> = result.objects.iter().map(|o| o.id.as_str()).collect();
    ids.sort();
    assert_eq!(ids, ["NGC 41", "NGC 42", "NGC 44", "NGC 45", "NGC 46"]);
}

#[test]
fn a_crowded_field_keeps_the_most_prominent_objects() {
    let objects: Vec<DeepSkyObject> = (0..100)
        .map(|index| {
            let designation: &'static str =
                Box::leak(format!("NGC {}", 100 + index).into_boxed_str());
            object(Spec {
                designation,
                at: offset(
                    f64::from(index % 10) * 5.0 - 25.0,
                    f64::from(index / 10) * 5.0 - 25.0,
                ),
                major: Some(3.0),
                minor: Some(3.0),
                angle: None,
                magnitude: Some(5.0 + f64::from(index) / 10.0),
                ..Spec::default()
            })
        })
        .collect();
    let options = SkyOverlayOptions {
        maximum_objects: 12,
        ..SkyOverlayOptions::default()
    };
    let result = overlay_with(objects, vec![], &wcs(0.0, false), "en", &options).objects;

    assert_eq!(result.len(), 12);
    let ids: Vec<String> = result.iter().map(|o| o.id.clone()).collect();
    let expected: Vec<String> = (0..12).map(|i| format!("NGC {}", 100 + i)).collect();
    assert_eq!(ids, expected);
    let prominences: Vec<f64> = result.iter().map(|o| o.prominence).collect();
    assert!(prominences.windows(2).all(|pair| pair[0] >= pair[1]));
}

// MARK: Names

#[test]
fn the_label_has_the_short_designation_and_the_name_in_the_language() {
    let orion = || {
        object(Spec {
            designation: "NGC 1976",
            major: Some(90.0),
            minor: Some(60.0),
            messier: Some(42),
            english: Some("Great Orion Nebula"),
            german: Some("Orionnebel"),
            ..Spec::default()
        })
    };
    let german = overlay_with(
        vec![orion()],
        vec![],
        &wcs(0.0, false),
        "de",
        &SkyOverlayOptions::default(),
    )
    .objects
    .remove(0);
    let english = overlay_with(
        vec![orion()],
        vec![],
        &wcs(0.0, false),
        "en",
        &SkyOverlayOptions::default(),
    )
    .objects
    .remove(0);
    assert_eq!(german.label, "M 42 · Orionnebel");
    assert_eq!(english.label, "M 42 · Great Orion Nebula");
    assert!(german.name.as_deref() == Some("Orionnebel") && german.short_designation == "M 42");
}

#[test]
fn an_object_without_a_name_is_labelled_with_its_designation_and_a_leading_the_is_dropped() {
    let plain = overlay(vec![object(Spec {
        designation: "NGC 1977",
        major: Some(10.0),
        minor: Some(10.0),
        angle: None,
        magnitude: Some(7.0),
        ..Spec::default()
    })])
    .objects
    .remove(0);
    assert!(plain.label == "NGC 1977" && plain.name.is_none());
    let article = overlay(vec![object(Spec {
        designation: "NGC 1977",
        english: Some("the Running Man Nebula"),
        ..Spec::default()
    })])
    .objects
    .remove(0);
    assert_eq!(article.label, "NGC 1977 · Running Man Nebula");
    // No German name: the English one stands in.
    let fallback = overlay_with(
        vec![object(Spec {
            designation: "NGC 1977",
            english: Some("Running Man Nebula"),
            ..Spec::default()
        })],
        vec![],
        &wcs(0.0, false),
        "de",
        &SkyOverlayOptions::default(),
    )
    .objects
    .remove(0);
    assert_eq!(fallback.label, "NGC 1977 · Running Man Nebula");
}

#[test]
fn named_stars_get_their_bayer_designation_and_only_those_inside_the_image_stay() {
    let c = center();
    let alnitak = named_star(
        "Alnitak",
        Some("ζ Ori"),
        "Ori",
        c.ra + 0.2,
        c.dec + 0.1,
        1.74,
    );
    let mut polaris = named_star("Polaris", Some("α UMi"), "UMi", 37.95, 89.26, 2.1);
    polaris.german_name = Some("Polarstern".to_string());
    let nameless = named_star("Sadalbari", None, "Peg", c.ra - 0.2, c.dec, 3.5);
    let result = overlay_with(
        vec![],
        vec![alnitak, polaris, nameless],
        &wcs(0.0, false),
        "de",
        &SkyOverlayOptions::default(),
    )
    .stars;

    let labels: Vec<&str> = result.iter().map(|s| s.label.as_str()).collect();
    assert_eq!(labels, ["Alnitak · ζ Ori", "Sadalbari"]);
    assert!(
        result
            .iter()
            .all(|s| s.x >= 0.0 && s.x <= WIDTH as f64 && s.y >= 0.0 && s.y <= HEIGHT as f64)
    );
    // East (larger right ascension) is to the left in a normal picture.
    assert!(result[0].x < 1499.5);
}

// MARK: Label requests

#[test]
fn label_requests_are_in_view_space_and_never_smaller_than_the_minimum_marker() {
    let field = overlay(vec![
        object(Spec {
            designation: "NGC 50",
            major: Some(30.0),
            minor: Some(20.0),
            angle: Some(0.0),
            ..Spec::default()
        }),
        object(Spec {
            designation: "NGC 51",
            at: offset(0.0, 20.0),
            major: Some(0.3),
            minor: Some(0.3),
            angle: None,
            ..Spec::default()
        }),
    ]);
    let metrics = LabelMetrics::new(7.0, 18.0, 4.0);
    let transform = ViewTransform {
        scale: 0.25,
        origin_x: 10.0,
        origin_y: 20.0,
    };

    let requests = field.label_requests(transform, metrics, 4.0);

    let big = requests.iter().find(|r| r.id == "NGC 50").unwrap();
    let object = field.objects.iter().find(|o| o.id == "NGC 50").unwrap();
    assert!((big.anchor_x - (10.0 + (object.x + 0.5) * 0.25)).abs() < 1e-9);
    assert!((big.marker_half_height - object.half_extent_y() * 0.25).abs() < 1e-9);
    assert_eq!(big.width, "NGC 50".chars().count() as f64 * 7.0 + 8.0);
    let tiny = requests.iter().find(|r| r.id == "NGC 51").unwrap();
    assert!(tiny.marker_half_width == 4.0 && tiny.marker_half_height == 4.0);
}

#[test]
fn a_marker_is_found_by_the_id_of_its_label_request() {
    let c = center();
    let alnitak = named_star(
        "Alnitak",
        Some("ζ Ori"),
        "Ori",
        c.ra + 0.2,
        c.dec + 0.1,
        1.74,
    );
    let field = overlay_with(
        vec![object(Spec {
            designation: "NGC 60",
            at: offset(5.0, 0.0),
            ..Spec::default()
        })],
        vec![alnitak],
        &wcs(0.0, false),
        "en",
        &SkyOverlayOptions::default(),
    );
    let nebula = field.position_of_marker("NGC 60").unwrap();
    let star = field.position_of_marker("star:Alnitak").unwrap();
    assert_eq!(nebula, (field.objects[0].x, field.objects[0].y));
    assert_eq!(star, (field.stars[0].x, field.stars[0].y));
    assert!(field.position_of_marker("NGC 61").is_none());
    assert!(field.position_of_marker("star:Vega").is_none());
    // The ids are the ones the requests carry.
    let mut ids: Vec<String> = field
        .label_requests(
            ViewTransform::new(1.0),
            LabelMetrics::new(6.0, 16.0, 4.0),
            4.0,
        )
        .into_iter()
        .map(|r| r.id)
        .collect();
    ids.sort();
    assert_eq!(ids, ["NGC 60", "star:Alnitak"]);
}

// MARK: Label placer

fn bounds() -> OverlayRect {
    OverlayRect::new(0.0, 0.0, 400.0, 300.0)
}

fn request(id: &str, x: f64, y: f64, half: f64, width: f64, priority: f64) -> LabelRequest {
    LabelRequest {
        id: id.to_string(),
        anchor_x: x,
        anchor_y: y,
        marker_half_width: half,
        marker_half_height: half,
        width,
        height: 18.0,
        priority,
    }
}

fn simple(id: &str, x: f64, y: f64) -> LabelRequest {
    request(id, x, y, 4.0, 80.0, 1.0)
}

/// A pseudo-random but fixed set of markers.
fn scatter(count: usize) -> Vec<LabelRequest> {
    let mut state: u64 = 42;
    let mut next = move || {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (state >> 33) as f64 / f64::from(1u32 << 31)
    };
    (0..count)
        .map(|index| {
            let (x, y) = (next() * 400.0, next() * 300.0);
            let width = 40.0 + next() * 80.0;
            request(&format!("r{index}"), x, y, 4.0, width, next() * 10.0)
        })
        .collect()
}

#[test]
fn a_lone_label_sits_right_of_its_marker() {
    let placed = place_default(&[simple("a", 100.0, 100.0)], bounds());
    let label = &placed[0];
    assert_eq!(label.position, LabelPosition::Right);
    assert_eq!(label.rect, OverlayRect::new(107.0, 91.0, 80.0, 18.0));
}

#[test]
fn labels_never_overlap_and_stay_inside_the_bounds() {
    let placed = place_default(&scatter(70), bounds());
    assert!(placed.len() > 10);
    for label in &placed {
        assert!(
            bounds().contains(&label.rect),
            "{} leaves the bounds",
            label.id
        );
    }
    for (index, first) in placed.iter().enumerate() {
        for second in &placed[index + 1..] {
            assert!(
                !first.rect.intersects(&second.rect),
                "{} overlaps {}",
                first.id,
                second.id
            );
        }
    }
}

#[test]
fn a_label_keeps_clear_of_the_centre_of_another_marker() {
    let requests = scatter(70);
    let placed = place_default(&requests, bounds());
    for label in placed
        .iter()
        .filter(|l| l.position != LabelPosition::Inside)
    {
        for other in requests.iter().filter(|r| r.id != label.id) {
            assert!(
                !label.rect.contains_point(other.anchor_x, other.anchor_y),
                "{} covers the marker of {}",
                label.id,
                other.id
            );
        }
    }
}

#[test]
fn the_label_of_the_higher_priority_gets_the_contested_place() {
    // Two markers one above the other, so close that both labels want the right-hand spot of the same rows.
    let low = request("low", 100.0, 100.0, 4.0, 80.0, 1.0);
    let high = request("high", 100.0, 104.0, 4.0, 80.0, 5.0);
    for order in [[low.clone(), high.clone()], [high.clone(), low.clone()]] {
        let placed = place_default(&order, bounds());
        let high_label = placed.iter().find(|l| l.id == "high").unwrap();
        assert_eq!(high_label.position, LabelPosition::Right);
        if let Some(low_label) = placed.iter().find(|l| l.id == "low") {
            assert_ne!(low_label.position, LabelPosition::Right);
            assert!(!low_label.rect.intersects(&high_label.rect));
        }
    }
}

#[test]
fn a_label_at_the_right_edge_moves_to_the_left() {
    let placed = place_default(&[simple("a", 380.0, 100.0)], bounds());
    assert_eq!(placed[0].position, LabelPosition::Left);
    assert!(bounds().contains(&placed[0].rect));
}

#[test]
fn a_label_at_the_top_edge_stays_below_the_border() {
    let placed = place_default(&[simple("a", 200.0, 3.0)], bounds());
    assert!(placed[0].rect.min_y() >= 0.0);
}

#[test]
fn a_label_that_fits_nowhere_is_dropped_and_the_lowest_priority_goes_first() {
    // Three markers next to each other in a strip one row high and one label wide: they cannot all be labelled.
    let strip = OverlayRect::new(0.0, 0.0, 100.0, 20.0);
    let requests = [
        request("low", 2.0, 10.0, 1.0, 80.0, 1.0),
        request("mid", 4.0, 10.0, 1.0, 80.0, 2.0),
        request("high", 6.0, 10.0, 1.0, 80.0, 3.0),
    ];
    let placed = place_default(&requests, strip);
    let ids: Vec<&str> = placed.iter().map(|l| l.id.as_str()).collect();
    assert_eq!(ids, ["high"]);
}

#[test]
fn a_label_wider_than_the_bounds_is_dropped() {
    assert!(place_default(&[request("a", 100.0, 100.0, 4.0, 500.0, 1.0)], bounds()).is_empty());
}

#[test]
fn a_big_outline_gets_its_label_inside_if_nothing_else_is_free() {
    // An outline of 400 x 300 fills the bounds; there is no room beside it, so the label goes inside.
    let big = LabelRequest {
        id: "big".to_string(),
        anchor_x: 200.0,
        anchor_y: 150.0,
        marker_half_width: 200.0,
        marker_half_height: 150.0,
        width: 80.0,
        height: 18.0,
        priority: 1.0,
    };
    let placed = place_default(&[big], bounds());
    assert_eq!(placed[0].position, LabelPosition::Inside);
    assert!(bounds().contains(&placed[0].rect));
}

#[test]
fn the_result_does_not_depend_on_the_order_of_the_requests() {
    let requests = scatter(70);
    let expected = place_default(&requests, bounds());
    let mut reversed = requests.clone();
    reversed.reverse();
    assert_eq!(place_default(&reversed, bounds()), expected);
    let mut shuffled = requests.clone();
    Random::new(7).shuffle(&mut shuffled);
    assert_eq!(place_default(&shuffled, bounds()), expected);
    assert_eq!(place_default(&requests, bounds()), expected);
}

#[test]
fn equal_priorities_are_broken_by_id_so_the_result_is_stable() {
    let requests = [simple("b", 100.0, 100.0), simple("a", 100.0, 104.0)];
    let placed = place_default(&requests, bounds());
    assert_eq!(placed[0].id, "a");
    let reversed = [requests[1].clone(), requests[0].clone()];
    assert_eq!(place_default(&reversed, bounds()), placed);
}

#[test]
fn at_most_the_maximum_number_of_labels_is_placed_most_important_first() {
    let requests: Vec<LabelRequest> = (0..10)
        .map(|i| {
            request(
                &format!("r{i}"),
                f64::from(i) * 38.0 + 10.0,
                150.0,
                4.0,
                30.0,
                f64::from(i),
            )
        })
        .collect();
    let placed = place(&requests, bounds(), 3.0, 1.0, 3);
    let ids: Vec<&str> = placed.iter().map(|l| l.id.as_str()).collect();
    assert_eq!(ids, ["r9", "r8", "r7"]);
}

#[test]
fn the_label_metrics_estimate_the_width_from_the_character_count() {
    let metrics = LabelMetrics::new(7.0, 18.0, 4.0);
    assert_eq!(metrics.width_of("M 42 · Orionnebel"), 17.0 * 7.0 + 8.0);
    assert_eq!(metrics.width_of("Alnitak · ζ Ori"), 15.0 * 7.0 + 8.0);
}
