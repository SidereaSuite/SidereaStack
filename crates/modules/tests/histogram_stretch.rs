//! Port of `HistogramStretchModuleTests` (ModuleTests.swift) and `HistogramStretchChannelTests` (StretchChannelTests.swift).

use stack_core::{
    HistogramMarker, ImageBuffer, ImageMetadata, ModuleError, ParameterChannel, ParameterValue,
    ParameterValues, ProcessingModule, TransferCurveProviding,
};
use stack_modules::HistogramStretchModule;

fn image(width: usize, channels: usize, pixels: &[f32]) -> ImageBuffer {
    ImageBuffer::new(width, 1, channels, pixels.to_vec()).expect("a valid test image")
}

/// The defaults of the module with `entries` set and the channel mode chosen.
fn values(
    module: &HistogramStretchModule,
    entries: &[(&str, f64)],
    channels: &str,
) -> ParameterValues {
    let mut values = ParameterValues::from_defaults(module.parameters());
    values.set("channels", ParameterValue::Choice(channels.to_string()));
    for (id, value) in entries {
        values.set(*id, ParameterValue::Number(*value));
    }
    values
}

fn linked(
    module: &HistogramStretchModule,
    shadows: f64,
    midtones: f64,
    highlights: f64,
) -> ParameterValues {
    values(
        module,
        &[
            ("shadows", shadows),
            ("midtones", midtones),
            ("highlights", highlights),
        ],
        "linked",
    )
}

fn assert_close(actual: &[f32], expected: &[f32]) {
    assert_eq!(actual.len(), expected.len());
    for (index, (actual, expected)) in actual.iter().zip(expected).enumerate() {
        assert!(
            (actual - expected).abs() < 1e-6,
            "value {index}: {actual} instead of {expected}"
        );
    }
}

#[test]
fn parameters_carry_the_histogram_markers() {
    // The linked set; the per-channel copies carry the same markers and are tested with the channels.
    let module = HistogramStretchModule::new();
    let markers: Vec<Option<HistogramMarker>> = module
        .parameters()
        .iter()
        .filter(|parameter| parameter.channel.is_none())
        .map(|parameter| parameter.histogram_marker)
        .collect();
    assert_eq!(
        markers,
        [
            None,
            Some(HistogramMarker::Shadows),
            Some(HistogramMarker::Midtones),
            Some(HistogramMarker::Highlights)
        ]
    );
}

#[test]
fn declares_the_parameters_with_the_ids_the_swift_module_stores() {
    let module = HistogramStretchModule::new();
    let ids: Vec<&str> = module
        .parameters()
        .iter()
        .map(|parameter| parameter.id.as_str())
        .collect();
    assert_eq!(
        ids,
        [
            "channels",
            "shadows",
            "midtones",
            "highlights",
            "shadows.red",
            "midtones.red",
            "highlights.red",
            "shadows.green",
            "midtones.green",
            "highlights.green",
            "shadows.blue",
            "midtones.blue",
            "highlights.blue"
        ]
    );
    // The per-channel sets are only shown while the channels are separate, the linked one always.
    for parameter in module.parameters() {
        assert_eq!(
            parameter.shown_when.is_some(),
            parameter.channel.is_some(),
            "{}",
            parameter.id
        );
    }
    assert_eq!(module.id(), "builtin.histogram-stretch");
    assert_eq!(module.name(), "Histogram Stretch");
    assert_eq!(module.icon(), "hist");
}

#[test]
fn defaults_leave_the_image_unchanged() {
    let module = HistogramStretchModule::new();
    let input = image(4, 1, &[0.0, 0.2, 0.6, 1.0]);
    let result = module
        .apply(&input, &ParameterValues::from_defaults(module.parameters()))
        .unwrap();
    assert_close(result.pixels(), input.pixels());
}

#[test]
fn clips_and_rescales_between_shadows_and_highlights() {
    let module = HistogramStretchModule::new();
    let input = image(4, 1, &[0.1, 0.2, 0.5, 0.9]);
    let result = module
        .apply(&input, &linked(&module, 0.2, 0.5, 0.6))
        .unwrap();
    assert_eq!(result.pixels()[0], 0.0);
    assert_eq!(result.pixels()[1], 0.0);
    assert!((result.pixels()[2] - 0.75).abs() < 1e-6);
    assert_eq!(result.pixels()[3], 1.0);
}

