//! Swift: `FrameReportFieldTests` (`theFieldOfARealSolutionNamesOrionsObjectsInBothLanguages`,
//! `aResultWithoutWorldCoordinatesHasNoField`, SIDEREA-115 stage 4c): what the frame report says about the sky a stack shows, made from
//! the world coordinates of the stack. Not ported here: the report's HTML and PDF of a field (`report_model.rs`, `report_pdf.rs`).

use std::path::PathBuf;
use std::sync::OnceLock;

use stack_astrometry::{AstrometryCatalogs, repository_resource_dir};
use stack_core::wcs::{Matrix, PixelPoint, Wcs};
use stack_core::{ImageBuffer, SkyCoordinate};
use stack_stacking::report::{FrameReportField, FrameReportObject};
use stack_stacking::stacking_pipeline::StackedResult;
use stack_stacking::{IntegrationResult, ReferenceWorld, SolvedPlate, TilePlate};

fn catalogs() -> &'static AstrometryCatalogs {
    static CATALOGS: OnceLock<AstrometryCatalogs> = OnceLock::new();
    CATALOGS.get_or_init(|| {
        let resources =
            repository_resource_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."));
        AstrometryCatalogs::load_dir(resources).expect("the catalogs")
    })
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

fn orion_world() -> ReferenceWorld {
    let wcs = synthetic_wcs(
        SkyCoordinate::new(83.9, -5.0),
        3.24,
        12.4,
        false,
        3000,
        2000,
    );
    let plate = SolvedPlate {
        wcs,
        matched_stars: 60,
        used_stars: 80,
        rms_arcsec: 0.8,
        pixel_scale: 3.24,
        solve_seconds: 2.0,
        used_hints: false,
    };
    ReferenceWorld::new(
        PathBuf::from("/lights/Orion-0001.cr2"),
        TilePlate::from(&plate),
    )
}

#[test]
fn the_field_of_a_real_solution_names_orions_objects_in_both_languages() {
    let world = orion_world();

    let field = FrameReportField::new(&world, 3000, 2000, Some(catalogs()));

    assert!((field.center_right_ascension - 83.9).abs() < 0.01);
    assert!((field.center_declination + 5.0).abs() < 0.01);
    assert!((field.width_degrees - 2.7).abs() < 0.05);
    assert!((field.height_degrees - 1.8).abs() < 0.05);
    assert!((field.pixel_scale - 3.24).abs() < 0.01);
    assert!((field.rotation_degrees - 12.4).abs() < 0.1);
    assert!(!field.is_mirrored);
    assert_eq!(field.solved_from, "Orion-0001.cr2");
    assert_eq!(field.objects.len(), FrameReportField::MAXIMUM_OBJECTS);
    let nebula: &FrameReportObject = field
        .objects
        .iter()
        .find(|object| object.id == "NGC 1976")
        .expect("the Orion nebula");
    assert_eq!(nebula.name_german, "M 42 · Orionnebel");
    assert!(
        nebula.name_english.starts_with("M 42 · ") && nebula.name_english != nebula.name_german
    );
    assert_eq!(nebula.kind, "emissionNebula");
    assert!(nebula.magnitude.is_some());
    // Without catalogs the field is still described.
    assert!(
        FrameReportField::new(&world, 3000, 2000, None)
            .objects
            .is_empty()
    );
}

#[test]
fn a_result_without_world_coordinates_has_no_field() {
    let image = ImageBuffer::new(4, 4, 1, vec![0.5; 16]).unwrap();
    let result = StackedResult {
        filter: None,
        integration: IntegrationResult {
            image,
            rejection_map: None,
            rejections: Vec::new(),
            coverage: None,
        },
        basis: None,
        variant: None,
        pass_events: None,
        world: None,
        mosaic: None,
    };

    assert!(FrameReportField::of_result(&result, None).is_none());
    assert!(FrameReportField::of_result(&result, Some(catalogs())).is_none());
}
