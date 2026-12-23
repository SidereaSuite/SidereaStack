//! Compares the modules with the results of the Swift core (SIDEREA-232): the cases `module.<name>.default|a|b` of
//! `testdata/reference/small/` hold the input image, the parameters the Swift tool ran with and its result.

use std::collections::BTreeMap;

use serde_json::Value;
use stack_core::wcs::{Matrix, PixelPoint, Wcs};
use stack_core::{
    BayerPattern, CatalogStarColor, CurvePoint, ImageBuffer, ImageReference, ParameterKind,
    ParameterValue, ParameterValues, ProcessingModule, SkyCoordinate, ToneCurve, ToneCurveSet,
};
use stack_modules::{ColorCalibrationModule, builtin_modules};
use stack_reference::{Array, Case, ReferenceSet};

fn image_of(array: &Array) -> ImageBuffer {
    let mut image = ImageBuffer::new(
        array.width,
        array.height,
        array.channels,
        array.data.clone(),
    )
    .unwrap();
    // The one metadata field the cases carry that a module reads: the Bayer pattern of a mosaic (Debayer "From file header").
    if let Some(pattern) = array.metadata["bayer_pattern"].as_str() {
        image.metadata.bayer_pattern = Some(
            BayerPattern::from_fits_value(pattern).expect("a Bayer pattern of the reference case"),
        );
    }
    image
}

fn tone_curve(points: &Value) -> ToneCurve {
    let points = points
        .as_array()
        .expect("a curve is a list of points")
        .iter()
        .map(|point| CurvePoint {
            x: point[0].as_f64().unwrap(),
            y: point[1].as_f64().unwrap(),
        })
        .collect();
    ToneCurve::new(points).expect("a valid reference curve")
}

/// The parameter values of a case: the Swift tool writes numbers, option ids and toggles as plain JSON values, and the kind
/// of the descriptor says which value each one is.
fn parameters_of(case: &Case, module: &dyn ProcessingModule) -> ParameterValues {
    let object = case
        .parameters
        .as_object()
        .expect("the parameters of a module case are an object");
    let mut values = ParameterValues::from_defaults(module.parameters());
    for descriptor in module.parameters() {
        let Some(stored) = object.get(&descriptor.id) else {
            continue;
        };
        let value = match (&descriptor.kind, stored) {
            (ParameterKind::Number { .. }, Value::Number(number)) => {
                ParameterValue::Number(number.as_f64().unwrap())
            }
            (ParameterKind::Choice { .. }, Value::String(option)) => {
                ParameterValue::Choice(option.clone())
            }
            (ParameterKind::Toggle, Value::Bool(on)) => ParameterValue::Toggle(*on),
            (ParameterKind::Curve { .. }, Value::Object(curves)) => {
                ParameterValue::Curve(ToneCurveSet {
                    master: tone_curve(&curves["master"]),
                    red: tone_curve(&curves["red"]),
                    green: tone_curve(&curves["green"]),
                    blue: tone_curve(&curves["blue"]),
                    pivot: curves["pivot"].as_f64().unwrap(),
                })
            }
            // No curve imported: the case runs on the generic or the library camera only.
            (ParameterKind::SpectralCurve, Value::Null) => ParameterValue::SpectralCurve(None),
            (ParameterKind::Image, Value::Object(image)) => {
                ParameterValue::Image(Some(ImageReference {
                    title: image["image"].as_str().unwrap().to_string(),
                    path: None,
                }))
            }
            _ => panic!(
                "{}: cannot read {stored} for {} ({:?})",
                case.id, descriptor.id, descriptor.kind
            ),
        };
        values.set(descriptor.id.clone(), value);
    }
    // Every stored parameter belongs to the module: a renamed parameter must not go unnoticed.
    for id in object.keys() {
        assert!(
            module
                .parameters()
                .iter()
                .any(|descriptor| &descriptor.id == id),
            "{}: no parameter {id}",
            case.id
        );
    }
    values
}

/// The input an image parameter points at: the case carries it under the name the parameter stores.
fn resolved_images(case: &Case, module: &dyn ProcessingModule) -> BTreeMap<String, ImageBuffer> {
    let mut images = BTreeMap::new();
    for descriptor in module.parameters() {
        if !matches!(descriptor.kind, ParameterKind::Image) {
            continue;
        }
        let stored = &case.parameters[&descriptor.id];
        images.insert(
            descriptor.id.clone(),
            image_of(case.input(stored["image"].as_str().unwrap())),
        );
    }
    images
}

