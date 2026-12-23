//! Port of `MetadataPassThroughTests.everyBuiltinModuleKeepsTheMetadata`, `BuiltinModulesTests` and
//! `ModuleWindowClassificationTests` (ModuleTests.swift) for the modules ported so far.

mod support;

use std::collections::BTreeMap;

use stack_core::{
    ImageBuffer, ImageMetadata, ModuleCategory, ParameterKind, ParameterScale, ParameterValues,
    WorkflowStep,
};
use stack_modules::{builtin_modules, builtin_registry};
use support::SyntheticStarField;

/// The ids of the modules ported so far. Every module that is added gets its id here, in registry order: an id never
/// changes once released, because histories and edit projects store it.
const IDS: &[&str] = &[
    "builtin.invert",
    "builtin.histogram-stretch",
    "builtin.arcsinh-stretch",
    "builtin.debayer",
    "builtin.crop",
    "builtin.rotate",
    "builtin.resample",
    "builtin.channel-shift",
    "builtin.gradient-removal",
    "builtin.noise-reduction",
    "builtin.unsharp-mask",
    "builtin.star-reduction",
    "builtin.remove-stars",
    "builtin.star-recombine",
    "builtin.background-neutralization",
    "builtin.color-calibration",
    "builtin.deconvolution",
    "builtin.green-removal",
    "builtin.saturation",
    "builtin.luminance-combine",
    "builtin.curves",
];

#[test]
fn registers_every_builtin_module_with_a_unique_id() {
    let modules = builtin_modules();
    let ids: Vec<&str> = modules.iter().map(|module| module.id()).collect();
    assert_eq!(ids, IDS);
    assert!(builtin_registry().is_ok());
}

#[test]
fn every_id_is_builtin_followed_by_a_kebab_name() {
    for module in builtin_modules() {
        let name = module
            .id()
            .strip_prefix("builtin.")
            .unwrap_or_else(|| panic!("{}", module.id()));
        assert!(
            !name.is_empty() && !name.starts_with('-') && !name.ends_with('-'),
            "{}",
            module.id()
        );
        assert!(
            name.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
            "{}",
            module.id()
        );
    }
}

#[test]
fn every_builtin_module_keeps_the_metadata() {
    let metadata = ImageMetadata {
        exposure_time: Some(60.0),
        gain: Some(120.0),
        filter: Some("L".to_string()),
        header_cards: BTreeMap::from([("OBJECT".to_string(), "'M 31'".to_string())]),
        ..ImageMetadata::default()
    };
    let mono = ImageBuffer::new(2, 1, 1, vec![0.2, 0.4])
        .unwrap()
        .with_metadata(metadata.clone());
    // Color modules reject mono images, so they get an RGB image of the same size.
    let color = ImageBuffer::new(2, 1, 3, vec![0.2, 0.4, 0.1, 0.3, 0.15, 0.35])
        .unwrap()
        .with_metadata(metadata.clone());
    // Color Calibration, Deconvolution and Channel Shift measure on stars, which the 2 x 1 image has none of: they get a small
    // star field.
    let star_field = SyntheticStarField::new()
        .make()
        .with_metadata(metadata.clone());
    // Debayer is left out: it needs a Bayer pattern and by design clears it from the metadata.
    for module in builtin_modules()
        .iter()
        .filter(|module| module.id() != "builtin.debayer")
    {
        let image = if module.category() == ModuleCategory::Color {
            &color
        } else {
            &mono
        };
        let image = if matches!(
            module.id(),
            "builtin.color-calibration" | "builtin.deconvolution" | "builtin.channel-shift"
        ) {
            &star_field
        } else {
            image
        };
        // A module that combines with a second image gets the image it runs on as that second image.
        let mut images = BTreeMap::new();
        for parameter in module.parameters() {
            if matches!(parameter.kind, ParameterKind::Image) {
                images.insert(parameter.id.clone(), image.clone());
            }
        }
        let values = ParameterValues::from_defaults(module.parameters()).resolving_images(images);
        let result = module
            .apply(image, &values)
            .unwrap_or_else(|error| panic!("{}: {error}", module.id()));
        assert_eq!(result.metadata, metadata, "{}", module.id());
    }
}

#[test]
fn every_module_declares_valid_parameters_with_unique_ids() {
    for module in builtin_modules() {
        let parameters = module.parameters();
        for (index, parameter) in parameters.iter().enumerate() {
            assert!(
                parameters[..index]
                    .iter()
                    .all(|earlier| earlier.id != parameter.id),
                "{}/{} is declared twice",
                module.id(),
                parameter.id
            );
            if let ParameterKind::Number {
                min, max, scale, ..
            } = &parameter.kind
            {
                assert!(min < max, "{}/{}", module.id(), parameter.id);
                if *scale == ParameterScale::Logarithmic {
                    assert!(*min > 0.0, "{}/{}", module.id(), parameter.id);
                }
            }
        }
    }
}

#[test]
fn a_parameter_that_is_shown_when_names_a_choice_of_the_same_module() {
    for module in builtin_modules() {
        for parameter in module.parameters() {
            let Some(condition) = &parameter.shown_when else {
                continue;
            };
            let choice = module
                .parameters()
                .iter()
                .find(|other| other.id == condition.parameter_id)
                .unwrap_or_else(|| {
                    panic!(
                        "{}/{} depends on a missing parameter",
                        module.id(),
                        parameter.id
                    )
                });
            match &choice.kind {
                ParameterKind::Choice { options } => {
                    assert!(
                        options
                            .iter()
                            .any(|option| option.id == condition.option_id),
                        "{}",
                        parameter.id
                    );
                }
                _ => panic!(
                    "{}/{} depends on a parameter that is no choice",
                    module.id(),
                    parameter.id
                ),
            }
        }
    }
}

