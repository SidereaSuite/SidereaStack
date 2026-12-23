//! Swift: `ImageContentTests` and `SolvedFieldTests` (SIDEREA-254). The texts of the Analyze step's image-content panel.
//!
//! The Swift tests also check the German number format (`2,7°`); the Rust texts are English with a dot (localisation is
//! SIDEREA-252), so those lines are ported with the dot and the German *names* (`language_code` "de") stay. `SolvedFieldTests` solves
//! the field with the real solver first; here the solved plate is the projection's own WCS (the solver itself is tested in
//! `stack-astrometry`, the solve round trip through the store in `analysis_plate_solve`).

mod common;

use std::path::PathBuf;
use std::sync::OnceLock;

use stack_astrometry::{
    AstrometryCatalogs, ConstellationCatalog, DeepSkyType, OverlayObject, OverlayStar, Shape,
    SkyOverlay, repository_resource_dir,
};
use stack_core::SkyCoordinate;
use stack_core::wcs::{Matrix, PixelPoint, Wcs};
use stack_stacking::{ImageContent, ImageContentRow, SolvedField, SolvedPlate};

fn resource_dir() -> PathBuf {
    repository_resource_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
}

fn catalogs() -> &'static AstrometryCatalogs {
    static CATALOGS: OnceLock<AstrometryCatalogs> = OnceLock::new();
    CATALOGS.get_or_init(|| AstrometryCatalogs::load_dir(resource_dir()).expect("the catalogs"))
}

fn constellations() -> &'static ConstellationCatalog {
    static CATALOG: OnceLock<ConstellationCatalog> = OnceLock::new();
    CATALOG.get_or_init(|| ConstellationCatalog::load_dir(resource_dir()).expect("the boundaries"))
}

/// Swift: `SyntheticField.wcs`: the reference pixel at the image centre, `rotation_degrees` the angle of north against up.
fn synthetic_wcs(
    center: SkyCoordinate,
    scale_arcsec: f64,
    rotation_degrees: f64,
    mirrored: bool,
    width: usize,
    height: usize,
) -> Wcs {
    let s = scale_arcsec / 3600.0;
    let t = rotation_degrees.to_radians();
    let cd = if mirrored {
        Matrix {
            m11: s * t.cos(),
            m12: -s * t.sin(),
            m21: -s * t.sin(),
            m22: -s * t.cos(),
        }
    } else {
        Matrix {
            m11: -s * t.cos(),
            m12: s * t.sin(),
            m21: -s * t.sin(),
            m22: -s * t.cos(),
        }
    };
    Wcs {
        crval: center,
        crpix: PixelPoint {
            x: (width as f64 - 1.0) / 2.0,
            y: (height as f64 - 1.0) / 2.0,
        },
        cd,
        sip: None,
    }
}

fn center() -> SkyCoordinate {
    SkyCoordinate {
        ra: 83.9,
        dec: -5.0,
    }
}

fn empty_overlay() -> SkyOverlay {
    SkyOverlay {
        width: 3000,
        height: 2000,
        objects: Vec::new(),
        stars: Vec::new(),
    }
}

fn content(
    rotation: f64,
    mirrored: bool,
    scale: f64,
    at: SkyCoordinate,
    language: &str,
) -> ImageContent {
    let wcs = synthetic_wcs(at, scale, rotation, mirrored, 3000, 2000);
    ImageContent::new(
        &wcs,
        3000,
        2000,
        &empty_overlay(),
        Some(constellations()),
        language,
    )
}

fn plain() -> ImageContent {
    content(0.0, false, 3.24, center(), "en")
}

// MARK: - ImageContentTests

#[test]
fn the_constellation_of_the_centre_is_named_in_the_language_of_the_app() {
    let bear = SkyCoordinate {
        ra: 165.0,
        dec: 55.0,
    };
    assert_eq!(
        content(0.0, false, 3.24, bear, "en")
            .constellation_text
            .as_deref(),
        Some("Ursa Major (UMa)")
    );
    assert_eq!(
        content(0.0, false, 3.24, bear, "de")
            .constellation_text
            .as_deref(),
        Some("Großer Bär (UMa)")
    );
    assert_eq!(plain().constellation_text.as_deref(), Some("Orion (Ori)"));
    // Without the boundaries there is no constellation.
    let wcs = synthetic_wcs(center(), 3.24, 0.0, false, 3000, 2000);
    assert_eq!(
        ImageContent::new(&wcs, 3000, 2000, &empty_overlay(), None, "en").constellation_text,
        None
    );
}