/// The plate solution and the catalog stars of a Catalog mode case, which the Swift tool stores as `values`.
fn catalog_of(case: &Case) -> Option<(Wcs, Vec<CatalogStarColor>)> {
    let values = case.values.as_ref()?;
    let numbers = |value: &Value| -> Vec<f64> {
        value
            .as_array()
            .unwrap()
            .iter()
            .map(|number| number.as_f64().unwrap())
            .collect()
    };
    let (crval, crpix, cd) = (
        numbers(&values["wcs"]["crval"]),
        numbers(&values["wcs"]["crpix"]),
        numbers(&values["wcs"]["cd"]),
    );
    let wcs = Wcs {
        crval: SkyCoordinate::new(crval[0], crval[1]),
        crpix: PixelPoint {
            x: crpix[0],
            y: crpix[1],
        },
        cd: Matrix {
            m11: cd[0],
            m12: cd[1],
            m21: cd[2],
            m22: cd[3],
        },
        sip: None,
    };
    let catalog = values["catalog"]
        .as_array()
        .unwrap()
        .iter()
        .map(|star| {
            let star = numbers(star);
            CatalogStarColor {
                right_ascension_degrees: star[0],
                declination_degrees: star[1],
                temperature_kelvin: star[2],
            }
        })
        .collect();
    Some((wcs, catalog))
}

/// Runs the module on the input of every case of it and compares with the Swift result.
fn check_module(id: &str, name: &str, cases: &[&str]) {
    let set = ReferenceSet::small().expect("small reference set");
    let modules = builtin_modules();
    let module = modules
        .iter()
        .find(|module| module.id() == id)
        .expect("a registered module");
    for case_id in cases {
        let case = set
            .case(&format!("module.{name}.{case_id}"))
            .unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(case.operation, id);
        // The image the step works on: the case's first input (`rgb`, or `rgb-wide` for Color Calibration).
        let mut image = image_of(&case.inputs[0]);
        let parameters = parameters_of(&case, module.as_ref())
            .resolving_images(resolved_images(&case, module.as_ref()));
        // A Catalog mode case brings its own plate solution and catalog; its module asks that catalog and nothing else.
        let catalog_module;
        let module: &dyn ProcessingModule = match catalog_of(&case) {
            Some((wcs, catalog)) => {
                image.metadata.wcs = Some(wcs);
                catalog_module = ColorCalibrationModule::with_catalog_star_colors(Some(
                    std::sync::Arc::new(move |_, _, _| catalog.clone()),
                ));
                &catalog_module
            }
            None => module.as_ref(),
        };
        let result = module
            .apply(&image, &parameters)
            .unwrap_or_else(|error| panic!("{}: {error}", case.id));
        let actual = Array::planar(
            result.width(),
            result.height(),
            result.channel_count(),
            result.pixels().to_vec(),
        );
        case.assert_output("result", &actual);
    }
}

#[test]
fn histogram_stretch_matches_the_swift_results_for_three_parameter_sets() {
    check_module(
        "builtin.histogram-stretch",
        "histogram-stretch",
        &["default", "a", "b"],
    );
}

macro_rules! reference_test {
    ($test:ident, $id:literal, $name:literal, [$($case:literal),+]) => {
        #[test]
        fn $test() {
            check_module($id, $name, &[$($case),+]);
        }
    };
}

reference_test!(
    invert_matches_the_swift_result,
    "builtin.invert",
    "invert",
    ["default", "mono-default"]
);
reference_test!(
    arcsinh_stretch_matches_the_swift_results_for_three_parameter_sets,
    "builtin.arcsinh-stretch",
    "arcsinh-stretch",
    ["default", "a", "b", "mono-default", "mono-a", "mono-b"]
);
reference_test!(
    curves_matches_the_swift_results_for_three_parameter_sets,
    "builtin.curves",
    "curves",
    ["default", "a", "b", "mono-default", "mono-a", "mono-b"]
);
reference_test!(
    saturation_matches_the_swift_results_for_three_parameter_sets,
    "builtin.saturation",
    "saturation",
    ["default", "a", "b"]
);
reference_test!(
    green_removal_matches_the_swift_results_for_three_parameter_sets,
    "builtin.green-removal",
    "green-removal",
    ["default", "a", "b"]
);
reference_test!(
    background_neutralization_matches_the_swift_results_for_three_parameter_sets,
    "builtin.background-neutralization",
    "background-neutralization",
    ["default", "a", "b"]
);
reference_test!(
    color_calibration_matches_the_swift_results_for_three_parameter_sets,
    "builtin.color-calibration",
    "color-calibration",
    ["default", "a", "b", "catalog", "catalog-automatic"]
);
reference_test!(
    channel_shift_matches_the_swift_results_for_three_parameter_sets,
    "builtin.channel-shift",
    "channel-shift",
    ["default", "a", "b"]
);
reference_test!(
    luminance_combine_matches_the_swift_results_for_three_parameter_sets,
    "builtin.luminance-combine",
    "luminance-combine",
    ["default", "a", "b", "mono-a", "mono-b"]
);
reference_test!(
    gradient_removal_matches_the_swift_results_for_three_parameter_sets,
    "builtin.gradient-removal",
    "gradient-removal",
    ["default", "a", "b", "mono-default", "mono-a", "mono-b"]
);
reference_test!(
    crop_matches_the_swift_results_for_three_parameter_sets,
    "builtin.crop",
    "crop",
    ["default", "a", "b", "mono-default", "mono-a", "mono-b"]
);
reference_test!(
    rotate_matches_the_swift_results_for_three_parameter_sets,
    "builtin.rotate",
    "rotate",
    ["default", "a", "b", "mono-default", "mono-a", "mono-b"]
);
reference_test!(
    resample_matches_the_swift_results_for_three_parameter_sets,
    "builtin.resample",
    "resample",
    ["default", "a", "b", "mono-default", "mono-a", "mono-b"]
);
reference_test!(
    debayer_matches_the_swift_results_for_three_parameter_sets,
    "builtin.debayer",
    "debayer",
    ["default", "a", "b"]
);

