//! Comparison with the Swift core (SIDEREA-232): statistics, histogram and display stretch run on the inputs of the
//! committed small set and must match the Swift results within the tolerance class of each case.

use serde_json::{Value, json};
use stack_core::{DisplayStretch, ImageBuffer};
use stack_reference::{Array, Case, ReferenceSet};

fn case(id: &str) -> Case {
    ReferenceSet::small()
        .expect("small reference set")
        .case(id)
        .unwrap_or_else(|error| panic!("{error}"))
}

fn buffer(input: &Array) -> ImageBuffer {
    ImageBuffer::new(
        input.width,
        input.height,
        input.channels,
        input.data.clone(),
    )
    .expect("a reference input is a valid image")
}

fn statistics_json(image: &ImageBuffer) -> Value {
    let channels: Vec<Value> = image
        .channel_statistics()
        .iter()
        .map(|s| json!({ "median": f64::from(s.median), "mad": f64::from(s.mad) }))
        .collect();
    json!({ "channels": channels })
}

#[test]
fn channel_statistics_of_the_edge_image_match_swift() {
    let case = case("core.channel-statistics.edge");
    case.assert_values(&statistics_json(&buffer(case.input("edge"))));
}

#[test]
fn channel_statistics_of_the_mono_image_match_swift() {
    let case = case("core.channel-statistics.mono");
    case.assert_values(&statistics_json(&buffer(case.input("mono"))));
}

#[test]
fn histograms_match_swift_bin_for_bin() {
    for id in [
        "core.histogram.bins-1024",
        "core.histogram.bins-256",
        "core.histogram.bins-7",
    ] {
        let case = case(id);
        let bin_count = case.parameters["bin_count"].as_u64().unwrap() as usize;
        let histogram = buffer(case.input("edge"))
            .histogram_with_bins(bin_count)
            .unwrap();
        case.assert_values(&json!({ "counts": histogram.counts }));
    }
}

/// `DisplayStretch.auto` of the statistics and the display components it gives, linked and per channel.
fn check_display_stretch(id: &str) {
    let case = case(id);
    let linked = case.parameters["linked"].as_bool().unwrap();
    assert_eq!(case.parameters["shadows_clipping"].as_f64(), Some(-3.0));
    assert_eq!(case.parameters["target_background"].as_f64(), Some(0.25));
    let image = buffer(case.input("edge"));
    let stretch = DisplayStretch::auto(&image.channel_statistics(), linked);
    let channels: Vec<Value> = stretch
        .channels
        .iter()
        .map(|c| {
            json!({
                "shadows": f64::from(c.shadows),
                "midtones": f64::from(c.midtones),
                "highlights": f64::from(c.highlights),
            })
        })
        .collect();
    case.assert_values(&json!({ "stretch": channels }));

    let display = image.display_components(Some(&stretch)).unwrap();
    case.assert_output(
        "components",
        &Array::interleaved(
            image.width(),
            image.height(),
            display.components_per_pixel,
            display.components,
        ),
    );
}

#[test]
fn the_linked_display_stretch_matches_swift() {
    check_display_stretch("core.display-stretch.linked");
}

#[test]
fn the_unlinked_display_stretch_matches_swift() {
    check_display_stretch("core.display-stretch.unlinked");
}

#[test]
fn unstretched_display_components_match_swift_exactly() {
    let case = case("core.display-components.unstretched");
    let image = buffer(case.input("edge"));
    let display = image.display_components(None).unwrap();
    case.assert_output(
        "components",
        &Array::interleaved(
            image.width(),
            image.height(),
            display.components_per_pixel,
            display.components,
        ),
    );
}

/// A reference input that is wrong in one value must turn the comparison red at that value (the permanent red check).
#[test]
fn a_changed_stretch_is_reported_at_its_value() {
    let case = case("core.display-stretch.linked");
    let image = buffer(case.input("edge"));
    let mut stretch = DisplayStretch::auto(&image.channel_statistics(), true);
    stretch.channels[1].midtones += 0.01;
    let display = image.display_components(Some(&stretch)).unwrap();
    let result = case.check_output(
        "components",
        &Array::interleaved(
            image.width(),
            image.height(),
            display.components_per_pixel,
            display.components,
        ),
    );
    assert!(result.is_err(), "a shifted midtones value must not match");
}