#[test]
fn numbers_are_english_with_a_dot() {
    assert_eq!(plain().field_size_text, "2.7° × 1.8°");
    assert_eq!(plain().pixel_scale_text, "3.2″/px");
    assert_eq!(
        content(0.0, false, 0.85, center(), "en").pixel_scale_text,
        "0.85″/px"
    );
    assert_eq!(
        content(0.0, false, 12.4, center(), "en").pixel_scale_text,
        "12″/px"
    );
    // A small field gets a second decimal.
    assert_eq!(
        content(0.0, false, 1.3, center(), "en").field_size_text,
        "1.1° × 0.72°"
    );
}

#[test]
fn the_centre_is_in_hours_and_degrees() {
    assert_eq!(plain().center_text, "05h35m36.0s  −05°00′00″");
}

#[test]
fn the_rotation_names_the_direction() {
    assert_eq!(
        content(0.0, false, 3.24, center(), "en").rotation_text,
        "North is up"
    );
    assert_eq!(
        content(12.4, false, 3.24, center(), "en").rotation_text,
        "North is 12.4° counterclockwise from up"
    );
    assert_eq!(
        content(-30.0, false, 3.24, center(), "en").rotation_text,
        "North is 30.0° clockwise from up"
    );
    assert_eq!(plain().mirrored_text, None);
    assert_eq!(
        content(0.0, true, 3.24, center(), "en")
            .mirrored_text
            .as_deref(),
        Some("Mirrored")
    );
}

#[test]
fn sizes_are_in_arcminutes_or_degrees() {
    assert_eq!(ImageContent::size_text(90.0, Some(60.0)), "1.5° × 1.0°");
    assert_eq!(ImageContent::size_text(20.0, Some(15.0)), "20′ × 15′");
    assert_eq!(ImageContent::size_text(4.5, Some(2.1)), "4.5′ × 2.1′");
    assert_eq!(ImageContent::size_text(30.0, Some(30.0)), "30′");
    assert_eq!(ImageContent::size_text(12.0, None), "12′");
    assert_eq!(ImageContent::size_text(120.0, Some(30.0)), "2.0° × 0.5°");
}

#[test]
fn a_row_is_read_as_one_sentence_by_voice_over() {
    let row = ImageContentRow {
        id: "NGC 1976".to_string(),
        title: "M 42 · Orion Nebula".to_string(),
        type_text: "Emission nebula".to_string(),
        magnitude_text: Some("mag 4.0".to_string()),
        size_text: Some("1.5° × 1.0°".to_string()),
        is_star: false,
    };
    assert_eq!(
        row.spoken_text(),
        "M 42 · Orion Nebula, Emission nebula, mag 4.0, 1.5° × 1.0°"
    );
    let star = ImageContentRow {
        id: "star:Alnitak".to_string(),
        title: "Alnitak · ζ Ori".to_string(),
        type_text: "Star".to_string(),
        magnitude_text: None,
        size_text: None,
        is_star: true,
    };
    assert_eq!(star.spoken_text(), "Alnitak · ζ Ori, Star");
}

#[test]
fn the_rows_list_objects_before_stars() {
    let sky = center();
    let object = OverlayObject {
        id: "NGC 1".to_string(),
        short_designation: "NGC 1".to_string(),
        name: None,
        label: "NGC 1".to_string(),
        kind: DeepSkyType::Galaxy,
        sky,
        constellation: None,
        magnitude: Some(9.5),
        major_axis_arcmin: Some(4.0),
        minor_axis_arcmin: Some(2.0),
        shape: Shape::Ellipse,
        x: 10.0,
        y: 10.0,
        semi_major: 40.0,
        semi_minor: 20.0,
        angle: 0.0,
        prominence: 5.0,
    };
    let star = OverlayStar {
        id: "Alnitak".to_string(),
        name: "Alnitak".to_string(),
        designation: Some("ζ Ori".to_string()),
        label: "Alnitak · ζ Ori".to_string(),
        sky,
        constellation: "Ori".to_string(),
        magnitude: 1.7,
        x: 5.0,
        y: 5.0,
        prominence: 10.0,
    };
    let overlay = SkyOverlay {
        width: 3000,
        height: 2000,
        objects: vec![object],
        stars: vec![star],
    };
    let wcs = synthetic_wcs(sky, 3.24, 0.0, false, 3000, 2000);

    let rows = ImageContent::new(&wcs, 3000, 2000, &overlay, None, "en").rows;

    assert_eq!(
        rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
        ["NGC 1", "star:Alnitak"]
    );
    assert!(
        rows[0].type_text == "Galaxy"
            && rows[0].magnitude_text.as_deref() == Some("mag 9.5")
            && rows[0].size_text.as_deref() == Some("4.0′ × 2.0′")
    );
    assert!(rows[1].is_star && rows[1].type_text == "Star" && rows[1].size_text.is_none());
}