#[test]
fn maps_the_midtones_value_to_half_brightness() {
    let module = HistogramStretchModule::new();
    let result = module
        .apply(&image(1, 1, &[0.1]), &linked(&module, 0.0, 0.1, 1.0))
        .unwrap();
    assert!((result.pixels()[0] - 0.5).abs() < 1e-6);
}

#[test]
fn rejects_highlights_below_shadows() {
    let module = HistogramStretchModule::new();
    let error = module
        .apply(&image(1, 1, &[0.5]), &linked(&module, 0.5, 0.5, 0.4))
        .unwrap_err();
    assert_eq!(
        error,
        ModuleError::InvalidParameter {
            id: "highlights".to_string(),
            reason: "Highlights must be greater than shadows.".to_string()
        }
    );
}

#[test]
fn keeps_the_metadata_and_the_size() {
    let module = HistogramStretchModule::new();
    let metadata = ImageMetadata {
        exposure_time: Some(60.0),
        object_name: Some("'M 31'".to_string()),
        ..ImageMetadata::default()
    };
    let input = image(2, 1, &[0.2, 0.4]).with_metadata(metadata.clone());
    let result = module
        .apply(&input, &linked(&module, 0.1, 0.3, 0.8))
        .unwrap();
    assert_eq!(result.metadata, metadata);
    assert_eq!(
        (result.width(), result.height(), result.channel_count()),
        (2, 1, 1)
    );
}

// Linked / Separate channels and the transfer curve (SIDEREA-199).

/// Planar RGB, three pixels.
fn color() -> ImageBuffer {
    image(3, 3, &[0.2, 0.5, 0.9, 0.1, 0.4, 0.7, 0.3, 0.6, 1.0])
}

#[test]
fn linked_matches_the_previous_output() {
    let module = HistogramStretchModule::new();
    let parameters = values(
        &module,
        &[("shadows", 0.1), ("midtones", 0.3), ("highlights", 0.8)],
        "linked",
    );
    let result = module.apply(&color(), &parameters).unwrap();
    // What the module gave before the channels existed, worked out by hand: x = (v - 0.1) / 0.7,
    // y = 0.7 * x / (0.4 * x + 0.3), clipped to 0...1.
    let expected = [
        0.28,
        0.756_756_8,
        1.0,
        0.0,
        0.636_363_6,
        0.933_333_3,
        0.482_758_6,
        0.853_658_56,
        1.0,
    ];
    assert_close(result.pixels(), &expected);
    // The per-channel values are not read while the channels are linked.
    let ignored = values(
        &module,
        &[
            ("shadows", 0.1),
            ("midtones", 0.3),
            ("highlights", 0.8),
            ("shadows.red", 0.4),
            ("highlights.green", 0.3),
        ],
        "linked",
    );
    assert_eq!(
        module.apply(&color(), &ignored).unwrap().pixels(),
        result.pixels()
    );
}

#[test]
fn separate_uses_each_channel_set() {
    let module = HistogramStretchModule::new();
    let parameters = values(
        &module,
        &[
            ("shadows.red", 0.1),
            ("highlights.red", 0.5),
            ("shadows.blue", 0.2),
            ("highlights.blue", 0.4),
        ],
        "separate",
    );
    let result = module
        .apply(&image(1, 3, &[0.3, 0.3, 0.3]), &parameters)
        .unwrap();
    // Red: (0.3 - 0.1) / 0.4 = 0.5, midtones 0.5 keeps it. Green: identity set. Blue: (0.3 - 0.2) / 0.2 = 0.5.
    assert_close(result.pixels(), &[0.5, 0.3, 0.5]);
}

#[test]
fn separate_with_equal_sets_matches_linked() {
    let module = HistogramStretchModule::new();
    let linked = module
        .apply(&color(), &linked(&module, 0.1, 0.3, 0.8))
        .unwrap();
    let mut separate = values(&module, &[], "separate");
    for channel in ParameterChannel::ALL {
        for (base, value) in [("shadows", 0.1), ("midtones", 0.3), ("highlights", 0.8)] {
            separate.set(
                ParameterChannel::parameter_id(base, Some(channel)),
                ParameterValue::Number(value),
            );
        }
    }
    assert_eq!(
        module.apply(&color(), &separate).unwrap().pixels(),
        linked.pixels()
    );
}