reference_test!(
    star_reduction_matches_the_swift_results_for_three_parameter_sets,
    "builtin.star-reduction",
    "star-reduction",
    ["default", "a", "b", "mono-default", "mono-a", "mono-b"]
);
reference_test!(
    remove_stars_matches_the_swift_results_for_three_parameter_sets,
    "builtin.remove-stars",
    "remove-stars",
    ["default", "a", "b", "mono-default", "mono-a", "mono-b"]
);
reference_test!(
    recombine_stars_matches_the_swift_results_for_three_parameter_sets,
    "builtin.star-recombine",
    "star-recombine",
    ["default", "a", "b", "mono-default", "mono-a", "mono-b"]
);

#[test]
fn the_three_cases_use_different_parameters() {
    // The reference only means something if the sets differ: the defaults leave the image alone, `a` and `b` stretch it.
    let set = ReferenceSet::small().unwrap();
    let parameters: Vec<Value> = ["default", "a", "b"]
        .iter()
        .map(|case| {
            set.case(&format!("module.histogram-stretch.{case}"))
                .unwrap()
                .parameters
        })
        .collect();
    assert_ne!(parameters[0], parameters[1]);
    assert_ne!(parameters[1], parameters[2]);
    assert_ne!(parameters[0], parameters[2]);
}

reference_test!(
    unsharp_mask_matches_the_swift_results_for_three_parameter_sets,
    "builtin.unsharp-mask",
    "unsharp-mask",
    ["default", "a", "b", "mono-default", "mono-a", "mono-b"]
);
// The Swift set `b` of a mono image asks for Chrominance only, which a mono image refuses: it has no mono case.
reference_test!(
    noise_reduction_matches_the_swift_results_for_three_parameter_sets,
    "builtin.noise-reduction",
    "noise-reduction",
    ["default", "a", "b", "mono-default", "mono-a"]
);
reference_test!(
    deconvolution_matches_the_swift_results_for_three_parameter_sets,
    "builtin.deconvolution",
    "deconvolution",
    ["default", "a", "b", "mono-default", "mono-a", "mono-b"]
);

/// Unsharp Mask run through a step mask (`module.unsharp-mask.step-mask-*`, SIDEREA-244): the stars, and everything but them.
#[test]
fn a_module_through_a_step_mask_matches_the_swift_results() {
    use stack_core::{StepMask, StepMaskKind};

    let set = ReferenceSet::small().expect("small reference set");
    let module = stack_modules::UnsharpMaskModule::new();
    for name in ["stars", "outside-stars"] {
        let case = set
            .case(&format!("module.unsharp-mask.step-mask-{name}"))
            .unwrap_or_else(|error| panic!("{error}"));
        let image = image_of(&case.inputs[0]);
        let kind: StepMaskKind = serde_json::from_value(case.parameters["kind"].clone()).unwrap();
        let mask = StepMask::new(
            kind,
            case.parameters["growth"].as_f64().unwrap(),
            case.parameters["softness"].as_f64().unwrap(),
            None,
        );
        let defaults = ParameterValues::from_defaults(module.parameters());
        let result = module
            .apply_with_mask(&image, &defaults, &mask, 1.0)
            .unwrap_or_else(|error| panic!("{}: {error}", case.id));
        let actual = Array::planar(
            result.width(),
            result.height(),
            result.channel_count(),
            result.pixels().to_vec(),
        );
        case.assert_output("result", &actual);
    }
}