#[test]
fn every_kind_of_object_has_its_own_name() {
    let kinds = [
        (DeepSkyType::Galaxy, "Galaxy"),
        (DeepSkyType::EmissionNebula, "Emission nebula"),
        (DeepSkyType::ReflectionNebula, "Reflection nebula"),
        (DeepSkyType::DarkNebula, "Dark nebula"),
        (DeepSkyType::PlanetaryNebula, "Planetary nebula"),
        (DeepSkyType::SupernovaRemnant, "Supernova remnant"),
        (DeepSkyType::OpenCluster, "Open cluster"),
        (DeepSkyType::GlobularCluster, "Globular cluster"),
        (DeepSkyType::Other, "Deep-sky object"),
    ];
    for (kind, text) in kinds {
        assert_eq!(ImageContent::type_text(kind), text);
    }
}

// MARK: - SolvedFieldTests

fn orion_field() -> SolvedField {
    let plate = SolvedPlate {
        wcs: synthetic_wcs(center(), 3.24, 12.4, false, 3000, 2000),
        matched_stars: 61,
        used_stars: 80,
        rms_arcsec: 0.8,
        pixel_scale: 3.24,
        solve_seconds: 2.5,
        used_hints: true,
    };
    SolvedField::new(plate, 3000, 2000, catalogs(), Some(constellations()), "de")
}

#[test]
fn the_overlay_lists_the_orion_nebula_and_de_mairans_nebula_with_german_names() {
    let field = orion_field();

    let label = |id: &str| {
        field
            .overlay
            .objects
            .iter()
            .find(|object| object.id == id)
            .map(|object| object.label.clone())
    };
    assert_eq!(label("NGC 1976").as_deref(), Some("M 42 · Orionnebel"));
    assert_eq!(
        label("NGC 1982").as_deref(),
        Some("M 43 · De-Mairans-Nebel")
    );
    assert_eq!(
        label("NGC 1977").as_deref(),
        Some("NGC 1977 · Running Man Nebula")
    );
    // M 42 is drawn as an outline of its catalog size, 90' x 60'. The catalog has no position angle for it, so it is a circle of the
    // mean axis: 75' across at 3.24 "/px is a half axis of 694 pixels.
    let orion = field
        .overlay
        .objects
        .iter()
        .find(|object| object.id == "NGC 1976")
        .expect("M 42");
    assert_eq!(orion.shape, Shape::Ellipse);
    assert!((orion.semi_major - 75.0 * 30.0 / field.plate.pixel_scale).abs() < 1.0);
    assert_eq!(orion.semi_major, orion.semi_minor);
    // It lies inside the picture.
    assert!(orion.x > 0.0 && orion.x < 3000.0 && orion.y > 0.0 && orion.y < 2000.0);
    // The most prominent object comes first.
    assert_eq!(
        field
            .overlay
            .objects
            .first()
            .map(|object| object.id.as_str()),
        Some("NGC 1976")
    );
}

#[test]
fn the_content_panel_names_the_objects_and_the_field() {
    let content = orion_field().content;

    let first = content.rows.first().expect("a row");
    assert_eq!(first.id, "NGC 1976");
    assert_eq!(first.title, "M 42 · Orionnebel");
    assert_eq!(first.magnitude_text.as_deref(), Some("mag 4.0"));
    assert_eq!(first.size_text.as_deref(), Some("1.5° × 1.0°"));
    assert!(
        content
            .rows
            .iter()
            .any(|row| row.title == "M 43 · De-Mairans-Nebel")
    );
    // 162' x 108' of sky.
    assert!(
        content.field_size_text.starts_with("2.7° × 1.8°"),
        "{}",
        content.field_size_text
    );
    assert_eq!(content.pixel_scale_text, "3.2″/px");
    assert!(
        content.center_text.starts_with("05h35m") && content.center_text.contains("−05°0"),
        "{}",
        content.center_text
    );
    assert_eq!(content.constellation_text.as_deref(), Some("Orion (Ori)"));
}