#[test]
fn separate_is_ignored_for_mono() {
    let module = HistogramStretchModule::new();
    let mono = image(3, 1, &[0.2, 0.5, 0.9]);
    let linked = module
        .apply(
            &mono,
            &values(&module, &[("shadows", 0.2), ("highlights", 0.6)], "linked"),
        )
        .unwrap();
    // Per-channel values that would reject or change the image are not read, and need not even be stored.
    let with_channel_sets = values(
        &module,
        &[
            ("shadows", 0.2),
            ("highlights", 0.6),
            ("shadows.red", 0.9),
            ("highlights.red", 0.95),
        ],
        "separate",
    );
    assert_eq!(
        module.apply(&mono, &with_channel_sets).unwrap().pixels(),
        linked.pixels()
    );
    let mut only_linked = ParameterValues::new();
    only_linked.set("channels", ParameterValue::Choice("separate".to_string()));
    only_linked.set("shadows", ParameterValue::Number(0.2));
    only_linked.set("midtones", ParameterValue::Number(0.5));
    only_linked.set("highlights", ParameterValue::Number(0.6));
    assert_eq!(
        module.apply(&mono, &only_linked).unwrap().pixels(),
        linked.pixels()
    );
}

#[test]
fn separate_rejects_an_inverted_channel_set() {
    let module = HistogramStretchModule::new();
    let parameters = values(
        &module,
        &[("shadows.red", 0.6), ("highlights.red", 0.4)],
        "separate",
    );
    let error = module.apply(&color(), &parameters).unwrap_err();
    assert!(
        matches!(&error, ModuleError::InvalidParameter { id, .. } if id == "highlights.red"),
        "{error:?}"
    );
}

#[test]
fn a_missing_parameter_is_an_error_instead_of_a_crash() {
    let module = HistogramStretchModule::new();
    let error = module
        .apply(&image(1, 1, &[0.5]), &ParameterValues::new())
        .unwrap_err();
    assert!(
        matches!(error, ModuleError::WrongParameter { ref id, .. } if id == "shadows"),
        "{error:?}"
    );
}

#[test]
fn the_transfer_curve_hits_its_anchors() {
    let module = HistogramStretchModule::new();
    let parameters = values(
        &module,
        &[("shadows", 0.1), ("midtones", 0.3), ("highlights", 0.8)],
        "linked",
    );
    let transfer = |x: f32, channel: usize, count: usize, parameters: &ParameterValues| {
        module.transfer(x, channel, count, parameters).unwrap()
    };
    assert!(transfer(0.1, 0, 3, &parameters).abs() < 1e-6);
    assert!((transfer(0.1 + 0.3 * 0.7, 0, 3, &parameters) - 0.5).abs() < 1e-5);
    assert!((transfer(0.8, 0, 3, &parameters) - 1.0).abs() < 1e-6);
    assert!(transfer(0.05, 0, 3, &parameters) == 0.0 && transfer(0.95, 0, 3, &parameters) == 1.0);

    // Separate: the green curve follows green's own set.
    let separate = values(
        &module,
        &[("shadows.green", 0.2), ("highlights.green", 0.6)],
        "separate",
    );
    assert!(transfer(0.2, 1, 3, &separate).abs() < 1e-6);
    assert!((transfer(0.4, 1, 3, &separate) - 0.5).abs() < 1e-6);
    assert!((transfer(0.6, 1, 3, &separate) - 1.0).abs() < 1e-6);
    // A mono image uses the linked set whatever is stored.
    assert!((transfer(0.4, 0, 1, &separate) - 0.4).abs() < 1e-6);
}

#[test]
fn the_transfer_curve_of_a_set_the_module_would_reject_is_a_step() {
    let module = HistogramStretchModule::new();
    let parameters = values(&module, &[("shadows", 0.6), ("highlights", 0.4)], "linked");
    let at = |x: f32| module.transfer(x, 0, 1, &parameters).unwrap();
    assert_eq!((at(0.3), at(0.4), at(0.9)), (0.0, 1.0, 1.0));
}

#[test]
fn the_module_is_a_stretch_module_with_a_window_of_its_own() {
    let module = HistogramStretchModule::new();
    assert!(module.has_own_window());
    assert!(module.transfer_curve().is_some());
    assert!(module.supports_mask());
}