#[test]
fn the_stretch_modules_have_a_window_of_their_own_and_every_other_module_does_not() {
    // By hand from the module list, as in Swift: the stretch modules draw a transfer curve, Curves edits a tone curve.
    let own_window = [
        "builtin.histogram-stretch",
        "builtin.arcsinh-stretch",
        "builtin.curves",
    ];
    for module in builtin_modules() {
        assert_eq!(
            module.has_own_window(),
            own_window.contains(&module.id()),
            "{}",
            module.id()
        );
    }
}

#[test]
fn every_module_lists_in_a_processing_step() {
    for module in builtin_modules() {
        assert!(
            matches!(
                module.workflow_step(),
                WorkflowStep::Linear | WorkflowStep::Stretch | WorkflowStep::Finish
            ),
            "{}",
            module.id()
        );
    }
    let registry = builtin_registry().unwrap();
    assert_eq!(
        registry
            .module("builtin.histogram-stretch")
            .map(|module| module.workflow_step()),
        Some(WorkflowStep::Stretch)
    );
}

#[test]
fn the_registry_serializes_every_module_for_the_front_end() {
    let registry = builtin_registry().unwrap();
    let json = serde_json::to_value(registry.infos()).unwrap();
    let modules = json.as_array().unwrap();
    assert_eq!(modules.len(), IDS.len());
    let stretch = &modules[1];
    assert_eq!(stretch["id"], "builtin.histogram-stretch");
    assert_eq!(stretch["category"], "intensity");
    assert_eq!(stretch["workflowStep"], "stretch");
    assert_eq!(stretch["parameters"].as_array().unwrap().len(), 13);
}

/// Every module serializes with a complete descriptor for each parameter, and with the kinds the inspector draws: the
/// front end gets nothing but this JSON.
#[test]
fn the_serialized_modules_describe_every_parameter_completely() {
    let registry = builtin_registry().unwrap();
    let json = serde_json::to_value(registry.infos()).unwrap();
    // (id, name, category, [(parameter id, kind)])
    type Expected<'a> = (&'a str, &'a str, &'a str, &'a [(&'a str, &'a str)]);
    let expected: [Expected; 13] = [
        ("builtin.invert", "Invert", "intensity", &[]),
        (
            "builtin.remove-stars",
            "Remove Stars",
            "detail",
            &[
                ("strength", "number"),
                ("maskGrowth", "number"),
                ("includeLarge", "toggle"),
            ],
        ),
        (
            "builtin.star-recombine",
            "Recombine Stars",
            "detail",
            &[
                ("image", "image"),
                ("blend", "choice"),
                ("strength", "number"),
            ],
        ),
        (
            "builtin.star-reduction",
            "Star Reduction",
            "detail",
            &[
                ("strength", "number"),
                ("maskGrowth", "number"),
                ("erosionSize", "number"),
            ],
        ),
        (
            "builtin.arcsinh-stretch",
            "Arcsinh Stretch",
            "intensity",
            &[
                ("stretch", "number"),
                ("blackPoint", "number"),
                ("channels", "choice"),
            ],
        ),
        (
            "builtin.channel-shift",
            "Channel Shift",
            "calibration",
            &[
                ("mode", "choice"),
                ("reference", "choice"),
                ("redX", "number"),
            ],
        ),
        (
            "builtin.background-neutralization",
            "Background Neutralization",
            "color",
            &[],
        ),
        (
            "builtin.color-calibration",
            "Color Calibration",
            "color",
            &[
                ("mode", "choice"),
                ("camera", "choice"),
                ("filter", "choice"),
                ("ownCurve", "spectralCurve"),
                ("red", "number"),
                ("green", "number"),
                ("blue", "number"),
            ],
        ),
        ("builtin.green-removal", "Green Removal", "color", &[]),
        ("builtin.saturation", "Saturation", "color", &[]),
        (
            "builtin.luminance-combine",
            "Luminance Combine",
            "color",
            &[
                ("image", "image"),
                ("method", "choice"),
                ("amount", "number"),
            ],
        ),
        (
            "builtin.curves",
            "Curves",
            "intensity",
            &[("curve", "curve")],
        ),
        (
            "builtin.histogram-stretch",
            "Histogram Stretch",
            "intensity",
            &[],
        ),
    ];
    for (id, name, category, parameters) in expected {
        let module = json
            .as_array()
            .unwrap()
            .iter()
            .find(|module| module["id"] == id)
            .unwrap_or_else(|| panic!("{id} is not serialized"));
        assert_eq!(module["name"], name, "{id}");
        assert_eq!(module["category"], category, "{id}");
        assert!(
            module["icon"].as_str().is_some_and(|icon| !icon.is_empty()),
            "{id}"
        );
        for (parameter, kind) in parameters {
            let descriptor = module["parameters"]
                .as_array()
                .unwrap()
                .iter()
                .find(|descriptor| descriptor["id"] == *parameter)
                .unwrap_or_else(|| panic!("{id} has no parameter {parameter}"));
            assert_eq!(descriptor["kind"]["type"], *kind, "{id}/{parameter}");
            assert!(
                descriptor["label"]
                    .as_str()
                    .is_some_and(|label| !label.is_empty()),
                "{id}/{parameter}"
            );
            assert!(descriptor.get("default").is_some(), "{id}/{parameter}");
        }
    }
}
